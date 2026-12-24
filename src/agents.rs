//! Traffic, pedestrians, police and hostile characters.
use crate::audio::{self, Snd};
use crate::cars::{self, SPECS};
use crate::face;
use crate::game::{Game, Mark};
use crate::lorry::{Bed, Form};
use crate::math::*;
use crate::patrol::Sin;
use crate::people::{Anim, Dress, Hold, body_for, palette};
use crate::phys::{Car, Controls, SEA, ray, slide, tread};
use crate::weapons;
use crate::world::{self, ALLEY, AVENUE, COUNTRY, HALF_W, LANE, STREET, WALK_W, World, Zone, ci};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Role {
    #[default]
    Parked,
    Traffic,
    Police,
    Player,
    Script,
    Loose,
    /// A tractor at work in a field.
    Field,
    /// A trailer hanging on a tractor unit.
    Towed,
}
#[derive(Clone, Copy, Default)]
pub struct Rider {
    pub dress: Dress,
    pub seed: u32,
}
/// Whether a car put down here would stand in another one, with a little room to open a door.
pub fn overlap(kind: usize, pos: V3, yaw: f32, other: &Car) -> bool {
    let (Some(a), Some(b)) = (SPECS.get(kind), SPECS.get(other.kind)) else { return false };
    let d = (other.pos - pos).xz();
    let own = [heading(yaw).xz(), heading(yaw).xz().perp()];
    let its = [other.forward().xz(), other.forward().xz().perp()];
    let half = |[f, r]: [V2; 2], (l, w): (f32, f32), n: V2| (f.dot(n) * l * 0.5).abs() + (r.dot(n) * w * 0.5).abs();
    own.into_iter().chain(its).all(|n| half(own, (a.l, a.w), n) + half(its, (b.l, b.w), n) + 0.35 > d.dot(n).abs())
}
#[derive(Default)]
pub struct Unit {
    pub car: Car,
    pub role: Role,
    pub rider: Option<Rider>,
    pub path: VecDeque<V2>,
    pub from: usize,
    pub to: usize,
    pub limit: f32,
    pub wait: f32,
    pub stuck: f32,
    pub lost: f32,
    pub back: f32,
    pub think: f32,
    pub spot: Option<(i32, i32)>,
    pub crew: u8,
    pub touched: bool,
    /// Rounding a corner, so others go first.
    pub turning: bool,
    /// Seconds left of overtaking.
    pub pass: f32,
    /// Line and stops of a bus.
    pub run: Option<Box<crate::bus::Run>>,
    /// Whether the driver ignores limits and late lights, what a patrol has seen of it, and hazard or warning lights.
    pub wild: bool,
    pub sin: Sin,
    pub blink: bool,
    /// For trailers: what they hang on and what they carry.
    pub tow: Option<Box<crate::semi::Tow>>,
}
impl Unit {
    /// Everything a saved game keeps of a vehicle; the plate is split so that it survives as numbers.
    pub fn row(&self) -> String {
        let c = &self.car;
        let v = [c.kind as f32, c.pos.x, c.pos.z, c.yaw, c.health, c.tint[0], c.tint[1], c.tint[2], f32::from(c.livery), (c.plate / 4096) as f32, (c.plate % 4096) as f32, c.mud];
        format!("{} {}", v.map(|x| x.to_string()).join(" "), c.bed.words())
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Mind {
    #[default]
    Walk,
    Stand,
    Flee,
    Cop,
    Foe,
    Keeper,
    Fare,
    /// Works on a farm and goes wherever its path leads.
    Reap,
    /// Follows the prologue's blocking.
    Act,
    /// Lying on a towel, and swimming off a beach.
    Bask,
    Bathe,
    /// A schoolchild on the way or at play, moved by src/school.rs.
    Pupil,
    /// Waits for the bus.
    Queue,
    /// Works at a street cabinet.
    Crew,
    /// Brings a parcel, moved by src/courier.rs.
    Courier,
    /// On duty beside the road; moved by src/patrol.rs.
    Warden,
    /// Loads and unloads a lorry; moved by src/haul.rs.
    Loader,
    /// Selim's wife, moved by src/spouse.rs.
    Mate,
    /// Fists up, or on the floor; moved by src/fight.rs.
    Brawl,
    Dead,
}
pub struct Person {
    pub id: u32,
    pub body: usize,
    pub dress: Dress,
    pub palette: [[f32; 4]; 16],
    pub pos: V3,
    pub yaw: f32,
    pub vel: V3,
    pub anim: Anim,
    pub hp: f32,
    pub mind: Mind,
    pub weapon: usize,
    pub path: VecDeque<V2>,
    pub from: usize,
    pub to: usize,
    pub side: f32,
    pub pace: f32,
    pub timer: f32,
    pub cool: f32,
    pub sees: bool,
    pub ground: f32,
    pub inside: bool,
    pub script: bool,
    pub looted: bool,
    /// The towel somebody lies on.
    pub lie: Option<Xf>,
    /// Which way to turn once arrived.
    pub turn: Option<f32>,
    /// Who somebody is for good, none for people of the moment; and how long they still stand still for a talk.
    pub soul: u32,
    pub heed: f32,
    /// Lives in the block Selim is in; moved by src/neighbours.rs and never harmed.
    pub tenant: bool,
}
impl Person {
    /// Lets go of whatever a farm hand was doing, ready to run off like anyone else.
    pub fn drop_tools(&mut self, w: &World) {
        let a = &mut self.anim;
        (a.reap, a.carry, a.cup, a.sip) = (0.0, 0.0, 0.0, 0.0);
        let n = road_node(w, self.pos.xz());
        (self.from, self.to) = (n, n);
        self.path.clear();
    }
    /// Sets off along the pavement they are standing on.
    pub fn keep_to_pavement(&mut self, w: &World) {
        self.drop_tools(w);
        let (here, n) = (self.pos.xz(), self.from);
        let mut best = f32::MAX;
        for (m, ..) in w.neighbours(n) {
            for (a, b, side) in [(n, m, 1.0), (n, m, -1.0), (m, n, 1.0), (m, n, -1.0)] {
                let Some((t, _)) = track(w, a, b, |c| side * (HALF_W.at(c as usize) + WALK_W.at(c as usize).max(1.4) * 0.55), 6.0) else { continue };
                let Some((k, d)) = t.iter().map(|q| (*q - here).len2()).enumerate().min_by(|x, y| x.1.total_cmp(&y.1)) else { continue };
                if d < best {
                    best = d;
                    (self.from, self.to, self.side) = (a, b, side);
                    self.path = t.into_iter().skip(k + 1).collect();
                }
            }
        }
    }
    pub fn new(id: u32, dress: Dress, seed: u32, pos: V3, count: usize) -> Self {
        let mut r = Rng::new(seed);
        Self {
            id,
            body: body_for(dress, seed, count),
            dress,
            palette: palette(dress, seed),
            pos,
            yaw: r.range(-PI, PI),
            vel: V3::default(),
            anim: Anim::new(seed),
            hp: 100.0,
            mind: Mind::Walk,
            weapon: 0,
            path: VecDeque::new(),
            from: 0,
            to: 0,
            side: if r.chance(0.5) { 1.0 } else { -1.0 },
            pace: r.range(1.15, 1.65),
            timer: r.range(4.0, 40.0),
            cool: r.f(),
            sees: false,
            ground: pos.y,
            inside: false,
            script: false,
            looted: false,
            lie: None,
            turn: None,
            soul: 0,
            heed: 0.0,
            tenant: false,
        }
    }
    fn emote(&mut self) {
        let a = &mut self.anim;
        a.call = 1.0;
        a.face.say = if a.phone > 0.5 && self.mind != Mind::Dead { face::chat(a.time, a.seed) } else { [0.0; 3] };
        a.face.mood = match self.mind {
            Mind::Flee => face::AFRAID,
            Mind::Foe | Mind::Cop => face::ANGRY,
            Mind::Keeper | Mind::Fare => [0.35, 0.0, 0.0],
            _ if a.seed > 0.86 => [0.0, 0.35, 0.0],
            _ => [(a.seed - 0.45).max(0.0), 0.0, 0.0],
        };
    }
    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }
}

/// Road between neighbouring nodes, oriented from `a` to `b`.
pub fn road(w: &World, a: usize, b: usize) -> Option<(Vec<V2>, u8)> {
    let (_, owner, dir, class) = w.neighbours(a).find(|n| n.0 == b)?;
    let mut e = w.edge(owner, dir)?.pts;
    if owner != a {
        e.reverse();
    }
    Some((e, class))
}
/// Points along a road shifted to its right, leaving the junction boxes free.
pub fn track(w: &World, a: usize, b: usize, off: impl Fn(u8) -> f32, gap: f32) -> Option<(Vec<V2>, u8)> {
    let (p, class) = road(w, a, b)?;
    let total: f32 = p.windows(2).map(|s| (s.at(1) - s.at(0)).len()).sum();
    let gap = gap.min(total * 0.4);
    let mut out = Vec::new();
    let mut run = 0.0;
    for s in p.windows(2) {
        let (q, r) = (s.at(0), s.at(1));
        let l = (r - q).len();
        let d = (r - q).norm();
        let n = (l / 7.0).ceil().max(1.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32 * l;
            let along = run + t;
            if along >= gap && along <= total - gap && (i < n || l + run >= total - 0.1) {
                out.push(q + d * t + d.perp() * off(class));
            }
        }
        run += l;
    }
    Some((out, class))
}
/// Comfortable and firm braking, and sideways acceleration in bends, m/s^2.
const SOFT: f32 = 2.6;
const HARD: f32 = 4.5;
const GRIP: f32 = 2.6;

/// What a driver sees of another car.
struct Other {
    id: u32,
    /// The unit that pulls it, for a trailer.
    by: u32,
    pos: V3,
    vel: V3,
    dir: V2,
    len: f32,
    wide: f32,
    role: Role,
    turning: bool,
    /// Speed it settles at on this road.
    pace: f32,
}
impl Other {
    fn part_of(&self, id: u32) -> bool {
        self.id == id || self.by == id
    }
}

/// Adds the next road's lane, rounding the corner between them with an arc the car can follow.
/// A rig turns right late and wide, so that its trailer clears the corner.
fn join(path: &mut VecDeque<V2>, next: &[V2], rig: bool) {
    let n = path.len();
    let ends = (n.checked_sub(2).and_then(|k| path.get(k)).copied(), path.back().copied(), next.first().copied(), next.get(1).copied());
    let (Some(a), Some(b), Some(c), Some(d)) = ends else {
        path.extend(next);
        return;
    };
    let (d1, d2) = ((b - a).norm(), (d - c).norm());
    let right = d1.perp().dot(d2) > 0.0;
    let turn = d1.dot(d2).clamp(-1.0, 1.0).acos();
    if turn < 0.28 {
        path.extend(next);
    } else if turn > 2.6 {
        let r = ((c - b).len() * 0.5).max(4.3);
        let mid = b.lerp(c, 0.5) + d1 * 2.0;
        path.extend((0..=10).map(|k| {
            let (s, c) = (k as f32 * 0.1 * PI).sin_cos();
            mid + d1.perp() * (r * c) + d1 * (r * s)
        }));
        path.extend(next);
    } else {
        let corner = b + d1 * ((c - b).cross(d2) / d1.cross(d2));
        let late = if rig && right { 2.4 } else { 0.0 };
        let corner = corner + d1 * late;
        let r = if right { if rig { 7.0 } else { 6.0 } } else { 8.5 };
        let leg = r * (turn * 0.5).tan();
        let (from, to) = (corner - d1 * leg, corner + d2 * leg);
        while path.len() > 1 && path.back().is_some_and(|q| (*q - from).dot(d1) > -0.4) {
            path.pop_back();
        }
        let n = d1.perp() * if right { 1.0 } else { -1.0 };
        let mid = from + n * r;
        path.extend((0..=8).map(|k| {
            let (s, c) = (k as f32 / 8.0 * turn).sin_cos();
            mid - n * (r * c) + d1 * (r * s)
        }));
        path.extend(next.iter().filter(|q| (**q - to).dot(d2) > 0.4).map(|q| *q + d1 * (late * (1.0 - smooth(4.0, 26.0, (*q - to).dot(d2))))));
    }
}
/// Samples the lane every metre and a half: distance, point, direction.
pub fn lane_ahead(path: &VecDeque<V2>, p: V2, reach: f32) -> Vec<(f32, V2, V2)> {
    let mut out = Vec::with_capacity(40);
    let (mut last, mut run, mut at) = (p, 0.0, 0.0);
    for q in path {
        let l = (*q - last).len();
        let d = (*q - last).norm();
        while at <= run + l {
            out.push((at, last + d * (at - run), d));
            at += 1.5;
        }
        run += l;
        last = *q;
        if run > reach {
            break;
        }
    }
    out
}
/// Swings the lane ahead out by `out` metres to pass something slower, and back in after `long` metres.
pub fn swing(path: &mut VecDeque<V2>, way: &[(f32, V2, V2)], out: f32, [from, long]: [f32; 2]) {
    let Some(end) = way.last().map(|w| w.1) else { return };
    let past = path.iter().position(|q| (*q - end).len() < 1e-3 || way.last().is_some_and(|w| (*q - end).dot(w.2) > 0.0 && (*q - end).len() < 400.0)).unwrap_or(path.len());
    path.drain(..past);
    for (s, q, d) in way.iter().rev().filter(|w| w.0 > 1.0) {
        let k = smooth(from, from + 14.0, *s) * (1.0 - smooth(long - 16.0, long, *s));
        path.push_front(*q - d.perp() * (out * k));
    }
}
/// Moves the next stretch of lane to the left, round something `gap` ahead and `long` metres in length.
fn sidestep(path: &mut VecDeque<V2>, p: V2, f: V2, gap: f32, long: f32) {
    let left = f.perp() * -3.1;
    let end = gap + long + 4.0;
    let shift: Vec<V2> = [3.0, gap - long * 0.5, gap + long * 0.5, end].map(|s| p + f * s.max(2.0) + left).into_iter().collect();
    while path.len() > 1 && path.front().is_some_and(|q| (*q - p).dot(f) < end + 5.0 && (*q - p).len() < end + 12.0) {
        path.pop_front();
    }
    shift.into_iter().rev().for_each(|q| path.push_front(q));
}
pub fn limit(class: u8) -> f32 {
    [0.0, 5.5, 10.0, 14.5, 18.5, 27.0].at(class as usize)
}
/// What a driver of this kind of vehicle aims for on a road.
pub fn pace_of(kind: usize, class: u8) -> f32 {
    match kind {
        cars::BIKE => limit(class).min(5.8),
        cars::TRACTOR => limit(class).min(7.5),
        // Loaded lorries and old cars hold everyone up out of town.
        cars::TRUCK | cars::HEAVY | cars::CLASSIC if class >= COUNTRY => limit(class) * 0.6,
        cars::RIG => limit(class) * 0.74,
        cars::LIGHT => limit(class) * 0.85,
        _ => limit(class),
    }
}
/// Route over the road graph; costs are travel times.
pub fn route(w: &World, from: usize, to: usize) -> Vec<usize> {
    route_by(w, from, to, false)
}
/// The same, keeping out of narrow streets for a `rig`.
pub fn route_by(w: &World, from: usize, to: usize, rig: bool) -> Vec<usize> {
    let goal = w.node(to);
    let mut best: HashMap<usize, (f32, usize)> = HashMap::from([(from, (0.0, from))]);
    let mut heap = BinaryHeap::from([(Reverse(0u32), from)]);
    let mut steps = 0;
    while let Some((_, n)) = heap.pop() {
        if n == to {
            let mut out = vec![to];
            let mut c = to;
            while let Some((_, p)) = best.get(&c)
                && *p != c
            {
                out.push(*p);
                c = *p;
            }
            out.reverse();
            return out;
        }
        steps += 1;
        if steps > 400_000 {
            break;
        }
        let here = best.get(&n).map_or(f32::MAX, |b| b.0);
        let p = w.node(n);
        for (m, _, _, class) in w.neighbours(n) {
            let q = w.node(m);
            let cost = here + (q - p).len() / limit(class) * if rig && class < AVENUE { 5.0 } else { 1.0 };
            if best.get(&m).is_none_or(|b| cost < b.0 - 1e-3) {
                best.insert(m, (cost, n));
                heap.push((Reverse(((cost + (goal - q).len() / 27.0) * 64.0) as u32), m));
            }
        }
    }
    Vec::new()
}
pub fn road_node(w: &World, p: V2) -> usize {
    let (i, j) = World::cell_of(p + v2(world::CELL, world::CELL) * 0.5);
    for r in 0i32..40 {
        let mut best = (f32::MAX, None);
        for b in -r..=r {
            for a in -r..=r {
                if a.abs().max(b.abs()) == r {
                    let n = world::ni(i + a, j + b);
                    let d = (w.node(n) - p).len();
                    if d < best.0 && w.neighbours(n).next().is_some() {
                        best = (d, Some(n));
                    }
                }
            }
        }
        if let Some(n) = best.1 {
            return n;
        }
    }
    world::ni(i, j)
}

impl Game {
    pub fn next_id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }
    /// Puts a saved vehicle back where it stood.
    pub fn add_row(&mut self, v: &[f32]) -> Option<u32> {
        if v.len() < 12 || v.at(0) as usize >= cars::COUNT {
            return None;
        }
        let i = self.add_car(v.at(0) as usize, v3(v.at(1), 0.0, v.at(2)), v.at(3), Role::Loose, 1);
        let u = self.cars.get_mut(i)?;
        u.touched = true;
        u.car.health = v.at(4);
        (u.car.tint, u.car.livery) = ([v.at(5), v.at(6), v.at(7), 0.86], v.at(8) as u8);
        (u.car.plate, u.car.mud) = (v.at(9) as u32 * 4096 + v.at(10) as u32, v.at(11));
        u.car.bed = crate::lorry::Bed::read(v.get(12..).unwrap_or(&[]));
        Some(u.car.id)
    }
    pub fn add_car(&mut self, kind: usize, pos: V3, yaw: f32, role: Role, seed: u32) -> usize {
        if !matches!(role, Role::Traffic | Role::Parked | Role::Towed) {
            // Whoever needs a car here finds the place free.
            self.cars.retain(|c| c.role != Role::Parked || c.touched || !overlap(kind, pos, yaw, &c.car));
        }
        let id = self.next_id();
        let y = self.world.height(pos.xz()).max(SEA - 2.0);
        let car = Car { id, kind, pos: v3(pos.x, y, pos.z), yaw, health: 100.0, tint: cars::paint(kind, seed), gear: 1, rpm: 0.0, ..Car::default() };
        let mut car = car;
        if SPECS.get(kind).is_some_and(|s| s.two()) {
            car.tilt.y = crate::bikes::STAND;
        }
        if matches!(kind, cars::VAN | cars::TRUCK)
            && matches!(role, Role::Traffic | Role::Parked)
            && let Some((livery, tint)) = crate::cargo::marked(kind, seed)
        {
            (car.livery, car.tint) = (livery, tint);
        }
        if matches!(kind, cars::LIGHT | cars::HEAVY) {
            let seen = matches!(role, Role::Traffic | Role::Parked);
            car.bed = if seen { Bed::seen(kind, seed) } else { Bed::new(Form::of(kind, seed)) };
            if let Some((livery, tint)) = crate::cargo::marked_lorry(car.bed.form, seed, self.world.land_at(pos.xz())).filter(|_| seen) {
                (car.livery, car.tint) = (livery, tint);
            }
        }
        car.plate = self.register(kind, seed, pos.xz());
        car.mud = crate::plates::grime(kind, seed);
        self.cars.push(Unit { car, role, think: unit(hash(id)), ..Unit::default() });
        self.cars.len() - 1
    }
    pub fn pick_edge(&mut self, near: f32, far: f32, min: u8) -> Option<(usize, usize, V2)> {
        let a = self.rng.range(0.0, TAU);
        let p = self.focus.xz() + v2(a.cos(), a.sin()) * self.rng.range(near, far);
        let mut list = self.world.edges_near(p);
        list.retain(|e| e.class >= min);
        let e = list.get(self.rng.below(list.len()))?;
        let (i, j) = world::node_ij(e.a);
        let (dx, dy) = world::DIRS.at(e.dir);
        let b = world::ni(i + dx, j + dy);
        let mid = e.pts.get(e.pts.len() / 2).copied().unwrap_or_default().lerp(e.pts.first().copied().unwrap_or_default(), 0.4);
        let d = (mid - self.focus.xz()).len();
        let ahead = (mid - self.focus.xz()).norm().dot((-self.cam.z).xz().norm()) > 0.35;
        if d < near || (ahead && d < near * 1.7) || d > far * 1.3 {
            return None;
        }
        Some(if self.rng.chance(0.5) { (e.a, b, mid) } else { (b, e.a, mid) })
    }
    fn choose(&mut self, from: usize, at: usize, min: u8) -> Option<usize> {
        let w = self.world.clone();
        let d = (w.node(at) - w.node(from)).norm();
        let list: Vec<(usize, f32)> = w.neighbours(at).filter(|n| n.0 != from && n.3 >= min).map(|n| (n.0, 0.25 + f32::from(n.3) * 0.3 + (w.node(n.0) - w.node(at)).norm().dot(d).max(-0.2))).collect();
        let total: f32 = list.iter().map(|l| l.1).sum();
        let mut t = self.rng.f() * total;
        for (n, k) in &list {
            t -= k;
            if t <= 0.0 {
                return Some(*n);
            }
        }
        list.last().map(|l| l.0)
    }

