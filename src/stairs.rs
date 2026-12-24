//! The stairwell and the lift that join the floors of a building.
use crate::city::{Building, Use};
use crate::flats::{self, Setup, Unit};
use crate::interior::{BLACK, CREAM, Door, Fit, Hole, Plan, Rect, STEEL, WALNUT, soft};
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::render::{Lamp, Object};
use crate::tex;
use std::rc::Rc;

/// Depth of the hall that holds the stairs and the lift.
pub const HALL: f32 = 2.4;
const SHAFT: (f32, f32) = (1.7, 1.45);
/// Half the inside of the cabin, and its height.
const CABIN: V3 = V3 { x: 0.74, y: 2.2, z: 0.58 };
const DOORWAY: f32 = 0.41;
const TREAD: [u8; 4] = [232, 226, 214, 130];
/// Metres a second between floors.
const PACE: f32 = 1.9;
/// Glow of the floor numbers.
const AMBER: [f32; 4] = [1.0, 0.42, 0.08, 1.0];
const FASCIA: [u8; 4] = [236, 232, 222, 30];

/// Bays of the facade a floor is given, and the walls that follow from them.
#[derive(Clone, Copy)]
pub struct Span {
    pub first: u32,
    pub keep: u32,
    pub x0: f32,
    pub x1: f32,
    pub d: f32,
}
/// Two flights around a landing, in the same place on every floor.
#[derive(Clone, Copy)]
pub struct Well {
    x0: f32,
    /// The first riser, and the edge of the landing halfway up.
    pub foot: f32,
    land: f32,
    pub z0: f32,
    pub zm: f32,
    pub z1: f32,
    steps: u32,
    tread: f32,
    /// Middle of the door from the hall into the rooms.
    pub gap: f32,
    lift: Option<f32>,
}

pub fn joined(b: &Building) -> bool {
    b.floors > 1 && !matches!(b.usage, Use::Hall | Use::Mosque)
}
/// From one floor to the next.
fn rise(b: &Building, floor: u32) -> f32 {
    if floor == 0 { b.ground } else { b.floor }
}
pub fn height(b: &Building, floor: u32) -> f32 {
    if matches!(b.usage, Use::Hall | Use::Mosque) { (b.top() - b.y - 0.4).max(3.0) } else { rise(b, floor) - if floor == 0 { 0.25 } else { 0.2 } }
}
pub fn lobby(b: &Building, floor: u32) -> bool {
    b.usage == Use::Home && floor == 0 && b.floors > 2
}

impl Span {
    pub fn of(b: &Building, floor: u32) -> Self {
        let n = b.bays();
        let bw = b.width() / n as f32;
        let (wide, deep) = match b.usage {
            Use::Hall | Use::Mosque | Use::School => (99.0, 99.0),
            Use::Club if floor == 0 => (17.5, 15.0),
            Use::Office | Use::Studio | Use::Club => (15.0, 13.0),
            Use::Home => (17.5, 13.6),
            _ if b.floors > 1 => (12.0, 11.8),
            _ => (9.6, 10.6),
        };
        let keep = ((wide / bw) as u32).clamp(1, n);
        let first = (n / 2).saturating_sub(keep / 2).min(n - keep);
        let cut = |keep: u32| Self { first, keep, x0: (first as f32 * bw).max(0.25), x1: ((first + keep) as f32 * bw).min(b.width() - 0.25), d: (b.depth() - 0.25).min(deep) };
        let whole = cut(keep);
        if !lobby(b, floor) {
            return whole;
        }
        // No more of the ground floor than the door, the stairs and the lift need.
        let well = Well::of(b, whole);
        let need = well.lift.map_or(well.foot + 1.2, |x| x + SHAFT.0 + 0.1).max((n / 2 + 1) as f32 * bw - 0.3);
        (1..keep).map(cut).find(|s| s.x1 >= need).unwrap_or(whole)
    }
}
impl Well {
    pub fn of(b: &Building, s: Span) -> Self {
        let axis = (s.x0 + s.x1) * 0.5;
        let steps = (b.ground.max(b.floor) * 0.5 / 0.2).ceil() as u32;
        let run = |tread: f32, land: f32| (tread, land, s.x0 + land + (steps - 1) as f32 * tread);
        let roomy = run(0.26, 0.98);
        let (tread, land, foot) = if roomy.2 + 0.65 <= axis { roomy } else { run(0.23, 0.86) };
        let gap = axis.max(foot + 0.65);
        let lift = (b.floors > 3).then_some(if foot + 1.0 + SHAFT.0 + 0.6 <= gap { foot + 1.0 } else { gap + 0.6 }).filter(|x| x + SHAFT.0 <= s.x1 + 0.01);
        let (z0, z1) = (-s.d, -s.d + HALL);
        Self { x0: s.x0, foot, land: s.x0 + land, z0, zm: (z0 + z1 - 0.07) * 0.5, z1, steps, tread, gap, lift }
    }
    /// Lamp on the wall of the landing under a flight that rises so far.
    fn globe(&self, high: f32) -> V3 {
        v3(self.x0 + 0.12, high * 0.5 + 2.0, self.zm)
    }
    pub fn land(&self) -> f32 {
        self.land
    }
    fn holds(&self, p: V2) -> bool {
        p.x < self.foot && p.x > self.x0 - 0.1 && p.y < self.z1 && p.y > self.z0 - 0.1
    }
}

