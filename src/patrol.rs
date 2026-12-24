//! Traffic police in the cities and traffic gendarmes outside them: checkpoints, drivers pulled over, junctions, match days and accidents.
//! None of it ever binds Selim.
use crate::agents::{Mind, Person, Rider, Role, Unit, lane_ahead, overlap, pace_of, road, swing, track};
use crate::audio::{self, Snd};
use crate::cars::{self, SPECS};
use crate::game::Game;
use crate::league::{self, Phase};
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::people::{Anim, Dress};
use crate::phys::{Car, slide, tread};
use crate::render::Object;
use crate::tex;
use crate::wear::script;
use crate::world::{AVENUE, COUNTRY, HALF_W, HIGHWAY, LANE, STREET, World, ci, ni, node_ij};
use std::collections::VecDeque;
use std::rc::Rc;

/// Teams at work around Selim at any time, of which one at most is a checkpoint.
const TEAMS: usize = 2;
const PACE: f32 = 1.45;
/// Where a driver is called in, the taper before it, and where traffic waits at an accident; metres along the lane.
const BAY: f32 = 4.0;
const LINES: [f32; 2] = [20.0, 18.0];
/// Health below which a car leaves on the hook.
const WRECK: f32 = 42.0;
/// Longest anybody waits for a vehicle or a walk before the work goes on without.
const LOST: f32 = 70.0;
const LIME: [u8; 4] = [196, 214, 40, 200];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Duty {
    Check,
    Junction,
    Match,
    Roam,
    Crash,
    /// On the way to Selim, or beside him, while his car will not start.
    Help,
}
/// What a driver was seen doing.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Sin {
    #[default]
    None,
    Speed,
    Red,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Deed {
    Fine,
    Papers,
    Treat,
    Hook,
    Cones,
    Sweep,
    Help,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Go,
    Work,
    Back,
}
struct Cone {
    pos: V3,
    vel: V3,
    tip: V3,
    fall: f32,
}
/// Somebody on duty and the spot they return to.
struct Post {
    id: u32,
    spot: V2,
    yaw: f32,
}
struct Job {
    id: u32,
    way: Vec<V2>,
    at: usize,
    stage: Stage,
    wait: f32,
    clock: f32,
    deed: Deed,
    /// Vehicle they came in, if they get back into it.
    ride: u32,
}
/// A place at the roadside that a vehicle is making for.
struct Halt {
    car: u32,
    stand: V2,
    along: V2,
    out: f32,
    turned: bool,
    /// Passes the wreck on the other side first.
    round: bool,
    there: bool,
    plan: VecDeque<usize>,
    age: f32,
}
struct Stop {
    car: u32,
    /// The patrol vehicle behind it, or none at a checkpoint.
    chaser: u32,
    officer: u32,
    sin: Sin,
    begun: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Come,
    Cones,
    Medic,
    Treat,
    Tow,
    Couple,
    Hook,
    Sweep,
}
struct Case {
    step: Step,
    wait: f32,
    clock: f32,
    wrecks: Vec<u32>,
    driver: u32,
    helper: u32,
}
pub struct Team {
    pub duty: Duty,
    city: bool,
    at: V2,
    along: V2,
    node: usize,
    cars: Vec<u32>,
    crew: Vec<Post>,
    cones: Vec<Cone>,
    boards: Vec<Xf>,
    clock: f32,
    age: f32,
    /// Whether the lane is closed here and traffic takes turns.
    shut: bool,
    /// An ambulance or tow truck needs the open lane, and whether it is empty.
    hold: bool,
    empty: bool,
    case: Option<Case>,
}
impl Team {
    fn new(duty: Duty, city: bool, at: V2, along: V2) -> Self {
        Self {
            duty,
            city,
            at,
            along,
            node: usize::MAX,
            cars: Vec::new(),
            crew: Vec::new(),
            cones: Vec::new(),
            boards: Vec::new(),
            clock: 0.0,
            age: 0.0,
            shut: false,
            hold: false,
            empty: true,
            case: None,
        }
    }
    /// Whose turn it is: the closed lane, the open one, or nobody's.
    fn turn(&self) -> Option<bool> {
        match self.clock.rem_euclid(26.0) {
            t if t < 8.0 => Some(true),
            t if (13.0..21.0).contains(&t) => Some(false),
            _ => None,
        }
    }
    /// The same at a junction: north and south, east and west, or nobody.
    fn flow(&self) -> Option<bool> {
        match self.clock.rem_euclid(24.0) {
            t if t < 9.5 => Some(true),
            t if (12.0..21.5).contains(&t) => Some(false),
            _ => None,
        }
    }
}
struct Kit {
    cone: Shared,
    board: Shared,
    baton: Shared,
    marks: [Shared; 5],
    lamps: [[Shared; 2]; 3],
}
#[derive(Default)]
pub struct Patrol {
    pub teams: Vec<Team>,
    stop: Option<Stop>,
    halts: Vec<Halt>,
    jobs: Vec<Job>,
    /// Vehicles pulling out again, and for how long.
    off: Vec<(u32, f32)>,
    /// A tow truck and what hangs behind it.
    hook: Option<(u32, u32)>,
    crash: Option<(V2, Vec<u32>, f32)>,
    next: f32,
    stranded: f32,
    /// Drivers fined and checked so far.
    pub fines: u32,
    pub checks: u32,
    kit: Option<Rc<Kit>>,
}
/// Where both hands are during a signal, if one is given.
type Signal = Option<[V3; 2]>;
/// What the lane ahead asks of a driver near an accident.
pub struct Gate {
    pub gap: f32,
    pub go: bool,
    pub round: bool,
}
impl Patrol {
    /// Officers at a junction overrule its lights.
    pub fn flow(&self, node: usize, ns: bool) -> Option<bool> {
        let t = self.teams.iter().find(|t| t.node == node && matches!(t.duty, Duty::Junction | Duty::Match) && !t.crew.is_empty())?;
        Some(t.flow() == Some(ns))
    }
    pub fn gate(&self, id: u32, p: V2, f: V2, size: f32) -> Option<Gate> {
        if self.hook.is_some_and(|h| h.0 == id) {
            return None;
        }
        let called = self.halts.iter().any(|h| h.car == id);
        let t = self.teams.iter().find(|t| t.shut && (t.at - p).len() < 75.0)?;
        let (s, side) = ((p - t.at).dot(t.along), (p - t.at).cross(t.along).abs());
        let with = f.dot(t.along);
        if side > 8.5 || with.abs() < 0.8 {
            return None;
        }
        let same = with > 0.0;
        let gap = if same { -LINES[0] - s } else { s - LINES[1] } - size;
        // Whoever queues in front of an ambulance goes first.
        let turn = if called || t.hold { same && t.hold && t.empty } else { t.turn() == Some(same) };
        (gap > -36.0).then(|| Gate { gap, go: turn || gap < -1.2, round: same && !called && gap > -1.2 })
    }
    /// Metres per second allowed past a checkpoint.
    pub fn slow(&self, p: V2) -> f32 {
        if self.teams.iter().any(|t| t.duty == Duty::Check && (t.at - p).len() < 26.0) { 7.5 } else { f32::MAX }
    }
    /// Kerbs nobody parks at while a team is there.
    pub fn keeps(&self, p: V2) -> bool {
        self.teams.iter().any(|t| t.duty != Duty::Roam && (t.at - p).len() < 30.0)
    }
    pub fn leaving(&self, id: u32) -> bool {
        self.off.iter().any(|o| o.0 == id)
    }
    /// The next corner on the way to a call.
    pub fn escort(&mut self, w: &World, id: u32, to: usize) -> Option<usize> {
        let plan = &mut self.halts.iter_mut().find(|h| h.car == id)?.plan;
        while plan.front() == Some(&to) {
            plan.pop_front();
        }
        plan.front().copied().filter(|n| w.neighbours(to).any(|x| x.0 == *n))
    }
    /// Metres to where somebody called in is to stand.
    pub fn berth(&mut self, u: &mut Unit) -> Option<f32> {
        let h = self.halts.iter_mut().find(|h| h.car == u.car.id)?;
        let p = u.car.pos.xz();
        let gap = (h.stand - p).dot(h.along);
        let reach = if h.round { 64.0 } else { 44.0 };
        if u.car.forward().xz().dot(h.along) < 0.75 || (h.stand - p).cross(h.along).abs() > 9.0 || !(-7.0..reach).contains(&gap) {
            return None;
        }
        if !h.turned && gap > 15.0 {
            let way = lane_ahead(&u.path, p, gap + 26.0);
            if h.round {
                swing(&mut u.path, &way, h.out, [(gap - 36.0).max(0.0), gap]);
            } else if h.out > 0.1 {
                swing(&mut u.path, &way, -h.out, [(gap - 17.0).max(0.0), gap + 18.0]);
            }
            h.turned = true;
        }
        Some(gap)
    }
    /// Notes a hard knock between vehicles; a team is sent once the dust has settled.
    pub fn knock(&mut self, at: V2, id: u32, v: f32) {
        if v < 7.5 || self.teams.iter().any(|t| t.duty == Duty::Crash && (t.at - at).len() < 60.0) {
            return;
        }
        match &mut self.crash {
            Some((p, ids, _)) if (*p - at).len() < 14.0 => {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            Some(_) => {}
            None => self.crash = Some((at, vec![id], 7.0)),
        }
    }
}
/// Traffic teams of the city and of the country, the ambulance crew and the tow truck driver.
pub fn on_duty(d: Dress) -> bool {
    matches!(d, Dress::Warden | Dress::Ranger)
}
fn dress(city: bool) -> Dress {
    if city { Dress::Warden } else { Dress::Ranger }
}
fn vehicle(city: bool) -> usize {
    if city { cars::POLICE } else { cars::GENDARME }
}
fn colour(c: u32, g: f32) -> [f32; 4] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, g]
}
fn long(kind: usize) -> f32 {
    SPECS.get(kind).map_or(4.4, |s| s.l)
}
/// The point `s` metres from the middle of a stretch and `out` to the right of its centre line.
fn off(at: V2, along: V2, s: f32, out: f32) -> V2 {
    at + along * s + along.perp() * out
}
/// How far from the centre line a car stands when it is off the lane.
fn verge(class: u8) -> f32 {
    let half = HALF_W.at(class as usize);
    if class >= COUNTRY { half + 0.75 } else { half - 1.1 }
}
fn arms(left: V3, right: V3) -> [V3; 2] {
    [left, right]
}
const REST: [V3; 2] = [v3(-0.24, 0.84, -0.06), v3(0.24, 0.84, -0.06)];
/// Both arms out: whoever is in front and behind waits, and the hand calls the others on.
fn conduct(t: f32) -> [V3; 2] {
    let k = smooth(0.1, 0.9, (t * 1.6).sin() * 0.5 + 0.5) * f32::from((t * 0.31).fract() < 0.6);
    arms(v3(-0.76, 1.44, -0.05), v3(0.76, 1.44, -0.05).lerp(v3(0.34, 1.74, -0.16), k))
}
fn halted() -> [V3; 2] {
    arms(REST[0], v3(0.24, 2.06, -0.12))
}
/// The forearm sweeps traffic past.
fn beckon(t: f32) -> [V3; 2] {
    let (s, c) = (t * 4.2).sin_cos();
    arms(REST[0], v3(0.42 + 0.24 * s, 1.24 + 0.12 * c, -0.42 + 0.1 * s))
}
/// One palm up, the other hand showing where to stop.
fn summons() -> [V3; 2] {
    arms(v3(-0.68, 1.22, -0.24), v3(0.26, 1.7, -0.42))
}
impl Anim {
    fn signal_with(&mut self, to: Signal, dt: f32) {
        self.signal = approach(self.signal, f32::from(to.is_some()), dt * 3.0);
        if let Some(to) = to {
            let k = 1.0 - (-9.0 * dt).exp();
            self.hands = [self.hands[0].lerp(to[0], k), self.hands[1].lerp(to[1], k)];
        }
    }
}

