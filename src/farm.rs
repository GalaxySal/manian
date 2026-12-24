//! Farms by the country roads: the field that ripens and is cut, the yard, its hands and the tractor.
use crate::agents::{Mind, Person, Rider, Role};
use crate::audio::{self, Snd};
use crate::cars;
use crate::desk::{Desk, Pen, Tap};
use crate::ffi::Instance;
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, Shared, WHITE, shade};
use crate::people::Dress;
use crate::phys::Controls;
use crate::props;
use crate::render::{Buffer, Object, Scene, Trees, instances};
use crate::stock;
use crate::suite::money;
use crate::tex;
use crate::tractor::{HEAD, REACH};
use crate::ui::{Font, icon, tr};
use crate::world::{COUNTRY, HALF_W, World, Zone, ci};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::rc::Rc;

/// Side of one patch of crop, and patches along and across a field.
const PATCH: f32 = 2.2;
const NX: usize = 48;
const NY: usize = 30;
const SIZE: usize = NX * NY;
const LONG: f32 = NX as f32 * PATCH * 0.5;
const WIDE: f32 = NY as f32 * PATCH * 0.5;
/// Patches in one drawn block.
const BX: usize = 12;
const BY: usize = 10;
const BLOCKS: usize = (NX / BX) * (NY / BY);
/// Side of the square a block is culled by.
const SPAN: f32 = BX as f32 * PATCH + 4.0;
/// Hours from sowing to a ripe field.
const SEASON: f32 = 72.0;
const NEAR: f32 = 300.0;
const HANDS: usize = 6;
/// Rows the hands work; the tractor has the rest.
const BY_HAND: usize = 15;
const SHEAF: u32 = 8;
const LOAD: u32 = 18;
const WAGE: [i64; 2] = [3, 1];
pub const COOP: [&str; 2] = ["Toprak Birliği", "Growers' Union"];

#[derive(Clone, Copy, Debug)]
pub struct Farm {
    pub mid: V2,
    /// Direction of the rows; the yard lies at the far end against it.
    pub ax: V2,
    /// Unit vector towards the road, and where the track joins it.
    pub road: V2,
    pub gate: V2,
    pub near: &'static str,
}
/// What a farm grows; every third one has sunflowers instead of wheat.
fn sunny(k: usize) -> bool {
    k % 3 == 1
}
impl Farm {
    fn at(&self, x: f32, y: f32) -> V2 {
        self.mid + self.ax * x + self.road * y
    }
    /// Along the rows and towards the road.
    pub fn local(&self, p: V2) -> V2 {
        v2((p - self.mid).dot(self.ax), (p - self.mid).dot(self.road))
    }
    /// Places in the yard count from the near edge of the field.
    pub fn edge(&self) -> V2 {
        v2(-LONG, 0.0)
    }
    pub fn beside(&self, p: V2) -> V2 {
        self.at(p.x - LONG, p.y)
    }
    pub fn barn(&self) -> V2 {
        self.at(-LONG - 27.0, -6.0)
    }
    fn wagon(&self) -> V2 {
        self.at(-LONG - 6.0, -9.0)
    }
    fn table(&self) -> V2 {
        self.at(-LONG - 13.0, 9.0)
    }
    /// Whether `p` belongs to the field or the yard, grown by `r`.
    pub fn owns(&self, p: V2, r: f32) -> bool {
        let q = self.local(p);
        (-LONG - 42.0 - r..LONG + 6.0 + r).contains(&q.x) && q.y.abs() < WIDE + r
    }
    pub fn tilled(&self, p: V2) -> bool {
        let q = self.local(p);
        q.x.abs() < LONG + 1.5 && q.y.abs() < WIDE + 1.5
    }
}

/// One farm beside a level stretch of road near each settlement of a kind that has room for it.
pub fn lay_out(w: &World, fits: impl Fn(&crate::world::Place) -> bool) -> Vec<Farm> {
    let mut out: Vec<Farm> = Vec::new();
    for q in w.places.iter().filter(|q| fits(q)) {
        let (i, j) = q.node;
        let edges = w.edges_in(i - 16, j - 16, i + 16, j + 16);
        let mut best: Option<(f32, Farm)> = None;
        for e in edges.iter().filter(|e| e.class >= COUNTRY && e.pts.len() > 3) {
            let (a, b) = (e.pts.at(2), e.pts.at(3));
            let t = (b - a).norm();
            for (s, dir) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let road = t.perp() * s;
                let ax = t * dir;
                let mid = b - road * (WIDE + HALF_W.at(e.class as usize) + 9.0);
                let f = Farm { mid, ax, road, gate: V2::default(), near: q.name };
                if out.iter().chain(&w.farms).any(|o| (o.mid - mid).len() < 260.0) {
                    continue;
                }
                let mut span = (f32::MAX, f32::MIN);
                let level = (0..7).all(|x| {
                    (0..4).all(|y| {
                        let p = f.at(lerp(-LONG - 42.0, LONG + 4.0, x as f32 / 6.0), lerp(-WIDE, WIDE, y as f32 / 3.0));
                        let h = w.height(p);
                        let (a, b) = World::cell_of(p);
                        span = (span.0.min(h), span.1.max(h));
                        h > 6.0 && h < 330.0 && span.1 - span.0 < 13.0 && w.zone.at(ci(a, b)) == Zone::Wild
                    })
                });
                if !level || best.as_ref().is_some_and(|b| b.0 <= span.1 - span.0) {
                    continue;
                }
                let free = (0..9).all(|x| {
                    (0..5).all(|y| {
                        let p = f.at(lerp(-LONG - 42.0, LONG + 4.0, x as f32 / 8.0), lerp(-WIDE, WIDE, y as f32 / 4.0));
                        edges.iter().filter(|e| e.pts.first().is_some_and(|q| (*q - p).len() < 180.0)).all(|e| e.nearest(p).0 > HALF_W.at(e.class as usize) + 4.5)
                    })
                });
                if free {
                    let from = f.at(-LONG - 16.0, WIDE);
                    let gate = edges.iter().filter(|e| e.class >= COUNTRY).map(|e| e.nearest(from)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(from, |n| n.1);
                    best = Some((span.1 - span.0, Farm { gate, ..f }));
                }
            }
        }
        out.extend(best.map(|b| b.1));
    }
    out
}