const SEGMENTS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
/// Centres of the seven bars of a digit, and whether each one lies flat.
fn bars(n: u32) -> impl Iterator<Item = (V3, bool)> {
    let on = SEGMENTS.at(n as usize % 10);
    [(0.0, 1.0, true), (0.5, 0.5, false), (0.5, -0.5, false), (0.0, -1.0, true), (-0.5, -0.5, false), (-0.5, 0.5, false), (0.0, 0.0, true)]
        .into_iter()
        .enumerate()
        .filter(move |(i, _)| on >> i & 1 == 1)
        .map(|(_, (x, y, flat))| (v3(x, y, 0.0), flat))
}

impl Plan {
    /// A strip of wall from a to b between two heights, without a skirting board.
    fn band(&mut self, a: V2, b: V2, y: [f32; 2], col: [u8; 4]) {
        let (len, u) = ((b - a).len() / 3.0, y.map(|y| -y / 3.0));
        self.m.quad_ao(tex::PLASTER, [a.at(y[0]), b.at(y[0]), b.at(y[1]), a.at(y[1])], [[0.0, u[0]], [len, u[0]], [len, u[1]], [0.0, u[1]]], col, [0.88; 4]);
    }
    fn rail(&mut self, a: V3, b: V3) {
        self.m.tube(tex::WOOD, &[(a, 0.026), (b, 0.026)], 8, WALNUT, true);
    }
    fn post(&mut self, at: V3, tall: f32, r: f32) {
        self.m.tube(tex::FLAT, &[(at, r), (at + UP * tall, r)], 5, BLACK, false);
    }
    /// The hall of one floor: its walls, the flights up to the next floor and the front of the lift.
    #[allow(clippy::too_many_arguments)]
    pub fn hall(&mut self, b: &Building, floor: u32, w: &Well, x1: f32, paint: [u8; 4], units: &[Unit], bells: bool) {
        let (h, open) = (height(b, floor), lobby(b, floor));
        self.h = h;
        let pale = [222, 216, 204, 20];
        let (x0, foot, z0, z1) = (w.x0, w.foot, w.z0, w.z1);
        let rest = Rect { x0: foot, z0, x1, z1 };
        let well = Rect { x1: foot, ..rest };
        let well = Rect { x0, ..well };
        let tiles = [206, 200, 190, 130];
        // The shaft runs on through the floors between.
        let whole = [rest];
        let around = w.lift.map_or_else(
            || vec![rest],
            |x| {
                let (a, c, f) = (x + 0.06, x + SHAFT.0 - 0.06, z0 + SHAFT.1 - 0.1);
                vec![Rect { x1: a, ..rest }, Rect { x0: a, x1: c, z0: f, ..rest }, Rect { x0: c, ..rest }]
            },
        );
        for q in if floor > 0 { &around[..] } else { &whole } {
            self.pave(*q, tex::TILE, 1.2, tiles);
        }
        for q in if floor + 1 < b.floors { &around[..] } else { &whole } {
            self.roof(*q);
        }
        if floor == 0 {
            self.pave(well, tex::TILE, 1.2, tiles);
        }
        let more = floor + 1 < b.floors;
        if !more {
            self.roof(well);
        }
        let side = if open { v2(x1 - 0.012, z1 - 0.3) } else { v2(units.first().filter(|_| units.len() > 1).map_or(w.gap + 0.72, |u| u.door + 0.6), z1 - 0.075) };
        self.lamp(v2(w.gap, (z0 + z1) * 0.5), side, !open);
        // Walls; the ones around the flights run on through the floors.
        let wall = if open { paint } else { pale };
        let top = if more { rise(b, floor) } else { h };
        self.band(v2(x0, z1), v2(x0, z0), [0.0, top], paint);
        self.band(v2(x0, z0), v2(foot, z0), [0.0, top], paint);
        self.wall(v2(foot, z0), v2(x1, z0), tex::PLASTER, paint, &[]);
        self.wall(v2(x1, z0), v2(x1, z1), tex::PLASTER, paint, &[]);
        if open {
            self.band(v2(foot, z1 - 0.06), v2(x0, z1 - 0.06), [h, top], wall);
        } else {
            self.wall(v2(x0, z1 + 0.06), v2(foot, z1 + 0.06), tex::PLASTER, paint, &[]);
            self.band(v2(foot, z1 - 0.06), v2(x0, z1 - 0.06), [0.0, top], wall);
            self.block(v2(x0, z1), v2(foot, z1), 0.07);
            let doors: Vec<f32> = if units.is_empty() { vec![w.gap] } else { units.iter().map(|u| u.door).collect() };
            let gaps: Vec<(f32, f32)> = doors.iter().map(|d| (d - 0.45 - foot, d + 0.45 - foot)).collect();
            self.partition(v2(foot, z1), v2(x1, z1), [paint, pale], &gaps, true);
            for (k, u) in units.iter().enumerate() {
                let end = units.get(k + 1).map_or(x1 - 0.05, |u| u.door - 0.7);
                self.doorstep(u, z1, bells, (end, w.lift.unwrap_or(99.0)), hash(b.id ^ floor << 5 ^ k as u32));
            }
        }
        if more {
            self.band(v2(foot, z0), v2(foot, z1), [h, top], FASCIA);
            self.flights(w, top, floor == 0, open);
        } else {
            // The way up ends here.
            let (a, c) = (v2(foot - 0.03, w.zm), v2(foot - 0.03, z1 - 0.07));
            self.rail(a.at(0.98), c.at(0.98));
            for i in 0..=8 {
                self.post(a.lerp(c, i as f32 / 8.0).at(0.0), 0.98, 0.009);
            }
            self.rails.push([foot - 0.06, w.zm, foot, z1]);
        }
        self.rails.push([w.land, w.zm - 0.03, foot, w.zm + 0.03]);
        if floor == 0 {
            // A cupboard under the upper flight.
            let c = v3(foot - 0.03, h * 0.5, (z0 + w.zm) * 0.5);
            self.m.boxed(tex::PLASTER, Xf::at(c), v3(0.03, h * 0.5, (w.zm - z0) * 0.5), 3.0, wall);
            soft(&mut self.m, tex::WOOD, Xf::at(v3(foot + 0.012, 0.95, c.z)), v3(0.02, 0.93, 0.36), 0.01, [150, 112, 78, 80]);
            self.m.tube(tex::FLAT, &[(v3(foot + 0.03, 0.95, c.z + 0.27), 0.01), (v3(foot + 0.075, 0.95, c.z + 0.27), 0.02)], 8, STEEL, true);
            self.block(v2(foot - 0.03, z0), v2(foot - 0.03, w.zm), 0.05);
        }
        // Number of the floor beside the stairs.
        let sign = v3(foot + 0.5, 1.72, z0 + 0.012);
        self.m.boxed(tex::FLAT, Xf::at(sign), v3(0.13, 0.17, 0.012), 1.0, BLACK);
        for (c, flat) in bars(floor) {
            let half = if flat { v3(0.04, 0.008, 0.003) } else { v3(0.008, 0.04, 0.003) };
            self.m.boxed(tex::FLAT, Xf::at(sign + v3(c.x * 0.09, c.y * 0.092, 0.014)), half, 1.0, CREAM);
        }
        if more {
            self.add(Fit::Up, sign - UP * 0.5, 0.0);
        }
        if floor > 0 {
            self.add(Fit::Down, sign - UP * 0.5, 0.0);
        }
        if let Some(x) = w.lift {
            self.shaft(x, z0);
        }
    }
    fn flights(&mut self, w: &Well, high: f32, ground: bool, open: bool) {
        let (n, t) = (w.steps, w.tread);
        let up = high * 0.5 / n as f32;
        let run = (n - 1) as f32;
        let lane = (w.zm - w.z0) * 0.5 - 0.02;
        let (near, far) = (w.zm + 0.02 + lane, w.z0 + lane);
        for (from, dir, z, base) in [(w.foot, -1.0, near, 0.0), (w.land, 1.0, far, high * 0.5)] {
            let solid = ground && base == 0.0;
            for i in 0..n - 1 {
                let top = base + (i + 1) as f32 * up;
                let x = from + dir * (i as f32 + 0.5) * t;
                let deep = if solid { top * 0.5 } else { up * 0.5 + 0.025 };
                self.m.boxed(tex::CONCRETE, Xf::at(v3(x, top - deep, z)), v3(t * 0.5, deep, lane), 1.5, [214, 208, 196, 60]);
                soft(&mut self.m, tex::CONCRETE, Xf::at(v3(x - dir * 0.012, top - 0.012, z)), v3(t * 0.5 + 0.014, 0.016, lane + 0.012), 0.006, TREAD);
            }
            if !solid {
                let (dx, dy) = (run * t * 0.5, run * up * 0.5);
                let len = (dx * dx + dy * dy).sqrt();
                let along = v3(dir * dx / len, dy / len, 0.0);
                let out = v3(-along.y * dir, along.x * dir, 0.0);
                let mid = v3(from + dir * dx, base + dy, z) - out * 0.085;
                self.m.boxed(tex::PLASTER, Xf { x: along, y: out, z: along.cross(out), t: mid }, v3(len + 0.04, 0.05, lane - 0.02), 2.0, FASCIA);
            }
            // Handrail and balusters on the open sides.
            let inner = if dir < 0.0 { w.zm + 0.05 } else { w.zm - 0.05 };
            let sides = [Some(inner), (open && dir < 0.0).then_some(w.z1 - 0.1)];
            for z in sides.into_iter().flatten() {
                let at = |k: f32, y: f32| v3(from + dir * k * t, base + k * up + y, z);
                self.rail(at(0.0, 0.95), at(run + 0.5, 0.95));
                for i in 0..n - 1 {
                    self.post(at(i as f32 + 0.5, up * 0.5), 0.93, 0.008);
                }
                self.post(at(0.0, 0.0), 0.97, 0.022);
            }
        }
        let half = v3((w.land - w.x0) * 0.5, 0.07, (w.z1 - w.z0) * 0.5);
        self.m.boxed(tex::CONCRETE, Xf::at(v3(w.x0 + half.x, high * 0.5 - 0.07, w.z0 + half.z)), half, 1.5, TREAD);
        // A globe over the landing.
        let globe = w.globe(high);
        soft(&mut self.m, tex::FLAT, Xf::at(globe - v3(0.09, 0.0, 0.0)), v3(0.05, 0.05, 0.05), 0.02, BLACK);
        soft(&mut self.m, tex::FLAT, Xf::at(globe), v3(0.085, 0.085, 0.085), 0.084, [255, 242, 214, 160]);
        if open {
            self.rails.push([w.x0, w.z1 - 0.12, w.foot, w.z1 - 0.06]);
            // The landing has a guard of its own towards the lobby.
            let (a, c) = (v3(w.x0, high * 0.5, w.z1 - 0.1), v3(w.land, high * 0.5, w.z1 - 0.1));
            self.rail(a + UP * 0.95, c + UP * 0.95);
            for i in 0..6 {
                self.post(a.lerp(c, i as f32 / 6.0), 0.93, 0.008);
            }
        }
    }
    /// Walls of the lift shaft and the frame of its door on this floor.
    fn shaft(&mut self, x: f32, z0: f32) {
        let (h, f, c) = (self.h, z0 + SHAFT.1, x + SHAFT.0 * 0.5);
        let col = [214, 206, 192, 20];
        for s in [-1.0, 1.0] {
            let px = c + s * (SHAFT.0 * 0.5 - 0.03);
            self.m.boxed(tex::PLASTER, Xf::at(v3(px, h * 0.5, z0 + SHAFT.1 * 0.5)), v3(0.03, h * 0.5, SHAFT.1 * 0.5), 3.0, col);
            self.block(v2(px, z0), v2(px, f), 0.03);
            let (a, e) = (DOORWAY, SHAFT.0 * 0.5);
            self.m.boxed(tex::PLASTER, Xf::at(v3(c + s * (a + e) * 0.5, h * 0.5, f - 0.02)), v3((e - a) * 0.5, h * 0.5, 0.02), 3.0, col);
            self.block(v2(c + s * a, f - 0.03), v2(c + s * e, f - 0.03), 0.03);
            self.part(Xf::at(v3(c + s * (a + 0.03), 1.07, f + 0.004)), tex::FLAT, V3::default(), v3(0.035, 1.07, 0.02), 0.006, STEEL);
        }
        self.m.boxed(tex::PLASTER, Xf::at(v3(c, (h + 2.1) * 0.5, f - 0.02)), v3(DOORWAY, (h - 2.1) * 0.5, 0.02), 3.0, col);
        self.part(Xf::at(v3(c, 2.13, f + 0.004)), tex::FLAT, V3::default(), v3(DOORWAY + 0.065, 0.035, 0.02), 0.006, STEEL);
        self.m.boxed(tex::FLAT, Xf::at(v3(c, 0.004, f - 0.06)), v3(DOORWAY, 0.005, 0.1), 1.0, STEEL);
        self.part(Xf::at(v3(c, 2.36, f + 0.01)), tex::FLAT, V3::default(), v3(0.17, 0.08, 0.014), 0.008, BLACK);
        let call = v3(c + DOORWAY + 0.2, 1.12, f + 0.006);
        self.part(Xf::at(call), tex::FLAT, V3::default(), v3(0.045, 0.1, 0.008), 0.006, STEEL);
        self.m.tube(tex::FLAT, &[(call + v3(0.0, 0.0, 0.004), 0.02), (call + v3(0.0, 0.0, 0.016), 0.018)], 12, [226, 178, 92, 160], true);
        self.add(Fit::Lift, call, 0.0);
    }
}

