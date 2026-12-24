//! Life on the long roads: coupling a trailer, the licence course, trailer jobs, lorry parks and a night in the cab.
use crate::agents::{Mind, Person, Role, Unit, overlap};
use crate::audio::{self, Snd};
use crate::cargo::{Firm, Load, body_paint};
use crate::cars::{self, SPECS};
use crate::config::{self, Act, Input, Settings};
use crate::game::{Game, Job, JobKind};
use crate::math::*;
use crate::people::Dress;
use crate::semi::{self, FIFTH, Freight, Tow};
use crate::skill::Skill;
use crate::ui::tr;
use crate::world::{AVENUE, CELL, HALF_W, Kind, World, Zone, ci};
use std::collections::BTreeMap;

/// The firm that sends trailers between cities.
pub const LONG: usize = 7;
/// What the driving school asks, and what it writes in the book of things done.
const FEE: i64 = 1500;
const PAID: &str = "rig_course";
pub const LICENCE: &str = "rig_licence";
pub const SCHOOL: [&str; 2] = ["Kılavuz Sürüş Kursu", "Kılavuz Driving School"];
/// Rows of the lorry park behind the buildings of a rest stop; the middle one stays free.
pub const BAYS: [f32; 3] = [44.4, 48.6, 52.8];
/// Hours slept in the cab, and the seconds they take on screen.
const HOURS: f32 = 7.0;
const NIGHT: f32 = 8.0;
/// Rigs in traffic at one time.
const RIGS: usize = 4;

/// The ground of a rest stop, seen from the road it lies on.
#[derive(Clone, Copy)]
pub struct Lot {
    mid: V2,
    t: V2,
    n: V2,
    /// How far the bays are moved, along and outwards, to lie on the asphalt of a crooked site.
    bays: V2,
}
impl Lot {
    pub fn of(w: &World, c: (i32, i32)) -> Option<Self> {
        Self::new(&w.corners(c), &w.sides(c))
    }
    /// None where the site is too shallow for rigs.
    pub fn new(corners: &[V2; 4], sides: &[u8; 4]) -> Option<Self> {
        let k = (0..4usize).find(|k| sides.at(*k) > 0)?;
        let (a, b) = (corners.at(k), corners.at((k + 1) % 4));
        let t = (b - a).norm();
        let mut l = Self { mid: a.lerp(b, 0.5), t, n: t.perp(), bays: V2::default() };
        // The widest place between the buildings and the far edge, moved as little as will do.
        let [first, _, last] = BAYS;
        let best = (0..=8).map(|i| -(i as f32) * 0.5).filter_map(|z| {
            let (f, r) = (l.across(corners, first - 2.1 + z)?, l.across(corners, last + 2.1 + z)?);
            let (lo, hi) = (f.x.max(r.x), f.y.min(r.y));
            (hi - lo > 21.0).then_some((v2((lo + hi) * 0.5, z), (hi - lo).min(26.0) + z * 0.2))
        });
        l.bays = best.max_by(|a, b| a.1.total_cmp(&b.1))?.0;
        Some(l)
    }
    /// From where to where the site reaches at a distance from the road.
    fn across(&self, corners: &[V2; 4], z: f32) -> Option<V2> {
        let own = corners.map(|p| v2((p - self.mid).dot(self.t), (p - self.mid).dot(self.n)));
        let mut hits = (0..4usize).filter_map(|k| {
            let (a, b) = (own.at(k), own.at((k + 1) % 4));
            ((a.y - z) * (b.y - z) < 0.0).then(|| lerp(a.x, b.x, (z - a.y) / (b.y - a.y)))
        });
        let (a, b) = (hits.next()?, hits.next()?);
        Some(v2(a.min(b), a.max(b)))
    }
    /// A point in the lorry park.
    pub fn bay(&self, x: f32, z: f32) -> V2 {
        self.place(x + self.bays.x, z + self.bays.y)
    }
    /// Along the road and away from it.
    pub fn place(&self, x: f32, z: f32) -> V2 {
        self.mid + self.t * x + self.n * z
    }
    pub fn yaw(&self) -> f32 {
        yaw_of(self.t.at(0.0))
    }
}
/// Every rest stop that has a lorry park.
fn lots(w: &World) -> Vec<(&'static str, Lot)> {
    w.places
        .iter()
        .filter(|p| p.kind == Kind::Stop)
        .filter_map(|p| {
            let cell = [(0, 0), (-1, 0), (0, -1), (-1, -1)].map(|(a, b)| (p.node.0 + a, p.node.1 + b)).into_iter().find(|c| w.zone.at(ci(c.0, c.1)) == Zone::Stop)?;
            Some((p.name, Lot::of(w, cell)?))
        })
        .collect()
}

/// What a driver does next at the front of a trailer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Chore {
    Hoses,
    Raise,
    Lower,
    Unhook,
    Release,
}
fn chore(t: &Tow) -> Option<Chore> {
    if t.by == 0 || (t.legs - f32::from(t.down)).abs() > 0.01 {
        return None;
    }
    Some(match (t.parting, t.down, t.hoses) {
        (false, _, false) => Chore::Hoses,
        (false, true, true) => Chore::Raise,
        (_, false, _) => Chore::Lower,
        (true, true, true) => Chore::Unhook,
        (true, true, false) => Chore::Release,
    })
}
/// Does the chore; pure, so that it can be checked on its own.
fn work(t: &mut Tow, c: Chore) {
    match c {
        Chore::Hoses => t.hoses = true,
        Chore::Raise => t.down = false,
        Chore::Lower => (t.down, t.parting) = (true, true),
        Chore::Unhook => t.hoses = false,
        Chore::Release => t.by = 0,
    }
}

/// The player's side of it, between one frame and the next.
#[derive(Default)]
pub struct Road {
    /// Whether the menu allows help in reverse.
    pub assist: bool,
    /// Share of a night in the cab gone by.
    pub nap: Option<f32>,
    /// Fastest since the last standstill, for the hiss of the brakes.
    rolled: f32,
    /// Metres reversed on the course, who teaches it, and what he has said so far.
    backed: f32,
    tutor: u32,
    said: u32,
}