    pub fn populate(&mut self) {
        let here = self.focus.xz();
        let (i, j) = World::cell_of(here);
        let own = self.world.owner.at(ci(i, j));
        let (walkers, traffic) = match own {
            _ if crate::world::is_city(own) => (26, 15),
            _ if crate::world::is_town(own) => (15, 8),
            10.. => (9, 5),
            _ => (3, 6),
        };
        let night = self.env_night;
        let rain = self.weather.rain;
        let walkers = (walkers as f32 * self.crowd * (1.0 - night * 0.6) * (1.0 - rain * 0.5)) as usize;
        let traffic = (traffic as f32 * self.crowd * (1.0 - night * 0.45)) as usize;
        let count = self.people.iter().filter(|p| matches!(p.mind, Mind::Walk | Mind::Stand | Mind::Flee | Mind::Queue) && !p.inside).count();
        if count < walkers {
            let first = self.age < 2.0;
            if let Some((a, b, p)) = self.pick_edge(if first { 12.0 } else { 48.0 }, 95.0, ALLEY)
                && (own == 0 || self.world.block_at(p).is_some() || self.world.zone.at(ci(i, j)).paved())
            {
                let id = self.next_id();
                let soul = self.neighbour_at(p);
                let mut q = Person::new(id, Dress::Civil, soul, p.at(self.world.height(p)), self.bodies.len());
                q.soul = soul;
                (q.from, q.to) = (a, b);
                let off = q.side;
                if let Some((t, class)) = track(&self.world, a, b, |c| off * (HALF_W.at(c as usize) + WALK_W.at(c as usize).max(1.4) * 0.55), 6.0) {
                    let k = self.rng.below(t.len());
                    q.path = t.into_iter().skip(k).collect();
                    if let Some(s) = q.path.front() {
                        q.pos = s.at(self.world.ground(*s).0);
                        q.ground = q.pos.y;
                    }
                    if class < 4 && self.rng.chance(0.16) {
                        q.mind = Mind::Stand;
                        q.anim.phone = f32::from(self.rng.chance(0.5));
                    }
                    self.people.push(q);
                }
            }
        }
        let moving = self.cars.iter().filter(|c| c.role == Role::Traffic).count();
        if moving < traffic
            && let Some((a, b, _)) = self.pick_edge(if self.age < 2.0 { 25.0 } else { 90.0 }, 190.0, 2)
            && let Some((t, class)) = track(&self.world, a, b, |c| LANE.at(c as usize), 8.0)
            && let (Some(p), Some(q)) = (t.first(), t.get(1))
            && (self.age < 2.0 || (*p - here).len() > 75.0)
            && !self.cars.iter().any(|c| (c.car.pos.xz() - *p).len() < if c.pass > 0.0 { 220.0 } else { 14.0 })
        {
            let seed = self.rng.u32();
            let roll = self.rng.f();
            let range = if self.rng.chance(0.3) { 10 } else { 9 };
            let cyclists = self.cars.iter().filter(|c| c.role == Role::Traffic && c.car.kind == cars::BIKE).count();
            let kind = if class <= 3 && cyclists < 2 && self.weather.rain < 0.2 && (0.9..0.96).contains(&roll) {
                cars::BIKE
            } else if roll > 0.96 {
                cars::MOTO
            } else if class >= COUNTRY && roll < 0.27 && seed % 3 < 2 && self.room_for_rig() && !self.cars.iter().any(|c| (c.car.pos.xz() - *p).len() < 34.0) {
                cars::RIG
            } else if class == 5 && roll < 0.22 || class == COUNTRY && roll < 0.05 {
                cars::TRUCK
            } else if class == COUNTRY && roll < 0.1 {
                cars::TRACTOR
            } else if class >= COUNTRY && roll < 0.34 {
                if seed.is_multiple_of(5) { cars::LIGHT } else { cars::HEAVY }
            } else if crate::world::is_city(own) && roll < 0.07 {
                cars::BUS
            } else if crate::world::is_city(own) && roll < 0.2 {
                cars::TAXI
            } else if (0.2..0.255).contains(&roll) {
                if class >= AVENUE && seed.is_multiple_of(4) { cars::HEAVY } else { cars::LIGHT }
            } else {
                [cars::HATCH, cars::SEDAN, cars::CLASSIC, cars::SUV, cars::HATCH, cars::VAN, cars::PICKUP, cars::SEDAN, cars::CLASSIC, cars::COUPE].at(self.rng.below(range))
            };
            let i = self.add_car(kind, p.at(0.0), yaw_of((*q - *p).at(0.0)), Role::Traffic, seed);
            if let Some(u) = self.cars.get_mut(i) {
                u.path = t.iter().skip(1).copied().collect();
                (u.from, u.to, u.limit) = (a, b, pace_of(kind, class));
                u.rider = Some(Rider { dress: if kind == cars::BUS { Dress::Driver } else { Dress::Civil }, seed });
                u.car.vel = u.car.forward() * (u.limit * 0.6);
                u.car.rpm = 1500.0;
                u.car.tilt.y = 0.0;
                u.wild = !matches!(kind, cars::BIKE | cars::BUS | cars::TRACTOR | cars::TAXI | cars::RIG) && hash(seed ^ 0x3e).is_multiple_of(6);
            }
            if kind == cars::RIG {
                self.dress_rig(i, seed);
            }
        }
        if self.tick.is_multiple_of(11) {
            self.park(here);
            self.park_rigs(here);
        }
        let far = |p: V3, l: f32| (p.xz() - here).len() > l;
        let marked = self.script.as_ref().map_or(0, |s| s.car);
        let (mine, bus, garage) = (self.last_car, self.bus.id, &self.mall.garage);
        let work = self.job.as_ref().map_or([0; 2], |j| [j.load.car, j.load.lent]);
        self.cars.retain(|c| {
            let keep = matches!(c.role, Role::Player | Role::Script | Role::Towed)
                || c.car.id != 0 && work.contains(&c.car.id)
                || c.car.id == bus
                || c.car.id == marked
                || c.car.id == mine
                || garage.iter().any(|o| o.id == c.car.id);
            let reach = match c.role {
                Role::Traffic => 260.0,
                Role::Police => 330.0,
                Role::Parked if !c.touched => 135.0,
                _ => 170.0,
            };
            // Hopelessly wedged traffic leaves once nobody is looking.
            let d = c.car.pos - self.cam.t;
            let gone = c.role == Role::Traffic && c.lost >= 2.0 && !c.touched && (d.len() > 90.0 || d.dot(self.cam.z) > 6.0);
            keep || !(gone || far(c.car.pos, reach))
        });
        // A trailer goes with the unit that pulls it.
        let units: Vec<u32> = self.cars.iter().filter(|c| c.car.kind == cars::RIG).map(|c| c.car.id).collect();
        self.cars.retain(|c| c.role != Role::Towed || c.touched || c.tow.as_ref().is_some_and(|t| units.contains(&t.by)));
        self.people.retain(|p| p.script || p.inside || (!far(p.pos, if p.mind == Mind::Cop { 160.0 } else { 125.0 }) && !(p.mind == Mind::Dead && p.timer <= 0.0)));
    }

