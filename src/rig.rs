//! The desk at home: the laptop, the gear bought for it, and the lighting that runs through all of it.
use crate::agents::Role;
use crate::audio::{self, Snd};
use crate::boot;
use crate::cars;
use crate::den;
use crate::game::Game;
use crate::interior::{Fit, soft};
use crate::lorry::{Bed, Form};
use crate::math::*;
use crate::mesh::{Mesh, Shared, WHITE, rgb};
use crate::render::{Lamp, Object, Scene};
use crate::tex;
use crate::ui::tr;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

/// Pixels of the laptop's own picture, and the rows of light cells kept below it in the same target.
pub const SCREEN: [u32; 2] = [576, 360];
pub const CELLS: [usize; 2] = [48, 5];
pub const TARGET: [u32; 2] = [576, 380];
/// Row of light cells that runs round the back of the monitor, and what it can follow.
pub const RING: usize = 4;
pub const WATCH: usize = 1;
pub const RINGS: [[&str; 2]; 3] = [["Masayla aynı", "Same as the desk"], ["Ekranı izle", "Follow the screen"], ["Kapalı", "Off"]];
/// Emissive codes telling the renderer which picture a mesh shows.
pub const SHOWS_SCREEN: f32 = 20.0;
pub const SHOWS_LIGHT: f32 = 30.0;
pub const HALF: V2 = v2(0.166, 0.10375);
/// Desk width covered by the light cells.
const SPAN: f32 = 1.5;
const TILT: f32 = 0.2;
const DELIVERY: f32 = 75.0;