/// The hall above or below, which shows through the stairwell.
pub struct Storey {
    pub mesh: Shared,
    pub y: f32,
    pub lamps: Vec<V3>,
    pub doors: Vec<Door>,
}

pub struct Lift {
    /// Middle of the cabin's floor, in the frame of the building.
    at: V3,
    /// Height of every stop above the ground floor.
    stops: Vec<f32>,
    y: f32,
    speed: f32,
    door: f32,
    hold: f32,
    /// How long the doors have waited for company.
    late: f32,
    to: Option<u32>,
    /// Just come to a stop.
    pub rang: bool,
    cabin: Shared,
    leaf: Shared,
    bar: Shared,
}
impl Lift {
    pub fn new(b: &Building, w: &Well) -> Option<Self> {
        let x = w.lift?;
        let stops: Vec<f32> = (0..b.floors).map(|f| crate::interior::floor_y(b, f) - b.y).collect();
        let at = v3(x + SHAFT.0 * 0.5, 0.0, w.z0 + 0.1 + CABIN.z);
        let y = stops.at((b.id % b.floors) as usize);
        let up = |m: &Mesh| Rc::new(m.upload());
        let mut leaf = Mesh::default();
        soft(&mut leaf, tex::FLAT, Xf::at(v3(0.0, 1.05, 0.0)), v3(DOORWAY * 0.5 + 0.004, 1.05, 0.012), 0.005, STEEL);
        for k in [-1.0, 1.0] {
            soft(&mut leaf, tex::FLAT, Xf::at(v3(k * 0.1, 1.05, 0.0)), v3(0.006, 0.98, 0.016), 0.004, [150, 152, 156, 200]);
        }
        let mut bar = Mesh::default();
        bar.boxed(tex::FLAT, Xf::ID, v3(0.5, 0.5, 0.5), 1.0, [255, 255, 255, 255]);
        Some(Self { at, stops, y, speed: 0.0, door: 0.0, hold: 0.0, late: 0.0, to: None, rang: false, cabin: up(&cabin(b.floors)), leaf: up(&leaf), bar: up(&bar) })
    }
    pub fn stops(&self) -> usize {
        self.stops.len()
    }
    pub fn moving(&self) -> bool {
        self.speed != 0.0
    }
    /// How fast it runs, against its full speed.
    pub fn pace(&self) -> f32 {
        self.speed.abs() / PACE
    }
    /// The floor the cabin is nearest to.
    pub fn floor(&self) -> u32 {
        self.stops.iter().enumerate().min_by(|a, b| (a.1 - self.y).abs().total_cmp(&(b.1 - self.y).abs())).map_or(0, |a| a.0 as u32)
    }
    pub fn target(&self) -> Option<u32> {
        self.to
    }
    /// Calls the cabin, or sends it off; opens the doors when it is already there.
    pub fn send(&mut self, floor: u32) {
        if self.speed == 0.0 && self.floor() == floor {
            (self.to, self.hold) = (None, 5.0);
        } else if self.speed == 0.0 {
            self.to = Some(floor);
        }
    }
    /// Middle of the cabin's floor.
    pub fn middle(&self) -> V3 {
        self.at
    }
    /// Whether it stands at a floor with its doors open.
    pub fn open_at(&self, floor: u32) -> bool {
        self.speed == 0.0 && self.floor() == floor && self.door > 0.75
    }
    /// Height of a passenger who got on at a floor `from` that lies at `a`.
    pub fn height(&self, a: f32, from: u32) -> f32 {
        a + self.y - self.stops.at(from as usize)
    }
    fn covers(&self, l: V3) -> bool {
        (l.x - self.at.x).abs() < CABIN.x + 0.05 && l.z < self.at.z + CABIN.z + 0.1 && l.z > self.at.z - CABIN.z - 0.1
    }
    fn shut(&self) -> bool {
        self.door < 0.7
    }
    fn step(&mut self, people: &[V3], company: bool, dt: f32) {
        self.late = if company { self.late + dt } else { 0.0 };
        self.rang = false;
        let sill = v2(self.at.x, self.at.z + CABIN.z + 0.12);
        let blocked = self.door > 0.05 && (company && self.late < 6.0 || people.iter().any(|p| (p.xz() - sill).len() < 0.42));
        self.hold = if blocked { self.hold.max(0.6) } else { (self.hold - dt).max(0.0) };
        let Some(goal) = self.to else {
            self.door = approach(self.door, f32::from(self.hold > 0.0), dt * 0.75);
            return;
        };
        if self.door > 0.0 {
            self.door = approach(self.door, f32::from(blocked), dt * 0.75);
            return;
        }
        let left = self.stops.at(goal as usize) - self.y;
        // Slows down so that it comes to rest level with the floor.
        let want = (2.0 * 0.9 * left.abs()).sqrt().min(PACE) * left.signum();
        self.speed = approach(self.speed, want, dt * 1.1);
        self.y += self.speed * dt;
        if left.abs() < 0.012 || (self.stops.at(goal as usize) - self.y) * left < 0.0 {
            (self.y, self.speed, self.to, self.hold, self.rang) = (self.stops.at(goal as usize), 0.0, None, 5.0, true);
        }
    }
}