impl Game {
    pub fn trailer_of(&self, rig: u32) -> Option<&Unit> {
        self.cars.iter().find(|u| rig != 0 && u.tow.as_ref().is_some_and(|t| t.by == rig))
    }
    fn trailer(&self, id: u32) -> Option<(&Unit, &Tow)> {
        self.cars.iter().find(|u| id != 0 && u.car.id == id).and_then(|u| Some((u, u.tow.as_deref()?)))
    }
    /// Puts a trailer on the ground, or behind the unit whose id is given.
    pub fn add_trailer(&mut self, kind: usize, (pos, yaw): (V2, f32), tow: Box<Tow>, seed: u32) -> u32 {
        let role = if tow.by != 0 { Role::Towed } else { Role::Loose };
        let i = self.add_car(kind, pos.at(0.0), yaw, role, seed);
        let world = self.world.clone();
        let (Some(u), Some(s)) = (self.cars.get_mut(i), SPECS.get(kind)) else { return 0 };
        if tow.by == 0 {
            tow.stand(&mut u.car, s, &|p| world.height(p));
        }
        u.tow = Some(tow);
        u.car.id
    }
    /// Gives a unit just put down a trailer that suits it.
    pub fn hitch(&mut self, i: usize, kind: usize, goods: Freight) -> u32 {
        let Some((id, pos, yaw, plate, livery, tint)) = self.cars.get(i).map(|u| (u.car.id, u.car.pos.xz(), u.car.yaw, u.car.plate, u.car.livery, u.car.tint)) else { return 0 };
        let Some(s) = SPECS.get(kind) else { return 0 };
        let t = self.add_trailer(kind, (semi::behind(pos, yaw, s), yaw), Tow::behind(id, goods), hash(plate));
        if let Some(u) = self.cars.iter_mut().find(|u| u.car.id == t && livery > 0) {
            (u.car.livery, u.car.tint) = (livery, tint);
        }
        t
    }
    /// A rig as they are met on the road, with the firm it drives for.
    pub fn dress_rig(&mut self, i: usize, seed: u32) {
        let h = hash(seed ^ 0x5E31);
        let kind = [cars::CURTAIN, cars::CURTAIN, cars::REEFER, cars::TANKER, cars::LOWBED].at(h as usize % 5);
        if let Some(u) = self.cars.get_mut(i).filter(|_| h >> 6 & 15 < 9) {
            let firm = [LONG, 3, LONG, 4].at((h >> 12) as usize % 4);
            (u.car.livery, u.car.tint) = (firm as u8 + 1, body_paint(firm));
        }
        self.hitch(i, kind, Freight::usual(kind, seed));
    }
    pub fn room_for_rig(&self) -> bool {
        self.cars.iter().filter(|u| u.role == Role::Traffic && u.car.kind == cars::RIG).count() < RIGS
    }
    /// Parks a rig or two behind a rest stop.
    pub fn park_rigs(&mut self, here: V2) {
        let bays: Vec<(V3, f32)> = self.streamer.around(here, 2).flat_map(|t| &t.berths).copied().collect();
        for (p, yaw) in bays {
            let key = ((p.x * 2.0) as i32, (p.z * 2.0) as i32);
            let h = hash2(key.0, key.1, self.day + 17);
            if (p.xz() - here).len() > 125.0 || h % 10 > 5 || self.bays.contains(&key) || self.taken.contains(&key) || self.keeps_clear(p.xz()) {
                continue;
            }
            self.bays.insert(key);
            let front = p.xz() + heading(yaw).xz() * 5.4;
            if self.cars.iter().any(|c| overlap(cars::RIG, front.at(p.y), yaw, &c.car) || (c.car.pos.xz() - p.xz()).len() < 9.0) {
                continue;
            }
            let i = self.add_car(cars::RIG, front.at(0.0), yaw, Role::Parked, h);
            if let Some(u) = self.cars.get_mut(i) {
                u.spot = Some(key);
            }
            self.dress_rig(i, h);
        }
    }
    /// Where a trailer has to be put down nobody else parks.
    pub fn keeps_clear(&self, p: V2) -> bool {
        self.job.as_ref().is_some_and(|j| matches!(j.kind, JobKind::Cargo(LONG) | JobKind::Course) && (j.target - p).len() < 22.0)
    }

