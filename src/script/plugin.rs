use super::{NativeFn, ScriptEngine, Value};
use crate::platform::Library;
use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const PLUGIN_API_VERSION: u32 = 1;

pub const PV_NIL: u32 = 0;
pub const PV_BOOL: u32 = 1;
pub const PV_NUM: u32 = 2;
pub const PV_STR: u32 = 3;
pub const PV_VEC3: u32 = 4;
pub const PV_HANDLE: u32 = 5;

const MAX_PLUGIN_STR: usize = 1 << 20;
const MAX_QUEUED_EVENTS: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PluginValue {
    pub kind: u32,
    pub reserved: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub str: *const c_char,
    pub handle: u64,
}

impl PluginValue {
    pub const NIL: PluginValue = PluginValue { kind: PV_NIL, reserved: 0, x: 0.0, y: 0.0, z: 0.0, str: std::ptr::null(), handle: 0 };
}

pub type PluginNativeFn = extern "C" fn(args: *const PluginValue, argc: u32, out: *mut PluginValue) -> i32;

#[repr(C)]
pub struct PluginApi {
    pub version: u32,
    pub size: u32,
    pub log: extern "C" fn(msg: *const c_char),
    pub register_native: extern "C" fn(name: *const c_char, f: Option<PluginNativeFn>) -> i32,
    pub fire_event: extern "C" fn(name: *const c_char, args: *const PluginValue, argc: u32) -> i32,
}

type InitFn = extern "C" fn(api: *const PluginApi) -> i32;
type UpdateFn = extern "C" fn(dt: f32);
type ShutdownFn = extern "C" fn();

#[derive(Clone, Debug, PartialEq)]
enum PlainValue {
    Nil,
    Bool(bool),
    Num(f64),
    Str(String),
    Vec3([f64; 3]),
    Handle(u64),
}

impl PlainValue {
    fn into_value(self) -> Value {
        match self {
            PlainValue::Nil => Value::Nil,
            PlainValue::Bool(b) => Value::Bool(b),
            PlainValue::Num(n) => Value::Num(n),
            PlainValue::Str(s) => Value::str(&s),
            PlainValue::Vec3(v) => Value::Vec3(v),
            PlainValue::Handle(h) => Value::Handle(h),
        }
    }
}

type NativeEntry = (usize, String, PluginNativeFn);
type QueuedEvent = (String, Vec<PlainValue>);

struct Inbox {
    natives: Vec<NativeEntry>,
    events: Vec<QueuedEvent>,
}

static INBOX: Mutex<Inbox> = Mutex::new(Inbox { natives: Vec::new(), events: Vec::new() });
const NO_PLUGIN: usize = usize::MAX;

static CURRENT: AtomicUsize = AtomicUsize::new(NO_PLUGIN);

fn enter_plugin(i: usize) -> usize {
    CURRENT.swap(i, Ordering::Relaxed)
}

fn leave_plugin(prev: usize) {
    CURRENT.store(prev, Ordering::Relaxed);
}

static API: PluginApi = PluginApi {
    version: PLUGIN_API_VERSION,
    size: std::mem::size_of::<PluginApi>() as u32,
    log: api_log,
    register_native: api_register_native,
    fire_event: api_fire_event,
};