    fn park(&mut self, here: V2) {
        let mut fresh = Vec::new();
        self.bays.retain(|k| (v2(k.0 as f32, k.1 as f32) * 0.5 - here).len() < 150.0);
        let stops: Vec<(V3, f32)> = self.streamer.around(here, 2).flat_map(|t| &t.stops).copied().collect();
        // The kerb is kept clear where buses pull in.
        let bay = |p: V3| {
            stops.iter().any(|(s, yaw)| {
                let (d, t) = ((p - *s).xz(), heading(*yaw).xz());
                (-28.0..20.0).contains(&d.dot(t)) && d.dot(t.perp()).abs() < 7.0
            })
        };
        for t in self.streamer.around(here, 2) {
            for (p, yaw) in &t.spots {
                let key = ((p.x * 2.0) as i32, (p.z * 2.0) as i32);
                let h = hash2(key.0, key.1, 91);
                let d = (p.xz() - here).len();
                if d < 120.0 && h % 100 < 58 && !self.patrol.keeps(p.xz()) && !self.keeps_clear(p.xz()) && !self.taken.contains(&key) && !self.bays.contains(&key) && !bay(*p) {
                    fresh.push((*p, *yaw, key, h));
                }
            }
        }
        for (p, yaw, key, h) in fresh.into_iter().take(12) {
            let kind = [cars::HATCH, cars::SEDAN, cars::CLASSIC, cars::HATCH, cars::SUV, cars::SEDAN, cars::PICKUP, cars::CLASSIC, cars::COUPE, cars::HATCH, cars::VAN, cars::MOTO, cars::BIKE]
                .at((h >> 8) as usize % 13);
            // Lorries wait by the depots and in the villages.
            let (i, j) = World::cell_of(p.xz());
            let works = matches!(self.world.zone.at(ci(i, j)), Zone::Industry | Zone::Port | Zone::Village);
            let kind = if works && h % 7 < 2 { cars::LIGHT } else { kind };
            self.bays.insert(key);
            if self.cars.iter().any(|c| c.spot == Some(key) || overlap(kind, p, yaw, &c.car)) {
                continue;
            }
            let i = self.add_car(kind, p, yaw, Role::Parked, h);
            if let Some(u) = self.cars.get_mut(i) {
                u.spot = Some(key);
                let n = self.world.normal(p.xz());
                let (f, r) = (u.car.forward(), u.car.right());
                u.car.pitch = (-n.dot(f)).atan2(n.y);
                if !SPECS.get(kind).is_some_and(|s| s.two()) {
                    u.car.roll = (-n.dot(r)).atan2(n.y);
                }
            }
        }
    }