    /// Moves every trailer after the vehicles have moved.
    pub fn run_trailers(&mut self, dt: f32) {
        let world = self.world.clone();
        let grip = 0.95 * (1.0 - self.weather.wet * 0.24);
        let mut pulls: Vec<(u32, [f32; 2])> = Vec::new();
        let mut knocks: Vec<(usize, f32, V3, V3)> = Vec::new();
        let ground = |p: V2| world.height(p);
        for i in 0..self.cars.len() {
            let Some((mut tow, kind)) = self.cars.get_mut(i).and_then(|u| Some((u.tow.take()?, u.car.kind))) else { continue };
            let front = self.cars.iter().position(|u| tow.by != 0 && u.car.id == tow.by);
            if front.is_none() && tow.by != 0 {
                (tow.by, tow.down, tow.hoses) = (0, true, false);
            }
            let Some(s) = SPECS.get(kind) else { continue };
            match front {
                Some(k) => {
                    if let (Ok([t, c]), Some(cs)) = (self.cars.get_disjoint_mut([i, k]), SPECS.get(cars::RIG)) {
                        let v = c.car.vel.len();
                        if !matches!(c.role, Role::Traffic | Role::Police) && v > 0.05 {
                            knocks.extend(t.car.collide(s, &self.streamer).map(|(v, at, n)| (i, v, at, n)));
                        }
                        tow.trail(&mut t.car, s, &mut c.car, cs, &ground, grip, dt);
                        t.role = Role::Towed;
                        t.car.mud = t.car.mud.max(c.car.mud * 0.8);
                        pulls.push((tow.by, tow.pull(s)));
                        let hit = std::mem::take(&mut tow.knock);
                        if hit > 0.4 {
                            knocks.push((k, hit * 1.5, t.car.pos + UP * 1.4, c.car.forward()));
                        }
                    }
                }
                None => {
                    if let Some(u) = self.cars.get_mut(i) {
                        if u.role == Role::Towed {
                            u.role = Role::Loose;
                        }
                        if u.car.vel.len2() > 1e-4 || u.car.spin.abs() > 1e-3 || tow.legs < 1.0 {
                            tow.rest(&mut u.car, s, &ground, dt);
                        }
                    }
                }
            }
            if let Some(u) = self.cars.get_mut(i) {
                // It can be scratched and dented but never burns.
                u.car.health = u.car.health.max(20.0);
                u.tow = Some(tow);
            }
        }
        for u in self.cars.iter_mut().filter(|u| u.car.kind == cars::RIG) {
            u.car.tow = pulls.iter().find(|p| p.0 == u.car.id).map_or([0.0; 2], |p| p.1);
        }
        for (i, v, at, n) in knocks {
            self.impact(i, v, at, n);
        }
        self.back_under();
        self.hiss();
    }
    /// The player's unit slides under a trailer until its pin drops into the fifth wheel.
    fn back_under(&mut self) {
        let Some(r) = self.riding_car().filter(|u| u.car.kind == cars::RIG).map(|u| u.car.id) else { return };
        if self.trailer_of(r).is_some() {
            return;
        }
        let mut done = false;
        let Some(k) = self.cars.iter().position(|u| u.car.id == r) else { return };
        for i in 0..self.cars.len() {
            let Ok([t, c]) = self.cars.get_disjoint_mut([i, k]) else { continue };
            let (Some(s), Some(tow)) = (SPECS.get(t.car.kind), &mut t.tow) else { continue };
            if tow.by != 0 {
                continue;
            }
            let (pin, _) = semi::offset(&c.car, &t.car, s);
            let under = semi::slips_under(&c.car, &t.car, s);
            tow.parting &= under && pin.z < FIFTH.z + 1.8;
            if !under || tow.parting {
                continue;
            }
            if pin.x.abs() < 0.32 && (pin.z - FIFTH.z).abs() < 0.25 {
                (tow.by, t.role, t.touched) = (r, Role::Towed, true);
                c.car.vel = V3::default();
                done = true;
            } else if pin.z < FIFTH.z - 0.2 {
                // Off to one side: the nose of the trailer rides up on the frame.
                c.car.pos += c.car.forward() * (FIFTH.z - 0.2 - pin.z);
                c.car.vel -= c.car.forward() * c.car.speed().min(0.0);
            }
        }
        if done {
            let at = self.me.pos;
            audio::play(Snd::Clunk, at, 1.0);
            self.shake = self.shake.max(0.25);
            self.note(tr("Kilit tuttu. İnip hortumları bağla, ayakları kaldır.", "Locked. Get out, connect the hoses and wind up the legs."));
        }
    }
    /// Air let out of the brakes at every stop.
    fn hiss(&mut self) {
        let Some((v, at)) = self.riding_car().filter(|u| u.car.kind == cars::RIG).map(|u| (u.car.vel.len(), u.car.pos)) else {
            self.road.rolled = 0.0;
            return;
        };
        self.road.rolled = self.road.rolled.max(v);
        if v < 0.2 && self.road.rolled > 2.5 {
            self.road.rolled = 0.0;
            audio::play(Snd::Hiss, at + UP * 0.5, 0.7);
        }
    }
    /// On foot between a unit and its trailer; `hit` does the next chore, `turn` changes direction.
    pub fn at_hitch(&mut self, key: &str, other: &str, [hit, turn]: [bool; 2]) -> bool {
        let me = self.me.pos;
        let near = |u: &&mut Unit| {
            let Some(s) = SPECS.get(u.car.kind).filter(|_| u.tow.is_some()) else { return false };
            let p = u.car.xf().inv_point(me);
            u.car.vel.len2() < 0.05 && p.x.abs() < s.w * 0.5 + 1.3 && (-s.l * 0.5 - 1.4..-s.l * 0.5 + 4.8).contains(&p.z)
        };
        let Some(u) = self.cars.iter_mut().find(near) else { return false };
        let at = u.car.pos;
        let Some(t) = &mut u.tow else { return false };
        if t.by == 0 {
            return false;
        }
        let Some(c) = chore(t) else {
            self.prompt = Some(tr("Ayaklar çalışıyor...", "The legs are moving...").into());
            return true;
        };
        if turn && c != Chore::Raise && t.down {
            t.parting = !t.parting;
        }
        let back = if t.parting { tr("Vazgeç, yeniden bağla", "Couple up after all") } else { tr("Dorseyi ayır", "Drop the trailer") };
        let c = chore(t).unwrap_or(c);
        if hit {
            work(t, c);
            u.touched = true;
        }
        let what = match c {
            Chore::Hoses => tr("Hortumları bağla", "Connect the hoses"),
            Chore::Raise => tr("Ayakları kaldır", "Wind up the legs"),
            Chore::Lower => tr("Ayakları indir", "Wind down the legs"),
            Chore::Unhook => tr("Hortumları sök", "Disconnect the hoses"),
            Chore::Release => tr("Kilidi aç", "Release the lock"),
        };
        let both = c != Chore::Lower;
        self.prompt = Some(if both { format!("{key}  {what}     {other}  {back}") } else { format!("{key}  {what}") });
        if hit {
            match c {
                Chore::Hoses => audio::play(Snd::Click, me, 0.9),
                Chore::Unhook => audio::play(Snd::Hiss, me, 0.8),
                Chore::Raise | Chore::Lower => audio::play(Snd::Chain, me, 0.9),
                Chore::Release => audio::play(Snd::Clunk, at, 0.8),
            }
            if c == Chore::Release {
                self.note(tr("Dorse ayaklarının üstünde. Çekiciyi öne al.", "The trailer stands on its legs. Pull the unit forward."));
            }
        }
        true
    }

