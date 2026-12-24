//! Work with a light lorry: hands who load and unload it, tying down, the tipper, and goods that slide.
use crate::agents::{Mind, Person};
use crate::agents::{Role, Unit};
use crate::audio::{self, Snd};
use crate::cargo::Firm;
use crate::cars;
use crate::city::Use;
use crate::config::{self, Act, Input, Settings};
use crate::game::{Game, JobKind};
use crate::lorry::{self, Bed, Form, Goods};
use crate::math::*;
use crate::people::Dress;
use crate::render::{Object, Puff, Scene};
use crate::skill::Skill;
use crate::ui::tr;
use crate::world::{COUNTRY, HI, LO, World, Zone, ci};

/// Where goods are fetched and where they go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Depot,
    Farm,
    Home,
    Door,
    /// The warehouses of a harbour, and a clearing by a road through the woods.
    Quay,
    Wood,
    /// A grocer or a kitchen.
    Shop,
}
/// What sets a lorry firm apart from the parcel firms.
pub struct Haul {
    /// Bodies the firm lends to a newcomer and to somebody it knows.
    pub lends: [Form; 2],
    pub forms: &'static [Form],
    pub from: Place,
    pub to: Place,
    /// Whether the farms it serves grow grapes.
    pub vines: bool,
}
impl Haul {
    fn goods(&self, form: Form) -> Goods {
        match (self.from, form) {
            (Place::Farm, Form::Tip) => Goods::Grain,
            (Place::Farm, _) if self.vines => Goods::Grapes,
            (Place::Quay, _) => Goods::Fish,
            (Place::Wood, _) => Goods::Logs,
            (Place::Farm, Form::Cold) => Goods::Churns,
            (Place::Farm, _) => Goods::Crates,
            (Place::Home, _) => Goods::Boxes,
            (_, Form::Tip) => Goods::Gravel,
            _ => Goods::Bricks,
        }
    }
}

/// Pieces a job is made of.
const LOT: u8 = 12;
/// How near a lorry has to stand to be worked on.
const REACH: f32 = 13.0;
/// Seconds after which a hand held up on the way carries on regardless.
const PATIENCE: f32 = 9.0;

/// A piece that fell off a lorry.
pub struct Dropped {
    goods: Goods,
    look: usize,
    pos: V3,
    vel: V3,
    yaw: f32,
    /// How far it has rolled over, and seconds since it fell.
    turn: f32,
    age: f32,
}
/// What one piece takes off the worth of a job when it falls, and what putting it back restores.
const LOSS: [f32; 2] = [0.09, 0.07];

struct Hand {
    id: u32,
    laden: bool,
    leg: usize,
    /// Walking towards the lorry.
    out: bool,
    clock: f32,
}
/// The place where a lorry is being loaded or unloaded.
pub struct Yard {
    kerb: V2,
    yaw: f32,
    pile: V2,
    goods: Goods,
    stock: u8,
    loading: bool,
    hands: Vec<Hand>,
    /// The lorry standing here.
    truck: u32,
    /// Gravel on the ground, 0..1, and where it lies.
    heap: f32,
    spill: V2,
    pour: f32,
    done: bool,
}

/// Where somebody stands at the tail of a lorry, and beside its rear corner.
fn tail(u: &Unit, pile: V2, k: usize) -> [V2; 2] {
    let r = lorry::room(u.car.bed.form);
    let xf = u.car.xf();
    let side = if xf.inv_point(pile.at(u.car.pos.y)).x >= 0.0 { 1.0 } else { -1.0 };
    let shy = k as f32 * 0.75 - 0.35;
    [xf.point(v3(side * (r.half + 0.75), 0.0, r.b + 0.85 + k as f32 * 0.3)).xz(), xf.point(v3(side * 0.05 + shy, 0.0, r.b + 0.75)).xz()]
}