    pub fn drive_all(&mut self, dt: f32) {
        let see = |c: &Unit| Other {
            id: c.car.id,
            by: c.tow.as_ref().map_or(0, |t| t.by),
            pos: c.car.pos,
            vel: c.car.vel,
            dir: c.car.forward().xz().norm(),
            len: SPECS.get(c.car.kind).map_or(4.0, |s| s.l),
            wide: SPECS.get(c.car.kind).map_or(1.8, |s| s.w),
            role: if c.role == Role::Towed { Role::Traffic } else { c.role },
            turning: c.turning,
            pace: if c.role == Role::Traffic { c.limit } else { 0.0 },
        };
        let snapshot: Vec<Other> = self.cars.iter().map(see).collect();
        let afoot = self.riding.is_none() && self.room.is_none() && self.bus.step.is_none();
        let walkers: Vec<(V3, V2)> = self
            .people
            .iter()
            .filter(|p| p.alive() && !p.inside && !matches!(p.mind, Mind::Warden | Mind::Loader))
            .map(|p| (p.pos, p.vel.xz()))
            .chain(afoot.then_some((self.me.pos, self.me.vel.xz())))
            .collect();
        for i in 0..self.cars.len() {
            let Some(u) = self.cars.get(i) else { break };
            match u.role {
                Role::Traffic | Role::Police if !u.car.dead() && u.rider.is_some() => {
                    let c = if u.role == Role::Police { self.chase(i, &snapshot, dt) } else { self.cruise(i, &snapshot, &walkers, dt) };
                    if let Some(u) = self.cars.get_mut(i) {
                        u.car.ctrl = c;
                    }
                }
                Role::Field if !u.car.dead() && u.rider.is_some() => {
                    let c = self.plough(i, &walkers);
                    if let Some(u) = self.cars.get_mut(i) {
                        u.car.ctrl = c;
                    }
                }
                Role::Player => {}
                _ => {
                    if let Some(u) = self.cars.get_mut(i) {
                        u.car.ctrl = Controls { hand: true, brake: 0.3, ..Controls::default() };
                    }
                }
            }
        }
    }

    fn follow(u: &Unit, v: f32) -> (f32, f32, bool) {
        let look = 5.0 + v.abs() * 0.62;
        let p = u.car.pos.xz();
        let aim = u.path.iter().find(|q| (**q - p).len() > look).or(u.path.back()).copied().unwrap_or(p);
        let far = u.path.iter().find(|q| (**q - p).len() > look * 2.2).or(u.path.back()).copied().unwrap_or(aim);
        let bend = |q: V2| wrap_angle(yaw_of((q - p).at(0.0)) - u.car.yaw);
        let (a, b) = (bend(aim), bend(far));
        let base = SPECS.get(u.car.kind).map_or(2.6, |s| s.base);
        let l = (aim - p).len().max(3.0);
        let angle = (2.0 * base * a.sin() / l).atan();
        let limit = 0.62 / (1.0 + v.abs() * 0.052);
        ((angle / limit * 1.15).clamp(-1.0, 1.0), a.abs().max(b.abs() * 0.85), a.abs() > 1.9)
    }