    /// The nearest wide street with room for a rig at its kerb.
    fn wide_kerb(&self, p: V2, reach: i32) -> Option<(V2, f32)> {
        let (i, j) = World::cell_of(p);
        let fits = |e: &crate::world::Edge| {
            let (Some(a), Some(b)) = (e.pts.first(), e.pts.last()) else { return None };
            let long: f32 = e.pts.windows(2).map(|w| (w.at(1) - w.at(0)).len()).sum();
            let straight = (*b - *a).len();
            (e.class == AVENUE && straight > CELL * 0.85 && straight > long * 0.997).then(|| (a.lerp(*b, 0.5), (*b - *a).norm()))
        };
        let (mid, d) = self.world.edges_in(i - reach, j - reach, i + reach, j + reach).iter().filter_map(fits).min_by(|a, b| (a.0 - p).len2().total_cmp(&(b.0 - p).len2()))?;
        let d = if (p - mid).dot(d.perp()) >= 0.0 { d } else { d * -1.0 };
        Some((mid + d.perp() * (HALF_W.at(AVENUE as usize) - 1.4), yaw_of(d.at(0.0))))
    }
    /// Which way a trailer put down here should look.
    fn bay_at(&self, p: V2) -> (V2, f32) {
        let own = lots(&self.world).into_iter().map(|l| l.1).find(|l| (l.bay(0.0, BAYS[1]) - p).len() < 3.0);
        own.map(|l| (p, l.yaw())).or_else(|| self.wide_kerb(p, 1)).unwrap_or_else(|| self.kerb(p))
    }
    /// Where the next trailer is waiting.
    pub fn trailer_yard(&self) -> Option<(V2, String)> {
        let me = self.me.pos.xz();
        let depot = self.nearest_by(&|b| b.usage == crate::city::Use::Hall).and_then(|b| self.wide_kerb(b.door_pos().xz(), 12)).map(|k| (k.0, self.world.district(k.0).to_string()));
        let park = lots(&self.world).into_iter().map(|(name, l)| (l.bay(0.0, BAYS[1]), name.to_string()));
        park.chain(depot).min_by(|a, b| (a.0 - me).len2().total_cmp(&(b.0 - me).len2()))
    }
    fn far_yard(&mut self, [near, far]: [f32; 2]) -> Option<(V2, String)> {
        let here = self.me.pos.xz();
        let ok = |p: V2| (near..far).contains(&(p - here).len());
        if self.rng.chance(0.25) {
            let list: Vec<_> = lots(&self.world).into_iter().map(|(name, l)| (l.bay(0.0, BAYS[1]), name.to_string())).filter(|x| ok(x.0)).collect();
            if let Some(x) = list.get(self.rng.below(list.len().max(1))) {
                return Some(x.clone());
            }
        }
        for k in 0..900 {
            let a = self.rng.range(0.0, TAU);
            let p = here + v2(a.cos(), a.sin()) * self.rng.range(near, far);
            let (i, j) = World::cell_of(p);
            let zone = self.world.zone.at(ci(i, j));
            if !zone.paved() || k < 600 && !matches!(zone, Zone::Industry | Zone::Port) {
                continue;
            }
            if let Some((q, _)) = self.wide_kerb(p, 2).filter(|q| ok(q.0)) {
                return Some((q, self.world.district(q).to_string()));
            }
        }
        None
    }