/// The barn in its own frame, its open front towards −z, and the footprints of its walls.
pub fn barn() -> (Mesh, Vec<[f32; 4]>) {
    let mut m = Mesh::default();
    let red = [134, 66, 46, 30];
    let trim = [206, 196, 176, 40];
    let (w, l, eave, ridge) = (5.4f32, 7.6f32, 4.3f32, 7.0f32);
    let mut wall = |a: V2, b: V2, y0: f32, y1: f32| {
        let (d, n) = ((b - a).len(), ((b - a).len() / 0.3).ceil().max(1.0) as i32);
        let t = (b - a).norm();
        for i in 0..n {
            let c = a + t * ((i as f32 + 0.5) * d / n as f32);
            let col = shade(red, 0.86 + 0.24 * unit(hash2(i, (a.x * 7.0) as i32, 5)));
            let f = Xf { x: t.at(0.0), y: UP, z: t.at(0.0).cross(UP), t: c.at((y0 + y1) * 0.5) };
            m.boxed(tex::WOOD, f, v3(d / n as f32 * 0.5 - 0.006, (y1 - y0) * 0.5, 0.045), 2.0, col);
        }
    };
    wall(v2(-w, -l), v2(-w, l), -1.6, eave);
    wall(v2(w, -l), v2(w, l), -1.6, eave);
    wall(v2(-w, l), v2(w, l), -1.6, eave);
    wall(v2(-w, -l), v2(-2.7, -l), -1.6, eave);
    wall(v2(2.7, -l), v2(w, -l), -1.6, eave);
    wall(v2(-2.7, -l), v2(2.7, -l), 3.7, eave);
    for z in [-l, l] {
        let n = 36;
        for i in 0..n {
            let x = lerp(-w, w, (i as f32 + 0.5) / n as f32);
            let top = (ridge - eave) * (1.0 - x.abs() / w);
            let col = shade(red, 0.86 + 0.24 * unit(hash2(i, z as i32, 9)));
            m.boxed(tex::WOOD, Xf::at(v3(x, eave + top * 0.5, z)), v3(w / n as f32 - 0.006, top * 0.5, 0.045), 2.0, col);
        }
        // Trim boards along the gable and at the corners.
        for s in [-1.0f32, 1.0] {
            let a = (ridge - eave).atan2(w);
            let f = Xf { t: v3(s * w * 0.5, (eave + ridge) * 0.5 - 0.08, z + z.signum() * 0.06), ..Xf::axis(v3(0.0, 0.0, 1.0), -s * a) };
            m.boxed(tex::WOOD, f, v3((w * w + (ridge - eave).powi(2)).sqrt() * 0.5, 0.1, 0.03), 2.0, trim);
            m.boxed(tex::WOOD, Xf::at(v3(s * w, eave * 0.5 - 0.6, z + z.signum() * 0.03)), v3(0.11, eave * 0.5 + 0.6, 0.06), 2.0, trim);
        }
    }
    // Hay door above the entrance, and a frame round it.
    m.boxed(tex::WOOD, Xf::at(v3(0.0, 5.2, -l - 0.06)), v3(0.62, 0.72, 0.03), 1.0, shade(red, 0.7));
    for (x, y, a, b) in [(0.0, 5.95, 0.72, 0.06), (0.0, 4.45, 0.72, 0.06), (-0.67, 5.2, 0.06, 0.78), (0.67, 5.2, 0.06, 0.78)] {
        m.boxed(tex::WOOD, Xf::at(v3(x, y, -l - 0.09)), v3(a, b, 0.03), 1.0, trim);
    }
    // Sliding doors pushed aside on their rail.
    m.boxed(tex::METAL, Xf::at(v3(0.0, 3.86, -l - 0.12)), v3(w, 0.04, 0.03), 1.0, [92, 94, 96, 150]);
    for s in [-1.0f32, 1.0] {
        let f = Xf::at(v3(s * 4.0, 1.86, -l - 0.12));
        m.boxed(tex::WOOD, f, v3(1.32, 1.92, 0.035), 1.6, shade(red, 1.12));
        for a in [-1.0f32, 1.0] {
            let d = Xf { t: f.t - v3(0.0, 0.0, 0.05), ..Xf::axis(v3(0.0, 0.0, 1.0), a * 0.97) };
            m.boxed(tex::WOOD, d, v3(2.18, 0.07, 0.016), 1.6, trim);
        }
        for (x, y, a, b) in [(0.0, 1.84, 1.32, 0.08), (0.0, -1.84, 1.32, 0.08), (-1.24, 0.0, 0.08, 1.92), (1.24, 0.0, 0.08, 1.92)] {
            m.boxed(tex::WOOD, Xf::at(f.t + v3(x, y, -0.05)), v3(a, b, 0.022), 1.6, trim);
        }
        // Roof with a short overhang, and the rafters under it.
        let a = (ridge - eave).atan2(w);
        let len = (w * w + (ridge - eave).powi(2)).sqrt() * 0.5 + 0.35;
        let r = Xf::axis(v3(0.0, 0.0, 1.0), -s * a);
        let c = v3(s * (w * 0.5 + 0.16), (eave + ridge) * 0.5 - 0.02, 0.0);
        m.boxed(tex::METAL, Xf { t: c, ..r }, v3(len, 0.04, l + 0.6), 2.4, [150, 148, 142, 110]);
        for i in 0..7 {
            m.boxed(tex::WOOD, Xf { t: c - v3(0.0, 0.14, 0.0) + v3(0.0, 0.0, lerp(-l + 0.2, l - 0.2, i as f32 / 6.0)), ..r }, v3(len - 0.4, 0.08, 0.05), 2.0, [150, 118, 82, 30]);
        }
    }
    for z in [-l * 0.5, 0.0, l * 0.5] {
        m.boxed(tex::WOOD, Xf::at(v3(0.0, eave - 0.1, z)), v3(w, 0.1, 0.08), 2.0, [150, 118, 82, 30]);
    }
    m.tube(tex::METAL, &[(v3(0.0, ridge + 0.03, -l - 0.6), 0.09), (v3(0.0, ridge + 0.03, l + 0.6), 0.09)], 8, [150, 148, 142, 110], true);
    // Bales along the back.
    let bale = props::build(props::BALE, false);
    for (x, y, z) in [(-4.0, 0.0, 6.2), (-2.4, 0.0, 6.3), (-0.8, 0.0, 6.2), (-3.2, 1.4, 6.2), (-1.6, 1.4, 6.3), (3.9, 0.0, 6.3)] {
        m.append(&bale, Xf::yaw(PI * 0.5 + x * 0.02, v3(x, y - 0.1, z)), None);
    }
    let solid = vec![[-w, -l, -w + 0.2, l], [w - 0.2, -l, w, l], [-w, l - 0.2, w, l], [-w, -l - 0.15, -2.7, -l + 0.1], [2.7, -l - 0.15, w, -l + 0.1], [-4.9, 5.4, 0.1, 7.2]];
    (m, solid)
}
/// Grain store standing on short legs.
pub fn silo() -> Mesh {
    let mut m = Mesh::default();
    let zinc = [178, 182, 184, 170];
    for i in 0..9 {
        let y = 0.6 + i as f32 * 0.8;
        m.tube(tex::METAL, &[(UP * y, 1.9), (UP * (y + 0.76), 1.9)], 24, shade(zinc, 0.94 + 0.06 * (i % 2) as f32), false);
        m.tube(tex::METAL, &[(UP * (y + 0.74), 1.93), (UP * (y + 0.82), 1.93)], 24, shade(zinc, 0.8), true);
    }
    m.tube(tex::METAL, &[(UP * 7.78, 2.0), (UP * 8.9, 0.4), (UP * 9.1, 0.36), (UP * 9.2, 0.0)], 24, zinc, false);
    m.tube(tex::CONCRETE, &[(-UP * 1.5, 2.1), (UP * 0.6, 2.1), (UP * 0.62, 0.0)], 24, WHITE, false);
    for i in 0..16 {
        m.tube(tex::FLAT, &[(v3(-0.18, 0.9 + i as f32 * 0.42, -1.97), 0.014), (v3(0.18, 0.9 + i as f32 * 0.42, -1.97), 0.014)], 5, [92, 94, 96, 150], true);
    }
    for x in [-0.2, 0.2] {
        m.tube(tex::FLAT, &[(v3(x, 0.7, -1.97), 0.018), (v3(x, 8.1, -1.97), 0.018)], 5, [92, 94, 96, 150], true);
    }
    m
}
/// Straw man in an old jacket, arms spread.
pub fn scarecrow() -> Mesh {
    let mut m = Mesh::default();
    let (wood, straw, coat) = ([126, 92, 60, 30], [214, 178, 96, 20], [74, 82, 104, 10]);
    m.tube(tex::WOOD, &[(-UP * 0.5, 0.035), (UP * 1.9, 0.03)], 7, wood, true);
    m.tube(tex::WOOD, &[(v3(-0.85, 1.42, 0.0), 0.022), (v3(0.85, 1.46, 0.0), 0.022)], 6, wood, true);
    m.tube(tex::FABRIC, &[(UP * 0.82, 0.24), (UP * 1.0, 0.2), (UP * 1.35, 0.21), (UP * 1.5, 0.12), (UP * 1.52, 0.05)], 12, coat, false);
    for s in [-1.0f32, 1.0] {
        m.tube(tex::FABRIC, &[(v3(s * 0.12, 1.43, 0.0), 0.085), (v3(s * 0.4, 1.4, 0.0), 0.075), (v3(s * 0.7, 1.41, 0.0), 0.09)], 9, coat, false);
        for k in 0..6 {
            let a = k as f32 - 2.5;
            m.tube(tex::FLAT, &[(v3(s * 0.68, 1.42, a * 0.012), 0.008), (v3(s * 0.86, 1.4 + a * 0.025, a * 0.03), 0.003)], 4, straw, false);
        }
    }
    m.tube(tex::FABRIC, &[(UP * 1.5, 0.05), (UP * 1.58, 0.1), (UP * 1.7, 0.115), (UP * 1.8, 0.09), (UP * 1.84, 0.0)], 12, [196, 176, 132, 10], false);
    m.tube(tex::FABRIC, &[(UP * 1.76, 0.24), (UP * 1.78, 0.235), (UP * 1.785, 0.12), (UP * 1.92, 0.09), (UP * 1.93, 0.0)], 14, [120, 92, 56, 10], false);
    m
}