    /// Drives one traffic car along its lane.
    fn cruise(&mut self, i: usize, all: &[Other], walkers: &[(V3, V2)], dt: f32) -> Controls {
        let Some(u) = self.cars.get_mut(i) else { return Controls::default() };
        let p = u.car.pos.xz();
        if u.back > 0.0 {
            u.back -= dt;
            return Controls { throttle: -0.45, steer: 0.0, ..Controls::default() };
        }
        while let Some(q) = u.path.front().copied() {
            let next = u.path.get(1).copied();
            let l = (q - p).len();
            if l < 1.5 || l < 14.0 && next.is_some_and(|n| (p - q).dot(n - q) > 0.0) {
                u.path.pop_front();
            } else {
                break;
            }
        }
        if u.path.len() < 3 || u.path.back().is_some_and(|q| (*q - p).len() < 34.0) && u.path.len() < 40 {
            let (from, to, long) = (u.from, u.to, matches!(u.car.kind, cars::BUS | cars::TRUCK | cars::HEAVY | cars::RIG));
            let rig = self.cars.get(i).is_some_and(|u| u.car.kind == cars::RIG);
            // Buses and lorries keep to the wide roads while there is one.
            let line = if self.cars.get(i).is_some_and(|u| u.car.kind == cars::BUS) { self.line_on(i, from, to) } else { self.round_on(i, to) };
            let (w, id) = (self.world.clone(), self.cars.get(i).map_or(0, |u| u.car.id));
            let line = line.or_else(|| self.patrol.escort(&w, id, to));
            let next = line.or_else(|| self.choose(from, to, COUNTRY).filter(|_| rig)).or_else(|| self.choose(from, to, if long { 3 } else { 2 })).or_else(|| self.choose(from, to, 2)).unwrap_or(from);
            let ends = self.world.neighbours(to).count();
            let t = track(&self.world, to, next, |c| LANE.at(c as usize), if ends > 2 { 8.0 } else { 0.5 });
            if let (Some(u), Some((t, class))) = (self.cars.get_mut(i), t) {
                join(&mut u.path, &t, rig);
                (u.from, u.to) = (to, next);
                u.limit = pace_of(u.car.kind, class);
            }
        }
        let clock = self.age;
        let berth = self.pull_in(i, dt).or_else(|| self.van_berth(i)).or_else(|| self.cars.get_mut(i).and_then(|u| self.patrol.berth(u)));
        let off_kerb = self.van_leaving(i) || self.cars.get(i).is_some_and(|u| self.patrol.leaving(u.car.id));
        let class = self.cars.get(i).and_then(|u| self.world.neighbours(u.from).find(|n| n.0 == u.to)).map(|n| n.3);
        let Some(u) = self.cars.get_mut(i) else { return Controls::default() };
        let v = u.car.speed();
        let (size, wide) = SPECS.get(u.car.kind).map_or((2.0, 1.8), |s| (s.l * 0.5, s.w));
        let (steer, off) = Self::hold_lane(u, v);
        // Swinging out of a bend, the nose keeps clear of whatever is parked along the kerb.
        let ahead = u.car.forward().xz().norm();
        let nose = p + ahead * (size + v.max(0.0) * 0.35);
        let room = all
            .iter()
            .filter(|o| !o.part_of(u.car.id) && o.vel.len2() < 0.1 && !matches!(o.role, Role::Traffic | Role::Police) && ahead.dot(o.dir).abs() > 0.75)
            .filter(|o| (nose - o.pos.xz()).dot(o.dir).abs() < o.len * 0.5 + 3.5)
            .map(|o| {
                let n = o.dir.perp() * (p - o.pos.xz()).dot(o.dir.perp()).signum();
                let gap = (nose - o.pos.xz()).dot(n) - (o.wide + wide) * 0.5;
                if gap > -1.0 { (0.45 - gap).max(0.0) * 0.9 * n.dot(ahead.perp()).signum() } else { 0.0 }
            })
            .fold(0.0, |a: f32, b| if b.abs() > a.abs() { b } else { a });
        let steer = (steer + room).clamp(-1.0, 1.0);
        let leaving = u.wait < 6.0 && (off_kerb || u.run.as_ref().is_some_and(|r| r.leaving()));
        let hurry = if u.pass > 0.0 {
            1.25
        } else if u.wild {
            1.38
        } else {
            1.0
        };
        let mut want = if off > 0.6 { 3.0 } else { (u.limit * hurry).min(self.patrol.slow(p)) };
        if u.wild && v > u.limit * 1.2 {
            u.sin = Sin::Speed;
        }
        // Speed that still allows a gentle stop after `gap` metres.
        let within = |gap: f32, end: f32| (end * end + 2.0 * SOFT * gap.max(0.0)).sqrt();

        let horizon = (v * v / (2.0 * SOFT) + v * 0.8 + 9.0 + size).min(60.0);
        let way = lane_ahead(&u.path, p, horizon);
        u.turning = false;
        for w in way.windows(3) {
            let (a, b, c) = (w.at(0), w.at(1), w.at(2));
            let bend = (b.1 - a.1).norm().cross((c.1 - b.1).norm()).abs().min(1.0).asin();
            let tight = bend / (c.0 - a.0).max(0.5) * 2.0;
            u.turning |= tight > 0.05 && b.0 < 16.0;
            want = want.min(within(b.0 - 1.0, (GRIP / tight.max(0.002)).sqrt().max(2.6)));
        }

        // The first thing standing or moving in the lane ahead: distance to stop in and its speed.
        let mut block: Option<(f32, f32, Role, f32)> = None;
        let mut pace = 0.0;
        let mut yields = false;
        for o in all {
            let d = o.pos.xz() - p;
            if o.part_of(u.car.id) || d.len() > horizon + 14.0 {
                continue;
            }
            let half = (o.len * 0.5 - 0.9).max(0.0);
            let near = |q: V2, c: V2, side: f32| {
                let e = q - c;
                let k = e.dot(o.dir).clamp(-half, half);
                (e - o.dir * k).len() < side
            };
            let parked = o.role == Role::Parked && o.vel.len2() < 0.1;
            let side = (wide + o.wide) * 0.5 + if parked { 0.08 } else { 0.2 };
            for (k, (s, q, dir)) in way.iter().enumerate() {
                if *s < size * 0.5 || d.dot(*dir) < 0.0 && *s < size {
                    continue;
                }
                if near(*q, o.pos.xz(), side) {
                    let gap = s - size - 1.6;
                    let lead = o.vel.xz().dot(*dir).max(0.0);
                    if block.is_none_or(|b| gap < b.0) {
                        block = Some((gap, lead, o.role, o.len));
                        pace = o.pace;
                    }
                    break;
                }
                let t = s / v.max(3.5);
                let first = o.role == Role::Player || (!o.turning && u.turning) || (o.turning == u.turning && o.id < u.car.id);
                if k > 0
                    && t < 3.5
                    && o.vel.len2() > 1.0
                    && o.dir.dot(*dir) < 0.75
                    && first
                    && u.wait < 8.0
                    && near(*q, o.pos.xz() + o.vel.xz() * (t + ((*q - o.pos.xz()).dot(o.dir) / o.vel.len() - t).clamp(-1.0, 1.0)), side + 0.4)
                {
                    want = want.min(within(s - size - 3.0, 0.0));
                    yields = true;
                    break;
                }
            }
        }
        // Nobody is waited for for ever: at a crawl people step aside.
        let creep = if u.wait > 6.0 { 1.2 } else { 0.0 };
        let berth_room = wide * 0.5 + 0.65;
        for (q, going) in walkers {
            if (q.xz() - p).len() > horizon + 3.0 {
                continue;
            }
            // Where they are, and where they will be by the time the car gets there.
            let found = way.iter().find(|w| {
                let t = ((w.0 - size) / v.max(3.0)).clamp(0.0, 2.5);
                w.0 > size * 0.5 && ((w.1 - q.xz()).len() < berth_room || (w.1 - q.xz() - *going * t).len() < berth_room)
            });
            if let Some((s, ..)) = found {
                want = want.min(within(s - size - 1.6, 0.0).max(creep));
                yields |= s - size < 4.0;
            }
        }
        // The whole length of the body on its way round a bend, not only the middle of the lane.
        let (fwd, base) = (u.car.forward().xz().norm(), SPECS.get(u.car.kind).map_or(2.6, |s| s.base));
        let bend = (steer * 0.62 / (1.0 + v.abs() * 0.052)).tan() / base;
        for k in 1..=5 {
            let t = k as f32 * 0.3;
            let run = v.max(1.2) * t;
            let turn = heading(u.car.yaw + bend * run).xz();
            let mid = p + (fwd + turn).norm() * run;
            let hit = |q: V2, room: f32| {
                let e = q - mid;
                e.dot(turn).abs() < size + room && e.cross(turn).abs() < wide * 0.5 + room
            };
            let people = walkers.iter().any(|(q, going)| (q.xz() - p).len() < size + 14.0 && hit(q.xz() + *going * t, 0.4));
            let cars = size > 4.0
                && all.iter().any(|o| {
                    let c = o.pos.xz() + o.vel.xz() * t;
                    let half = (o.len * 0.5 - 0.3).max(0.0);
                    !o.part_of(u.car.id) && (o.pos.xz() - p).len() < size + 16.0 && (-2..=2).any(|j| hit(c + o.dir * (half * j as f32 * 0.5), o.wide * 0.5))
                });
            if people || cars {
                want = want.min(if t < 0.7 { 0.0 } else { within(run - 1.0, 0.0) }.max(creep));
                yields = true;
                break;
            }
        }
        // Out of a stop only once the lane beside is clear.
        if leaving
            && v < 1.5
            && all.iter().any(|o| {
                let d = o.pos.xz() - p;
                !o.part_of(u.car.id) && o.vel.xz().dot(fwd) > 2.0 && (-26.0..size + 2.0).contains(&d.dot(fwd)) && (0.5..5.0).contains(&-d.dot(fwd.perp()))
            })
        {
            want = 0.0;
            yields = true;
        }
        if let Some((gap, lead, ..)) = block {
            want = want.min(if gap < 0.4 { lead * 0.6 } else { within(gap - 0.4, lead * 0.95) });
        }

        let mut red = false;
        if let Some(gap) = berth {
            want = want.min(if gap < 0.8 { 0.0 } else { within(gap - 0.5, 0.3) });
            red |= gap < 4.0;
        }
        for n in [u.from, u.to] {
            let node = self.world.node(n);
            let d = node - p;
            let f = u.car.forward().xz();
            let line = 8.6 + size;
            let gap = d.dot(f) - line;
            if self.world.neighbours(n).count() < 3 || !(-1.2..horizon).contains(&gap) || d.cross(f).abs() > 9.0 {
                continue;
            }
            let ns = f.y.abs() > f.x.abs();
            let phase = ((clock + unit(hash(node.x as u32)) * 20.0) / 11.0).fract();
            let green = if ns { phase < 0.4 } else { (0.5..0.9).contains(&phase) };
            // The pause between the phases is when impatient drivers still go.
            let late = u.wild && !green && if ns { phase < 0.45 } else { (0.9..0.95).contains(&phase) };
            let green = self.patrol.flow(n, ns).unwrap_or_else(|| {
                if late && gap < 1.0 && v > 3.0 {
                    u.sin = Sin::Red;
                }
                green || late
            });
            // Never stop inside the crossing: wait at the line until there is room behind it.
            let full = block.is_some_and(|b| b.1 < 1.5 && b.0 > gap - 2.0 && b.0 < gap + 11.0 + size * 2.0);
            if (!green || full) && v * v < 2.0 * HARD * gap.max(0.3) {
                want = want.min(within(gap - 0.3, 0.0));
                red |= gap < 4.0;
            }
        }

        // Past an accident the two directions take turns.
        if let Some(g) = self.patrol.gate(u.car.id, p, fwd, size) {
            want = want.min(7.0);
            if !g.go && v * v < 2.0 * HARD * g.gap.max(0.3) {
                want = want.min(within(g.gap - 0.3, 0.0));
                red |= g.gap < 4.0;
            } else if g.go && g.round && g.gap < 5.0 && u.pass <= 0.0 {
                let long = g.gap + size + 36.0;
                let way = lane_ahead(&u.path, p, long + 4.0);
                swing(&mut u.path, &way, LANE.at(class.unwrap_or(STREET) as usize) * 2.0, [g.gap.max(0.0), long]);
                u.pass = 9.0;
            }
        }

        // Something slow on an open road is overtaken while the other lane is clear.
        u.pass = (u.pass - dt).max(0.0);
        if u.pass <= 0.0
            && let Some((gap, lead, role, long)) = block
            && let Some(class) = class.filter(|c| *c >= COUNTRY)
            && role != Role::Police
            && u.car.kind != cars::BIKE
            && lead > 2.0
            && lead.max(pace) < u.limit * 0.74
            && v > lead.max(pace) * 0.9
            && (8.0..24.0).contains(&gap)
        {
            // It still has to gather speed at first.
            let lead = lead.max(pace);
            let quick = lerp(v.max(lead), u.limit * 1.2, 0.55);
            let need = (gap + size + long + 26.0) * quick / (quick - lead);
            let way = lane_ahead(&u.path, p, need);
            let f = u.car.forward().xz();
            let straight = way.last().is_some_and(|w| w.0 > need - 4.0) && way.iter().all(|w| w.2.dot(f) > 0.94);
            let open = [u.from, u.to].iter().all(|n| {
                let d = self.world.node(*n) - p;
                self.world.neighbours(*n).count() < 3 || d.dot(f) < 0.0 || d.len() > need + 20.0
            });
            let clear = !all.iter().any(|o| {
                let d = o.pos.xz() - p;
                let (on, off) = (d.dot(f), d.cross(f).abs());
                let beside = d.cross(f).signum() == (f.perp() * -1.0).cross(f).signum() && off > 1.6;
                !o.part_of(u.car.id)
                    && off < 9.0
                    && (beside && (-45.0..0.0).contains(&on)
                        || o.vel.xz().dot(f) < -0.5 && (0.0..need * 2.2).contains(&on)
                        || o.vel.xz().dot(f) >= -0.5 && (gap + size + long + 1.0..need).contains(&on))
            });
            if need < 190.0 && straight && open && clear {
                swing(&mut u.path, &way, LANE.at(class as usize) * 2.0, [0.0, need]);
                u.pass = need / quick + 1.0;
                #[cfg(feature = "probe")]
                {
                    self.passes += 1;
                }
            }
        }

        let jam = v < 0.5 && !red;
        u.stuck = if jam { u.stuck + dt } else { (u.stuck - dt * 3.0).max(0.0) };
        u.wait = if jam && yields { u.wait + dt } else { (u.wait - dt).max(0.0) };
        if u.stuck > 3.0 && u.stuck - dt <= 3.0 {
            u.car.horn = 0.5;
        }
        // An abandoned car in the lane is passed on the left once nobody comes the other way.
        if let Some((gap, lead, role, long)) = block
            && u.stuck > 2.5
            && lead < 0.3
            && !matches!(role, Role::Traffic | Role::Police)
        {
            let f = u.car.forward().xz();
            let clear = !all.iter().any(|o| {
                let d = o.pos.xz() - p;
                !o.part_of(u.car.id) && o.vel.xz().dot(f) < -1.0 && d.dot(f) > 0.0 && d.len() < 45.0
            });
            if clear {
                sidestep(&mut u.path, p, f, gap + size + 1.6, long);
                u.stuck = 0.0;
            }
        }
        if u.stuck > 14.0 {
            let f = u.car.forward().xz();
            let behind = all.iter().any(|o| {
                let d = o.pos.xz() - p;
                !o.part_of(u.car.id) && d.dot(f) < 0.0 && d.len() < size + o.len * 0.5 + 3.5
            });
            u.back = if behind { 0.0 } else { 1.1 };
            u.stuck = 7.0;
            u.lost += 1.0;
        }
        Self::pace(steer, v, want)
    }
    /// Steering towards the lane a short way ahead, and how far off the heading is.
    pub fn hold_lane(u: &Unit, v: f32) -> (f32, f32) {
        let p = u.car.pos.xz();
        let look = 3.4 + v.abs() * 0.42;
        let mut last = p;
        let mut aim = u.path.back().copied().unwrap_or(p);
        for q in &u.path {
            let (a, b) = ((last - p).len(), (*q - p).len());
            if b > look {
                aim = if a < look { last.lerp(*q, (look - a) / (b - a).max(0.01)) } else { *q };
                break;
            }
            last = *q;
        }
        let a = wrap_angle(yaw_of((aim - p).at(0.0)) - u.car.yaw);
        let base = SPECS.get(u.car.kind).map_or(2.6, |s| s.base);
        let angle = (2.0 * base * a.sin() / (aim - p).len().max(2.5)).atan();
        let limit = 0.62 / (1.0 + v.abs() * 0.052);
        ((angle / limit * 1.12).clamp(-1.0, 1.0), a.abs())
    }
    pub fn pace(steer: f32, v: f32, want: f32) -> Controls {
        let e = want - v;
        Controls { throttle: if e > 0.0 { (e * 0.35).clamp(0.05, 0.75) } else { 0.0 }, brake: if e < -0.25 { (-e * 0.36).clamp(0.05, 1.0) } else { f32::from(want < 0.2) }, steer, hand: false }
    }