    /// A trailer job, from the yard it waits in to the one it is left in.
    pub fn run_long(&mut self, (firm, f): (usize, &Firm), dt: f32) {
        let here = self.me.pos.xz();
        let Some(j) = &self.job else { return };
        let (stage, target, id) = (j.stage, j.target, j.load.car);
        if stage == 0 && id == 0 {
            if (target - here).len() < 95.0 && self.room.is_none() {
                self.open_trailer(firm, target);
            }
            return;
        }
        let Some((ready, loose, at, health, still)) = self.trailer(id).map(|(u, t)| (t.ready(), t.by == 0 && t.legs > 0.95, u.car.pos.xz(), u.car.health, u.car.vel.len() < 0.2)) else {
            self.note(tr("Dorse kayboldu, iş iptal.", "The trailer is gone and the job with it."));
            self.fail(["", ""]);
            return;
        };
        let Some(j) = &mut self.job else { return };
        j.load.goods = (j.load.goods - (j.load.health - health).max(0.0) * 0.012 * f.frail).clamp(0.05, 1.0);
        j.load.health = health;
        if stage == 0 {
            if ready {
                let Some((to, address)) = self.far_yard(f.reach) else {
                    self.fail(["", ""]);
                    return;
                };
                let d = (to - here).len();
                if let Some(j) = &mut self.job {
                    (j.stage, j.target, j.load.address, j.load.leg) = (1, to, address, d);
                    // Time enough for the speed limit, a wrong turn and a glass of tea.
                    j.timer = 300.0 + d * 1.35 / 8.0;
                }
                self.reroute();
                self.note(tr("Dorse hazır. Yola çıkabilirsin.", "The trailer is ready. You can set off."));
            }
            return;
        }
        if self.road.nap.is_none() {
            j.timer -= dt;
        }
        if loose && still && (at - target).len() < 15.0 {
            self.drop_off(firm, f);
        }
    }
    /// Leaves a laden trailer in the yard, with a unit in front of it unless Selim brings his own.
    fn open_trailer(&mut self, firm: usize, target: V2) {
        let (p, yaw) = self.bay_at(target);
        let f = heading(yaw).xz();
        let seed = self.rng.u32();
        let kind = cars::CURTAIN + seed as usize % 4;
        let own = self.cars.iter().any(|u| u.car.kind == cars::RIG && u.car.id == self.last_car && !u.car.dead() && u.touched);
        self.clear_yard(p);
        let tint = body_paint(firm);
        let id = self.add_trailer(kind, (p - f * 6.0, yaw), Tow::standing(Freight::usual(kind, seed)), seed);
        if let Some(u) = self.cars.iter_mut().find(|u| u.car.id == id) {
            (u.car.livery, u.car.tint, u.touched) = (firm as u8 + 1, tint, true);
        }
        let lent = if own { 0 } else { self.lend_rig(p + f * 9.0, yaw, firm) };
        if let Some(j) = &mut self.job {
            (j.load.car, j.load.lent, j.load.health) = (id, lent, 100.0);
        }
        let [t, e] = Freight::usual(kind, seed).name();
        let text =
            if own { tr("Dorsen hazır, geri yanaş.", "Your trailer is waiting, back up to it.") } else { tr("Çekici ve dorse seni bekliyor.", "The unit and the trailer are waiting for you.") };
        self.note(format!("{text} {}: {}", tr("Yük", "Load"), tr(t, e).to_lowercase()));
    }
    fn clear_yard(&mut self, p: V2) {
        self.cars.retain(|c| c.role != Role::Parked && c.role != Role::Towed || c.touched || (c.car.pos.xz() - p).len() > 19.0);
        let ids: Vec<u32> = self.cars.iter().map(|c| c.car.id).collect();
        self.cars.retain(|c| c.role != Role::Towed || c.tow.as_ref().is_some_and(|t| ids.contains(&t.by)));
    }
    fn lend_rig(&mut self, p: V2, yaw: f32, firm: usize) -> u32 {
        let i = self.add_car(cars::RIG, p.at(0.0), yaw, Role::Loose, self.day);
        let Some(u) = self.cars.get_mut(i) else { return 0 };
        u.touched = true;
        (u.car.livery, u.car.tint) = (firm as u8 + 1, body_paint(firm));
        u.car.id
    }
    /// What there is to do now, for the top of the screen.
    pub fn long_goal(&self) -> String {
        let Some(j) = &self.job else { return String::new() };
        let hooked = self.trailer(j.load.car).map(|(u, t)| (t.by, t.ready(), t.hoses, (u.car.pos.xz() - j.target).len() < 15.0));
        let what = match (j.stage, hooked) {
            (_, None) => return format!("{} · {}", tr("Dorse yeri", "Trailer yard"), j.load.address),
            (0, Some((0, ..))) if self.riding.is_none() && j.load.lent > 0 => tr("Çekiciye bin", "Get in the unit"),
            (0, Some((0, ..))) => tr("Dorsenin altına geri yanaş", "Back up under the trailer"),
            (0, Some((_, _, false, _))) => tr("İn, hortumları bağla", "Get out and connect the hoses"),
            (0, _) => tr("Ayakları kaldır", "Wind up the legs"),
            (_, Some((0, ..))) => tr("Dorse yolda kaldı, geri dön", "The trailer is behind, go back for it"),
            (_, Some((.., true))) => tr("Dur, in ve dorseyi ayır", "Stop, get out and drop the trailer"),
            _ => return format!("{}: {}", tr("Dorseyi bırak", "Drop the trailer at"), j.load.address),
        };
        what.into()
    }

