//! Settings, key bindings, input state and the save file.
use crate::ffi::{self, Event, Pad};
use crate::math::*;
use std::collections::BTreeMap;
use std::fs;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Act {
    #[default]
    Forward,
    Back,
    Left,
    Right,
    Sprint,
    Jump,
    Crouch,
    Use,
    Enter,
    Fire,
    Aim,
    Reload,
    Next,
    View,
    Map,
    Horn,
    Lights,
    Radio,
    Job,
    Phone,
    Pause,
}
pub const MOUSE: i32 = 1000;
/// Action, labels, default key, gamepad button (0x10000 left trigger, 0x20000 right trigger).
pub const ACTS: [(Act, [&str; 2], i32, u32); 21] = [
    (Act::Forward, ["İleri / gaz", "Forward / throttle"], 0x57, 0),
    (Act::Back, ["Geri / fren", "Back / brake"], 0x53, 0),
    (Act::Left, ["Sol", "Left"], 0x41, 0),
    (Act::Right, ["Sağ", "Right"], 0x44, 0),
    (Act::Sprint, ["Koş", "Sprint"], 0x10, 0x1000),
    (Act::Jump, ["Zıpla / tekme / el freni", "Jump / kick / handbrake"], 0x20, 0x4000),
    (Act::Crouch, ["Çömel", "Crouch"], 0x11, 0x40),
    (Act::Use, ["Kullan", "Use"], 0x45, 0x2000),
    (Act::Enter, ["Araca bin / in", "Enter / leave vehicle"], 0x46, 0x8000),
    (Act::Fire, ["Ateş / vur", "Fire / hit"], MOUSE, 0x20000),
    (Act::Aim, ["Nişan al / savun", "Aim / guard"], MOUSE + 1, 0x10000),
    (Act::Reload, ["Şarjör değiştir / tut", "Reload / grapple"], 0x52, 0x200),
    (Act::Next, ["Silah değiştir / çark", "Change weapon / wheel"], 0x51, 0x100),
    (Act::View, ["Bakış değiştir", "Change view"], 0x56, 0x20),
    (Act::Map, ["Harita", "Map"], 0x4D, 0x1),
    (Act::Horn, ["Korna / siren", "Horn / siren"], 0x48, 0x80),
    (Act::Lights, ["Farlar", "Headlights"], 0x4C, 0x8),
    (Act::Radio, ["Radyo / TV kanalı / çark", "Radio / TV channel / wheel"], 0x43, 0x4),
    (Act::Job, ["İşe başla / bırak", "Start / stop job"], 0x4A, 0x2),
    (Act::Phone, ["Telefon", "Phone"], 0x54, 0x80),
    (Act::Pause, ["Duraklat", "Pause"], 0x1B, 0x10),
];