    fn chase(&mut self, i: usize, all: &[Other], dt: f32) -> Controls {
        let goal = self.known;
        let hot = self.wanted > 0;
        let target_v = self.riding_car().map_or(self.me.vel, |c| c.car.vel);
        let on_foot = self.riding.is_none();
        let Some(u) = self.cars.get_mut(i) else { return Controls::default() };
        let p = u.car.pos.xz();
        let dist = (goal.xz() - p).len();
        u.car.siren = hot;
        u.think -= dt;
        let v = u.car.speed();
        if !hot {
            u.role = Role::Traffic;
            let n = road_node(&self.world, p);
            let m = self.world.neighbours(n).next().map_or(n, |x| x.0);
            u.path.clear();
            (u.from, u.to) = (m, n);
            return Controls { brake: 0.4, ..Controls::default() };
        }
        let close = if on_foot { if u.wait > 3.0 { 60.0 } else { 16.0 } } else { 9.0 };
        if u.crew > 0 && dist < close && target_v.len() < 3.0 {
            if v.abs() > 1.2 {
                return Controls { brake: 1.0, ..Controls::default() };
            }
            let (crew, at, right, y) = (u.crew, u.car.pos, u.car.right(), u.car.pos.y);
            u.crew = 0;
            u.rider = None;
            u.role = Role::Loose;
            let dress = if u.car.kind == cars::GENDARME { Dress::Gendarme } else { Dress::Police };
            audio::play(Snd::CarDoor, at, 0.8);
            for k in 0..crew {
                let side = if k % 2 == 0 { -1.5 } else { 1.5 };
                self.add_cop(at + right * side + UP * (y - at.y), dress);
            }
            return Controls { brake: 1.0, hand: true, ..Controls::default() };
        }
        let end = u.path.back().map_or(f32::MAX, |q| (*q - goal.xz()).len());
        let stale = u.path.len() < 4 || end > 45.0 + dist * 0.35;
        if u.think <= 0.0 && (stale || dist < 60.0) {
            u.think = 1.2;
            u.path.clear();
            let f = u.car.forward().xz();
            let near = road_node(&self.world, p + f * 10.0);
            let score = |n: usize| {
                let d = self.world.node(n) - p;
                d.len() - d.norm().dot(f) * 45.0
            };
            let from = self.world.neighbours(near).map(|n| n.0).chain([near]).min_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(near);
            let to = road_node(&self.world, goal.xz() + target_v.xz() * 1.2);
            let o = u.car.pos + UP * 1.2;
            let open = dist < 60.0 && ray(&self.streamer, o, (goal + UP - o).norm(), dist - 1.0).is_none();
            if !open {
                u.path.push_back(self.world.node(from));
                for w in route(&self.world, from, to).windows(2).take(40) {
                    if let Some((t, _)) = track(&self.world, w.at(0), w.at(1), |c| HALF_W.at(c as usize) * 0.35, 5.0) {
                        u.path.extend(t);
                    }
                }
            }
        }
        let f = u.car.forward().xz();
        while u.path.front().is_some_and(|q| (*q - p).len() < 7.0 || ((*q - p).dot(f) < 0.0 && (*q - p).len() < 16.0)) {
            u.path.pop_front();
        }
        if u.path.is_empty() {
            u.path.push_back(goal.xz() + target_v.xz() * 0.35);
        }
        let (mut steer, bend, behind) = Self::follow(u, v);
        let look = 10.0 + v.abs() * 0.9;
        for o in all.iter().filter(|c| c.id != u.car.id && c.role != Role::Player) {
            let d = o.pos - u.car.pos;
            let (z, x) = (d.dot(u.car.forward()), d.dot(u.car.right()));
            if z > 0.0 && z < look && x.abs() < 2.3 {
                let side = if x.abs() < 0.4 { if o.id & 1 == 0 { -1.0 } else { 1.0 } } else { -x.signum() };
                steer = (steer + side * 0.8 * (1.0 - z / look)).clamp(-1.0, 1.0);
            }
        }
        if u.back > 0.0 {
            u.back -= dt;
            return Controls { throttle: -1.0, steer: -steer, ..Controls::default() };
        }
        u.stuck = if v.abs() < 0.8 { u.stuck + dt } else { 0.0 };
        let sight = u.car.pos - self.cam.t;
        let seen = sight.len() < 45.0 || (sight.dot(self.cam.z) < 0.0 && ray(&self.streamer, self.cam.t, sight.norm(), sight.len() - 3.0).is_none());
        if !seen && v.abs() < 7.0 && u.path.len() > 6 {
            u.lost += dt;
            if u.lost > 1.5 {
                let next =
                    u.path.iter().zip(u.path.iter().skip(1)).find(|(q, _)| (**q - p).len() > 14.0 && all.iter().all(|c| c.id == u.car.id || (c.pos.xz() - **q).len() > 7.0)).map(|(a, b)| (*a, *b));
                if let Some((q, n)) = next {
                    u.lost = 0.0;
                    u.car.pos = q.at(self.world.height(q).max(SEA) + 0.05);
                    u.car.yaw = yaw_of((n - q).at(0.0));
                    u.car.vel = heading(u.car.yaw) * 12.0;
                    u.stuck = 0.0;
                    u.back = 0.0;
                }
            }
        } else {
            u.lost = 0.0;
        }
        if u.stuck > 1.4 || (behind && v.abs() < 5.0) {
            u.stuck = 0.0;
            u.back = 1.1;
            u.wait += 1.1;
        }
        let top = SPECS.get(u.car.kind).map_or(40.0, |s| s.top) * 0.82;
        let want = (5.0 + 20.0 / (bend * 2.0 + 0.08)).min(top).min(if dist < 30.0 { target_v.len() + 7.0 } else { 90.0 });
        let e = want - v;
        Controls { throttle: if e > 0.0 { (e * 0.5).min(1.0) } else { 0.0 }, brake: if e < -2.0 { (-e * 0.14).min(1.0) } else { 0.0 }, steer, hand: false }
    }