    /// Puts Selim's name down for the course; the answer is the school's.
    pub fn enrol(&mut self) -> [&'static str; 2] {
        if self.done.contains(LICENCE) {
            return ["Belgenizi verdik. Yolunuz açık olsun.", "You have your licence already. Safe travels."];
        }
        if self.job.is_some() || self.script.is_some() || self.wanted > 0 {
            return ["Şu an müsait değilsiniz. Sonra arayın.", "You're busy just now. Call us later."];
        }
        let paid = self.done.contains(PAID);
        if !paid && self.me.money < FEE {
            return ["Kurs ücreti 1500 lira. Hazır olunca arayın.", "The course is 1500 lira. Call when you have it."];
        }
        let me = self.me.pos.xz();
        let Some((name, l)) = lots(&self.world).into_iter().min_by(|a, b| (a.1.mid - me).len2().total_cmp(&(b.1.mid - me).len2())) else {
            return ["Bu ay kurs açmadık.", "We have no course this month."];
        };
        if !paid {
            self.me.money -= FEE;
            self.cell.why = Some(SCHOOL.map(String::from));
            self.done.insert(PAID.into());
        }
        (self.road.backed, self.road.said) = (0.0, 0);
        let load = Load { address: name.into(), goods: 1.0, ..Load::default() };
        self.job = Some(Job { kind: JobKind::Course, stage: 0, target: l.bay(0.0, BAYS[1]), timer: 0.0, reward: 0, fare: 0, load });
        self.reroute();
        ["Kaydınız tamam. En yakın tır parkında bekliyoruz.", "You're enrolled. We'll be at the nearest lorry park."]
    }
    /// Couple up, drive a round, back into the bay, uncouple.
    pub fn run_course(&mut self, dt: f32) {
        let here = self.me.pos.xz();
        let Some((stage, target, id, lent)) = self.job.as_ref().map(|j| (j.stage, j.target, j.load.car, j.load.lent)) else { return };
        if stage == 0 {
            if (target - here).len() < 95.0 {
                let (p, yaw) = self.bay_at(target);
                let f = heading(yaw).xz();
                self.clear_yard(p);
                let car = self.add_trailer(cars::CURTAIN, (p - f * 3.0, yaw), Tow::standing(Freight::None), 5);
                let lent = self.lend_rig(p + f * 11.5, yaw, LONG);
                if let Some(u) = self.cars.iter_mut().find(|u| u.car.id == car) {
                    (u.car.tint, u.touched) = (body_paint(LONG), true);
                }
                let q = p + f * 9.0 + f.perp() * 5.2;
                self.road.tutor = self.next_id();
                let mut t = Person::new(self.road.tutor, Dress::Courier, crate::courier::hand(40, LONG), q.at(self.world.ground(q).0), self.bodies.len());
                (t.mind, t.yaw, t.ground) = (Mind::Loader, yaw - PI * 0.5, t.pos.y);
                self.people.push(t);
                if let Some(j) = &mut self.job {
                    (j.stage, j.load.car, j.load.lent) = (1, car, lent);
                }
            }
            return;
        }
        let rig = self.cars.iter().find(|u| u.car.id == lent && !u.car.dead()).map(|u| (u.car.speed(), u.car.pos.xz()));
        let trailer = self.trailer(id).map(|(u, t)| (t.by, t.ready(), t.legs, u.car.pos.xz(), u.car.yaw));
        let (Some((v, at)), Some((by, ready, legs, pos, yaw))) = (rig, trailer) else {
            self.note(tr("Kurs aracı gitti. Yeniden arayabilirsin.", "The school's rig is gone. You can call again."));
            self.close_course();
            self.fail(["", ""]);
            return;
        };
        self.advise(stage);
        let next = match stage {
            1 if ready => {
                // A place down the road and back.
                let far = crate::agents::road_node(&self.world, target);
                let mut turn = (far, target);
                for _ in 0..12 {
                    let from = self.world.node(turn.0);
                    let step =
                        self.world.neighbours(turn.0).filter(|n| n.3 >= AVENUE).map(|n| n.0).max_by(|a, b| (self.world.node(*a) - target).len().total_cmp(&(self.world.node(*b) - target).len()));
                    turn = (step.unwrap_or(turn.0), from);
                    if (self.world.node(turn.0) - target).len() > 420.0 {
                        break;
                    }
                }
                Some(self.world.node(turn.0))
            }
            2 if (at - target).len() < 26.0 => {
                let own = lots(&self.world).into_iter().map(|l| l.1.bay(0.0, BAYS[1])).min_by(|a, b| (*a - at).len2().total_cmp(&(*b - at).len2()));
                self.road.backed = 0.0;
                Some(own.unwrap_or(target))
            }
            3 => {
                let (p, want) = self.bay_at(target);
                if (at - p).len() < 45.0 {
                    self.road.backed += (-v).max(0.0) * dt;
                }
                let d = pos - p;
                let f = heading(want).xz();
                let inside = d.cross(f).abs() < 1.3 && d.dot(f).abs() < 6.0 && wrap_angle(yaw - want).cos().abs() > 0.985;
                (inside && v.abs() < 0.1 && self.road.backed > 6.0).then_some(target)
            }
            4 if by == 0 && legs > 0.95 => {
                self.done.insert(LICENCE.into());
                self.learn(Skill::Heavy, 100.0);
                self.banner = Some((["Ağır vasıta belgesi".into(), "Heavy goods licence".into()], 5.0));
                audio::ui(Snd::Cash);
                self.receive(
                    SCHOOL.map(String::from),
                    ["Tebrikler, belgeniz hazır. Uzunyol Lojistik sürücü arıyor.".into(), "Congratulations, your licence is ready. Uzunyol Lojistik is hiring drivers.".into()],
                    None,
                );
                self.job = None;
                self.reroute();
                return;
            }
            _ => None,
        };
        if let (Some(t), Some(j)) = (next, &mut self.job) {
            (j.stage, j.target) = (stage + 1, t);
            self.reroute();
        }
    }
    /// The teacher's word at the start of every part.
    fn advise(&mut self, stage: u32) {
        if self.road.said >= stage {
            return;
        }
        self.road.said = stage;
        let text = match stage {
            1 => tr("Eğitmen: Çekiciye bin, aynadan bak, dorsenin altına yavaşça geri gir.", "Instructor: Get in, watch the mirrors and ease back under the trailer."),
            2 => tr("Eğitmen: Bir tur atalım. Virajı geniş al, dorse içeriden döner.", "Instructor: Let's go round once. Take bends wide, the trailer cuts in."),
            3 => tr("Eğitmen: Perona geri geri yanaş. Dorse sağa gitsin istiyorsan direksiyonu sola kır.", "Instructor: Back into the bay. To send the trailer right, steer left."),
            _ => tr("Eğitmen: Güzel. İn, ayakları indir, hortumları sök, kilidi aç.", "Instructor: Good. Get out, legs down, hoses off, release the lock."),
        };
        self.note(text);
    }
    /// The teacher goes home once nobody is taking the course.
    pub fn close_course(&mut self) {
        let id = std::mem::take(&mut self.road.tutor);
        self.people.retain(|p| id == 0 || p.id != id);
    }
    pub fn course_goal(&self) -> String {
        let Some(j) = &self.job else { return String::new() };
        match j.stage {
            0 => format!("{} · {}", tr("Sürüş kursu", "Driving course"), j.load.address),
            1 => self.long_goal_first(),
            2 => tr("Yol turunu tamamla", "Drive the round").into(),
            3 => tr("Boş perona geri geri yanaş", "Back into the free bay").into(),
            _ => tr("Dorseyi ayır", "Drop the trailer").into(),
        }
    }
    fn long_goal_first(&self) -> String {
        let hooked = self.job.as_ref().and_then(|j| self.trailer(j.load.car)).map_or((0, false), |(_, t)| (t.by, t.hoses));
        match hooked {
            (0, _) => tr("Çekiciyle dorsenin altına geri yanaş", "Back the unit under the trailer"),
            (_, false) => tr("İn, hortumları bağla", "Get out and connect the hoses"),
            _ => tr("Ayakları kaldır", "Wind up the legs"),
        }
        .into()
    }
    /// Teacher and night in the cab, whatever else goes on.
    pub fn run_road(&mut self, set: &Settings, dt: f32) {
        self.road.assist = set.assist;
        if self.road.tutor != 0 && !self.job.as_ref().is_some_and(|j| j.kind == JobKind::Course) {
            let far = self.people.iter().find(|p| p.id == self.road.tutor).is_none_or(|p| (p.pos - self.me.pos).len() > 60.0);
            if far {
                self.close_course();
            }
        }
        let Some(t) = &mut self.road.nap else { return };
        let step = (dt / NIGHT).min(1.0 - *t);
        *t += step;
        let over = *t >= 0.9999;
        self.doze(step * HOURS, 1.0);
        if over {
            self.road.nap = None;
            self.sleep.rested();
            self.save_now = true;
            self.note(tr("Kabinde dinlendin. Oyun kaydedildi.", "Rested in the cab. Game saved."));
        }
    }
    /// Lies down behind the seats of a standing rig.
    pub fn bunk(&mut self, input: &Input, set: &Settings) {
        let Some((v, kind)) = self.riding_car().map(|u| (u.car.vel.len(), u.car.kind)) else { return };
        if kind != cars::RIG || v > 0.2 || self.wanted > 0 || self.script.is_some() {
            return;
        }
        if self.sleep.awake > 8.0 || !(6.0..21.0).contains(&self.hour) {
            self.prompt = Some(format!("{}  {}", config::key_name(set.key(Act::Use)), tr("Kabinde uyu", "Sleep in the cab")));
            if input.pressed(set, Act::Use) {
                self.road.nap = Some(0.0);
                audio::play(Snd::StepSoft, self.me.pos, 0.6);
            }
        }
    }
    /// How loud the cooling unit of the nearest reefer is.
    pub fn chill(&self) -> f32 {
        self.cars.iter().filter(|u| u.tow.as_ref().is_some_and(|t| t.goods == Freight::Food)).map(|u| 1.0 / (1.0 + (u.car.pos + u.car.forward() * 6.5 - self.cam.t).len2() * 0.012)).fold(0.0, f32::max)
    }

