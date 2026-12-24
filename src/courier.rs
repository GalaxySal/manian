//! The courier: a van at the kerb, a walk to the door with the parcel, and a ring at the bell when Selim is in.
use crate::agents::{Mind, Person, Rider, Role, lane_ahead, overlap, pace_of, swing, track};
use crate::audio::{self, Snd};
use crate::cargo::{self, FIRMS};
use crate::cars;
use crate::game::{After, Game};
use crate::mall::{RIHTIM, Stage, front};
use crate::math::*;
use crate::people::Dress;
use crate::phys::Car;
use crate::ui::tr;
use crate::world::{LANE, ni, node_ij};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Leg {
    /// The van is on its way.
    #[default]
    Come,
    /// Beside the van until it is time.
    Van,
    Walk,
    Inside,
    Back,
    /// The van pulls out again.
    Off,
    /// Ringing, and then standing in the open door.
    Bell,
    Door,
}
#[derive(Default)]
pub struct Visit {
    leg: Leg,
    /// Orders in their arms; these wait for them instead of the clock.
    pub orders: Vec<u32>,
    firm: usize,
    id: u32,
    van: u32,
    kerb: V2,
    door: V2,
    /// Where the van stands, which way the road runs, and how far that is from its lane.
    stand: V2,
    along: V2,
    out: f32,
    turned: bool,
    /// Corners still ahead of the van.
    plan: VecDeque<usize>,
    wait: f32,
}
/// Firms that bring parcels to doors.
pub const CREWS: usize = FIRMS.len();
/// Hours beforehand that the van sets out, metres it is worth sending for, and seconds the bell is given.
const EARLY: f32 = 0.35;
const NEAR: f32 = 110.0;
const PATIENCE: f32 = 40.0;
/// Longest a walk between the kerb and the door may take.
const STUCK: f32 = 15.0;
/// Longest the van may be on the road before the round goes on without it.
const LOST: f32 = 150.0;