    pub fn add_cop(&mut self, at: V3, dress: Dress) {
        let id = self.next_id();
        let seed = self.rng.u32();
        let mut p = Person::new(id, dress, seed, at, self.bodies.len());
        p.mind = Mind::Cop;
        p.weapon = if self.wanted >= 4 { 5 } else { 1 };
        p.hp = 130.0;
        p.timer = 120.0;
        self.people.push(p);
    }

    pub fn police(&mut self, dt: f32) {
        self.heat = (self.heat - dt * 0.004).max(0.0);
        if self.wanted == 0 {
            return;
        }
        let me = self.me.pos;
        let units = self.cars.iter().filter(|c| c.role == Role::Police).count();
        let cops = self.people.iter().filter(|p| p.mind == Mind::Cop && p.alive()).count();
        let want = [0, 1, 2, 3, 5, 6].at(self.wanted as usize);
        self.dispatch -= dt;
        if self.dispatch <= 0.0 && units < want && cops < 2 + want * 2 {
            self.dispatch = 5.0 - f32::from(self.wanted) * 0.6;
            if let Some((a, b, p)) = self.pick_edge(95.0, 170.0, 2) {
                let ahead = (self.world.node(b) - self.world.node(a)).dot(me.xz() - p) > 0.0;
                let (a, b) = if ahead { (a, b) } else { (b, a) };
                let (i, j) = World::cell_of(p);
                let city = crate::world::is_city(self.world.owner.at(ci(i, j)));
                let kind = if city { cars::POLICE } else { cars::GENDARME };
                let yaw = yaw_of((self.world.node(b) - self.world.node(a)).at(0.0));
                let seed = self.rng.u32();
                let k = self.add_car(kind, p.at(0.0), yaw, Role::Police, seed);
                if let Some(u) = self.cars.get_mut(k) {
                    u.rider = Some(Rider { dress: if city { Dress::Police } else { Dress::Gendarme }, seed });
                    u.crew = 2;
                    u.car.rpm = 1500.0;
                    u.car.lights = true;
                }
            }
        }
        self.look_timer -= dt;
        if self.look_timer <= 0.0 {
            self.look_timer = 0.4;
            let eye = me + UP * 1.4;
            let mut eyes: Vec<V3> = self.people.iter().filter(|p| p.mind == Mind::Cop && p.alive()).map(|p| p.pos + UP * 1.6).collect();
            eyes.extend(self.cars.iter().filter(|c| c.role == Role::Police).map(|c| c.car.pos + UP * 1.3));
            let hidden = self.room.is_some();
            let seen = !hidden
                && eyes.iter().any(|e| {
                    let d = eye - *e;
                    let l = d.len();
                    l < 75.0 && ray(&self.streamer, *e, d.norm(), l - 0.5).is_none()
                });
            if seen {
                self.known = me;
                self.unseen = 0.0;
            } else {
                self.unseen += 0.4;
            }
        }
        if self.unseen > 14.0 + f32::from(self.wanted) * 7.0 {
            self.clear_wanted(true);
        }
    }

    pub fn think(&mut self, dt: f32) {
        let me = self.me.pos;
        let my_v = self.riding_car().map_or(self.me.vel, |c| c.car.vel);
        let threat: Vec<(V3, V3, f32, f32)> = self.cars.iter().filter(|c| c.car.vel.len2() > 2.0).filter_map(|c| SPECS.get(c.car.kind).map(|s| (c.car.pos, c.car.vel, s.w * 0.5, s.l * 0.5))).collect();
        let mut shots: Vec<(V3, V3, usize, u32)> = Vec::new();
        let mut arrested = false;
        let down = self.me.hp <= 0.0;
        for p in &mut self.people {
            p.emote();
        }
        for i in 0..self.people.len() {
            let Some(p) = self.people.get(i) else { break };
            if matches!(p.mind, Mind::Mate | Mind::Courier | Mind::Brawl | Mind::Warden | Mind::Loader) {
                continue;
            }
            if p.inside {
                if let Some(p) = self.people.get_mut(i) {
                    if !p.tenant || p.vel == V3::default() {
                        p.anim.step(V2::default(), dt);
                    }
                    p.anim.look = (wrap_angle(yaw_of(me - p.pos) - p.yaw)).clamp(-1.0, 1.0);
                    if p.mind == Mind::Keeper && p.heed <= 0.0 {
                        p.anim.pull = approach(p.anim.pull, 0.0, dt * 3.0);
                    }
                }
                continue;
            }
            if matches!(p.mind, Mind::Bask | Mind::Bathe) {
                let scare = self.scare;
                if let Some(p) = self.people.get_mut(i) {
                    if p.mind == Mind::Bathe {
                        p.bathe(scare, dt);
                    } else {
                        p.anim.step(V2::default(), dt);
                    }
                }
                continue;
            }
            if matches!(p.mind, Mind::Act | Mind::Crew) {
                let pace = self.office.walks(p);
                if let Some(p) = self.people.get_mut(i) {
                    p.anim.step(v2(0.0, pace), dt);
                }
                continue;
            }
            if p.mind == Mind::Dead {
                if let Some(p) = self.people.get_mut(i) {
                    p.timer -= dt;
                    p.anim.swim = approach(p.anim.swim, 0.0, dt);
                    p.anim.fall = approach(p.anim.fall, 1.0, dt * 2.1);
                    p.vel = p.vel * (1.0 - (dt * 2.4).min(1.0));
                    p.pos += p.vel * dt;
                    let g = self.world.ground_by(p.pos).0;
                    p.vel.y = if p.pos.y > g { p.vel.y - 9.8 * dt } else { 0.0 };
                    p.pos.y = p.pos.y.max(g);
                    p.anim.step(V2::default(), dt);
                    p.anim.aim = 0.0;
                }
                continue;
            }
            let (from, to, side, mind) = (p.from, p.to, p.side, p.mind);
            if matches!(mind, Mind::Walk | Mind::Flee) && p.path.len() < 2 {
                let next = self.choose(from, to, ALLEY).unwrap_or(from);
                let t = track(&self.world, to, next, |c| side * (HALF_W.at(c as usize) + WALK_W.at(c as usize).max(1.4) * 0.55), 6.0);
                if let (Some(p), Some((t, _))) = (self.people.get_mut(i), t) {
                    p.path.extend(t);
                    (p.from, p.to) = (to, next);
                }
            }
            let refresh = (self.tick as usize + i).is_multiple_of(6);
            let Some(p) = self.people.get_mut(i) else { break };
            p.cool -= dt;
            p.timer -= dt;
            let here = p.pos.xz();
            let gap = (me - p.pos).len();
            let mut go = V2::default();
            let mut face = None;
            let mut aim = 0.0;
            match p.mind {
                Mind::Walk | Mind::Pupil => {
                    while p.path.front().is_some_and(|q| (*q - here).len() < 1.0) {
                        p.path.pop_front();
                    }
                    if let Some(q) = p.path.front() {
                        go = (*q - here).norm() * p.pace;
                    }
                    // Nobody steps out in front of a car that is about to pass.
                    let wait = threat.iter().any(|(c, v, w, l)| {
                        let (d, f) = ((p.pos - *c).xz(), v.xz().norm());
                        let (z, x) = (d.dot(f), d.dot(f.perp()));
                        (-l - 0.5..l + v.len() * 1.6).contains(&z) && (w + 0.35..w + 1.8).contains(&x.abs()) && go.dot(f.perp()) * x.signum() < -0.3
                    });
                    if wait {
                        go = V2::default();
                    }
                    if let Some((c, v, ..)) = threat.iter().find(|(c, v, w, l)| {
                        let d = (p.pos - *c).xz();
                        let f = v.xz().norm();
                        let z = d.dot(f);
                        z > 0.0 && z < l + v.len() * 1.1 && (d - f * z).len() < w + 0.4
                    }) {
                        let n = v.xz().norm().perp();
                        go = n * (4.2 * (p.pos - *c).xz().dot(n).signum());
                    }
                }
                Mind::Stand => {
                    if p.timer < 0.0 {
                        p.mind = Mind::Walk;
                        p.anim.phone = 0.0;
                    }
                }
                Mind::Flee => {
                    p.anim.phone = 0.0;
                    p.anim.fear = approach(p.anim.fear, f32::from(gap < 9.0 && p.pace < 1.3), dt * 3.0);
                    if p.anim.fear < 0.5 {
                        while p.path.front().is_some_and(|q| (*q - here).len() < 1.6) {
                            p.path.pop_front();
                        }
                        go = (here - self.scare.xz()).norm() * 2.0;
                        if let Some(q) = p.path.front() {
                            go += (*q - here).norm() * 3.0;
                        }
                        go = go.norm() * (3.6 + p.pace);
                    }
                    if p.timer < 0.0 {
                        p.mind = Mind::Walk;
                        p.anim.fear = 0.0;
                    }
                }
                Mind::Fare => {
                    face = Some(me - p.pos);
                    if gap < 14.0 && my_v.len() < 1.0 && gap > 1.8 {
                        go = (me - p.pos).xz().norm() * 2.2;
                    }
                }
                Mind::Cop | Mind::Foe => {
                    let cop = p.mind == Mind::Cop;
                    let target = if cop { self.known } else { me };
                    let d = target - p.pos;
                    let l = d.xz().len();
                    if refresh {
                        let o = p.pos + UP * 1.55;
                        let t = me + UP * 1.2 - o;
                        p.sees = self.room.is_none() && t.len() < 80.0 && ray(&self.streamer, o, t.norm(), t.len() - 0.6).is_none();
                    }
                    if cop && self.wanted == 0 {
                        p.mind = Mind::Walk;
                        (p.from, p.to) = (road_node(&self.world, here), road_node(&self.world, here));
                        p.path.clear();
                        p.weapon = 0;
                        p.anim.hold = Hold::None;
                    } else if cop && self.wanted == 1 {
                        if l > 1.3 {
                            go = d.xz().norm() * if l > 7.0 { 5.4 } else { 4.2 };
                        }
                        arrested |= l < 1.7 && my_v.len() < 2.2 && self.room.is_none() && !down && d.y.abs() < 1.5;
                        face = Some(d);
                    } else {
                        let wep = weapons::ALL.get(p.weapon).copied().unwrap_or(weapons::ALL[1]);
                        p.anim.hold = if wep.long { Hold::Long } else { Hold::Pistol };
                        let reach = if wep.long { 34.0 } else { 19.0 };
                        if cop || gap < 65.0 || p.hp < 100.0 {
                            if !p.sees || l > reach {
                                go = d.xz().norm() * 4.4;
                            } else {
                                aim = 1.0;
                                face = Some(me - p.pos);
                                go = d.xz().norm().perp() * ((self.age * 0.6 + p.anim.seed * 9.0).sin() * 1.1);
                                if p.cool < 0.0 && p.anim.aim > 0.85 && !down {
                                    p.cool = wep.gap.max(0.16) + if (self.rng.u32() & 3) == 0 { 1.4 } else { 0.22 };
                                    let o = p.pos + UP * 1.45 + heading(p.yaw) * 0.6;
                                    let miss = 0.03 + my_v.len() * 0.006 + if cop { 0.012 } else { 0.02 };
                                    let t = (me + UP * 1.1 - o).norm() + v3(self.rng.range(-miss, miss), self.rng.range(-miss, miss), self.rng.range(-miss, miss));
                                    p.anim.recoil = wep.kick;
                                    shots.push((o, t.norm(), p.weapon, p.id));
                                }
                            }
                            p.anim.pitch = (me.y - p.pos.y).atan2(gap.max(1.0));
                        }
                    }
                }
                Mind::Queue => {
                    while p.path.front().is_some_and(|q| (*q - here).len() < 0.3) {
                        p.path.pop_front();
                    }
                    match p.path.front() {
                        Some(q) => go = (*q - here).norm() * p.pace.min(1.4),
                        None => face = p.turn.map(heading),
                    }
                }
                Mind::Reap => {
                    while p.path.front().is_some_and(|q| (*q - here).len() < 0.35) {
                        p.path.pop_front();
                    }
                    if let Some(q) = p.path.front() {
                        go = (*q - here).norm() * 1.25;
                    }
                }
                Mind::Keeper | Mind::Act | Mind::Mate | Mind::Brawl | Mind::Bask | Mind::Bathe | Mind::Crew | Mind::Courier | Mind::Warden | Mind::Loader | Mind::Dead => {}
            }
            if p.heed > 0.0 {
                (p.heed, go, face) = (p.heed - dt, V2::default(), Some(me - p.pos));
                p.anim.phone = approach(p.anim.phone, 0.0, dt * 4.0);
            } else {
                p.anim.pull = approach(p.anim.pull, 0.0, dt * 3.0);
            }
            p.anim.aim = approach(p.anim.aim, aim, dt * 5.0);
            p.vel = p.vel.lerp(go.at(0.0), 1.0 - (-8.0 * dt).exp());
            let speed = p.vel.xz().len();
            let want = face.or((speed > 0.2).then_some(p.vel)).map_or(p.yaw, yaw_of);
            p.yaw = wrap_angle(p.yaw + wrap_angle(want - p.yaw) * (1.0 - (-9.0 * dt).exp()));
            let mut q = p.pos + p.vel * dt;
            if refresh || speed > 3.0 {
                q = slide(&self.streamer, q, 0.28, 1.7);
                p.ground = tread(&self.streamer, q).unwrap_or(f32::MIN).max(self.world.ground_by(q).0);
            }
            q.y = damp(p.pos.y, p.ground, 14.0, dt);
            p.pos = q;
            let (f, r) = (heading(p.yaw), v3(p.yaw.cos(), 0.0, p.yaw.sin()));
            let local = v2(p.vel.dot(r), p.vel.dot(f));
            p.anim.step(local, dt);
        }
        for (o, d, w, id) in shots {
            self.shoot(o, d, w, id);
        }
        if arrested && self.riding.is_none() {
            self.hold += dt;
            if self.hold > 1.3 {
                self.busted();
            }
        } else {
            self.hold = 0.0;
        }
    }

