//! What hangs in the windows: tulle with heavy curtains, blackout cloth, zebra blinds and slats indoors, roller shutters on closed shops.
use crate::audio::{self, Snd};
use crate::city::{Building, Use};
use crate::config::{self, Act, Input, Settings};
use crate::game::Game;
use crate::interior::{Fit, Interior};
use crate::math::*;
use crate::mesh::{Mesh, Shared, shade};
use crate::phys;
use crate::render::{Daylight, Env, Object, Pane, Scene};
use crate::tex;
use crate::ui::tr;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

pub struct Cloth {
    pub name: [&'static str; 2],
    pub about: [&'static str; 2],
    pub price: i64,
    base: [u8; 4],
    trim: [u8; 4],
    weave: Weave,
}
#[derive(Clone, Copy, PartialEq)]
enum Weave {
    Plain,
    Stripes,
    /// A wide band along the hem.
    Hem,
}
pub const CLOTHS: [Cloth; 5] = [
    Cloth {
        name: ["Kum keten perde", "Sand linen curtains"],
        about: ["Düz dokuma, evin bütün pencerelerine", "Plain weave, for every window at home"],
        price: 380,
        base: [206, 188, 154, 10],
        trim: [206, 188, 154, 10],
        weave: Weave::Plain,
    },
    Cloth {
        name: ["Çam yeşili kadife perde", "Pine velvet curtains"],
        about: ["Ağır kadife, yere kadar iner", "Heavy velvet, down to the floor"],
        price: 620,
        base: [44, 78, 62, 10],
        trim: [44, 78, 62, 10],
        weave: Weave::Plain,
    },
    Cloth {
        name: ["Kiremit bordürlü perde", "Brick hem curtains"],
        about: ["Krem kumaş, altında kiremit bant", "Cream cloth with a brick band below"],
        price: 450,
        base: [218, 204, 176, 10],
        trim: [164, 78, 52, 10],
        weave: Weave::Hem,
    },
    Cloth {
        name: ["Mavi çizgili perde", "Blue stripe curtains"],
        about: ["Kalın mavi ve kırık beyaz çizgi", "Broad stripes in blue and off-white"],
        price: 420,
        base: [222, 220, 210, 10],
        trim: [74, 104, 138, 10],
        weave: Weave::Stripes,
    },
    Cloth {
        name: ["Kömür karartma perdesi", "Charcoal blackout curtains"],
        about: ["Sıkı dokuma, sabah güneşini keser", "Close weave that stops the morning sun"],
        price: 540,
        base: [70, 72, 80, 10],
        trim: [70, 72, 80, 10],
        weave: Weave::Plain,
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Bare,
    /// Tulle against the glass and heavy curtains before it.
    Heavy,
    Blackout,
    Zebra,
    Slats,
}
const KINDS: [Kind; 5] = [Kind::Bare, Kind::Heavy, Kind::Blackout, Kind::Zebra, Kind::Slats];
pub const SHEER: usize = 0;
pub const MAIN: usize = 1;
/// How far the rail runs past the window, and how wide a drawn-back curtain is.
const PAST: f32 = 0.28;
const GATHERED: f32 = 0.27;
/// Share of the way covered in a second.
const PACE: f32 = 0.62;
/// Hours in which the house is open to the day.
const DAY: [f32; 2] = [7.2, 19.4];
const LATE: f32 = 22.5;

/// How far both layers are drawn and the hour a hand last touched them.
type Stand = ([f32; 2], f32);
/// How a window was left: both layers, its kind, the light behind it and the hour a hand last touched it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Left {
    pub at: [f32; 2],
    pub kind: Kind,
    pub lit: bool,
    pub hour: f32,
}
pub type Key = (u32, u32, u32);

pub struct Drape {
    pub kind: Kind,
    /// Which bay of the front it closes.
    pub bay: u32,
    /// Sides, sill and lintel in the frame of the building.
    pub hole: [f32; 4],
    z: f32,
    /// Sides and depth of the room behind it.
    room: [f32; 3],
    own: [u8; 4],
    style: Option<usize>,
    pub at: [f32; 2],
    goal: [f32; 2],
    /// Which way each layer was last drawn, so that a second tug takes it back.
    shutting: [bool; 2],
    pub touched: f32,
    sway: f32,
    clock: f32,
    solid: Option<Shared>,
    sheer: Option<Shared>,
}
impl Drape {
    pub fn new(bay: u32, hole: [f32; 4], z: f32, own: [u8; 4], kind: Kind) -> Self {
        Self {
            kind,
            bay,
            hole,
            z,
            room: [f32::MIN, f32::MAX, f32::MIN],
            own,
            style: None,
            at: [1.0, 0.0],
            goal: [1.0, 0.0],
            shutting: [true, false],
            touched: -1.0,
            sway: 0.0,
            clock: 0.0,
            solid: None,
            sheer: None,
        }
    }
    fn mid(&self) -> f32 {
        (self.hole[0] + self.hole[1]) * 0.5
    }
    fn top(&self) -> f32 {
        self.hole[3] + 0.16
    }
    /// Inner edge of the left curtain of a layer.
    fn edge(&self, layer: usize) -> f32 {
        let from = self.hole[0] - PAST;
        from + lerp(GATHERED, self.mid() - from + 0.012, self.at.at(layer))
    }
    /// The part of the window nothing covers.
    fn gap(&self) -> [f32; 4] {
        let [x0, x1, y0, y1] = self.hole;
        match self.kind {
            Kind::Heavy | Kind::Blackout => {
                let lead = (self.edge(MAIN) - x0).max(0.0);
                [x0 + lead, x1 - lead, y0, y1]
            }
            Kind::Zebra => [x0, x1, y0, lerp(y1 - 0.1, y0, self.at[MAIN]).max(y0)],
            _ => self.hole,
        }
    }
    /// The part one can look out through, tulle and slats included.
    pub fn outlook(&self) -> Option<[f32; 4]> {
        let g = if matches!(self.kind, Kind::Heavy | Kind::Blackout) { self.gap() } else { self.hole };
        (g[1] - g[0] > 0.01).then_some(g)
    }
    /// How much of the sun gets through what the gap still has before it.
    fn clear(&self) -> f32 {
        match self.kind {
            Kind::Heavy => {
                let [x0, x1, ..] = self.hole;
                1.0 - 0.66 * ((self.edge(SHEER) - x0) / ((x1 - x0) * 0.5)).clamp(0.0, 1.0)
            }
            Kind::Slats => 1.0 - 0.4 * (self.at[MAIN] / 0.6).min(1.0) - 0.57 * smooth(0.6, 1.0, self.at[MAIN]),
            _ => 1.0,
        }
    }
    /// The same for the light of the sky, which cloth scatters into the room and slats turn away.
    fn soft(&self) -> f32 {
        let least = if self.kind == Kind::Slats { 0.05 } else { 0.4 };
        least + (1.0 - least) * self.clear()
    }
    /// Share of the daylight that reaches the room, 0..1.
    pub fn open(&self) -> f32 {
        let [x0, x1, y0, y1] = self.hole;
        let [a, b, c, d] = self.gap();
        let bare = ((b - a).max(0.0) * (d - c).max(0.0)) / ((x1 - x0) * (y1 - y0)).max(0.01);
        let through = match self.kind {
            Kind::Heavy => 0.12,
            Kind::Zebra => 0.4,
            _ => 0.0,
        };
        bare * self.soft() + (1.0 - bare) * through
    }
    pub fn dark(&self) -> bool {
        self.kind == Kind::Blackout && self.at[MAIN] > 0.93
    }
    fn moving(&self) -> bool {
        self.at != self.goal
    }
    /// Where a hand takes hold of it, in the frame of the building.
    fn handle(&self, layer: usize, x: f32) -> V3 {
        let side = if x < self.mid() { 1.0 } else { -1.0 };
        match self.kind {
            Kind::Zebra | Kind::Slats => v3(self.hole[1] + 0.05, self.hole[2] + 0.42 + 0.1 * (self.at[MAIN] * 26.0).sin(), self.z - 0.14),
            _ => {
                let e = self.edge(layer);
                v3(if side > 0.0 { e } else { self.mid() * 2.0 - e }, 1.32, self.z - if layer == MAIN { 0.2 } else { 0.13 })
            }
        }
    }
    fn step(&mut self, dt: f32, brushed: bool, wind: f32) {
        self.clock += dt;
        let before = self.at;
        for (a, g) in self.at.iter_mut().zip(self.goal) {
            *a = approach(*a, g, dt * PACE);
        }
        let hangs = matches!(self.kind, Kind::Heavy | Kind::Blackout);
        if hangs && (before != self.at || brushed) {
            self.sway = (self.sway + dt * 0.3).min(0.05);
        }
        self.sway = (self.sway * (-1.5 * dt).exp()).max(if hangs { wind } else { 0.0 });
        if before != self.at || self.sway > 0.0015 {
            self.build();
        }
    }
    fn colors(&self) -> (Weave, [u8; 4], [u8; 4]) {
        let k = if self.kind == Kind::Blackout { 0.62 } else { 1.0 };
        let c = self.style.and_then(|s| CLOTHS.get(s));
        c.map_or((Weave::Plain, shade(self.own, k), shade(self.own, k)), |c| (c.weave, shade(c.base, k), shade(c.trim, k)))
    }
    fn build(&mut self) {
        let (mut solid, mut sheer) = (Mesh::default(), Mesh::default());
        let [x0, x1, y0, y1] = self.hole;
        let (top, mid) = (self.top(), self.mid());
        match self.kind {
            Kind::Bare => {}
            Kind::Heavy | Kind::Blackout => {
                let rod = |m: &mut Mesh, z: f32, r: f32, col: [u8; 4]| {
                    m.tube(tex::FLAT, &[(v3(x0 - PAST - 0.05, top, z), r), (v3(x1 + PAST + 0.05, top, z), r)], 8, col, true);
                    for x in [x0 - PAST - 0.05, x1 + PAST + 0.05] {
                        let s = if x < mid { -1.0 } else { 1.0 };
                        m.tube(tex::FLAT, &[(v3(x, top, z), r), (v3(x + s * 0.012, top, z), r * 2.1), (v3(x + s * 0.04, top, z), r * 1.9), (v3(x + s * 0.052, top, z), 0.0)], 10, col, false);
                        m.tube(tex::FLAT, &[(v3(x - s * 0.06, top, z), 0.007), (v3(x - s * 0.06, top, self.z), 0.007)], 6, col, false);
                    }
                };
                let (weave, base, trim) = self.colors();
                rod(&mut solid, self.z - 0.19, 0.013, [92, 62, 42, 120]);
                let hang = |at: usize, z: f32, y: [f32; 2], len: f32, folds: f32, col: ([u8; 4], [u8; 4], Weave)| {
                    let half = mid - (x0 - PAST);
                    let e = self.edge(at);
                    [(x0 - PAST, e), (x1 + PAST, mid * 2.0 - e)].map(|(from, to)| Fall { from, to, z, y, cloth: half * len, folds, col, sway: self.sway, clock: self.clock })
                };
                if self.kind == Kind::Heavy {
                    rod(&mut solid, self.z - 0.12, 0.006, [214, 212, 206, 160]);
                    let white = [236, 235, 230, 10];
                    for f in hang(SHEER, self.z - 0.12, [0.1, top - 0.012], 1.35, 13.0, (white, white, Weave::Plain)) {
                        f.mesh(&mut sheer, 5);
                    }
                }
                for f in hang(MAIN, self.z - 0.19, [0.045, top - 0.03], 1.62, 8.0, (base, trim, weave)) {
                    f.mesh(&mut solid, 7);
                    f.rings(&mut solid, top);
                }
            }
            Kind::Zebra => {
                let z = self.z - 0.07;
                let low = lerp(top - 0.13, y0 - 0.06, self.at[MAIN]);
                let roll = 0.03 + 0.016 * (1.0 - self.at[MAIN]);
                solid.tube(tex::FLAT, &[(v3(x0 - 0.05, top - 0.03, z), roll), (v3(x1 + 0.05, top - 0.03, z), roll)], 14, [222, 216, 202, 40], true);
                let (mut y, mut k) = (low + 0.02, 0u32);
                while y < top - 0.04 {
                    let next = (y + 0.075).min(top - 0.03);
                    let q = [v3(x0 - 0.04, y, z - 0.03), v3(x1 + 0.04, y, z - 0.03), v3(x1 + 0.04, next, z - 0.03), v3(x0 - 0.04, next, z - 0.03)];
                    let m = if k.is_multiple_of(2) { &mut solid } else { &mut sheer };
                    both(m, q, [214, 206, 190, 20]);
                    (y, k) = (next, k + 1);
                }
                solid.tube(tex::FLAT, &[(v3(x0 - 0.045, low, z - 0.03), 0.013), (v3(x1 + 0.045, low, z - 0.03), 0.013)], 8, [196, 190, 178, 120], true);
                chain(&mut solid, x1 + 0.05, [y0 - 0.1, top - 0.03], z, self.at[MAIN]);
            }
            Kind::Slats => {
                let z = self.z - 0.075;
                let col = [214, 214, 208, 150];
                solid.boxed(tex::FLAT, Xf::at(v3(mid, y1 + 0.02, z)), v3((x1 - x0) * 0.5 + 0.03, 0.028, 0.03), 1.0, col);
                let n = ((y1 - y0 + 0.04) / 0.048) as i32;
                let (down, tilt) = ((self.at[MAIN] / 0.6).min(1.0), lerp(0.12, 1.32, smooth(0.6, 1.0, self.at[MAIN])));
                let floor = lerp(y1 - 0.03 - n as f32 * 0.0035, y0 - 0.02, down);
                let (s, c) = tilt.sin_cos();
                for k in 0..n {
                    // Slats not yet let out lie on the bottom rail.
                    let y = (y1 - 0.02 - k as f32 * 0.048).max(floor + (n - k) as f32 * 0.0035);
                    let e = v3(0.0, s * 0.0255, c * 0.0255);
                    let bow = v3(0.0, c * 0.003, -s * 0.003);
                    let p = |x: f32, o: V3| v3(x, y, z) + o;
                    both(&mut solid, [p(x0 - 0.02, -e), p(x1 + 0.02, -e), p(x1 + 0.02, bow), p(x0 - 0.02, bow)], shade(col, 0.72));
                    both(&mut solid, [p(x0 - 0.02, bow), p(x1 + 0.02, bow), p(x1 + 0.02, e), p(x0 - 0.02, e)], col);
                }
                solid.boxed(tex::FLAT, Xf::at(v3(mid, floor - 0.004, z)), v3((x1 - x0) * 0.5 + 0.02, 0.008, 0.022), 1.0, col);
                for x in [x0 + 0.14, x1 - 0.14] {
                    solid.tube(tex::FLAT, &[(v3(x, floor, z - 0.027), 0.0016), (v3(x, y1, z - 0.027), 0.0016)], 4, col, false);
                }
                chain(&mut solid, x1 + 0.05, [y0 - 0.05, y1], z, self.at[MAIN]);
            }
        }
        let up = |m: Mesh| (!m.verts.is_empty()).then(|| Rc::new(m.upload()));
        (self.solid, self.sheer) = (up(solid), up(sheer));
    }
    pub fn draw(&self, frame: Xf, out: &mut Vec<Object>, sheer: &mut Vec<Object>, day: f32) {
        let glow = match self.kind {
            Kind::Heavy => 0.16,
            Kind::Zebra => 0.22,
            Kind::Slats => 0.07,
            _ => 0.0,
        };
        let push = |list: &mut Vec<Object>, m: &Option<Shared>, emissive: f32| {
            if let Some(m) = m {
                list.push(Object { mesh: m.clone(), xf: frame, tint: [1.0; 4], shadow: false, emissive });
            }
        };
        push(out, &self.solid, glow * day);
        push(sheer, &self.sheer, (1.0 - 0.85 * self.at[MAIN]) * day);
    }
}
/// One curtain hanging between two points of its rail.
struct Fall {
    from: f32,
    to: f32,
    z: f32,
    y: [f32; 2],
    /// Width of the cloth laid flat: what the folds have to take up.
    cloth: f32,
    folds: f32,
    col: ([u8; 4], [u8; 4], Weave),
    sway: f32,
    clock: f32,
}
impl Fall {
    fn spot(&self, u: f32, v: f32) -> V3 {
        let wide = (self.to - self.from).abs();
        let deep = ((self.cloth * self.cloth - wide * wide).max(0.0).sqrt() / (self.folds * 4.0)).min(0.055).min(wide / self.folds * 0.5);
        let turn = u * self.folds * TAU;
        // Pinched at the rail, fuller below; the free edge lags a little.
        let fold = turn.sin() * deep * (0.55 + 0.45 * smooth(0.0, 0.35, v));
        let wave = self.sway * v * v * ((u * 4.0 - self.clock * 3.1 + v * 1.3).sin() + 0.4 * (u * 9.0 + self.clock * 4.7).sin());
        v3(lerp(self.from, self.to, u) + (self.to - self.from).signum() * self.sway * 0.5 * v * v * (self.clock * 2.6).sin(), lerp(self.y[1], self.y[0], v), self.z - fold - wave)
    }
    fn mesh(&self, m: &mut Mesh, rows: i32) {
        let cols = (self.folds * 8.0) as i32;
        let (base, trim, weave) = self.col;
        let flip = self.to < self.from;
        for side in [-1.0, 1.0] {
            let start = m.verts.len() as u32;
            for j in 0..=rows {
                for i in 0..=cols {
                    let (u, v) = (i as f32 / cols as f32, j as f32 / rows as f32);
                    let p = self.spot(u, v);
                    let across = self.spot(u + 0.006, v) - self.spot(u - 0.006, v);
                    let n = across.cross(UP).norm();
                    let n = if n.z * side < 0.0 { -n } else { n };
                    let col = match weave {
                        Weave::Stripes if (u * self.folds * 0.5).fract() < 0.5 => trim,
                        Weave::Hem if j == rows => trim,
                        _ => base,
                    };
                    let hollow = 0.74 + 0.26 * (u * self.folds * TAU).sin() * -side;
                    m.vert(p, n, [u * self.cloth * 2.0, v * 4.0], shade(col, 0.82 + 0.18 * hollow), hollow);
                }
            }
            let row = cols as u32 + 1;
            for j in 0..rows as u32 {
                for i in 0..cols as u32 {
                    let a = start + j * row + i;
                    let (b, c, d) = (a + 1, a + row, a + row + 1);
                    if (side > 0.0) == flip {
                        m.tri(tex::FABRIC, [a, b, d]);
                        m.tri(tex::FABRIC, [a, d, c]);
                    } else {
                        m.tri(tex::FABRIC, [a, d, b]);
                        m.tri(tex::FABRIC, [a, c, d]);
                    }
                }
            }
        }
    }
    fn rings(&self, m: &mut Mesh, top: f32) {
        for k in 0..self.folds as i32 {
            let x = lerp(self.from, self.to, (k as f32 + 0.25) / self.folds);
            let path: Vec<(V3, f32)> = (0..=10).map(|i| (i as f32 / 10.0 * TAU).sin_cos()).map(|(s, c)| (v3(x, top - 0.008 + s * 0.022, self.z + c * 0.022), 0.0032)).collect();
            m.tube(tex::FLAT, &path, 4, [168, 146, 104, 190], false);
        }
    }
}
fn both(m: &mut Mesh, q: [V3; 4], col: [u8; 4]) {
    m.quad(tex::FLAT, q, [[0.0; 2]; 4], col);
    m.quad(tex::FLAT, [q[1], q[0], q[3], q[2]], [[0.0; 2]; 4], col);
}
/// The loop of beads beside a blind; the beads travel with it.
fn chain(m: &mut Mesh, x: f32, y: [f32; 2], z: f32, at: f32) {
    let col = [226, 224, 216, 150];
    for (k, dz) in [-0.045, -0.02].into_iter().enumerate() {
        m.tube(tex::FLAT, &[(v3(x, y[0], z + dz), 0.0013), (v3(x, y[1], z + dz), 0.0013)], 4, col, false);
        let shift = (at * 40.0).fract() * if k == 0 { 1.0 } else { -1.0 };
        for i in 1..((y[1] - y[0]) / 0.05) as i32 {
            m.boxed(tex::FLAT, Xf::at(v3(x, y[0] + (i as f32 + shift * 0.5) * 0.05, z + dz)), v3(0.0034, 0.0034, 0.0034), 1.0, col);
        }
    }
}

/// How a window stands at an hour when nobody has touched it; `early` moves the household's day.
fn usual(kind: Kind, hour: f32, early: f32) -> [f32; 2] {
    let shut = |from: f32, to: f32| f32::from(!(from - early..to).contains(&hour));
    match kind {
        Kind::Bare => [0.0, 0.0],
        Kind::Heavy => [1.0, shut(DAY[0], DAY[1])],
        Kind::Blackout => [0.0, shut(DAY[0] + 0.2, LATE)],
        Kind::Zebra => [0.0, if shut(DAY[0], DAY[1]) > 0.5 { 1.0 } else { 0.3 }],
        Kind::Slats => [0.0, if shut(8.0, 19.0) > 0.5 { 1.0 } else { 0.55 }],
    }
}
/// Whether the household has gone through a morning or an evening since the hour `since`.
fn rounds_passed(since: f32, now: f32) -> bool {
    // Nobody undoes within two hours what he has just done.
    let count = |h: f32, at: f32| ((h - at) / 24.0).floor();
    [DAY[0], DAY[1], LATE].iter().any(|t| count(now, *t) > count(since + 2.0, *t))
}

impl Interior {
    /// Gives every window what suits its room, once the furniture stands.
    pub fn hang(&mut self, style: Option<usize>, state: &dyn Fn(&Drape) -> Option<Stand>, (hour, own): (f32, bool)) {
        let id = self.building.id;
        let small = id % 4 == 1 && self.size.x < 11.0;
        // Some neighbours are up before the sun, others sleep in.
        let early = if own { 0.0 } else { [0.0, 0.6, -1.3, -2.4, 0.3].at((hash(id ^ self.floor) % 5) as usize) };
        let bed: Vec<V3> = self.fixtures.iter().filter(|f| matches!(f.kind, Fit::Bed | Fit::Tower)).map(|f| f.pos).collect();
        let mut drapes = std::mem::take(&mut self.drapes);
        let mut before: Option<(f32, [u8; 4])> = None;
        for d in &mut drapes {
            d.room = self.behind(d.mid(), d.z);
            // One room, one cloth.
            d.own = before.filter(|b| b.0 == d.room[0]).map_or(d.own, |b| b.1);
            before = Some((d.room[0], d.own));
            let [a, b, c] = d.room;
            if d.kind == Kind::Heavy {
                if bed.iter().any(|p| p.x > a && p.x < b && p.z > c) {
                    d.kind = Kind::Blackout;
                } else if small && style.is_none() {
                    d.kind = Kind::Zebra;
                }
            }
            d.style = style;
            (d.at, d.touched) = state(d).unwrap_or((usual(d.kind, hour, early), -1.0));
            d.goal = d.at;
            d.build();
        }
        self.drapes = drapes;
    }
    /// The drape he stands before and looks at, and which of its layers.
    pub fn window(&self, p: V3, look: V3) -> Option<(usize, usize)> {
        let (l, d) = (self.frame.inv_point(p), self.frame.inv_dir(look));
        if d.z < 0.62 || l.y.abs() > 0.5 {
            return None;
        }
        self.drapes.iter().enumerate().find_map(|(i, w)| {
            let away = w.z - l.z;
            if w.kind == Kind::Bare || !(0.0..1.35).contains(&away) || l.x < w.hole[0] - 0.4 || l.x > w.hole[1] + 0.4 {
                return None;
            }
            // Eyes on the middle mean the tulle, eyes on the side the curtain drawn back there.
            let aim = l.x + d.x / d.z * away;
            let tulle = w.kind == Kind::Heavy && w.at[MAIN] < 0.4 && (aim - w.mid()).abs() < (w.hole[1] - w.hole[0]) * 0.27;
            Some((i, if tulle { SHEER } else { MAIN }))
        })
    }
    /// Daylight through every window, for the shader; `clear` tells whether the sun reaches a pane.
    fn daylight(&self, eye: V3, e: &Env, clear: &dyn Fn(V3) -> bool) -> Option<Daylight> {
        let front = self.drapes.first()?.z;
        let mut near: Vec<&Drape> = self.drapes.iter().collect();
        let l = self.frame.inv_point(eye);
        near.sort_by(|a, b| (a.mid() - l.x).abs().total_cmp(&(b.mid() - l.x).abs()));
        let panes = near
            .iter()
            .map(|d| {
                let same: Vec<f32> = self.drapes.iter().filter(|o| o.room[0] == d.room[0]).map(Drape::open).collect();
                let open = same.iter().sum::<f32>() / same.len().max(1) as f32;
                let gap = d.gap();
                let shown = gap[1] - gap[0] > 0.02 && gap[3] - gap[2] > 0.02;
                let c = self.frame.point(v3(d.mid(), (d.hole[2] + d.hole[3]) * 0.5, d.z + 0.6));
                let faces = self.frame.z.dot(e.sun) > 0.03 && e.sun.y > 0.0;
                let sky = if shown { d.soft() } else { 0.0 };
                Pane { gap, room: d.room, sun: if shown && faces && clear(c) { d.clear() } else { 0.0 }, sky, open: lerp(open, 1.0, e.night) }
            })
            .collect();
        Some(Daylight { frame: self.frame, front, panes })
    }
    pub fn stir(&mut self, people: &[V3], wind: f32, dt: f32) {
        let frame = self.frame;
        for d in &mut self.drapes {
            let brushed = people.iter().any(|p| {
                let l = frame.inv_point(*p);
                d.z - l.z < 0.75 && l.x > d.hole[0] - 0.5 && l.x < d.hole[1] + 0.5
            });
            // Only somebody on the move sets the cloth swinging.
            let moved = brushed && people.first() != self.stood.as_ref();
            d.step(dt, moved, wind);
        }
        self.stood = people.first().copied();
    }
}

/// His hand on a curtain: which one, which layer, and how long the key has been down.
pub struct Pull {
    drape: usize,
    layer: usize,
    held: f32,
    free: bool,
}
#[derive(Default)]
pub struct Drapes {
    pub left: BTreeMap<Key, Left>,
    pub owned: [bool; CLOTHS.len()],
    pub style: Option<usize>,
    pull: Option<Pull>,
    /// Shutters by building, cut to the front they close.
    shutters: HashMap<u32, Shared>,
    /// Curtains of his flats as the street sees them.
    outside: Option<(u64, Vec<Outside>)>,
}
struct Outside {
    mesh: Shared,
    xf: Xf,
    glow: f32,
}

impl Game {
    /// Windows of a floor just fitted out, the way they were left.
    pub fn hang_drapes(&self, r: &mut Interior) {
        let (b, floor) = (r.building.id, r.floor);
        let mine = self.homes.contains(&r.home);
        let kept = self.homes.first() == Some(&r.home) && self.married();
        let now = self.hours();
        let state = |d: &Drape| {
            let l = self.drapes.left.get(&(b, floor, d.bay)).filter(|l| l.hour >= 0.0)?;
            (!kept || !rounds_passed(l.hour, now)).then_some((l.at, l.hour))
        };
        r.hang(self.drapes.style.filter(|_| mine), &state, (self.hour, mine));
    }
    /// Notes how the windows of his own flat stand, for the street and for the next visit.
    pub fn leave_drapes(&mut self) {
        let now = self.drapes_now();
        if !now.is_empty() {
            self.drapes.left.extend(now);
            self.drapes.outside = None;
        }
    }
    /// The windows of the room he is in, if it is his.
    fn drapes_now(&self) -> Vec<((u32, u32, u32), Left)> {
        let Some(r) = self.room.as_ref().filter(|r| self.homes.contains(&r.building.id)) else { return Vec::new() };
        let lit = |d: &Drape| r.fixtures.iter().any(|f| f.kind == Fit::Light && f.on && f.lamp.x > d.room[0] && f.lamp.x < d.room[1] && f.lamp.z > d.room[2]);
        let hung = r.drapes.iter().filter(|d| d.kind != Kind::Bare);
        hung.map(|d| ((r.building.id, r.floor, d.bay), Left { at: d.goal, kind: d.kind, lit: lit(d), hour: d.touched })).collect()
    }
    /// Drawing the curtain he looks at: a tap goes all the way, a held key stops where it is let go.
    pub fn draw_curtain(&mut self, key: &str, hit: bool) -> bool {
        let look = heading(self.me.look.x);
        let Some(r) = &self.room else { return false };
        let Some((i, layer)) = r.window(self.me.pos, look) else { return false };
        // A switch or a chair straight ahead comes first.
        let taken = r.nearest(self.me.pos, look).and_then(|i| r.fixtures.get(i)).is_some_and(|f| {
            let d = (r.frame.point(f.pos) - self.me.pos).xz();
            d.len() < 1.0 && d.norm().dot(look.xz()) > 0.93
        });
        if taken {
            return false;
        }
        let Some(d) = r.drapes.get(i) else { return false };
        let at = d.at.at(layer);
        let shut = at > 0.98 || at > 0.02 && d.shutting.at(layer);
        let what = match (d.kind, layer) {
            (Kind::Heavy, SHEER) => ["Tül", "Tulle"],
            (Kind::Zebra, _) => ["Stor", "Blind"],
            (Kind::Slats, _) => ["Jaluzi", "Slats"],
            _ => ["Perde", "Curtains"],
        };
        let act = if shut { tr("aç", "open") } else { tr("kapat", "close") };
        self.prompt = Some(format!("{key}  {}: {act}", tr(what[0], what[1])));
        if hit {
            if let Some(d) = self.room.as_mut().and_then(|r| r.drapes.get_mut(i)) {
                put(&mut d.goal, layer, f32::from(!shut));
                put(&mut d.shutting, layer, !shut);
                let (snd, at) = (d.sound(layer), d.handle(layer, 0.0));
                let at = self.room.as_ref().map_or(at, |r| r.frame.point(at));
                audio::play(snd, at, 0.75);
            }
            self.drapes.pull = Some(Pull { drape: i, layer, held: 0.0, free: false });
        }
        true
    }
    /// Another of the sets he owns, on every window of the flat.
    pub fn change_cloth(&mut self, input: &Input, set: &Settings) {
        let own: Vec<usize> = (0..CLOTHS.len()).filter(|k| self.drapes.owned.at(*k)).collect();
        let Some(r) = self.room.as_ref().filter(|r| !own.is_empty() && self.homes.contains(&r.building.id)) else { return };
        let Some((i, _)) = r.window(self.me.pos, heading(self.me.look.x)) else { return };
        if r.drapes.get(i).is_none_or(|d| d.kind == Kind::Slats) {
            return;
        }
        if let Some(p) = &mut self.prompt {
            *p = format!("{p}   ·   {}  {}", config::key_name(set.key(Act::Reload)), tr("Takımı değiştir", "Change the set"));
        }
        if input.pressed(set, Act::Reload) {
            let next = match self.drapes.style {
                None => own.first().copied(),
                Some(s) => own.iter().copied().find(|k| *k > s),
            };
            self.put_up(next);
        }
    }
    /// Hangs a set at home, or the curtains that were there before.
    pub fn put_up(&mut self, style: Option<usize>) {
        self.drapes.style = style;
        self.drapes.outside = None;
        if let Some(mut r) = self.room.take() {
            if self.homes.contains(&r.building.id) {
                let now: Vec<([f32; 2], f32)> = r.drapes.iter().map(|d| (d.goal, d.touched)).collect();
                for d in r.drapes.iter_mut().filter(|d| d.kind == Kind::Zebra) {
                    d.kind = Kind::Heavy;
                }
                let bays: Vec<u32> = r.drapes.iter().map(|d| d.bay).collect();
                r.hang(style, &|d| bays.iter().position(|b| *b == d.bay).and_then(|i| now.get(i)).copied(), (self.hour, true));
                audio::play(Snd::Cloth, self.me.pos, 0.8);
            }
            self.room = Some(r);
        }
    }
    /// The hand on the cloth, the cloth on its rail, and Defne's round in the morning and the evening.
    pub fn run_drapes(&mut self, input: &Input, set: &Settings, dt: f32) {
        let now = self.hours();
        let mut hold = 0.0;
        if let (Some(p), Some(r)) = (&mut self.drapes.pull, &mut self.room) {
            let me = r.frame.inv_point(self.me.pos);
            let frame = r.frame;
            if let Some(d) = r.drapes.get_mut(p.drape) {
                p.held += dt;
                if !p.free && !input.held(set, Act::Use) {
                    p.free = true;
                    if p.held > 0.32 {
                        let at = d.at.at(p.layer);
                        put(&mut d.goal, p.layer, at);
                    }
                }
                let h = d.handle(p.layer, me.x);
                let near = (h - me).xz().len() < 1.25;
                if near && d.moving() {
                    hold = 1.0;
                    let to = (frame.point(h) - self.me.pos).xz();
                    self.me.yaw = wrap_angle(self.me.yaw + wrap_angle(yaw_of(to.at(0.0)) - self.me.yaw) * (1.0 - (-9.0 * dt).exp()));
                    self.me.anim.reach = Xf::yaw(self.me.yaw, self.me.pos).inv_point(frame.point(h));
                }
                d.touched = now;
                if !d.moving() && p.free {
                    self.drapes.pull = None;
                    self.leave_drapes();
                }
            } else {
                self.drapes.pull = None;
            }
        } else {
            self.drapes.pull = None;
        }
        if hold <= 0.0 {
            hold = self.grips(dt);
        }
        self.me.anim.pull = approach(self.me.anim.pull, hold, dt * 4.5);
        self.mate_draws(now);
    }
    /// A window Defne would see to now: where she stands for it.
    pub fn window_chore(&self) -> Option<(V3, f32)> {
        let r = self.room.as_ref().filter(|_| self.at_home() && !self.sleep.on)?;
        let now = self.hours();
        let d = r.drapes.iter().find(|d| d.overdue(self.hour, now))?;
        let p = r.frame.point(v3(d.mid(), 0.0, d.z - 0.62));
        Some((r.slide(p, 0.25), yaw_of(r.frame.z)))
    }
    fn mate_draws(&mut self, now: f32) {
        let Some(at) = self.mate_at().filter(|_| !self.mate.with && self.at_home() && !self.sleep.on) else { return };
        let hour = self.hour;
        let Some(r) = &mut self.room else { return };
        let l = r.frame.inv_point(at);
        let frame = r.frame;
        for d in r.drapes.iter_mut().filter(|d| (d.mid() - l.x).abs() < 0.9 && d.z - l.z < 1.5) {
            if !d.moving() && d.overdue(hour, now) {
                d.goal = usual(d.kind, hour, 0.0);
                d.touched = -1.0;
                audio::play(d.sound(MAIN), frame.point(d.handle(MAIN, l.x)), 0.6);
            }
        }
    }
    /// How much better a night behind drawn blackout curtains rests.
    pub fn darkness(&self) -> f32 {
        let Some(r) = &self.room else { return 1.0 };
        let bed = |d: &&Drape| r.fixtures.iter().any(|f| f.kind == Fit::Bed && f.pos.x > d.room[0] && f.pos.x < d.room[1] && f.pos.z > d.room[2]);
        let mut all = r.drapes.iter().filter(bed).peekable();
        if all.peek().is_some() && all.all(Drape::dark) { 1.25 } else { 1.0 }
    }
    pub fn save_drapes(&self, m: &mut BTreeMap<String, String>) {
        let d = &self.drapes;
        let kind = |k: Kind| KINDS.iter().position(|x| *x == k).unwrap_or(0);
        let mut left = d.left.clone();
        left.extend(self.drapes_now());
        let rows = left.iter().map(|((b, f, i), l)| format!("{b},{f},{i},{:.2},{:.2},{},{},{:.2}", l.at[0], l.at[1], kind(l.kind), u8::from(l.lit), l.hour));
        m.insert("windows".into(), rows.collect::<Vec<_>>().join(" "));
        let owned = d.owned.iter().map(|o| u8::from(*o).to_string()).collect::<Vec<_>>().join(" ");
        m.insert("curtains".into(), format!("{} {owned}", d.style.map_or(0, |s| s + 1)));
    }
    pub fn load_drapes(&mut self, m: &BTreeMap<String, String>) {
        self.drapes = Drapes::default();
        for row in m.get("windows").into_iter().flat_map(|v| v.split_whitespace()) {
            let n: Vec<f64> = row.split(',').filter_map(|x| x.parse().ok()).collect();
            if let [b, f, i, s, h, k, lit, hour] = n[..] {
                let at = [s, h].map(|v| (v as f32).clamp(0.0, 1.0));
                self.drapes.left.insert((b as u32, f as u32, i as u32), Left { at, kind: KINDS.get(k as usize).copied().unwrap_or(Kind::Bare), lit: lit > 0.5, hour: hour as f32 });
            }
        }
        let n: Vec<usize> = m.get("curtains").map(|v| v.split_whitespace().filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
        for (o, v) in self.drapes.owned.iter_mut().zip(n.iter().skip(1)) {
            *o = *v == 1;
        }
        self.drapes.style = n.first().and_then(|s| s.checked_sub(1)).filter(|s| self.drapes.owned.at(*s));
    }

    /// Curtains and daylight of the room he is in.
    pub fn draw_windows(&self, s: &mut Scene) {
        let Some(r) = &self.room else { return };
        let day = (s.env.ambient.dot(v3(0.3, 0.6, 0.1)) * 1.5).min(1.0) * (1.0 - s.env.night);
        for d in &r.drapes {
            d.draw(r.frame, &mut s.indoor, &mut s.sheer, day);
        }
        s.daylight = r.daylight(self.cam.t, &s.env, &|p| phys::ray(&self.streamer, p, s.env.sun, 90.0).is_none());
    }
    /// Seen from the street: his own windows as he left them, and shutters down over closed shops.
    pub fn draw_fronts(&mut self, s: &mut Scene) {
        let eye = s.cam.t;
        let shut = |id: u32| shutter(self.hour, id);
        let mut list: Vec<(Building, f32)> = Vec::new();
        for b in self.streamer.around(eye.xz(), 1).flat_map(|t| &t.buildings).filter(|b| rolls(b.usage)) {
            let k = shut(b.id);
            let d = b.door_pos() - eye;
            if k > 0.0 && d.len() < 75.0 && (d.len() < 12.0 || d.dot(-s.cam.z) > 0.0) {
                list.push((*b, k));
            }
        }
        if self.drapes.shutters.len() > 80 {
            self.drapes.shutters.clear();
        }
        for (b, k) in list {
            let m = self.drapes.shutters.entry(b.id).or_insert_with(|| Rc::new(roller(&b).upload())).clone();
            let f = b.frame();
            s.objects.push(Object { mesh: m, xf: Xf { t: f.t + UP * TOP, ..f }.scaled(v3(1.0, k, 1.0)), tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
        let stamp = u64::from(self.day) * 96 + (self.hour * 4.0) as u64;
        if self.drapes.outside.as_ref().is_none_or(|o| o.0 != stamp) {
            self.drapes.outside = Some((stamp, self.outside(eye)));
        }
        for o in self.drapes.outside.iter().flat_map(|o| &o.1).filter(|o| (o.xf.t - eye).len() < 160.0) {
            s.objects.push(Object { mesh: o.mesh.clone(), xf: o.xf, tint: [1.0; 4], shadow: false, emissive: o.glow * s.env.night });
        }
    }
    fn outside(&self, eye: V3) -> Vec<Outside> {
        let kept = |b: u32| self.homes.first() == Some(&b) && self.married();
        let now = self.hours();
        let mut out = Vec::new();
        for b in self.streamer.around(eye.xz(), 2).flat_map(|t| &t.buildings).filter(|b| self.homes.contains(&b.id) || self.block.owned_in(b.id)) {
            let (n, f) = (b.bays(), b.frame());
            let bw = b.width() / n as f32;
            for ((_, floor, bay), l) in self.drapes.left.range((b.id, 0, 0)..=(b.id, u32::MAX, u32::MAX)) {
                let touched = l.hour >= 0.0 && !(kept(b.id) && rounds_passed(l.hour, now));
                let at = if touched { l.at } else { usual(l.kind, self.hour, 0.0) };
                let Some(y) = b.window_rows(*floor) else { continue };
                let x0 = *bay as f32 * bw;
                let [wl, wr] = b.window_sides();
                let hole = [x0 + bw * wl, x0 + bw * wr, y[0], y[1]];
                let z = if *floor > 0 { b.over } else { 0.0 } - 0.15;
                let mut d = Drape::new(*bay, hole, z, [150, 92, 74, 10], l.kind);
                (d.at, d.style) = (at, self.drapes.style);
                // Defne is home in the evening, so a lamp burns behind the cloth.
                let lit = l.lit || kept(b.id) && self.hour > 17.0 && self.hour < 23.5;
                for (m, glow) in d.facade(lit).into_iter().zip([if lit { 0.42 } else { 0.0 }, 0.0]) {
                    out.push(Outside { mesh: Rc::new(m.upload()), xf: f, glow });
                }
            }
            for (floor, bay, lit) in self.lit_windows(b) {
                let Some(y) = b.window_rows(floor) else { continue };
                let [wl, wr] = b.window_sides();
                let x0 = bay as f32 * bw;
                let kind = if hash(b.id ^ (floor << 8) ^ bay).is_multiple_of(3) { Kind::Slats } else { Kind::Heavy };
                let mut d = Drape::new(bay, [x0 + bw * wl, x0 + bw * wr, y[0], y[1]], b.over - 0.15, [150, 92, 74, 10], kind);
                d.at = usual(kind, self.hour, 0.0);
                for (m, glow) in d.facade(lit).into_iter().zip([if lit { 0.42 } else { 0.0 }, 0.0]) {
                    out.push(Outside { mesh: Rc::new(m.upload()), xf: f, glow });
                }
            }
        }
        out
    }
    #[cfg(feature = "probe")]
    pub fn probe_drape(&mut self, main: f32, sheer: f32, style: usize) {
        if style > 0 {
            put(&mut self.drapes.owned, style - 1, true);
            self.put_up(Some(style - 1));
        }
        let now = self.hours();
        let Some(r) = &mut self.room else { return };
        for d in &mut r.drapes {
            d.at = [sheer, main];
            (d.goal, d.touched) = (d.at, now);
            d.build();
            println!("  bay {} {:?} hole {:.2?} room {:.1?} open {:.2}", d.bay, d.kind, d.hole, d.room, d.open());
        }
    }
    /// The nearest home whose front faces the midday sun.
    #[cfg(feature = "probe")]
    pub fn probe_sunny(&mut self, small: bool) {
        let fits = |b: &Building| b.usage == Use::Home && b.floors > 2 && b.frame().z.z > 0.8 && (!small || b.id % 4 == 1 && b.width() < 11.0);
        let Some(b) = self.nearest_by(&fits) else { return };
        self.riding = None;
        self.open_floor(&b, 2, false);
    }
    /// Before his own house, some way back from the front.
    #[cfg(feature = "probe")]
    pub fn probe_facade(&mut self, back: f32) {
        let home = self.homes.first().copied();
        let Some(b) = self.nearest_by(&|b| home == Some(b.id)) else { return };
        self.leave_drapes();
        self.room = None;
        let f = b.frame();
        let p = f.point(v3(b.width() * 0.5, 0.0, back));
        self.me.pos = p.xz().at(self.world.ground(p.xz()).0);
        self.me.look = v2(yaw_of(-f.z), 0.22);
    }
    /// Puts him before a window.
    #[cfg(feature = "probe")]
    pub fn probe_window(&mut self, k: usize, [back, side, turn, pitch]: [f32; 4]) {
        let Some(r) = &self.room else { return };
        let Some(d) = r.drapes.get(k) else { return };
        println!("  front looks {:.2?}", r.frame.z);
        self.me.pos = r.frame.point(v3(d.mid() + side, 0.0, d.z - back));
        self.me.look = v2(yaw_of(r.frame.dir(v3(turn, 0.0, 1.0))), pitch);
        self.me.yaw = self.me.look.x;
    }
}
impl Drape {
    fn sound(&self, layer: usize) -> Snd {
        match self.kind {
            Kind::Zebra => Snd::Chain,
            Kind::Slats => Snd::Slats,
            _ if layer == SHEER => Snd::Cloth,
            _ => Snd::Rail,
        }
    }
    /// Whether the household would have it otherwise by now.
    fn overdue(&self, hour: f32, now: f32) -> bool {
        self.kind != Kind::Bare && (self.touched < 0.0 || rounds_passed(self.touched, now)) && self.goal != usual(self.kind, hour, 0.0)
    }
    /// Its flat likeness just before the glass, for the street.
    fn facade(&self, lit: bool) -> [Mesh; 2] {
        let mut out = [Mesh::default(), Mesh::default()];
        let [x0, x1, y0, y1] = self.hole;
        let (weave, base, trim) = self.colors();
        let strip = |m: &mut Mesh, a: f32, b: f32, y: [f32; 2], z: f32, col: [u8; 4], fold: f32| {
            let n = (((b - a) / 0.045) as i32).max(1);
            for i in 0..n {
                let x = |i: i32| lerp(a, b, i as f32 / n as f32);
                let c = if weave == Weave::Stripes && fold > 0.0 && i % 6 < 3 { trim } else { col };
                let k = 1.0 - fold * 0.5 * (1.0 + (i as f32 * 2.1).sin());
                m.quad(tex::FLAT, [v3(x(i), y[0], z), v3(x(i + 1), y[0], z), v3(x(i + 1), y[1], z), v3(x(i), y[1], z)], [[0.0; 2]; 4], shade(c, k));
            }
        };
        let m = &mut out[0];
        strip(m, x0, x1, [y0, y1], self.z, if lit { [206, 160, 104, 40] } else { [54, 50, 46, 200] }, 0.0);
        match self.kind {
            Kind::Heavy | Kind::Blackout => {
                let white = [206, 204, 198, 20];
                for (layer, col, z) in [(SHEER, white, 0.004), (MAIN, base, 0.008)] {
                    if layer == SHEER && self.kind == Kind::Blackout {
                        continue;
                    }
                    let w = (self.edge(layer) - x0).max(0.05).min(self.mid() - x0);
                    strip(m, x0, x0 + w, [y0, y1], self.z + z, col, 0.22);
                    strip(m, x1 - w, x1, [y0, y1], self.z + z, col, 0.22);
                }
            }
            Kind::Zebra | Kind::Slats => {
                let mut y = y1;
                let low = lerp(y1 - 0.1, y0, (self.at[MAIN] / if self.kind == Kind::Slats { 0.6 } else { 1.0 }).min(1.0));
                while y > low {
                    strip(m, x0, x1, [(y - 0.07).max(low), y - 0.01], self.z + 0.006, [206, 202, 192, 40], 0.0);
                    y -= 0.08;
                }
            }
            Kind::Bare => {}
        }
        // The window's own frame stays in front.
        for (a, b, c, d) in [(x0, x1, y0, y0 + 0.05), (x0, x1, y1 - 0.05, y1), (x0, x0 + 0.05, y0, y1), (x1 - 0.05, x1, y0, y1), (self.mid() - 0.03, self.mid() + 0.03, y0, y1)] {
            strip(&mut out[1], a, b, [c, d], self.z + 0.014, [206, 206, 198, 60], 0.0);
        }
        out
    }
}

/// Height the shutters roll down from.
const TOP: f32 = 3.04;
/// Shops that lock up at night.
fn rolls(u: Use) -> bool {
    u.is_shop() && !matches!(u, Use::Clinic | Use::Police | Use::Cafe | Use::Headman | Use::Post)
}
/// How far a shop's shutters are down: they fall soon after ten and go up before seven, each at its own minute.
pub fn shutter(hour: f32, id: u32) -> f32 {
    let late = unit(hash(id ^ 0x5417)) * 0.12;
    let h = if hour < 12.0 { hour + 24.0 } else { hour };
    smooth(22.01 + late, 22.06 + late, h) * (1.0 - smooth(30.8 + late, 30.85 + late, h))
}
/// Corrugated shutters over the windows of a shop front, hanging from the origin.
fn roller(b: &Building) -> Mesh {
    let mut m = Mesh::default();
    let (n, w) = (b.bays(), b.width());
    let bw = w / n as f32;
    let col = [[142, 146, 148, 120], [118, 126, 122, 110], [156, 148, 132, 110]].at((b.id % 3) as usize);
    for i in (0..n).filter(|i| *i != n / 2) {
        let (a, c) = (i as f32 * bw + 0.15, (i + 1) as f32 * bw - 0.15);
        let p = |x: f32, y: f32, z: f32| v3(x, -y, z);
        let rows = 26;
        let tall = TOP - 0.42;
        for k in 0..rows {
            let y = |t: f32| tall * (k as f32 + t) / rows as f32;
            for (s, e, z, d, dim) in [(0.0, 0.55, 0.012, 0.03, 1.0), (0.55, 1.0, 0.03, 0.012, 0.68)] {
                m.quad(tex::METAL, [p(a, y(e), d), p(c, y(e), d), p(c, y(s), z), p(a, y(s), z)], [[0.0; 2], [2.0, 0.0], [2.0, 0.1], [0.0, 0.1]], shade(col, dim));
            }
        }
        m.boxed(tex::METAL, Xf::at(v3((a + c) * 0.5, -tall + 0.03, 0.022)), v3((c - a) * 0.5, 0.035, 0.018), 1.0, shade(col, 0.55));
        m.boxed(tex::METAL, Xf::at(v3((a + c) * 0.5, -tall + 0.05, 0.05)), v3(0.05, 0.012, 0.014), 1.0, [64, 64, 66, 160]);
    }
    m
}
/// A pair of small curtains on a rail, for the pictures of the marketplace.
pub fn sample(k: usize) -> Mesh {
    let mut d = Drape::new(0, [-0.24, 0.24, 0.02, 0.62], 0.0, [200; 4], Kind::Blackout);
    d.style = Some(k);
    let (weave, base, trim) = CLOTHS.get(k).map_or((Weave::Plain, d.own, d.own), |c| (c.weave, c.base, c.trim));
    let mut m = Mesh::default();
    for (from, to) in [(-0.36, -0.06), (0.36, 0.06)] {
        let f = Fall { from, to, z: 0.0, y: [0.02, 0.62], cloth: 0.52, folds: 7.0, col: (base, trim, weave), sway: 0.0, clock: 0.0 };
        f.mesh(&mut m, 8);
        f.rings(&mut m, 0.64);
    }
    m.tube(tex::FLAT, &[(v3(-0.4, 0.64, 0.0), 0.009), (v3(0.4, 0.64, 0.0), 0.009)], 8, [92, 62, 42, 120], true);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    fn window(kind: Kind) -> Drape {
        Drape::new(0, [1.0, 2.6, 0.85, 2.4], 0.0, [200; 4], kind)
    }
    #[test]
    fn closing_only_ever_takes_light_away() {
        for kind in KINDS.into_iter().filter(|k| *k != Kind::Bare) {
            let mut d = window(kind);
            d.at = [1.0, 0.0];
            let mut last = d.open();
            assert!(last > 0.3, "{kind:?} {last}");
            for i in 1..=50 {
                d.at[MAIN] = i as f32 / 50.0;
                let now = d.open();
                assert!(now <= last + 1e-4, "{kind:?} {i} {last} {now}");
                last = now;
            }
            assert!(last < 0.45, "{kind:?} {last}");
        }
        let mut d = window(Kind::Blackout);
        d.at[MAIN] = 1.0;
        assert!(d.dark() && d.open() < 0.01);
    }
    #[test]
    fn a_household_leaves_a_fresh_choice_alone() {
        assert!(!rounds_passed(24.0 + 18.9, 24.0 + 20.0));
        assert!(rounds_passed(24.0 + 12.0, 24.0 + 19.5));
        assert!(!rounds_passed(24.0 + 12.0, 24.0 + 19.0));
        assert!(rounds_passed(24.0 + 19.5, 48.0 + 8.0));
    }
    #[test]
    fn shops_open_with_their_shutters_up() {
        for id in 0..400 {
            for h in 0..240 {
                let hour = h as f32 * 0.1;
                let k = shutter(hour, id);
                assert!(!(7.0..22.0).contains(&hour) || k == 0.0, "{id} {hour} {k}");
            }
            assert_eq!(shutter(2.0, id), 1.0);
        }
    }
    #[test]
    fn cloth_reaches_from_its_side_to_the_middle() {
        let mut d = window(Kind::Heavy);
        for at in [0.0, 0.3, 1.0] {
            d.at = [1.0, at];
            let e = d.edge(MAIN);
            assert!(e > d.hole[0] - PAST && e <= d.mid() + 0.02);
        }
        assert!(d.edge(MAIN) >= d.mid());
    }
}