impl Game {
    fn enlist(&mut self, dress: Dress, seed: u32, at: V2, yaw: f32) -> u32 {
        let id = self.next_id();
        let at = at.at(self.world.ground(at).0);
        let mut p = Person::new(id, dress, seed, at, self.bodies.len());
        (p.mind, p.yaw, p.ground) = (Mind::Warden, yaw, at.y);
        p.anim.hands = REST;
        self.people.push(p);
        id
    }
    fn warden(&mut self, id: u32) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| p.id == id && p.mind == Mind::Warden)
    }
    fn unit(&mut self, id: u32) -> Option<&mut Unit> {
        self.cars.iter_mut().find(|u| u.car.id == id)
    }
    /// Walks somebody on duty towards a goal, or lets them stand facing `rest`; true once there.
    pub fn pace_to(&mut self, id: u32, mind: Mind, goal: Option<V2>, rest: Option<f32>, dt: f32) -> bool {
        let me = self.me.pos;
        let Some(p) = self.people.iter_mut().find(|p| p.id == id && p.mind == mind) else { return false };
        let to = goal.map_or(V2::default(), |g| g - p.pos.xz());
        let go = if to.len() > 0.25 { to.norm() * PACE } else { V2::default() };
        p.vel = p.vel.lerp(go.at(0.0), 1.0 - (-8.0 * dt).exp());
        let near = (me - p.pos).xz();
        let want = if p.vel.xz().len() > 0.3 {
            yaw_of(p.vel)
        } else if let Some(y) = rest {
            y
        } else if near.len() < 3.0 {
            yaw_of(near.at(0.0))
        } else {
            p.yaw
        };
        p.yaw = wrap_angle(p.yaw + wrap_angle(want - p.yaw) * (1.0 - (-7.0 * dt).exp()));
        let (f, r) = (heading(p.yaw), v3(p.yaw.cos(), 0.0, p.yaw.sin()));
        p.anim.step(v2(p.vel.dot(r), p.vel.dot(f)), dt);
        if goal.is_none() && p.vel.len2() < 1e-4 {
            return false;
        }
        let (y, q) = (p.pos.y, p.pos + p.vel * dt);
        let mut q = slide(&self.streamer, q, 0.24, 1.7);
        let step = tread(&self.streamer, q).unwrap_or(f32::MIN);
        q.y = damp(y, self.world.ground(q.xz()).0.max(step), 14.0, dt);
        if let Some(p) = self.people.iter_mut().find(|p| p.id == id) {
            (p.pos, p.ground) = (q, q.y);
        }
        goal.is_some_and(|g| (g - q.xz()).len() < 0.35)
    }
    fn in_city(&self, p: V2) -> bool {
        let (i, j) = World::cell_of(p);
        (1..=3).contains(&self.world.owner.at(ci(i, j)))
    }
    /// A vehicle of theirs standing at the roadside, in place of whatever was parked there.
    fn post_vehicle(&mut self, kind: usize, at: V2, yaw: f32, city: bool) -> u32 {
        self.cars.retain(|c| c.role != Role::Parked || c.touched || !overlap(kind, at.at(0.0), yaw, &c.car));
        let seed = self.rng.u32();
        let n = self.add_car(kind, at.at(0.0), yaw, Role::Loose, seed);
        let Some(u) = self.cars.get_mut(n) else { return 0 };
        outfit(u, city);
        u.blink = kind != cars::MOTO;
        u.car.id
    }
    /// A straight stretch between two corners, out of sight for now: its middle, direction, class and length.
    fn working_stretch(&mut self, [near, far]: [f32; 2], city: bool) -> Option<(V2, V2, u8, f32)> {
        let (a, b, _) = self.pick_edge(near, far, STREET)?;
        let (mid, along, class, len) = measure(&self.world, a, b)?;
        let fits = if city { class <= AVENUE } else { class == COUNTRY || class == HIGHWAY };
        (fits && self.in_city(mid) == city).then_some((mid, along, class, len))
    }
    fn open(&self, p: V2, r: f32) -> bool {
        let q = p.at(self.world.height(p) + 0.05);
        (slide(&self.streamer, q, r, 1.4) - q).len() < 0.02
    }
    fn cone(&self, p: V2) -> Cone {
        Cone { pos: p.at(self.world.ground(p).0), vel: V3::default(), tip: UP, fall: 0.0 }
    }
    fn board_at(&self, p: V2, along: V2) -> Xf {
        Xf::yaw(yaw_of(along.at(0.0)), p.at(self.world.ground(p).0))
    }
    fn set_checkpoint(&mut self, city: bool, reach: [f32; 2]) -> bool {
        let Some((at, along, class, _)) = self.working_stretch(reach, city) else { return false };
        let (bay, lane) = (verge(class), LANE.at(class as usize));
        let clear = [-6.0, -2.0, 2.0, 6.0].iter().all(|s| self.open(off(at, along, BAY + s, bay), 1.0)) && [-3.0, 0.0, 6.0].iter().all(|s| self.open(off(at, along, *s, -bay), 1.0));
        if !clear {
            return false;
        }
        let mut t = Team::new(Duty::Check, city, at, along);
        let back = yaw_of(-along.at(0.0));
        // The bay is emptied before the kerb is closed.
        self.cars.retain(|c| c.role != Role::Parked || c.touched || (c.car.pos.xz() - at).len() > 24.0 || self.mall.garage.iter().any(|o| o.id == c.car.id));
        t.cars.push(self.post_vehicle(vehicle(city), off(at, along, -1.0, -bay), back, city));
        t.cars.push(self.post_vehicle(cars::MOTO, off(at, along, 4.6, -bay - 0.1), back, city));
        for (s, k) in [(-20.0, 0.75), (-18.4, 0.45), (-16.8, 0.15)] {
            t.cones.push(self.cone(off(at, along, s, lerp(lane + 1.3, HALF_W.at(class as usize) + 0.3, k))));
        }
        for s in [-6.0, 7.5] {
            t.cones.push(self.cone(off(at, along, s, -lane - 1.5)));
        }
        t.boards.push(self.board_at(off(at, along, -22.0, HALF_W.at(class as usize) + 0.6), along));
        for (s, out, yaw) in [(-14.6, lane + 1.45, back), (BAY - 5.0, bay + 1.75, yaw_of(-along.perp().at(0.0)))] {
            let (spot, seed) = (off(at, along, s, out), self.rng.u32());
            let id = self.enlist(dress(city), seed, spot, yaw);
            t.crew.push(Post { id, spot, yaw });
        }
        self.patrol.teams.push(t);
        true
    }
    /// An officer in the middle of a crossing, with a partner at the corner.
    fn set_junction(&mut self, node: usize, duty: Duty) -> bool {
        let w = self.world.clone();
        let c = w.node(node);
        let arms: Vec<(usize, u8)> = w.neighbours(node).map(|n| (n.0, n.3)).collect();
        let Some((far, class)) = arms.iter().filter(|a| a.1 >= STREET).max_by_key(|a| a.1).copied() else { return false };
        let along = (w.node(far) - c).norm();
        let mut t = Team::new(duty, true, c, along);
        t.node = node;
        let kerb = verge(class);
        t.cars.push(self.post_vehicle(if duty == Duty::Match { cars::POLICE } else { cars::MOTO }, off(c, along, 16.5, kerb), yaw_of(along.at(0.0)), true));
        if duty == Duty::Match {
            for (n, class) in arms.iter().filter(|a| a.1 >= STREET) {
                let d = (w.node(*n) - c).norm();
                for s in [10.5, 12.0, 13.5] {
                    t.cones.push(self.cone(off(c, d, s, -HALF_W.at(*class as usize) + 0.35)));
                }
            }
        }
        let corner = off(c, along, HALF_W.at(class as usize) + 1.6, HALF_W.at(class as usize) + 1.2);
        for (spot, yaw) in [(c, 0.0), (corner, yaw_of((c - corner).at(0.0)))] {
            let seed = self.rng.u32();
            let id = self.enlist(Dress::Warden, seed, spot, yaw);
            t.crew.push(Post { id, spot, yaw });
        }
        self.patrol.teams.push(t);
        true
    }
    fn busy_node(&self, reach: [f32; 2]) -> Option<usize> {
        let (w, me) = (&self.world, self.focus.xz());
        let (i, j) = World::cell_of(me);
        let look = (-self.cam.z).xz().norm();
        (-3..=3).flat_map(|b| (-3..=3).map(move |a| (i + a, j + b))).filter(|c| c.0 > 0 && c.1 > 0).map(|c| ni(c.0, c.1)).find(|n| {
            let d = w.node(*n) - me;
            let wide = w.neighbours(*n).filter(|x| x.3 == AVENUE).count();
            (reach[0]..reach[1]).contains(&d.len()) && (d.norm().dot(look) < 0.35 || d.len() > reach[0] * 1.5) && wide >= 2 && w.neighbours(*n).count() >= 4 && self.in_city(w.node(*n))
        })
    }
    /// The crossing by a stadium with a match today, while people come or go.
    fn match_node(&self) -> Option<usize> {
        let n = league::on_day(self.day)?;
        let busy = match league::phase(n, self.day, self.hour) {
            Phase::Before(m) => m < 100.0,
            Phase::Over(m) => m < 45.0,
            _ => false,
        };
        let (w, me) = (&self.world, self.focus.xz());
        let near = crate::arena::all(w).map(|p| p.node).find(|n| (w.node(ni(n.0, n.1)) - me).len() < 170.0).filter(|_| busy)?;
        // The nearest crossing, or the turning in front of the gates where only one road leads there.
        (-2..=2)
            .flat_map(|b| (-2..=2).map(move |a| ni(near.0 + a, near.1 + b)))
            .filter(|n| w.neighbours(*n).filter(|x| x.3 >= STREET).count() >= 3 || *n == ni(near.0, near.1))
            .max_by_key(|n| (w.neighbours(*n).filter(|x| x.3 >= STREET).count(), -(w.node(*n) - w.node(ni(near.0, near.1))).len() as i32))
    }
    /// A patrol car or motorcycle among the traffic.
    fn set_roaming(&mut self, city: bool, reach: [f32; 2]) -> bool {
        let Some((a, b, _)) = self.pick_edge(reach[0], reach[1], STREET) else { return false };
        let kind = if self.rng.chance(0.35) && self.weather.rain < 0.2 { cars::MOTO } else { vehicle(city) };
        let Some(id) = self.launch(kind, [a, b], city) else { return false };
        let at = self.unit(id).map_or(V2::default(), |u| u.car.pos.xz());
        if self.in_city(at) != city {
            self.cars.retain(|c| c.car.id != id);
            return false;
        }
        let mut t = Team::new(Duty::Roam, city, at, v2(0.0, 1.0));
        t.cars.push(id);
        self.patrol.teams.push(t);
        true
    }
    /// Puts one of their vehicles on the road from one corner to the next.
    fn launch(&mut self, kind: usize, [a, b]: [usize; 2], city: bool) -> Option<u32> {
        let (path, class) = track(&self.world, a, b, |c| LANE.at(c as usize), 8.0)?;
        let (p, q) = (path.first().copied()?, path.get(1).copied()?);
        if self.cars.iter().any(|c| c.role != Role::Parked && (c.car.pos.xz() - p).len() < 14.0) {
            return None;
        }
        let seed = self.rng.u32();
        let n = self.add_car(kind, p.at(0.0), yaw_of((q - p).at(0.0)), Role::Traffic, seed);
        let u = self.cars.get_mut(n)?;
        outfit(u, city);
        u.path = path.into_iter().skip(1).collect();
        (u.from, u.to, u.limit) = (a, b, pace_of(kind, class));
        u.rider = Some(Rider { dress: driver(kind, city), seed });
        u.car.vel = u.car.forward() * (u.limit * 0.6);
        u.car.rpm = 1500.0;
        Some(u.car.id)
    }
    /// Sends a vehicle from a few corners away to a place at the roadside.
    fn summon(&mut self, kind: usize, city: bool, (stand, along, out): (V2, V2, f32), round: bool) -> Option<u32> {
        let w = self.world.clone();
        let e = w
            .edges_near(stand)
            .into_iter()
            .filter(|e| e.class >= STREET && e.nearest(stand).2.dot(along).abs() > 0.9 && e.nearest(stand).0 < 12.0)
            .min_by(|a, b| a.nearest(stand).0.total_cmp(&b.nearest(stand).0))?;
        let ((i, j), (dx, dy)) = (node_ij(e.a), crate::world::DIRS.at(e.dir));
        let b = ni(i + dx, j + dy);
        let last = if (w.node(b) - w.node(e.a)).dot(along) > 0.0 { [e.a, b] } else { [b, e.a] };
        let mut plan = crate::bus::lead_in(&w, stand, last);
        let (from, to) = (plan.pop_front()?, plan.pop_front()?);
        let start = w.node(from);
        if (start - self.focus.xz()).len() < 70.0 || (stand - start).len() < 60.0 {
            return None;
        }
        let id = self.launch(kind, [from, to], city)?;
        if let Some(u) = self.unit(id) {
            (u.blink, u.car.siren) = (true, kind == cars::VAN);
        }
        self.patrol.halts.push(Halt { car: id, stand, along, out, turned: false, round, there: false, plan, age: 0.0 });
        Some(id)
    }
    /// Lets a vehicle drive on.
    fn wave_off(&mut self, id: u32) {
        self.patrol.halts.retain(|h| h.car != id);
        if let Some(u) = self.unit(id).filter(|u| u.rider.is_some() && !u.car.dead() && matches!(u.role, Role::Parked | Role::Loose | Role::Traffic)) {
            (u.role, u.sin, u.wild, u.blink, u.car.siren) = (Role::Traffic, Sin::None, false, false, false);
            (u.stuck, u.wait, u.lost) = (0.0, 0.0, 0.0);
            self.patrol.off.push((id, 8.0));
        }
    }
    fn assign(&mut self, id: u32, way: Vec<V2>, deed: Deed, ride: u32) {
        let wait = match deed {
            Deed::Fine => 13.0,
            Deed::Papers => 7.0,
            Deed::Treat => 11.0,
            Deed::Hook => 6.0,
            Deed::Help => 60.0,
            Deed::Cones | Deed::Sweep => 0.4,
        };
        self.patrol.jobs.push(Job { id, way, at: 0, stage: Stage::Go, wait, clock: 0.0, deed, ride });
    }
    /// Steps out of a vehicle that has just pulled up; the rider of a motorcycle gets off it.
    fn step_out(&mut self, ride: u32, city: bool) -> Option<(u32, V2)> {
        let u = self.unit(ride)?;
        let (kind, seed) = (u.car.kind, hash(u.rider.map_or(ride, |r| r.seed) ^ 0x3d));
        let s = SPECS.get(kind)?;
        let at = u.car.xf().point(v3(s.w * 0.5 + 0.5, 0.0, -0.2)).xz();
        let (yaw, pos) = (u.car.yaw, u.car.pos);
        if s.two() {
            u.rider = None;
        } else {
            audio::play(Snd::CarDoor, pos, 0.7);
        }
        Some((self.enlist(driver(kind, city), seed, at, yaw + PI * 0.5), at))
    }
    fn step_in(&mut self, id: u32, ride: u32) {
        let seat = self.warden(id).map(|p| p.dress);
        self.people.retain(|p| p.id != id);
        let seed = hash(id);
        if let (Some(u), Some(dress)) = (self.unit(ride), seat) {
            let pos = u.car.pos;
            if u.rider.is_none() {
                u.rider = Some(Rider { dress, seed });
            } else {
                audio::play(Snd::CarDoor, pos, 0.7);
            }
        }
    }

    pub fn run_patrol(&mut self, dt: f32) {
        self.patrol.off.retain_mut(|o| {
            o.1 -= dt;
            o.1 > 0.0
        });
        self.run_cones(dt);
        self.drag(dt);
        if self.film.is_some() || self.room.is_some() || self.sleep.on {
            return;
        }
        if self.wanted > 0 {
            return self.join_chase();
        }
        for t in &mut self.patrol.teams {
            t.clock += dt;
            t.age += dt;
        }
        self.dismiss_far();
        self.pull_up(dt);
        self.run_stop();
        self.run_jobs(dt);
        self.run_case(dt);
        self.gestures(dt);
        self.answer_crash(dt);
        self.find_stranded(dt);
        self.patrol.next -= dt;
        if self.patrol.next <= 0.0 && self.me.hp > 0.0 {
            self.patrol.next = 3.0;
            if self.patrol.teams.len() < TEAMS && self.set_team() {
                self.patrol.next = self.rng.range(35.0, 80.0);
            }
        }
    }
    /// Chooses what the next team is seen doing here at this hour.
    fn set_team(&mut self) -> bool {
        let city = self.in_city(self.focus.xz());
        let has = |d: Duty, g: &Game| g.patrol.teams.iter().any(|t| t.duty == d);
        let day = (7.0..23.0).contains(&self.hour);
        let calm = self.script.is_none();
        if calm
            && city
            && !has(Duty::Match, self)
            && let Some(n) = self.match_node()
        {
            return self.set_junction(n, Duty::Match);
        }
        let rush = (7.0..10.0).contains(&self.hour) || (16.0..20.0).contains(&self.hour);
        match self.rng.f() {
            r if r < 0.32 && calm && day && !has(Duty::Check, self) => self.set_checkpoint(city, [70.0, 150.0]),
            r if r < 0.62 && calm && rush && city && !has(Duty::Junction, self) => self.busy_node([60.0, 150.0]).is_some_and(|n| self.set_junction(n, Duty::Junction)),
            r if r > 0.93 && calm && !has(Duty::Crash, self) => self.set_accident(city, [75.0, 150.0]),
            _ => !has(Duty::Roam, self) && self.set_roaming(city, [90.0, 170.0]),
        }
    }
    /// Teams left far behind go off duty.
    fn dismiss_far(&mut self) {
        let me = self.focus.xz();
        let mut gone = Vec::new();
        let cars = &self.cars;
        self.patrol.teams.retain(|t| {
            let at = if t.duty == Duty::Roam { t.cars.first().and_then(|id| cars.iter().find(|c| c.car.id == *id)).map(|c| c.car.pos.xz()) } else { Some(t.at) };
            let keep = at.is_some_and(|p| (p - me).len() < 190.0);
            if !keep {
                gone.extend(t.crew.iter().map(|p| p.id));
                gone.extend(&t.cars);
            }
            keep
        });
        if !gone.is_empty() {
            let mine = [self.riding.unwrap_or(0), self.last_car];
            self.people.retain(|p| !gone.contains(&p.id));
            self.cars.retain(|c| !gone.contains(&c.car.id) || c.touched || mine.contains(&c.car.id));
        }
        let (people, cars) = (&self.people, &self.cars);
        self.patrol.halts.retain(|h| cars.iter().any(|c| c.car.id == h.car));
        self.patrol.jobs.retain(|j| people.iter().any(|p| p.id == j.id && p.mind == Mind::Warden));
        for t in &mut self.patrol.teams {
            t.crew.retain(|c| people.iter().any(|p| p.id == c.id && p.mind == Mind::Warden));
        }
    }
    /// Whoever has reached their place at the roadside stands still.
    fn pull_up(&mut self, dt: f32) {
        let mut done = Vec::new();
        for h in self.patrol.halts.iter_mut().filter(|h| !h.there) {
            h.age += dt;
            if let Some(u) = self.cars.iter().find(|u| u.car.id == h.car)
                && (h.stand - u.car.pos.xz()).dot(h.along) < 1.3
                && (h.stand - u.car.pos.xz()).len() < 9.0
                && u.car.vel.len() < 0.35
            {
                h.there = true;
                done.push(h.car);
            }
        }
        for id in done {
            if let Some(u) = self.unit(id) {
                (u.role, u.stuck, u.wait, u.car.siren) = (Role::Loose, 0.0, 0.0, false);
            }
        }
    }
    fn there(&self, id: u32) -> bool {
        self.patrol.halts.iter().any(|h| h.car == id && h.there)
    }
    fn late(&self, id: u32) -> bool {
        !self.patrol.halts.iter().any(|h| h.car == id && (h.there || h.age < LOST))
    }
    /// The seen offence, or the reason to check somebody, of a car coming up to a checkpoint.
    fn suspect(&self, t: &Team) -> Option<(u32, Sin)> {
        let near = |u: &&Unit| {
            let d = t.at + t.along * BAY - u.car.pos.xz();
            u.role == Role::Traffic
                && u.rider.is_some_and(|r| r.dress == Dress::Civil)
                && u.car.kind != cars::BIKE
                && u.car.kind != cars::BUS
                && (24.0..42.0).contains(&d.dot(t.along))
                && d.cross(t.along).abs() < 6.0
                && u.car.forward().xz().dot(t.along) > 0.95
        };
        let pick = |u: &Unit| {
            let heavy = !t.city && matches!(u.car.kind, cars::TRUCK | cars::TRACTOR | cars::HEAVY | cars::RIG);
            u.sin != Sin::None || heavy || hash(u.car.id ^ 0x5e).is_multiple_of(4)
        };
        self.cars.iter().filter(near).filter(|u| pick(u)).map(|u| (u.car.id, u.sin)).next()
    }
    fn run_stop(&mut self) {
        if let Some(s) = self.patrol.stop.take() {
            let (car, chaser) = (s.car, s.chaser);
            let lost = !self.cars.iter().any(|c| c.car.id == car && c.rider.is_some() && matches!(c.role, Role::Traffic | Role::Loose)) || chaser != 0 && !self.cars.iter().any(|c| c.car.id == chaser);
            let busy = self.patrol.jobs.iter().any(|j| j.id == s.officer);
            let over = s.begun && !busy;
            if lost || over || !s.begun && (self.late(car) || chaser != 0 && self.late(chaser)) {
                self.wave_off(car);
                if chaser != 0 {
                    self.wave_off(chaser);
                }
                return;
            }
            let mut s = s;
            if !s.begun && self.there(car) && (chaser == 0 || self.there(chaser)) {
                self.begin_check(&mut s);
            }
            self.patrol.stop = Some(s);
            return;
        }
        let found = self.patrol.teams.iter().find_map(|t| match t.duty {
            Duty::Check if t.crew.len() > 1 => self.suspect(t).map(|(car, sin)| (car, sin, off(t.at, t.along, BAY, 0.0), t.along, 0, t.crew.get(1).map_or(0, |p| p.id))),
            _ => None,
        });
        if let Some((car, sin, at, along, _, officer)) = found {
            let class = self.world.edges_near(at).iter().map(|e| (e.nearest(at).0, e.class)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(STREET, |e| e.1);
            let lane = LANE.at(class as usize);
            let stand = at + along.perp() * verge(class);
            self.patrol.halts.push(Halt { car, stand, along, out: verge(class) - lane, turned: false, round: false, there: false, plan: VecDeque::new(), age: 0.0 });
            self.patrol.stop = Some(Stop { car, chaser: 0, officer, sin, begun: false });
            audio::vary(Snd::Whistle, at.at(self.focus.y + 1.6), 0.45, 1.12);
            return;
        }
        if let Some((car, sin, chaser, stand, along, out)) = self.chase_down() {
            let gap = [car, chaser].map(|id| self.cars.iter().find(|c| c.car.id == id).map_or(4.0, |c| long(c.car.kind))).iter().sum::<f32>() * 0.5 + 3.0;
            for (id, back) in [(car, 0.0), (chaser, gap)] {
                self.patrol.halts.push(Halt { car: id, stand: stand - along * back, along, out, turned: false, round: false, there: false, plan: VecDeque::new(), age: 0.0 });
            }
            if let Some(u) = self.unit(chaser) {
                u.blink = true;
            }
            self.patrol.stop = Some(Stop { car, chaser, officer: 0, sin, begun: false });
        }
    }
    /// A driver ahead of a patrol who was seen speeding or running a red light, and a place to stop them.
    fn chase_down(&self) -> Option<(u32, Sin, u32, V2, V2, f32)> {
        let w = &self.world;
        self.patrol.teams.iter().filter(|t| t.duty == Duty::Roam).find_map(|t| {
            let id = t.cars.first().copied()?;
            let c = self.cars.iter().find(|u| u.car.id == id && u.role == Role::Traffic)?;
            let (p, f) = (c.car.pos.xz(), c.car.forward().xz().norm());
            self.cars
                .iter()
                .filter(|u| u.role == Role::Traffic && u.sin != Sin::None && u.car.kind != cars::BUS && u.rider.is_some_and(|r| r.dress == Dress::Civil))
                .filter(|u| {
                    let d = u.car.pos.xz() - p;
                    (6.0..34.0).contains(&d.dot(f)) && d.cross(f).abs() < 4.0 && u.car.forward().xz().dot(f) > 0.96
                })
                .find_map(|u| {
                    let from = u.car.pos.xz();
                    let way = lane_ahead(&u.path, from, 40.0);
                    let class = w.neighbours(u.from).find(|n| n.0 == u.to).map(|n| n.3)?;
                    let out = verge(class) - LANE.at(class as usize);
                    let last = way.last()?.0;
                    if last < 30.0 || way.iter().any(|k| k.2.dot(f) < 0.975) {
                        return None;
                    }
                    // With the kerb full they stop in the lane, where it is wide enough to pass.
                    let outs = [out, if class >= AVENUE { 0.0 } else { out }];
                    let spots = outs.into_iter().flat_map(|out| way.iter().filter(|k| (24.0..34.0).contains(&k.0) && k.0 + 3.0 < last).map(move |k| (k, out)));
                    spots.into_iter().find_map(|((_, q, d), out)| {
                        let stand = *q + d.perp() * out;
                        let clear = [-14.0, -9.0, -5.0, 0.0, 5.0].iter().all(|s| {
                            let at = stand + *d * *s;
                            self.open(at, 1.0) && self.cars.iter().all(|c| c.car.vel.len2() > 0.1 || !overlap(cars::VAN, at.at(0.0), yaw_of(d.at(0.0)), &c.car))
                        });
                        let corner = [u.from, u.to].iter().any(|n| w.neighbours(*n).count() > 2 && (w.node(*n) - stand).len() < 17.0);
                        (clear && !corner).then_some((u.car.id, u.sin, id, stand, *d, out))
                    })
                })
        })
    }
    /// Sends an officer to the window on the side away from the traffic.
    fn begin_check(&mut self, s: &mut Stop) {
        let Some((window, kind)) = self.unit(s.car).and_then(|u| {
            let k = SPECS.get(u.car.kind)?;
            Some((u.car.xf().point(v3(k.w * 0.5 + 0.62, 0.0, if k.two() { 0.0 } else { k.along_roof(0.5) - 0.35 })).xz(), u.car.kind))
        }) else {
            return;
        };
        let deed = if s.sin == Sin::None { Deed::Papers } else { Deed::Fine };
        let city = self.in_city(window);
        if s.chaser != 0 {
            let Some((id, _)) = self.step_out(s.chaser, city) else { return };
            s.officer = id;
        }
        let along = heading(self.unit(s.car).map_or(0.0, |u| u.car.yaw)).xz();
        // Around the tail first, so that nobody walks through a corner of the car.
        let way = vec![window - along * (long(kind) * 0.5 + 0.3) + along.perp() * 0.25, window];
        self.assign(s.officer, way, deed, s.chaser);
        s.begun = true;
    }
    fn run_jobs(&mut self, dt: f32) {
        let mut jobs = std::mem::take(&mut self.patrol.jobs);
        let mut done = Vec::new();
        for j in &mut jobs {
            j.clock += dt;
            match j.stage {
                Stage::Go | Stage::Back => {
                    let goal = match j.stage {
                        Stage::Go => j.way.get(j.at).copied(),
                        _ => j.at.checked_sub(1).and_then(|k| j.way.get(k)).copied().or_else(|| self.home_of(j)),
                    };
                    let Some(goal) = goal else {
                        done.push(j.id);
                        continue;
                    };
                    if self.pace_to(j.id, Mind::Warden, Some(goal), None, dt) || j.clock > 16.0 {
                        j.clock = 0.0;
                        match (j.stage, j.at) {
                            (Stage::Go, k) => {
                                if matches!(j.deed, Deed::Cones | Deed::Sweep) {
                                    self.handle_cone(j.deed, goal);
                                }
                                j.at = k + 1;
                                if j.at >= j.way.len() {
                                    j.stage = Stage::Work;
                                }
                            }
                            (_, 0) => {
                                if j.ride != 0 {
                                    self.step_in(j.id, j.ride);
                                }
                                done.push(j.id);
                            }
                            (_, k) => j.at = k - 1,
                        }
                    }
                }
                Stage::Work => {
                    j.wait -= dt;
                    let face = self.subject_of(j);
                    self.pace_to(j.id, Mind::Warden, None, face, dt);
                    let (pad, low) = (matches!(j.deed, Deed::Fine | Deed::Papers), matches!(j.deed, Deed::Hook));
                    let left = j.wait;
                    if let Some(p) = self.warden(j.id) {
                        p.anim.phone = approach(p.anim.phone, f32::from(pad && left > 1.0 && left < 8.5), dt * 3.0);
                        p.anim.crouch = approach(p.anim.crouch, f32::from(low && left > 0.8), dt * 2.5);
                        p.anim.face.talk = f32::from(pad && !(1.0..8.5).contains(&left) || j.deed == Deed::Treat) * 0.8;
                    }
                    if left <= 0.0 {
                        if let Some(p) = self.warden(j.id) {
                            (p.anim.phone, p.anim.crouch, p.anim.face.talk) = (0.0, 0.0, 0.0);
                        }
                        match j.deed {
                            Deed::Fine => self.patrol.fines += 1,
                            Deed::Papers => self.patrol.checks += 1,
                            _ => {}
                        }
                        (j.stage, j.at) = (Stage::Back, j.way.len().saturating_sub(1));
                    }
                }
            }
        }
        jobs.retain(|j| !done.contains(&j.id));
        jobs.append(&mut self.patrol.jobs);
        self.patrol.jobs = jobs;
    }
    fn home_of(&self, j: &Job) -> Option<V2> {
        if j.ride != 0 {
            let u = self.cars.iter().find(|u| u.car.id == j.ride)?;
            let s = SPECS.get(u.car.kind)?;
            return Some(u.car.xf().point(v3(s.w * 0.5 + 0.5, 0.0, -0.2)).xz());
        }
        self.patrol.teams.iter().flat_map(|t| &t.crew).find(|p| p.id == j.id).map(|p| p.spot)
    }
    /// Which way somebody at work looks.
    fn subject_of(&self, j: &Job) -> Option<f32> {
        let p = self.people.iter().find(|p| p.id == j.id)?.pos;
        let to = match j.deed {
            Deed::Fine | Deed::Papers => self.patrol.stop.as_ref().and_then(|s| self.cars.iter().find(|u| u.car.id == s.car)).map(|u| u.car.pos + u.car.forward() * 0.2),
            Deed::Treat => self.patrol.teams.iter().find_map(|t| t.case.as_ref()).and_then(|c| self.people.iter().find(|p| p.id == c.driver)).map(|p| p.pos),
            Deed::Hook => self.patrol.hook.and_then(|h| self.cars.iter().find(|u| u.car.id == h.1)).map(|u| u.car.pos),
            Deed::Help => Some(self.me.pos),
            Deed::Cones | Deed::Sweep => None,
        }?;
        Some(yaw_of(to - p))
    }
    fn handle_cone(&mut self, deed: Deed, at: V2) {
        let c = self.cone(at);
        if let Some(t) = self.patrol.teams.iter_mut().find(|t| t.duty == Duty::Crash) {
            if deed == Deed::Cones {
                t.cones.push(c);
            } else {
                t.cones.retain(|c| (c.pos.xz() - at).len() > 2.2);
            }
        }
        audio::play(Snd::StepSoft, at.at(self.focus.y), 0.5);
    }
    /// Places of the cones round a wreck in its lane.
    fn cone_ring(t: &Team, class: u8) -> Vec<V2> {
        let half = HALF_W.at(class as usize);
        [(-18.5, half + 0.2), (-17.0, half - 0.5), (-15.5, half - 1.2), (-5.0, 0.4), (-2.2, 0.4), (0.8, 0.4)].iter().map(|(s, o)| off(t.at, t.along, *s, *o)).collect()
    }
    /// A crash that happened before Selim came by: two damaged cars, a team at work and an ambulance.
    fn set_accident(&mut self, city: bool, reach: [f32; 2]) -> bool {
        let Some((at, along, class, len)) = self.working_stretch(reach, city) else { return false };
        let (lane, side) = (LANE.at(class as usize), verge(class));
        if len < 54.0 || ![-11.0, -2.0, 4.0].iter().all(|s| self.open(off(at, along, *s, side), 1.0)) || self.patrol.hook.is_some() {
            return false;
        }
        self.cars.retain(|c| !(matches!(c.role, Role::Parked | Role::Traffic) && !c.touched && (c.car.pos.xz() - at).len() < 26.0) || self.mall.garage.iter().any(|o| o.id == c.car.id));
        let mut t = Team::new(Duty::Crash, city, at, along);
        t.shut = true;
        let yaw = yaw_of(along.at(0.0));
        let mut wrecks = Vec::new();
        for (kind, s, out, turn, hit) in [(cars::HATCH, 0.0, lane, 0.12, v3(0.25, 0.6, 1.0)), (cars::SEDAN, -5.0, lane + 0.25, -0.07, v3(-0.1, 0.6, -1.0))] {
            let seed = self.rng.u32();
            let n = self.add_car(kind, off(at, along, s, out).at(0.0), yaw + turn, Role::Loose, seed);
            let model = self.models.get(kind);
            if let (Some(u), Some(m)) = (self.cars.get_mut(n), model) {
                let f = u.car.forward() * hit.z;
                let p = u.car.pos + f * (long(kind) * 0.5) + u.car.right() * hit.x + UP * hit.y;
                u.car.crumple(m, p, -f, 11.0);
                (u.car.health, u.touched) = (30.0, true);
                wrecks.push(u.car.id);
            }
        }
        t.cars.push(self.post_vehicle(vehicle(city), off(at, along, -12.5, side), yaw, city));
        t.boards.push(self.board_at(off(at, along, -LINES[0] - 1.0, HALF_W.at(class as usize) + 0.6), along));
        for p in Self::cone_ring(&t, class) {
            t.cones.push(self.cone(p));
        }
        let seed = self.rng.u32();
        let stand = off(at, along, -1.0, HALF_W.at(class as usize) + 1.3);
        let driver = self.enlist(Dress::Civil, seed, stand, yaw + 1.6);
        self.post_crew(&mut t, class);
        t.case = Some(Case { step: Step::Medic, wait: 1.0, clock: 0.0, wrecks, driver, helper: 0 });
        self.patrol.teams.push(t);
        true
    }
    /// One officer for the closed lane, another for the open one.
    fn post_crew(&mut self, t: &mut Team, class: u8) {
        let half = HALF_W.at(class as usize);
        for (s, out, back) in [(-LINES[0] + 0.4, half - 0.5, true), (LINES[1] - 1.5, -half - 0.4, false)] {
            let (spot, seed) = (off(t.at, t.along, s, out), self.rng.u32());
            let yaw = yaw_of(if back { -t.along } else { t.along }.at(0.0));
            let id = self.enlist(dress(t.city), seed, spot, yaw);
            t.crew.push(Post { id, spot, yaw });
        }
    }
    /// A team sets out for a crash seen a few seconds ago.
    fn answer_crash(&mut self, dt: f32) {
        let Some((at, ids, wait)) = &mut self.patrol.crash else { return };
        *wait -= dt;
        if *wait > 0.0 {
            return;
        }
        let (at, ids, late) = (*at, ids.clone(), *wait < -25.0);
        let wrecks: Vec<u32> = self.cars.iter().filter(|c| ids.contains(&c.car.id) && c.role != Role::Player && c.role != Role::Police && c.car.id != self.last_car).map(|c| c.car.id).collect();
        let far = (at - self.focus.xz()).len() > 150.0;
        if late || far || wrecks.is_empty() || self.patrol.hook.is_some() || self.patrol.teams.iter().any(|t| t.duty == Duty::Crash) {
            self.patrol.crash = None;
            return;
        }
        if self.patrol.teams.len() >= TEAMS && !self.patrol.teams.iter().any(|t| t.duty == Duty::Roam) || !self.tick.is_multiple_of(20) {
            return;
        }
        let Some(pos) = wrecks.first().and_then(|id| self.cars.iter().find(|c| c.car.id == *id)).filter(|c| c.car.vel.len() < 1.0).map(|c| c.car.pos.xz()) else { return };
        let w = self.world.clone();
        let Some(e) = w.edges_near(pos).into_iter().filter(|e| e.class >= STREET).min_by(|a, b| a.nearest(pos).0.total_cmp(&b.nearest(pos).0)) else { return };
        let (d, q, dir) = e.nearest(pos);
        // The side of the road it stands on tells which lane is closed.
        let along = if (pos - q).dot(dir.perp()) >= 0.0 { dir } else { dir * -1.0 };
        let city = self.in_city(pos);
        let (side, lane) = (verge(e.class), LANE.at(e.class as usize));
        if d > HALF_W.at(e.class as usize) + 4.0 {
            self.patrol.crash = None;
            return;
        }
        let fits = [-LINES[0], LINES[1]].iter().all(|s| w.edges_near(q + along * *s).iter().any(|x| x.a == e.a && x.dir == e.dir && x.nearest(q + along * *s).0 < 1.5));
        let Some(id) = self.summon(vehicle(city), city, (off(q, along, -12.5, side), along, side - lane), false) else { return };
        if let Some(u) = self.unit(id) {
            u.car.siren = true;
        }
        let mut t = Team::new(Duty::Crash, city, q, along);
        t.cars.push(id);
        // The lane is closed only where the wreck blocks it and there is room to queue.
        t.shut = false;
        t.node = usize::MAX;
        for id in &wrecks {
            if let Some(u) = self.unit(*id) {
                (u.role, u.touched) = (Role::Loose, true);
            }
        }
        t.case = Some(Case { step: Step::Come, wait: if fits && d < lane + 2.0 { 1.0 } else { 0.0 }, clock: 0.0, wrecks, driver: 0, helper: 0 });
        self.patrol.teams.retain(|t| t.duty != Duty::Roam || self.patrol.stop.is_some());
        self.patrol.teams.push(t);
        self.patrol.crash = None;
    }
    fn class_at(&self, p: V2) -> u8 {
        self.world.edges_near(p).iter().map(|e| (e.nearest(p).0, e.class)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(STREET, |e| e.1)
    }
    /// Takes an accident from the first cone to the last.
    fn run_case(&mut self, dt: f32) {
        let Some(k) = self.patrol.teams.iter().position(|t| t.duty == Duty::Crash && t.case.is_some()) else { return };
        let mut t = self.patrol.teams.remove(k);
        if let Some(mut c) = t.case.take() {
            c.clock += dt;
            let come = matches!(c.step, Step::Medic | Step::Tow) && self.patrol.halts.iter().any(|h| h.car == c.helper && !h.there);
            t.hold = come && self.cars.iter().any(|u| u.car.id == c.helper && (u.car.pos.xz() - t.at).len() < 75.0);
            // Nobody comes the other way between the two lines.
            t.empty = !self.cars.iter().any(|u| {
                let d = u.car.pos.xz() - t.at;
                u.role == Role::Traffic && u.car.forward().xz().dot(t.along) < 0.0 && (-LINES[0]..LINES[1] + 1.0).contains(&d.dot(t.along)) && d.cross(t.along).abs() < 8.0
            });
            let class = self.class_at(t.at);
            let next = self.next_step(&mut t, &mut c, class, dt);
            if let Some(step) = next {
                (c.step, c.clock) = (step, 0.0);
            }
            if !(c.step == Step::Sweep && c.clock > 0.0 && c.helper == 1) {
                t.case = Some(c);
            }
        }
        self.patrol.teams.insert(k.min(self.patrol.teams.len()), t);
    }
    fn next_step(&mut self, t: &mut Team, c: &mut Case, class: u8, dt: f32) -> Option<Step> {
        let (lane, half) = (LANE.at(class as usize), HALF_W.at(class as usize));
        let car = t.cars.first().copied().unwrap_or(0);
        let busy = |g: &Game, id: u32| g.patrol.jobs.iter().any(|j| j.id == id);
        match c.step {
            Step::Come => {
                if !self.there(car) {
                    return self.late(car).then_some(Step::Sweep).inspect(|_| c.helper = 1);
                }
                let ring = Self::cone_ring(t, class);
                t.shut = c.wait > 0.5;
                for n in 0..2 {
                    let (id, _) = self.step_out(car, t.city)?;
                    let (s, out) = if n == 0 { (-LINES[0] + 0.4, half - 0.5) } else { (LINES[1] - 1.5, -half - 0.4) };
                    let yaw = yaw_of(if n == 0 { -t.along } else { t.along }.at(0.0));
                    t.crew.push(Post { id, spot: off(t.at, t.along, s, out), yaw });
                    if t.shut && n == 0 {
                        self.assign(id, ring.clone(), Deed::Cones, 0);
                    } else {
                        self.assign(id, vec![off(t.at, t.along, 0.0, half + 0.9)], Deed::Treat, 0);
                    }
                }
                // Drivers get out and wait at the roadside.
                let first = c.wrecks.first().copied().unwrap_or(0);
                if let Some(r) = self.unit(first).and_then(|u| u.rider.take_if(|_| u.car.health <= WRECK)) {
                    c.driver = self.enlist(r.dress, r.seed, off(t.at, t.along, -0.6, half + 1.3), yaw_of(-t.along.perp().at(0.0)));
                }
                Some(Step::Cones)
            }
            Step::Cones => {
                let still = t.crew.iter().any(|p| busy(self, p.id));
                if still && c.clock < LOST {
                    return None;
                }
                // Whoever can still drive leaves after the papers are done.
                for id in c.wrecks.clone() {
                    if self.cars.iter().any(|u| u.car.id == id && u.car.health > WRECK && u.rider.is_some()) {
                        self.wave_off(id);
                        c.wrecks.retain(|w| *w != id);
                    }
                }
                Some(if c.driver != 0 { Step::Medic } else { Step::Tow })
            }
            Step::Medic => {
                if c.helper == 0 {
                    c.helper = if c.clock > 1.0 && self.tick.is_multiple_of(20) { self.summon(cars::VAN, t.city, (off(t.at, t.along, 15.0, lane), t.along, lane * 2.0), true).unwrap_or(0) } else { 0 };
                    return (c.clock > LOST).then_some(Step::Tow);
                }
                if self.there(c.helper) {
                    let (id, _) = self.step_out(c.helper, t.city)?;
                    let at = self.people.iter().find(|p| p.id == c.driver).map_or(t.at, |p| p.pos.xz()) + t.along * 0.95;
                    self.assign(id, vec![off(t.at, t.along, 11.0, half + 1.0), at], Deed::Treat, c.helper);
                    return Some(Step::Treat);
                }
                self.late(c.helper).then(|| {
                    self.wave_off(c.helper);
                    c.helper = 0;
                    Step::Tow
                })
            }
            Step::Treat => {
                let van = c.helper;
                let job = self.patrol.jobs.iter().find(|j| j.ride == van).map(|j| j.stage);
                // The patient walks along to the ambulance.
                if job.is_none_or(|s| s == Stage::Back) && c.driver != 0 {
                    let door = self.cars.iter().find(|u| u.car.id == van).map(|u| u.car.xf().point(v3(1.6, 0.0, 0.8)).xz());
                    if self.pace_to(c.driver, Mind::Warden, door, None, dt) {
                        self.people.retain(|p| p.id != c.driver);
                        c.driver = 0;
                    }
                }
                if (job.is_some() || c.driver != 0) && c.clock < LOST {
                    return None;
                }
                self.people.retain(|p| p.id != c.driver);
                c.driver = 0;
                self.wave_off(van);
                if let Some(u) = self.unit(van) {
                    u.blink = true;
                }
                c.helper = 0;
                Some(Step::Tow)
            }
            Step::Tow => {
                c.wrecks.retain(|id| self.cars.iter().any(|u| u.car.id == *id && matches!(u.role, Role::Loose | Role::Parked)));
                let Some(load) = c.wrecks.first().copied() else { return Some(Step::Sweep) };
                if self.patrol.hook.is_some() {
                    return None;
                }
                if c.helper == 0 {
                    if c.clock > LOST || !t.shut {
                        return Some(Step::Sweep);
                    }
                    if c.clock > 2.0 && self.tick.is_multiple_of(20) {
                        c.helper = self.summon(cars::PICKUP, t.city, (off(t.at, t.along, 15.0, lane), t.along, lane * 2.0), true).unwrap_or(0);
                    }
                    return None;
                }
                if self.there(c.helper) {
                    self.patrol.hook = Some((c.helper, load));
                    return Some(Step::Couple);
                }
                self.late(c.helper).then(|| {
                    self.wave_off(c.helper);
                    c.helper = 0;
                    Step::Sweep
                })
            }
            Step::Couple => {
                // Reverses up to the wreck.
                let nose = c.wrecks.first().and_then(|id| self.cars.iter().find(|u| u.car.id == *id)).map(|u| (u.car.pos, long(u.car.kind)))?;
                let u = self.unit(c.helper)?;
                let gap = (u.car.pos - nose.0).xz().dot(t.along) - (long(u.car.kind) + nose.1) * 0.5;
                if gap > 0.55 && c.clock < 20.0 {
                    u.car.pos -= t.along.at(0.0) * (1.15 * dt).min(gap);
                    u.car.roll_angle -= 1.15 * dt / 0.34;
                    return None;
                }
                let (id, _) = self.step_out(c.helper, t.city)?;
                let at = off(t.at, t.along, (nose.0.xz() - t.at).dot(t.along) + nose.1 * 0.5 + 0.2, lane + 1.35);
                self.assign(id, vec![at], Deed::Hook, c.helper);
                Some(Step::Hook)
            }
            Step::Hook => {
                let job = self.patrol.jobs.iter().find(|j| j.ride == c.helper).map(|j| j.stage);
                let load = c.wrecks.first().copied().unwrap_or(0);
                if job == Some(Stage::Back)
                    && let Some(u) = self.unit(load).filter(|u| u.role != Role::Script)
                {
                    u.role = Role::Script;
                    let at = u.car.pos;
                    audio::play(Snd::Metal, at, 0.6);
                }
                if job.is_some() && c.clock < LOST {
                    return None;
                }
                self.wave_off(c.helper);
                if let Some(u) = self.unit(c.helper) {
                    u.blink = true;
                }
                c.wrecks.retain(|w| *w != load);
                c.helper = 0;
                Some(Step::Tow)
            }
            Step::Sweep => {
                if c.helper == 1 {
                    return None;
                }
                if self.patrol.hook.is_some_and(|h| self.cars.iter().any(|u| u.car.id == h.0 && (u.car.pos.xz() - t.at).len() < 40.0)) {
                    return None;
                }
                let way: Vec<V2> = t.cones.iter().rev().map(|c| c.pos.xz()).collect();
                t.boards.clear();
                for (n, id) in t.crew.iter().map(|p| p.id).enumerate() {
                    let way = if n == 0 && !way.is_empty() { way.clone() } else { vec![off(t.at, t.along, -6.0, half + 0.9)] };
                    self.assign(id, way, Deed::Sweep, car);
                }
                c.helper = 1;
                None
            }
        }
    }
    /// Whatever hangs on the hook follows the truck.
    fn drag(&mut self, _dt: f32) {
        let Some((truck, load)) = self.patrol.hook else { return };
        let (me, gone) = (self.focus, |u: &Unit| u.role == Role::Script && u.car.id == load);
        if self.cars.iter().any(|u| gone(u) && (u.car.pos - me).len() > 130.0) {
            // Round the corner and out of the story.
            self.cars.retain(|u| u.car.id != load && u.car.id != truck);
            self.patrol.hook = None;
            return;
        }
        let Some((pull, l)) = self.cars.iter().find(|u| u.car.id == truck).map(|u| (u.car.clone_place(), long(u.car.kind))) else {
            self.patrol.hook = None;
            self.cars.retain(|u| u.car.id != load || u.role != Role::Script);
            return;
        };
        let w = self.world.clone();
        let Some(u) = self.cars.iter_mut().find(|u| u.car.id == load && u.role == Role::Script) else {
            if !self.cars.iter().any(|u| u.car.id == load) {
                self.patrol.hook = None;
            }
            return;
        };
        let hold = pull.0 - heading(pull.1) * (l * 0.5 + 0.45);
        let k = long(u.car.kind) * 0.5;
        let rear = u.car.pos - heading(u.car.yaw) * (k * 0.62);
        let dir = (hold - rear).xz().norm();
        let at = hold.xz() - dir * k;
        (u.car.pos, u.car.yaw, u.car.pitch, u.car.roll) = (at.at(w.height(at) + 0.16), yaw_of(dir.at(0.0)), damp(u.car.pitch, 0.13, 2.0, 0.016), 0.0);
        u.car.roll_angle += pull.2 * 0.016 / 0.33;
        (u.car.vel, u.car.spin) = (V3::default(), 0.0);
    }
    fn run_cones(&mut self, dt: f32) {
        let rush: Vec<&Car> = self.cars.iter().filter(|c| c.car.vel.len2() > 0.6).map(|c| &c.car).collect();
        for c in self.patrol.teams.iter_mut().flat_map(|t| &mut t.cones) {
            for r in rush.iter().filter(|r| (r.pos - c.pos).len2() < 25.0) {
                if SPECS.get(r.kind).is_some_and(|s| r.contains(s, c.pos + UP * 0.2, 0.12).is_some()) && c.vel.len() < r.vel.len() * 0.6 {
                    if c.fall < 0.1 {
                        audio::vary(Snd::StepSoft, c.pos, 0.9, 0.8);
                    }
                    c.vel = r.vel * 0.85 + (c.pos - r.pos).xz().at(0.0).norm() * 1.4 + UP * (r.vel.len() * 0.12).min(2.2);
                    c.tip = (r.vel.xz().at(0.0)).norm();
                }
            }
            if c.vel == V3::default() {
                continue;
            }
            c.fall = approach(c.fall, 1.0, dt * 4.0);
            c.vel.y -= 9.8 * dt;
            c.pos += c.vel * dt;
            let y = self.world.ground(c.pos.xz()).0;
            if c.pos.y < y {
                c.pos.y = y;
                c.vel = v3(c.vel.x, 0.0, c.vel.z) * (1.0 - (4.5 * dt).min(1.0));
                if c.vel.len() < 0.15 {
                    c.vel = V3::default();
                }
            }
        }
    }
    /// Hands and heads of everybody not on an errand.
    fn gestures(&mut self, dt: f32) {
        let me = (self.me.pos, self.riding.is_some());
        let mut plan: Vec<(u32, V2, f32, Signal, bool)> = Vec::new();
        let called = self.patrol.stop.as_ref().filter(|s| !s.begun && s.chaser == 0).map(|s| s.car);
        for t in &self.patrol.teams {
            for (n, p) in t.crew.iter().enumerate().filter(|(_, p)| !self.patrol.jobs.iter().any(|j| j.id == p.id)) {
                let (mut yaw, mut hands, mut blow) = (p.yaw, None, false);
                match t.duty {
                    Duty::Junction | Duty::Match if n == 0 => {
                        let k = t.clock.rem_euclid(24.0);
                        blow = [9.5, 21.5].iter().any(|s| (*s..*s + dt).contains(&k)) || [12.0, 0.0].iter().any(|s| (*s..*s + dt).contains(&k));
                        // Faces those who wait.
                        (yaw, hands) = match t.flow() {
                            Some(true) => (PI * 0.5, Some(conduct(t.clock))),
                            Some(false) => (0.0, Some(conduct(t.clock))),
                            None => (if k < 13.0 { 0.0 } else { PI * 0.5 }, Some(halted())),
                        };
                    }
                    Duty::Check if n == 0 => {
                        let near = |q: V3, f: V3| (q.xz() - p.spot).dot(t.along) < 2.0 && (q.xz() - p.spot).len() < 34.0 && f.xz().dot(t.along) > 0.8;
                        let mine = me.1 && self.riding_car().is_some_and(|c| near(me.0, c.car.forward()));
                        let other = self.cars.iter().any(|c| c.role == Role::Traffic && c.car.vel.len2() > 1.0 && near(c.car.pos, c.car.forward()));
                        hands = if mine {
                            Some(beckon(t.clock))
                        } else if called.is_some() {
                            Some(summons())
                        } else {
                            other.then(|| beckon(t.clock))
                        };
                    }
                    Duty::Crash if t.shut && n < 2 => {
                        let k = t.clock.rem_euclid(26.0);
                        blow = [0.0, 8.0, 13.0, 21.0].iter().any(|s| (*s..*s + dt).contains(&k)) && n == 0;
                        hands = Some(if t.turn() == Some(n == 0) { beckon(t.clock) } else { halted() });
                    }
                    _ => {}
                }
                plan.push((p.id, p.spot, yaw, hands, blow));
            }
        }
        for (id, spot, yaw, hands, blow) in plan {
            let away = self.people.iter().find(|p| p.id == id).is_some_and(|p| (p.pos.xz() - spot).len() > 0.6);
            self.pace_to(id, Mind::Warden, away.then_some(spot), Some(yaw), dt);
            if let Some(p) = self.warden(id) {
                p.anim.signal_with(hands.filter(|_| !away), dt);
                if blow {
                    let at = p.pos + UP * 1.6;
                    audio::vary(Snd::Whistle, at, 0.4, 1.08 + unit(hash(id)) * 0.1);
                }
            }
        }
        for j in &self.patrol.jobs {
            if let Some(p) = self.people.iter_mut().find(|p| p.id == j.id) {
                p.anim.signal_with(None, dt);
            }
        }
        // Patients and helpers without a post simply stand.
        let idle: Vec<u32> = self.patrol.teams.iter().filter_map(|t| t.case.as_ref()).map(|c| c.driver).filter(|d| *d != 0).collect();
        for id in idle {
            if self.people.iter().any(|p| p.id == id && p.vel.len2() < 1.0) {
                self.pace_to(id, Mind::Warden, None, None, dt);
            }
        }
    }
    /// A crime nearby ends every other duty.
    fn join_chase(&mut self) {
        let armed = if self.wanted >= 4 { 5 } else { 1 };
        for p in self.people.iter_mut().filter(|p| p.mind == Mind::Warden) {
            (p.anim.signal, p.anim.phone, p.anim.crouch, p.anim.face.talk) = (0.0, 0.0, 0.0, 0.0);
            if on_duty(p.dress) {
                (p.mind, p.weapon, p.timer) = (Mind::Cop, armed, 120.0);
                p.hp = p.hp.max(130.0);
            } else {
                (p.mind, p.timer) = (Mind::Flee, 14.0);
            }
        }
        let halts = std::mem::take(&mut self.patrol.halts);
        self.patrol.jobs.clear();
        if let Some(s) = self.patrol.stop.take() {
            self.wave_off(s.car);
        }
        let ours: Vec<u32> = self.patrol.teams.iter().flat_map(|t| t.cars.clone()).collect();
        for u in &mut self.cars {
            if ours.contains(&u.car.id) && u.rider.is_some() && matches!(u.role, Role::Traffic | Role::Loose) && !u.car.dead() {
                (u.role, u.crew, u.blink, u.car.lights) = (Role::Police, 2, false, true);
            } else if halts.iter().any(|h| h.car == u.car.id) && u.rider.is_some() && u.role == Role::Loose {
                u.role = Role::Traffic;
            }
        }
        for t in &mut self.patrol.teams {
            t.crew.clear();
            (t.shut, t.case) = (false, None);
        }
        self.patrol.teams.retain(|t| !t.cones.is_empty() || !t.boards.is_empty());
        self.patrol.crash = None;
        self.patrol.next = self.patrol.next.max(40.0);
    }
    /// Selim's own car if it will not go any further.
    fn broken(&self) -> Option<&Unit> {
        self.cars
            .iter()
            .find(|u| u.car.id == self.last_car && u.role != Role::Player && u.car.kind != cars::BIKE)
            .filter(|u| (u.car.pos - self.me.pos).len() < 14.0 && (u.car.dead() || u.car.fuel_out || u.car.health < 22.0))
    }
    fn find_stranded(&mut self, dt: f32) {
        let out = self.riding.is_none() && self.script.is_none() && self.me.hp > 0.0 && self.broken().is_some();
        if let Some(t) = self.patrol.teams.iter().find(|t| t.duty == Duty::Help) {
            let car = t.cars.first().copied().unwrap_or(0);
            let (city, sent) = (t.city, !t.crew.is_empty());
            if !sent && self.there(car) {
                let me = self.me.pos.xz();
                if let Some((id, at)) = self.step_out(car, city) {
                    let near = me + (at - me).norm() * 1.5;
                    self.assign(id, vec![near], Deed::Help, car);
                    if let Some(t) = self.patrol.teams.iter_mut().find(|t| t.duty == Duty::Help) {
                        t.crew.push(Post { id, spot: at, yaw: 0.0 });
                    }
                }
            } else if self.late(car) || sent && !self.patrol.jobs.iter().any(|j| j.ride == car) {
                self.wave_off(car);
                if let Some(t) = self.patrol.teams.iter_mut().find(|t| t.duty == Duty::Help) {
                    (t.duty, t.crew) = (Duty::Roam, Vec::new());
                }
            }
            return;
        }
        self.patrol.stranded = if out { self.patrol.stranded + dt } else { 0.0 };
        if self.patrol.stranded < 18.0 || !self.tick.is_multiple_of(30) || self.patrol.teams.len() >= TEAMS && !self.patrol.teams.iter().any(|t| t.duty == Duty::Roam) {
            return;
        }
        let me = self.me.pos.xz();
        let Some((q, dir, class)) = self
            .world
            .edges_near(me)
            .iter()
            .filter(|e| e.class >= STREET)
            .map(|e| (e.nearest(me), e.class))
            .min_by(|a, b| a.0.0.total_cmp(&b.0.0))
            .filter(|e| e.0.0 < 40.0)
            .map(|((_, q, d), c)| (q, d, c))
        else {
            return;
        };
        let along = if (me - q).dot(dir.perp()) >= 0.0 { dir } else { dir * -1.0 };
        let (city, out) = (self.in_city(me), verge(class) - LANE.at(class as usize));
        // Clear of the corners, at the kerb if there is room and in the lane otherwise.
        let w = &self.world;
        let clear = |s: f32| {
            w.edges_near(q + along * s)
                .iter()
                .flat_map(|e| {
                    let ((i, j), (dx, dy)) = (node_ij(e.a), crate::world::DIRS.at(e.dir));
                    [e.a, ni(i + dx, j + dy)]
                })
                .all(|n| (w.node(n) - q - along * s).len() > 13.0)
        };
        let places: Vec<f32> = [-9.0, -14.0, -6.0, 7.0, 12.0, -20.0, 18.0, -27.0, 25.0].into_iter().filter(|s| clear(*s)).collect();
        let free = |s: &f32| self.cars.iter().all(|c| !overlap(cars::VAN, off(q, along, *s, verge(class)).at(0.0), yaw_of(along.at(0.0)), &c.car));
        let Some(first) = places.first() else { return };
        let spot = places.iter().find(|s| free(s)).map_or((off(q, along, *first, LANE.at(class as usize)), along, 0.0), |s| (off(q, along, *s, verge(class)), along, out));
        if let Some(id) = self.summon(vehicle(city), city, spot, false) {
            if self.patrol.teams.len() >= TEAMS {
                self.patrol.teams.retain(|t| t.duty != Duty::Roam);
            }
            let mut t = Team::new(Duty::Help, city, me, along);
            t.cars.push(id);
            self.patrol.teams.push(t);
            self.patrol.stranded = 0.0;
        }
    }
    /// Who somebody on duty is, and what they answer; the second part tells whether they put Selim's car right.
    pub fn duty_line(&self, id: u32, d: Dress, seed: u32) -> ([&'static str; 2], [String; 2], bool) {
        let who = match d {
            Dress::Warden => ["Trafik polisi", "Traffic police"],
            Dress::Ranger => ["Trafik jandarması", "Traffic gendarme"],
            Dress::Medic => ["Sağlık görevlisi", "Paramedic"],
            Dress::Tow => ["Çekici operatörü", "Tow operator"],
            _ => ["Sürücü", "Driver"],
        };
        let say = |t: &str, e: &str| [t.to_string(), e.to_string()];
        if on_duty(d) && self.broken().is_some() {
            return (who, say("Kaputu bir açalım. Tamam, marşa bas, seni servise kadar götürür.", "Let's have the bonnet up. Right, try it now. It'll get you to a garage."), true);
        }
        let line = match d {
            Dress::Medic => say("Şikâyeti hafif, yine de hastanede bakılsın. Biraz yer açın lütfen.", "It looks minor, but the hospital should check. Give us some room, please."),
            Dress::Tow => say("Bağlayıp servise çekiyorum. Beş dakikaya yol açılır.", "I'll hook it up and take it to the garage. The road's clear in five minutes."),
            Dress::Warden | Dress::Ranger => self.road_report(id, seed),
            _ => say("Önümdeki birden durdu, ben duramadım. Neyse ki kimse ağır yaralanmadı.", "The car in front stopped dead and I couldn't. Luckily nobody is badly hurt."),
        };
        (who, line, false)
    }
    /// What the roads are really like at this moment.
    fn road_report(&self, id: u32, seed: u32) -> [String; 2] {
        let mut l: Vec<[String; 2]> = Vec::new();
        let mut say = |t: String, e: String| l.push([t, e]);
        let duty = self.patrol.teams.iter().find(|t| t.crew.iter().any(|c| c.id == id)).map(|t| t.duty);
        match duty {
            Some(Duty::Check) => {
                let n = self.patrol.fines + self.patrol.checks;
                if n > 0 {
                    say(format!("Bugün {n} araca baktık, {} sürücüye ceza yazdık.", self.patrol.fines), format!("We've checked {n} vehicles today and fined {} drivers.", self.patrol.fines));
                } else {
                    say("Rutin uygulama. Sen devam edebilirsin.".into(), "Routine checkpoint. You can carry on.".into());
                }
            }
            Some(Duty::Junction) => say("Bu saatte ışıklar yetmiyor, kavşağı elle yönetiyoruz.".into(), "The lights can't cope at this hour, so we run the junction by hand.".into()),
            Some(Duty::Match) => say("Maç var, stadyum çevresi kalabalık. Araçla gelme, yürü.".into(), "There's a match on and it's packed round the stadium. Better on foot.".into()),
            Some(Duty::Crash) => {
                say("Kaza var, geçişi sırayla veriyoruz. Çekici gelince açılır.".into(), "There's been an accident, so traffic takes turns. It'll clear once the tow truck is done.".into())
            }
            _ => {}
        }
        if self.weather.rain > 0.15 {
            say("Yol ıslak, fren mesafesi uzuyor. Takip mesafesini aç.".into(), "The road's wet and braking takes longer. Keep your distance.".into());
        } else if self.weather.wet > 0.25 {
            say("Yağmur dindi ama asfalt hâlâ kaygan.".into(), "The rain has stopped but the tarmac is still slick.".into());
        } else {
            say("Yollar kuru, görüş açık.".into(), "The roads are dry and visibility is good.".into());
        }
        if !(6.5..19.0).contains(&self.hour) {
            say("Kır yollarında aydınlatma yok, karaca çıkabiliyor.".into(), "There's no lighting out in the country, and deer do cross.".into());
        } else if (7.0..9.5).contains(&self.hour) || (16.5..19.0).contains(&self.hour) {
            say("Şu saatte ana caddeler dolu, ara sokaktan git.".into(), "The avenues are full right now. Take the side streets.".into());
        }
        if duty != Some(Duty::Match) && league::on_day(self.day).is_some_and(|n| matches!(league::phase(n, self.day, self.hour), Phase::Before(_))) {
            say("Akşama maç var, stadyum tarafı kapanmadan geç.".into(), "There's a match later. Get past the stadium before it fills up.".into());
        }
        l.get(seed as usize % l.len().max(1)).cloned().unwrap_or_default()
    }
    /// Gets Selim's car going again, enough to reach a garage.
    pub fn roadside_fix(&mut self) {
        let Some(id) = self.broken().map(|u| u.car.id) else { return };
        if let Some(u) = self.unit(id) {
            let c = &mut u.car;
            (c.health, c.burning, c.fuel_out) = (c.health.max(48.0), 0.0, false);
            let at = c.pos;
            audio::play(Snd::Metal, at, 0.5);
        }
        for j in self.patrol.jobs.iter_mut().filter(|j| j.deed == Deed::Help) {
            j.wait = j.wait.min(6.0);
        }
    }

    pub fn draw_patrol(&mut self, out: &mut Vec<Object>, night: bool) {
        if self.patrol.teams.is_empty() && !self.cars.iter().any(|u| u.car.livery > 0) {
            return;
        }
        let kit = self.patrol_kit();
        let eye = self.cam.t;
        let mut put = |mesh: &Shared, xf: Xf, shadow: bool, emissive: f32| out.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow, emissive });
        for t in &self.patrol.teams {
            for c in t.cones.iter().filter(|c| (c.pos - eye).len2() < 110.0 * 110.0) {
                let axis = UP.cross(c.tip);
                let lie = Xf::axis(if axis.len2() > 1e-6 { axis.norm() } else { v3(1.0, 0.0, 0.0) }, c.fall * 1.42);
                put(&kit.cone, Xf { t: c.pos + UP * (c.fall * 0.14), ..lie }, true, 0.0);
            }
            for b in t.boards.iter().filter(|b| (b.t - eye).len2() < 130.0 * 130.0) {
                put(&kit.board, *b, true, 0.0);
            }
            for p in self.people.iter().filter(|p| night && p.anim.signal > 0.3 && (p.pos - eye).len() < 90.0 && t.crew.iter().any(|c| c.id == p.id)) {
                if let Some(b) = self.bodies.get(p.body) {
                    put(&kit.baton, Xf::yaw(p.yaw, p.pos).then(b.pose(&p.anim).hand), false, 1.1);
                }
            }
        }
        for u in self.cars.iter().filter(|u| (u.car.pos - eye).len2() < 190.0 * 190.0) {
            let Some(k) = marks(&u.car) else { continue };
            let xf = u.car.xf();
            if let Some(m) = kit.marks.get(k) {
                put(m, xf, false, 0.0);
            }
        }
    }
    fn patrol_kit(&mut self) -> Rc<Kit> {
        self.patrol.kit.get_or_insert_with(|| Rc::new(Kit::new())).clone()
    }
    /// The half of a light bar that is lit now, for vehicles whose own body has none.
    pub fn flasher(&self, kind: usize, right: bool) -> Option<Shared> {
        let k = [cars::VAN, cars::PICKUP, cars::MOTO].iter().position(|x| *x == kind)?;
        self.patrol.kit.as_ref()?.lamps.get(k)?.get(usize::from(right)).cloned()
    }
}
impl Car {
    fn clone_place(&self) -> (V3, f32, f32) {
        (self.pos, self.yaw, self.speed())
    }
}
fn driver(kind: usize, city: bool) -> Dress {
    match kind {
        cars::VAN => Dress::Medic,
        cars::PICKUP => Dress::Tow,
        _ => dress(city),
    }
}
/// Livery number of vehicles that are not a haulage firm's; motorcycles and cars count from one.
pub const AMBULANCE: u8 = 9;
fn outfit(u: &mut Unit, city: bool) {
    let c = &mut u.car;
    (c.livery, c.tint) = match c.kind {
        cars::VAN => (AMBULANCE, colour(0xeeeeea, 0.5)),
        cars::PICKUP => (1, colour(0xd98a1e, 0.5)),
        cars::MOTO => (if city { 1 } else { 2 }, if city { colour(0xe2e4e6, 0.86) } else { colour(0x3e5a86, 0.86) }),
        _ => (1, c.tint),
    };
    c.mud = 0.0;
}
/// Which of the kit's markings a vehicle wears.
fn marks(c: &Car) -> Option<usize> {
    match (c.kind, c.livery) {
        (_, 0) => None,
        (cars::POLICE, _) => Some(0),
        (cars::GENDARME, _) => Some(4),
        (cars::MOTO, _) => Some(1),
        (cars::VAN, AMBULANCE) => Some(2),
        (cars::PICKUP, 1) => Some(3),
        _ => None,
    }
}
/// The middle of the road between two corners if it is straight enough to work on.
fn measure(w: &World, a: usize, b: usize) -> Option<(V2, V2, u8, f32)> {
    let (pts, class) = road(w, a, b)?;
    let len: f32 = pts.windows(2).map(|s| (s.at(1) - s.at(0)).len()).sum();
    let (first, last) = (pts.first().copied()?, pts.last().copied()?);
    let along = (last - first).norm();
    let mid = first.lerp(last, 0.5);
    let straight = pts.iter().all(|p| (*p - first).cross(along).abs() < 0.9);
    (straight && len > 50.0).then_some((mid, along, class, len))
}
impl Kit {
    fn new() -> Self {
        let up = |m: Mesh| Rc::new(m.upload());
        Self {
            cone: up(cone()),
            board: up(board()),
            baton: up(baton()),
            marks: [side_marks(cars::POLICE), moto_marks(), van_marks(), tow_marks(), side_marks(cars::GENDARME)].map(up),
            lamps: [cars::VAN, cars::PICKUP, cars::MOTO].map(|k| lamps(k).map(up)),
        }
    }
}
const ORANGE: [u8; 4] = [226, 84, 22, 90];
const PALE: [u8; 4] = [232, 234, 232, 190];
const BLACK: [u8; 4] = [26, 27, 29, 60];
fn cone() -> Mesh {
    let mut m = Mesh::default();
    m.boxed(tex::FLAT, Xf::at(UP * 0.02), v3(0.19, 0.02, 0.19), 1.0, BLACK);
    let r = |y: f32| lerp(0.14, 0.028, y / 0.7);
    for (a, b, c) in [(0.04, 0.2, ORANGE), (0.2, 0.33, PALE), (0.33, 0.45, ORANGE), (0.45, 0.55, PALE), (0.55, 0.7, ORANGE)] {
        m.tube(tex::FLAT, &[(UP * a, r(a)), (UP * b, r(b))], 14, c, b > 0.69);
    }
    m
}
/// A folding warning triangle with the word TRAFİK under it, facing whoever comes.
fn board() -> Mesh {
    let mut m = Mesh::default();
    let steel = [120, 124, 128, 150];
    for x in [-0.3, 0.3] {
        m.tube(tex::FLAT, &[(v3(x, 0.0, 0.0), 0.014), (v3(x, 0.98, 0.0), 0.014)], 6, steel, true);
        m.tube(tex::FLAT, &[(v3(x, 0.0, -0.42), 0.014), (v3(x, 0.96, -0.02), 0.014)], 6, steel, true);
    }
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.5, 0.02)), v3(0.42, 0.15, 0.008), 1.0, [24, 52, 128, 160]);
    m.append(&script("TRAFİK", 0.13, PALE, |p| v3(p.x, 0.445 + p.y, 0.034)), Xf::default(), None);
    let tri = |k: f32, z: f32| [-0.5f32, 0.5, 0.0].map(|x| v3(x * 0.86 * k, 1.06 + if x == 0.0 { 0.5 * k } else { -0.24 * k }, z));
    for (k, z, c) in [(1.0, 0.02, [190, 30, 26, 190]), (0.72, 0.026, PALE)] {
        let [a, b, c2] = tri(k, z);
        m.quad(tex::FLAT, [a, b, c2, c2], [[0.0; 2]; 4], c);
        m.quad(tex::FLAT, [b, a, c2, c2].map(|p| v3(p.x, p.y, -0.01)), [[0.0; 2]; 4], steel);
    }
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 1.09, 0.03)), v3(0.017, 0.075, 0.003), 1.0, BLACK);
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.965, 0.03)), v3(0.017, 0.016, 0.003), 1.0, BLACK);
    m
}
fn baton() -> Mesh {
    let mut m = Mesh::default();
    m.tube(tex::FLAT, &[(V3::default(), 0.018), (v3(0.0, 0.0, -0.1), 0.018)], 8, BLACK, true);
    m.tube(tex::FLAT, &[(v3(0.0, 0.0, -0.1), 0.02), (v3(0.0, 0.0, -0.42), 0.017)], 8, [255, 74, 30, 200], true);
    m
}
/// A word along both flanks, reading forwards on either side, `u` being its middle on the outline of the body.
fn flank(m: &mut Mesh, kind: usize, word: &str, [u, y, h]: [f32; 3], ink: [u8; 4]) {
    let Some(s) = SPECS.get(kind) else { return };
    let per = (s.skin(u + 0.1, y, 0.0) - s.skin(u - 0.1, y, 0.0)).len() / 0.2;
    for side in [1.0f32, -1.0] {
        let on = |p: V2| {
            let q = s.skin(u - side * p.x / per, y + p.y, 0.012);
            v3(q.x * side, q.y, q.z)
        };
        m.append(&script(word, h, ink, on), Xf::default(), None);
    }
}
/// Slanted blocks of reflecting tape along both flanks.
fn chevrons(m: &mut Mesh, kind: usize, [from, to, low, high]: [f32; 4], cols: [[u8; 4]; 2]) {
    let Some(s) = SPECS.get(kind) else { return };
    let n = 14;
    for side in [1.0f32, -1.0] {
        for i in 0..n {
            let u = |k: f32| lerp(from, to, k / n as f32);
            let at = |k: f32, y: f32| {
                let q = s.skin(u(k), y, 0.008);
                v3(q.x * side, q.y, q.z)
            };
            let k = i as f32;
            let p = [at(k + 1.0, low), at(k, low), at(k + 0.5, high), at(k + 1.5, high)];
            let p = if side > 0.0 { p } else { [p[1], p[0], p[3], p[2]] };
            m.quad(tex::FLAT, p, [[0.0; 2]; 4], cols.at(i % 2));
        }
    }
}
fn side_marks(kind: usize) -> Mesh {
    let mut m = Mesh::default();
    let Some(s) = SPECS.get(kind) else { return m };
    chevrons(&mut m, kind, [1.33, 1.67, s.belt - 0.64, s.belt - 0.51], [LIME, [24, 52, 128, 200]]);
    flank(&mut m, kind, "TRAFİK", [1.5, s.belt - 0.455, 0.145], [20, 34, 78, 120]);
    m
}
fn moto_marks() -> Mesh {
    let mut m = Mesh::default();
    for side in [1.0f32, -1.0] {
        let at = v3(side * 0.34, 0.74, 0.62);
        crate::interior::soft(&mut m, tex::FLAT, Xf::at(at), v3(0.1, 0.17, 0.22), 0.04, [226, 228, 230, 150]);
        crate::interior::soft(&mut m, tex::FLAT, Xf::at(at - UP * 0.1), v3(0.104, 0.03, 0.224), 0.01, LIME);
        m.append(&script("TRAFİK", 0.09, [20, 34, 78, 120], |p| v3(at.x + side * 0.103, at.y - 0.02 + p.y, at.z - side * p.x)), Xf::default(), None);
    }
    m.tube(tex::FLAT, &[(v3(0.0, 0.8, 0.9), 0.012), (v3(0.0, 1.24, 0.94), 0.012)], 6, BLACK, true);
    m
}
fn van_marks() -> Mesh {
    let (mut m, kind) = (Mesh::default(), cars::VAN);
    let Some(s) = SPECS.get(kind) else { return m };
    let red = [188, 32, 30, 190];
    chevrons(&mut m, kind, [1.06, 1.94, s.belt - 0.62, s.belt - 0.44], [red, LIME]);
    flank(&mut m, kind, "AMBULANS", [1.66, s.belt - 0.32, 0.24], red);
    m.boxed(tex::FLAT, Xf::at(v3(0.0, s.h + 0.05, s.along_roof(0.0) + 0.35)), v3(0.62, 0.05, 0.13), 1.0, [214, 216, 218, 160]);
    m
}
/// Boom and lifting fork behind the bed.
fn tow_marks() -> Mesh {
    let (mut m, kind) = (Mesh::default(), cars::PICKUP);
    let Some(s) = SPECS.get(kind) else { return m };
    let (end, steel) = (s.l * 0.5, [54, 57, 62, 120]);
    for x in [-0.42, 0.42] {
        m.tube(tex::FLAT, &[(v3(x, 0.8, end - 1.5), 0.045), (v3(x * 0.25, 1.62, end - 0.35), 0.04)], 8, steel, true);
    }
    m.tube(tex::FLAT, &[(v3(0.0, 1.62, end - 0.38), 0.05), (v3(0.0, 1.72, end + 0.3), 0.045)], 8, steel, true);
    m.tube(tex::FLAT, &[(v3(0.0, 1.7, end + 0.28), 0.008), (v3(0.0, 0.42, end + 0.36), 0.008)], 5, [150, 152, 156, 180], true);
    m.tube(tex::FLAT, &[(v3(0.0, 0.5, end - 0.5), 0.05), (v3(0.0, 0.3, end + 0.5), 0.045)], 8, steel, true);
    m.tube(tex::FLAT, &[(v3(-0.75, 0.3, end + 0.5), 0.045), (v3(0.75, 0.3, end + 0.5), 0.045)], 8, steel, true);
    flank(&mut m, kind, "ÇEKİCİ", [1.45, s.belt - 0.33, 0.17], [30, 30, 32, 110]);
    m.boxed(tex::FLAT, Xf::at(v3(0.0, s.h + 0.02, s.along_roof(0.5))), v3(0.4, 0.02, 0.08), 1.0, BLACK);
    m
}
fn lamps(kind: usize) -> [Mesh; 2] {
    let Some(s) = SPECS.get(kind) else { return Default::default() };
    [-1.0f32, 1.0].map(|side| {
        let mut m = Mesh::default();
        let (at, half, c) = match kind {
            cars::VAN => (v3(side * 0.32, s.h + 0.1, s.along_roof(0.0) + 0.35), v3(0.27, 0.05, 0.11), [40, 90, 255, 240]),
            cars::PICKUP => (v3(side * 0.22, s.h + 0.07, s.along_roof(0.5)), v3(0.16, 0.035, 0.07), [255, 150, 20, 240]),
            _ => (v3(side * 0.045, 1.27, 0.94), v3(0.042, 0.04, 0.045), if side < 0.0 { [40, 80, 255, 240] } else { [235, 34, 28, 240] }),
        };
        crate::interior::soft(&mut m, tex::FLAT, Xf::at(at), half, 0.02, c);
        m
    })
}
#[cfg(feature = "probe")]
impl Game {
    /// A speeding driver, and behind them a patrol if one is roaming, on the way to the team or to Selim.
    fn probe_bring(&mut self, kind: usize) -> Option<u32> {
        let w = self.world.clone();
        let t = self.patrol.teams.last()?;
        let (at, roam) = (if t.duty == Duty::Roam { self.focus.xz() } else { t.at }, t.duty == Duty::Roam);
        let along = if roam { v2(1.0, 0.0) } else { t.along };
        let (city, police) = (t.city, t.cars.first().copied());
        let e = w.edges_near(at).into_iter().filter(|e| e.class >= STREET).min_by(|a, b| a.nearest(at).0.total_cmp(&b.nearest(at).0))?;
        let ((i, j), (dx, dy)) = (node_ij(e.a), crate::world::DIRS.at(e.dir));
        let b = ni(i + dx, j + dy);
        let [a, b] = if (w.node(b) - w.node(e.a)).dot(along) > 0.0 { [e.a, b] } else { [b, e.a] };
        let dir = (w.node(b) - w.node(a)).norm();
        let before = w.neighbours(a).filter(|n| n.0 != b && n.3 >= STREET).max_by(|x, y| (w.node(a) - w.node(x.0)).norm().dot(dir).total_cmp(&(w.node(a) - w.node(y.0)).norm().dot(dir)))?.0;
        let near = w.node(before);
        self.cars.retain(|c| c.role != Role::Traffic || (c.car.pos.xz() - near).len() > 40.0 || Some(c.car.id) == police);
        let id = self.launch(kind, [before, a], city)?;
        let (next, _) = track(&w, a, b, |c| LANE.at(c as usize), 8.0)?;
        let seed = self.rng.u32();
        let u = self.unit(id)?;
        u.path.extend(next);
        (u.from, u.to) = (a, b);
        u.rider = Some(Rider { dress: Dress::Civil, seed });
        (u.car.livery, u.car.tint, u.wild, u.sin) = (0, cars::paint(kind, seed), true, Sin::Speed);
        let (path, back) = (u.path.clone(), u.car.pos - u.car.forward() * 13.0);
        let yaw = u.car.yaw;
        if let Some(p) = police.filter(|_| roam).and_then(|id| self.unit(id)) {
            (p.path, p.from, p.to, p.car.pos, p.car.yaw) = (path, a, b, back, yaw);
            p.car.vel = heading(yaw) * 7.0;
        }
        Some(id)
    }
    /// Sets up a duty close by and stands Selim next to it.
    pub fn probe_patrol(&mut self, what: &str, k: f32) {
        let city = self.in_city(self.focus.xz());
        if what == "print" {
            for t in &self.patrol.teams {
                println!(
                    "  {:?} city {} at {:?} crew {} cones {} shut {} step {:?} d {:.0}",
                    t.duty,
                    t.city,
                    (t.at.x as i32, t.at.y as i32),
                    t.crew.len(),
                    t.cones.len(),
                    t.shut,
                    t.case.as_ref().map(|c| (c.step, c.clock as i32, c.wrecks.len(), c.helper)),
                    (t.at - self.focus.xz()).len()
                );
            }
            for (u, s) in self
                .patrol
                .teams
                .iter()
                .filter(|t| t.shut || t.case.is_some())
                .flat_map(|t| self.cars.iter().map(move |u| (u, (u.car.pos.xz() - t.at).dot(t.along), (u.car.pos.xz() - t.at).cross(t.along), t.along)))
                .filter(|(u, s, c, _)| s.abs() < 60.0 && c.abs() < 8.0 && u.role != Role::Parked)
                .map(|(u, s, c, a)| (u, [s, c, u.car.forward().xz().dot(a)]))
            {
                println!(
                    "  near {} kind {} role {:?} at {s:.1?} v {:.1} stuck {:.1} wait {:.1} path {} rider {} pass {:.1} hp {:.0}",
                    u.car.id,
                    u.car.kind,
                    u.role,
                    u.car.speed(),
                    u.stuck,
                    u.wait,
                    u.path.len(),
                    u.rider.is_some(),
                    u.pass,
                    u.car.health
                );
            }
            for h in &self.patrol.halts {
                if let Some(u) = self.cars.iter().find(|u| u.car.id == h.car) {
                    println!(
                        "  halt {} kind {} gap {:.1} side {:.1} there {} v {:.1} age {:.0} role {:?}",
                        h.car,
                        u.car.kind,
                        (h.stand - u.car.pos.xz()).dot(h.along),
                        (h.stand - u.car.pos.xz()).cross(h.along),
                        h.there,
                        u.car.speed(),
                        h.age,
                        u.role
                    );
                }
            }
            println!(
                "  fines {} checks {} jobs {:?} hook {:?} stop {:?} wild {} sins {}",
                self.patrol.fines,
                self.patrol.checks,
                self.patrol.jobs.iter().map(|j| (j.deed, j.stage)).collect::<Vec<_>>(),
                self.patrol.hook,
                self.patrol.stop.as_ref().map(|s| (s.sin, s.begun)),
                self.cars.iter().filter(|c| c.wild).count(),
                self.cars.iter().filter(|c| c.sin != Sin::None).count()
            );
            return;
        }
        if what == "man" {
            // In front of somebody on duty, by number.
            let all: Vec<(V3, f32)> = self.people.iter().filter(|p| p.mind == Mind::Warden).map(|p| (p.pos, p.yaw)).collect();
            let Some((p, yaw)) = all.get(k as usize).copied() else { return println!("  nobody {k}, {} on duty", all.len()) };
            let q = (p + heading(yaw) * 1.5 + heading(yaw + PI * 0.5) * 0.2).xz();
            self.me.pos = q.at(self.world.ground(q).0);
            self.me.look = v2(yaw_of(p - self.me.pos), -0.22);
            return;
        }
        if what == "country" {
            // The nearest road of the given class outside the cities.
            let w = self.world.clone();
            let me = self.me.pos.xz();
            let all = (0..crate::world::N as i32).flat_map(|j| (0..crate::world::N as i32).map(move |i| ni(i, j)));
            let at =
                all.filter(|n| !self.in_city(w.node(*n)) && w.neighbours(*n).filter(|x| x.3 == k as u8).count() > 1).map(|n| w.node(n)).min_by(|a, b| (*a - me).len2().total_cmp(&(*b - me).len2()));
            if let Some(p) = at {
                self.me.pos = p.at(w.ground(p).0);
                (self.room, self.riding, self.age) = (None, None, 0.0);
                self.focus = self.me.pos;
            }
            println!("  country {at:?}");
            return;
        }
        if what == "smash" {
            // A driver hits something in the middle of the nearest straight stretch.
            let me = self.me.pos.xz();
            let w = self.world.clone();
            let near = |e: &crate::world::Edge| {
                let ((i, j), (dx, dy)) = (node_ij(e.a), crate::world::DIRS.at(e.dir));
                measure(&w, e.a, ni(i + dx, j + dy)).filter(|m| m.2 >= STREET && m.3 > 55.0)
            };
            let Some((mid, along, class, _)) = w.edges_near(me).iter().filter_map(near).min_by(|a, b| (a.0 - me).len2().total_cmp(&(b.0 - me).len2())) else { return println!("  no stretch") };
            let Some(u) = self.cars.iter_mut().find(|u| u.role == Role::Traffic && u.car.kind < cars::VAN && u.rider.is_some_and(|r| r.dress == Dress::Civil)) else {
                return println!("  nobody to smash");
            };
            let at = off(mid, along, 0.5, LANE.at(class as usize));
            (u.car.pos, u.car.yaw, u.car.health, u.car.vel, u.role) = (at.at(w.height(at)), yaw_of(along.at(0.0)), 24.0, V3::default(), Role::Loose);
            let (id, q) = (u.car.id, off(mid, along, 13.0, HALF_W.at(class as usize) + 1.5));
            self.patrol.knock(at, id, 9.0);
            self.patrol.teams.clear();
            self.me.pos = q.at(w.ground(q).0);
            self.me.look = v2(yaw_of((at - q).at(0.0)), -0.12);
            return;
        }
        if what == "break" {
            let id = self.riding.take().unwrap_or(0);
            if let Some(u) = self.unit(id) {
                (u.car.health, u.role, u.touched) = (12.0, Role::Loose, true);
            }
            self.last_car = id;
            let (q, yaw) = self.kerb(self.me.pos.xz());
            let q = q + heading(yaw).xz().perp() * 2.6;
            self.me.pos = q.at(self.world.ground(q).0);
            self.patrol.stranded = 16.0;
            return;
        }
        if what == "bring" {
            println!("  bring {:?}", self.probe_bring(k as usize));
            return;
        }
        if what == "watch" {
            let Some(s) = &self.patrol.stop else { return };
            let Some(u) = self.cars.iter().find(|u| u.car.id == s.car) else { return };
            let q = u.car.xf().point(v3(4.5, 0.0, k)).xz();
            self.me.pos = q.at(self.world.ground(q).0);
            self.me.look = v2(yaw_of(u.car.pos - self.me.pos), -0.1);
            return;
        }
        self.patrol.teams.clear();
        let reach = [20.0, 150.0];
        let ok = (0..600).any(|_| match what {
            "check" => self.set_checkpoint(city, reach),
            "junction" => self.busy_node([0.0, 200.0]).is_some_and(|n| self.set_junction(n, Duty::Junction)),
            "match" => self.match_node().is_some_and(|n| self.set_junction(n, Duty::Match)),
            "crash" => self.set_accident(city, reach),
            "roam" => self.set_roaming(city, reach),
            _ => false,
        });
        self.patrol.next = 1e6;
        println!("  patrol {what} {ok}");
        if let Some(t) = self.patrol.teams.last() {
            let q = off(t.at, t.along, k, if t.duty == Duty::Junction || t.duty == Duty::Match { 8.5 } else { 8.0 });
            self.me.look = v2(yaw_of((t.at - q).at(0.0)), -0.12);
            self.me.pos = q.at(self.world.ground(q).0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_take_turns() {
        let mut t = Team::new(Duty::Crash, true, V2::default(), v2(0.0, 1.0));
        t.shut = true;
        let mut p = Patrol { teams: vec![t], ..Patrol::default() };
        let ask = |p: &Patrol, s: f32, f: f32| p.gate(1, v2(0.0, s), v2(0.0, f), 2.2).map(|g| g.go);
        let mut seen = [false; 2];
        for k in 0..260 {
            if let Some(t) = p.teams.first_mut() {
                t.clock = k as f32 * 0.1;
            }
            let (a, b) = (ask(&p, -30.0, 1.0), ask(&p, 30.0, -1.0));
            assert!(a.is_some() && b.is_some());
            assert!(a != Some(true) || b != Some(true), "both lanes open at {k}");
            seen = [seen[0] || a == Some(true), seen[1] || b == Some(true)];
        }
        assert_eq!(seen, [true, true]);
        // An ambulance gets the open lane once it is empty, and so does the queue before it.
        for empty in [false, true] {
            if let Some(t) = p.teams.first_mut() {
                (t.hold, t.empty) = (true, empty);
            }
            assert_eq!([ask(&p, -30.0, 1.0), ask(&p, 30.0, -1.0)], [Some(empty), Some(false)]);
        }
        // Whoever is already between the lines drives on, and cars past it are left alone.
        assert_eq!(ask(&p, 0.0, 1.0), Some(true));
        assert!(ask(&p, 60.0, 1.0).is_none());
    }
    #[test]
    fn an_officer_overrules_the_lights() {
        let mut t = Team::new(Duty::Junction, true, V2::default(), v2(0.0, 1.0));
        t.node = 7;
        t.crew.push(Post { id: 1, spot: V2::default(), yaw: 0.0 });
        let mut p = Patrol { teams: vec![t], ..Patrol::default() };
        for k in 0..240 {
            if let Some(t) = p.teams.first_mut() {
                t.clock = k as f32 * 0.1;
            }
            assert!(p.flow(7, true) != Some(true) || p.flow(7, false) != Some(true));
        }
        assert!(p.flow(8, true).is_none());
        if let Some(t) = p.teams.first_mut() {
            t.crew.clear();
        }
        assert!(p.flow(7, true).is_none(), "without an officer the lights count again");
    }
}