    /// Runs cars into people.
    pub fn trample(&mut self) {
        let mut hits = Vec::new();
        for c in &self.cars {
            let v = c.car.vel.len();
            if v < 0.4 {
                continue;
            }
            let Some(s) = SPECS.get(c.car.kind) else { continue };
            // The trailers of other drivers cut corners, but never over anybody.
            let ours = c.tow.as_ref().is_some_and(|t| Some(t.by) == self.riding);
            if c.tow.is_some() && !ours {
                continue;
            }
            for p in self.people.iter().filter(|p| !p.inside && p.anim.fall < 0.4) {
                if (p.pos - c.car.pos).xz().len2() < s.l * s.l * 0.5
                    && let Some(d) = c.car.contains(s, p.pos, 0.22)
                {
                    hits.push((p.id, d, c.car.vel, c.role == Role::Player || ours, (s.mass / 700.0).clamp(0.25, 1.0)));
                }
            }
        }
        for (id, d, v, mine, weight) in hits {
            let Some(p) = self.people.iter_mut().find(|p| p.id == id) else { continue };
            p.pos += d;
            if p.dress == Dress::Pupil {
                continue;
            }
            let speed = v.len();
            if speed > 4.0 && p.alive() {
                p.vel = v * 0.75 + UP * (speed * 0.22).min(4.0);
                let at = p.pos;
                audio::play(Snd::Punch, at, 1.0);
                self.hurt(id, speed * speed * 0.9 * weight, v.norm(), mine);
            }
        }
    }

    pub fn alarm(&mut self, at: V3, reach: f32) {
        self.scare = at;
        self.hush_school(at, reach);
        let w = self.world.clone();
        for p in &mut self.people {
            if p.mind == Mind::Bathe && (p.pos - at).len() < reach {
                p.timer = 12.0;
            }
            if matches!(p.mind, Mind::Walk | Mind::Stand | Mind::Queue | Mind::Flee | Mind::Reap | Mind::Bask | Mind::Crew | Mind::Courier | Mind::Loader)
                && !p.inside
                && p.dress != Dress::Pupil
                && (p.pos - at).len() < reach
            {
                if p.mind == Mind::Courier {
                    p.drop_tools(&w);
                }
                p.anim.carry = if p.mind == Mind::Loader { 0.0 } else { p.anim.carry };
                if matches!(p.mind, Mind::Bask | Mind::Crew) {
                    (p.anim.crouch, p.anim.phone) = (0.0, 0.0);
                    p.leave_towel(&w);
                }
                if p.mind == Mind::Reap {
                    p.drop_tools(&self.world);
                }
                p.mind = Mind::Flee;
                p.timer = 9.0 + p.anim.seed * 9.0;
            }
        }
    }
    pub fn goal_mark(&self) -> Option<Mark> {
        self.marks.iter().find(|m| m.kind != crate::game::MarkKind::Home).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the inner wheels of a trailer cut into the pavement on a right turn between two avenues.
    fn cut(rig: bool) -> f32 {
        let (d1, d2) = (v2(1.0, 0.0), v2(1.0, 0.0).perp());
        let lane = |d: V2, a: i32, b: i32| (a..=b).map(|s| d * (s as f32 * 6.0) + d.perp() * LANE[3]).collect::<Vec<_>>();
        let mut path: VecDeque<V2> = lane(d1, -10, -2).into();
        join(&mut path, &lane(d2, 2, 10), rig);
        let (mut axle, mut worst) = (v2(-68.0, 0.0) + d1.perp() * LANE[3], f32::MIN);
        for w in path.make_contiguous().windows(2) {
            for k in 0..40 {
                let hook = w.at(0).lerp(w.at(1), k as f32 / 40.0);
                let f = (hook - axle).norm();
                axle = hook - f * 7.9;
                let q = axle + f.perp() * 1.25;
                worst = worst.max((-q.dot(d1) - HALF_W[3]).min(q.dot(d2) - HALF_W[3]));
            }
        }
        worst
    }
    #[test]
    fn rigs_turn_wide_enough_to_keep_off_the_pavement() {
        println!("cut {:.2} plain {:.2}", cut(true), cut(false));
        assert!(cut(true) < cut(false) - 0.5 && cut(true) < 0.35);
    }
}