    /// Trailers that belong to Selim's unit or to the job in hand.
    pub fn save_tows(&self, m: &mut BTreeMap<String, String>) {
        let job = self.job.as_ref().filter(|j| j.kind == JobKind::Cargo(LONG)).map_or((0, 0), |j| (j.load.car, j.load.lent));
        let rows = self.cars.iter().filter_map(|u| {
            let t = u.tow.as_ref()?;
            let by = if t.by == 0 { 0 } else { 1 + u32::from(t.by != self.last_car) };
            let ours = u.car.id == job.0 || t.by != 0 && (t.by == self.last_car || t.by == job.1);
            ours.then(|| format!("{} {by} {} {}", u8::from(u.car.id == job.0), t.words(), u.row()))
        });
        m.insert("tows".into(), rows.collect::<Vec<_>>().join("|"));
    }
    pub fn load_tows(&mut self, m: &BTreeMap<String, String>) {
        for row in m.get("tows").into_iter().flat_map(|v| v.split('|')) {
            let v: Vec<f32> = row.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            let lent = self.job.as_ref().map_or(0, |j| j.load.lent);
            let by = [0, self.last_car, lent].at(v.at(1) as usize % 3);
            let (Some(head), Some(rest)) = (v.get(2..6), v.get(6..)) else { continue };
            if !semi::is_trailer(rest.at(0) as usize) {
                continue;
            }
            let Some(id) = self.add_row(rest) else { continue };
            let tow = Tow::read(head, by);
            let world = self.world.clone();
            if let Some(u) = self.cars.iter_mut().find(|u| u.car.id == id) {
                if let Some(s) = SPECS.get(u.car.kind).filter(|_| tow.by == 0) {
                    tow.stand(&mut u.car, s, &|p| world.height(p));
                }
                u.role = if tow.by == 0 { Role::Loose } else { Role::Towed };
                let health = u.car.health;
                u.tow = Some(tow);
                if v.at(0) > 0.5
                    && let Some(j) = &mut self.job
                {
                    (j.load.car, j.load.health) = (id, health);
                }
            }
        }
        // Without its trailer the job makes no sense.
        if self.job.as_ref().is_some_and(|j| j.kind == JobKind::Cargo(LONG) && j.stage > 0 && j.load.car == 0) {
            self.job = None;
        }
    }