pub const KEYBOARD: usize = 0;
pub const MOUSE: usize = 1;
pub const MAT: usize = 2;
pub const HEADSET: usize = 3;
pub const SPEAKERS: usize = 4;
pub const STRIP: usize = 5;
pub struct Good {
    pub name: &'static str,
    pub kind: [&'static str; 2],
    pub about: [&'static str; 2],
    pub price: i64,
}
pub const GEAR: [Good; 6] = [
    Good { name: "Poyraz K75", kind: ["Mekanik klavye", "Mechanical keyboard"], about: ["Tuş başına ışık, sesli mavi anahtar", "Per-key light, clicky blue switches"], price: 240 },
    Good { name: "Poyraz M2", kind: ["Oyuncu faresi", "Gaming mouse"], about: ["58 gram, ışıklı gövde", "58 grams, lit shell"], price: 130 },
    Good { name: "Poyraz Pist", kind: ["Işıklı mousepad", "Lit mouse mat"], about: ["80 × 32 cm, ışıklı kenar", "80 × 32 cm, lit edge"], price: 70 },
    Good { name: "Karayel H1", kind: ["Kablosuz kulaklık", "Wireless headset"], about: ["Dışarıda da takılır, şehri susturur", "Wear it outside, hushes the city"], price: 320 },
    Good { name: "Karayel Çift", kind: ["Masa hoparlörü", "Desk speakers"], about: ["Müziği odaya yayar", "Fills the room with music"], price: 180 },
    Good { name: "Poyraz Şerit", kind: ["Işık şeridi", "Light strip"], about: ["Masanın arkasını boyar", "Paints the wall behind the desk"], price: 45 },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glow {
    Still,
    Breathe,
    Wave,
    Rainbow,
    Ripple,
    Music,
}
pub const GLOWS: [(Glow, [&str; 2]); 6] = [
    (Glow::Still, ["Sabit", "Steady"]),
    (Glow::Breathe, ["Nefes", "Breathe"]),
    (Glow::Wave, ["Dalga", "Wave"]),
    (Glow::Rainbow, ["Gökkuşağı", "Rainbow"]),
    (Glow::Ripple, ["Tuş izi", "Keystroke"]),
    (Glow::Music, ["Müzik", "Music"]),
];

pub struct Rig {
    /// Sitting at the laptop, and how far the eye has moved in.
    pub on: bool,
    pub ease: f32,
    /// The gaming computer is in use, not the laptop; both open the same desktop.
    pub tower: bool,
    /// Engine speed, load and road speed heard from the racing game.
    pub motor: Option<[f32; 3]>,
    /// Best lap on each circuit and wins in it.
    pub lap: [f32; crate::race::TRACKS.len()],
    pub wins: u32,
    pub owned: [bool; GEAR.len()],
    /// Fitted parts from the computer shop, and the programs on the disk.
    pub parts: [bool; crate::gadgets::PARTS.len()],
    pub shelf: crate::programs::Shelf,
    pub orders: Vec<(usize, f32)>,
    pub worn: bool,
    pub glow: usize,
    pub hue: f32,
    pub pace: f32,
    pub level: f32,
    pub lit: bool,
    /// What the ring behind the monitor follows, and the colours it saw on the screen.
    pub ring: usize,
    pub aura: [V3; CELLS[0]],
    /// How far the light has come up with the current, and how hard the fans blow.
    pub wake: f32,
    pub air: f32,
    /// Choices kept on the main board.
    pub board: [usize; boot::KEPT],
    /// Light, dark or by the hour, and what that comes to now.
    pub theme: usize,
    pub dark: bool,
    pub glass: bool,
    /// Colours of the browser's spaces, and whether it hides its sidebar.
    pub tints: [usize; crate::pusula::SPACES],
    pub compact: bool,
    pub wall: usize,
    pub tone: usize,
    pub photo: String,
    /// Fastest minefield in seconds and the longest snake.
    pub best: [u32; 2],
    /// Recent keystrokes on the light grid with their age.
    pub taps: VecDeque<(V2, f32)>,
    clock: f32,
    loud: f32,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            on: false,
            ease: 0.0,
            tower: false,
            motor: None,
            lap: [0.0; crate::race::TRACKS.len()],
            wins: 0,
            owned: [false; GEAR.len()],
            parts: Default::default(),
            shelf: Default::default(),
            orders: Vec::new(),
            worn: false,
            glow: 3,
            hue: 0.52,
            pace: 0.4,
            level: 0.8,
            lit: true,
            ring: 0,
            aura: [V3::default(); CELLS[0]],
            wake: 1.0,
            air: 0.0,
            board: boot::KEEP,
            theme: 2,
            dark: false,
            glass: true,
            tints: [0, 1, 2],
            compact: false,
            wall: 0,
            tone: 0,
            photo: String::new(),
            best: [0; 2],
            taps: VecDeque::new(),
            clock: 0.0,
            loud: 0.0,
        }
    }
}

pub fn spectrum(h: f32) -> V3 {
    let c = |o: f32| (((h + o).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    v3(c(0.0), c(2.0 / 3.0), c(1.0 / 3.0))
}

impl Rig {
    pub fn step(&mut self, level: f32, dt: f32) {
        self.clock += dt * lerp(0.15, 2.2, self.pace);
        self.loud = damp(self.loud, level, if level > self.loud { 30.0 } else { 7.0 }, dt);
        for t in &mut self.taps {
            t.1 += dt;
        }
        self.taps.retain(|t| t.1 < 1.6);
        self.ease = approach(self.ease, f32::from(self.on), dt * 2.6);
    }
    /// Notes a keystroke so the light can follow it.
    pub fn strike(&mut self, c: char) {
        let rows = ["1234567890*-", "qwertyuıopğü", "asdfghjklşi,", "zxcvbnmöç. "];
        let low = c.to_lowercase().next().unwrap_or(c);
        let at = rows.iter().enumerate().find_map(|(j, r)| r.chars().position(|k| k == low).map(|i| v2(18.0 + i as f32 * 1.1 + j as f32 * 0.4, j as f32)));
        self.taps.push_back((at.unwrap_or(v2(24.0, 3.0)), 0.0));
        if self.taps.len() > 12 {
            self.taps.pop_front();
        }
    }
    /// Colour of one light cell.
    pub fn light(&self, i: usize, j: usize) -> V3 {
        if !self.lit {
            return V3::default();
        }
        let (u, t) = (i as f32 / CELLS[0] as f32, self.clock);
        if j == RING {
            return match self.ring {
                0 => self.light((((u * TAU).cos() * 0.5 + 0.5) * (CELLS[0] - 1) as f32) as usize, 1),
                WATCH => self.aura.at(i) * (self.level * self.wake),
                _ => V3::default(),
            };
        }
        let own = spectrum(self.hue);
        let c = match GLOWS.get(self.glow).map_or(Glow::Still, |g| g.0) {
            Glow::Still => own,
            Glow::Breathe => own * (0.12 + 0.88 * (0.5 - 0.5 * (t * 1.7).cos()).powi(2)),
            Glow::Wave => own.lerp(spectrum(self.hue + 0.28), 0.5 + 0.5 * (u * 9.0 + j as f32 * 0.5 - t * 2.4).sin()) * (0.45 + 0.55 * (0.5 + 0.5 * (u * 6.0 - t * 1.8).sin())),
            Glow::Rainbow => spectrum((u * 1.3 + j as f32 * 0.03 - t * 0.22).rem_euclid(1.0)),
            Glow::Ripple => {
                let p = v2(i as f32, j as f32);
                let k: f32 = self
                    .taps
                    .iter()
                    .map(|(q, age)| {
                        let d = v2((p.x - q.x) * 0.8, p.y - q.y).len();
                        (-(d - age * 16.0).powi(2) * 0.25).exp() * (1.0 - age / 1.6)
                    })
                    .sum();
                own * 0.16 + spectrum(self.hue + 0.4) * k.min(1.0)
            }
            Glow::Music => {
                let lift = (self.loud * 5.0).min(1.0) * (0.75 + 0.25 * (u * 40.0 + t * 9.0).sin());
                let near = 1.0 - (u * 2.0 - 1.0).abs();
                own.lerp(spectrum(self.hue + 0.35), 1.0 - near) * (0.08 + smooth(1.0 - lift, 1.15 - lift, near + 0.12) * 0.92)
            }
        };
        // The light runs along the desk as the machine comes on.
        c * (self.level * smooth(0.0, 0.12, self.wake * 1.12 - u))
    }
    /// Light of the ring's left and right sides.
    pub fn back(&self) -> [V3; 2] {
        [CELLS[0] / 2, CELLS[0]].map(|mid| (0..5).map(|k| self.light((mid + k * 2 - 4) % CELLS[0], RING)).fold(V3::default(), |a, b| a + b) * 0.2)
    }
    /// Average light thrown on the room.
    pub fn wash(&self) -> V3 {
        (0..12).map(|k| self.light(k * 4 + 2, 1)).fold(V3::default(), |a, b| a + b) * (1.0 / 12.0)
    }
}

/// Everything standing on the desk, in its own frame: x to the right, y up, z towards the sitter, origin where the laptop stands.
pub struct Kit {
    body: Shared,
    screen: Shared,
    pub solid: Vec<Shared>,
    pub light: Vec<Shared>,
    /// Backdrop for product pictures: a floor sweeping up into a wall.
    pub stage: Shared,
}
fn u_of(x: f32) -> f32 {
    (x / SPAN + 0.5).clamp(0.01, 0.99)
}
fn v_of(row: f32) -> f32 {
    (SCREEN[1] as f32 + 2.0 + row.clamp(0.0, 3.0) * 4.0) / TARGET[1] as f32
}
/// A small upward panel that takes its colour from the light cells above its own place on the desk.
fn lamp(m: &mut Mesh, f: Xf, half: V2, row: f32) {
    let p = [v3(-half.x, 0.0, half.y), v3(half.x, 0.0, half.y), v3(half.x, 0.0, -half.y), v3(-half.x, 0.0, -half.y)].map(|p| f.point(p));
    let uv = p.map(|p| [u_of(p.x), v_of(row)]);
    m.quad(tex::FLAT, p, uv, WHITE);
}
fn lid() -> Xf {
    Xf::at(v3(0.0, 0.014, -0.115)).then(Xf::axis(v3(1.0, 0.0, 0.0), -TILT))
}
pub fn glass() -> Xf {
    let l = lid();
    Xf { t: l.point(v3(0.0, 0.0205 + HALF.y, 0.0042)), ..l }
}
const INKY: [f32; 4] = [0.045, 0.05, 0.055, 0.45];
/// The laptop with its lid open and its screen dark.
pub fn shell() -> Mesh {
    let [r, g, b, a] = INKY;
    let (shell, black) = (rgb(0.34, 0.37, 0.4, 0.7), rgb(r, g, b, a));
    let mut body = Mesh::default();
    soft(&mut body, tex::FLAT, Xf::at(v3(0.0, 0.008, 0.0)), v3(0.177, 0.007, 0.118), 0.006, shell);
    soft(&mut body, tex::FLAT, Xf::at(v3(0.0, 0.0152, 0.062)), v3(0.055, 0.0004, 0.036), 0.0003, rgb(0.28, 0.31, 0.34, 0.8));
    for j in 0..5 {
        for i in 0..14 {
            let wide = if j == 4 && (4..9).contains(&i) { 0.0106 } else { 0.0095 };
            body.boxed(tex::FLAT, Xf::at(v3((i as f32 - 6.5) * 0.0212, 0.0156, -0.078 + j as f32 * 0.0205)), v3(wide, 0.0009, 0.0086), 1.0, black);
        }
    }
    let l = lid();
    soft(&mut body, tex::FLAT, Xf { t: l.point(v3(0.0, 0.122, 0.0)), ..l }, v3(0.177, 0.119, 0.0036), 0.0032, shell);
    let g = glass();
    body.boxed(tex::FLAT, Xf { t: g.point(v3(0.0, 0.002, -0.0006)), ..g }, v3(HALF.x + 0.005, HALF.y + 0.007, 0.0004), 1.0, rgb(0.02, 0.02, 0.025, 0.85));
    body.tube(tex::FLAT, &[(v3(-0.12, 0.013, -0.117), 0.0055), (v3(0.12, 0.013, -0.117), 0.0055)], 8, black, true);
    body
}
impl Kit {
    pub fn new() -> Self {
        let [r, g, b, a] = INKY;
        let black = rgb(r, g, b, a);
        let (body, g) = (shell(), glass());
        let mut screen = Mesh::default();
        let low = (SCREEN[1] as f32 - 0.6) / TARGET[1] as f32;
        let corners = [v3(-HALF.x, -HALF.y, 0.0004), v3(HALF.x, -HALF.y, 0.0004), v3(HALF.x, HALF.y, 0.0004), v3(-HALF.x, HALF.y, 0.0004)].map(|p| g.point(p));
        screen.quad(tex::FLAT, corners, [[0.0, low], [1.0, low], [1.0, 0.0], [0.0, 0.0]], WHITE);

        let mut solid: Vec<Mesh> = (0..GEAR.len()).map(|_| Mesh::default()).collect();
        let mut light: Vec<Mesh> = (0..GEAR.len()).map(|_| Mesh::default()).collect();
        for (k, (s, l)) in solid.iter_mut().zip(&mut light).enumerate() {
            match k {
                KEYBOARD => {
                    let f = Xf::at(v3(-0.03, 0.0, 0.235)).then(Xf::axis(v3(1.0, 0.0, 0.0), 0.09));
                    let up = 0.017;
                    soft(s, tex::FLAT, Xf { t: f.point(v3(0.0, up * 0.5, 0.0)), ..f }, v3(0.163, 0.0085, 0.062), 0.006, black);
                    let shine = Xf { t: f.point(v3(0.0, up + 0.0008, 0.0)), ..f };
                    for j in 0..5 {
                        for i in 0..15 {
                            let c = v3((i as f32 - 7.0) * 0.021, 0.0, (j as f32 - 2.0) * 0.0218);
                            lamp(l, Xf { t: shine.point(c), ..shine }, v2(0.0104, 0.0108), j as f32 * 0.75);
                            // The space bar covers five places.
                            if j < 4 || !(4..9).contains(&i) {
                                soft(s, tex::FLAT, Xf { t: shine.point(c + UP * 0.0042), ..shine }, v3(0.0086, 0.004, 0.0088), 0.0022, rgb(0.1, 0.105, 0.115, 0.35));
                            }
                        }
                    }
                    soft(s, tex::FLAT, Xf { t: shine.point(v3(-0.021, 0.0042, 0.0436)), ..shine }, v3(0.0505, 0.004, 0.0088), 0.0022, rgb(0.1, 0.105, 0.115, 0.35));
                    s.tube(tex::FLAT, &[(f.point(v3(0.1, 0.01, -0.06)), 0.002), (v3(0.11, 0.004, 0.13), 0.002), (v3(0.2, 0.003, 0.04), 0.002), (v3(0.18, 0.003, -0.24), 0.002)], 5, black, false);
                }
                MOUSE => {
                    let c = v3(0.235, 0.0, 0.235);
                    soft(s, tex::FLAT, Xf::at(c + UP * 0.017), v3(0.031, 0.0165, 0.057), 0.0164, black);
                    s.boxed(tex::FLAT, Xf::at(c + v3(0.0, 0.032, -0.03)), v3(0.0035, 0.004, 0.009), 1.0, rgb(0.2, 0.2, 0.22, 0.4));
                    for x in [-0.0315, 0.0315f32] {
                        let side = Xf { x: v3(0.0, -x.signum(), 0.0), y: v3(x.signum(), 0.0, 0.0), z: v3(0.0, 0.0, 1.0), t: c + v3(x, 0.012, 0.006) };
                        lamp(l, side, v2(0.0022, 0.036), 1.0);
                    }
                    lamp(l, Xf::at(c + v3(0.0, 0.0336, 0.026)), v2(0.007, 0.007), 2.0);
                }
                MAT => {
                    let c = v3(0.04, 0.0015, 0.235);
                    soft(s, tex::FABRIC, Xf::at(c), v3(0.375, 0.0014, 0.098), 0.0013, rgb(0.07, 0.075, 0.085, 0.05));
                    for n in 0..24 {
                        let x = c.x + (n as f32 - 11.5) * 0.0312;
                        for z in [-0.0985, 0.0985] {
                            lamp(l, Xf::at(v3(x, 0.0034, c.z + z)), v2(0.0157, 0.0022), if z < 0.0 { 0.0 } else { 3.0 });
                        }
                    }
                    for x in [-0.374, 0.374] {
                        for j in 0..4 {
                            lamp(l, Xf::at(v3(c.x + x, 0.0034, c.z + (j as f32 - 1.5) * 0.049)), v2(0.0022, 0.0246), j as f32);
                        }
                    }
                }
                HEADSET => {
                    s.append(&cans(), Xf::at(v3(-0.42, 0.262, 0.02)).then(Xf::yaw(0.35, V3::default())), None);
                    s.tube(
                        tex::FLAT,
                        &[(v3(-0.42, 0.0, 0.02), 0.055), (v3(-0.42, 0.008, 0.02), 0.055), (v3(-0.42, 0.012, 0.02), 0.008), (v3(-0.42, 0.25, 0.02), 0.007), (v3(-0.42, 0.256, 0.02), 0.02)],
                        12,
                        rgb(0.3, 0.31, 0.33, 0.7),
                        true,
                    );
                    l.append(&cups(), Xf::at(v3(-0.42, 0.262, 0.02)).then(Xf::yaw(0.35, V3::default())), None);
                    for (i, v) in l.verts.iter_mut().enumerate() {
                        v.uv = [u_of(v.pos[0]), v_of((i % 4) as f32)];
                    }
                }
                SPEAKERS => {
                    for x in [-0.27, 0.27f32] {
                        let f = Xf::at(v3(x, 0.0, -0.05)).then(Xf::yaw(x * 1.1, V3::default()));
                        soft(s, tex::FLAT, Xf { t: f.point(v3(0.0, 0.085, 0.0)), ..f }, v3(0.047, 0.083, 0.05), 0.012, black);
                        for (y, r) in [(0.062, 0.035), (0.128, 0.017)] {
                            let o = |z: f32| f.point(v3(0.0, y, z));
                            s.tube(tex::FLAT, &[(o(0.049), r), (o(0.054), r), (o(0.053), r * 0.82), (o(0.046), r * 0.3), (o(0.05), 0.0)], 20, rgb(0.2, 0.21, 0.23, 0.3), false);
                        }
                        lamp(l, Xf { t: f.point(v3(0.0, 0.0012, 0.0)), ..f }, v2(0.06, 0.065), 2.0);
                    }
                }
                _ => {
                    for n in 0..32 {
                        let x = (n as f32 - 15.5) * 0.043;
                        let f = Xf { x: v3(1.0, 0.0, 0.0), y: v3(0.0, 0.7, 0.714), z: v3(0.0, -0.714, 0.7), t: v3(x, 0.006, -0.176) };
                        lamp(l, f, v2(0.0216, 0.006), 0.0);
                    }
                }
            }
        }
        let mut stage = Mesh::default();
        let fold = |i: i32| {
            let a = (i as f32 / 8.0).clamp(0.0, 1.0) * PI * 0.5;
            if i > 8 {
                v2(-1.4, 1.6)
            } else if i < 0 {
                v2(1.4, 0.0)
            } else {
                v2(-0.9 - a.sin() * 0.5, 0.5 - a.cos() * 0.5)
            }
        };
        for i in -1..9 {
            let (a, b) = (fold(i), fold(i + 1));
            let p = [v3(-3.0, a.y, a.x), v3(3.0, a.y, a.x), v3(3.0, b.y, b.x), v3(-3.0, b.y, b.x)];
            stage.quad(tex::FLAT, p, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], rgb(0.8, 0.82, 0.84, 0.1));
        }
        let up = |m: &Mesh| Rc::new(m.upload());
        Self { stage: up(&stage), body: up(&body), screen: up(&screen), solid: solid.iter().map(up).collect(), light: light.iter().map(up).collect() }
    }
}
/// Outer rims of the ear cups, the part that lights up.
fn cups() -> Mesh {
    let mut m = Mesh::default();
    for s in [-1.0f32, 1.0] {
        let c = v3(s * 0.0945, -0.095, 0.0);
        let ring: Vec<(V3, f32)> = (0..=20).map(|i| (c + v3(0.0, (i as f32 / 20.0 * TAU).cos() * 0.027, (i as f32 / 20.0 * TAU).sin() * 0.023), 0.0024)).collect();
        m.tube(tex::FLAT, &ring, 5, WHITE, false);
    }
    m
}
/// Headphones around the origin at the crown of the head.
pub fn cans() -> Mesh {
    let mut m = Mesh::default();
    let (dark, pad) = (rgb(0.07, 0.075, 0.085, 0.5), rgb(0.13, 0.13, 0.14, 0.1));
    let arc: Vec<(V3, f32)> = (0..=18)
        .map(|i| {
            let a = (i as f32 / 18.0 - 0.5) * PI * 1.06;
            (v3(a.sin() * 0.088, a.cos() * 0.1 - 0.094, 0.0), 0.0085)
        })
        .collect();
    m.tube(tex::FLAT, &arc, 8, dark, true);
    let cushion: Vec<(V3, f32)> = arc.iter().skip(5).take(9).map(|(p, _)| (*p - UP * 0.007, 0.011)).collect();
    m.tube(tex::FABRIC, &cushion, 8, pad, true);
    for s in [-1.0f32, 1.0] {
        let c = v3(s * 0.08, -0.095, 0.0);
        soft(&mut m, tex::FLAT, Xf::at(c + v3(s * 0.008, 0.0, 0.0)), v3(0.0115, 0.037, 0.032), 0.011, dark);
        soft(&mut m, tex::FABRIC, Xf::at(c - v3(s * 0.009, 0.0, 0.0)), v3(0.011, 0.038, 0.033), 0.0105, pad);
    }
    m
}
pub fn worn() -> (Shared, Shared) {
    // On a head the band is pulled out until the cups sit over the ears, clear of the hair.
    let [body, rim] = [(cans(), false), (cups(), true)].map(|(mut m, light)| {
        for v in &mut m.verts {
            let [x, y, z] = v.pos;
            v.pos = [x * 1.13, y * 1.42 + 0.002, z + 0.012];
            v.col = if light { crate::mesh::PAINT } else { v.col };
        }
        Rc::new(m.upload())
    });
    (body, rim)
}

impl Game {
    /// Frame of the computer in use, or of the one closest by.
    pub fn laptop(&self) -> Option<Xf> {
        self.fixture_frame(if self.rig.tower { Fit::Tower } else { Fit::Laptop })
    }
    pub fn fixture_frame(&self, kind: Fit) -> Option<Xf> {
        let r = self.room.as_ref()?;
        let f = r.fixtures.iter().find(|f| f.kind == kind)?;
        Some(r.frame.then(Xf::yaw(f.yaw + PI, f.pos)))
    }
    pub fn own_room(&self) -> bool {
        self.room.as_ref().is_some_and(|r| self.homes.contains(&r.home))
    }
    pub fn draw_desk(&self, s: &mut Scene) {
        self.draw_den(s);
        let Some(f) = self.fixture_frame(Fit::Laptop) else { return };
        self.draw_adapter(s, f);
        let mut push = |mesh: &Shared, emissive: f32| s.indoor.push(Object { mesh: mesh.clone(), xf: f, tint: [1.0; 4], shadow: false, emissive });
        push(&self.kit.body, 0.0);
        if !self.rig.tower {
            push(&self.kit.screen, SHOWS_SCREEN);
        }
        if !self.own_room() {
            return;
        }
        for (k, (m, l)) in self.kit.solid.iter().zip(&self.kit.light).enumerate() {
            if !self.rig.owned.at(k) || k == HEADSET && self.rig.worn {
                continue;
            }
            if m.count > 0 {
                push(m, 0.0);
            }
            push(l, SHOWS_LIGHT);
        }
        let c = self.rig.wash();
        let power = [KEYBOARD, MAT, STRIP].into_iter().zip([0.35, 0.45, 1.5]).filter(|(k, _)| self.rig.owned.at(*k)).map(|x| x.1).sum::<f32>();
        if power > 0.0 && self.rig.lit && !self.rig.tower {
            s.lamps.insert(0, Lamp { pos: f.point(v3(0.0, 0.24, if self.rig.owned.at(STRIP) { -0.1 } else { 0.2 })), color: c * power, range: 3.2, spot: None });
        }
    }
    /// Moves the eye in front of the screen while the laptop is in use.
    pub fn sit(&mut self, dt: f32) {
        let level = audio::level();
        if self.rig.ease <= 0.0 && !self.rig.on {
            let far = |k: Fit| self.fixture_frame(k).map_or(f32::MAX, |f| (f.t - self.me.pos).xz().len());
            self.rig.tower = far(Fit::Tower) < far(Fit::Laptop);
        }
        if self.laptop().is_none() || self.me.hp <= 0.0 || self.after.is_some() {
            self.rig.on = false;
        }
        self.rig.step(level, dt);
        let k = smooth(0.0, 1.0, self.rig.ease);
        let Some(f) = self.laptop().filter(|_| k > 0.0) else { return };
        let (g, half) = if self.rig.tower { (f.then(den::glass()), den::HALF.y) } else { (f.then(glass()), HALF.y) };
        let fov = 0.82f32;
        // The picture fills four fifths of the height, a little above the middle.
        let far = half / 0.8 / (fov * 0.5).tan();
        let to = Xf { t: g.point(v3(0.0, -half * (50.0 / 360.0), far)), ..g };
        let from = self.cam;
        let z = from.z.lerp(to.z, k).norm();
        let x = UP.cross(z).norm();
        self.cam = Xf { x, y: z.cross(x), z, t: from.t.lerp(to.t, k) };
        self.fov = lerp(self.fov, fov, k);
    }
    /// Orders a piece of gear; it comes by courier while the game runs.
    pub fn order(&mut self, k: usize) -> [&'static str; 2] {
        let Some(good) = GEAR.get(k) else { return ["", ""] };
        if self.rig.owned.at(k) || self.rig.orders.iter().any(|o| o.0 == k) {
            return ["Bu ürün zaten sende veya yolda.", "You already have this, or it's on its way."];
        }
        if self.me.money < good.price {
            return ["Bakiyen yetmiyor.", "Your balance is too low."];
        }
        self.me.money -= good.price;
        self.cell.why = Some(["Lodos Mağaza".into(), "Lodos Store".into()]);
        self.rig.orders.push((k, DELIVERY));
        audio::ui(Snd::Cash);
        ["Siparişin alındı, kurye yola çıktı.", "Order placed, the courier is on the way."]
    }
    pub fn run_rig(&mut self, dt: f32) {
        for o in &mut self.rig.orders {
            o.1 -= dt;
        }
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.rig.orders).into_iter().partition(|o| o.1 <= 0.0);
        self.rig.orders = rest;
        for (k, _) in due {
            put(&mut self.rig.owned, k, true);
            let name = GEAR.get(k).map_or("", |g| g.name);
            self.receive(
                ["Lodos Mağaza".into(), "Lodos Store".into()],
                [format!("{name} evindeki masaya bırakıldı. Işıklarını laptoptan ayarlayabilirsin."), format!("{name} has been left on your desk. Set its lights from the laptop.")],
                None,
            );
        }
        if !self.rig.owned.at(HEADSET) {
            self.rig.worn = false;
        }
    }
    /// Buys a vehicle from the listings and has it left at the kerb nearest to the player.
    pub fn buy_car(&mut self, kind: usize, price: i64, colour: usize, plate: u32) -> [&'static str; 2] {
        if self.me.money < price {
            return ["Bakiyen yetmiyor.", "Your balance is too low."];
        }
        let near = self.room.as_ref().map_or(self.me.pos, |r| r.building.door_pos()).xz();
        let (p, yaw) = self.kerb(near);
        self.cars.retain(|c| c.role == Role::Player || (c.car.pos.xz() - p).len() > 5.5);
        let i = self.add_car(kind, p.at(self.world.height(p)), yaw, Role::Loose, 1);
        let h = cars::COLORS.at(colour);
        let Some(u) = self.cars.get_mut(i) else { return ["İlan yayından kalkmış.", "The listing is gone."] };
        u.touched = true;
        u.car.livery = 0;
        u.car.plate = plate;
        u.car.bed = Bed::new(Form::of(kind, plate));
        u.car.tint = [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 0.86];
        self.last_car = u.car.id;
        self.me.money -= price;
        let name = crate::lorry::title(kind, Form::of(kind, plate));
        self.cell.why = Some([format!("Rıhtım İlan · {name}"), format!("Rıhtım Listings · {name}")]);
        audio::ui(Snd::Cash);
        ["Satın alındı, kapının önünde.", "Bought. It's parked outside."]
    }
    pub fn save_rig(&self, m: &mut BTreeMap<String, String>) {
        let r = &self.rig;
        let join = |v: &[f32]| v.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        m.insert("rig_owned".into(), join(&r.owned.map(f32::from)));
        m.insert("rig_orders".into(), r.orders.iter().map(|o| format!("{} {}", o.0, o.1)).collect::<Vec<_>>().join(" "));
        m.insert(
            "rig".into(),
            join(&[f32::from(r.worn), r.glow as f32, r.hue, r.pace, r.level, f32::from(r.lit), f32::from(r.dark), r.wall as f32, r.tone as f32, r.best[0] as f32, r.best[1] as f32]),
        );
        let [a, b, c] = r.tints.map(|t| t as f32);
        m.insert("rig_look".into(), join(&[r.theme as f32, f32::from(r.glass), f32::from(r.compact), a, b, c]));
        let [a, b, c, d, e] = r.board.map(|v| v as f32);
        m.insert("rig_board".into(), join(&[r.ring as f32, a, b, c, d, e]));
        m.insert("rig_race".into(), join(&[r.lap[0], r.wins as f32, r.lap[1]]));
        m.insert("rig_photo".into(), r.photo.clone());
    }
    pub fn load_rig(&mut self, m: &BTreeMap<String, String>) {
        let mut r = Rig::default();
        for (o, v) in r.owned.iter_mut().zip(crate::config::list(m, "rig_owned")) {
            *o = v > 0.5;
        }
        r.orders = crate::config::list(m, "rig_orders").as_chunks::<2>().0.iter().map(|v| (v[0] as usize, v[1])).filter(|o| o.0 < GEAR.len()).collect();
        if let [worn, glow, hue, pace, level, lit, dark, wall, tone, mines, snake] = crate::config::list(m, "rig")[..] {
            (r.worn, r.lit, r.dark) = (worn > 0.5, lit > 0.5, dark > 0.5);
            (r.glow, r.wall, r.tone) = ((glow as usize).min(GLOWS.len() - 1), wall as usize, tone as usize);
            (r.hue, r.pace, r.level) = (hue.clamp(0.0, 1.0), pace.clamp(0.0, 1.0), level.clamp(0.0, 1.0));
            r.best = [mines as u32, snake as u32];
        }
        if let [theme, glass, compact, a, b, c] = crate::config::list(m, "rig_look")[..] {
            (r.theme, r.glass, r.compact) = ((theme as usize).min(2), glass > 0.5, compact > 0.5);
            r.tints = [a, b, c].map(|t| t as usize);
        } else if r.dark {
            r.theme = 1;
        }
        if let [ring, kept @ ..] = &crate::config::list(m, "rig_board")[..] {
            r.ring = (*ring as usize).min(RINGS.len() - 1);
            for (k, (o, v)) in r.board.iter_mut().zip(kept).enumerate() {
                *o = boot::allowed(k, *v as usize);
            }
        }
        if let [lap, wins, rest @ ..] = &crate::config::list(m, "rig_race")[..] {
            (r.lap, r.wins) = ([lap.max(0.0), rest.first().map_or(0.0, |l| l.max(0.0))], *wins as u32);
        }
        r.photo = m.get("rig_photo").cloned().unwrap_or_default();
        self.rig = r;
    }
    pub fn laptop_label(&self) -> &'static str {
        if self.own_room() { tr("Laptopu aç", "Use the laptop") } else { tr("Laptop (senin değil)", "Laptop (not yours)") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_light_stays_in_range() {
        let mut r = Rig { level: 1.0, ..Rig::default() };
        r.strike('g');
        for k in 0..GLOWS.len() {
            r.glow = k;
            for _ in 0..40 {
                r.step(0.3, 0.03);
                for i in 0..CELLS[0] {
                    for j in 0..CELLS[1] {
                        let c = r.light(i, j);
                        assert!([c.x, c.y, c.z].iter().all(|v| (0.0..=1.01).contains(v)), "{k}: {c:?}");
                    }
                }
            }
        }
        r.lit = false;
        assert!(r.light(3, 1).len() < 1e-6);
    }
}