/// Wide straw hat around the crown of the head.
fn straw_hat() -> Mesh {
    let mut m = Mesh::default();
    let c = v3(0.0, -0.105, 0.01);
    let straw = [218, 186, 120, 20];
    let ring = |y: f32, r: f32| (c + UP * y, r);
    m.tube(tex::FABRIC, &[ring(0.035, 0.265), ring(0.05, 0.262), ring(0.062, 0.18), ring(0.06, 0.118), ring(0.11, 0.112), ring(0.15, 0.098), ring(0.168, 0.06), ring(0.17, 0.0)], 28, straw, false);
    m.tube(tex::FABRIC, &[ring(0.052, 0.118), ring(0.046, 0.18), ring(0.034, 0.265)], 28, shade(straw, 0.62), false);
    m.tube(tex::FABRIC, &[ring(0.06, 0.1195), ring(0.09, 0.1165)], 28, [92, 44, 36, 20], false);
    m
}

#[derive(Clone)]
struct Plot {
    sown: f32,
    cut: Vec<bool>,
    bales: Vec<(V2, f32)>,
    /// Sheaves on the wagon.
    stock: u32,
}
impl Default for Plot {
    fn default() -> Self {
        Self { sown: -SEASON, cut: vec![false; SIZE], bales: Vec::new(), stock: 0 }
    }
}
impl Plot {
    fn left(&self) -> usize {
        self.cut.iter().filter(|c| !**c).count()
    }
    fn growth(&self, now: f32) -> f32 {
        ((now - self.sown) / SEASON).clamp(0.0, 1.0)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Task {
    Idle,
    /// Walking to a patch, then cutting it.
    Go(usize),
    Cut(usize, f32),
    Haul,
    Rest,
}
struct Hand {
    id: u32,
    row: usize,
    load: u32,
    task: Task,
}
pub struct Fields {
    plots: HashMap<usize, Plot>,
    here: Option<usize>,
    blocks: Vec<Option<Rc<Buffer>>>,
    stale: Vec<bool>,
    shown: f32,
    hands: Vec<Hand>,
    /// The foreman, the working tractor and the one free to use.
    boss: u32,
    pub tractors: [u32; 2],
    /// Taken on for the day, and the patches cut since then.
    pub hired: bool,
    pub count: u32,
    /// Wages not handed over yet, and the seconds until they are.
    due: (i64, f32),
    swing: f32,
    since: u32,
    /// Seconds before anyone comes back to work after being frightened off.
    pause: f32,
    wheat: [Shared; 2],
    sunflower: [Shared; 2],
    sickle: Shared,
    sheaf: Shared,
    wagon: Shared,
    heap: Shared,
    bale: Shared,
    pub glass: Shared,
    hat: Shared,
}
impl Fields {
    pub fn new() -> Self {
        let up = |m: &Mesh| Rc::new(m.upload());
        let (wagon, heap) = crate::tractor::wagon();
        Self {
            plots: HashMap::new(),
            here: None,
            blocks: (0..BLOCKS).map(|_| None).collect(),
            stale: vec![true; BLOCKS],
            shown: 0.0,
            hands: Vec::new(),
            boss: 0,
            tractors: [0; 2],
            hired: false,
            count: 0,
            due: (0, 0.0),
            swing: 0.0,
            since: 0,
            pause: 0.0,
            wheat: [up(&props::build(props::WHEAT, false)), up(&props::build(props::WHEAT, true))],
            sunflower: [false, true].map(|low| up(&props::build(props::SUNFLOWER, low))),
            sickle: up(&crate::tractor::sickle()),
            sheaf: up(&crate::tractor::sheaf()),
            wagon: up(&wagon),
            heap: up(&heap),
            bale: up(&props::build(props::BALE, false)),
            glass: up(&crate::brew::tea_glass(0.8)),
            hat: up(&straw_hat()),
        }
    }
    pub fn busy(&self) -> bool {
        self.swing > 0.0
    }
}
fn patch(f: &Farm, k: usize) -> V2 {
    f.at((k % NX) as f32 * PATCH + PATCH * 0.5 - LONG, (k / NX) as f32 * PATCH + PATCH * 0.5 - WIDE)
}
fn patch_at(f: &Farm, p: V2) -> Option<usize> {
    let q = f.local(p);
    let (x, y) = (((q.x + LONG) / PATCH).floor(), ((q.y + WIDE) / PATCH).floor());
    (x >= 0.0 && y >= 0.0 && x < NX as f32 && y < NY as f32).then_some(y as usize * NX + x as usize)
}

impl Game {
    fn plot(&self) -> Option<(Farm, &Plot)> {
        let k = self.fields.here?;
        Some((self.world.farms.get(k).copied()?, self.fields.plots.get(&k)?))
    }
    fn mow(&mut self, k: usize) -> bool {
        let Some(p) = self.fields.here.and_then(|h| self.fields.plots.get_mut(&h)) else { return false };
        let Some(c) = p.cut.get_mut(k).filter(|c| !**c) else { return false };
        *c = true;
        if let Some(s) = self.fields.stale.get_mut(k % NX / BX + k / NX / BY * (NX / BX)) {
            *s = true;
        }
        true
    }
    fn chaff(&mut self, at: V3, n: usize) {
        for _ in 0..n {
            let v = v3(self.rng.range(-0.9, 0.9), self.rng.range(0.4, 1.5), self.rng.range(-0.9, 0.9));
            let p = at + v3(self.rng.range(-0.5, 0.5), 0.3, self.rng.range(-0.5, 0.5));
            self.spark(p, v, 0.03, 0.02, 1.1, [0.86, 0.72, 0.4, 0.75], false, 1.6);
        }
    }
    /// Pays the player for cut patches: by hand is dearer than by machine.
    fn wage(&mut self, by_machine: bool) {
        if self.fields.hired {
            self.fields.count += 1;
            let extra = i64::from(self.fields.here.is_some_and(sunny));
            self.fields.due = (self.fields.due.0 + WAGE.at(usize::from(by_machine)) + extra, 2.0);
        }
    }
    /// Hands wages over in small sums instead of coin by coin.
    fn payday(&mut self, dt: f32) {
        let (sum, wait) = self.fields.due;
        self.fields.due.1 = wait - dt;
        if sum >= 20 || sum > 0 && wait <= 0.0 {
            self.fields.due.0 = 0;
            self.cell.why = Some(COOP.map(String::from));
            self.earn(sum);
        }
    }
    fn leave_farm(&mut self) {
        let ids: Vec<u32> = self.fields.hands.iter().map(|h| h.id).chain([self.fields.boss]).collect();
        self.people.retain(|p| !(p.mind == Mind::Reap && ids.contains(&p.id)));
        self.fields.hands.clear();
        (self.fields.boss, self.fields.hired, self.fields.count) = (0, false, 0);
        let [work, spare] = self.fields.tractors;
        let mine = [self.riding.unwrap_or(0), self.last_car];
        self.cars.retain(|c| !(c.car.id == work || c.car.id == spare) || mine.contains(&c.car.id));
        self.fields.tractors = [0; 2];
    }
    pub fn run_farm(&mut self, dt: f32) {
        self.payday(dt);
        let here = self.focus.xz();
        let near = if self.room.is_some() { self.fields.here } else { self.world.farms.iter().position(|f| (f.mid - here).len() < NEAR) };
        if near != self.fields.here {
            self.leave_farm();
            self.fields.here = near;
            self.fields.stale.fill(true);
            self.fields.blocks.fill(None);
            self.fields.shown = -1.0;
        }
        self.run_stock(near, dt);
        let Some(k) = near else { return };
        let now = self.hours();
        let plot = self.fields.plots.entry(k).or_default();
        // Once the last stalk is down the field is sown again overnight.
        if plot.left() == 0 && !(6.0..20.0).contains(&self.hour) {
            *plot = Plot { sown: now, ..Plot::default() };
        }
        let grown = plot.growth(now);
        if (grown - self.fields.shown).abs() > 0.04 {
            self.fields.shown = grown;
            self.fields.stale.fill(true);
        }
        self.sow();
        self.fields.pause = (self.fields.pause - dt).max(0.0);
        let Some(f) = self.world.farms.get(k).copied() else { return };
        self.staff(&f, grown);
        self.toil(&f, grown, dt);
        self.reap_by_machine(&f, grown, dt);
        self.reap_by_hand(&f, grown, dt);
    }
    /// Rebuilds one block of crop whose patches changed.
    fn sow(&mut self) {
        let Some(b) = self.fields.stale.iter().position(|s| *s) else { return };
        let Some((f, plot)) = self.plot() else { return };
        let g = self.fields.shown.max(0.0);
        let sunny = self.fields.here.is_some_and(sunny);
        let ripe = if sunny { v3(0.62, 0.86, 0.5).lerp(UP + v3(1.0, 0.0, 0.94), smooth(0.35, 0.8, g)) } else { v3(0.55, 0.74, 0.45).lerp(v3(0.98, 0.76, 0.54), smooth(0.55, 1.0, g)) };
        // Sunflowers all look east, as nearly as their rows let them.
        let rows = yaw_of(f.ax.at(0.0));
        let yaw = if sunny { rows + ((PI * 0.5 - rows) / (PI * 0.5)).round() * PI * 0.5 } else { rows };
        let (bx, by) = (b % (NX / BX), b / (NX / BX));
        let c = f.at((bx as f32 + 0.5) * BX as f32 * PATCH - LONG, (by as f32 + 0.5) * BY as f32 * PATCH - WIDE).at(0.0) - v3(SPAN * 0.5, 0.0, SPAN * 0.5);
        let mut list = Vec::with_capacity(BX * BY);
        for y in 0..BY {
            for x in 0..BX {
                let k = (by * BY + y) * NX + bx * BX + x;
                let p = patch(&f, k);
                let cut = plot.cut.at(k);
                let v = unit(hash(k as u32 ^ 0x77));
                let tall = if cut { if sunny { 0.0 } else { 0.15 } } else { (0.16 + 0.84 * g) * (0.92 + 0.16 * v) };
                let tint = if cut { v3(0.95, 0.8, 0.6) } else { ripe * (0.92 + 0.16 * v) };
                let xf = Xf::yaw(yaw + if !sunny && k.is_multiple_of(2) { PI } else { 0.0 }, p.at(self.world.height(p) - 0.03) - c).scaled(if sunny && !cut {
                    v3(1.0, tall, tall.max(0.4))
                } else {
                    v3(1.0, tall, 1.0)
                });
                list.push(Instance { rows: xf.rows(), tint: tint.w(1.0) });
            }
        }
        let made = instances(&list);
        put(&mut self.fields.stale, b, false);
        if let Some(s) = self.fields.blocks.get_mut(b) {
            *s = Some(made);
        }
    }
    fn working(&self, grown: f32) -> bool {
        grown >= 1.0 && self.weather.rain < 0.4 && ((6.5..12.0).contains(&self.hour) || (13.0..18.5).contains(&self.hour))
    }
    /// Brings in the foreman, the hands and the tractors.
    fn staff(&mut self, f: &Farm, grown: f32) {
        if !self.tick.is_multiple_of(9) || self.wanted > 1 || self.fields.pause > 0.0 {
            return;
        }
        let hire = |g: &mut Self, at: V2, seed: u32| {
            let id = g.next_id();
            let mut p = Person::new(id, Dress::Civil, seed, at.at(g.world.height(at)), g.bodies.len());
            p.mind = Mind::Reap;
            p.yaw = yaw_of((f.mid - at).at(0.0));
            g.people.push(p);
            id
        };
        let gone = |g: &Self, id: u32| g.people.iter().any(|p| p.id == id && p.mind != Mind::Reap);
        if gone(self, self.fields.boss) || self.fields.hands.iter().any(|h| gone(self, h.id)) {
            self.fields.pause = 90.0;
            return;
        }
        let day = (6.0..19.0).contains(&self.hour);
        let close = (f.barn() - self.focus.xz()).len() < 118.0;
        let there = |g: &Self, id: u32| g.people.iter().any(|p| p.id == id && p.mind == Mind::Reap && p.alive());
        let seed = hash((f.mid.x * 3.0) as i32 as u32);
        if !there(self, self.fields.boss) && day && close {
            self.fields.boss = hire(self, f.at(-LONG - 15.0, -4.0), seed ^ 0xB055);
        }
        let ids: Vec<u32> = self.people.iter().filter(|p| p.mind == Mind::Reap && p.alive()).map(|p| p.id).collect();
        self.fields.hands.retain(|h| ids.contains(&h.id));
        let left = self.plot().is_some_and(|p| p.1.left() > 0);
        if self.working(grown) && left && self.fields.hands.len() < HANDS {
            let row = (0..HANDS).find(|r| !self.fields.hands.iter().any(|h| h.row == *r)).unwrap_or(0);
            let at = f.at(-LONG + 8.0 + unit(seed ^ row as u32) * 30.0, (row as f32 + 0.5) * BY_HAND as f32 / HANDS as f32 * PATCH - WIDE);
            if (at - self.focus.xz()).len() < 115.0 {
                let id = hire(self, at, seed.wrapping_add(row as u32 * 977));
                self.fields.hands.push(Hand { id, row, load: 0, task: Task::Idle });
            }
        }
        let [work, spare] = self.fields.tractors;
        let alive = |g: &Self, id: u32| g.cars.iter().any(|c| c.car.id == id);
        let along = yaw_of(f.ax.at(0.0));
        if (f.barn() - self.focus.xz()).len() > 150.0 {
            return;
        }
        if !alive(self, spare) {
            let i = self.add_car(cars::TRACTOR, f.at(-LONG - 12.0, -14.0).at(0.0), along, Role::Loose, seed);
            if let Some(u) = self.cars.get_mut(i) {
                u.touched = true;
                self.fields.tractors[1] = u.car.id;
            }
        }
        if !alive(self, work) && self.working(grown) && left {
            let i = self.add_car(cars::TRACTOR, f.at(-LONG - 2.0, (BY_HAND as f32 + 1.0) * PATCH - WIDE).at(0.0), along, Role::Field, seed + 1);
            if let Some(u) = self.cars.get_mut(i) {
                u.rider = Some(Rider { dress: Dress::Civil, seed: seed ^ 0x7AC });
                u.car.rpm = 900.0;
                self.fields.tractors[0] = u.car.id;
            }
        }
    }
    /// Moves every hand through cutting, tying, hauling and the noon break.
    fn toil(&mut self, f: &Farm, grown: f32, dt: f32) {
        let work = self.working(grown);
        let mut hands = std::mem::take(&mut self.fields.hands);
        for (n, h) in hands.iter_mut().enumerate() {
            let Some(i) = self.people.iter().position(|p| p.id == h.id) else { continue };
            let Some(p) = self.people.get(i) else { continue };
            let (at, idle, seed) = (p.pos, p.path.is_empty(), p.anim.seed);
            let mut path: Option<V2> = None;
            let mut turn = None;
            match h.task {
                Task::Idle | Task::Rest if work => {
                    // The nearest standing patch in this hand's own rows.
                    let rows = h.row * BY_HAND / HANDS..(h.row + 1) * BY_HAND / HANDS;
                    let next = self.plot().and_then(|(_, q)| {
                        rows.flat_map(|y| (0..NX).map(move |x| y * NX + x)).filter(|k| !q.cut.at(*k)).min_by(|a, b| (patch(f, *a) - at.xz()).len2().total_cmp(&(patch(f, *b) - at.xz()).len2()))
                    });
                    h.task = match next {
                        Some(k) => {
                            let q = patch(f, k);
                            path = Some(q + (at.xz() - q).norm() * 0.95);
                            Task::Go(k)
                        }
                        None if h.task == Task::Rest => Task::Rest,
                        None => {
                            path = Some(f.table() + heading(n as f32).xz() * 1.7);
                            Task::Rest
                        }
                    };
                }
                Task::Idle => {
                    path = Some(if self.weather.rain >= 0.4 { f.barn() + f.ax * 2.0 + f.road * (n as f32 - 2.5) * 0.9 } else { f.table() + heading(n as f32 * TAU / HANDS as f32).xz() * 1.7 });
                    h.task = Task::Rest;
                }
                Task::Rest => turn = Some((f.table() - at.xz()).at(0.0)),
                Task::Go(k) if idle => h.task = Task::Cut(k, 4.0 + seed),
                Task::Go(_) => {}
                Task::Cut(k, t) => {
                    turn = Some((patch(f, k) - at.xz()).at(0.0));
                    let left = t - dt;
                    if (left * 0.54).floor() != (t * 0.54).floor() && (at - self.cam.t).len() < 40.0 {
                        audio::vary(Snd::Reap, at + UP * 0.4, 0.35, 0.92 + seed * 0.2);
                    }
                    h.task = Task::Cut(k, left);
                    if left <= 0.0 {
                        self.mow(k);
                        self.chaff(patch(f, k).at(at.y), 3);
                        h.load += 1;
                        h.task = Task::Idle;
                        if h.load >= SHEAF {
                            path = Some(f.wagon() + f.ax * 1.6 + f.road * (n as f32 - 2.5) * 0.7);
                            h.task = Task::Haul;
                        }
                    }
                }
                Task::Haul if idle => {
                    h.load = 0;
                    h.task = Task::Idle;
                    if let Some(q) = self.fields.here.and_then(|k| self.fields.plots.get_mut(&k)) {
                        q.stock = (q.stock + 1).min(LOAD);
                    }
                }
                Task::Haul => {}
            }
            let sipping = h.task == Task::Rest && idle && (12.0..13.0).contains(&self.hour);
            let Some(p) = self.people.get_mut(i) else { continue };
            if let Some(q) = path {
                p.path = VecDeque::from([q]);
            }
            if let Some(d) = turn.filter(|_| idle) {
                p.yaw = wrap_angle(p.yaw + wrap_angle(yaw_of(d) - p.yaw) * (1.0 - (-6.0 * dt).exp()));
            }
            let a = &mut p.anim;
            a.reap = approach(a.reap, f32::from(matches!(h.task, Task::Cut(..))), dt * 2.2);
            a.carry = approach(a.carry, f32::from(h.task == Task::Haul), dt * 3.0);
            a.cup = approach(a.cup, f32::from(sipping), dt * 1.6);
            a.sip = if sipping { smooth(0.82, 0.95, (a.time * 0.11 + a.seed * 5.0).sin()) } else { 0.0 };
        }
        self.fields.hands = hands;
        let (boss, me) = (self.fields.boss, self.me.pos);
        if let Some(p) = self.people.iter_mut().find(|p| p.id == boss)
            && (me - p.pos).len() < 6.0
        {
            p.yaw = wrap_angle(p.yaw + wrap_angle(yaw_of(me - p.pos) - p.yaw) * (1.0 - (-5.0 * dt).exp()));
        }
    }
    /// Steers the working tractor up and down the rows still standing.
    pub fn plough(&mut self, i: usize, people: &[(V3, V2)]) -> Controls {
        let stop = Controls { brake: 1.0, ..Controls::default() };
        let work = self.working(self.fields.shown);
        let Some((f, plot)) = self.plot() else { return stop };
        let Some(u) = self.cars.get(i) else { return stop };
        let p = u.car.pos.xz();
        let ahead = u.car.forward().xz();
        let blocked = people.iter().any(|q| {
            let d = q.0.xz() - p;
            let z = d.dot(ahead);
            z > 0.0 && z < 8.0 && d.cross(ahead).abs() < 1.9
        });
        let mut path = u.path.clone();
        while path.front().is_some_and(|q| (*q - p).len() < 3.2 || (*q - p).dot(ahead) < 0.0 && (*q - p).len() < 6.0) {
            path.pop_front();
        }
        if path.is_empty() && work {
            // Three rows over each time, which leaves room to turn.
            let rows = NY - BY_HAND;
            let end = f.local(p).x > 0.0;
            let order = (0..rows).map(|n| BY_HAND + (n * 3) % rows + n * 3 / rows);
            if let Some(y) = order.into_iter().find(|y| (0..NX).any(|x| !plot.cut.at(y * NX + x))) {
                let v = (y as f32 + 0.5) * PATCH - WIDE;
                let s = if end { 1.0 } else { -1.0 };
                path.extend([v2(s * (LONG + 5.0), v), v2(s * (LONG - 2.0), v), v2(0.0, v), v2(-s * (LONG + 3.0), v)].map(|q| f.at(q.x, q.y)));
            }
        }
        let empty = path.is_empty();
        let Some(u) = self.cars.get_mut(i) else { return stop };
        u.path = path;
        let v = u.car.speed();
        let steer = if empty { 0.0 } else { Self::hold_lane(u, v).0 };
        let want = if empty || blocked || !work { 0.0 } else { lerp(2.8, 1.5, steer.abs()) };
        Self::pace(steer, v, want)
    }
    fn reap_by_machine(&mut self, f: &Farm, grown: f32, dt: f32) {
        let mut heads = Vec::new();
        for u in self.cars.iter_mut().filter(|u| u.car.kind == cars::TRACTOR && u.car.rpm > 0.0 && !u.car.dead()) {
            u.car.crank = wrap_angle(u.car.crank + dt * (1.6 + u.car.speed().max(0.0) * 1.1));
            if u.car.speed() > 0.35 {
                let x = u.car.xf();
                heads.push((u.car.id, x.point(HEAD), x.x));
            }
        }
        if grown < 1.0 {
            return;
        }
        for (id, at, side) in heads {
            let mine = self.riding == Some(id);
            for s in [-0.85f32, 0.0, 0.85] {
                let Some(k) = patch_at(f, (at + side * (REACH * s)).xz()) else { continue };
                if !self.mow(k) {
                    continue;
                }
                self.chaff(patch(f, k).at(at.y), 4);
                audio::vary(Snd::Reap, at, 0.4, 0.8 + self.rng.f() * 0.2);
                if mine {
                    self.wage(true);
                }
                self.fields.since += 1;
                if self.fields.since >= 40 && !self.fields.here.is_some_and(sunny) {
                    self.fields.since = 0;
                    let back = at + (self.cars.iter().find(|c| c.car.id == id).map_or(V3::default(), |c| c.car.forward())) * -6.6;
                    if let Some(q) = self.fields.here.and_then(|k| self.fields.plots.get_mut(&k)) {
                        q.bales.push((back.xz(), yaw_of(side)));
                    }
                }
            }
        }
    }
    fn reap_by_hand(&mut self, f: &Farm, grown: f32, dt: f32) {
        let on = self.fields.swing > 0.0;
        self.me.anim.reap = approach(self.me.anim.reap, f32::from(on), dt * 4.0);
        if !on {
            return;
        }
        self.fields.swing -= dt;
        if self.fields.swing <= 0.0
            && grown >= 1.0
            && let Some(k) = patch_at(f, self.me.pos.xz() + heading(self.me.yaw).xz() * 1.1)
            && self.mow(k)
        {
            self.chaff(patch(f, k).at(self.me.pos.y), 6);
            self.wage(false);
        }
    }
    /// What the use key does on a farm: signing on with the foreman, or cutting a patch by hand.
    pub fn at_farm(&mut self, hit: bool, key: &str) -> bool {
        if self.at_stock(hit, key) {
            return true;
        }
        let Some((f, plot)) = self.plot() else { return false };
        let ripe = plot.growth(self.hours()) >= 1.0 && plot.left() > 0;
        let boss = self.people.iter().any(|p| p.id == self.fields.boss && p.mind == Mind::Reap && (p.pos - self.me.pos).len() < 2.6);
        if boss {
            if !ripe {
                self.prompt = Some(tr("Ekin daha olgunlaşmadı, sonra gel.", "The crop isn't ripe yet, come back later.").into());
                return true;
            }
            self.prompt = Some(format!("{key}  {}", if self.fields.hired { tr("Paydos et", "Finish for today") } else { tr("Hasatta çalış", "Work the harvest") }));
            if hit {
                self.fields.hired = !self.fields.hired;
                if self.fields.hired {
                    self.fields.count = 0;
                    self.note(tr("Ambarın önündeki traktör senin. Orakla da biçebilirsin.", "The tractor by the barn is yours to use. You can cut by hand too."));
                } else {
                    let n = self.fields.count;
                    self.note(format!("{} {n} {}", tr("Bugün", "Today you cut"), tr("sıra ekin biçtin.", "patches.")));
                }
            }
            return true;
        }
        let k = patch_at(&f, self.me.pos.xz() + heading(self.me.yaw).xz() * 1.1);
        if ripe && self.fields.hired && k.is_some_and(|k| !plot.cut.at(k)) {
            self.prompt = Some(format!("{key}  {}", tr("Ekin biç", "Cut the crop")));
            if hit && self.fields.swing <= 0.0 {
                self.fields.swing = 1.5;
                audio::vary(Snd::Reap, self.me.pos + UP * 0.4, 0.6, 1.0);
            }
            return true;
        }
        false
    }
    pub fn draw_farm(&self, s: &mut Scene) {
        self.draw_stock(s);
        let Some((f, plot)) = self.plot() else { return };
        let eye = self.cam.t;
        let sunny = self.fields.here.is_some_and(sunny);
        let [near, far] = if sunny { &self.fields.sunflower } else { &self.fields.wheat };
        for (b, buffer) in self.fields.blocks.iter().enumerate() {
            let Some(buffer) = buffer else { continue };
            let (bx, by) = (b % (NX / BX), b / (NX / BX));
            let c = f.at((bx as f32 + 0.5) * BX as f32 * PATCH - LONG, (by as f32 + 0.5) * BY as f32 * PATCH - WIDE).at(0.0) - v3(SPAN * 0.5, 0.0, SPAN * 0.5);
            // Heads are worth their petals only near by.
            let mid = c + v3(SPAN * 0.5, 0.0, SPAN * 0.5);
            let near = if sunny && (mid - eye).xz().len() > 34.0 { far } else { near };
            s.trees.push((Trees { mesh: near.clone(), low: far.clone(), buffer: buffer.clone(), first: 0, count: (BX * BY) as u32, span: SPAN }, c, false));
        }
        let mut push = |mesh: &Shared, xf: Xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow: true, emissive: 0.0 });
        let w = f.wagon();
        let xf = Xf::yaw(yaw_of(f.ax.at(0.0)) + PI * 0.5, w.at(self.world.height(w)));
        push(&self.fields.wagon, xf);
        if plot.stock > 0 {
            let k = plot.stock as f32 / LOAD as f32;
            push(&self.fields.heap, xf.then(Xf::at(UP * lerp(0.62, 1.12, k))).scaled(v3(1.0, lerp(0.4, 1.0, k), 1.0)));
        }
        for (p, yaw) in plot.bales.iter().filter(|b| (b.0 - eye.xz()).len() < 160.0) {
            push(&self.fields.bale, Xf::yaw(*yaw, p.at(self.world.height(*p) - 0.05)));
        }
        for p in self.people.iter().filter(|p| p.mind == Mind::Reap && (p.pos - eye).len() < 60.0) {
            let Some(b) = self.bodies.get(p.body) else { continue };
            let xf = Xf::yaw(p.yaw, p.pos);
            s.objects.push(self.hats(p, b, xf));
            let mut push = |mesh: &Shared, xf: Xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow: true, emissive: 0.0 });
            if p.anim.carry > 0.5 {
                push(&self.fields.sheaf, xf.then(Xf::yaw(PI * 0.5, v3(0.0, 1.08, -0.38))).scaled(v3(1.7, 1.7, 1.2)));
            } else if p.anim.cup > 0.5 {
                push(&self.fields.glass, xf.then(b.pose(&p.anim).cup));
            } else if p.id != self.fields.boss && self.fields.hands.iter().any(|h| h.id == p.id && matches!(h.task, Task::Cut(..) | Task::Go(_))) {
                push(&self.fields.sickle, xf.then(b.pose(&p.anim).hand));
            }
        }
    }
    /// Straw hats of everyone on the farm.
    fn hats(&self, p: &Person, b: &crate::people::Body, xf: Xf) -> Object {
        let tint = [[1.0, 1.0, 1.0, 1.0], [0.82, 0.74, 0.6, 1.0], [1.05, 0.98, 0.84, 1.0]].at(p.id as usize % 3);
        Object { mesh: self.fields.hat.clone(), xf: xf.then(b.pose(&p.anim).crown), tint, shadow: true, emissive: 0.0 }
    }
    pub fn my_sickle(&self) -> Option<Shared> {
        (self.me.anim.reap > 0.2).then(|| self.fields.sickle.clone())
    }
    pub fn save_farm(&self, m: &mut BTreeMap<String, String>) {
        self.save_stock(m);
        for (k, p) in &self.fields.plots {
            let bits: String = p.cut.as_chunks::<4>().0.iter().map(|c| char::from_digit(c.iter().enumerate().map(|(i, v)| u32::from(*v) << i).sum(), 16).unwrap_or('0')).collect();
            m.insert(format!("farm_{k}"), format!("{} {} {bits}", p.sown, p.stock));
        }
    }
    pub fn load_farm(&mut self, m: &BTreeMap<String, String>) {
        self.leave_farm();
        self.load_stock(m);
        self.fields.here = None;
        self.fields.plots.clear();
        for (k, v) in m.iter().filter_map(|(k, v)| Some((k.strip_prefix("farm_")?.parse::<usize>().ok()?, v))) {
            let mut it = v.split(' ');
            let sown = it.next().and_then(|x| x.parse().ok()).unwrap_or(-SEASON);
            let stock = it.next().and_then(|x| x.parse().ok()).unwrap_or(0).min(LOAD);
            let mut p = Plot { sown, stock, ..Plot::default() };
            for (c, d) in p.cut.as_chunks_mut::<4>().0.iter_mut().zip(it.next().unwrap_or_default().chars()) {
                let bits = d.to_digit(16).unwrap_or(0);
                *c = std::array::from_fn(|i| bits >> i & 1 == 1);
            }
            self.fields.plots.insert(k, p);
        }
    }
    /// Seats the player in the spare tractor, lined up with standing crop.
    #[cfg(feature = "probe")]
    pub fn probe_tractor(&mut self) {
        let Some((f, _)) = self.plot() else { return };
        let Some(u) = self.cars.iter_mut().find(|c| c.car.kind == cars::TRACTOR && c.role != Role::Field) else { return println!("  no spare tractor") };
        let at = f.at(-LONG - 3.0, WIDE * 0.5);
        (u.car.pos, u.car.yaw) = (at.at(self.world.height(at)), yaw_of(f.ax.at(0.0)));
        let (id, yaw) = (u.car.id, u.car.yaw);
        self.me.pos = u.car.pos;
        self.me.look = v2(yaw, -0.25);
        self.board(id);
        println!("  riding {:?} cut {} money {}", self.riding == Some(id), self.fields.count, self.me.money);
    }
    /// Moves the player in front of the foreman.
    #[cfg(feature = "probe")]
    pub fn probe_boss(&mut self) {
        let Some(p) = self.people.iter().find(|p| p.id == self.fields.boss) else { return println!("  no foreman") };
        self.me.pos = p.pos + heading(p.yaw) * 1.6;
        self.me.look = v2(wrap_angle(p.yaw + PI), -0.1);
        self.me.yaw = self.me.look.x;
        println!("  hired {} cut {} money {}", self.fields.hired, self.fields.count, self.me.money);
    }
    #[cfg(feature = "probe")]
    pub fn probe_farm(&mut self, n: usize) {
        println!("  farms {}", self.world.farms.len());
        for f in &self.world.farms {
            println!("    {} at {:.0} {:.0}", f.near, f.mid.x, f.mid.y);
        }
        if let Some(f) = self.world.farms.get(n).copied() {
            let p = f.at(-LONG - 11.0, 0.0);
            (self.riding, self.room) = (None, None);
            self.me.pos = p.at(self.world.height(p));
            self.me.look = v2(yaw_of(f.ax.at(0.0)), -0.1);
        }
    }
}