    #[cfg(feature = "probe")]
    pub fn probe_semi(&mut self, what: &str, k: usize) {
        let here = self.me.pos.xz();
        match what {
            "rig" | "stand" => {
                let (p, yaw) = self.wide_kerb(here, 8).unwrap_or_else(|| self.kerb(here));
                self.cars.retain(|c| (c.car.pos.xz() - p).len() > 24.0);
                let kind = cars::CURTAIN + k % 4;
                let f = heading(yaw).xz();
                let i = self.add_car(cars::RIG, (p + f * 9.0).at(0.0), yaw, Role::Loose, k as u32 + 3);
                let goods = Freight::usual(kind, (k / 4) as u32);
                if let Some(u) = self.cars.get_mut(i) {
                    u.touched = true;
                    (u.car.livery, u.car.tint) = (LONG as u8 + 1, body_paint(LONG));
                    self.last_car = u.car.id;
                }
                let id = if what == "rig" { self.hitch(i, kind, goods) } else { self.add_trailer(kind, (p - f * 6.0, yaw), Tow::standing(goods), 9) };
                if let Some(u) = self.cars.iter_mut().find(|u| u.car.id == id) {
                    (u.car.livery, u.touched) = (LONG as u8 + 1, true);
                }
                self.me.pos = (p + f.perp() * 6.0).at(self.world.ground(p).0);
                self.focus = self.me.pos;
            }
            "drive" => self.board(self.last_car),
            "hitch" => {
                // Beside the front of the trailer behind the last unit.
                self.riding = None;
                let xf = self.cars.iter().find(|u| u.car.id == self.last_car).map(|u| u.car.xf());
                if let Some(x) = xf {
                    self.me.pos = x.point(v3(-2.0, 0.0, 0.2));
                    self.me.look = v2(yaw_of(x.dir(v3(1.0, 0.0, 0.25))), -0.12);
                }
            }
            "course" => {
                self.me.money += FEE;
                println!("  {}", self.enrol().at(0));
            }
            "licence" => _ = self.done.insert(LICENCE.into()),
            "job" => {
                for r in &mut self.cell.firms {
                    r.done += 2;
                }
                println!("  {}", self.sign_on(LONG).at(0));
            }
            "lot" => {
                if let Some((name, l)) = lots(&self.world).get(k) {
                    println!("  {name}");
                    let p = l.place(-20.0, 40.0);
                    self.me.pos = p.at(self.world.ground(p).0);
                    self.me.look = v2(yaw_of(l.t.at(0.0)), -0.2);
                    self.focus = self.me.pos;
                }
            }
            "go" => {
                // The whole rig to where the job wants it, or Selim alone when there is none yet.
                let Some(t) = self.job.as_ref().map(|j| j.target) else { return println!("  no job") };
                let (p, yaw) = self.bay_at(t);
                let q = p + heading(yaw).xz() * 5.4;
                let h = self.world.height(q);
                if let Some(id) = self.riding
                    && let Some(u) = self.cars.iter_mut().find(|u| u.car.id == id)
                {
                    (u.car.pos, u.car.yaw, u.car.vel, u.car.spin) = (q.at(h), yaw, V3::default(), 0.0);
                    if let Some((s, t)) = self.cars.iter_mut().find(|u| u.tow.as_ref().is_some_and(|t| t.by == id)).and_then(|t| Some((SPECS.get(t.car.kind)?, t))) {
                        (t.car.pos, t.car.yaw) = (semi::behind(q, yaw, s).at(h), yaw);
                        if let Some(w) = &mut t.tow {
                            w.moved();
                        }
                    }
                }
                self.me.pos = q.at(h);
                self.focus = self.me.pos;
            }
            "lend" => self.last_car = self.job.as_ref().map_or(0, |j| j.load.lent),
            "nap" => self.sleep.awake = 16.0,
            "traffic" => {
                // Hands the last rig to a driver, on the avenue that starts here.
                let from = crate::agents::road_node(&self.world, here);
                let w = self.world.clone();
                let next = w.neighbours(from).filter(|n| n.3 >= AVENUE).map(|n| n.0).nth(k);
                let way = next.and_then(|n| crate::agents::track(&w, from, n, |c| crate::world::LANE.at(c as usize), 6.0));
                let id = self.last_car;
                self.last_car = 0;
                let (Some((path, class)), Some(to)) = (way, next) else { return println!("  no way") };
                let Some(u) = self.cars.iter_mut().find(|u| u.car.id == id) else { return };
                let yaw = yaw_of((path.at(1) - path.at(0)).at(0.0));
                (u.role, u.from, u.to, u.limit) = (Role::Traffic, from, to, crate::agents::pace_of(cars::RIG, class));
                (u.car.pos, u.car.yaw) = (path.at(0).at(w.height(path.at(0))), yaw);
                u.rider = Some(crate::agents::Rider { dress: Dress::Civil, seed: 7 });
                u.path = path.iter().skip(1).copied().collect();
                if let Some((s, t)) = self.cars.iter_mut().find(|u| u.tow.as_ref().is_some_and(|t| t.by == id)).and_then(|t| Some((SPECS.get(t.car.kind)?, t))) {
                    (t.car.pos, t.car.yaw) = (semi::behind(path.at(0), yaw, s).at(w.height(path.at(0))), yaw);
                    if let Some(w) = &mut t.tow {
                        w.moved();
                    }
                }
                self.road.said = id;
            }
            "watch" => {
                let Some(p) = self.cars.iter().find(|u| u.car.id == self.road.said).map(|u| (u.car.pos, u.car.speed(), u.car.yaw, u.stuck, u.path.len())) else { return println!("  gone") };
                println!("  {:.0} {:.0} v {:.1} yaw {:.2} stuck {:.1} path {} trailer {:.2}", p.0.x, p.0.z, p.1, p.2, p.3, p.4, self.trailer_of(self.road.said).map_or(0.0, |t| t.car.yaw));
                self.me.pos = p.0 + v3(-9.0, 0.0, 6.0);
                self.focus = self.me.pos;
            }
            _ => {
                for u in self.cars.iter().filter(|u| u.car.kind == cars::RIG || u.tow.is_some()).take(9) {
                    let t = u.tow.as_ref().map(|t| (t.by, t.hoses, t.down, t.legs, t.goods));
                    println!("  {} kind {} {:?} at {:.0} {:.0} v {:.1} yaw {:.2} hp {:.0} {t:?}", u.car.id, u.car.kind, u.role, u.car.pos.x, u.car.pos.z, u.car.speed(), u.car.yaw, u.car.health);
                }
                if let Some(j) = &self.job {
                    println!("  job {:?} stage {} timer {:.0} to {:.0} m backed {:.1}: {}", j.kind, j.stage, j.timer, (j.target - here).len(), self.road.backed, self.job_goal());
                }
                for t in self.streamer.around(here, 2) {
                    for (p, yaw) in &t.berths {
                        let key = ((p.x * 2.0) as i32, (p.z * 2.0) as i32);
                        println!("  bay {:.0} {:.0} yaw {yaw:.2} lot {} used {}", p.x, p.z, hash2(key.0, key.1, self.day + 17) % 10, self.bays.contains(&key));
                    }
                }
                println!("  money {} hour {:.1} awake {:.1} licence {} deliveries {}", self.me.money, self.hour, self.sleep.awake, self.done.contains(LICENCE), self.deliveries());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupling_and_parting_run_through_every_chore_in_order() {
        let mut t = *Tow::standing(Freight::Pallets);
        assert_eq!(chore(&t), None);
        t.by = 5;
        let mut seen = Vec::new();
        for _ in 0..5 {
            let Some(c) = chore(&t) else { break };
            seen.push(c);
            work(&mut t, c);
            t.legs = f32::from(t.down);
            if seen.len() == 2 {
                assert!(t.ready());
            }
        }
        assert_eq!(seen, [Chore::Hoses, Chore::Raise, Chore::Lower, Chore::Unhook, Chore::Release]);
        assert_eq!(t.by, 0);
    }
    #[test]
    fn lorry_parks_are_level_and_plenty() {
        let w = World::generate();
        let l = lots(&w);
        assert!(l.len() > 4, "{}", l.len());
        for (name, l) in l {
            for z in BAYS {
                let (a, b) = (w.height(l.bay(-9.0, z)), w.height(l.bay(9.0, z)));
                assert!((a - b).abs() < 1.6, "{name} slopes {a} {b}");
            }
        }
    }
}