/// Vests and caps in the firm's own colour.
pub fn cloth(firm: usize) -> [f32; 4] {
    let [r, g, b, _] = FIRMS.get(firm).map_or([120; 4], |f| f.color);
    [f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 0.2]
}
/// Seed of somebody who works for a firm.
pub fn hand(seed: u32, firm: usize) -> u32 {
    (seed >> 4) * CREWS as u32 + firm as u32
}
/// Whether a place on the ground lies under a car or right beside it.
fn within(c: &Car, p: V2) -> bool {
    let (l, w) = cars::SPECS.get(c.kind).map_or((4.0, 1.8), |s| (s.l, s.w));
    let d = p - c.pos.xz();
    d.dot(c.forward().xz()).abs() < l * 0.5 + 0.35 && d.dot(c.right().xz()).abs() < w * 0.5 + 0.35
}
impl Game {
    /// Orders for the family's door that arrive within so many hours.
    fn due_at_door(&self, within: f32) -> Vec<u32> {
        let now = self.hours();
        self.mall.orders.iter().filter(|o| o.branch == 0 && o.stage == Stage::Road && o.due <= now + within).map(|o| o.no).collect()
    }
    fn in_house(&self) -> bool {
        self.room.as_ref().is_some_and(|r| self.homes.first() == Some(&r.building.id))
    }
    fn courier(&mut self) -> Option<&mut Person> {
        let id = self.visit.as_ref()?.id;
        self.people.iter_mut().find(|p| p.id == id && p.mind == Mind::Courier)
    }
    fn send_in(&mut self, at: V3, yaw: f32, firm: usize, laden: bool) -> u32 {
        let id = self.next_id();
        let mut p = Person::new(id, Dress::Courier, self.crew(firm), at, self.bodies.len());
        (p.mind, p.script, p.inside, p.yaw, p.ground) = (Mind::Courier, true, self.room.is_some(), yaw, at.y);
        p.anim.carry = f32::from(laden);
        self.people.push(p);
        id
    }
    /// Seed of whoever drives that firm's round today.
    fn crew(&self, firm: usize) -> u32 {
        hand(hash(firm as u32 ^ self.day), firm)
    }
    fn send_away(&mut self) {
        self.people.retain(|p| p.mind != Mind::Courier);
    }
    /// Puts the orders into Selim's hands or on his mat without a message.
    fn handed(&mut self) -> Vec<u32> {
        let list = self.visit.as_mut().map(|v| std::mem::take(&mut v.orders)).unwrap_or_default();
        for o in self.mall.orders.iter_mut().filter(|o| list.contains(&o.no)) {
            o.stage = Stage::There;
        }
        list
    }
    pub fn run_courier(&mut self, dt: f32) {
        let calm = self.film.is_none() && self.me.hp > 0.0 && self.wanted == 0 && !self.sleep.on;
        let Some(v) = &self.visit else {
            if calm && self.after.is_none() {
                self.call_courier();
            }
            return;
        };
        let (leg, id, van, kerb, door, now) = (v.leg, v.id, v.van, v.kerb, v.door, self.hours());
        // Whoever is frightened off or left behind drops it at the door all the same.
        let indoors = self.room.is_some();
        let outside = matches!(leg, Leg::Come | Leg::Van | Leg::Walk | Leg::Inside | Leg::Back | Leg::Off);
        let lost = matches!(leg, Leg::Van | Leg::Walk | Leg::Back) && !self.people.iter().any(|p| p.id == id && p.mind == Mind::Courier)
            || leg == Leg::Come && !self.cars.iter().any(|c| c.car.id == van && c.role == Role::Traffic && c.rider.is_some());
        let left = matches!(leg, Leg::Bell | Leg::Door) && !self.in_house();
        if !calm && leg != Leg::Door || outside && indoors || lost || left {
            self.send_away();
            self.visit = None;
            self.cars.retain(|c| c.car.id != van || !indoors || self.riding == Some(van));
            return;
        }
        let wait = self.visit.as_mut().map_or(0.0, |v| {
            v.wait -= dt;
            v.wait
        });
        let next = match leg {
            Leg::Come => {
                if wait < -LOST {
                    self.visit = None;
                    return;
                }
                let (stand, along) = self.visit.as_ref().map(|v| (v.stand, v.along)).unwrap_or_default();
                let u = self.cars.iter_mut().find(|c| c.car.id == van).filter(|u| (stand - u.car.pos.xz()).dot(along) < 1.2 && u.car.vel.len() < 0.35);
                let halted = u.map(|u| {
                    (u.role, u.rider, u.stuck, u.wait) = (Role::Parked, None, 0.0, 0.0);
                    audio::play(Snd::CarDoor, u.car.pos, 0.7);
                });
                halted.map(|()| {
                    let firm = self.visit.as_ref().map_or(0, |v| v.firm);
                    let id = self.send_in(kerb.at(self.world.ground(kerb).0), yaw_of((door - kerb).at(0.0)), firm, true);
                    if let Some(v) = &mut self.visit {
                        v.id = id;
                    }
                    (Leg::Van, 0.0)
                })
            }
            Leg::Van => {
                self.courier_step(None, dt);
                let due = self.mall.orders.iter().any(|o| self.visit.as_ref().is_some_and(|v| v.orders.contains(&o.no)) && now >= o.due);
                due.then_some((Leg::Walk, 0.0))
            }
            Leg::Walk => {
                // Stops for whoever stands in front of them.
                let me = self.me.pos.xz();
                let met = self.courier().is_some_and(|p| (p.pos.xz() - me).len() < 1.7) && self.riding.is_none();
                let there = self.courier_step((!met).then_some(door), dt);
                (there || !met && wait < -STUCK).then(|| {
                    audio::play(Snd::Door, door.at(self.me.pos.y), 0.6);
                    self.send_away();
                    (Leg::Inside, 5.0)
                })
            }
            Leg::Inside => (wait <= 0.0).then(|| {
                // The clock takes over again, and with it the message.
                if let Some(v) = &mut self.visit {
                    v.orders.clear();
                }
                let at = door.at(self.world.ground(door).0);
                let (yaw, firm) = (yaw_of((kerb - door).at(0.0)), self.visit.as_ref().map_or(0, |v| v.firm));
                let id = self.send_in(at, yaw, firm, false);
                if let Some(v) = &mut self.visit {
                    v.id = id;
                }
                audio::play(Snd::Door, at, 0.6);
                (Leg::Back, 0.0)
            }),
            Leg::Back => {
                let there = self.courier_step(Some(kerb), dt);
                if there || wait < -STUCK { self.set_off(van, kerb) } else { None }
            }
            Leg::Off => {
                if wait <= 0.0 {
                    self.visit = None;
                }
                None
            }
            Leg::Bell => {
                if wait <= 0.0 {
                    self.visit = None;
                }
                None
            }
            Leg::Door => {
                let hold = wait > 0.0;
                if let Some(p) = self.courier() {
                    p.anim.carry = approach(p.anim.carry, f32::from(hold), dt * 3.0);
                }
                if !hold && self.visit.as_ref().is_some_and(|v| !v.orders.is_empty()) {
                    self.handed();
                    audio::ui(Snd::Click);
                }
                if wait < -1.5 && self.line.is_none() && self.after.is_none() {
                    self.after = Some(After::Shut);
                }
                None
            }
        };
        if let (Some((l, w)), Some(v)) = (next, &mut self.visit) {
            (v.leg, v.wait) = (l, w);
        }
    }
    /// Looks for a parcel that is nearly there while Selim is about.
    fn call_courier(&mut self) {
        if self.in_house() {
            let orders = self.due_at_door(0.0);
            if !orders.is_empty() && (8.0..22.0).contains(&self.hour) {
                let firm = self.firm_of(&orders);
                self.visit = Some(Visit { leg: Leg::Bell, orders, firm, wait: PATIENCE, ..Visit::default() });
                self.ring();
            }
            return;
        }
        let orders = if self.room.is_none() { self.due_at_door(EARLY) } else { Vec::new() };
        let Some(home) = self.homes.first().copied().filter(|_| !orders.is_empty()) else { return };
        let here = self.me.pos.xz();
        let Some(b) = self.streamer.around(here, 2).flat_map(|t| &t.buildings).find(|b| b.id == home).copied() else { return };
        let door = (b.door_pos() + b.frame().z * 0.3).xz();
        if (door - here).len() > NEAR || !self.tick.is_multiple_of(30) {
            return;
        }
        let Some((stand, along, out)) = self.berth_near(door) else { return };
        let w = self.world.clone();
        let Some(e) = w.edges_near(door).into_iter().min_by(|a, b| a.nearest(door).0.total_cmp(&b.nearest(door).0)) else { return };
        let ((i, j), (dx, dy)) = (node_ij(e.a), crate::world::DIRS.at(e.dir));
        let b = ni(i + dx, j + dy);
        let last = if (w.node(b) - w.node(e.a)).dot(along) > 0.0 { [e.a, b] } else { [b, e.a] };
        let mut plan = crate::bus::lead_in(&w, stand, last);
        let (Some(from), Some(to)) = (plan.pop_front(), plan.pop_front()) else { return };
        let Some((path, class)) = track(&w, from, to, |c| LANE.at(c as usize), 8.0) else { return };
        let (Some(p), Some(q)) = (path.first().copied(), path.get(1).copied()) else { return };
        if (p - here).len() < 75.0 || (stand - p).len() < 60.0 || self.cars.iter().any(|c| (c.car.pos.xz() - p).len() < 14.0) {
            return;
        }
        let firm = self.firm_of(&orders);
        let seed = self.crew(firm);
        let n = self.add_car(cars::VAN, p.at(0.0), yaw_of((q - p).at(0.0)), Role::Traffic, seed);
        let Some(u) = self.cars.get_mut(n) else { return };
        (u.car.livery, u.car.tint) = (firm as u8 + 1, cargo::body_paint(firm));
        u.path = path.into_iter().skip(1).collect();
        (u.from, u.to, u.limit) = (from, to, pace_of(cars::VAN, class));
        u.rider = Some(Rider { dress: Dress::Courier, seed });
        u.car.vel = u.car.forward() * (u.limit * 0.6);
        u.car.rpm = 1500.0;
        let van = u.car.id;
        self.visit = Some(Visit { leg: Leg::Come, orders, firm, van, kerb: stand + along.perp() * 1.7, door, stand, along, out, plan, ..Visit::default() });
    }
    /// A place to stand near a door that the van can reach past the cars there: at the kerb, else beside them in its lane.
    fn berth_near(&self, door: V2) -> Option<(V2, V2, f32)> {
        let (kerb, yaw) = self.kerb(door);
        let along = heading(yaw).xz();
        let class = self.world.edges_near(door).iter().map(|e| (e.nearest(door).0, e.class)).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
        let wide = (crate::world::HALF_W.at(class as usize) - 1.15).max(1.2) - LANE.at(class as usize);
        let free = |q: V2| self.cars.iter().all(|c| c.car.vel.len2() > 0.1 || !overlap(cars::VAN, q.at(0.0), yaw, &c.car));
        // The way across the pavement leads between the cars, not through them.
        let walk = |q: V2| {
            let (a, k) = (q + along.perp() * 1.7, 12);
            self.cars.iter().all(|c| c.car.vel.len2() > 0.1 || (0..=k).all(|i| (a.lerp(door, i as f32 / k as f32) - c.car.pos.xz()).len() > 2.4 || !within(&c.car, a.lerp(door, i as f32 / k as f32))))
        };
        [wide.max(0.0), 0.0].into_iter().find_map(|out| {
            let lane = kerb + along.perp() * (out - wide);
            [0.0, 2.5, -2.5, 5.0, -5.0, 8.0, -8.0].into_iter().map(|s| lane + along * s).find_map(|q| {
                let swept = (-6..=6).all(|k| {
                    let s = k as f32 * 2.0;
                    free(q + along * s - along.perp() * (out * smooth(2.0, 15.0, s.abs())))
                });
                (swept && walk(q)).then_some((q, along, out))
            })
        })
    }
    /// Back behind the wheel, or left standing on the pavement if somebody took the van.
    fn set_off(&mut self, van: u32, kerb: V2) -> Option<(Leg, f32)> {
        let firm = self.visit.as_ref().map_or(0, |v| v.firm);
        let seed = self.crew(firm);
        let mine = self.riding == Some(van);
        let Some(u) = self.cars.iter_mut().find(|u| u.car.id == van && !u.car.dead() && !mine && (u.car.pos.xz() - kerb).len() < 6.0) else {
            let w = self.world.clone();
            if let Some(p) = self.courier() {
                (p.mind, p.script) = (Mind::Walk, false);
                p.keep_to_pavement(&w);
            }
            self.visit = None;
            return None;
        };
        (u.role, u.rider) = (Role::Traffic, Some(Rider { dress: Dress::Courier, seed }));
        audio::play(Snd::CarDoor, u.car.pos, 0.7);
        self.send_away();
        Some((Leg::Off, 8.0))
    }
    fn van_is(&self, i: usize, leg: Leg) -> bool {
        self.visit.as_ref().is_some_and(|v| v.leg == leg && self.cars.get(i).is_some_and(|u| u.car.id == v.van))
    }
    /// The next corner on the van's round.
    pub fn round_on(&mut self, i: usize, to: usize) -> Option<usize> {
        if !self.van_is(i, Leg::Come) {
            return None;
        }
        let w = self.world.clone();
        let plan = &mut self.visit.as_mut()?.plan;
        while plan.front() == Some(&to) {
            plan.pop_front();
        }
        plan.front().copied().filter(|n| w.neighbours(to).any(|x| x.0 == *n))
    }
    /// Metres to where the van is to stand, once it is on that stretch of road.
    pub fn van_berth(&mut self, i: usize) -> Option<f32> {
        if !self.van_is(i, Leg::Come) {
            return None;
        }
        let (v, u) = (self.visit.as_mut()?, self.cars.get_mut(i)?);
        let p = u.car.pos.xz();
        let gap = (v.stand - p).dot(v.along);
        if u.car.forward().xz().dot(v.along) < 0.8 || (v.stand - p).cross(v.along).abs() > 6.0 || !(-6.0..42.0).contains(&gap) {
            return None;
        }
        if !v.turned && gap > 18.0 {
            v.turned = true;
            let way = lane_ahead(&u.path, p, gap + 26.0);
            if v.out > 0.1 {
                swing(&mut u.path, &way, -v.out, [gap - 17.0, gap + 18.0]);
            }
        }
        Some(gap)
    }
    pub fn van_leaving(&self, i: usize) -> bool {
        self.van_is(i, Leg::Off)
    }
    fn firm_of(&self, orders: &[u32]) -> usize {
        self.mall.orders.iter().find(|o| orders.contains(&o.no)).map_or(0, |o| o.firm)
    }
    fn ring(&self) {
        // Upstairs it is heard from the hall.
        let ground = self.room.as_ref().filter(|r| r.floor == 0);
        let at = ground.map_or(self.me.pos + UP * 1.9, |r| r.frame.point(r.entry) + UP * 1.9);
        audio::play(Snd::Bell, at, if ground.is_some() { 1.0 } else { 0.5 });
    }
    /// One step towards a place on the ground; true once there.
    fn courier_step(&mut self, goal: Option<V2>, dt: f32) -> bool {
        let Some(id) = self.courier().map(|p| p.id) else { return false };
        self.pace_to(id, Mind::Courier, goal, None, dt)
    }
    fn greeting(&self, orders: &[u32]) -> [String; 2] {
        let Some(o) = self.mall.orders.iter().find(|o| orders.contains(&o.no)) else { return Default::default() };
        let ([a, b], no) = (front(o.store).name, o.number());
        match (orders.len(), o.store) {
            (1, RIHTIM) => [format!("Selim Bey, {a} üzerinden bir gönderiniz var. {no}. Buyurun."), format!("Mr Karaca, something for you from {b}. {no}. Here you are.")],
            (1, _) => [format!("Merhaba, {a} siparişiniz. {no}. İyi günlerde kullanın."), format!("Hello, your {b} order, {no}. Enjoy it.")],
            (n, _) => [format!("Merhaba, bugün {n} paketiniz var. İlki {a}. Buyurun."), format!("Hello, {n} parcels for you today, the first from {b}. Here you are.")],
        }
    }
    fn courier_name(&self) -> String {
        let firm = self.visit.as_ref().map_or(0, |v| v.firm);
        format!("{} · {}", tr("Kurye", "Courier"), FIRMS.get(firm).map_or("", |f| f.name))
    }
    /// The bell while he is in, or the parcel itself when he meets the courier outside; true when it takes the key.
    pub fn meet_courier(&mut self, key: &str, hit: bool) -> bool {
        let Some(v) = &self.visit else { return false };
        let me = self.me.pos;
        match v.leg {
            Leg::Bell => {
                let near = self.room.as_ref().is_some_and(|r| r.floor == 0 && (r.frame.point(r.entry) - me).xz().len() < 1.6);
                if !near {
                    return false;
                }
                self.prompt = Some(format!("{key}  {}", tr("Kapıyı aç: kurye", "Answer the door: courier")));
                if hit {
                    self.after = Some(After::Answer);
                }
                true
            }
            Leg::Van | Leg::Walk => {
                let orders = v.orders.clone();
                if self.courier().is_none_or(|p| (p.pos - me).xz().len() > 1.9) || self.line.is_some() {
                    return false;
                }
                self.prompt = Some(format!("{key}  {}", tr("Paketi elden al", "Take the parcel")));
                if hit {
                    let (who, text) = (self.courier_name(), self.greeting(&orders));
                    self.speak_line(who, text);
                    for no in self.handed() {
                        self.unpack(no);
                    }
                    if let Some(p) = self.courier() {
                        p.anim.carry = 0.0;
                    }
                    if let Some(v) = &mut self.visit {
                        v.leg = Leg::Back;
                    }
                }
                true
            }
            _ => false,
        }
    }
    /// The door is open: the courier stands on the mat, Selim a step back from it.
    pub fn answer_door(&mut self) {
        let Some((at, back, facing)) = self.room.as_ref().map(|r| {
            let at = r.frame.point(r.entry + v3(0.25, 0.0, 0.1));
            let back = r.slide(r.frame.point(r.entry + v3(0.0, 0.0, -1.35)), 0.25);
            (at, back, yaw_of(back - at))
        }) else {
            return;
        };
        let Some(v) = &self.visit else { return };
        let (firm, orders) = (v.firm, v.orders.clone());
        self.me.pos = back;
        self.me.vel = V3::default();
        self.me.look = v2(wrap_angle(facing + PI), -0.06);
        self.me.yaw = self.me.look.x;
        let id = self.send_in(at, facing, firm, true);
        audio::play(Snd::Door, at, 0.8);
        let (who, text) = (self.courier_name(), self.greeting(&orders));
        let left = self.speak_line(who, text);
        if let Some(v) = &mut self.visit {
            (v.leg, v.id, v.wait) = (Leg::Door, id, left * 0.6);
        }
    }
    pub fn shut_door(&mut self) {
        self.send_away();
        self.visit = None;
        audio::play(Snd::Door, self.me.pos, 0.8);
    }
    /// An order due in a moment: in front of the house, or with him at home.
    #[cfg(feature = "probe")]
    pub fn probe_courier(&mut self, inside: bool) {
        self.probe_doormat();
        self.hour = 11.0;
        let (day, now) = (self.day, self.hours());
        self.mall.orders.clear();
        let line = crate::mall::Line { code: 2, paid: crate::mall::price(day, 2), fate: crate::mall::Fate::New };
        self.mall.orders.push(crate::mall::Order {
            no: 1041,
            store: 0,
            stage: Stage::Road,
            sent: now,
            due: now + if inside { 0.02 } else { 0.17 },
            branch: 0,
            firm: 1,
            postage: 0,
            who: 0,
            lines: vec![line],
        });
        if !inside && let Some(b) = self.room.as_ref().map(|r| r.building) {
            let f = b.frame();
            let p = b.door_pos() + f.z * 4.0 + f.x * 15.0;
            (self.room, self.me.pos) = (None, p.xz().at(self.world.ground(p.xz()).0));
            self.people.retain(|p| !p.inside);
            self.me.look = v2(yaw_of(f.x), -0.05);
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_visit(&mut self) {
        println!("  visit {:?} orders {:?}", self.visit.as_ref().map(|v| (v.leg, v.orders.clone(), v.wait)), self.mall.orders.iter().map(|o| (o.number(), o.stage)).collect::<Vec<_>>());
        if let Some(v) = &self.visit
            && self.room.is_none()
        {
            let (mid, way) = ((v.kerb + v.door) * 0.5, (v.door - v.kerb).norm());
            let p = mid - way * 1.0 + way.perp() * 4.6;
            self.me.pos = p.at(self.world.ground(p).0);
            self.me.look = v2(yaw_of((mid - p).at(0.0)), -0.1);
        }
    }
}
