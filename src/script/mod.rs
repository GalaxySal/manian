pub mod mods;
pub mod plugin;
pub mod vfs;

mod ast;
mod compiler;
mod lexer;
mod parser;
mod stdlib;
mod value;
mod vm;

#[cfg(test)]
mod tests;

pub use value::Value;
pub use vm::NativeFn;

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use vfs::Vfs;
use vm::{Closure, Ctx, Module, Outcome, Task};

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptError {
    pub file: String,
    pub line: u32,
    pub message: String,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

pub trait ScriptHost {
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, String>;
}

pub struct NullHost;

impl ScriptHost for NullHost {
    fn call(&mut self, name: &str, _args: &[Value]) -> Result<Value, String> {
        Err(format!("unknown game function '{name}'"))
    }
}

const DEFAULT_BUDGET: u32 = 20_000;
const DEFAULT_RUNAWAY: u64 = 2_000_000;
const MAX_ERRORS: usize = 256;
const MAX_RUNS_PER_UPDATE: usize = 8192;
pub const SCRIPT_EXT: &str = ".mns";

struct File {
    name: Rc<str>,
    module: Rc<Module>,
    handlers: Vec<(Rc<str>, Rc<Closure>)>,
}

pub struct ScriptEngine {
    files: Vec<File>,
    tasks: Vec<Task>,
    ctx: Ctx,
    errors: Vec<ScriptError>,
    budget: u32,
    runaway: u64,
}

fn push_error(errors: &mut Vec<ScriptError>, e: ScriptError) {
    if errors.len() < MAX_ERRORS {
        crate::log_warn!("script error: {e}");
        errors.push(e);
    }
}

fn compile_file(name: &str, source: &str) -> Result<(File, Rc<Closure>), ScriptError> {
    let unit = compiler::compile(source).map_err(|(line, message)| ScriptError { file: name.to_string(), line, message })?;
    let mname: Rc<str> = Rc::from(name);
    let module = Rc::new(Module { name: mname.clone(), globals: RefCell::new(vec![Value::Nil; unit.globals.len()]), names: unit.globals });
    let make = |proto| Rc::new(Closure { proto, ups: Vec::new(), module: module.clone() });
    if let Ok(mut g) = module.globals.try_borrow_mut() {
        for (i, proto) in unit.hoisted {
            if let Some(slot) = g.get_mut(i as usize) {
                *slot = Value::Func(make(proto));
            }
        }
    }
    let handlers = unit.handlers.into_iter().map(|(ev, proto)| (ev, make(proto))).collect();
    let chunk = make(unit.chunk);
    Ok((File { name: mname, module, handlers }, chunk))
}

impl ScriptEngine {
    pub fn new() -> ScriptEngine {
        ScriptEngine { files: Vec::new(), tasks: Vec::new(), ctx: Ctx::new(), errors: Vec::new(), budget: DEFAULT_BUDGET, runaway: DEFAULT_RUNAWAY }
    }

    pub fn set_budget(&mut self, per_frame: u32, runaway: u64) {
        self.budget = per_frame.max(100);
        self.runaway = runaway.max(u64::from(self.budget));
    }

    pub fn check(name: &str, source: &str) -> Result<(), ScriptError> {
        compile_file(name, source).map(|_| ())
    }

    pub fn load(&mut self, name: &str, source: &str) -> Result<(), ScriptError> {
        if self.is_loaded(name) {
            return self.reload(name, source);
        }
        let (file, chunk) = compile_file(name, source)?;
        self.files.push(file);
        self.spawn_init(chunk, name);
        Ok(())
    }

    pub fn reload(&mut self, name: &str, source: &str) -> Result<(), ScriptError> {
        let (file, chunk) = compile_file(name, source)?;
        self.stop_file_tasks(name);
        match self.files.iter_mut().find(|f| &*f.name == name) {
            Some(old) => {
                old.module.clear();
                *old = file;
            }
            None => self.files.push(file),
        }
        self.spawn_init(chunk, name);
        Ok(())
    }

    pub fn unload(&mut self, name: &str) -> bool {
        let Some(pos) = self.files.iter().position(|f| &*f.name == name) else {
            return false;
        };
        self.stop_file_tasks(name);
        let f = self.files.remove(pos);
        f.module.clear();
        true
    }

    pub fn is_loaded(&self, name: &str) -> bool {
        self.files.iter().any(|f| &*f.name == name)
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|f| &*f.name)
    }

    pub fn load_vfs_dir(&mut self, vfs: &Vfs, dir: &str) -> usize {
        let mut n = 0;
        for path in vfs.list(dir, SCRIPT_EXT) {
            let Some(src) = vfs.read_string(&path) else {
                push_error(&mut self.errors, ScriptError { file: path, line: 0, message: "cannot read file (missing or not UTF-8)".into() });
                continue;
            };
            match self.load(&path, &src) {
                Ok(()) => n += 1,
                Err(e) => push_error(&mut self.errors, e),
            }
        }
        n
    }

    pub fn load_mods(&mut self, mods: &mods::ModManager) -> usize {
        let mut n = 0;
        for m in mods.mods.iter().filter(|m| m.enabled) {
            for rel in &m.scripts {
                let name = format!("{}/{rel}", m.id);
                let full = vfs::Vfs::sanitize(rel).map(|r| m.root.join(r));
                let Some(src) = full.and_then(|p| std::fs::read(p).ok()).and_then(|b| String::from_utf8(b).ok()) else {
                    push_error(&mut self.errors, ScriptError { file: name, line: 0, message: "cannot read file (missing or not UTF-8)".into() });
                    continue;
                };
                match self.load(&name, &src) {
                    Ok(()) => n += 1,
                    Err(e) => push_error(&mut self.errors, e),
                }
            }
        }
        n
    }

    fn spawn_init(&mut self, chunk: Rc<Closure>, name: &str) {
        if let Err(message) = self.ctx.spawn(chunk, &[]) {
            push_error(&mut self.errors, ScriptError { file: name.to_string(), line: 0, message });
        }
    }

    fn stop_file_tasks(&mut self, name: &str) {
        for t in self.tasks.iter_mut().chain(self.ctx.spawned.iter_mut()) {
            if &*t.file == name && t.alive {
                t.alive = false;
                self.ctx.live.remove(&t.id);
            }
        }
    }

    fn function(&self, file: &str, func: &str) -> Result<Rc<Closure>, ScriptError> {
        let err = |message: String| ScriptError { file: file.to_string(), line: 0, message };
        let f = self.files.iter().find(|f| &*f.name == file).ok_or_else(|| err(format!("script '{file}' is not loaded")))?;
        match f.module.global(func) {
            Some(Value::Func(c)) => Ok(c),
            Some(other) => Err(err(format!("'{func}' is a {}, not a function", other.type_name()))),
            None => Err(err(format!("no function '{func}'"))),
        }
    }

    pub fn start(&mut self, name: &str, entry: &str, args: &[Value]) -> Option<u32> {
        let closure = match self.function(name, entry) {
            Ok(c) => c,
            Err(e) => {
                push_error(&mut self.errors, e);
                return None;
            }
        };
        match self.ctx.spawn(closure, args) {
            Ok(id) => Some(id),
            Err(message) => {
                push_error(&mut self.errors, ScriptError { file: name.to_string(), line: 0, message });
                None
            }
        }
    }

    pub fn handles_event(&self, event: &str) -> bool {
        self.files.iter().any(|f| f.handlers.iter().any(|(e, _)| &**e == event))
    }

    pub fn fire_event(&mut self, event: &str, args: &[Value]) {
        for f in &self.files {
            for (ev, cl) in &f.handlers {
                let used = args.get(..args.len().min(usize::from(cl.proto.nparams))).unwrap_or(&[]);
                if &**ev == event
                    && let Err(message) = self.ctx.spawn(cl.clone(), used)
                {
                    push_error(&mut self.errors, ScriptError { file: f.name.to_string(), line: 0, message: format!("on {event}: {message}") });
                }
            }
        }
    }

    fn dispatch_script_events(&mut self) {
        if self.ctx.events.is_empty() {
            return;
        }
        let events = std::mem::take(&mut self.ctx.events);
        for (ev, args) in &events {
            self.fire_event(ev, args);
        }
    }

    fn apply_stops(&mut self) {
        if self.ctx.stops.is_empty() {
            return;
        }
        for id in std::mem::take(&mut self.ctx.stops) {
            self.ctx.live.remove(&id);
            for t in self.tasks.iter_mut().chain(self.ctx.spawned.iter_mut()) {
                if t.id == id {
                    t.alive = false;
                }
            }
        }
    }

    pub fn update(&mut self, dt: f32, host: &mut dyn ScriptHost) {
        let dt = if dt.is_finite() { f64::from(dt).max(0.0) } else { 0.0 };
        self.ctx.time += dt;
        self.apply_stops();
        self.dispatch_script_events();
        let existing = self.tasks.len();
        self.tasks.append(&mut self.ctx.spawned);
        let mut i = 0;
        let mut runs = 0;
        while runs < MAX_RUNS_PER_UPDATE {
            let Some(task) = self.tasks.get_mut(i) else {
                break;
            };
            i += 1;
            if !task.alive {
                continue;
            }
            if i <= existing && task.sleep > 0.0 {
                task.sleep -= dt;
                if task.sleep > 0.0 {
                    continue;
                }
            }
            runs += 1;
            match vm::run(task, &mut self.ctx, host, self.budget, self.runaway) {
                Outcome::Suspended => {}
                Outcome::Finished(_) => {
                    task.alive = false;
                    self.ctx.live.remove(&task.id);
                }
                Outcome::Failed(e) => {
                    task.alive = false;
                    self.ctx.live.remove(&task.id);
                    push_error(&mut self.errors, e);
                }
            }
            self.apply_stops();
            self.dispatch_script_events();
            self.tasks.append(&mut self.ctx.spawned);
        }
        self.tasks.retain(|t| t.alive);
    }

    pub fn call(&mut self, file: &str, func: &str, args: &[Value], host: &mut dyn ScriptHost) -> Result<Value, ScriptError> {
        let closure = self.function(file, func)?;
        let mut task = Task::new(0, closure, args).map_err(|message| ScriptError { file: file.to_string(), line: 0, message })?;
        let budget = u32::try_from(self.runaway).unwrap_or(u32::MAX);
        let out = vm::run(&mut task, &mut self.ctx, host, budget, self.runaway);
        self.apply_stops();
        match out {
            Outcome::Finished(v) => Ok(v),
            Outcome::Failed(e) => Err(e),
            Outcome::Suspended => {
                Err(ScriptError { file: file.to_string(), line: 0, message: format!("'{func}' used wait or ran too long; call it with start() instead") })
            }
        }
    }

    pub fn is_running(&self, id: u32) -> bool {
        self.ctx.live.contains(&id)
    }

    pub fn stop(&mut self, id: u32) {
        self.ctx.stops.push(id);
        self.apply_stops();
    }

    pub fn task_count(&self) -> usize {
        self.ctx.live.len()
    }

    pub fn global(&self, file: &str, name: &str) -> Option<Value> {
        self.files.iter().find(|f| &*f.name == file)?.module.global(name)
    }

    pub fn set_global(&mut self, file: &str, name: &str, v: Value) -> bool {
        self.files.iter().find(|f| &*f.name == file).is_some_and(|f| f.module.set_global(name, v))
    }

    pub fn register_native(&mut self, name: &str, f: NativeFn) {
        self.ctx.natives.insert(name.to_string(), f);
    }

    pub fn unregister_native(&mut self, name: &str) -> bool {
        self.ctx.natives.remove(name).is_some()
    }

    pub fn take_errors(&mut self) -> Vec<ScriptError> {
        std::mem::take(&mut self.errors)
    }

    pub fn take_output(&mut self) -> Vec<String> {
        std::mem::take(&mut self.ctx.output)
    }
}

impl Default for ScriptEngine {
    fn default() -> Self {
        ScriptEngine::new()
    }
}

impl Drop for ScriptEngine {
    fn drop(&mut self) {
        self.tasks.clear();
        self.ctx.spawned.clear();
        for f in &self.files {
            f.module.clear();
        }
    }
}