fn cabin(floors: u32) -> Mesh {
    let mut m = Mesh::default();
    let (hx, tall, hz) = (CABIN.x, CABIN.y, CABIN.z);
    let panel = [172, 140, 104, 90];
    m.boxed(tex::CONCRETE, Xf::at(v3(0.0, -0.02, 0.05)), v3(hx, 0.022, hz + 0.06), 0.8, [92, 88, 84, 170]);
    m.boxed(tex::FLAT, Xf::at(v3(0.0, tall + 0.02, 0.05)), v3(hx, 0.02, hz + 0.06), 1.0, CREAM);
    for (c, half) in [(v3(0.0, 0.0, -hz - 0.02), v3(hx, 0.0, 0.02)), (v3(-hx - 0.02, 0.0, 0.0), v3(0.02, 0.0, hz + 0.02)), (v3(hx + 0.02, 0.0, 0.0), v3(0.02, 0.0, hz + 0.02))] {
        m.boxed(tex::WOOD, Xf::at(c + UP * 0.5), half + UP * 0.5, 1.4, panel);
        m.boxed(tex::FLAT, Xf::at(c + UP * (tall + 1.0) * 0.5), half + UP * ((tall - 1.0) * 0.5), 1.0, STEEL);
    }
    for s in [-1.0, 1.0] {
        let half = (hx - DOORWAY) * 0.5;
        m.boxed(tex::FLAT, Xf::at(v3(s * (hx - half), tall * 0.5, hz + 0.01)), v3(half, tall * 0.5, 0.015), 1.0, STEEL);
    }
    m.boxed(tex::FLAT, Xf::at(v3(0.0, (tall + 2.08) * 0.5, hz + 0.01)), v3(DOORWAY, (tall - 2.08) * 0.5, 0.015), 1.0, STEEL);
    m.tube(tex::FLAT, &[(v3(-hx + 0.12, 0.92, -hz + 0.06), 0.016), (v3(hx - 0.12, 0.92, -hz + 0.06), 0.016)], 8, STEEL, true);
    for s in [-1.0, 1.0] {
        m.tube(tex::FLAT, &[(v3(s * (hx - 0.2), 0.92, -hz), 0.01), (v3(s * (hx - 0.2), 0.92, -hz + 0.06), 0.01)], 6, STEEL, false);
    }
    // Buttons, one for every floor.
    let c = v3(hx - 0.004, 1.2, hz - 0.3);
    soft(&mut m, tex::FLAT, Xf::at(c), v3(0.008, 0.36, 0.1), 0.006, BLACK);
    for i in 0..floors {
        let b = c + v3(-0.008, -0.27 + (i / 2) as f32 * 0.085, if i % 2 == 0 { 0.04 } else { -0.04 });
        m.tube(tex::FLAT, &[(b, 0.021), (b - v3(0.01, 0.0, 0.0), 0.018)], 12, [228, 224, 214, 160], true);
        for (p, flat) in bars(i) {
            let half = if flat { v3(0.001, 0.0012, 0.005) } else { v3(0.001, 0.005, 0.0012) };
            m.boxed(tex::FLAT, Xf::at(b + v3(-0.0112, p.y * 0.0105, p.x * 0.0105)), half, 1.0, BLACK);
        }
    }
    m
}