impl Desk {
    /// The growers' union: every farm with the state of its crop and what a day there pays.
    pub fn union(p: &mut Pen, g: &Game) {
        let (x, w) = (p.left(), p.wide());
        p.u.rect(x, p.y, w, 82.0, [66, 92, 44, 255]);
        p.u.text(Font::Head, x + 28.0, p.y + 14.0, tr(COOP[0], COOP[1]), crate::desk::WHITE);
        let pay = format!("{} {} · {} {}", tr("Orakla sırası", "By hand"), money(WAGE[0]), tr("traktörle", "by tractor"), money(WAGE[1]));
        p.u.text(Font::Small, x + 29.0, p.y + 50.0, &pay, [214, 226, 190, 255]);
        p.y += 94.0;
        p.label(tr("Mesai 06:30 ile 18:30 arası. Kâhyayı ambarın önünde bulursun.", "Work runs from 06:30 to 18:30. Find the foreman by the barn."));
        let here = g.me.pos.xz();
        let mut list: Vec<(usize, &Farm)> = g.world.farms.iter().enumerate().collect();
        list.sort_by(|a, b| (a.1.mid - here).len2().total_cmp(&(b.1.mid - here).len2()));
        for (k, f) in list {
            let (grown, left) = g.fields.plots.get(&k).map_or((1.0, SIZE), |q| (q.growth(g.hours()), q.left()));
            let about = if grown < 1.0 {
                format!("{} %{:.0}", tr("Ekin büyüyor,", "Crop growing,"), grown * 100.0)
            } else if left == 0 {
                tr("Hasat bitti", "Harvest finished").into()
            } else {
                format!("{} %{:.0}", tr("Olgun, biçilmeyi bekleyen", "Ripe, still standing"), (left as f32 / SIZE as f32 * 100.0).ceil())
            };
            let crop = if sunny(k) { tr("ayçiçeği", "sunflowers") } else { tr("buğday", "wheat") };
            let name = format!("{} {} · {crop}", f.near, tr("Çiftliği", "Farm"));
            p.row((icon::SUN, [108, 138, 62, 255]), &name, &about, (&format!("{:.1} km", (f.mid - here).len() / 1000.0), p.look.dim), Some(Tap::Way(f.gate)));
        }
    }
}

