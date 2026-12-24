//! Schools: one in every settlement with room for it, and the children who walk there, study and play.
use crate::agents::{Mind, Person, route, track};
use crate::audio::{self, Snd};
use crate::city::{Building, HOUSE, Roof, Use};
use crate::game::{Buy, Game, HOSTS, Item, Shop};
use crate::interior::soft;
use crate::math::*;
use crate::mesh::{Mesh, Shared, rgb};
use crate::people::Dress;
use crate::render::{Object, Scene};
use crate::script::{self, Machine};
use crate::tex;
use crate::ui::tr;
use crate::world::{HALF_W, Kind, SEED, WALK_W, World, Zone, ci, inset, ni};
use std::rc::Rc;

pub struct School {
    pub cell: (i32, i32),
    pub name: &'static str,
    side: usize,
    floors: u32,
}
/// Yard between the street and the building: x along the street, z towards it.
pub struct Yard {
    pub f: Xf,
    pub half: V2,
}
/// Hours of the school day.
const COME: std::ops::Range<f32> = 7.6..8.5;
const STUDY: std::ops::Range<f32> = 8.5..15.4;
const PLAY: [std::ops::Range<f32>; 2] = [10.2..10.75, 12.0..13.0];
const LEAVE: std::ops::Range<f32> = 15.4..16.1;
const DEEP: f32 = 12.5;
const PUPILS: usize = 14;
const GATE: f32 = 2.2;