pub fn key_name(k: i32) -> String {
    match k {
        1000 => "LMB".into(),
        1001 => "RMB".into(),
        1002 => "MMB".into(),
        0x10 => "Shift".into(),
        0x11 => "Ctrl".into(),
        0x12 => "Alt".into(),
        0x20 => "Space".into(),
        0x1B => "Esc".into(),
        0x0D => "Enter".into(),
        0x09 => "Tab".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x70..=0x7B => format!("F{}", k - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => char::from(k as u8).to_string(),
        _ => format!("#{k}"),
    }
}

pub fn read_map(path: &str) -> BTreeMap<String, String> {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).collect()
}
pub fn write_map(path: &str, m: &BTreeMap<String, String>) -> bool {
    let text: String = m.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
    let temp = format!("{path}.new");
    fs::create_dir_all("save").is_ok() && fs::write(&temp, text).is_ok() && fs::rename(&temp, path).is_ok()
}
pub fn num(m: &BTreeMap<String, String>, k: &str, or: f32) -> f32 {
    m.get(k).and_then(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).unwrap_or(or)
}
pub fn list(m: &BTreeMap<String, String>, k: &str) -> Vec<f32> {
    m.get(k).map(|v| v.split(' ').filter_map(|x| x.parse().ok()).filter(|x: &f32| x.is_finite()).collect()).unwrap_or_default()
}

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub lang: u8,
    pub backend: u8,
    /// The driver in use this session; not saved.
    pub active: u8,
    pub full: bool,
    /// Dark menus.
    pub dark: bool,
    pub vsync: bool,
    pub target: f32,
    pub reach: f32,
    pub sharpen: f32,
    /// Fixed 3D resolution, or 0 to follow the frame rate.
    pub scale: f32,
    pub shadow: u8,
    pub filter: u8,
    pub smooth: bool,
    pub bloom: bool,
    pub crowd: f32,
    pub gamma: f32,
    pub meter: bool,
    pub fov: f32,
    pub mouse: f32,
    pub invert: bool,
    /// Guide lines and gentler steering when backing a trailer.
    pub assist: bool,
    pub volume: [f32; 3],
    pub keys: [i32; ACTS.len()],
}
const FILE: &str = "save/settings.txt";
impl Settings {
    pub fn load() -> Self {
        let m = read_map(FILE);
        let f = |k: &str, d: f32, a: f32, b: f32| num(&m, k, d).clamp(a, b);
        Self {
            lang: f("lang", 0.0, 0.0, 1.0) as u8,
            backend: f("backend", 0.0, 0.0, 3.0) as u8,
            active: 0,
            full: f("full", 1.0, 0.0, 1.0) > 0.5,
            dark: f("dark", 1.0, 0.0, 1.0) > 0.5,
            vsync: f("vsync", 0.0, 0.0, 1.0) > 0.5,
            target: f("target", 105.0, 30.0, 240.0),
            reach: f("reach", 1.0, 0.5, 1.5),
            sharpen: f("sharpen", 0.45, 0.0, 1.0),
            scale: f("scale", 0.0, 0.0, 1.0),
            shadow: f("shadow", 2.0, 0.0, 3.0) as u8,
            filter: f("filter", 1.0, 0.0, 2.0) as u8,
            smooth: f("smooth", 1.0, 0.0, 1.0) > 0.5,
            bloom: f("bloom", 1.0, 0.0, 1.0) > 0.5,
            crowd: f("crowd", 1.0, 0.25, 1.5),
            gamma: f("gamma", 1.0, 0.7, 1.4),
            meter: f("meter", 0.0, 0.0, 1.0) > 0.5,
            fov: f("fov", 62.0, 50.0, 90.0),
            mouse: f("mouse", 1.0, 0.2, 3.0),
            invert: f("invert", 0.0, 0.0, 1.0) > 0.5,
            assist: f("assist", 1.0, 0.0, 1.0) > 0.5,
            volume: [f("vol_all", 0.9, 0.0, 1.0), f("vol_fx", 0.9, 0.0, 1.0), f("vol_music", 0.6, 0.0, 1.0)],
            keys: std::array::from_fn(|i| ACTS.get(i).map_or(0, |a| num(&m, &format!("key_{:?}", a.0), a.2 as f32) as i32)),
        }
    }
    pub fn save(&self) {
        let mut m = BTreeMap::new();
        let mut put = |k: &str, v: String| m.insert(k.to_string(), v);
        put("lang", self.lang.to_string());
        put("backend", self.backend.to_string());
        put("full", u8::from(self.full).to_string());
        put("dark", u8::from(self.dark).to_string());
        put("vsync", u8::from(self.vsync).to_string());
        put("smooth", u8::from(self.smooth).to_string());
        put("bloom", u8::from(self.bloom).to_string());
        put("meter", u8::from(self.meter).to_string());
        put("shadow", self.shadow.to_string());
        put("filter", self.filter.to_string());
        put("invert", u8::from(self.invert).to_string());
        put("assist", u8::from(self.assist).to_string());
        for (k, v) in [
            ("target", self.target),
            ("reach", self.reach),
            ("sharpen", self.sharpen),
            ("scale", self.scale),
            ("crowd", self.crowd),
            ("gamma", self.gamma),
            ("fov", self.fov),
            ("mouse", self.mouse),
            ("vol_all", self.volume[0]),
            ("vol_fx", self.volume[1]),
            ("vol_music", self.volume[2]),
        ] {
            put(k, v.to_string());
        }
        for (a, k) in ACTS.iter().zip(self.keys) {
            put(&format!("key_{:?}", a.0), k.to_string());
        }
        write_map(FILE, &m);
    }
    /// Shadows, filtering, smoothing, bloom, view distance and crowd behind each named quality.
    const PRESETS: [(u8, u8, bool, bool, f32, f32); 4] = [(1, 0, false, false, 0.7, 0.5), (1, 1, true, true, 0.9, 0.75), (2, 1, true, true, 1.0, 1.0), (3, 2, true, true, 1.3, 1.25)];
    pub fn preset(&self) -> Option<usize> {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        Self::PRESETS.iter().position(|p| (p.0, p.1, p.2, p.3) == (self.shadow, self.filter, self.smooth, self.bloom) && near(p.4, self.reach) && near(p.5, self.crowd))
    }
    pub fn apply(&mut self, step: i32) {
        let n = Self::PRESETS.len() as i32;
        let next = self.preset().map_or(2, |p| (p as i32 + step).rem_euclid(n));
        if let Some(p) = Self::PRESETS.get(next as usize) {
            (self.shadow, self.filter, self.smooth, self.bloom, self.reach, self.crowd) = *p;
        }
    }
    pub fn key(&self, a: Act) -> i32 {
        self.keys.at(ACTS.iter().position(|x| x.0 == a).unwrap_or(0))
    }
}

