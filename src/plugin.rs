//! Native plugins: every `mods/*.dll` exporting `manian_plugin` receives a table of host calls.
use crate::game::Game;
use crate::math::*;
use std::cell::RefCell;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

pub const VERSION: u32 = 1;

#[repr(C)]
pub struct Api {
    version: u32,
    note: extern "C" fn(*const u8, u32),
    money: extern "C" fn(i64),
    hour: extern "C" fn(f32),
    rain: extern "C" fn(f32),
    vehicle: extern "C" fn(u32),
}
#[repr(C)]
pub struct Snapshot {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub hour: f32,
    pub speed: f32,
    pub health: f32,
    pub wanted: u32,
    pub money: i64,
}
type Update = extern "C" fn(*const Snapshot, f32);
type Entry = extern "C" fn(*const Api) -> Option<Update>;

enum Ask {
    Note(String),
    Money(i64),
    Hour(f32),
    Rain(f32),
    Vehicle(u32),
}
thread_local!(static ASKS: RefCell<Vec<Ask>> = const { RefCell::new(Vec::new()) });
fn ask(a: Ask) {
    ASKS.with(|q| {
        if let Ok(mut q) = q.try_borrow_mut() {
            q.push(a);
        }
    });
}
extern "C" fn note(p: *const u8, n: u32) {
    if !p.is_null() && n < 4096 {
        // SAFETY: the plugin contract requires `n` readable bytes at `p`.
        let b = unsafe { std::slice::from_raw_parts(p, n as usize) };
        ask(Ask::Note(String::from_utf8_lossy(b).into_owned()));
    }
}
extern "C" fn money(n: i64) {
    ask(Ask::Money(n));
}
extern "C" fn hour(h: f32) {
    ask(Ask::Hour(h));
}
extern "C" fn rain(r: f32) {
    ask(Ask::Rain(r));
}
extern "C" fn vehicle(kind: u32) {
    ask(Ask::Vehicle(kind));
}
static API: Api = Api { version: VERSION, note, money, hour, rain, vehicle };

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryW(path: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
}

pub struct Plugins {
    updates: Vec<Update>,
}
impl Plugins {
    pub fn load() -> Self {
        let mut updates = Vec::new();
        for f in std::fs::read_dir("mods").into_iter().flatten().flatten() {
            let Ok(path) = f.path().canonicalize() else { continue };
            if path.extension().is_none_or(|e| e != "dll") {
                continue;
            }
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
            // SAFETY: the path is null terminated and the export must follow the documented signature.
            unsafe {
                let m = LoadLibraryW(wide.as_ptr());
                if m.is_null() {
                    continue;
                }
                let p = GetProcAddress(m, c"manian_plugin".as_ptr().cast());
                if !p.is_null() {
                    let entry: Entry = std::mem::transmute(p);
                    updates.extend(entry(&raw const API));
                }
            }
        }
        Self { updates }
    }
    pub fn update(&self, g: &mut Game, dt: f32) {
        if self.updates.is_empty() {
            return;
        }
        let s = Snapshot {
            pos: g.me.pos.arr(),
            yaw: g.me.yaw,
            hour: g.hour,
            speed: g.riding_car().map_or(g.me.vel.len(), |c| c.car.vel.len()),
            health: g.me.hp,
            wanted: g.wanted.into(),
            money: g.me.money,
        };
        for u in &self.updates {
            u(&raw const s, dt);
        }
        for a in ASKS.with(|q| std::mem::take(&mut *q.borrow_mut())) {
            match a {
                Ask::Note(t) => g.note(t),
                Ask::Money(n) => g.earn(n),
                Ask::Hour(h) if h.is_finite() => g.hour = h.rem_euclid(24.0),
                Ask::Rain(r) if r.is_finite() => g.force_rain(r.clamp(0.0, 1.0)),
                Ask::Vehicle(k) if (k as usize) < crate::cars::COUNT => {
                    let p = g.me.pos + heading(g.me.look.x) * 6.0;
                    let yaw = g.me.look.x;
                    g.add_car(k as usize, p, yaw, crate::agents::Role::Loose, k);
                }
                _ => {}
            }
        }
    }
}