fn lot(w: &World, c: (i32, i32)) -> [V2; 4] {
    inset(w.corners(c), w.sides(c).map(|k| (HALF_W.at(k as usize) + WALK_W.at(k as usize)).max(3.0)))
}
fn seed(c: (i32, i32)) -> u32 {
    hash2(c.0, c.1, SEED + 500) & !63
}
/// Picks the level, roomy block nearest the middle of each settlement.
pub fn found(w: &World) -> Vec<School> {
    let fit = |c: (i32, i32), kind: Kind| {
        let zone = w.zone.at(ci(c.0, c.1));
        let good = if kind == Kind::City { zone == Zone::Housing } else { matches!(zone, Zone::Village | Zone::Suburb | Zone::Housing) };
        if !good || seed(c) == HOUSE & !63 || w.offices.iter().any(|o| o.0 & !63 == seed(c)) {
            return None;
        }
        let side = (0..4).max_by_key(|k| w.sides(c).at(*k)).filter(|k| w.sides(c).at(*k) > 0)?;
        let q = lot(w, c);
        let short = (0..4).map(|k| (q.at((k + 1) % 4) - q.at(k)).len()).fold(f32::MAX, f32::min);
        let h = q.map(|p| w.height(p));
        let steep = h.iter().copied().fold(f32::MIN, f32::max) - h.iter().copied().fold(f32::MAX, f32::min);
        let plan = School { cell: c, name: "", side, floors: 1 };
        let half = plan.yard(w).half;
        (short > 34.0 && steep < 2.6 && plan.building(w).width() > 18.5 && half.y > 7.5 && half.x > 12.5).then_some(side)
    };
    let mut out: Vec<School> = Vec::new();
    for p in w.places.iter().filter(|p| matches!(p.kind, Kind::City | Kind::Town | Kind::Village)) {
        let ring = |r: i32| (-r - 1..=r).flat_map(move |j| (-r - 1..=r).map(move |i| (i, j))).filter(move |(i, j)| *i == -r - 1 || *i == r || *j == -r - 1 || *j == r);
        let spot = (0..14).flat_map(ring).map(|(i, j)| (p.node.0 + i, p.node.1 + j)).find_map(|c| Some((c, fit(c, p.kind)?)));
        if let Some((cell, side)) = spot.filter(|s| out.iter().all(|o| o.cell != s.0)) {
            let floors = match p.kind {
                Kind::City => 3,
                Kind::Town => 2,
                _ => 1,
            };
            out.push(School { cell, name: p.name, side, floors });
        }
    }
    out
}
impl School {
    fn axes(&self, w: &World) -> (V2, V2, f32, f32) {
        let q = lot(w, self.cell);
        let at = |k: usize| q.at((self.side + k) % 4);
        let t = (at(1) - at(0)).norm();
        let mid = at(0).lerp(at(1), 0.5);
        let deep = [at(2), at(3)].map(|p| (p - mid).dot(t.perp())).into_iter().fold(f32::MAX, f32::min);
        let wide = [(at(1), at(0)), (at(2), at(3))].map(|(a, b)| (a - mid).dot(t).min((mid - b).dot(t))).into_iter().fold(f32::MAX, f32::min);
        (mid, t, wide * 2.0, deep)
    }
    pub fn building(&self, w: &World) -> Building {
        let (mid, t, wide, deep) = self.axes(w);
        let inn = t.perp();
        let (front, half) = (mid + inn * (deep - DEEP - 1.5), (wide * 0.5 - 1.5).min(14.5));
        let (l, r) = (front - t * half, front + t * half);
        let q = [r, l, l + inn * DEEP, r + inn * DEEP];
        let y = q.iter().map(|p| w.height(*p)).fold(f32::MAX, f32::min).max(w.height(front) - 0.5) + 0.2;
        Building {
            id: seed(self.cell),
            q,
            y,
            floors: self.floors,
            ground: 3.7,
            floor: 3.4,
            over: 0.0,
            wall: tex::PLASTER,
            sheet: tex::FACADE,
            color: rgb(0.93, 0.8, 0.56, 0.12),
            trim: rgb(0.95, 0.93, 0.88, 0.2),
            roof: Roof::Hip,
            tile: rgb(0.95, 0.9, 0.86, 0.1),
            usage: Use::School,
            zone: w.zone.at(ci(self.cell.0, self.cell.1)),
        }
    }
    pub fn yard(&self, w: &World) -> Yard {
        let (mid, t, wide, deep) = self.axes(w);
        let long = deep - DEEP - 1.5;
        let c = mid + t.perp() * (long * 0.5);
        let z = (-t.perp()).at(0.0);
        Yard { f: Xf { x: UP.cross(z), y: UP, z, t: c.at(w.height(c) + 0.15) }, half: v2(wide * 0.5 - 0.3, long * 0.5) }
    }
    /// The node of the street outside the gate.
    fn street(&self, w: &World) -> usize {
        let (a, b) = [((0, 0), (1, 0)), ((1, 0), (1, 1)), ((1, 1), (0, 1)), ((0, 1), (0, 0))].at(self.side);
        let node = |d: (i32, i32)| ni(self.cell.0 + d.0, self.cell.1 + d.1);
        if w.neighbours(node(a)).count() >= w.neighbours(node(b)).count() { node(a) } else { node(b) }
    }
}
impl Yard {
    pub fn at(&self, x: f32, z: f32) -> V2 {
        self.f.point(v3(x * self.half.x, 0.0, z * self.half.y)).xz()
    }
    fn gate(&self) -> V2 {
        self.f.point(v3(0.0, 0.0, self.half.y + 0.8)).xz()
    }
    /// Runs of the low wall round the yard, open at the gate.
    pub fn walls(&self) -> Vec<(V2, V2)> {
        let p = |x: f32, z: f32| self.f.point(v3(x, 0.0, z)).xz();
        let (x, z) = (self.half.x, self.half.y);
        vec![(p(-x, z), p(-GATE, z)), (p(GATE, z), p(x, z)), (p(-x, -z), p(-x, z)), (p(x, z), p(x, -z))]
    }
    /// Wall, railings, basketball posts and the sign at the gate, measured from `o`.
    pub fn furniture(&self, w: &World, o: V3) -> Mesh {
        let mut m = Mesh::default();
        let (stone, steel) = (rgb(0.86, 0.83, 0.76, 0.1), rgb(0.18, 0.3, 0.38, 0.5));
        let ground = |p: V2| p.at(w.height(p) + 0.15) - o;
        for (a, b) in self.walls() {
            let n = ((b - a).len() / 2.6).ceil().max(1.0) as usize;
            for i in 0..n {
                let (p, q) = (ground(a.lerp(b, i as f32 / n as f32)), ground(a.lerp(b, (i + 1) as f32 / n as f32)));
                let (l, low) = ((q - p).len(), p.y.min(q.y) - 0.3);
                let f = Xf::yaw(yaw_of(q - p), p.lerp(q, 0.5).xz().at(low));
                m.boxed(tex::CONCRETE, Xf { t: f.t + UP * 0.45, ..f }, v3(0.12, 0.45, l * 0.5 + 0.02), 2.0, stone);
                m.boxed(tex::FLAT, Xf { t: f.t + UP * 1.85, ..f }, v3(0.02, 0.025, l * 0.5), 1.0, steel);
                m.boxed(tex::CONCRETE, Xf { t: p.xz().at(low + 1.0), ..f }, v3(0.17, 1.0, 0.17), 2.0, stone);
                for k in 1..8 {
                    m.boxed(tex::FLAT, Xf { t: p.lerp(q, k as f32 / 8.0).xz().at(low + 1.37), ..f }, v3(0.012, 0.48, 0.012), 1.0, steel);
                }
            }
        }
        for side in [-1.0, 1.0] {
            let foot = ground(self.at(side * 0.86, 0.05));
            let toward = Xf { x: self.f.z * side, y: UP, z: self.f.x * -side, t: foot };
            m.tube(tex::FLAT, &[(foot, 0.07), (foot + UP * 2.5, 0.06), (toward.point(v3(0.0, 2.95, 0.75)), 0.05)], 10, steel, true);
            soft(&mut m, tex::FLAT, Xf { t: toward.point(v3(0.0, 3.05, 0.8)), ..toward }, v3(0.75, 0.48, 0.02), 0.015, rgb(0.94, 0.94, 0.92, 0.4));
            let ring: Vec<(V3, f32)> = (0..=18).map(|i| (i as f32 / 18.0 * TAU).sin_cos()).map(|(s, c)| (toward.point(v3(s * 0.225, 2.75, 1.08 + c * 0.225)), 0.01)).collect();
            m.tube(tex::FLAT, &ring, 5, rgb(0.8, 0.3, 0.12, 0.5), false);
        }
        // An arch over the gate carries the name.
        let g = |x: f32, y: f32| ground(self.f.point(v3(x, 0.0, self.half.y)).xz()) + UP * y;
        for x in [-GATE, GATE] {
            m.tube(tex::FLAT, &[(g(x, -0.2), 0.05), (g(x, 3.1), 0.05)], 10, steel, false);
        }
        let mid = g(0.0, 3.1);
        soft(&mut m, tex::FLAT, Xf { t: mid, ..self.f }, v3(GATE + 0.1, 0.3, 0.03), 0.02, rgb(0.12, 0.28, 0.36, 0.3));
        m.append(&crate::wear::sign("İLKOKUL", 0.3, crate::wear::CHALK), Xf { t: mid + self.f.z * 0.035 - UP * 0.15, ..self.f }, None);
        m
    }
}