/// What the interior of a floor knows about the way to its neighbours.
pub struct Way {
    pub well: Well,
    pub near: Vec<Storey>,
    pub rails: Vec<[f32; 4]>,
    /// To the next floor up and down, where there is one.
    up: Option<f32>,
    down: Option<f32>,
    base: f32,
    pub lift: Option<Lift>,
}
impl Way {
    pub fn new(b: &Building, floor: u32, well: Well, near: Vec<Storey>, rails: Vec<[f32; 4]>) -> Self {
        let base = crate::interior::floor_y(b, floor) - b.y;
        Self { well, near, rails, up: (floor + 1 < b.floors).then(|| rise(b, floor)), down: (floor > 0).then(|| rise(b, floor - 1)), base, lift: Lift::new(b, &well) }
    }
    /// Height underfoot at a place, for somebody now at height `l.y`; all in the frame of the floor.
    pub fn ground(&self, l: V3) -> f32 {
        let w = &self.well;
        if let Some(c) = self.lift.as_ref().filter(|c| c.covers(l)) {
            return c.y - self.base;
        }
        if !w.holds(l.xz()) {
            return 0.0;
        }
        let near = l.z > w.zm;
        let k = ((w.foot - l.x) / (w.foot - w.land)).clamp(0.0, 1.0);
        let mut best = 0.0;
        let mut gap = f32::MAX;
        let mut offer = |y: f32| {
            if (y - l.y).abs() < gap {
                (best, gap) = (y, (y - l.y).abs());
            }
        };
        if let Some(h) = self.up {
            offer(h * if near { k * 0.5 } else { 1.0 - k * 0.5 });
        }
        if let Some(h) = self.down {
            offer(-h * if near { 1.0 - k * 0.5 } else { k * 0.5 });
        }
        best
    }
    /// The floor to move on to, once somebody has passed the landing.
    pub fn passed(&self, l: V3, floor: u32) -> Option<u32> {
        if !self.well.holds(l.xz()) {
            return None;
        }
        if self.up.is_some_and(|h| l.y > h * 0.5 + 0.25) {
            return Some(floor + 1);
        }
        self.down.is_some_and(|h| l.y < -h * 0.5 - 0.25).then(|| floor.saturating_sub(1))
    }
    pub fn on_stairs(&self, p: V2) -> bool {
        self.well.holds(p)
    }
    pub fn aboard(&self, l: V3) -> bool {
        self.lift.as_ref().is_some_and(|c| (l.x - c.at.x).abs() < CABIN.x && (l.z - c.at.z).abs() < CABIN.z - 0.02)
    }
    /// Room for a second passenger next to the first.
    pub fn beside(&self, l: V3) -> Option<V3> {
        let c = self.lift.as_ref().filter(|_| self.aboard(l))?;
        let side = if l.x > c.at.x { -0.4 } else { 0.4 };
        Some(v3(c.at.x + side, l.y, c.at.z - 0.2))
    }
    /// Closed doors of the lift as an obstacle.
    pub fn barrier(&self) -> Option<[f32; 4]> {
        let c = self.lift.as_ref().filter(|c| c.shut() || (c.y - self.base).abs() > 0.05)?;
        let z = c.at.z + CABIN.z + 0.12;
        Some([c.at.x - DOORWAY, z - 0.05, c.at.x + DOORWAY, z + 0.05])
    }
    /// Keeps a passenger inside the cabin while its doors are shut.
    pub fn confine(&self, l: V3, r: f32) -> Option<V3> {
        let c = self.lift.as_ref().filter(|c| c.shut() && self.aboard(l))?;
        Some(v3(l.x.clamp(c.at.x - CABIN.x + r, c.at.x + CABIN.x - r), l.y, l.z.clamp(c.at.z - CABIN.z + r, c.at.z + CABIN.z - r)))
    }
    /// `company`: somebody is still on the way to a passenger.
    pub fn step(&mut self, people: &[V3], company: bool, dt: f32) {
        if let Some(c) = &mut self.lift {
            c.step(people, company, dt);
        }
    }
    /// How far a ray gets before the floor, a ceiling or the cabin stops it.
    pub fn ray(&self, o: V3, d: V3, h: f32, max: f32) -> f32 {
        let mut t = max;
        let cross = |c: f32| if d.y.abs() > 1e-6 { (c - o.y) / d.y } else { -1.0 };
        if self.aboard(o)
            && let Some(c) = &self.lift
        {
            let y = c.y - self.base;
            for k in [cross(y + 0.03), cross(y + CABIN.y - 0.04)] {
                if k > 0.0 {
                    t = t.min(k);
                }
            }
            if c.shut() {
                for (p, v, m, half) in [(o.x, d.x, c.at.x, CABIN.x - 0.05), (o.z, d.z, c.at.z, CABIN.z - 0.05)] {
                    if v.abs() > 1e-6 {
                        t = t.min(((m + half * v.signum() - p) / v).max(0.0));
                    }
                }
            }
            return t;
        }
        // Ceilings from below and floors from above, open only over the stairs.
        let planes = [(0.0, false, self.down.is_some()), (h, true, self.up.is_some()), (self.up.unwrap_or(h), false, true), (-0.2, true, true)];
        for (c, rising, holed) in planes {
            let k = cross(c);
            if k > 0.0 && k < t && (d.y > 0.0) == rising && !(holed && self.well.holds((o + d * k).xz())) {
                t = k;
            }
        }
        let (lo, hi) = (self.down.map_or(0.0, |x| -x), self.up.map_or(h, |x| x + h));
        for k in [cross(lo + 0.02), cross(hi - 0.05)] {
            if k > 0.0 {
                t = t.min(k);
            }
        }
        t
    }
    pub fn draw(&self, frame: Xf, out: &mut Vec<Object>, lamps: &mut Vec<Lamp>, leaf: &Shared) {
        let mut put = |mesh: &Shared, xf: Xf, tint: [f32; 4], emissive: f32| out.push(Object { mesh: mesh.clone(), xf, tint, shadow: false, emissive });
        let mut push = |mesh: &Shared, xf: Xf, emissive: f32| put(mesh, xf, [1.0; 4], emissive);
        for s in &self.near {
            let f = frame.then(Xf::at(UP * s.y));
            push(&s.mesh, f, 0.0);
            for d in &s.doors {
                push(leaf, f.then(d.at(0.0)), 0.0);
            }
            for l in &s.lamps {
                lamps.push(Lamp { pos: f.point(*l - UP * 0.15), color: v3(1.25, 1.0, 0.7) * 1.05, range: 8.5, spot: None });
            }
        }
        for y in self.up.map(|h| self.well.globe(h)).into_iter().chain(self.down.map(|h| self.well.globe(h) - UP * h)) {
            lamps.push(Lamp { pos: frame.point(y + v3(0.12, 0.0, 0.0)), color: v3(1.2, 1.0, 0.74) * 0.85, range: 8.0, spot: None });
        }
        let Some(c) = &self.lift else { return };
        let cab = c.at + UP * (c.y - self.base);
        let there = (c.y - self.base).abs() < 0.05;
        let slide = |open: f32| DOORWAY * (0.5 + open * 0.98);
        let front = c.at.z + CABIN.z;
        for (y, open) in self.near.iter().map(|s| (s.y, 0.0)).chain([(0.0, if there { c.door } else { 0.0 })]) {
            for s in [-1.0, 1.0] {
                push(&c.leaf, frame.then(Xf::at(v3(c.at.x + s * slide(open), y, front + 0.13))), 0.0);
            }
        }
        if there && c.door > 0.0 || c.moving() || c.to.is_some() || c.shut() {
            push(&c.cabin, frame.then(Xf::at(cab)), 0.0);
            for s in [-1.0, 1.0] {
                push(&c.leaf, frame.then(Xf::at(v3(c.at.x + s * slide(c.door), cab.y, front + 0.05))), 0.0);
            }
            push(&c.bar, frame.then(Xf::at(cab + UP * (CABIN.y - 0.012))).scaled(v3(0.7, 0.012, 0.5)), 1.0);
            lamps.push(Lamp { pos: frame.point(cab + UP * (CABIN.y - 0.25)), color: v3(1.1, 1.02, 0.88) * 0.8, range: 3.2, spot: None });
        }
        // The floor it is passing, over the door and above the buttons, with a bar for the way it goes.
        let over = Xf::at(v3(c.at.x, 2.36, c.at.z + CABIN.z + 0.22));
        let within = Xf::yaw(PI * 0.5, cab + v3(CABIN.x - 0.02, 1.68, CABIN.z - 0.3));
        for (face, k) in [(over, 0.045), (within, 0.03)] {
            let face = frame.then(face);
            for (p, flat) in bars(c.floor()) {
                let size = if flat { v3(0.8, 0.2, 0.1) } else { v3(0.2, 0.8, 0.1) } * k;
                put(&c.bar, Xf { t: face.point(p * k), ..face }.scaled(size), AMBER, 1.0);
            }
            if c.speed != 0.0 {
                for i in 0..3 {
                    let y = (i as f32 - 1.0) * 0.5 * c.speed.signum();
                    put(&c.bar, Xf { t: face.point(v3(1.9, y, 0.0) * k), ..face }.scaled(v3(1.0 - i as f32 * 0.4, 0.22, 0.1) * k), AMBER, 1.0);
                }
            }
        }
    }
}

