//! Light lorries: the frame and the bodies behind the cab, and the goods they carry.
use crate::cars::{self, SPECS, Spec};
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, rgb};
use crate::tex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What stands on the frame behind the cab.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Form {
    #[default]
    None,
    Open,
    Box,
    Tent,
    Cold,
    Tip,
}
pub const FORMS: [Form; 5] = [Form::Open, Form::Box, Form::Tent, Form::Cold, Form::Tip];
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Goods {
    #[default]
    None,
    Crates,
    Churns,
    Sacks,
    Bricks,
    Boxes,
    Gravel,
    Grain,
    Logs,
    Fish,
    Grapes,
}
const GOODS: [Goods; 10] = [Goods::Crates, Goods::Churns, Goods::Sacks, Goods::Bricks, Goods::Boxes, Goods::Gravel, Goods::Grain, Goods::Logs, Goods::Fish, Goods::Grapes];
/// How far a tipper leans, in radians.
pub const TILT: f32 = 0.86;
/// Sideways and lengthways pull, in m/s², that loose goods withstand.
const GRIP: f32 = 3.4;
/// Metres of ordinary road that shake one loose piece off an open tail.
const BUMPS: f32 = 70.0;

impl Form {
    pub fn index(self) -> usize {
        FORMS.iter().position(|f| *f == self).map_or(0, |i| i + 1)
    }
    pub fn from_index(i: usize) -> Self {
        i.checked_sub(1).and_then(|i| FORMS.get(i)).copied().unwrap_or_default()
    }
    pub fn name(self) -> [&'static str; 2] {
        match self {
            Self::None => ["", ""],
            Self::Open => ["Açık kasa", "Dropside"],
            Self::Box => ["Kapalı kasa", "Box body"],
            Self::Tent => ["Tenteli", "Canvas top"],
            Self::Cold => ["Soğutuculu", "Refrigerated"],
            Self::Tip => ["Damperli", "Tipper"],
        }
    }
    /// The lorry this body is built for.
    pub fn kind(self) -> usize {
        if matches!(self, Self::Open | Self::Box) { cars::LIGHT } else { cars::HEAVY }
    }
    /// The body a lorry left the factory with.
    pub fn of(kind: usize, seed: u32) -> Self {
        let k = hash(seed ^ 0xBED) as usize;
        match kind {
            cars::LIGHT => [Self::Open, Self::Open, Self::Box].at(k % 3),
            cars::HEAVY => [Self::Tent, Self::Cold, Self::Tip].at(k % 3),
            _ => Self::None,
        }
    }
}
/// Make and model, with the body a lorry carries.
pub fn title(kind: usize, form: Form) -> String {
    let (name, [t, e]) = (SPECS.get(kind).map_or("", |s| s.name), form.name());
    if form == Form::None { name.into() } else { format!("{name} · {}", crate::ui::tr(t, e)) }
}
impl Goods {
    /// The colour of a heap of it.
    fn dust(self) -> [u8; 4] {
        if self == Self::Grain { [255, 206, 104, 12] } else { [178, 170, 156, 16] }
    }
    /// Poured by a belt and tipped out, not carried.
    pub fn loose(self) -> bool {
        matches!(self, Self::Gravel | Self::Grain)
    }
    /// How far it takes a load on ice to spoil, in seconds, and how badly other goods take a rough road.
    pub fn keeps(self) -> f32 {
        if self == Self::Fish { 1500.0 } else { f32::MAX }
    }
    pub fn tender(self) -> f32 {
        if self == Self::Grapes { 0.0022 } else { 0.0 }
    }
    /// Kilograms of one piece; gravel is counted in twelfths of a full tub.
    pub fn weight(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Crates => 60.0,
            Self::Churns => 55.0,
            Self::Sacks => 50.0,
            Self::Bricks => 420.0,
            Self::Boxes => 45.0,
            Self::Gravel => 330.0,
            Self::Grain => 240.0,
            Self::Logs => 58.0,
            Self::Fish => 28.0,
            Self::Grapes => 24.0,
        }
    }
    /// Width, height and length one piece takes, and how many lie on top of each other.
    pub fn size(self) -> (V3, usize) {
        match self {
            Self::Crates => (v3(0.6, 0.29, 0.42), 3),
            Self::Churns => (v3(0.44, 0.72, 0.44), 1),
            Self::Sacks => (v3(0.88, 0.2, 0.52), 4),
            Self::Bricks => (v3(1.0, 0.8, 0.86), 1),
            Self::Boxes => (v3(0.86, 0.78, 0.8), 2),
            Self::Logs => (v3(0.92, 0.23, 0.26), 3),
            Self::Fish => (v3(0.62, 0.24, 0.44), 5),
            Self::Grapes => (v3(0.6, 0.29, 0.42), 3),
            Self::None | Self::Gravel | Self::Grain => (v3(1.0, 1.0, 1.0), 1),
        }
    }
    /// What fits a body, for whoever drives past.
    fn usual(form: Form, seed: u32) -> Self {
        let k = hash(seed ^ 0x600D) as usize;
        match form {
            Form::None => Self::None,
            Form::Open => [Self::Crates, Self::Churns, Self::Sacks, Self::Bricks].at(k % 4),
            Form::Box => Self::Boxes,
            Form::Tent => [Self::Sacks, Self::Bricks].at(k % 2),
            Form::Cold => Self::Crates,
            Form::Tip => Self::Gravel,
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Bed {
    pub form: Form,
    pub goods: Goods,
    pub count: u8,
    /// How far the tailgate, doors or flap are open, and whether they should be.
    pub gate: f32,
    pub open: bool,
    /// The same for the tub of a tipper.
    pub lift: f32,
    pub up: bool,
    pub tied: bool,
    /// Where loose goods have slid to, and how fast they move.
    pub shift: V2,
    drift: V2,
    /// Speed at which the goods last struck the side of the body.
    pub knock: f32,
    /// Pieces that have just gone over the open tail, and how near the next one is to going.
    pub lost: u8,
    edge: f32,
}
/// The space goods stand in: front and rear, floor, half the width and the height of the sides.
#[derive(Clone, Copy)]
pub struct Room {
    pub a: f32,
    pub b: f32,
    pub floor: f32,
    pub half: f32,
    pub tall: f32,
}
pub fn room(form: Form) -> Room {
    let s = spec(form);
    let light = form.kind() == cars::LIGHT;
    let tall = match form {
        Form::Open | Form::None => 0.42,
        Form::Box => 1.9,
        Form::Tent => 2.1,
        Form::Cold => 2.05,
        Form::Tip => 0.82,
    };
    Room { a: s.cab_end() + 0.12, b: s.l * 0.5 - 0.06, floor: if light { 0.94 } else { 1.14 }, half: s.w * 0.5, tall }
}
fn spec(form: Form) -> Spec {
    SPECS.get(form.kind()).copied().unwrap_or_else(|| SPECS[0])
}
/// Places for goods, filled from the headboard backwards.
fn slots(form: Form, goods: Goods) -> Vec<V3> {
    let (r, (size, layers)) = (room(form), goods.size());
    let (wide, long) = (r.half * 2.0 - 0.16, r.b - r.a - 0.2);
    let (cols, rows) = ((wide / size.x) as usize, (long / size.z) as usize);
    let layers = layers.min(((if form == Form::Open { 0.9 } else { r.tall }) / size.y) as usize).max(1);
    let pitch = wide / cols.max(1) as f32;
    (0..rows)
        .flat_map(|k| (0..layers).flat_map(move |l| (0..cols).map(move |c| (k, l, c))))
        .map(|(k, l, c)| v3((c as f32 + 0.5) * pitch - wide * 0.5, r.floor + l as f32 * size.y, r.a + 0.1 + (k as f32 + 0.5) * size.z))
        .collect()
}
pub fn capacity(form: Form, goods: Goods) -> u8 {
    if goods.loose() { 12 } else { slots(form, goods).len().min(48) as u8 }
}

impl Bed {
    pub fn new(form: Form) -> Self {
        Self { form, tied: true, ..Self::default() }
    }
    /// A lorry met on the road, as often laden as empty.
    pub fn seen(kind: usize, seed: u32) -> Self {
        let mut b = Self::new(Form::of(kind, seed));
        let h = hash(seed ^ 0x10AD);
        if b.form != Form::None && h % 5 < 3 {
            b.goods = Goods::usual(b.form, seed);
            let most = f32::from(capacity(b.form, b.goods));
            b.count = (most * lerp(0.45, 1.0, unit(h))) as u8;
        }
        b
    }
    /// Form, goods, count and whether they are tied, for a saved game.
    pub fn words(&self) -> String {
        format!("{} {} {} {}", self.form.index(), GOODS.iter().position(|g| *g == self.goods).map_or(0, |i| i + 1), self.count, u8::from(self.tied))
    }
    pub fn read(v: &[f32]) -> Self {
        let mut b = Self::new(Form::from_index(v.first().copied().unwrap_or(0.0) as usize));
        if let [_, goods, count, tied] = *v
            && let Some(g) = (goods as usize).checked_sub(1).and_then(|i| GOODS.get(i))
        {
            (b.goods, b.count, b.tied) = (*g, (count as u8).min(capacity(b.form, *g)), tied > 0.5);
        }
        b
    }
    pub fn weight(&self) -> f32 {
        self.goods.weight() * f32::from(self.count)
    }
    pub fn empty(&mut self) {
        (self.goods, self.count, self.tied, self.shift, self.drift) = (Goods::None, 0, true, V2::default(), V2::default());
    }
    pub fn set_open(&mut self, open: bool) -> bool {
        let new = self.open != open;
        self.open = open;
        new
    }
    /// Doors swing and the tub rises or sinks.
    pub fn work(&mut self, dt: f32) {
        self.gate = approach(self.gate, f32::from(self.open), dt / 1.3);
        self.lift = approach(self.lift, f32::from(self.up), dt / if self.up { 5.0 } else { 4.0 });
    }
    /// How far loose goods can slide sideways and backwards before something stops them.
    fn slack(&self) -> V2 {
        let r = room(self.form);
        let (size, _) = self.goods.size();
        let back = slots(self.form, self.goods).get(usize::from(self.count).saturating_sub(1)).map_or(r.b, |s| s.z + size.z * 0.5);
        v2(0.07, (r.b - 0.08 - back).clamp(0.0, 1.6))
    }
    /// Moves goods nobody has tied down; `along` and `side` are the pull on the body in m/s².
    pub fn sway(&mut self, along: f32, side: f32, speed: f32, h: f32) {
        if self.tied || self.count == 0 || self.goods.loose() {
            return;
        }
        // They stay behind when the body speeds up, and run on when it brakes.
        let pull = v2(-side, along);
        if self.gate > 0.5 {
            // Every bump brings the last piece nearer to the open tail.
            self.edge += speed.abs() * h * (1.0 + pull.len() * 0.8) / BUMPS;
            if self.edge >= 1.0 {
                (self.edge, self.count, self.lost) = (0.0, self.count - 1, self.lost + 1);
                return;
            }
        }
        let v = self.drift.len();
        if v < 0.03 && pull.len() < GRIP {
            self.drift = V2::default();
            return;
        }
        let rub = if v > 0.03 { self.drift.norm() } else { pull.norm() } * (GRIP * 0.85);
        let next = self.drift + (pull - rub) * h;
        self.drift = if next.dot(self.drift) < 0.0 && pull.len() < GRIP { V2::default() } else { next };
        let to = self.shift + self.drift * h;
        let most = self.slack();
        let kept = v2(to.x.clamp(-most.x, most.x), to.y.clamp(0.0, most.y));
        if kept.x != to.x {
            self.knock = self.knock.max(self.drift.x.abs());
            self.drift.x *= -0.15;
        }
        if kept.y != to.y {
            self.knock = self.knock.max(self.drift.y.abs());
            self.drift.y *= -0.15;
        }
        self.shift = kept;
    }
    /// Where the body and all it carries stand on the frame.
    pub fn tub(&self) -> Xf {
        if self.form != Form::Tip || self.lift <= 0.0 {
            return Xf::ID;
        }
        let hinge = pivot();
        Xf::at(hinge).then(Xf::axis(v3(1.0, 0.0, 0.0), smooth(0.0, 1.0, self.lift) * TILT)).then(Xf::at(-hinge))
    }
}
fn pivot() -> V3 {
    let r = room(Form::Tip);
    v3(0.0, r.floor - 0.1, r.b - 0.2)
}

pub const STEEL: [u8; 4] = [62, 64, 68, 110];
pub const ZINC: [u8; 4] = [168, 172, 176, 170];
const BOARD: [u8; 4] = [150, 122, 88, 40];
const WHITE: [u8; 4] = [228, 230, 228, 120];
pub const RED: [u8; 4] = [168, 22, 20, 236];
pub const AMBER: [u8; 4] = [214, 122, 24, 230];

/// How a piece of a body moves.
#[derive(Clone, Copy)]
enum Move {
    Still,
    /// Turns about a line by an angle once open.
    Swing(V3, V3, f32),
    /// Canvas rolled up to its top edge.
    Roll(V3),
    /// Hangs plumb from a line while the tub leans.
    Hang(V3),
    /// The ram that pushes the tub up, from the frame to a point under it.
    Ram(V3, V3),
}
struct Piece {
    mesh: Mesh,
    moves: Move,
    cloth: bool,
}
pub fn slab(m: &mut Mesh, mat: usize, lo: V3, hi: V3, col: [u8; 4]) {
    m.boxed(mat, Xf::at((lo + hi) * 0.5), (hi - lo) * 0.5, 1.0, col);
}
/// A sheet seen from both sides.
pub fn sheet(m: &mut Mesh, mat: usize, q: [V3; 4], col: [u8; 4]) {
    let (w, h) = ((q[1] - q[0]).len(), (q[3] - q[0]).len());
    let uv = [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]];
    m.quad(mat, q, uv, col);
    m.quad_ao(mat, [q[1], q[0], q[3], q[2]], [uv[1], uv[0], uv[3], uv[2]], col, [0.7; 4]);
}

/// Rails, axle, springs, guards, tank and the bar with the rear lamps; part of the cab's own mesh.
pub fn frame(m: &mut Mesh, s: &Spec, fine: bool) {
    let r = room(if s.l < 7.0 { Form::Open } else { Form::Tip });
    let (front, end) = (s.cab_end() - 0.5, s.l * 0.5);
    for side in [-1.0f32, 1.0] {
        slab(m, tex::FLAT, v3(side * 0.42 - 0.045, r.floor - 0.34, front), v3(side * 0.42 + 0.045, r.floor - 0.12, end - 0.08), STEEL);
    }
    let axle = s.axles()[1];
    let track = s.track();
    m.tube(
        tex::FLAT,
        &[(v3(-track, s.wheel, axle), 0.065), (v3(-0.16, s.wheel, axle), 0.08), (v3(0.0, s.wheel, axle), 0.19), (v3(0.16, s.wheel, axle), 0.08), (v3(track, s.wheel, axle), 0.065)],
        8,
        STEEL,
        false,
    );
    tail_bar(m, s);
    if !fine {
        return;
    }
    for z in [front + 0.3, (front + axle) * 0.5, axle - 0.7, axle + 0.6, end - 0.3] {
        slab(m, tex::FLAT, v3(-0.42, r.floor - 0.3, z - 0.035), v3(0.42, r.floor - 0.18, z + 0.035), STEEL);
    }
    // The shaft from the gearbox.
    m.tube(tex::FLAT, &[(v3(0.0, r.floor - 0.36, front), 0.045), (v3(0.0, s.wheel + 0.03, axle - 0.16), 0.045)], 8, ZINC, false);
    let rad = s.wheel + 0.09;
    for side in [-1.0f32, 1.0] {
        for k in 0..4 {
            let half = 0.62 - k as f32 * 0.13;
            slab(m, tex::FLAT, v3(side * 0.52 - 0.04, s.wheel + 0.07 + k as f32 * 0.018, axle - half), v3(side * 0.52 + 0.04, s.wheel + 0.085 + k as f32 * 0.018, axle + half), STEEL);
        }
        let x = [track - 0.32, track + 0.13].map(|x| x * side);
        let n = 10;
        for i in 0..n {
            let p = |i: i32, x: f32| {
                let (sn, cs) = lerp(0.12, PI - 0.12, i as f32 / n as f32).sin_cos();
                v3(x, (s.wheel + sn * rad).min(r.floor - 0.07), axle + cs * rad * 1.04)
            };
            sheet(m, tex::FLAT, [p(i, x[0]), p(i, x[1]), p(i + 1, x[1]), p(i + 1, x[0])], cars::DARK);
        }
        // Mud flap.
        slab(m, tex::FLAT, v3(x[0].min(x[1]), 0.2, axle + rad + 0.03), v3(x[0].max(x[1]), s.wheel + 0.1, axle + rad + 0.045), cars::DARK);
    }
    let z = (s.axles()[0] + axle) * 0.5 + 0.25;
    let x = s.w * 0.5 - 0.3;
    m.tube(tex::FLAT, &[(v3(x, 0.66, z - 0.44), 0.0), (v3(x, 0.66, z - 0.44), 0.21), (v3(x, 0.66, z + 0.44), 0.21), (v3(x, 0.66, z + 0.45), 0.0)], 14, ZINC, false);
    for k in [-0.26, 0.26] {
        m.tube(tex::FLAT, &[(v3(x, 0.66, z + k - 0.02), 0.216), (v3(x, 0.66, z + k + 0.02), 0.216)], 14, cars::DARK, false);
    }
    slab(m, tex::FLAT, v3(-x - 0.17, 0.5, z - 0.32), v3(-x + 0.19, 0.84, z + 0.3), cars::DARK);
    slab(m, tex::FLAT, v3(-x - 0.175, 0.76, z - 0.33), v3(-x + 0.195, 0.79, z + 0.31), STEEL);
    // Exhaust.
    m.tube(
        tex::FLAT,
        &[(v3(-0.62, 0.5, z + 0.4), 0.0), (v3(-0.62, 0.5, z + 0.4), 0.1), (v3(-0.62, 0.5, z + 0.9), 0.1), (v3(-0.62, 0.5, z + 0.92), 0.035), (v3(-0.86, 0.46, z + 1.1), 0.035)],
        9,
        ZINC,
        true,
    );
}
/// The bar under the rear edge, with its lamps and the seat of the plate.
pub fn tail_bar(m: &mut Mesh, s: &Spec) {
    let end = s.l * 0.5;
    slab(m, tex::FLAT, v3(-s.w * 0.44, 0.5, end - 0.1), v3(s.w * 0.44, 0.6, end - 0.03), STEEL);
    for side in [-1.0f32, 1.0] {
        let x = side * (s.w * 0.5 - 0.24);
        slab(m, tex::FLAT, v3(x - 0.2, 0.62, end - 0.1), v3(x + 0.2, 0.78, end - 0.03), cars::DARK);
        for (k, c) in [RED, AMBER, [226, 226, 220, 230]].into_iter().enumerate() {
            let c0 = x + side * (0.12 - k as f32 * 0.12);
            slab(m, tex::FLAT, v3(c0 - 0.052, 0.645, end - 0.04), v3(c0 + 0.052, 0.755, end - 0.022), c);
        }
    }
    slab(m, tex::FLAT, v3(-0.29, 0.62, end - 0.08), v3(0.29, 0.77, end - 0.032), cars::DARK);
}
/// Lit lamps over the ones on the frame.
pub fn tail_lamps(m: &mut Mesh, s: &Spec) {
    for side in [-1.0f32, 1.0] {
        let x = side * (s.w * 0.5 - 0.12);
        slab(m, tex::FLAT, v3(x - 0.054, 0.643, s.l * 0.5 - 0.03), v3(x + 0.054, 0.757, s.l * 0.5 - 0.018), rgb(1.0, 0.08, 0.05, 1.0));
    }
}
/// Where the rear plate sits.
pub fn plate(s: &Spec) -> Xf {
    Xf::at(v3(0.0, 0.695, s.l * 0.5 - 0.028))
}

/// A side or tail board, `long` wide and `tall` high, standing on its hinge and facing outwards along z.
fn board(m: &mut Mesh, long: f32, tall: f32, fine: bool) {
    slab(m, tex::FLAT, v3(-long * 0.5, 0.0, -0.035), v3(long * 0.5, tall, 0.0), PAINT);
    slab(m, tex::WOOD, v3(-long * 0.5 + 0.02, 0.02, -0.042), v3(long * 0.5 - 0.02, tall - 0.02, -0.034), BOARD);
    if !fine {
        return;
    }
    let n = (long / 0.55).round().max(2.0) as i32;
    for i in 0..=n {
        let x = lerp(-long * 0.5 + 0.04, long * 0.5 - 0.04, i as f32 / n as f32);
        slab(m, tex::FLAT, v3(x - 0.025, 0.01, -0.002), v3(x + 0.025, tall - 0.01, 0.018), PAINT);
    }
    for y in [0.03, tall * 0.5, tall - 0.03] {
        slab(m, tex::FLAT, v3(-long * 0.5, y - 0.018, -0.002), v3(long * 0.5, y + 0.018, 0.013), PAINT);
    }
    for side in [-1.0f32, 1.0] {
        // Latches.
        let x = side * (long * 0.5 - 0.09);
        m.tube(tex::FLAT, &[(v3(x, tall - 0.2, 0.03), 0.013), (v3(x, tall - 0.06, 0.035), 0.013)], 6, ZINC, true);
        m.tube(tex::FLAT, &[(v3(x - 0.05, -0.005, 0.0), 0.018), (v3(x + 0.05, -0.005, 0.0), 0.018)], 6, STEEL, false);
    }
}
fn turned(m: &Mesh, side: f32, x: f32, floor: f32, z: f32) -> Mesh {
    let mut out = Mesh::default();
    // Faces outwards to the right or the left instead of backwards.
    out.append(m, Xf::yaw(-PI * 0.5 * side, v3(x * side, floor, z)), None);
    out
}
/// One door of a closed body, hung at x = 0 and reaching along `way`, facing backwards.
pub fn door(wide: f32, tall: f32, way: f32, col: [u8; 4], thick: f32, fine: bool) -> Mesh {
    let mut m = Mesh::default();
    let x = |a: f32, b: f32| [(a * way).min(b * way), (a * way).max(b * way)];
    let [a, b] = x(0.0, wide - 0.004);
    slab(&mut m, tex::FLAT, v3(a, 0.02, -thick), v3(b, tall, 0.0), col);
    if fine {
        for y in [0.02, tall - 0.05] {
            slab(&mut m, tex::FLAT, v3(a, y, -0.002), v3(b, y + 0.03, 0.006), ZINC);
        }
        for k in [0.32, 0.86] {
            let p = wide * k * way;
            m.tube(tex::FLAT, &[(v3(p, 0.0, 0.03), 0.014), (v3(p, tall, 0.03), 0.014)], 7, ZINC, false);
            for y in [0.12, tall * 0.5, tall - 0.12] {
                slab(&mut m, tex::FLAT, v3(p - 0.04, y - 0.03, 0.0), v3(p + 0.04, y + 0.03, 0.035), ZINC);
            }
            let [c, d] = x(wide * k - 0.26, wide * k);
            slab(&mut m, tex::FLAT, v3(c, tall * 0.36, 0.036), v3(d, tall * 0.36 + 0.035, 0.05), STEEL);
        }
        for y in [0.2, tall * 0.5, tall - 0.2] {
            let [c, d] = x(-0.012, 0.16);
            slab(&mut m, tex::FLAT, v3(c, y - 0.03, 0.0), v3(d, y + 0.03, 0.014), ZINC);
        }
        let [c, d] = x(0.02, wide - 0.02);
        slab(&mut m, tex::FLAT, v3(c, 0.05, -thick - 0.004), v3(d, tall - 0.03, -thick), [206, 208, 206, 60]);
    }
    m
}

fn pieces(form: Form, fine: bool) -> Vec<Piece> {
    let r = room(form);
    let mut out = Vec::new();
    let mut m = Mesh::default();
    let (w, long) = (r.half, r.b - r.a);
    let still = |mesh: Mesh| Piece { mesh, moves: Move::Still, cloth: false };
    let deck = |m: &mut Mesh, mat: usize, col: [u8; 4]| {
        slab(m, mat, v3(-w + 0.02, r.floor - 0.045, r.a), v3(w - 0.02, r.floor, r.b), col);
        slab(m, tex::FLAT, v3(-w, r.floor - 0.1, r.a), v3(w, r.floor - 0.045, r.b), STEEL);
        if fine {
            for k in 0..7 {
                let z = lerp(r.a + 0.1, r.b - 0.1, k as f32 / 6.0);
                slab(m, tex::FLAT, v3(-w + 0.05, r.floor - 0.14, z - 0.03), v3(w - 0.05, r.floor - 0.09, z + 0.03), STEEL);
                for side in [-1.0f32, 1.0] {
                    let x = side * (w + 0.002);
                    slab(m, tex::FLAT, v3(x - 0.004, r.floor - 0.085, z - 0.04), v3(x + 0.004, r.floor - 0.06, z + 0.04), AMBER);
                }
            }
        }
    };
    let axis = v3(1.0, 0.0, 0.0);
    // Boards along both sides and at the back, on posts at the corners.
    let boards = |m: &mut Mesh, out: &mut Vec<Piece>, tall: f32| {
        let halves = if long > 4.5 { 2 } else { 1 };
        for side in [-1.0f32, 1.0] {
            let one = (long - 0.12) / halves as f32;
            for k in 0..halves {
                let mut b = Mesh::default();
                board(&mut b, one - 0.05, tall, fine);
                let z = r.a + 0.06 + one * (k as f32 + 0.5);
                m.append(&turned(&b, side, w, r.floor, z), Xf::ID, None);
            }
            for k in 0..=halves {
                let z = r.a + 0.05 + (long - 0.1) * k as f32 / halves as f32;
                slab(m, tex::FLAT, v3(side * w - 0.045, r.floor - 0.06, z - 0.045), v3(side * w + 0.012, r.floor + tall + 0.03, z + 0.045), STEEL);
            }
        }
        let mut b = Mesh::default();
        board(&mut b, w * 2.0 - 0.1, tall, fine);
        out.push(Piece { mesh: b, moves: Move::Swing(v3(0.0, r.floor, r.b + 0.01), axis, 3.02), cloth: false });
    };
    match form {
        Form::None => {}
        Form::Open => {
            deck(&mut m, tex::WOOD, BOARD);
            boards(&mut m, &mut out, r.tall);
            // Headboard with a rack over it, to keep the load off the cab.
            let top = r.floor + 1.12;
            slab(&mut m, tex::FLAT, v3(-w + 0.03, r.floor, r.a - 0.03), v3(w - 0.03, r.floor + 0.62, r.a), PAINT);
            for x in [-w + 0.05, -w * 0.33, w * 0.33, w - 0.05] {
                m.tube(tex::FLAT, &[(v3(x, r.floor, r.a), 0.024), (v3(x, top, r.a), 0.024)], 7, STEEL, true);
            }
            for y in [r.floor + 0.74, r.floor + 0.93, top] {
                m.tube(tex::FLAT, &[(v3(-w + 0.05, y, r.a), 0.02), (v3(w - 0.05, y, r.a), 0.02)], 7, STEEL, false);
            }
        }
        Form::Tent => {
            deck(&mut m, tex::WOOD, BOARD);
            boards(&mut m, &mut out, 0.55);
            slab(&mut m, tex::FLAT, v3(-w + 0.03, r.floor, r.a - 0.03), v3(w - 0.03, r.floor + 0.7, r.a), PAINT);
            let rise = 0.17;
            let hoop = |k: f32, z: f32, inset: f32| {
                let t = k * 2.0 - 1.0;
                v3(t * (w - inset), r.floor + r.tall - inset + rise * (1.0 - t.powi(4)), z)
            };
            let hoops = 5;
            for i in 0..=hoops {
                let z = lerp(r.a + 0.05, r.b - 0.05, i as f32 / hoops as f32);
                let mut p = vec![(v3(-w + 0.05, r.floor + 0.5, z), 0.02)];
                p.extend((0..=6).map(|k| (hoop(k as f32 / 6.0, z, 0.05), 0.02)));
                p.push((v3(w - 0.05, r.floor + 0.5, z), 0.02));
                m.tube(tex::FLAT, &p, 6, ZINC, false);
            }
            let mut c = Mesh::default();
            // The canvas sags a little between the hoops.
            let n = if fine { 20 } else { 5 };
            let sag = |i: i32| ((i as f32 / n as f32 * hoops as f32).fract() * PI).sin() * 0.022;
            let z = |i: i32| lerp(r.a - 0.02, r.b + 0.015, i as f32 / n as f32);
            for i in 0..n {
                for side in [-1.0f32, 1.0] {
                    let rows = [0.42, 0.95, 1.5, r.tall];
                    for p in rows.windows(2) {
                        let q = |i: i32, y: f32| v3(side * (w + 0.022 - sag(i) * ((y - 0.42) / 0.5).min(1.0)), r.floor + y, z(i));
                        let f = [q(i + 1, p.at(0)), q(i, p.at(0)), q(i, p.at(1)), q(i + 1, p.at(1))];
                        sheet(&mut c, tex::FABRIC, if side > 0.0 { f } else { [f[1], f[0], f[3], f[2]] }, PAINT);
                    }
                }
                let top = if fine { 8 } else { 4 };
                for k in 0..top {
                    let q = |i: i32, k: i32| hoop(k as f32 / top as f32, z(i), -0.022) - UP * sag(i);
                    sheet(&mut c, tex::FABRIC, [q(i, k), q(i + 1, k), q(i + 1, k + 1), q(i, k + 1)].map(|v| v - UP * 0.02), PAINT);
                }
            }
            for k in 0..6 {
                let q = |k: i32, low: bool| {
                    let p = hoop(k as f32 / 6.0, r.a - 0.02, -0.022) - UP * 0.02;
                    if low { v3(p.x, r.floor + 0.66, p.z) } else { p }
                };
                sheet(&mut c, tex::FABRIC, [q(k, true), q(k + 1, true), q(k + 1, false), q(k, false)], PAINT);
                // What fills the arch over the flap.
                let g = |k: i32, low: bool| {
                    let p = hoop(k as f32 / 6.0, r.b + 0.015, -0.022) - UP * 0.02;
                    if low { v3(p.x, r.floor + r.tall - 0.06, p.z) } else { p }
                };
                sheet(&mut c, tex::FABRIC, [g(k, true), g(k + 1, true), g(k + 1, false), g(k, false)], PAINT);
            }
            if fine {
                for side in [-1.0f32, 1.0] {
                    for i in 0..16 {
                        let z = lerp(r.a + 0.12, r.b - 0.12, i as f32 / 15.0);
                        m.tube(tex::FLAT, &[(v3(side * (w + 0.032), r.floor + 0.47, z), 0.008), (v3(side * (w + 0.03), r.floor + 0.3, z + 0.06), 0.007)], 4, [206, 198, 176, 40], false);
                    }
                }
            }
            out.push(Piece { mesh: c, moves: Move::Still, cloth: true });
            let mut flap = Mesh::default();
            let tall = r.tall - 0.06 - 0.42;
            for k in 0..8 {
                let x = |k: i32| lerp(-w - 0.02, w + 0.02, k as f32 / 8.0);
                let q = |k: i32, y: f32| v3(x(k), y, (k as f32 * 2.1).sin() * 0.012 * (-y / tall));
                sheet(&mut flap, tex::FABRIC, [q(k, -tall), q(k + 1, -tall), q(k + 1, 0.0), q(k, 0.0)], PAINT);
            }
            out.push(Piece { mesh: flap, moves: Move::Roll(v3(0.0, r.floor + r.tall - 0.06, r.b + 0.035)), cloth: true });
        }
        Form::Box | Form::Cold => {
            let cold = form == Form::Cold;
            let (col, t) = if cold { (WHITE, 0.075) } else { ([216, 214, 206, 90], 0.035) };
            deck(&mut m, if cold { tex::METAL } else { tex::WOOD }, if cold { ZINC } else { BOARD });
            let (lo, hi) = (r.floor, r.floor + r.tall);
            for side in [-1.0f32, 1.0] {
                let x = [side * w, side * (w - t)];
                slab(&mut m, tex::FLAT, v3(x[0].min(x[1]), lo, r.a), v3(x[0].max(x[1]), hi, r.b), col);
            }
            slab(&mut m, tex::FLAT, v3(-w, lo, r.a), v3(w, hi, r.a + t), col);
            slab(&mut m, tex::FLAT, v3(-w, hi - t, r.a), v3(w, hi, r.b), col);
            // Rails along the edges and a frame for the doors.
            for side in [-1.0f32, 1.0] {
                let x = side * w;
                for y in [lo, hi] {
                    slab(&mut m, tex::FLAT, v3(x - 0.035, y - 0.045, r.a - 0.01), v3(x + 0.016, y + 0.035, r.b), ZINC);
                }
                for z in [r.a, r.b - 0.03] {
                    slab(&mut m, tex::FLAT, v3(x - 0.04, lo, z - 0.02), v3(x + 0.018, hi, z + 0.03), ZINC);
                }
                if fine {
                    if cold {
                        slab(&mut m, tex::FLAT, v3(x - 0.004, lo + 0.1, r.a + 0.04), v3(x + 0.006, lo + 0.22, r.b - 0.05), PAINT);
                    } else {
                        let n = 9;
                        for i in 1..n {
                            let z = lerp(r.a, r.b, i as f32 / n as f32);
                            slab(&mut m, tex::FLAT, v3(x - 0.006, lo + 0.04, z - 0.02), v3(x + 0.01, hi - 0.05, z + 0.02), [198, 196, 188, 90]);
                        }
                        slab(&mut m, tex::FLAT, v3(x - 0.004, lo + 0.05, r.a + 0.04), v3(x + 0.013, lo + 0.3, r.b - 0.05), PAINT);
                    }
                }
            }
            slab(&mut m, tex::FLAT, v3(-w, hi - 0.045, r.b - 0.05), v3(w, hi + 0.035, r.b), ZINC);
            for side in [-1.0f32, 1.0] {
                slab(&mut m, tex::FLAT, v3(side * (w - 0.1) - 0.05, hi - 0.03, r.b - 0.002), v3(side * (w - 0.1) + 0.05, hi + 0.02, r.b + 0.012), RED);
            }
            if cold {
                // Cooling unit over the cab.
                let (y, z) = (hi - 0.62, r.a - 0.34);
                slab(&mut m, tex::FLAT, v3(-0.72, y, z), v3(0.72, hi - 0.06, r.a), [238, 239, 236, 140]);
                slab(&mut m, tex::FLAT, v3(-0.64, y + 0.05, z - 0.012), v3(0.64, y + 0.3, z), cars::DARK);
                if fine {
                    for i in 0..6 {
                        slab(&mut m, tex::FLAT, v3(-0.63, y + 0.07 + i as f32 * 0.038, z - 0.02), v3(0.63, y + 0.08 + i as f32 * 0.038, z - 0.01), ZINC);
                    }
                    slab(&mut m, tex::FLAT, v3(-0.72, y + 0.36, z - 0.004), v3(0.72, y + 0.42, z), PAINT);
                    for x in [-0.36, 0.36] {
                        m.tube(tex::FLAT, &[(v3(x, hi - 0.07, r.a - 0.17), 0.13), (v3(x, hi - 0.03, r.a - 0.17), 0.12)], 14, cars::DARK, true);
                    }
                }
            }
            for side in [-1.0f32, 1.0] {
                let d = door(w - 0.02, r.tall - 0.05, -side, col, t, fine);
                out.push(Piece { mesh: d, moves: Move::Swing(v3(side * (w - 0.02), lo + 0.01, r.b + 0.004), UP, 4.35 * side), cloth: false });
            }
        }
        Form::Tip => {
            let (lo, hi) = (r.floor, r.floor + r.tall);
            // Steel sides leaning out a little, on a floor with a ribbed underside.
            slab(&mut m, tex::METAL, v3(-w + 0.08, lo - 0.05, r.a), v3(w - 0.08, lo, r.b), [118, 116, 110, 90]);
            for side in [-1.0f32, 1.0] {
                let p = |k: f32, z: f32, out: f32| v3(side * (lerp(w - 0.1, w + 0.02, k) + out), lerp(lo - 0.05, hi, k), z);
                let flip = |q: [V3; 4]| if side > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
                m.quad(tex::FLAT, flip([p(0.0, r.b, 0.0), p(0.0, r.a, 0.0), p(1.0, r.a, 0.0), p(1.0, r.b, 0.0)]), [[0.0; 2]; 4], PAINT);
                m.quad(tex::METAL, flip([p(0.0, r.a, -0.03), p(0.0, r.b, -0.03), p(1.0, r.b, -0.03), p(1.0, r.a, -0.03)]), [[0.0, 1.0], [long, 1.0], [long, 0.0], [0.0, 0.0]], [128, 126, 120, 90]);
                let x = side * (w + 0.005);
                slab(&mut m, tex::FLAT, v3(x - 0.05, hi - 0.03, r.a), v3(x + 0.045, hi + 0.04, r.b), PAINT);
                let n = if fine { 7 } else { 3 };
                for i in 0..=n {
                    let z = lerp(r.a + 0.05, r.b - 0.05, i as f32 / n as f32);
                    let q = |k: f32, dz: f32, o: f32| p(k, z + dz, o);
                    for [a, b] in [[[0.04, 0.055], [-0.04, 0.055]], [[0.055, -0.01], [0.04, 0.055]], [[-0.04, 0.055], [-0.055, -0.01]]] {
                        m.quad(tex::FLAT, flip([q(0.0, a[0], a[1]), q(0.0, b[0], b[1]), q(1.0, b[0], b[1]), q(1.0, a[0], a[1])]), [[0.0; 2]; 4], PAINT);
                    }
                }
            }
            slab(&mut m, tex::FLAT, v3(-w, lo - 0.05, r.a - 0.04), v3(w, hi + 0.42, r.a), PAINT);
            // A lip over the cab keeps stones off its roof.
            slab(&mut m, tex::FLAT, v3(-w + 0.06, hi + 0.38, r.a - 0.75), v3(w - 0.06, hi + 0.42, r.a), PAINT);
            for x in [-w * 0.6, 0.0, w * 0.6] {
                slab(&mut m, tex::FLAT, v3(x - 0.03, lo, r.a - 0.075), v3(x + 0.03, hi + 0.38, r.a - 0.04), PAINT);
                slab(&mut m, tex::FLAT, v3(x - 0.05, lo - 0.13, r.a + 0.05), v3(x + 0.05, lo - 0.05, r.b - 0.1), STEEL);
            }
            let mut g = Mesh::default();
            slab(&mut g, tex::FLAT, v3(-w + 0.04, -r.tall, 0.0), v3(w - 0.04, 0.0, 0.04), PAINT);
            if fine {
                for x in [-w * 0.55, 0.0, w * 0.55] {
                    slab(&mut g, tex::FLAT, v3(x - 0.04, -r.tall, 0.04), v3(x + 0.04, 0.0, 0.07), PAINT);
                }
                for x in [-w + 0.08, w - 0.08] {
                    m.tube(tex::FLAT, &[(v3(x - 0.04, hi + 0.03, r.b + 0.02), 0.035), (v3(x + 0.04, hi + 0.03, r.b + 0.02), 0.035)], 8, STEEL, true);
                }
            }
            out.push(Piece { mesh: g, moves: Move::Hang(v3(0.0, hi, r.b + 0.005)), cloth: false });
            let mut ram = Mesh::default();
            ram.tube(tex::FLAT, &[(V3::default(), 0.085), (UP * 0.5, 0.085), (UP * 0.5, 0.06), (UP, 0.06)], 10, ZINC, true);
            out.push(Piece { mesh: ram, moves: Move::Ram(v3(0.0, lo - 0.4, r.a + 0.55), v3(0.0, lo - 0.08, r.a + 0.3)), cloth: false });
        }
    }
    out.insert(0, still(m));
    out
}

fn ball(m: &mut Mesh, c: V3, r: f32, tall: f32, col: [u8; 4]) {
    let p: Vec<(V3, f32)> = (0..=4)
        .map(|i| {
            let (sn, cs) = (i as f32 / 4.0 * PI).sin_cos();
            (c - UP * (cs * r * tall), (sn * r).max(0.001))
        })
        .collect();
    m.tube(tex::FLAT, &p, 7, col, false);
}
/// A slatted crate; `top` shows what lies in it.
fn crate_of(m: &mut Mesh, at: V3, seed: u32, top: bool) {
    let (x, y, z) = (0.28, 0.26, 0.195);
    let wood = [176, 142, 96, 30];
    for side in [-1.0f32, 1.0] {
        for k in 0..3 {
            let h = 0.02 + k as f32 * 0.087;
            slab(m, tex::WOOD, at + v3(-x, h, side * z - 0.006), at + v3(x, h + 0.066, side * z + 0.006), wood);
            slab(m, tex::WOOD, at + v3(side * x - 0.006, h, -z), at + v3(side * x + 0.006, h + 0.066, z), wood);
        }
        for e in [-1.0f32, 1.0] {
            slab(m, tex::WOOD, at + v3(side * (x - 0.02) - 0.015, 0.0, e * (z - 0.02) - 0.015), at + v3(side * (x - 0.02) + 0.015, y + 0.02, e * (z - 0.02) + 0.015), wood);
        }
    }
    slab(m, tex::WOOD, at + v3(-x, 0.0, -z), at + v3(x, 0.014, z), wood);
    let (col, r, tall) = [([178, 38, 26, 150], 0.042, 0.9f32), ([64, 116, 40, 120], 0.04, 1.25), ([70, 34, 66, 190], 0.04, 1.4), ([214, 128, 34, 90], 0.045, 1.0)].at(if seed == GRAPES {
        2
    } else {
        hash(seed) as usize % 4
    });
    if !top {
        slab(m, tex::FLAT, at + v3(-x + 0.01, 0.014, -z + 0.01), at + v3(x - 0.01, y - 0.07, z - 0.01), crate::mesh::shade(col, 0.7));
        return;
    }
    slab(m, tex::FLAT, at + v3(-x + 0.01, 0.014, -z + 0.01), at + v3(x - 0.01, y - 0.09, z - 0.01), crate::mesh::shade(col, 0.6));
    for i in 0..6 {
        for j in 0..4 {
            let h = hash(seed ^ (i * 7 + j * 31 + 5));
            let q = v3((i as f32 - 2.5) * 0.088 + (unit(h) - 0.5) * 0.02, y - 0.055 + unit(hash(h)) * 0.02, (j as f32 - 1.5) * 0.09);
            ball(m, at + q, r, tall.min(1.1), crate::mesh::shade(col, 0.85 + unit(h ^ 9) * 0.3));
        }
    }
}
fn churn(m: &mut Mesh, at: V3) {
    let p = [(0.0, 0.0), (0.0, 0.165), (0.03, 0.17), (0.42, 0.17), (0.5, 0.14), (0.54, 0.105), (0.62, 0.105), (0.63, 0.125), (0.665, 0.125), (0.68, 0.05), (0.7, 0.045), (0.7, 0.0)];
    m.tube(tex::FLAT, &p.map(|(y, r)| (at + UP * y, r)), 14, [176, 180, 184, 200], false);
    for side in [-1.0f32, 1.0] {
        let q = |x: f32, y: f32| (at + v3(side * x, y, 0.0), 0.011);
        m.tube(tex::FLAT, &[q(0.14, 0.5), q(0.2, 0.49), q(0.2, 0.36), q(0.165, 0.34)], 6, [150, 154, 158, 190], false);
    }
}
fn sack(m: &mut Mesh, at: V3, seed: u32) {
    let col = crate::mesh::shade([186, 160, 118, 20], 0.88 + unit(hash(seed)) * 0.2);
    let start = m.verts.len();
    let p = [(-0.42, 0.02), (-0.39, 0.1), (-0.3, 0.2), (-0.1, 0.225), (0.12, 0.23), (0.3, 0.205), (0.39, 0.11), (0.41, 0.035), (0.45, 0.06)];
    m.tube(tex::FABRIC, &p.map(|(x, r)| (v3(x, 0.0, 0.0), r)), 12, col, true);
    let turn = Xf::yaw((unit(hash(seed ^ 5)) - 0.5) * 0.12, at + UP * 0.105);
    for v in m.verts.iter_mut().skip(start) {
        let [x, y, z] = v.pos;
        // It flattens under its own weight.
        v.pos = turn.point(v3(x, y * 0.47 * if y < 0.0 { 0.9 } else { 1.0 }, z)).arr();
    }
}
fn bricks(m: &mut Mesh, at: V3) {
    let wood = [150, 120, 82, 30];
    for x in [-0.4, 0.0, 0.4] {
        slab(m, tex::WOOD, at + v3(x - 0.05, 0.0, -0.4), at + v3(x + 0.05, 0.09, 0.4), wood);
    }
    for k in 0..5 {
        let z = -0.35 + k as f32 * 0.175;
        slab(m, tex::WOOD, at + v3(-0.48, 0.09, z - 0.05), at + v3(0.48, 0.115, z + 0.05), wood);
    }
    m.boxed(tex::BRICK, Xf::at(at + v3(0.0, 0.42, 0.0)), v3(0.46, 0.305, 0.39), 1.6, [214, 150, 122, 40]);
    for z in [-0.2, 0.2] {
        for (a, b) in
            [(v3(-0.464, 0.115, z - 0.012), v3(-0.458, 0.728, z + 0.012)), (v3(0.458, 0.115, z - 0.012), v3(0.464, 0.728, z + 0.012)), (v3(-0.464, 0.724, z - 0.012), v3(0.464, 0.73, z + 0.012))]
        {
            slab(m, tex::FLAT, at + a, at + b, [38, 40, 44, 160]);
        }
    }
}
/// Belongings of a household on the move.
fn belonging(m: &mut Mesh, at: V3, k: u32) {
    let card = [176, 134, 88, 26];
    let carton = |m: &mut Mesh, at: V3, h: V3| {
        m.boxed(tex::PLASTER, Xf::at(at + UP * h.y), h, 1.0, card);
        m.boxed(tex::FLAT, Xf::at(at + UP * h.y), v3(0.035, h.y + 0.0015, h.z + 0.0015), 1.0, [198, 172, 120, 140]);
    };
    match k % 6 {
        0 => {
            carton(m, at, v3(0.38, 0.27, 0.34));
            carton(m, at + v3(0.05, 0.54, -0.02), v3(0.27, 0.11, 0.24));
        }
        1 => {
            // Washing machine.
            m.boxed(tex::FLAT, Xf::at(at + UP * 0.38), v3(0.3, 0.38, 0.29), 1.0, [232, 233, 230, 170]);
            let c = at + v3(0.0, 0.36, 0.29);
            m.tube(tex::FLAT, &[(c, 0.19), (c + v3(0.0, 0.0, 0.03), 0.185), (c + v3(0.0, 0.0, 0.032), 0.145)], 20, ZINC, false);
            m.tube(tex::FLAT, &[(c + v3(0.0, 0.0, 0.02), 0.145), (c + v3(0.0, 0.0, 0.04), 0.1)], 20, [34, 40, 46, 250], true);
            slab(m, tex::FLAT, at + v3(-0.29, 0.66, 0.285), at + v3(0.29, 0.74, 0.296), [206, 208, 206, 170]);
        }
        2 => {
            // Armchair.
            let c = [92, 104, 88, 20];
            let pad = |m: &mut Mesh, a: V3, b: V3, r: f32| m.tube(tex::FABRIC, &[(at + a, r * 0.6), (at + a + (b - a) * 0.05, r), (at + b - (b - a) * 0.05, r), (at + b, r * 0.6)], 12, c, true);
            pad(m, v3(-0.26, 0.26, 0.03), v3(0.26, 0.26, 0.03), 0.16);
            pad(m, v3(-0.26, 0.27, -0.12), v3(0.26, 0.27, -0.12), 0.16);
            pad(m, v3(-0.32, 0.5, -0.24), v3(0.32, 0.5, -0.24), 0.13);
            pad(m, v3(-0.31, 0.64, -0.27), v3(0.31, 0.64, -0.27), 0.1);
            for x in [-0.33, 0.33] {
                pad(m, v3(x, 0.4, -0.26), v3(x, 0.4, 0.24), 0.1);
                for z in [-0.25, 0.2] {
                    m.tube(tex::WOOD, &[(at + v3(x * 0.9, 0.0, z), 0.018), (at + v3(x * 0.9, 0.3, z), 0.026)], 7, [96, 66, 42, 90], false);
                }
            }
        }
        3 => {
            // Carpets rolled and stood on end.
            for (x, z, r, h, c) in [(-0.16, 0.05, 0.12, 0.76, [132, 48, 40, 14]), (0.14, -0.08, 0.1, 0.72, [58, 72, 96, 14]), (0.12, 0.16, 0.085, 0.68, [168, 146, 104, 14])] {
                let b = at + v3(x, 0.0, z);
                m.tube(tex::FABRIC, &[(b, r), (b + UP * h, r), (b + UP * h, r * 0.25), (b + UP * (h - 0.1), r * 0.25)], 14, c, false);
                m.tube(tex::FLAT, &[(b + UP * (h * 0.6), r + 0.004), (b + UP * (h * 0.6 + 0.02), r + 0.004)], 14, [222, 214, 190, 40], false);
            }
        }
        4 => {
            // Suitcases.
            for (y, h, c) in [(0.0, v3(0.36, 0.12, 0.25), [84, 52, 36, 120]), (0.25, v3(0.3, 0.1, 0.21), [48, 62, 80, 110])] {
                m.boxed(tex::FLAT, Xf::at(at + UP * (y + h.y)), h, 1.0, c);
                for x in [-0.18, 0.18] {
                    m.boxed(tex::FLAT, Xf::at(at + v3(x, y + h.y, 0.0)), v3(0.02, h.y + 0.004, h.z + 0.004), 1.0, crate::mesh::shade(c, 0.6));
                }
                let q = at + v3(0.0, y + h.y, h.z);
                m.tube(tex::FLAT, &[(q + v3(-0.07, 0.0, 0.0), 0.01), (q + v3(-0.05, 0.0, 0.035), 0.01), (q + v3(0.05, 0.0, 0.035), 0.01), (q + v3(0.07, 0.0, 0.0), 0.01)], 6, cars::DARK, false);
            }
        }
        _ => {
            carton(m, at, v3(0.3, 0.34, 0.3));
            // A standing lamp's shade on top.
            let b = at + v3(0.06, 0.69, 0.0);
            m.tube(tex::FABRIC, &[(b, 0.15), (b + UP * 0.2, 0.1)], 16, [226, 208, 168, 20], true);
        }
    }
}
/// A heap filling a tub, or a cone on the ground with `tub` unset; `k` runs from nought to one.
fn gravel(m: &mut Mesh, half: V2, tall: f32, k: f32, tub: bool, col: [u8; 4]) {
    let n = 14;
    let p = |i: i32, j: i32| {
        let (a, b) = (i as f32 / n as f32 * 2.0 - 1.0, j as f32 / n as f32 * 2.0 - 1.0);
        let rough = (noise(a * 6.0 + 3.0, b * 9.0, 77, 0) - 0.5) * 0.11;
        let y = if tub { k * tall * 0.72 + k * 0.42 * (1.0 - a * a) * (1.0 - b * b) + rough } else { tall * (1.0 - a.hypot(b)).max(0.0).powf(1.15) * (1.0 + rough) - 0.02 };
        v3(a * half.x, if tub { y.max(0.01) } else { y }, b * half.y)
    };
    for i in 0..n {
        for j in 0..n {
            let q = [p(i, j + 1), p(i + 1, j + 1), p(i + 1, j), p(i, j)];
            m.quad(tex::ROCK, q, q.map(|v| [v.x * 1.4, v.z * 1.4]), col);
        }
    }
}
/// A length of trunk across the bed, bark around and fresh wood at the ends.
fn log(m: &mut Mesh, at: V3, k: u32) {
    let r = 0.1 + unit(hash(k ^ 0x106)) * 0.016;
    let c = at + UP * (r + 0.002);
    let bark = crate::mesh::shade([112, 84, 62, 10], 0.8 + unit(hash(k)) * 0.35);
    m.tube(tex::BARK, &[(c - v3(0.44, 0.0, 0.0), r), (c, r * 0.97), (c + v3(0.44, 0.0, 0.0), r * 0.94)], 12, bark, false);
    for x in [-1.0f32, 1.0] {
        let e = c + v3(0.44 * x, 0.0, 0.0);
        m.tube(tex::WOOD, &[(e, r * 0.95), (e + v3(0.004 * x, 0.0, 0.0), r * 0.9)], 12, [214, 172, 116, 20], true);
        m.tube(tex::WOOD, &[(e + v3(0.004 * x, 0.0, 0.0), r * 0.4), (e + v3(0.006 * x, 0.0, 0.0), r * 0.36)], 12, [168, 120, 74, 20], true);
    }
}
/// A foam box of fish on ice.
fn icebox(m: &mut Mesh, at: V3, seed: u32, top: bool) {
    let (x, z, foam) = (0.29, 0.2, [236, 238, 238, 30]);
    slab(m, tex::FLAT, at + v3(-x, 0.0, -z), at + v3(x, 0.02, z), foam);
    for s in [-1.0f32, 1.0] {
        slab(m, tex::FLAT, at + v3(s * x - 0.014, 0.0, -z), at + v3(s * x + 0.014, 0.22, z), foam);
        slab(m, tex::FLAT, at + v3(-x, 0.0, s * z - 0.014), at + v3(x, 0.22, s * z + 0.014), foam);
    }
    slab(m, tex::PLASTER, at + v3(-x + 0.01, 0.02, -z + 0.01), at + v3(x - 0.01, 0.16, z - 0.01), [222, 234, 240, 190]);
    if !top {
        return;
    }
    for k in 0..5 {
        let h = hash(seed ^ (k * 53 + 11));
        let col = [[128, 146, 160, 220], [172, 180, 184, 220], [190, 112, 96, 200]].at(h as usize % 3);
        let c = at + v3((unit(h) - 0.5) * 0.04, 0.175, (k as f32 - 2.0) * 0.07);
        let p = [(-0.2, 0.004), (-0.16, 0.02), (-0.06, 0.034), (0.06, 0.03), (0.15, 0.01), (0.17, 0.008), (0.22, 0.03), (0.225, 0.002)];
        m.tube(tex::FLAT, &p.map(|(a, r)| (c + v3(a, 0.0, 0.0), r)), 8, col, false);
    }
}
/// The seed that fills a crate with grapes.
const GRAPES: u32 = 0x6EA9E;
/// One piece of goods standing at `at`.
fn piece(m: &mut Mesh, goods: Goods, at: V3, k: u32, top: bool) {
    match goods {
        Goods::Crates => crate_of(m, at, k / 3, top),
        Goods::Churns => churn(m, at),
        Goods::Sacks => sack(m, at, k),
        Goods::Bricks => bricks(m, at),
        Goods::Boxes => belonging(m, at, k),
        Goods::Logs => log(m, at, k),
        Goods::Fish => icebox(m, at, k, top),
        Goods::Grapes => crate_of(m, at, GRAPES, top),
        Goods::Gravel | Goods::Grain | Goods::None => {}
    }
}
fn load(form: Form, goods: Goods, count: u8, tied: bool) -> Mesh {
    let mut m = Mesh::default();
    let r = room(form);
    if goods.loose() {
        let mut g = Mesh::default();
        gravel(&mut g, v2(r.half - 0.1, (r.b - r.a) * 0.5 - 0.02), r.tall, f32::from(count) / 12.0, true, goods.dust());
        m.append(&g, Xf::at(v3(0.0, r.floor, (r.a + r.b) * 0.5)), None);
        return m;
    }
    let all = slots(form, goods);
    let used = all.get(..usize::from(count).min(all.len())).unwrap_or_default();
    let (size, _) = goods.size();
    for (k, at) in used.iter().enumerate() {
        let top = !used.iter().any(|o| (o.x - at.x).abs() < 0.01 && (o.z - at.z).abs() < 0.01 && o.y > at.y);
        piece(&mut m, goods, *at, k as u32, top);
    }
    if let (true, Some(end)) = (tied && matches!(form, Form::Open | Form::Tent), used.last()) {
        // Webbing over the top, drawn tight to the floor on both sides.
        let (a, b) = (r.a + 0.1, end.z + size.z * 0.5);
        let n = ((b - a) / 0.9).ceil().max(1.0) as i32;
        let half = r.half - 0.08;
        for i in 0..n {
            let z = lerp(a, b, (i as f32 + 0.5) / n as f32);
            let top = used.iter().filter(|s| (s.z - z).abs() < size.z * 0.6).map(|s| s.y + size.y).fold(r.floor + 0.1, f32::max) + 0.03;
            let web = [222, 120, 30, 60];
            slab(&mut m, tex::FLAT, v3(-half, top, z - 0.025), v3(half, top + 0.004, z + 0.025), web);
            for x in [-half, half] {
                slab(&mut m, tex::FLAT, v3(x - 0.003, r.floor, z - 0.025), v3(x + 0.003, top + 0.004, z + 0.025), web);
            }
            slab(&mut m, tex::FLAT, v3(half - 0.01, r.floor + 0.2, z - 0.035), v3(half + 0.012, r.floor + 0.3, z + 0.035), STEEL);
        }
    }
    m
}
/// The belt that carries gravel up into a tub; it reaches along +x from its foot.
fn conveyor() -> Mesh {
    let mut m = Mesh::default();
    let (a, b) = (v3(-1.2, 0.45, 0.0), v3(2.5, 3.0, 0.0));
    let d = (b - a).norm();
    let up = v3(-d.y, d.x, 0.0);
    let blue = [44, 84, 122, 110];
    let bar = Xf { x: d, y: up, z: v3(0.0, 0.0, 1.0), t: (a + b) * 0.5 };
    let long = (b - a).len() * 0.5;
    for z in [-0.3, 0.3] {
        m.boxed(tex::FLAT, bar.then(Xf::at(v3(0.0, 0.0, z))), v3(long, 0.07, 0.03), 1.0, blue);
    }
    m.boxed(tex::FLAT, bar.then(Xf::at(v3(0.0, 0.05, 0.0))), v3(long, 0.015, 0.27), 1.0, [30, 30, 32, 40]);
    for k in 0..14 {
        m.boxed(tex::ROCK, bar.then(Xf::at(v3(lerp(-long, long, k as f32 / 13.0), 0.075, (k % 3) as f32 * 0.05 - 0.05))), v3(0.07, 0.02, 0.1), 1.0, [170, 162, 148, 16]);
    }
    for end in [a, b] {
        m.tube(tex::FLAT, &[(end - v3(0.0, 0.0, 0.32), 0.09), (end + v3(0.0, 0.0, 0.32), 0.09)], 12, STEEL, true);
    }
    for z in [-0.3f32, 0.3] {
        m.tube(tex::FLAT, &[(v3(-0.4, 0.3, z * 1.7), 0.03), (v3(1.3, 2.12, z), 0.03)], 8, blue, false);
        m.tube(tex::FLAT, &[(v3(-0.4, 0.3, z * 1.7), 0.03), (v3(-1.0, 0.56, z), 0.03)], 8, blue, false);
        let w = v3(-0.4, 0.3, z * 1.9);
        m.tube(tex::FLAT, &[(w, 0.0), (w, 0.3), (w + v3(0.0, 0.0, 0.13 * z.signum()), 0.3), (w + v3(0.0, 0.0, 0.13 * z.signum()), 0.0)], 16, cars::TYRE, false);
    }
    // Hopper at the foot.
    for (n, out) in [(v3(0.0, 0.0, 1.0), 0.34), (v3(0.0, 0.0, -1.0), 0.34)] {
        let c = v3(-1.15, 0.6, 0.0) + n * out;
        sheet(&mut m, tex::FLAT, [c + v3(-0.35, -0.12, 0.0), c + v3(0.4, 0.1, 0.0), c + v3(0.45, 0.45, 0.0) + n * 0.2, c + v3(-0.45, 0.3, 0.0) + n * 0.2], blue);
    }
    m
}

/// Lettering of a firm on both sides of a body, or on the cab doors where the body has no walls.
fn lettering(form: Form, firm: usize) -> Mesh {
    let (r, s) = (room(form), spec(form));
    let (sheet, uv) = crate::cargo::strip(firm);
    let [[_, low], _, [_, high], _] = uv;
    let mut m = Mesh::default();
    let n = 6;
    for i in 0..n {
        for side in [1.0f32, -1.0] {
            let k = |i: i32| i as f32 / n as f32;
            let p = |i: i32, v: f32| {
                let q = match form {
                    Form::Box | Form::Cold | Form::Tent => {
                        let wide = if form == Form::Box { 3.0 } else { 4.0 };
                        v3(r.half + 0.026, r.floor + 0.8 + v * wide * 0.25, (r.a + r.b) * 0.5 + (0.5 - k(i)) * wide)
                    }
                    _ => {
                        let z = s.cab_end() - 0.36 - k(i) * 0.84;
                        s.skin(s.station(z), s.belt - 0.42 + v * 0.21, 0.007)
                    }
                };
                v3(q.x * side, q.y, q.z)
            };
            let u = |i: i32| if side > 0.0 { k(i) } else { 1.0 - k(i) };
            let (a, b) = if side > 0.0 { (i, i + 1) } else { (i + 1, i) };
            m.quad(sheet, [p(a, 0.0), p(b, 0.0), p(b, 1.0), p(a, 1.0)], [[u(a), low], [u(b), low], [u(b), high], [u(a), high]], [255, 255, 255, 120]);
        }
    }
    m
}

type Loads = HashMap<(usize, usize, u8, bool), Shared>;
pub struct Rack {
    /// Pieces of every body, near and far.
    bodies: Vec<[Vec<(Shared, Move, bool)>; 2]>,
    /// The same bodies in one piece, for distance and shadows.
    far: Vec<Shared>,
    items: Vec<Vec<Shared>>,
    letters: Vec<Vec<Shared>>,
    /// Heaps on the ground, of gravel and of grain.
    pub heap: [Shared; 2],
    pub belt: Shared,
    loads: RefCell<Loads>,
}
impl Rack {
    pub fn new() -> Self {
        let up = |m: &Mesh| Rc::new(m.upload());
        let parts = |fine: bool| FORMS.map(|f| pieces(f, fine));
        let (near, far) = (parts(true), parts(false));
        let whole = far.iter().map(|l| {
            let mut m = Mesh::default();
            for p in l {
                let at = match p.moves {
                    Move::Still => Xf::ID,
                    Move::Swing(at, ..) | Move::Roll(at) | Move::Hang(at) => Xf::at(at),
                    Move::Ram(..) => continue,
                };
                m.append(&p.mesh, at, None);
            }
            up(&m)
        });
        let list = |l: &Vec<Piece>| l.iter().map(|p| (up(&p.mesh), p.moves, p.cloth)).collect::<Vec<_>>();
        let heap = [Goods::Gravel, Goods::Grain].map(|g| {
            let mut heap = Mesh::default();
            gravel(&mut heap, v2(1.0, 1.0), 0.62, 1.0, false, g.dust());
            up(&heap)
        });
        let items = GOODS.map(|g| {
            (0..if g.loose() { 0 } else { 6 })
                .map(|k| {
                    let mut m = Mesh::default();
                    piece(&mut m, g, V3::default(), if g == Goods::Crates { k * 3 } else { k }, true);
                    up(&m)
                })
                .collect()
        });
        Self {
            far: whole.collect(),
            bodies: near.iter().zip(&far).map(|(a, b)| [list(a), list(b)]).collect(),
            items: items.to_vec(),
            letters: FORMS.map(|f| (0..crate::cargo::FIRMS.len()).map(|k| up(&lettering(f, k))).collect()).to_vec(),
            heap,
            belt: up(&conveyor()),
            loads: RefCell::default(),
        }
    }
    pub fn whole(&self, form: Form) -> Option<&Shared> {
        self.far.get(form.index().checked_sub(1)?)
    }
    /// One piece of goods, for hands and heaps on the ground.
    pub fn item(&self, goods: Goods, k: usize) -> Option<&Shared> {
        let l = self.items.get(GOODS.iter().position(|g| *g == goods)?)?;
        l.get(k % l.len().max(1))
    }
    pub fn letters(&self, form: Form, firm: usize) -> Option<&Shared> {
        self.letters.get(form.index().checked_sub(1)?)?.get(firm)
    }
    pub fn load(&self, b: &Bed) -> Option<Shared> {
        if b.count == 0 || b.goods == Goods::None {
            return None;
        }
        let key = (b.form.index(), GOODS.iter().position(|g| *g == b.goods)?, b.count, b.tied);
        let mut all = self.loads.borrow_mut();
        if all.len() > 40 {
            all.clear();
        }
        Some(all.entry(key).or_insert_with(|| Rc::new(load(b.form, b.goods, b.count, b.tied).upload())).clone())
    }
    /// Hands over every piece of an open or closed body in its place; `cloth` tells canvas from paint.
    pub fn pieces(&self, b: &Bed, far: bool, add: &mut dyn FnMut(&Shared, Xf, bool)) {
        let Some(l) = b.form.index().checked_sub(1).and_then(|i| self.bodies.get(i)).and_then(|l| l.get(usize::from(far))) else { return };
        let (tub, k, lean) = (b.tub(), smooth(0.0, 1.0, b.gate), smooth(0.0, 1.0, b.lift) * TILT);
        for (mesh, moves, cloth) in l {
            let at = match *moves {
                Move::Still => tub,
                Move::Swing(at, axis, angle) if axis.y > 0.5 => tub.then(Xf::yaw(-angle * k, at)),
                // The flap goes up before the tailgate comes down.
                Move::Swing(at, axis, angle) => tub.then(Xf { t: at, ..Xf::axis(axis, angle * if b.form == Form::Tent { smooth(0.45, 1.0, b.gate) } else { k }) }),
                Move::Roll(at) => {
                    let k = smooth(0.0, 0.55, b.gate);
                    tub.then(Xf::at(at)).scaled(v3(1.0, 1.0 - k * 0.94, 1.0 + k * 5.0))
                }
                Move::Hang(at) => tub.then(Xf { t: at, ..Xf::axis(v3(1.0, 0.0, 0.0), -lean) }),
                Move::Ram(from, to) => {
                    let to = tub.point(to);
                    let d = to - from;
                    let y = d.norm();
                    let x = v3(1.0, 0.0, 0.0);
                    Xf { x, y, z: x.cross(y), t: from }.scaled(v3(1.0, d.len(), 1.0))
                }
            };
            add(mesh, at, *cloth);
        }
    }
}
/// Canvas colours: green, blue, grey and sand.
pub fn canvas(plate: u32) -> [f32; 4] {
    [[0.2, 0.3, 0.22, 0.2], [0.16, 0.26, 0.42, 0.2], [0.42, 0.43, 0.42, 0.2], [0.62, 0.55, 0.42, 0.2]].at(hash(plate) as usize % 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goods_stay_inside_every_body() {
        for f in FORMS {
            let r = room(f);
            assert!(r.b - r.a > 3.0 && r.floor > spec(f).wheel * 2.0, "{f:?}");
            for g in GOODS.into_iter().filter(|g| !g.loose()) {
                let (size, _) = g.size();
                let all = slots(f, g);
                assert!(all.len() >= 4, "{f:?} {g:?} {}", all.len());
                for s in all {
                    assert!(s.x.abs() + size.x * 0.5 <= r.half && s.z - size.z * 0.5 >= r.a && s.z + size.z * 0.5 <= r.b, "{f:?} {g:?} {s:?}");
                }
            }
        }
    }
    #[test]
    fn only_loose_goods_slide_and_only_when_pushed() {
        let run = |tied: bool, along: f32| {
            let mut b = Bed { goods: Goods::Crates, count: 12, tied, ..Bed::new(Form::Open) };
            for _ in 0..240 {
                b.sway(along, 0.0, 12.0, 1.0 / 120.0);
            }
            b
        };
        assert_eq!(run(true, 8.0).shift.y, 0.0);
        assert_eq!(run(false, 2.0).shift.y, 0.0);
        let loose = run(false, 6.0);
        assert!(loose.shift.y > 0.3 && loose.knock > 0.5, "{loose:?}");
    }
    #[test]
    fn a_raised_tub_lifts_its_front_and_keeps_its_hinge() {
        let r = room(Form::Tip);
        let up = Bed { lift: 1.0, ..Bed::new(Form::Tip) }.tub();
        assert!(up.point(v3(0.0, r.floor, r.a)).y > r.floor + 2.0);
        assert!((up.point(pivot()) - pivot()).len() < 1e-4);
    }
}