fn c_text(p: *const c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: the plugin ABI requires non-null strings to be NUL-terminated and valid for the duration of the call.
    let s = unsafe { CStr::from_ptr(p) };
    let bytes = s.to_bytes();
    let bytes = bytes.get(..bytes.len().min(MAX_PLUGIN_STR)).unwrap_or(bytes);
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn read_value(v: &PluginValue) -> PlainValue {
    match v.kind {
        PV_BOOL => PlainValue::Bool(v.x != 0.0),
        PV_NUM => PlainValue::Num(v.x),
        PV_STR => c_text(v.str).map_or(PlainValue::Nil, PlainValue::Str),
        PV_VEC3 => PlainValue::Vec3([v.x, v.y, v.z]),
        PV_HANDLE => PlainValue::Handle(v.handle),
        _ => PlainValue::Nil,
    }
}

fn read_values(args: *const PluginValue, argc: u32) -> Vec<PlainValue> {
    if args.is_null() || argc == 0 {
        return Vec::new();
    }
    let n = (argc as usize).min(64);
    // SAFETY: the plugin ABI requires `args` to point to `argc` initialised PluginValue structs.
    let slice = unsafe { std::slice::from_raw_parts(args, n) };
    slice.iter().map(read_value).collect()
}

fn valid_native_name(name: &str) -> bool {
    name.len() <= 64
        && name.contains('.')
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
}

extern "C" fn api_log(msg: *const c_char) {
    if let Some(m) = c_text(msg) {
        crate::log_info!("[plugin] {m}");
    }
}

extern "C" fn api_register_native(name: *const c_char, f: Option<PluginNativeFn>) -> i32 {
    let (Some(name), Some(f)) = (c_text(name), f) else {
        return -1;
    };
    if !valid_native_name(&name) {
        crate::log_warn!("plugin native '{name}' rejected: use a dotted lowercase name like 'myplugin.do_thing'");
        return -2;
    }
    match INBOX.lock() {
        Ok(mut inbox) => {
            if inbox.natives.len() >= MAX_QUEUED_EVENTS {
                return -4;
            }
            inbox.natives.push((CURRENT.load(Ordering::Relaxed), name, f));
            0
        }
        Err(_) => -3,
    }
}

extern "C" fn api_fire_event(name: *const c_char, args: *const PluginValue, argc: u32) -> i32 {
    let Some(name) = c_text(name) else {
        return -1;
    };
    let args = read_values(args, argc);
    match INBOX.lock() {
        Ok(mut inbox) if inbox.events.len() < MAX_QUEUED_EVENTS => {
            inbox.events.push((name, args));
            0
        }
        Ok(_) => -2,
        Err(_) => -3,
    }
}

fn take_inbox() -> (Vec<NativeEntry>, Vec<QueuedEvent>) {
    match INBOX.lock() {
        Ok(mut inbox) => (std::mem::take(&mut inbox.natives), std::mem::take(&mut inbox.events)),
        Err(_) => (Vec::new(), Vec::new()),
    }
}

pub fn call_native(f: PluginNativeFn, args: &[Value]) -> Result<Value, String> {
    let mut keep: Vec<CString> = Vec::new();
    let mut raw: Vec<PluginValue> = Vec::with_capacity(args.len());
    for a in args {
        let mut v = PluginValue::NIL;
        match a {
            Value::Nil => {}
            Value::Bool(b) => {
                v.kind = PV_BOOL;
                v.x = f64::from(u8::from(*b));
            }
            Value::Num(n) => {
                v.kind = PV_NUM;
                v.x = *n;
            }
            Value::Str(s) => {
                let c = CString::new(s.as_bytes()).map_err(|_| "strings passed to plugins cannot contain NUL".to_string())?;
                v.kind = PV_STR;
                v.str = c.as_ptr();
                keep.push(c);
            }
            Value::Vec3([x, y, z]) => {
                v.kind = PV_VEC3;
                (v.x, v.y, v.z) = (*x, *y, *z);
            }
            Value::Handle(h) => {
                v.kind = PV_HANDLE;
                v.handle = *h;
            }
            other => return Err(format!("a {} cannot be passed to a plugin", other.type_name())),
        }
        raw.push(v);
    }
    let argc = u32::try_from(raw.len()).map_err(|_| "too many arguments".to_string())?;
    let mut out = PluginValue::NIL;
    let rc = f(raw.as_ptr(), argc, &mut out);
    let result = read_value(&out).into_value();
    drop(keep);
    if rc != 0 {
        return Err(match result {
            Value::Str(msg) => msg.to_string(),
            _ => format!("plugin function failed (code {rc})"),
        });
    }
    Ok(result)
}

fn symbol<T: Copy>(lib: &Library, name: &str) -> Option<T> {
    let p = lib.symbol(name)?;
    if std::mem::size_of::<T>() != std::mem::size_of::<*const c_void>() {
        return None;
    }
    // SAFETY: T is always one of the extern "C" fn types above, pointer-sized; the symbol is non-null and the plugin ABI defines its signature.
    Some(unsafe { std::mem::transmute_copy::<*const c_void, T>(&p) })
}

struct Loaded {
    alive: Cell<bool>,
    _lib: Library,
}

struct Plugin {
    name: String,
    loaded: Rc<Loaded>,
    update: Option<UpdateFn>,
    shutdown: Option<ShutdownFn>,
    natives: Vec<(String, PluginNativeFn)>,
}

pub struct PluginHost {
    plugins: Vec<Plugin>,
    events: Vec<(String, Vec<Value>)>,
    natives_dirty: bool,
}

impl PluginHost {
    pub fn new() -> PluginHost {
        PluginHost { plugins: Vec::new(), events: Vec::new(), natives_dirty: false }
    }

    pub fn load(&mut self, path: &std::path::Path) -> Result<(), String> {
        let shown = path.display().to_string();
        let path_str = path.to_str().ok_or_else(|| format!("{shown}: path is not valid UTF-8"))?;
        let lib = Library::open(path_str).ok_or_else(|| format!("{shown}: cannot load DLL"))?;
        let init: InitFn = symbol(&lib, "manian_plugin_init").ok_or_else(|| format!("{shown}: missing manian_plugin_init"))?;
        let update: Option<UpdateFn> = symbol(&lib, "manian_plugin_update");
        let shutdown: Option<ShutdownFn> = symbol(&lib, "manian_plugin_shutdown");
        self.collect();
        let index = self.plugins.len();
        let prev = enter_plugin(index);
        let rc = init(&API);
        leave_plugin(prev);
        if rc != 0 {
            drop(take_inbox());
            return Err(format!("{shown}: manian_plugin_init returned {rc}"));
        }
        let name = path.file_stem().map_or_else(|| shown.clone(), |s| s.to_string_lossy().into_owned());
        self.plugins.push(Plugin { name, loaded: Rc::new(Loaded { alive: Cell::new(true), _lib: lib }), update, shutdown, natives: Vec::new() });
        self.collect();
        if let Some(p) = self.plugins.get(index) {
            crate::log_info!("plugin '{}' loaded ({} native function(s))", p.name, p.natives.len());
        }
        Ok(())
    }

    pub fn load_dir(&mut self, dir: &std::path::Path) -> usize {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return self.plugins.len();
        };
        let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dll"))).collect();
        paths.sort();
        for p in paths {
            if let Err(e) = self.load(&p) {
                crate::log_warn!("plugin: {e}");
            }
        }
        self.plugins.len()
    }

    fn queue_events(&mut self, events: Vec<QueuedEvent>) {
        for (name, args) in events {
            if self.events.len() < MAX_QUEUED_EVENTS {
                self.events.push((name, args.into_iter().map(PlainValue::into_value).collect()));
            }
        }
    }

    fn collect(&mut self) {
        let (natives, events) = take_inbox();
        for (owner, name, f) in natives {
            match self.plugins.get_mut(owner) {
                Some(p) => {
                    p.natives.retain(|(n, _)| *n != name);
                    p.natives.push((name, f));
                    self.natives_dirty = true;
                }
                None => crate::log_warn!("plugin native '{name}' registered outside of a plugin call; ignored"),
            }
        }
        self.queue_events(events);
    }

    pub fn update(&mut self, dt: f32) {
        for i in 0..self.plugins.len() {
            if let Some(f) = self.plugins.get(i).and_then(|p| p.update) {
                let prev = enter_plugin(i);
                f(dt);
                leave_plugin(prev);
            }
        }
        self.collect();
    }

    pub fn install_natives(&mut self, engine: &mut ScriptEngine) {
        for (index, p) in self.plugins.iter().enumerate() {
            for (name, f) in &p.natives {
                let loaded = p.loaded.clone();
                let f = *f;
                let native: NativeFn = Rc::new(move |args: &[Value]| {
                    if !loaded.alive.get() {
                        return Err("plugin is unloaded".into());
                    }
                    let prev = enter_plugin(index);
                    let out = call_native(f, args);
                    leave_plugin(prev);
                    out
                });
                engine.register_native(name, native);
            }
        }
        self.natives_dirty = false;
    }

    pub fn sync(&mut self, engine: &mut ScriptEngine) {
        if self.natives_dirty {
            self.install_natives(engine);
        }
        for (name, args) in std::mem::take(&mut self.events) {
            engine.fire_event(&name, &args);
        }
    }

    pub fn take_events(&mut self) -> Vec<(String, Vec<Value>)> {
        std::mem::take(&mut self.events)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.plugins.iter().map(|p| p.name.as_str())
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}

impl Default for PluginHost {
    fn default() -> Self {
        PluginHost::new()
    }
}

impl Drop for PluginHost {
    fn drop(&mut self) {
        while let Some(p) = self.plugins.pop() {
            p.loaded.alive.set(false);
            if let Some(f) = p.shutdown {
                f();
            }
        }
        let _ = take_inbox();
    }
}