impl Storey {
    /// The hall of a neighbouring floor, `y` above or below this one.
    pub fn new(b: &Building, floor: u32, y: f32, paint: [u8; 4], set: &Setup, lit: bool) -> Self {
        let span = Span::of(b, floor);
        let well = Well::of(b, Span::of(b, 1));
        let mut p = Plan::new(height(b, floor), b.id ^ floor.wrapping_mul(0x91));
        p.hall(b, floor, &well, span.x1, paint, &flats::units(b, floor, set.whole), set.shared(b, floor));
        if lobby(b, floor) {
            let main = Rect { x0: span.x0, z0: well.z1, x1: span.x1, z1: -0.2 };
            p.lobby(main, b.door(), paint);
            let door = b.door();
            let hole: Hole = (main.x1 - door - 0.62, main.x1 - door + 0.62, 0.0, 2.3);
            p.wall(v2(main.x1, main.z1), v2(main.x0, main.z1), tex::PLASTER, paint, &[hole]);
            p.street_door(door, main.z1);
        }
        let lamps = p.fix.iter().filter(|f| f.kind == Fit::Light && lit).map(|f| f.lamp).collect();
        Self { mesh: Rc::new(p.m.upload()), y, lamps, doors: p.doors }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Climbs from the ground to the top of every kind of building and back down, on foot.
    #[test]
    fn stairs_lead_up_and_down() {
        let w = crate::world::World::generate();
        let mut seen = 0;
        for b in (0..512).step_by(5).flat_map(|i| (0..512).step_by(7).map(move |j| (i, j))).flat_map(|c| crate::city::buildings(&w, c)).filter(joined) {
            let upper = Span::of(&b, 1);
            let well = Well::of(&b, upper);
            for f in 0..b.floors {
                let s = Span::of(&b, f);
                assert!((s.x0 - upper.x0).abs() < 1e-3 && (s.d - upper.d).abs() < 1e-3, "{:?} floor {f}", b.usage);
                assert!(well.gap + 0.5 < s.x1 && well.gap - 0.5 > well.foot, "{:?} {} wide: door at {}", b.usage, s.x1 - s.x0, well.gap - s.x0);
                assert!(well.lift.is_none_or(|x| x + SHAFT.0 < s.x1 + 0.1), "{:?} lift", b.usage);
            }
            let way = |f: u32| (Way { well, near: Vec::new(), rails: Vec::new(), up: (f + 1 < b.floors).then(|| rise(&b, f)), down: (f > 0).then(|| rise(&b, f - 1)), base: 0.0, lift: None }, f);
            let (near, far) = (well.z1 - 0.5, well.z0 + 0.5);
            let round = [(well.foot + 0.3, near), (well.land - 0.3, near), (well.land - 0.3, far), (well.foot + 0.3, far)];
            for climb in [true, false] {
                let (mut now, mut y) = (way(if climb { 0 } else { b.floors - 1 }), 0.0f32);
                let mut path: Vec<(f32, f32)> = round.to_vec();
                if !climb {
                    path.reverse();
                }
                for _ in 1..b.floors {
                    for q in path.windows(2) {
                        let (a, c) = (v2(q.at(0).0, q.at(0).1), v2(q.at(1).0, q.at(1).1));
                        for k in 0..=80 {
                            let p = a.lerp(c, k as f32 / 80.0);
                            let next = now.0.ground(p.at(y));
                            assert!((next - y).abs() < 0.12, "{:?} jumps {y} to {next}", b.usage);
                            y = next;
                            if let Some(f) = now.0.passed(p.at(y), now.1) {
                                y += if f > now.1 { -rise(&b, now.1) } else { rise(&b, f) };
                                now = way(f);
                            }
                        }
                    }
                    assert!(y.abs() < 1e-3);
                }
                assert_eq!(now.1, if climb { b.floors - 1 } else { 0 });
            }
            seen += 1;
        }
        assert!(seen > 200, "{seen} buildings");
    }
}