#[derive(Default)]
pub struct Classes {
    near: Option<usize>,
    wait: f32,
    /// Until when the doors stay shut after shots or shouting nearby.
    hush: f32,
    fresh: bool,
    ball: Option<(V3, V3)>,
    /// Boxes of books given, and the last day of helping out.
    pub gifts: u32,
    pub helped: u32,
}
pub fn meshes() -> [Shared; 2] {
    let mut bag = Mesh::default();
    let paint = crate::mesh::PAINT;
    soft(&mut bag, tex::FABRIC, Xf::at(v3(0.0, -0.05, 0.155)), v3(0.115, 0.155, 0.065), 0.05, paint);
    soft(&mut bag, tex::FABRIC, Xf::at(v3(0.0, -0.1, 0.225)), v3(0.085, 0.08, 0.025), 0.022, paint);
    for s in [-1.0, 1.0] {
        bag.tube(
            tex::FABRIC,
            &[(v3(s * 0.07, 0.09, 0.11), 0.014), (v3(s * 0.078, 0.125, 0.02), 0.014), (v3(s * 0.08, 0.06, -0.09), 0.013), (v3(s * 0.095, -0.08, -0.07), 0.012)],
            6,
            [70, 72, 78, 30],
            true,
        );
    }
    let mut ball = Mesh::default();
    soft(&mut ball, tex::FLAT, Xf::ID, v3(0.11, 0.11, 0.11), 0.109, [214, 96, 40, 60]);
    [bag, ball].map(|m| Rc::new(m.upload()))
}
pub fn weekend(day: u32) -> bool {
    crate::desk::weekday(day) > 4
}

