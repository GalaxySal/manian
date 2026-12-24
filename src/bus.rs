//! City buses: lines between the districts, stops where they pull in, and riding along as a passenger.
use crate::agents::{Mind, Person, Rider, Role, Unit, route, swing, track};
use crate::audio::{self, Snd};
use crate::cars;
use crate::config::{self, Act, Input, Settings};
use crate::game::{After, Game, View};
use crate::math::*;
use crate::mesh::Shared;
use crate::people::{Anim, Dress, body_for, palette};
use crate::ui::{Font, INK, MUSTARD, PAPER, Ui, fade, tr};
use crate::world::{AVENUE, HALF_W, Kind, LANE, WALK_W, World, Zone, ci, inset, ni};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

pub const FARE: i64 = 15;
/// Metres between stops when nobody wants to get on or off.
const APART: f32 = 320.0;
/// Seconds the doors stay open.
const PAUSE: f32 = 6.0;
/// Hours without service.
const NIGHT: [f32; 2] = [1.0, 5.5];
/// Behind the door on the pavement side, with nothing in front but the steps.
pub const SEAT: V3 = v3(0.75, 1.11, FRONT + ROW * 2.0);
/// First row, and the distance to the next one.
const FRONT: f32 = -5.1;
const ROW: f32 = 0.86;
const FLOOR: f32 = 0.91;
/// Middle of the door, and where people stand before it.
const GATE: f32 = (cars::DOOR[0] + cars::DOOR[1]) * 0.5;
const STEP: V3 = v3(1.95, 0.1, GATE);
const STRIDE: f32 = 1.3;
/// Seats other people may take: the driver's side from the second row, the other from the fifth.
const SPOTS: usize = 17;

/// Somebody in the bus who has no other life there.
#[derive(Clone, Copy)]
pub struct Soul {
    pub body: usize,
    pub palette: [[f32; 4]; 16],
}
/// On the way between door and seat.
struct Move {
    soul: Soul,
    spot: usize,
    path: Vec<V3>,
    gone: f32,
    inn: bool,
    anim: Anim,
}
/// Selim's own way in or out.
pub struct Climb {
    path: Vec<V3>,
    gone: f32,
    inn: bool,
}
fn spot(k: usize) -> V3 {
    let (x, row) = if k < 10 { (-0.75, k + 1) } else { (0.75, k - 6) };
    v3(x, SEAT.y, FRONT + ROW * row as f32)
}
/// From the pavement up the steps, along the aisle and onto a seat.
fn way_in(seat: V3) -> Vec<V3> {
    vec![
        STEP,
        v3(1.35, 0.14, GATE),
        v3(0.98, 0.42, GATE),
        v3(0.66, 0.67, GATE),
        v3(0.35, FLOOR, GATE),
        v3(0.0, FLOOR, GATE + 0.2),
        v3(0.0, FLOOR, seat.z - 0.1),
        v3(seat.x * 0.5, FLOOR, seat.z - 0.12),
        seat,
    ]
}
/// Place and direction `gone` metres along a path, and what is left of it.
fn along(path: &[V3], gone: f32) -> (V3, V3, f32) {
    let all: f32 = path.windows(2).map(|w| (w.at(1) - w.at(0)).len()).sum();
    let mut left = gone.max(0.0);
    for w in path.windows(2) {
        let (a, b) = (w.at(0), w.at(1));
        let l = (b - a).len();
        if left < l {
            return (a.lerp(b, left / l.max(1e-4)), b - a, all - gone);
        }
        left -= l;
    }
    let end = path.last().copied().unwrap_or_default();
    (end, end - path.iter().rev().nth(1).copied().unwrap_or_default(), all - gone)
}
/// The stop on side `k` of a block, if it has one: its place in the row of things on the pavement, position and direction.
pub fn stop(w: &World, c: (i32, i32), k: usize) -> Option<(usize, V2, V2)> {
    let sides = w.sides(c);
    if sides.at(k) != AVENUE || !w.zone.at(ci(c.0, c.1)).paved() || hash2(c.0, c.1, 5200 + k as u32) % 10 > 1 {
        return None;
    }
    let n = 3;
    let road = inset(w.corners(c), sides.map(|k| HALF_W.at(k as usize)));
    let walk = inset(w.corners(c), sides.map(|k| HALF_W.at(k as usize) + WALK_W.at(k as usize)));
    let (a, b) = (road.at(k), road.at((k + 1) % 4));
    let (t, l, x) = ((b - a).norm(), (b - a).len(), 4.0 + 6.6 * n as f32);
    let p = (a + t * x).lerp(walk.at(k).lerp(walk.at((k + 1) % 4), x / l), 0.2);
    (x < l - 4.0 && city_of(w, p).is_some()).then_some((n, p, t))
}
/// Every stop there is.
pub fn stops(w: &World) -> Vec<V2> {
    crate::world::cells().filter(|c| w.zone.at(ci(c.0, c.1)).paved()).flat_map(|c| (0..4).filter_map(move |k| stop(w, c, k))).map(|s| s.1).collect()
}
/// Whether somebody stands under the roof of a stop.
fn sheltered(s: V3, yaw: f32, p: V3) -> bool {
    let (d, t) = ((p - s).xz(), heading(yaw).xz());
    d.dot(t).abs() < 2.0 && (-1.05..1.0).contains(&d.dot(t.perp())) && (p.y - s.y).abs() < 1.5
}