/// Mesh of the yard's fixed parts with collision footprints, in world space.
pub struct Yard {
    pub mesh: Mesh,
    pub solids: Vec<([V2; 4], f32, f32)>,
    pub posts: Vec<(V3, f32)>,
    /// Ground strips of trodden earth, corners in order.
    pub earth: Vec<[V2; 4]>,
    pub props: Vec<(usize, V2, f32, V3)>,
}
pub fn yard(w: &World, f: &Farm, o: V3) -> Yard {
    let mut y = Yard { mesh: Mesh::default(), solids: Vec::new(), posts: Vec::new(), earth: Vec::new(), props: Vec::new() };
    let up = |p: V2| p.at(w.height(p));
    let yaw = yaw_of(f.ax.at(0.0));
    let b = f.barn();
    let (mesh, walls) = barn();
    // Set on the highest corner so that no floor pokes through.
    let base = [(-5.4, -7.6), (5.4, -7.6), (5.4, 7.6), (-5.4, 7.6), (0.0, 0.0)].iter().map(|(x, z)| w.height(b + f.road * *x + f.ax * *z)).fold(f32::MIN, f32::max);
    let frame = Xf::yaw(yaw, b.at(base - 0.1));
    y.mesh.append(&mesh, Xf { t: frame.t - o, ..frame }, None);
    for [x0, z0, x1, z1] in walls {
        let q = [v3(x0, 0.0, z0), v3(x1, 0.0, z0), v3(x1, 0.0, z1), v3(x0, 0.0, z1)].map(|p| frame.point(p).xz());
        y.solids.push((q, base - 2.0, base + 4.3));
    }
    let s = f.at(-LONG - 22.0, -21.0);
    y.mesh.append(&silo(), Xf { t: up(s) - o, ..Xf::yaw(yaw, V3::default()) }, None);
    y.posts.push((up(s), 2.05));
    let q = f.at(LONG * 0.35, WIDE * 0.02);
    y.mesh.append(&scarecrow(), Xf { t: up(q) - o, ..Xf::yaw(yaw + 1.1, V3::default()) }, None);
    // Split-rail fence around the yard, open at the track and towards the field.
    let wood = [132, 104, 74, 30];
    let (x0, x1) = (-LONG - 41.0, -LONG - 1.0);
    let [px, py, qx, qy] = stock::PASTURE;
    let [gap, end] = stock::GATE;
    let runs = [
        (v2(px - LONG, py), v2(qx - LONG, py)),
        (v2(qx - LONG, py), v2(qx - LONG, gap)),
        (v2(qx - LONG, end), v2(qx - LONG, qy)),
        (v2(x0, -WIDE + 4.0), v2(x1, -WIDE + 4.0)),
        (v2(x0, WIDE - 4.0), v2(x0, -WIDE + 4.0)),
        (v2(x0, WIDE - 4.0), v2(-LONG - 21.0, WIDE - 4.0)),
        (v2(-LONG - 11.0, WIDE - 4.0), v2(x1, WIDE - 4.0)),
    ];
    for (a, c) in runs {
        let n = ((c - a).len() / 2.6).round().max(1.0) as i32;
        let at = |i: i32| {
            let q = a.lerp(c, i as f32 / n as f32);
            up(f.at(q.x, q.y))
        };
        for i in 0..=n {
            let p = at(i);
            y.mesh.tube(tex::WOOD, &[(p - UP * 0.4 - o, 0.075), (p + UP * 1.12 - o, 0.06), (p + UP * 1.16 - o, 0.02)], 7, shade(wood, 0.9 + 0.2 * unit(hash(i as u32))), true);
            y.posts.push((p, 0.12));
            if i < n {
                for h in [0.45, 0.88] {
                    let sag = v3(0.0, 0.03 * unit(hash2(i, (h * 10.0) as i32, 3)), 0.0);
                    y.mesh.tube(tex::WOOD, &[(p + UP * h + sag - o, 0.045), (at(i + 1) + UP * h - sag - o, 0.04)], 6, wood, true);
                }
            }
        }
    }
    let turn = |yaw: f32, at: V2, m: &Mesh, half: V2, y: &mut Yard| {
        let xf = Xf::yaw(yaw, up(f.beside(at)));
        y.mesh.append(m, Xf { t: xf.t - o, ..xf }, None);
        let q = [v2(-half.x, -half.y), v2(half.x, -half.y), v2(half.x, half.y), v2(-half.x, half.y)].map(|p| xf.point(v3(p.x, 0.0, p.y)).xz());
        y.solids.push((q, xf.t.y - 1.0, xf.t.y + 0.6));
    };
    turn(yaw, stock::COOP, &stock::coop(), v2(0.72, 0.9), &mut y);
    turn(yaw + PI * 0.5, stock::TROUGH, &stock::trough(), v2(1.3, 0.4), &mut y);
    let grid = |out: &mut Vec<[V2; 4]>, a: V2, c: V2, n: V2| {
        for j in 0..n.y as i32 {
            for i in 0..n.x as i32 {
                let g = |i: i32, j: i32| f.at(lerp(a.x, c.x, i as f32 / n.x), lerp(a.y, c.y, j as f32 / n.y));
                out.push([g(i, j), g(i + 1, j), g(i + 1, j + 1), g(i, j + 1)]);
            }
        }
    };
    grid(&mut y.earth, v2(-LONG - 36.0, -16.0), v2(-LONG - 2.0, 14.0), v2(8.0, 7.0));
    let from = f.at(-LONG - 16.0, 14.0);
    let d = (f.gate - from).norm().perp() * 2.1;
    for i in 0..5 {
        let (p, q) = (from.lerp(f.gate, i as f32 / 5.0), from.lerp(f.gate, (i + 1) as f32 / 5.0));
        y.earth.push([p + d, q + d, q - d, p - d]);
    }
    let t = f.table();
    let cloth = v3(0.78, 0.72, 0.56);
    y.props.extend([(props::TABLE, t, yaw, cloth), (props::PARASOL, t, 0.0, cloth), (props::BENCH, t + f.road * 2.6, yaw_of(f.road.at(0.0)) + PI, cloth)]);
    for k in 0..4 {
        y.props.push((props::BALE, f.at(-LONG - 34.0 + (k % 2) as f32 * 1.8, 5.0 + (k / 2) as f32 * 1.9), yaw + 0.1 * k as f32, UP));
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farms_lie_on_open_level_ground() {
        let w = World::generate();
        assert!(w.farms.len() >= 8, "{}", w.farms.len());
        for f in &w.farms {
            assert!((f.gate - f.mid).len() < 140.0, "{} is off the road", f.near);
            for k in (0..SIZE).step_by(37) {
                let p = patch(f, k);
                assert!(w.height(p) > 5.0 && w.block_at(p).is_none(), "{}", f.near);
                assert_eq!(patch_at(f, p), Some(k));
            }
        }
    }
    #[test]
    fn a_field_ripens_in_a_season() {
        let p = Plot { sown: 10.0, ..Plot::default() };
        assert!(p.growth(10.0) < 0.01 && p.growth(10.0 + SEASON) >= 1.0 && p.left() == SIZE);
    }
}