impl Game {
    fn in_class(&self) -> bool {
        !weekend(self.day) && STUDY.contains(&self.hour) && !self.at_play()
    }
    fn at_play(&self) -> bool {
        !weekend(self.day) && PLAY.iter().any(|r| r.contains(&self.hour)) && self.weather.rain < 0.2
    }
    pub fn school_shut(&self) -> Option<&'static str> {
        if self.age < self.classes.hush || self.wanted > 0 {
            return Some(tr("Kapılar güvenlik için kilitli", "The doors are locked for safety"));
        }
        (weekend(self.day) || !(7.5..16.5).contains(&self.hour)).then(|| tr("Okul kapalı", "The school is closed"))
    }
    /// Children take fright: everyone outside makes for the door or away from the noise.
    pub fn hush_school(&mut self, at: V3, reach: f32) {
        let w = self.world.clone();
        let Some(s) = self.classes.near.and_then(|k| w.schools.get(k)) else { return };
        let door = s.building(&w).door_pos();
        if (door - at).len() > reach + 45.0 {
            return;
        }
        self.classes.hush = self.age + 180.0;
        for p in self.people.iter_mut().filter(|p| p.mind == Mind::Pupil) {
            p.path.clear();
            p.pace = 4.0;
            if (p.pos - door).len() < 55.0 {
                p.path.push_back(door.xz());
            } else {
                p.path.push_back(p.pos.xz() + (p.pos - at).xz().norm() * 60.0);
            }
        }
    }
    pub fn run_school(&mut self, dt: f32) {
        if self.room.as_ref().is_some_and(|r| r.building.usage == Use::School) {
            // Nobody carries a weapon among children.
            self.me.weapon = 0;
        }
        if self.room.is_some() {
            return;
        }
        let w = self.world.clone();
        let me = self.me.pos.xz();
        let near = w.schools.iter().position(|s| (w.node(ni(s.cell.0, s.cell.1)) - me).len() < 170.0);
        if near != self.classes.near {
            (self.classes.near, self.classes.fresh, self.classes.ball) = (near, true, None);
        }
        let Some(s) = near.and_then(|k| w.schools.get(k)) else {
            self.people.retain(|p| p.mind != Mind::Pupil);
            return;
        };
        let (yard, door) = (s.yard(&w), s.building(&w).door_pos());
        let calm = self.age > self.classes.hush;
        let play = calm && self.at_play();
        let going = calm && !weekend(self.day) && LEAVE.contains(&self.hour);
        let coming = calm && !weekend(self.day) && COME.contains(&self.hour);
        let done = |p: &Person| p.mind == Mind::Pupil && p.path.is_empty() && !play && (p.pos - door).xz().len() < 1.6;
        self.people.retain(|p| !done(p));
        let count = self.people.iter().filter(|p| p.mind == Mind::Pupil).count();
        self.classes.wait -= dt;
        let most = (PUPILS as f32 * self.crowd.min(1.0)) as usize;
        if count < most && self.classes.wait <= 0.0 && (play || going || coming) {
            self.classes.wait = if coming || going { 1.1 } else { 0.35 };
            let seed = self.rng.u32();
            let gap = (door.xz() - me).len();
            let made = if play {
                // In the yard already if the break began before anybody came by.
                let spot = if self.classes.fresh && gap > 60.0 { yard.at(self.rng.range(-0.8, 0.8), self.rng.range(-0.8, 0.8)) } else { door.xz() };
                Some((spot, Vec::new()))
            } else {
                self.school_run(s, &yard, door.xz(), coming)
            };
            if let Some((at, path)) = made {
                let id = self.next_id();
                let mut p = Person::new(id, Dress::Pupil, seed, at.at(w.ground(at).0), self.bodies.len());
                (p.mind, p.pace) = (Mind::Pupil, 1.0 + p.anim.seed * 0.45);
                p.path = path.into();
                self.people.push(p);
            }
        }
        if count >= most {
            self.classes.fresh = false;
        }
        if play {
            self.romp(&yard, dt);
        } else {
            self.classes.ball = None;
            // The bell: whoever is still about with nowhere to go returns to the door.
            for p in self.people.iter_mut().filter(|p| p.mind == Mind::Pupil && p.path.is_empty()) {
                if (p.pos - door).len() < 60.0 {
                    p.path.push_back(door.xz());
                    p.pace = p.pace.clamp(1.4, 2.2);
                } else {
                    p.pace = p.pace.min(1.4);
                    p.mind = Mind::Stand;
                    p.timer = 40.0;
                }
            }
        }
    }
    /// Start and way of a child between the school and a home a few streets off.
    fn school_run(&mut self, s: &School, yard: &Yard, door: V2, coming: bool) -> Option<(V2, Vec<V2>)> {
        let w = self.world.clone();
        let me = self.me.pos.xz();
        let gate = s.street(&w);
        let (i, j) = (s.cell.0 + self.rng.below(7) as i32 - 3, s.cell.1 + self.rng.below(7) as i32 - 3);
        let home = ni(i, j);
        if home == gate || w.neighbours(home).next().is_none() {
            return None;
        }
        let nodes = if coming { route(&w, home, gate) } else { route(&w, gate, home) };
        let side = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
        let mut way: Vec<V2> =
            nodes.windows(2).filter_map(|e| track(&w, e.at(0), e.at(1), |c| side * (HALF_W.at(c as usize) + WALK_W.at(c as usize).max(1.4) * 0.55), 6.0)).flat_map(|t| t.0).collect();
        if way.is_empty() || nodes.len() > 9 {
            return None;
        }
        if !coming {
            way.splice(0..0, [yard.at(0.0, 0.0), yard.gate()]);
            return Some((door, way));
        }
        way.extend([yard.gate(), yard.at(0.0, 0.0), door]);
        // They come round a corner, not out of thin air.
        let k = way.iter().position(|p| (60.0..110.0).contains(&(*p - me).len()))?;
        way.drain(..k);
        Some((way.first().copied()?, way))
    }
    /// Break: some chase the ball, some tag each other, the rest stand and talk.
    fn romp(&mut self, yard: &Yard, dt: f32) {
        let (mut at, mut vel) = self.classes.ball.unwrap_or((yard.f.t + UP * 0.6, V3::default()));
        let kicker = self.people.iter().filter(|p| p.mind == Mind::Pupil && p.anim.seed < 0.45 && (p.pos - at).xz().len() < 0.65).map(|p| p.id).next();
        if kicker.is_some() && vel.xz().len() < 2.5 {
            let to = yard.at(self.rng.range(-0.75, 0.75), self.rng.range(-0.6, 0.6));
            vel = ((to - at.xz()) * 0.8).at(0.0) + UP * self.rng.range(1.0, 3.6);
            audio::play(Snd::Punch, at, 0.18);
        }
        vel.y -= 9.8 * dt;
        at += vel * dt;
        let floor = self.world.ground(at.xz()).0 + 0.11;
        if at.y < floor {
            at.y = floor;
            vel = v3(vel.x, if vel.y < -0.8 { -vel.y * 0.58 } else { 0.0 }, vel.z) * (1.0 - dt * 1.3);
        }
        let l = yard.f.inv_point(at);
        for (axis, over) in [(yard.f.x, l.x.abs() > yard.half.x - 0.4), (yard.f.z, l.z.abs() > yard.half.y - 0.4)] {
            if over && vel.dot(axis) * (at - yard.f.t).dot(axis) > 0.0 {
                vel -= axis * (vel.dot(axis) * 1.6);
            }
        }
        self.classes.ball = Some((at, vel));
        for p in self.people.iter_mut().filter(|p| p.mind == Mind::Pupil) {
            let k = p.anim.seed;
            if k < 0.45 {
                // Each runs for a point of their own beside the ball, so they do not pile up.
                let (s, c) = (k * 60.0 + p.anim.time * 0.3).sin_cos();
                let gap = (at - p.pos).xz().len();
                p.path.clear();
                p.path.push_back(at.xz() + v2(s, c) * (0.3 + k * 3.4));
                p.pace = if gap > 6.0 { 3.4 } else { 2.3 };
            } else if p.path.is_empty() {
                if k < 0.75 {
                    p.path.push_back(yard.at(self.rng.range(-0.85, 0.85), self.rng.range(-0.8, 0.8)));
                    p.pace = self.rng.range(1.6, 3.6);
                } else {
                    let (s, c) = (k * 90.0).sin_cos();
                    let mid = yard.f.point(v3(-yard.half.x * 0.6, 0.0, -yard.half.y * 0.55)).xz();
                    let spot = mid + v2(s, c) * 0.95;
                    if (spot - p.pos.xz()).len() > 1.1 {
                        p.path.push_back(spot);
                        p.pace = 1.3;
                    } else {
                        p.yaw = damp(p.yaw, yaw_of((mid - spot).at(0.0)), 4.0, dt);
                    }
                }
            }
        }
    }
    /// Seats the class of the floor just entered, or the people of an office.
    pub fn fill_desks(&mut self) {
        self.office.empty();
        let Some(r) = &self.room else { return };
        let (usage, frame) = (r.building.usage, r.frame);
        let work = match usage {
            Use::School => self.in_class() || self.at_play() && self.weather.rain >= 0.2,
            Use::Studio => (9.0..19.0).contains(&self.hour) && !weekend(self.day),
            Use::Office => (9.0..18.0).contains(&self.hour) && !weekend(self.day),
            _ => false,
        };
        if !work {
            return;
        }
        let base = r.building.id ^ (r.floor * 7919);
        let desks = r.desks.clone();
        for (i, (p, yaw, stands)) in desks.into_iter().enumerate() {
            let seed = hash(base ^ (i as u32 * 131));
            if !stands && seed % 100 >= if usage == Use::School { 72 } else { 80 } {
                continue;
            }
            let dress = if usage == Use::School && !stands { Dress::Pupil } else { Dress::Civil };
            let id = self.next_id();
            let height = if stands {
                0.0
            } else if dress == Dress::Pupil {
                0.5
            } else {
                0.53
            };
            let mut q = Person::new(id, dress, seed, frame.point(p + UP * height), self.bodies.len());
            (q.mind, q.inside) = (Mind::Act, true);
            q.yaw = wrap_angle(yaw_of(frame.dir(heading(yaw))));
            (q.anim.sit, q.anim.lounge) = (f32::from(!stands), if dress == Dress::Pupil { 0.45 } else { 0.3 });
            if !stands && dress == Dress::Civil {
                self.seat_typist(&mut q, seed);
            }
            self.people.push(q);
        }
    }
    pub fn open_school(&mut self) {
        let item = |t: &str, e: &str, price: i64, act: Buy| Item { name: [t.into(), e.into()], price, act };
        let items = vec![item("Okulun bir ihtiyacı var mı?", "Does the school need anything?", 0, Buy::Fetch), item("Kütüphaneye kitap bağışla", "Donate books to the library", 120, Buy::Books)];
        self.shop = Some(Shop { usage: Use::School, title: None, cursor: 0, items });
        audio::ui(Snd::Click);
    }
    pub fn answer_school(&mut self, act: Buy) {
        self.shop = None;
        if act == Buy::Books {
            self.me.money -= 120;
            self.classes.gifts += 1;
            audio::ui(Snd::Cash);
            let n = self.classes.gifts;
            return self.note(format!("{} {n}", tr("Kitaplar rafa kondu. Bağışladığın koli:", "The books are on the shelf. Boxes you have given:")));
        }
        let Some(s) = self.room.as_ref().and_then(|r| self.world.schools.iter().find(|s| seed(s.cell) == r.building.id)) else { return };
        if self.script.is_some() || self.job.is_some() {
            return self.note(tr("Önce elindeki işi bitir.", "Finish the job you have first."));
        }
        if self.classes.helped == self.day {
            return self.note(tr("Bugünlük tamam. Yarın uğra.", "That's all for today. Come by tomorrow."));
        }
        let (i, j) = crate::world::node_ij(s.street(&self.world));
        let name = s.name;
        let src = format!(
            r#"fn errand() {{
  say("Müdür", "Kantinde su ve meyve bitti, öğle arasına az kaldı. Marketten bir koli alıp getirir misin?", "The canteen is out of water and fruit and lunch is close. Could you pick up a crate from the market?")
  goal("Marketten koliyi al", "Pick up the crate at the market")
  inside("market")
  wait(1.5)
  goal("Koliyi okula götür: {name}", "Take the crate to the school in {name}")
  goto({i}, {j}, 26)
  say("Müdür", "Tam zamanında. Çocuklar adına teşekkür ederim.", "Just in time. Thank you on behalf of the children.")
  pay(130)
}}"#
        );
        if let Some(m) = script::compile(&src, &HOSTS).ok().and_then(|p| Machine::new(Rc::new(p), Some("errand"))) {
            self.classes.helped = self.day;
            self.stats.jobs += 1;
            self.roll_script(m);
        }
    }
    pub fn draw_school(&self, s: &mut Scene) {
        if let Some((at, vel)) = self.classes.ball {
            let xf = Xf::axis(UP.cross(vel).norm(), self.age * vel.len() * 4.0);
            s.objects.push(Object { mesh: self.satchels[1].clone(), xf: Xf { t: at, ..xf }, tint: [1.0; 4], shadow: true, emissive: 0.0 });
        }
    }
    /// The colour of the satchel, for children on their way; it stays in class during break.
    pub fn satchel(&self, p: &Person) -> Option<[f32; 4]> {
        (p.dress == Dress::Pupil && !p.inside && !self.at_play())
            .then(|| [[0.55, 0.16, 0.14, 1.0], [0.13, 0.28, 0.46, 1.0], [0.2, 0.36, 0.24, 1.0], [0.62, 0.42, 0.14, 1.0], [0.36, 0.2, 0.42, 1.0]].at((p.anim.seed * 97.0) as usize % 5))
    }
    #[cfg(feature = "probe")]
    pub fn probe_school(&mut self, k: usize, how: usize) {
        let w = self.world.clone();
        let Some(s) = w.schools.get(k) else { return println!("  {} schools", w.schools.len()) };
        let y = s.yard(&w);
        println!(
            "  {} of {}: {} yard {:?} class {} play {} pupils {}",
            k,
            w.schools.len(),
            s.name,
            y.half,
            self.in_class(),
            self.at_play(),
            self.people.iter().filter(|p| p.mind == Mind::Pupil).count()
        );
        if let Some(r) = self.room.as_ref().filter(|_| how == 2) {
            let spot = r.desks.iter().find(|d| d.2).map_or(V3::default(), |d| d.0 + v3(-1.6, 0.0, 0.7));
            self.me.pos = r.frame.point(spot);
            self.me.look = v2(yaw_of(r.frame.dir(v3(0.45, 0.0, 1.0))), -0.12);
            return;
        }
        if let Some(p) = self.people.iter().find(|p| p.mind == Mind::Pupil && p.pos.y > 0.0).filter(|_| how == 1) {
            let f = heading(p.yaw);
            let q = (p.pos + f * 2.6).xz();
            self.me.look = v2(yaw_of(-f), -0.12);
            self.me.pos = q.at(w.ground(q).0);
            return;
        }
        let q = y.f.point(v3(1.0, 0.0, y.half.y + 3.4)).xz();
        self.me.pos = q.at(w.ground(q).0);
        self.me.look = v2(yaw_of(-y.f.z), -0.02);
        (self.riding, self.room) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schools_have_a_yard_a_street_and_no_neighbours() {
        let w = World::generate();
        let settled = w.places.iter().filter(|p| matches!(p.kind, Kind::City | Kind::Town | Kind::Village)).count();
        assert!(w.schools.len() * 10 >= settled * 7, "{} schools for {settled} settlements", w.schools.len());
        for s in &w.schools {
            let list = crate::city::buildings(&w, s.cell);
            assert!(list.len() == 1 && list.iter().all(|b| b.usage == Use::School && b.width() > 18.0), "{}", s.name);
            let y = s.yard(&w);
            assert!(y.half.y > 7.0 && y.half.x > 12.0, "{} {:?}", s.name, y.half);
            assert!(w.neighbours(s.street(&w)).next().is_some(), "{}", s.name);
            assert!(w.offices.iter().all(|o| o.0 & !63 != seed(s.cell)));
            assert!(w.sides(s.cell).at(s.side) > 0);
        }
    }
}