/// The far end of a line.
#[derive(Clone)]
pub struct End {
    pub name: &'static str,
    pub node: usize,
    pub line: u32,
}
/// What a bus in service is up to.
#[derive(Default)]
pub struct Run {
    plan: VecDeque<usize>,
    pub end: Option<End>,
    /// Where it pulls in, which way the road runs there, and the stop itself.
    halt: Option<(V2, V2, V2)>,
    /// Seconds until the doors close; set on arrival.
    open: Option<f32>,
    done: V2,
    since: f32,
    /// How far the door stands open.
    pub leaf: f32,
    riders: Vec<(usize, Soul)>,
    moves: Vec<Move>,
    /// Filled at the start; passengers have changed at this stop; somebody is still coming.
    filled: bool,
    swapped: bool,
    hold: bool,
}
impl Run {
    /// Everybody in the bus with place and bearing.
    pub fn souls(&self, time: f32) -> Vec<(Soul, Xf, Anim)> {
        let sat = |k: usize| Anim { sit: 1.0, lounge: 1.0, time, ..Anim::new(k as u32 * 77 + 5) };
        let mut out: Vec<_> = self.riders.iter().map(|(k, s)| (*s, Xf::at(spot(*k)), sat(*k))).collect();
        for m in &self.moves {
            let (p, d, left) = along(&m.path, m.gone);
            // Nearer than half a metre to the seat they are already sitting down.
            let near = if m.inn { left } else { m.gone };
            let sit = 1.0 - smooth(0.05, 0.5, near);
            let yaw = if sit > 0.0 { wrap_angle(yaw_of(d.xz().at(0.0))) * (1.0 - sit) } else { yaw_of(d.xz().at(0.0)) };
            out.push((m.soul, Xf::yaw(yaw, p), Anim { sit, lounge: sit, ..m.anim }));
        }
        out
    }
    /// Just done at a stop, and still by the kerb.
    pub fn leaving(&self) -> bool {
        self.halt.is_none() && self.done != V2::default() && self.since < 4.0
    }
    fn free(&self, roll: usize) -> Option<usize> {
        (0..SPOTS).map(|k| (k + roll) % SPOTS).find(|k| self.riders.iter().all(|r| r.0 != *k) && self.moves.iter().all(|m| m.spot != *k))
    }
}
#[derive(Default)]
pub struct Bus {
    /// The bus he waits for or rides in.
    pub id: u32,
    pub aboard: bool,
    /// He has rung the bell.
    pub ask: bool,
    rest: f32,
    /// Stop he stands at.
    stop: Option<V2>,
    /// What the board over it says: line and seconds.
    due: Option<(End, f32)>,
    ends: HashMap<usize, Vec<End>>,
    signs: HashMap<u32, Shared>,
    pub step: Option<Climb>,
    /// Stops that have had their share of waiting people, and in which half-hour.
    seen: HashMap<(i32, i32), i32>,
}