#[derive(Default)]
pub struct Input {
    down: Vec<i32>,
    pub hit: Vec<i32>,
    pad_hit: u32,
    pad_down: u32,
    pub pad: Option<Pad>,
    pub mouse: V2,
    pub cursor: V2,
    pub wheel: i32,
    /// Characters typed this frame.
    pub typed: String,
    pub close: bool,
    pub focus: bool,
    /// Buttons belong to something else this frame, such as the phone; walking still works.
    asleep: bool,
    wait: f32,
}
fn stick(x: i16, y: i16) -> V2 {
    let v = v2(f32::from(x) / 32767.0, f32::from(y) / 32767.0);
    let l = v.len();
    if l < 0.22 { V2::default() } else { v * (((l - 0.22) / 0.78).min(1.0) / l) }
}
impl Input {
    pub fn poll(&mut self, dt: f32) {
        self.hit.clear();
        self.asleep = false;
        self.mouse = V2::default();
        self.wheel = 0;
        self.typed.clear();
        let mut ev = [Event::default(); 128];
        let n = ffi::poll(&mut ev);
        for e in ev.iter().take(n) {
            match e.kind {
                1 => self.close = true,
                3 => self.press(e.a, e.b == 0),
                4 => self.down.retain(|k| *k != e.a),
                5 if e.b != 0 => self.press(MOUSE + e.a, true),
                5 => self.down.retain(|k| *k != MOUSE + e.a),
                6 => self.wheel += e.a.signum(),
                7 => self.mouse += v2(e.a as f32, e.b as f32),
                8 => self.typed.extend(u32::try_from(e.a).ok().and_then(char::from_u32).filter(|c| !c.is_control())),
                9 => self.cursor = v2(e.a as f32, e.b as f32),
                10 => {
                    self.focus = e.a != 0;
                    self.down.clear();
                }
                _ => {}
            }
        }
        self.wait -= dt;
        if self.pad.is_some() || self.wait <= 0.0 {
            self.pad = ffi::gamepad();
            self.wait = 2.0;
        }
        let now = self.pad.map_or(0, |p| u32::from(p.buttons) | if p.lt > 60 { 0x10000 } else { 0 } | if p.rt > 60 { 0x20000 } else { 0 });
        self.pad_hit = now & !self.pad_down;
        self.pad_down = now;
    }
    #[cfg(feature = "probe")]
    pub fn force(&mut self, keys: &[i32]) {
        self.down = keys.to_vec();
    }
    fn press(&mut self, k: i32, fresh: bool) {
        if !self.down.contains(&k) {
            self.down.push(k);
            if fresh {
                self.hit.push(k);
            }
        }
    }
    fn pad_bit(a: Act) -> u32 {
        ACTS.iter().find(|x| x.0 == a).map_or(0, |x| x.3)
    }
    pub fn held(&self, s: &Settings, a: Act) -> bool {
        !self.asleep && (self.down.contains(&s.key(a)) || self.pad_down & Self::pad_bit(a) != 0)
    }
    pub fn pressed(&self, s: &Settings, a: Act) -> bool {
        !self.asleep && (self.hit.contains(&s.key(a)) || self.pad_hit & Self::pad_bit(a) != 0)
    }
    /// Drops this frame's presses so a page change does not react to them twice.
    pub fn consume(&mut self) {
        self.hit.clear();
        self.pad_hit = 0;
    }
    /// Hands the buttons over for the rest of the frame; `eyes` leaves looking around free.
    pub fn sleep(&mut self, eyes: bool) {
        self.asleep = true;
        self.wheel = 0;
        if !eyes {
            self.mouse = V2::default();
            if let Some(p) = &mut self.pad {
                (p.rx, p.ry) = (0, 0);
            }
        }
    }
    pub fn key(&self, k: i32) -> bool {
        !self.asleep && self.hit.contains(&k)
    }
    /// Anything at all was pressed.
    pub fn any(&self) -> bool {
        !self.asleep && (!self.hit.is_empty() || self.pad_hit != 0)
    }
    pub fn pad_key(&self, bit: u32) -> bool {
        !self.asleep && self.pad_hit & bit != 0
    }
    pub fn holding(&self, k: i32) -> bool {
        self.down.contains(&k)
    }
    pub fn walk(&self, s: &Settings) -> V2 {
        let k = |a: Act, b: Act| f32::from(self.held_key(s, a)) - f32::from(self.held_key(s, b));
        let v = v2(k(Act::Right, Act::Left), k(Act::Forward, Act::Back));
        let p = self.pad.map_or(V2::default(), |p| stick(p.lx, p.ly));
        let v = v + p;
        if v.len() > 1.0 { v.norm() } else { v }
    }
    fn held_key(&self, s: &Settings, a: Act) -> bool {
        self.down.contains(&s.key(a))
    }
    pub fn look(&self, s: &Settings, dt: f32) -> V2 {
        let p = self.pad.map_or(V2::default(), |p| stick(p.rx, p.ry));
        let k = 0.0021 * s.mouse;
        let flip = if s.invert { -1.0 } else { 1.0 };
        v2(self.mouse.x * k + p.x * p.x.abs() * 3.2 * dt, (-self.mouse.y * k + p.y * p.y.abs() * 2.2 * dt) * flip)
    }
    /// Raw pointer travel this frame, for picking from a ring.
    pub fn steer(&self) -> (V2, V2) {
        (self.mouse, self.pad.map_or(V2::default(), |p| stick(p.rx, p.ry)))
    }
    pub fn triggers(&self) -> Option<(f32, f32)> {
        self.pad.map(|p| (f32::from(p.lt) / 255.0, f32::from(p.rt) / 255.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_recognised_and_cycle() {
        let mut s = Settings::load();
        s.apply(1);
        let first = s.preset();
        assert!(first.is_some());
        (0..4).for_each(|_| s.apply(1));
        assert_eq!(s.preset(), first);
        s.crowd = 0.33;
        assert_eq!(s.preset(), None);
    }
}