impl Game {
    fn lorry(&self, id: u32) -> Option<&Unit> {
        self.cars.iter().find(|u| u.car.id == id && u.car.bed.form != Form::None && !u.car.dead())
    }
    fn bed(&mut self, id: u32) -> Option<&mut Bed> {
        self.cars.iter_mut().find(|u| u.car.id == id).map(|u| &mut u.car.bed)
    }
    /// The nearest place of a kind to start from, at the kerb.
    pub fn haul_from(&self, h: &Haul, firm: usize) -> Option<V2> {
        let me = self.me.pos.xz();
        let land = self.world.land_at(me);
        let near = |a: &V2, b: &V2| (*a - me).len2().total_cmp(&(*b - me).len2());
        let at = match h.from {
            Place::Farm => self.world.farms.iter().map(|f| f.gate).filter(|p| self.world.land_at(*p) == land).min_by(near)?,
            Place::Depot => self.nearest_by(&|b| b.usage == Use::Hall && b.id as usize % 3 == firm % 3)?.door_pos().xz(),
            Place::Quay => self.nearest_by(&|b| b.usage == Use::Hall && b.zone == Zone::Port && self.world.land_at(b.door_pos().xz()) == land)?.door_pos().xz(),
            Place::Wood => self.clearing(land)?,
            Place::Home | Place::Door | Place::Shop => self.nearest_by(&|b| b.usage == Use::Home && !self.homes.contains(&b.id) && (b.door_pos().xz() - me).len() > 45.0)?.door_pos().xz(),
        };
        Some(self.kerb(at).0)
    }
    /// The nearest straight piece of country road with trees on either side.
    fn clearing(&self, land: u8) -> Option<V2> {
        let me = self.me.pos.xz();
        let (i, j) = World::cell_of(me);
        for r in 1..60 {
            let ring = (-r..=r).flat_map(|b| (-r..=r).map(move |a| (a, b))).filter(|c: &(i32, i32)| c.0.abs().max(c.1.abs()) == r).map(|c| (i + c.0, j + c.1));
            let found = ring
                .filter(|c| (LO + 2..HI - 2).contains(&c.0) && (LO + 2..HI - 2).contains(&c.1) && self.world.land_of(*c) == land && self.world.zone.at(ci(c.0, c.1)) == Zone::Wild)
                .flat_map(|c| self.world.edges_in(c.0, c.1, c.0, c.1))
                .filter(|e| e.class == COUNTRY)
                .filter_map(|e| Some(e.pts.first()?.lerp(*e.pts.last()?, 0.5)))
                .filter(|p| crate::chunk::forest(&self.world, *p) > 0.5 && self.world.deck(*p).is_none())
                .min_by(|a, b| (*a - me).len2().total_cmp(&(*b - me).len2()));
            if found.is_some() {
                return found;
            }
        }
        None
    }
    /// Drops whatever is going on at a yard.
    pub fn close_yard(&mut self) {
        if let Some(y) = self.yard.take() {
            self.people.retain(|p| !y.hands.iter().any(|h| h.id == p.id));
        }
    }
    fn open_yard(&mut self, target: V2, firm: usize, goods: Goods, loading: bool) {
        self.close_yard();
        let (kerb, yaw) = self.kerb(target);
        let (d, right) = (heading(yaw).xz(), heading(yaw).xz().perp());
        let mut y =
            Yard { kerb, yaw, pile: kerb - d * 4.4 + right * 2.7, goods, stock: if loading { LOT } else { 0 }, loading, hands: Vec::new(), truck: 0, heap: 0.0, spill: kerb, pour: 0.0, done: false };
        let mut seed = self.rng.u32();
        for k in 0..if goods.loose() { 1 } else { 2 } {
            seed = hash(seed);
            let q = y.pile + d * (k as f32 * 1.1 - 0.4) + right * 0.9;
            let id = self.next_id();
            let mut p = Person::new(id, Dress::Courier, crate::courier::hand(seed, firm), q.at(self.world.ground(q).0), self.bodies.len());
            (p.mind, p.yaw, p.ground) = (Mind::Loader, yaw - PI * 0.5, p.pos.y);
            self.people.push(p);
            y.hands.push(Hand { id, laden: false, leg: 0, out: false, clock: -1.6 * k as f32 });
        }
        self.yard = Some(y);
    }
    /// Leaves one of the firm's lorries at the kerb.
    fn lend_lorry(&mut self, form: Form, firm: usize) -> u32 {
        let Some((kerb, yaw)) = self.yard.as_ref().map(|y| (y.kerb, y.yaw)) else { return 0 };
        self.cars.retain(|c| c.role == Role::Player || (c.car.pos.xz() - kerb).len() > 7.5);
        let i = self.add_car(form.kind(), kerb.at(0.0), yaw, Role::Loose, self.day);
        let Some(u) = self.cars.get_mut(i) else { return 0 };
        u.touched = true;
        u.car.bed = Bed::new(form);
        (u.car.livery, u.car.tint) = (firm as u8 + 1, crate::cargo::body_paint(firm));
        u.car.id
    }
    /// A lorry shift, from the place of loading to the last piece on the ground.
    pub fn run_haul(&mut self, (firm, f, h): (usize, &Firm, &Haul), input: &Input, set: &Settings, dt: f32) {
        let here = self.me.pos.xz();
        let Some(j) = &mut self.job else { return };
        let (stage, target, lent, load) = (j.stage, j.target, j.load.lent, j.load.car);
        let near = (target - here).len() < 75.0;
        if stage == 0 {
            if !near || self.room.is_some() {
                return;
            }
            let fits = |u: &&Unit| h.forms.contains(&u.car.bed.form) && !u.car.dead();
            let own = self.cars.iter().filter(fits).find(|u| u.car.id == self.last_car && (u.role == Role::Player || (u.car.pos.xz() - target).len() < 40.0)).map(|u| (u.car.id, u.car.bed.form));
            let rank = self.cell.firms.get(firm).map_or(0, crate::cargo::Record::rank);
            let form = own.map_or(h.lends.at(usize::from(rank > 0)), |o| o.1);
            if self.yard.is_none() {
                self.open_yard(target, firm, h.goods(form), true);
            }
            let truck = own.map_or(lent, |o| o.0);
            if truck == 0 {
                let id = self.lend_lorry(form, firm);
                if let Some(j) = &mut self.job {
                    j.load.lent = id;
                }
                self.note(tr("Firmanın kamyoneti yükleme yerinde.", "The firm's lorry is at the loading place."));
                return;
            }
            let there = self.lorry(truck).filter(|u| (u.car.pos.xz() - target).len() < REACH && u.car.vel.len() < 0.3).map(|u| (u.car.id, u.car.health));
            if let Some(y) = &mut self.yard {
                y.truck = there.map_or(0, |t| t.0);
            }
            if self.work_yard(dt)
                && let Some((id, health)) = there
            {
                let loose = !h.goods(form).loose();
                if let Some(b) = self.bed(id) {
                    b.tied = !loose;
                }
                if let Some(j) = &mut self.job {
                    (j.load.car, j.load.health) = (id, health);
                }
                self.next_drop(f);
                if let Some(t) = self.job.as_ref().map(|j| j.target) {
                    let q = self.kerb(t).0;
                    if let Some(j) = &mut self.job {
                        j.target = q;
                    }
                }
                self.note(if loose {
                    tr("Yük kasada. Arkasına geçip bağlarsan yolda kaymaz.", "Loaded. Tie it down from the back and it won't slide.")
                } else {
                    tr("Damper dolu.", "The tub is full.")
                });
            }
            return;
        }
        let Some((at, health, form, still)) = self.lorry(load).map(|u| (u.car.pos.xz(), u.car.health, u.car.bed.form, u.car.vel.len() < 0.3)) else {
            self.note(tr("Yük araçla birlikte gitti.", "The goods went with the vehicle."));
            self.close_yard();
            self.fail(["", ""]);
            return;
        };
        let working = self.yard.as_ref().is_some_and(|y| !y.loading && y.truck == load);
        let (kind, open, bumps) = self.lorry(load).map_or((Goods::None, false, 0.0), |u| {
            let off = self.world.ground(at).1 != 1;
            (u.car.bed.goods, u.car.bed.gate > 0.5, if off { u.car.vel.len() } else { (u.car.vel.len() - 21.0).max(0.0) })
        });
        let Some(j) = &mut self.job else { return };
        if !working {
            j.timer -= dt;
            // Fish warms up, five times as fast with the doors open; grapes are crushed on rough ground and at speed.
            j.load.goods = (j.load.goods - dt / kind.keeps() * if open { 5.0 } else { 1.0 } - bumps * kind.tender() * dt).max(0.05);
        }
        j.load.goods = (j.load.goods - (j.load.health - health).max(0.0) * 0.01 * f.frail).clamp(0.05, 1.0);
        j.load.health = health;
        // The place it was loaded at stays until it is out of sight.
        if self.yard.as_ref().is_none_or(|y| y.loading) {
            if near && (at - target).len() < 90.0 && self.yard.as_ref().is_none_or(|y| (y.kerb - here).len() > 40.0) {
                let goods = self.lorry(load).map_or(Goods::None, |u| u.car.bed.goods);
                self.open_yard(target, firm, goods, false);
            } else if self.yard.as_ref().is_some_and(|y| (y.kerb - here).len() > 120.0) {
                self.close_yard();
            }
            return;
        }
        let there = still && (at - target).len() < REACH + 3.0;
        if let Some(y) = &mut self.yard {
            y.truck = if there { load } else { 0 };
        }
        if there && form == Form::Tip && self.riding == Some(load) && self.lorry(load).is_some_and(|u| !u.car.bed.up && u.car.bed.count > 0) {
            self.prompt = Some(format!("{}  {}", config::key_name(set.key(Act::Reload)), tr("Damperi kaldır", "Raise the tub")));
        }
        let _ = input;
        if self.work_yard(dt) {
            if let Some(b) = self.bed(load) {
                b.empty();
            }
            self.drop_off(firm, f);
        }
    }
    /// Carries on with the work at a yard; true once, when all of it is done.
    fn work_yard(&mut self, dt: f32) -> bool {
        let Some(mut y) = self.yard.take() else { return false };
        let done = self.work_at(&mut y, dt);
        self.yard = Some(y);
        done
    }
    fn work_at(&mut self, y: &mut Yard, dt: f32) -> bool {
        let truck = y.truck;
        let gravel = y.goods.loose();
        let laden = y.hands.iter().any(|h| h.laden);
        let Some(bed) = self.lorry(truck).map(|u| u.car.bed) else {
            self.pace_hands(y, None, dt);
            return false;
        };
        let over = if y.loading { y.stock == 0 && !laden && bed.count > 0 } else { bed.count == 0 && !laden };
        if gravel {
            self.pace_hands(y, None, dt);
            y.pour -= dt;
            let flows = if y.loading { y.stock > 0 && bed.lift < 0.01 } else { bed.count > 0 && bed.lift > 0.5 };
            if flows && y.pour <= 0.0 {
                y.pour = if y.loading { 0.8 } else { 0.35 };
                let at = self.lorry(truck).map(|u| u.car.xf().point(v3(0.0, 0.3, lorry::room(Form::Tip).b + 0.7)));
                if let (false, Some(p)) = (y.loading, at) {
                    y.spill = p.xz();
                    y.heap = (y.heap + 1.0 / f32::from(LOT)).min(1.0);
                }
                if let Some(p) = at {
                    audio::play(Snd::StepGravel, p, 1.0);
                }
                y.stock = y.stock.saturating_sub(u8::from(y.loading));
                if let Some(b) = self.bed(truck) {
                    b.goods = y.goods;
                    b.count = if y.loading { (b.count + 1).min(LOT) } else { b.count - 1 };
                }
            }
            let first = over && !y.done;
            y.done |= over;
            return first;
        }
        if !over && !y.done {
            if let Some(b) = self.bed(truck) {
                if b.goods != y.goods {
                    b.empty();
                    b.goods = y.goods;
                }
                if b.set_open(true) {
                    self.gate_sound(truck);
                }
            }
            if bed.gate < 0.95 {
                self.pace_hands(y, None, dt);
                return false;
            }
        }
        self.pace_hands(y, (!y.done).then_some(truck), dt);
        if over && !y.done {
            y.done = true;
            if let Some(b) = self.bed(truck) {
                b.set_open(false);
            }
            self.gate_sound(truck);
            return true;
        }
        false
    }
    fn pace_hands(&mut self, y: &mut Yard, truck: Option<u32>, dt: f32) {
        let mut hands = std::mem::take(&mut y.hands);
        for (k, h) in hands.iter_mut().enumerate() {
            h.clock += dt;
            let side = heading(y.yaw).xz();
            let pile = y.pile + side * (k as f32 * 0.9 - 0.45) - side.perp() * 0.75;
            let ends = truck.and_then(|t| self.lorry(t)).map(|u| tail(u, y.pile, k));
            let count = truck.and_then(|t| self.lorry(t)).map_or(0, |u| u.car.bed.count);
            let idle = !h.laden && !h.out && h.leg == 0 && if y.loading { y.stock == 0 } else { count == 0 };
            let goal = match (ends, h.leg) {
                (Some(_), 0) | (None, _) => pile,
                (Some([corner, _]), 1) => corner,
                (Some([_, tail]), _) => tail,
            };
            let near = self.people.iter().find(|p| p.id == h.id).is_some_and(|p| (p.pos.xz() - goal).len() < 0.4);
            let go = (!near && h.clock >= 0.0).then_some(goal);
            let there = self.pace_to(h.id, Mind::Loader, go, (h.leg == 0).then_some(y.yaw + PI * 0.5), dt) || near;
            if let Some(p) = self.people.iter_mut().find(|p| p.id == h.id) {
                p.anim.carry = approach(p.anim.carry, f32::from(h.laden), dt * 4.0);
            }
            let Some(truck) = truck else { continue };
            if idle || h.clock < 0.0 || !there && h.clock < PATIENCE {
                continue;
            }
            h.clock = 0.0;
            match (h.leg, h.out) {
                (0, _) => {
                    if y.loading {
                        h.laden = true;
                        y.stock = y.stock.saturating_sub(1);
                    } else if h.laden {
                        h.laden = false;
                        y.stock += 1;
                        audio::play(Snd::StepWood, y.pile.at(self.me.pos.y), 0.6);
                    }
                    (h.leg, h.out) = (1, true);
                }
                (1, out) => h.leg = if out { 2 } else { 0 },
                _ => {
                    if let Some(b) = self.bed(truck) {
                        if y.loading && h.laden {
                            b.count += 1;
                            h.laden = false;
                        } else if !y.loading && b.count > 0 {
                            b.count -= 1;
                            h.laden = true;
                        }
                    }
                    let at = self.lorry(truck).map_or(self.me.pos, |u| u.car.pos);
                    audio::play(Snd::StepWood, at, 0.6);
                    (h.leg, h.out) = (1, false);
                }
            }
        }
        y.hands = hands;
    }
    fn gate_sound(&self, id: u32) {
        let Some(u) = self.lorry(id) else { return };
        let snd = match u.car.bed.form {
            Form::Tent => Snd::Cloth,
            Form::Open | Form::Tip => Snd::Chain,
            _ => Snd::Door,
        };
        audio::play(snd, u.car.xf().point(v3(0.0, 1.0, 3.0)), 1.0);
    }
    /// Doors, tubs and loose goods of every lorry about.
    pub fn run_beds(&mut self, dt: f32) {
        let mine = self.job.as_ref().filter(|j| matches!(j.kind, JobKind::Cargo(_)) && j.stage > 0).map_or(0, |j| j.load.car);
        let mut hurt = 0.0;
        for u in self.cars.iter_mut().filter(|u| u.car.bed.form != Form::None) {
            let (v, b) = (u.car.vel.len(), &mut u.car.bed);
            if v > 4.0 {
                // Nobody drives off with the tub in the air.
                b.up = false;
            }
            b.work(dt);
            let hit = std::mem::take(&mut b.knock);
            if hit > 0.35 {
                audio::play(Snd::Metal, u.car.pos + UP, (hit * 0.35).min(1.0));
                if u.car.id == mine {
                    hurt += (hit - 0.35) * 0.05;
                }
            }
        }
        if hurt > 0.0
            && let Some(j) = &mut self.job
        {
            j.load.goods = (j.load.goods - hurt).max(0.05);
        }
        // Hands who are finished still walk back to where the goods stood.
        if self.yard.as_ref().is_some_and(|y| y.done) {
            self.work_yard(dt);
        }
        if self.job.is_none() && self.yard.as_ref().is_some_and(|y| (y.kerb - self.me.pos.xz()).len() > 60.0 || !y.done) {
            self.close_yard();
        }
    }
    /// Pieces on the road roll out, get hit by cars and lie there until somebody picks them up.
    pub fn run_dropped(&mut self, dt: f32) {
        let mine = self.job.as_ref().filter(|j| matches!(j.kind, JobKind::Cargo(_)) && j.stage > 0).map_or(0, |j| j.load.car);
        let mut fallen = Vec::new();
        for u in self.cars.iter_mut().filter(|u| u.car.bed.lost > 0) {
            let n = std::mem::take(&mut u.car.bed.lost);
            let r = lorry::room(u.car.bed.form);
            let k = hash(u.car.id ^ u32::from(u.car.bed.count));
            let out = v3((unit(k) - 0.5) * r.half, r.floor + 0.05, r.b + 0.35);
            let (pos, vel) = (u.car.xf().point(out), u.car.vel * 0.9 - u.car.forward() * 0.6 + UP * 0.5);
            fallen.push((
                Dropped { goods: u.car.bed.goods, look: usize::from(u.car.bed.count), pos, vel, yaw: u.car.yaw + unit(hash(k)) - 0.5, turn: 0.0, age: 0.0 },
                u.car.id == mine,
                n,
                u.role == Role::Player,
            ));
        }
        for (d, ours, n, player) in fallen {
            if ours && let Some(j) = &mut self.job {
                j.load.goods = (j.load.goods - LOSS[0] * f32::from(n)).max(0.05);
            }
            if player {
                self.note(tr("Kasadan yük düştü.", "Something fell off the back."));
            }
            self.dropped.push(d);
        }
        let here = self.me.pos;
        self.dropped.retain(|d| (d.pos - here).len2() < 260.0 * 260.0);
        if self.dropped.len() > 40 {
            self.dropped.remove(0);
        }
        for d in &mut self.dropped {
            d.age += dt;
            let floor = self.world.ground(d.pos.xz()).0;
            let speed = d.vel.xz().len();
            for u in self.cars.iter().filter(|u| u.car.vel.len2() > 2.0 && d.age > 0.7) {
                if cars::SPECS.get(u.car.kind).is_some_and(|s| u.car.contains(s, d.pos, 0.25).is_some()) {
                    d.vel = u.car.vel * 1.05 + UP * 1.4;
                    audio::play(Snd::StepWood, d.pos, 1.0);
                }
            }
            d.vel.y -= 9.81 * dt;
            d.pos += d.vel * dt;
            if d.pos.y <= floor {
                if d.vel.y < -1.2 {
                    audio::play(if d.goods == Goods::Churns { Snd::Metal } else { Snd::StepWood }, d.pos, 1.0);
                }
                d.pos.y = floor;
                d.vel.y = if d.vel.y < -1.5 { d.vel.y * -0.28 } else { 0.0 };
                let left = approach(speed, 0.0, dt * 6.0);
                let flat = d.vel.xz() * if speed > 0.01 { left / speed } else { 0.0 };
                (d.vel.x, d.vel.z) = (flat.x, flat.y);
            }
            // It tumbles while it is fast and comes to rest the right way up.
            if speed > 1.5 {
                d.turn += speed * dt * 1.7;
            } else {
                d.turn = approach(d.turn, (d.turn / TAU).round() * TAU, dt * 5.0);
            }
        }
    }
    /// On foot: a fallen piece is picked up and carried back to a lorry. True when it takes the key.
    pub fn at_dropped(&mut self, key: &str, hit: bool) -> bool {
        let me = self.me.pos;
        if let Some((goods, _)) = self.arms_full {
            self.me.weapon = 0;
            let home = self.cars.iter().filter(|u| u.touched && !u.car.dead() && u.car.vel.len() < 0.3 && !matches!(u.car.bed.form, Form::None | Form::Tip)).find(|u| {
                let (p, r, b) = (u.car.xf().inv_point(me), lorry::room(u.car.bed.form), &u.car.bed);
                (b.goods == goods || b.count == 0) && b.count < lorry::capacity(b.form, goods) && p.x.abs() < r.half + 0.4 && (r.b - 0.2..r.b + 2.8).contains(&p.z)
            });
            let id = home.map(|u| (u.car.id, u.car.bed.gate > 0.8));
            self.prompt = Some(match id {
                Some((_, false)) => return self.at_bed(key, hit),
                Some(_) => format!("{key}  {}", tr("Kasaya koy", "Put it on the lorry")),
                None => format!("{key}  {}", tr("Yere bırak", "Put it down")),
            });
            if hit {
                self.set_down(id.map(|i| i.0));
            }
            return true;
        }
        let near = self
            .dropped
            .iter()
            .enumerate()
            .filter(|(_, d)| d.vel.len2() < 0.2 && (d.pos - me).len() < 1.5)
            .min_by(|a, b| (a.1.pos - me).len2().total_cmp(&(b.1.pos - me).len2()))
            .map(|x| (x.0, x.1.goods));
        let Some((i, goods)) = near else { return false };
        if goods == Goods::Bricks {
            self.prompt = Some(tr("Palet elle kalkmaz", "A pallet is too heavy to lift").into());
            return false;
        }
        self.prompt = Some(format!("{key}  {}", tr("Yükü kaldır", "Pick it up")));
        if hit {
            let d = self.dropped.remove(i);
            self.arms_full = Some((goods, d.look));
            self.learn(Skill::Power, 3.0);
            audio::play(Snd::StepWood, me, 0.6);
        }
        true
    }
    /// Lets go of what Selim carries, into a lorry or on the ground.
    pub fn set_down(&mut self, lorry: Option<u32>) {
        let Some((goods, look)) = self.arms_full.take() else { return };
        let me = self.me.pos;
        audio::play(Snd::StepWood, me, 0.7);
        let Some(id) = lorry else {
            let pos = me + heading(self.me.yaw) * 0.6;
            return self.dropped.push(Dropped { goods, look, pos, vel: V3::default(), yaw: self.me.yaw, turn: 0.0, age: 0.0 });
        };
        if let Some(b) = self.bed(id) {
            if b.count == 0 {
                (b.goods, b.shift) = (goods, V2::default());
            }
            b.count += 1;
        }
        if let Some(j) = self.job.as_mut().filter(|j| j.load.car == id) {
            j.load.goods = (j.load.goods + LOSS[1]).min(1.0);
        }
    }
    /// At the wheel: raises a tub, or opens the back of another body while standing.
    pub fn work_bed(&mut self, input: &Input, set: &Settings) {
        if !input.pressed(set, Act::Reload) {
            return;
        }
        let Some(id) = self.riding.filter(|id| self.lorry(*id).is_some_and(|u| u.car.vel.len() < 1.5)) else { return };
        let busy = self.yard.as_ref().is_some_and(|y| y.truck == id && !y.done && !y.goods.loose());
        let Some(b) = self.bed(id).filter(|_| !busy) else { return };
        if b.form == Form::Tip {
            b.up = !b.up;
        } else {
            b.open = !b.open;
        }
        self.gate_sound(id);
    }
    /// What the bed key does in the lorry being driven, for the prompt.
    pub fn bed_hint(&self) -> Option<&'static str> {
        let u = self.lorry(self.riding?)?;
        Some(match (u.car.bed.form, u.car.bed.up, u.car.bed.open) {
            (Form::Tip, false, _) => tr("Damperi kaldır", "Raise the tub"),
            (Form::Tip, true, _) => tr("Damperi indir", "Lower the tub"),
            (_, _, false) => tr("Kasayı aç", "Open the back"),
            _ => tr("Kasayı kapat", "Close the back"),
        })
    }
    /// On foot by the back of a lorry: ties the load down, opens or shuts it. True when it takes the key.
    pub fn at_bed(&mut self, key: &str, hit: bool) -> bool {
        let me = self.me.pos;
        let look = heading(self.me.look.x);
        let found = self.cars.iter().filter(|u| u.touched && u.car.bed.form != Form::None && !u.car.dead() && u.car.vel.len() < 0.3).find_map(|u| {
            let (p, r) = (u.car.xf().inv_point(me), lorry::room(u.car.bed.form));
            let rear = p.x.abs() < r.half + 0.3 && (r.b - 0.1..r.b + 2.0).contains(&p.z);
            let side = p.x.abs() < r.half + 1.1 && (r.a..r.b).contains(&p.z);
            let facing = (u.car.xf().point(v3(0.0, 0.0, p.z.clamp(r.a, r.b))) - me).xz().at(0.0).norm().dot(look) > 0.2;
            ((rear || side) && facing).then_some((u.car.id, rear, u.car.bed))
        });
        let Some((id, rear, bed)) = found else { return false };
        if self.yard.as_ref().is_some_and(|y| y.truck == id && !y.done) {
            return false;
        }
        let tie = bed.count > 0 && !bed.tied && !bed.goods.loose();
        if !tie && (!rear || bed.form == Form::Tip) {
            return false;
        }
        let what = if tie {
            tr("Yükü bağla", "Tie the load down")
        } else if bed.open {
            tr("Kasayı kapat", "Close the back")
        } else {
            tr("Kasayı aç", "Open the back")
        };
        self.prompt = Some(format!("{key}  {what}"));
        if hit {
            if let Some(b) = self.bed(id) {
                if tie { b.tied = true } else { b.open = !b.open }
            }
            if tie {
                audio::play(Snd::Cloth, me, 1.0);
                self.learn(Skill::Heavy, 2.0);
            } else {
                self.gate_sound(id);
            }
        }
        true
    }
    /// What is left to do in words, while a lorry shift is on.
    pub fn haul_goal(&self, h: &Haul, address: &str) -> Option<String> {
        let j = self.job.as_ref()?;
        let at_work = self.yard.as_ref().is_some_and(|y| y.truck != 0 && !y.done);
        Some(if at_work && self.lorry(j.load.car).is_some_and(|u| u.car.bed.form == Form::Tip) {
            tr("Damperi kaldırıp yükü boşalt", "Raise the tub and tip the load").into()
        } else if at_work {
            if j.stage == 0 { tr("Kamyonet yükleniyor", "The lorry is being loaded") } else { tr("Yük indiriliyor", "The load is coming off") }.into()
        } else if j.stage > 0 {
            format!("{}: {}", tr("Teslimat", "Deliver to"), j.load.address)
        } else if j.load.lent > 0 {
            tr("Kamyoneti yükleme yerine yanaştır", "Bring the lorry to the loading place").into()
        } else {
            let place = match h.from {
                Place::Farm => tr("Çiftliğin yol kapısına git", "Go to the farm's road gate"),
                Place::Home | Place::Door | Place::Shop => tr("Taşınacak eve git", "Go to the home being moved"),
                Place::Depot => tr("Malzeme deposuna git", "Go to the materials depot"),
                Place::Quay => tr("Balık haline git", "Go to the fish market"),
                Place::Wood => tr("Kesim yerine git", "Go to the felling site"),
            };
            format!("{place} · {address}")
        })
    }

    /// The body, load and lettering of one lorry.
    pub fn draw_body(&self, s: &mut Scene, u: &Unit, near: bool) {
        let b = &u.car.bed;
        let (xf, coat, cloth) = (u.car.xf(), crate::plates::dusty(u.car.tint, u.car.mud), if u.car.livery > 0 { u.car.tint } else { lorry::canvas(u.car.plate) });
        let tent = b.form == Form::Tent;
        let Some(whole) = self.rack.whole(b.form) else { return };
        let moved = b.gate > 0.0 || b.lift > 0.0;
        if near || moved {
            self.rack.pieces(b, !near, &mut |mesh, at, canvas| s.objects.push(Object { mesh: mesh.clone(), xf: xf.then(at), tint: if canvas { cloth } else { coat }, shadow: moved, emissive: 0.0 }));
            if !moved {
                s.shades.push(Object { mesh: whole.clone(), xf: xf.scaled(v3(0.96, 0.98, 0.98)), tint: coat, shadow: true, emissive: 0.0 });
            }
        } else {
            s.objects.push(Object { mesh: whole.clone(), xf, tint: if tent { cloth } else { coat }, shadow: true, emissive: 0.0 });
        }
        let shown = matches!(b.form, Form::Open | Form::Tip) || b.gate > 0.0;
        if shown && let Some(l) = self.rack.load(b) {
            let at = xf.then(b.tub()).then(Xf::at(v3(b.shift.x, 0.0, b.shift.y)));
            s.objects.push(Object { mesh: l, xf: at, tint: [1.0; 4], shadow: near, emissive: 0.0 });
        }
        if let Some(m) = usize::from(u.car.livery).checked_sub(1).and_then(|k| self.rack.letters(b.form, k)) {
            s.objects.push(Object { mesh: m.clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
    }
    fn draw_dropped(&self, s: &mut Scene) {
        for d in &self.dropped {
            let half = d.goods.size().0.y * 0.5;
            let Some(m) = self.rack.item(d.goods, d.look) else { continue };
            let lift = half * (1.0 + (d.turn.sin() * 0.55).abs());
            let xf = Xf::yaw(d.yaw, d.pos + UP * lift).then(Xf::axis(v3(1.0, 0.0, 0.0), -d.turn)).then(Xf::at(UP * -half));
            s.objects.push(Object { mesh: m.clone(), xf, tint: [1.0; 4], shadow: true, emissive: 0.0 });
        }
    }
    /// Goods waiting on the pavement, in hands, on the belt and in heaps.
    pub fn draw_yard(&self, s: &mut Scene) {
        self.draw_dropped(s);
        let Some(y) = &self.yard else { return };
        let mut add = |mesh: &crate::mesh::Shared, xf: Xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow: true, emissive: 0.0 });
        let floor = |p: V2| p.at(self.world.ground(p).0);
        let (d, right) = (heading(y.yaw).xz(), heading(y.yaw).xz().perp());
        for h in y.hands.iter().filter(|h| h.laden) {
            if let (Some(p), Some(m)) = (self.people.iter().find(|p| p.id == h.id), self.rack.item(y.goods, h.id as usize)) {
                let low = if y.goods == Goods::Churns { 0.52 } else { 0.84 };
                add(m, Xf::yaw(p.yaw, p.pos).then(Xf::at(v3(0.0, low, -0.44))));
            }
        }
        if y.goods.loose() {
            let [gravel, corn] = &self.rack.heap;
            let heap = if y.goods == Goods::Grain { corn } else { gravel };
            let k = y.heap.powf(0.34);
            if k > 0.0 {
                add(heap, Xf::yaw(y.yaw, floor(y.spill)).scaled(v3(1.7 * k, 1.5 * k, 1.7 * k)));
            }
            if y.loading {
                let foot = y.kerb - d * 1.0 + right * 2.75;
                let left = 0.4 + 0.6 * f32::from(y.stock) / f32::from(LOT);
                add(&self.rack.belt, Xf::yaw(y.yaw + PI, floor(foot)));
                add(heap, Xf::yaw(y.yaw, floor(foot + right * 2.3)).scaled(v3(1.7, 1.5 * left, 1.7)));
            }
            let from = if y.pour <= 0.0 || y.truck == 0 {
                None
            } else if y.loading {
                Some((floor(y.kerb - d * 1.0 + right * 0.25) + UP * 3.0, 1.1))
            } else {
                Some((floor(y.spill) + UP * 1.0, 0.9))
            };
            let grain = y.goods == Goods::Grain;
            if let Some((p, fall)) = from {
                for i in 0..9 {
                    let k = (self.age * 1.9 + i as f32 / 9.0).fract();
                    let side = v3((i as f32 * 2.4).sin() * 0.16, 0.0, (i as f32 * 1.7).cos() * 0.16);
                    s.puffs.push(Puff {
                        pos: p + side - UP * (fall * k * k),
                        size: 0.1,
                        color: if grain { [0.86, 0.66, 0.3, 0.85] } else { [0.5, 0.47, 0.42, 0.85] },
                        stretch: V3::default(),
                        soft: false,
                        add: false,
                    });
                    s.puffs.push(Puff {
                        pos: p + side * 3.0 - UP * (fall * (0.6 + k * 0.4)),
                        size: 0.3 + k * 0.5,
                        color: [0.62, 0.58, 0.5, 0.16 * (1.0 - k)],
                        stretch: V3::default(),
                        soft: true,
                        add: false,
                    });
                }
            }
            return;
        }
        let (size, high) = match y.goods {
            Goods::Churns => (v3(0.5, 0.0, 0.5), 1),
            Goods::Boxes => (v3(0.95, 0.0, 0.85), 1),
            Goods::Sacks => (v3(0.95, 0.2, 0.55), 3),
            Goods::Logs => (v3(1.0, 0.23, 0.28), 4),
            Goods::Fish => (v3(0.66, 0.24, 0.48), 4),
            _ => (v3(0.66, 0.29, 0.5), 3),
        };
        for k in 0..usize::from(y.stock) {
            let (col, layer) = (k / high, k % high);
            let q = y.pile + d * ((col % 3) as f32 - 1.0) * size.x + right * ((col / 3) as f32 * size.z);
            if let Some(m) = self.rack.item(y.goods, k) {
                add(m, Xf::yaw(y.yaw + PI * 0.5, floor(q) + UP * (layer as f32 * size.y)));
            }
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_lorry(&mut self, what: &str, k: usize) {
        match what {
            "park" => {
                // Every body side by side, the fifth with its tub up on a second call.
                let (p, yaw) = self.kerb(self.me.pos.xz());
                self.cars.retain(|c| (c.car.pos.xz() - p).len() > 14.0);
                let form = Form::from_index(k);
                let i = self.add_car(form.kind(), p.at(0.0), yaw, Role::Loose, k as u32 * 7 + 3);
                if let Some(u) = self.cars.get_mut(i) {
                    u.touched = true;
                    let mut b = Bed::new(form);
                    (b.goods, b.count) = ([Goods::Crates, Goods::Boxes, Goods::Sacks, Goods::Churns, Goods::Gravel].at(k.saturating_sub(1) % 5), 12);
                    u.car.bed = b;
                    self.last_car = u.car.id;
                }
            }
            "job" => {
                for r in self.cell.firms.iter_mut().take(4) {
                    r.done += 2;
                }
                self.job = None;
                self.close_yard();
                println!("  {}", self.sign_on(k).at(0));
                self.people.retain(|p| p.mind != Mind::Loader);
            }
            "goods" => {
                let id = self.last_car;
                if let Some(b) = self.bed(id) {
                    b.goods = [Goods::Crates, Goods::Churns, Goods::Sacks, Goods::Bricks, Goods::Boxes, Goods::Gravel].at(k % 6);
                    b.count = lorry::capacity(b.form, b.goods);
                }
            }
            "open" => {
                let id = self.last_car;
                if let Some(b) = self.bed(id) {
                    (b.open, b.up) = (k == 1, k == 1 && b.form == Form::Tip);
                }
            }
            "buy" => {
                // The first morning a lorry of this kind is on offer.
                let kind = if k == 0 { cars::LIGHT } else { cars::HEAVY };
                self.me.money = 200_000;
                while let Some(i) = Some(crate::suite::offers(self.day)).and_then(|l| (self.day < 60).then(|| l.iter().position(|o| o.kind == kind))) {
                    if let Some(i) = i {
                        let said = self.trade(crate::mall::Deal::Ride(i)).map(|s| s.at(0));
                        println!("  day {} {said:?} money {}", self.day, self.me.money);
                        break;
                    }
                    self.day += 1;
                }
            }
            "drive" => self.board(self.last_car),
            "piece" => {
                let Some(p) = self.dropped.last().map(|d| d.pos) else { return println!("  nothing fell") };
                self.riding = None;
                self.me.pos = p + v3(0.9, 0.0, 0.0);
                self.me.look = v2(yaw_of(v3(-1.0, 0.0, 0.0)), -0.3);
            }
            "loose" => {
                let id = self.last_car;
                if let Some(b) = self.bed(id) {
                    b.tied = false;
                }
            }
            "see" => {
                self.riding = None;
                let id = self.last_car;
                let Some(xf) = self.lorry(id).map(|u| u.car.xf()) else { return };
                let q = xf.point([v3(5.2, 0.0, 5.6), v3(4.6, 0.0, -5.6), v3(0.4, 0.0, 7.2), v3(-6.5, 0.0, 0.5), v3(0.3, 0.0, 4.2)].at(k % 5));
                self.me.pos = q.xz().at(self.world.ground(q.xz()).0);
                self.me.look = v2(yaw_of((xf.t - q).xz().at(0.0)), -0.08);
            }
            "go" => {
                // Straight to where the job wants the lorry, with Selim at the wheel.
                let Some((t, load)) = self.job.as_ref().map(|j| (j.target, if j.stage > 0 { j.load.car } else { j.load.lent })) else { return println!("  no job") };
                let (p, yaw) = self.kerb(t);
                self.cars.retain(|c| c.car.id == load || (c.car.pos.xz() - p).len() > 8.0);
                let h = self.world.height(p);
                if let Some(u) = self.cars.iter_mut().find(|u| u.car.id == load) {
                    (u.car.pos, u.car.yaw, u.car.vel) = (p.at(h), yaw, V3::default());
                    self.board(load);
                } else {
                    self.me.pos = p.at(h);
                }
                self.focus = p.at(h);
                self.me.pos = p.at(h);
            }
            _ => {
                if let Some(y) = &self.yard {
                    println!(
                        "  yard {:?} stock {} loading {} done {} truck {} heap {:.2} hands {:?}",
                        y.goods,
                        y.stock,
                        y.loading,
                        y.done,
                        y.truck,
                        y.heap,
                        y.hands.iter().map(|h| (h.leg, h.out, h.laden)).collect::<Vec<_>>()
                    );
                }
                if let Some(j) = &self.job {
                    println!("  job stage {} goods {:.2} timer {:.0} goal {}", j.stage, j.load.goods, j.timer, self.job_goal());
                }
                if let Some(u) = self.lorry(self.last_car) {
                    println!("  {} {:?} v {:.1} mass {}", cars::SPECS.get(u.car.kind).map_or("", |s| s.name), u.car.bed, u.car.speed(), u.car.bed.weight());
                }
                let seen: Vec<_> =
                    self.cars.iter().filter(|u| matches!(u.car.kind, cars::LIGHT | cars::HEAVY)).map(|u| (u.car.bed.form, u.car.bed.goods, u.car.bed.count, u.role == Role::Parked)).collect();
                println!("  about {seen:?} deliveries {}", self.deliveries());
            }
        }
    }
}