/// One line for every district of a city, and one to its football ground.
pub fn ends(w: &World, city: usize) -> Vec<End> {
    let Some(c) = w.cities().nth(city) else { return Vec::new() };
    let mid = w.node(ni(c.node.0, c.node.1));
    let reach = (c.radius / crate::world::CELL) as i32 + 2;
    let mut out: Vec<End> = Vec::new();
    for zone in [Zone::Center, Zone::Old, Zone::Housing, Zone::Suburb, Zone::Industry, Zone::Port, Zone::Park] {
        let mut best: Option<(f32, usize, &'static str)> = None;
        for (i, j) in (-reach..=reach).flat_map(|b| (-reach..=reach).map(move |a| (c.node.0 + a, c.node.1 + b))) {
            let k = ci(i, j);
            let n = ni(i, j);
            if usize::from(w.owner.at(k)) != city + 1 || w.zone.at(k) != zone || w.neighbours(n).filter(|x| x.3 == AVENUE).count() < 2 {
                continue;
            }
            let d = (w.node(n) - mid).len();
            // The centre is reached in the middle, every other district well out.
            let v = if zone == Zone::Center { -d } else { d };
            if best.is_none_or(|b| v > b.0) {
                best = Some((v, n, w.district(w.node(n) + v2(4.0, 4.0))));
            }
        }
        if let Some((_, node, name)) = best.filter(|b| !b.2.is_empty() && b.2 != c.name && out.iter().all(|e| e.name != b.2)) {
            out.push(End { name, node, line: 0 });
        }
    }
    let ground = w.places.iter().filter(|p| p.kind == Kind::Stadium).map(|p| (p, ni(p.node.0, p.node.1))).find(|(_, n)| (w.node(*n) - mid).len() < c.radius + 900.0);
    out.extend(ground.map(|(p, node)| End { name: p.name, node, line: 0 }));
    // A small city without a harbour or an industrial estate gets lines to its gates instead.
    while out.len() < 4 {
        let away = |n: usize| out.iter().map(|e| (w.node(e.node) - w.node(n)).len()).fold(f32::MAX, f32::min);
        let own = (-reach..=reach).flat_map(|b| (-reach..=reach).map(move |a| (c.node.0 + a, c.node.1 + b))).filter(|q| usize::from(w.owner.at(ci(q.0, q.1))) == city + 1);
        let far = own.map(|q| ni(q.0, q.1)).filter(|n| w.neighbours(*n).filter(|x| x.3 == AVENUE).count() >= 2).max_by(|a, b| away(*a).total_cmp(&away(*b)));
        let Some(node) = far else { break };
        let d = w.node(node) - mid;
        let name = match (d.x.abs() > d.y.abs(), d.x < 0.0, d.y < 0.0) {
            (true, false, _) => "Doğu Kapısı",
            (true, true, _) => "Batı Kapısı",
            (false, _, false) => "Güney Kapısı",
            (false, _, true) => "Kuzey Kapısı",
        };
        if out.iter().any(|e| e.name == name) {
            break;
        }
        out.push(End { name, node, line: 0 });
    }
    for (k, e) in out.iter_mut().enumerate() {
        e.line = (city as u32 + 1) * 10 + k as u32 + 1;
    }
    out
}
/// The line that leads on from `at` when the road runs along `dir`, and its nodes; it never turns back at once.
pub fn leads(w: &World, ends: &[End], came: usize, at: usize) -> Option<(End, Vec<usize>)> {
    let p = w.node(at);
    let dir = (p - w.node(came)).norm();
    let mut list: Vec<(f32, &End)> = ends.iter().map(|e| (w.node(e.node) - p, e)).filter(|x| x.0.len() > 420.0).map(|(d, e)| (d.norm().dot(dir) - d.len() / 9000.0, e)).collect();
    list.sort_by(|a, b| b.0.total_cmp(&a.0));
    list.into_iter().find_map(|(_, e)| {
        let nodes = route(w, at, e.node);
        (nodes.len() > 3 && nodes.get(1) != Some(&came)).then(|| (e.clone(), nodes))
    })
}
fn city_of(w: &World, p: V2) -> Option<usize> {
    let (i, j) = World::cell_of(p);
    let own = usize::from(w.owner.at(ci(i, j)));
    if (1..=crate::world::CITIES).contains(&own) {
        return Some(own - 1);
    }
    // The last stretch to a stadium lies outside the city.
    let far = |c: &crate::world::Place| (w.node(ni(c.node.0, c.node.1)) - p).len() - c.radius;
    w.cities().enumerate().map(|(k, c)| (k, far(c))).filter(|x| x.1 < 1000.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

/// Corners on the way to `s`, which lies on the road between the two given, from about 150 metres before it.
pub fn lead_in(w: &World, s: V2, last: [usize; 2]) -> VecDeque<usize> {
    let mut chain = VecDeque::from(last);
    while chain.len() < 8 {
        let (Some(&p), Some(&q)) = (chain.front(), chain.get(1)) else { break };
        if (w.node(p) - s).len() > 150.0 {
            break;
        }
        let dir = (w.node(q) - w.node(p)).norm();
        let back = |n: usize| (w.node(p) - w.node(n)).norm().dot(dir);
        let best = w.neighbours(p).filter(|n| n.3 >= 2 && !chain.contains(&n.0)).map(|n| (n.0, back(n.0) + f32::from(n.3) * 0.12)).max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((n, _)) = best.filter(|b| b.1 > 0.0) else { break };
        chain.push_front(n);
    }
    chain
}

impl Game {
    fn ends_at(&mut self, p: V2) -> Vec<End> {
        let w = self.world.clone();
        city_of(&w, p).map_or_else(Vec::new, |c| self.bus.ends.entry(c).or_insert_with(|| ends(&w, c)).clone())
    }
    /// The next corner for a bus; one without a line gets the one that lies ahead.
    pub fn line_on(&mut self, i: usize, from: usize, to: usize) -> Option<usize> {
        let w = self.world.clone();
        let ready = |r: &mut Box<Run>| {
            while r.plan.front() == Some(&to) {
                r.plan.pop_front();
            }
            r.plan.front().copied().filter(|n| w.neighbours(to).any(|x| x.0 == *n))
        };
        if let Some(n) = self.cars.get_mut(i).and_then(|u| u.run.as_mut()).and_then(ready) {
            return Some(n);
        }
        let ends = self.ends_at(w.node(to));
        let (end, nodes) = leads(&w, &ends, from, to)?;
        let mine = self.bus.aboard && self.cars.get(i).is_some_and(|u| u.car.id == self.bus.id);
        let run = self.cars.get_mut(i)?.run.get_or_insert_with(Box::default);
        if mine && run.end.as_ref().is_some_and(|e| e.line != end.line) {
            self.notes.push_back((format!("{} {} {}", tr("Yeni hat:", "Now line"), end.line, end.name), 5.0));
        }
        run.plan = nodes.into_iter().skip(1).collect();
        run.end = Some(end);
        run.plan.front().copied()
    }
    /// Metres to the stop a bus is pulling in at, if any; pulls out again when the doors have closed.
    pub fn pull_in(&mut self, i: usize, dt: f32) -> Option<f32> {
        let mine = self.cars.get(i).is_some_and(|u| u.car.id == self.bus.id);
        let climbs = mine && self.bus.step.is_some();
        let (aboard, ask, waits) = (mine && self.bus.aboard, mine && self.bus.ask, self.bus.stop.filter(|_| !self.bus.aboard));
        let u = self.cars.get(i)?;
        let (p, f, v) = (u.car.pos.xz(), u.car.forward().xz().norm(), u.car.speed());
        let run = u.run.as_ref()?;
        let fresh = if run.halt.is_some() || run.end.is_none() {
            None
        } else {
            let wanted = |s: V2| ask || waits.is_some_and(|q| (q - s).len() < 1.0) || run.since > APART;
            self.streamer
                .around(p, 1)
                .flat_map(|t| &t.stops)
                .map(|(s, yaw)| (s.xz(), heading(*yaw).xz()))
                .filter(|(s, t)| {
                    let d = *s - p;
                    t.dot(f) > 0.9 && (20.0..52.0).contains(&d.dot(f)) && (1.5..8.5).contains(&d.dot(t.perp())) && (*s - run.done).len() > 1.0 && wanted(*s)
                })
                .min_by(|a, b| (a.0 - p).len2().total_cmp(&(b.0 - p).len2()))
        };
        let u = self.cars.get_mut(i)?;
        let path = &mut u.path;
        let run = u.run.as_mut()?;
        run.since += v.max(0.0) * dt;
        let busy = !run.moves.is_empty() || run.hold || climbs;
        run.leaf = approach(run.leaf, f32::from(run.open.is_some() || climbs), dt * 1.5);
        if climbs && run.halt.is_none() {
            return Some(0.0);
        }
        if let Some((s, t)) = fresh {
            // The front door comes to stand by the shelter.
            let gap = (s - p).dot(t) + GATE;
            let way = crate::agents::lane_ahead(path, p, gap + 26.0);
            let on = way.iter().find(|w| w.0 >= gap).map(|w| w.1);
            if let Some(q) = on.filter(|q| (*q - s).len() < 9.0) {
                if way.iter().take_while(|w| w.0 < gap + 22.0).all(|w| w.2.dot(t) > 0.96) {
                    // Only along the stretch where nobody parks.
                    swing(path, &way, -1.9, [(gap - 18.0).max(0.0), gap + 17.0]);
                }
                run.halt = Some((q, t, s));
            }
        }
        if run.halt.is_none() && run.leaf > 0.04 {
            return Some(0.0);
        }
        let (q, t, s) = run.halt?;
        let gap = (q - p).dot(t);
        let gone = gap < -7.0 || (q - p).len() > 70.0;
        let shut = match &mut run.open {
            Some(left) => {
                *left -= dt;
                if busy {
                    *left = left.max(0.6);
                }
                *left <= 0.0
            }
            None => false,
        };
        if gone || shut {
            (run.halt, run.open, run.done, run.since, run.swapped) = (None, None, s, 0.0, false);
            audio::vary(Snd::CarDoor, u.car.xf().point(v3(1.2, 1.0, GATE)), 0.6, 0.72);
            return Some(0.0);
        }
        if run.open.is_none() && gap < 1.2 && v.abs() < 0.35 {
            run.open = Some(if aboard || waits.is_some() { PAUSE * 1.6 } else { PAUSE });
            audio::vary(Snd::CarDoor, u.car.xf().point(v3(1.2, 1.0, GATE)), 0.6, 0.72);
        }
        Some(gap)
    }
    /// The bus standing with its door open at the stop he is in.
    fn boardable(&self, s: V2) -> Option<u32> {
        let near = |u: &&Unit| u.role == Role::Traffic && !u.car.dead() && u.run.as_ref().is_some_and(|r| r.open.is_some() && r.leaf > 0.6 && r.halt.is_some_and(|h| (h.2 - s).len() < 1.0));
        self.cars.iter().find(near).map(|u| u.car.id)
    }
    /// Stops and waiting, on foot. True while there is a bus to step into, which then has the keys.
    pub fn at_stop(&mut self, input: &Input, set: &Settings, dt: f32) -> bool {
        let me = self.me.pos;
        self.bus.rest = (self.bus.rest - dt).max(0.0);
        let stop = self.streamer.around(me.xz(), 1).flat_map(|t| &t.stops).map(|s| (*s, (s.0 - me).xz().len())).filter(|x| x.1 < 6.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        self.bus.stop = stop.map(|s| s.0.xz());
        self.bus.due = None;
        let under = stop.is_some_and(|s| sheltered(s.0, s.1, me));
        if let Some(id) = stop.and_then(|s| self.boardable(s.0.xz())) {
            if !under {
                self.prompt = Some(tr("Binmek için durağın içine gir.", "Step into the shelter to board.").into());
                return true;
            }
            let heads = if self.mate.with { 2 } else { 1 };
            let key = config::key_name(set.key(Act::Use));
            let end = self.cars.iter().find(|u| u.car.id == id).and_then(|u| u.run.as_ref()).and_then(|r| r.end.clone());
            let Some(end) = end else { return false };
            let fare = self.ticket(FARE) * heads;
            self.prompt = Some(format!("{key}  {} · {} {} · ₺{fare}", tr("Otobüse bin", "Board the bus"), end.line, end.name));
            if input.pressed(set, Act::Use) || input.pressed(set, Act::Enter) {
                self.board_bus(id, fare);
            }
            return true;
        }
        let Some((s, yaw)) = stop else {
            // Nobody waits any more; the bus drives its line like every other.
            self.bus.id = 0;
            return false;
        };
        if (NIGHT[0]..NIGHT[1]).contains(&self.hour) {
            self.prompt = Some(tr("Gece otobüs yok. İlk sefer 05.30'da.", "No buses at night. The first one is at 5.30.").into());
            return false;
        }
        let t = heading(yaw).xz();
        let coming = |u: &Unit| {
            let d = s.xz() - u.car.pos.xz();
            (u.car.kind == cars::BUS && u.car.id == self.bus.id && !u.car.dead() && u.role == Role::Traffic && (d.dot(t) > -6.0 || d.len() > 60.0)).then_some(d.len())
        };
        let next = self.cars.iter().find_map(|u| Some((coming(u)?, u.run.as_ref()?.end.clone()?)));
        match next {
            Some((d, end)) => self.bus.due = Some((end, d / 8.5 + 3.0)),
            None if self.bus.rest <= 0.0 && self.wanted == 0 => {
                self.bus.id = 0;
                self.bus.rest = if self.send_bus(s.xz(), t) { 25.0 } else { 0.7 };
            }
            None => {}
        }
        false
    }
    /// Puts a bus on the road some way before a stop, out of sight, on a line that passes it.
    fn send_bus(&mut self, s: V2, t: V2) -> bool {
        let w = self.world.clone();
        let road = w.edges_near(s).into_iter().filter(|e| e.class == AVENUE).map(|e| (e.nearest(s).0, e)).filter(|x| x.0 < 9.5).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
        let Some(e) = road else { return false };
        let (i, j) = crate::world::node_ij(e.a);
        let (dx, dy) = crate::world::DIRS.at(e.dir);
        let b = ni(i + dx, j + dy);
        let (a, b) = if (w.node(b) - w.node(e.a)).dot(t) > 0.0 { (e.a, b) } else { (b, e.a) };
        let ends = self.ends_at(s);
        let Some((end, nodes)) = leads(&w, &ends, a, b) else { return false };
        let mut chain = lead_in(&w, s, [a, b]);
        let (Some(from), Some(to)) = (chain.pop_front(), chain.pop_front()) else { return false };
        let Some((path, class)) = track(&w, from, to, |c| LANE.at(c as usize), 8.0) else { return false };
        let (Some(p), Some(q)) = (path.first().copied(), path.get(1).copied()) else { return false };
        if (p - self.me.pos.xz()).len() < 80.0 || self.cars.iter().any(|c| (c.car.pos.xz() - p).len() < 16.0) {
            return false;
        }
        let seed = self.rng.u32();
        let i = self.add_car(cars::BUS, p.at(0.0), yaw_of((q - p).at(0.0)), Role::Traffic, seed);
        let Some(u) = self.cars.get_mut(i) else { return false };
        u.path = path.into_iter().skip(1).collect();
        (u.from, u.to, u.limit) = (from, to, crate::agents::pace_of(cars::BUS, class));
        u.rider = Some(Rider { dress: Dress::Driver, seed });
        u.car.vel = u.car.forward() * (u.limit * 0.6);
        u.car.rpm = 1500.0;
        chain.extend(nodes.into_iter().skip(1));
        u.run = Some(Box::new(Run { plan: chain, end: Some(end), ..Run::default() }));
        self.bus.id = u.car.id;
        true
    }
    fn board_bus(&mut self, id: u32, fare: i64) {
        if self.wanted > 0 {
            return self.note(tr("Şoför kapıyı kapattı. Polis peşindeyken binemezsin.", "The driver shuts the door. Not with the police after you."));
        }
        if self.job.as_ref().is_some_and(|j| j.load.held) {
            return self.note(tr("Elinde koliyle binemezsin.", "You can't board with a box in your arms."));
        }
        if self.me.money < fare {
            return self.note(tr("Paran yetmiyor.", "You can't afford it."));
        }
        self.cell.why = Some(["Otobüs bileti".into(), "Bus fare".into()]);
        self.earn(-fare);
        audio::ui(Snd::Cash);
        self.draw_weapon(0);
        let Some(u) = self.cars.iter().find(|u| u.car.id == id) else { return };
        let mut path = way_in(SEAT);
        path.insert(0, u.car.xf().inv_point(self.me.pos));
        (self.bus.id, self.bus.ask, self.bus.step) = (id, false, Some(Climb { path, gone: 0.0, inn: true }));
    }
    /// Walking between the pavement and his seat.
    pub fn climb(&mut self, dt: f32) {
        let id = self.bus.id;
        let Some(step) = &mut self.bus.step else { return };
        let bus = self.cars.iter().find(|u| u.car.id == id && !u.car.dead());
        // Whoever wants to get off goes first.
        let crowd = step.inn && step.gone <= 0.0 && bus.and_then(|u| u.run.as_ref()).is_some_and(|r| r.leaf < 0.8 || !r.swapped || r.moves.iter().any(|m| !m.inn || m.gone < 1.2));
        let Some((xf, yaw)) = bus.map(|u| (u.car.xf(), u.car.yaw)).filter(|x| (x.0.t - self.me.pos).len() < 14.0) else {
            (self.bus.step, self.bus.id) = (None, 0);
            self.me.pos.y = self.world.ground(self.me.pos.xz()).0;
            return;
        };
        if crowd {
            self.me.vel = V3::default();
            self.me.anim.step(V2::default(), dt);
            return;
        }
        step.gone += dt * STRIDE;
        let (p, d, left) = along(&step.path, step.gone);
        let inn = step.inn;
        self.me.pos = xf.point(p);
        if p.x > 1.4 {
            self.me.pos.y = self.world.ground(self.me.pos.xz()).0;
        }
        let turn = wrap_angle(yaw_of(xf.dir(d).xz().at(0.0)) - self.me.yaw);
        self.me.yaw = wrap_angle(self.me.yaw + turn * (1.0 - (-9.0 * dt).exp()));
        self.me.vel = V3::default();
        self.me.anim.step(v2(0.0, STRIDE), dt);
        if left > 0.0 {
            return;
        }
        self.bus.step = None;
        self.me.anim = Anim::new(1);
        if inn {
            (self.riding, self.bus.aboard) = (Some(id), true);
            self.me.look.x = yaw;
        } else {
            (self.bus.id, self.bus.rest) = (0, 20.0);
        }
    }
    /// Sitting in the bus: looking about, ringing the bell, getting off.
    pub fn commute(&mut self, input: &Input, set: &Settings, dt: f32) {
        let id = self.bus.id;
        let Some(u) = self.cars.iter().find(|u| u.car.id == id && self.riding == Some(id)) else {
            (self.riding, self.bus.aboard, self.bus.id) = (None, false, 0);
            return;
        };
        let (pos, yaw, v, dead) = (u.car.pos, u.car.yaw, u.car.vel.len(), u.car.dead() || u.role != Role::Traffic);
        let open = u.run.as_ref().is_some_and(|r| r.open.is_some());
        self.me.pos = pos;
        self.me.vel = V3::default();
        self.me.yaw = yaw;
        self.me.anim.step(V2::default(), dt);
        self.me.anim.sit = 1.0;
        let turning = input.mouse.len() > 0.5 || input.pad.is_some_and(|p| p.rx.unsigned_abs() > 9000);
        self.idle_look = if turning { 1.6 } else { (self.idle_look - dt).max(0.0) };
        if self.idle_look <= 0.0 && v > 2.0 && self.eye() == View::Third {
            self.me.look.x = wrap_angle(self.me.look.x + wrap_angle(yaw - self.me.look.x) * (1.0 - (-3.2 * dt).exp()));
        }
        if self.eye() == View::First {
            // As far round as a neck goes.
            self.me.look.x = wrap_angle(yaw + wrap_angle(self.me.look.x - yaw).clamp(-1.7, 1.7));
        }
        let off = input.pressed(set, Act::Use) || input.pressed(set, Act::Enter);
        if dead || (self.bus.ask || off) && open && v < 0.5 || off && v < 0.3 {
            return self.leave_bus();
        }
        if off && !self.bus.ask {
            self.bus.ask = true;
            audio::ui(Snd::Bell);
        }
        let key = |a: Act| config::key_name(set.key(a));
        if !self.bus.ask {
            let text = if open { tr("İn", "Get off") } else { tr("Sonraki durakta in", "Get off at the next stop") };
            self.prompt = Some(format!("{}  {text}", key(Act::Use)));
        }
        if input.pressed(set, Act::Jump) && self.wanted == 0 && self.script.as_ref().is_none_or(|s| s.timer.is_none()) {
            self.after = Some(After::Doze);
        }
    }
    fn leave_bus(&mut self) {
        let id = self.bus.id;
        (self.riding, self.bus.aboard, self.bus.ask) = (None, false, false);
        let Some(u) = self.cars.iter().find(|u| u.car.id == id) else { return };
        if !u.car.dead() {
            let mut path = way_in(SEAT);
            path.reverse();
            path.push(STEP + v3(0.7, 0.0, 0.0));
            self.me.pos = u.car.xf().point(SEAT);
            self.me.anim = Anim::new(1);
            self.bus.step = Some(Climb { path, gone: 0.3, inn: false });
            return;
        }
        (self.bus.id, self.bus.rest) = (0, 20.0);
        // Out of a wreck at once, as far as there is room.
        let (xf, yaw) = (u.car.xf(), u.car.yaw);
        let p = [2.6, 2.0, 3.4].into_iter().map(|x| xf.point(v3(x, 0.0, -4.4))).find(|p| (crate::phys::slide(&self.streamer, *p, 0.3, 1.8) - *p).len() < 0.05).unwrap_or(xf.point(v3(2.0, 0.0, -4.4)));
        self.me.pos = p.xz().at(self.world.ground(p.xz()).0);
        self.me.yaw = wrap_angle(yaw + PI * 0.5);
        self.me.look.x = self.me.yaw;
        self.me.anim = Anim::new(1);
        audio::vary(Snd::CarDoor, self.me.pos, 0.6, 0.72);
    }
    /// Asleep until the last stop; the time passes all the same.
    pub fn doze_off(&mut self) {
        let end = self.cars.iter().find(|u| u.car.id == self.bus.id).and_then(|u| u.run.as_ref()).and_then(|r| r.end.clone());
        (self.riding, self.bus.aboard, self.bus.ask, self.bus.id, self.bus.rest) = (None, false, false, 0, 20.0);
        if let Some(e) = end {
            // Along the road a little, so that he wakes on the pavement and not on the crossing.
            let p = self.world.node(e.node);
            let road = self.world.neighbours(e.node).find(|n| n.3 == AVENUE).map_or(p, |n| self.world.node(n.0));
            self.cell.cab = Some(p + (road - p).norm() * 26.0);
            self.cab_ride();
        }
    }
    /// People who wait at stops, get on and get off.
    pub fn bus_stops(&mut self, dt: f32) {
        let w = self.world.clone();
        let count = self.bodies.len();
        let mut landed = Vec::new();
        for u in self.cars.iter_mut().filter(|u| u.run.is_some()) {
            let xf = u.car.xf();
            let Some(run) = u.run.as_mut() else { continue };
            if !run.filled {
                run.filled = true;
                for _ in 0..2 + self.rng.below(4) {
                    let seed = self.rng.u32();
                    if let Some(k) = run.free(self.rng.below(SPOTS)) {
                        run.riders.push((k, Soul { body: body_for(Dress::Civil, seed, count), palette: palette(Dress::Civil, seed) }));
                    }
                }
            }
            if run.open.is_some() && run.leaf > 0.8 && !run.swapped {
                run.swapped = true;
                for i in 0..self.rng.below(3).min(run.riders.len()) {
                    let (k, soul) = run.riders.swap_remove(self.rng.below(run.riders.len()));
                    let mut path = way_in(spot(k));
                    path.reverse();
                    run.moves.push(Move { soul, spot: k, path, gone: -1.6 * i as f32, inn: false, anim: Anim::new(k as u32 + 9) });
                }
            }
            for m in &mut run.moves {
                m.gone += dt * STRIDE;
                m.anim.step(v2(0.0, if m.gone > 0.0 { STRIDE } else { 0.0 }), dt);
                if along(&m.path, m.gone).2 <= 0.0 {
                    if m.inn { run.riders.push((m.spot, m.soul)) } else { landed.push((m.soul, xf.point(STEP))) }
                }
            }
            run.moves.retain(|m| along(&m.path, m.gone).2 > 0.0);
            // One after the other, and only when everybody is out.
            run.hold = false;
            let Some((_, _, s)) = run.halt.filter(|_| run.open.is_some() && run.leaf > 0.8) else { continue };
            let door = xf.point(STEP).xz();
            let next = self
                .people
                .iter()
                .enumerate()
                .filter(|(_, p)| p.mind == Mind::Queue && (p.pos.xz() - s).len() < 6.0)
                .min_by(|a, b| (a.1.pos.xz() - door).len2().total_cmp(&(b.1.pos.xz() - door).len2()))
                .map(|x| x.0);
            let (Some(i), Some(k)) = (next, run.free(self.rng.below(SPOTS)).filter(|_| run.riders.len() < 9)) else { continue };
            run.hold = true;
            if run.moves.iter().any(|m| !m.inn || m.gone < 1.0) {
                continue;
            }
            if self.people.get(i).is_some_and(|p| (p.pos.xz() - door).len() < 0.45) {
                let p = self.people.swap_remove(i);
                run.moves.push(Move { soul: Soul { body: p.body, palette: p.palette }, spot: k, path: way_in(spot(k)), gone: 0.0, inn: true, anim: p.anim });
            } else if let Some(p) = self.people.get_mut(i) {
                p.path = VecDeque::from([door]);
                p.anim.phone = 0.0;
            }
        }
        for (soul, p) in landed {
            let id = self.next_id();
            let seed = self.rng.u32();
            let mut q = Person::new(id, Dress::Civil, seed, p.xz().at(w.ground(p.xz()).0), count);
            (q.body, q.palette, q.ground) = (soul.body, soul.palette, q.pos.y);
            q.keep_to_pavement(&w);
            self.people.push(q);
        }
        if self.tick.is_multiple_of(23) {
            self.queue_up();
        }
    }
    /// Passers-by stop to wait where few do; further off they are simply there already.
    fn queue_up(&mut self) {
        if !(6.0..23.5).contains(&self.hour) {
            return;
        }
        let here = self.focus.xz();
        let slot = self.day as i32 * 48 + (self.hour * 2.0) as i32;
        let all: Vec<(V3, f32)> = self.streamer.around(here, 1).flat_map(|t| &t.stops).copied().collect();
        self.bus.seen.retain(|_, s| *s == slot);
        for (s, yaw) in all {
            let far = (s.xz() - here).len();
            let key = (s.x as i32, s.z as i32);
            let want = (hash2(key.0, key.1, slot as u32) % 4) as usize;
            let there = self.people.iter().filter(|p| p.mind == Mind::Queue && (p.pos - s).len() < 28.0).count();
            if far > 100.0 || there >= want || self.people.iter().filter(|p| p.mind == Mind::Queue).count() >= 6 {
                continue;
            }
            let t = heading(yaw).xz();
            let place = |k: usize| s.xz() + t * [-0.9, 0.8, -0.1].at(k % 3) + t.perp() * [0.1, 0.0, 0.35].at(k % 3);
            let turn = Some(yaw_of((t.perp() * -1.0).at(0.0)));
            if self.age < 2.0 || far > 45.0 {
                if self.bus.seen.insert(key, slot).is_none() {
                    for k in there..want {
                        let (id, soul) = (self.next_id(), self.neighbour_at(s.xz()));
                        let mut p = Person::new(id, Dress::Civil, soul, place(k).at(s.y), self.bodies.len());
                        p.soul = soul;
                        p.drop_tools(&self.world);
                        (p.mind, p.turn, p.ground) = (Mind::Queue, turn, s.y);
                        p.anim.phone = f32::from(self.rng.chance(0.4));
                        self.people.push(p);
                    }
                }
            } else if self.rng.chance(0.25)
                && let Some(p) = self.people.iter_mut().find(|p| {
                    let d = (p.pos - s).xz();
                    p.mind == Mind::Walk && !p.inside && !p.script && p.dress == Dress::Civil && d.len() < 16.0 && d.dot(t.perp()) > -0.7
                })
            {
                (p.mind, p.turn, p.path) = (Mind::Queue, turn, VecDeque::from([place(there)]));
            }
        }
    }
    /// Number and destination over the windscreen.
    pub fn bus_sign(&mut self) {
        let ends: Vec<End> = self.cars.iter().filter(|u| (u.car.pos - self.cam.t).len() < 70.0).filter_map(|u| u.run.as_ref()?.end.clone()).collect();
        for e in ends {
            // Long names are set smaller, to stay within the glass.
            let name = crate::ui::upper(&format!("{} {}", e.line, e.name));
            let tall = (1.8 / name.chars().count() as f32).min(0.18);
            self.bus.signs.entry(e.line).or_insert_with(|| Rc::new(crate::wear::sign(&name, tall, [255, 190, 84, 40]).upload()));
        }
    }
    pub fn sign_of(&self, u: &Unit) -> Option<Shared> {
        self.bus.signs.get(&u.run.as_ref()?.end.as_ref()?.line).cloned()
    }
    #[cfg(feature = "probe")]
    pub fn probe_stop(&mut self, x: f32, z: f32) {
        let here = v2(x, z);
        let all: Vec<(V3, f32)> = self.streamer.around(self.me.pos.xz(), 2).flat_map(|t| &t.stops).copied().collect();
        println!("  {} stops about", all.len());
        let queue = |s: &V3| self.people.iter().filter(|p| p.mind == Mind::Queue && (p.pos - *s).len() < 5.0).count();
        if let Some((s, yaw)) = all.iter().max_by_key(|s| queue(&s.0)).filter(|s| z < -9e4 && queue(&s.0) > 0) {
            println!("  {} waiting here", queue(s));
            let p = s.xz() + heading(*yaw).xz() * 1.7;
            self.me.pos = p.at(self.world.ground(p).0);
            return;
        }
        let Some((s, yaw)) = all.into_iter().min_by(|a, b| (a.0.xz() - here).len2().total_cmp(&(b.0.xz() - here).len2())) else { return };
        let p = s.xz() + heading(yaw).xz() * 0.4;
        self.me.pos = p.at(self.world.ground(p).0);
        self.me.look = v2(yaw + PI * 0.75, -0.12);
        self.me.yaw = self.me.look.x;
    }
    #[cfg(feature = "probe")]
    pub fn probe_bus(&self) {
        let due = self.bus.due.as_ref().map(|d| (d.0.line, d.0.name, d.1));
        println!("  bus {} aboard {} ask {} due {due:?} rest {:.1} money {}", self.bus.id, self.bus.aboard, self.bus.ask, self.bus.rest, self.me.money);
        for u in self.cars.iter().filter(|u| u.run.is_some()) {
            let Some(r) = &u.run else { continue };
            println!(
                "    {} {:.0} m off, {:.1} m/s, line {:?}, {} corners left, halt {:?} open {:?} since {:.0}",
                u.car.id,
                (u.car.pos - self.me.pos).len(),
                u.car.speed(),
                r.end.as_ref().map(|e| (e.line, e.name)),
                r.plan.len(),
                r.halt.map(|h| (h.0 - u.car.pos.xz()).dot(h.1)),
                r.open,
                r.since
            );
            println!("      riders {} moves {} leaf {:.2} hold {}", r.riders.len(), r.moves.len(), r.leaf, r.hold);
        }
        println!("  {} waiting, step {}", self.people.iter().filter(|p| p.mind == Mind::Queue).count(), self.bus.step.is_some());
        // Cars that stand in one another.
        let mut twins = 0;
        for (i, a) in self.cars.iter().enumerate() {
            twins += self.cars.iter().skip(i + 1).filter(|b| crate::agents::overlap(a.car.kind, a.car.pos, a.car.yaw, &b.car)).count();
        }
        println!("  {} cars, {twins} standing in another", self.cars.len());
    }
}

/// The board at a stop, and line and next stop while riding.
pub fn plate(u: &mut Ui, g: &Game) {
    let place = |p: V2| g.world.district(p);
    let (line, head, foot) = if g.bus.aboard {
        let Some(r) = g.riding_car().and_then(|u| u.run.as_ref()) else { return };
        let Some(e) = &r.end else { return };
        let next = match (&r.halt, r.open.is_some()) {
            (Some(h), true) => format!("{}: {}", tr("Durak", "Stop"), place(h.2)),
            (Some(h), false) => format!("{}: {}", tr("Durağa giriyor", "Pulling in"), place(h.2)),
            _ if g.bus.ask => tr("Duracak", "Stopping").to_owned(),
            _ => tr("Boşluk: son durağa kadar uyukla", "Space: doze until the last stop").to_owned(),
        };
        (e.line, e.name, next)
    } else {
        let Some((e, left)) = &g.bus.due else { return };
        let stop = g.bus.stop.map_or("", place);
        (e.line, e.name, if *left < 50.0 { format!("{stop} · {:.0} {}", (left / 5.0).ceil() * 5.0, tr("sn", "s")) } else { format!("{stop} · 1 {}", tr("dk", "min")) })
    };
    let wide = u.measure(Font::Head, head).max(u.measure(Font::Text, &foot)) + 104.0;
    let (x, y) = ((u.w - wide) * 0.5, if g.script.is_some() || g.job.is_some() { 64.0 } else { 22.0 });
    u.rect(x, y, wide, 62.0, fade(PAPER, 0.95));
    u.rect(x, y, 72.0, 62.0, INK);
    u.mid(Font::Figure, x + 36.0, y + 10.0, &line.to_string(), MUSTARD);
    u.text(Font::Head, x + 88.0, y + 5.0, head, INK);
    u.text(Font::Text, x + 88.0, y + 35.0, &foot, fade(INK, 0.8));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phys::Car;
    #[test]
    fn a_bus_keeps_its_lane_past_parked_cars() {
        let way: Vec<_> = (0..60).map(|i| (i as f32 * 1.5, v2(0.0, i as f32 * -1.5), v2(0.0, -1.0))).collect();
        let mut path = VecDeque::from([v2(0.0, -100.0)]);
        let gap = 48.0;
        crate::agents::swing(&mut path, &way, -1.9, [gap - 18.0, gap + 17.0]);
        let off = |s: f32| path.iter().filter(|q| (q.y + s).abs() < 0.8).map(|q| q.x.abs()).fold(0.0, f32::max);
        assert!(off(gap - 20.0) < 0.05 && off(gap + 18.0) < 0.05);
        assert!((off(gap) - 1.9).abs() < 0.05);
    }
    #[test]
    fn stops_stand_in_every_city_and_fit_their_kerb() {
        let w = World::generate();
        let all = stops(&w);
        for c in 0..crate::world::CITIES {
            assert!(all.iter().filter(|p| city_of(&w, **p) == Some(c)).count() > 10, "city {c}");
        }
        let seat = way_in(SEAT);
        assert!(along(&seat, 1e3).0 == SEAT && along(&seat, 0.0).0 == STEP);
        assert!((0..SPOTS).all(|k| (spot(k) - SEAT).len() > 0.8));
    }
    #[test]
    fn every_city_has_lines_that_lead_somewhere() {
        let w = World::generate();
        for city in 0..crate::world::CITIES {
            let all = ends(&w, city);
            println!("seen, {:?}", all.iter().map(|e| (e.line, e.name)).collect::<Vec<_>>());
            assert!(all.len() >= 4, "too few lines in city {city}");
            let mut lost = 0;
            for e in &all {
                // Out of the terminus again, whichever way the bus came.
                for n in w.neighbours(e.node) {
                    match leads(&w, &all, n.0, e.node) {
                        Some((to, nodes)) => {
                            assert_ne!(to.line, e.line);
                            assert!(nodes.iter().zip(nodes.iter().skip(1)).all(|(a, b)| w.neighbours(*a).any(|n| n.0 == *b)), "a line leaves the road");
                        }
                        None => lost += 1,
                    }
                }
            }
            println!("seen, {lost} lost");
            assert!(lost <= 3, "{lost} ways out of a terminus lead nowhere");
        }
    }
    #[test]
    fn no_car_is_put_down_in_another() {
        let other = Car { kind: cars::VAN, pos: v3(4.0, 0.0, 0.0), yaw: PI * 0.5, ..Car::default() };
        // Nose to tail the gap has to be as long as the cars; side by side it does not.
        assert!(crate::agents::overlap(cars::SEDAN, v3(0.0, 0.0, 0.0), PI * 0.5, &other));
        assert!(!crate::agents::overlap(cars::SEDAN, v3(-1.8, 0.0, 0.0), PI * 0.5, &other));
        assert!(!crate::agents::overlap(cars::SEDAN, v3(4.0, 0.0, 2.6), PI * 0.5, &other));
    }
}
