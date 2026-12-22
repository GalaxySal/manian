//! Haulage firms: who hires, what they pay, and the delivery shift from depot to door.
use crate::agents::Role;
use crate::audio::{self, Snd};
use crate::cars::{self, SPECS};
use crate::city::{self, Building, Use};
use crate::config::{self, Act, Input, Settings};
use crate::ffi;
use crate::game::{Game, Job, JobKind};
use crate::math::*;
use crate::tex;
use crate::ui::{Col, tr};
use crate::world::{HALF_W, World, Zone, ci};

pub struct Firm {
    pub name: &'static str,
    pub line: [&'static str; 2],
    pub color: Col,
    pub ink: Col,
    /// Vehicles the firm loads, the first being the one it lends.
    pub fleet: &'static [usize],
    pub drops: u32,
    pub reach: [f32; 2],
    base: i64,
    rate: f32,
    /// Average speed in m/s the schedule expects.
    haste: f32,
    /// Unloaded at the depot gate instead of carried to a door.
    pub heavy: bool,
    /// How much a knock on the vehicle spoils the goods.
    frail: f32,
    /// Finished deliveries, for any firm, before this one hires.
    pub after: u32,
}
pub const FIRMS: [Firm; 4] = [
    Firm {
        name: "Karayel Ekspres",
        line: ["Tek paket, dar zaman", "One parcel, little time"],
        color: [32, 74, 128, 255],
        ink: [246, 240, 224, 255],
        fleet: &[cars::VAN, cars::HATCH, cars::SEDAN, cars::CLASSIC, cars::SUV, cars::COUPE, cars::PICKUP],
        drops: 1,
        reach: [500.0, 1700.0],
        base: 110,
        rate: 0.17,
        haste: 11.0,
        heavy: false,
        frail: 0.6,
        after: 0,
    },
    Firm {
        name: "Üç Kıyı Kargo",
        line: ["Mahalle turu, dört kapı", "Neighbourhood round, four doors"],
        color: [226, 146, 38, 255],
        ink: [30, 30, 32, 255],
        fleet: &[cars::VAN, cars::PICKUP],
        drops: 4,
        reach: [180.0, 650.0],
        base: 70,
        rate: 0.13,
        haste: 6.5,
        heavy: false,
        frail: 0.8,
        after: 0,
    },
    Firm {
        name: "Kehribar Özel",
        line: ["Kırılacak eşya, düzgün sürüş", "Breakables, smooth driving"],
        color: [112, 40, 54, 255],
        ink: [240, 206, 140, 255],
        fleet: &[cars::VAN, cars::SUV, cars::SEDAN],
        drops: 2,
        reach: [500.0, 1500.0],
        base: 190,
        rate: 0.18,
        haste: 7.5,
        heavy: false,
        frail: 3.0,
        after: 3,
    },
    Firm {
        name: "Bozkır Nakliyat",
        line: ["Ambardan ambara ağır yük", "Heavy freight between depots"],
        color: [44, 92, 70, 255],
        ink: [238, 232, 212, 255],
        fleet: &[cars::TRUCK],
        drops: 1,
        reach: [900.0, 6500.0],
        base: 320,
        rate: 0.24,
        haste: 11.0,
        heavy: true,
        frail: 0.7,
        after: 6,
    },
];

/// The player's standing with one firm.
#[derive(Clone, Copy, Default)]
pub struct Record {
    pub done: u32,
    pub stars: f32,
}
impl Firm {
    /// The vehicle the firm lends.
    pub fn vehicle(&self) -> &'static str {
        self.fleet.first().and_then(|k| SPECS.get(*k)).map_or("", |s| s.name)
    }
}
impl Record {
    pub fn rank(&self) -> u32 {
        (self.done / 4).min(4)
    }
    /// Percentage added to every payment.
    pub fn bonus(&self) -> u32 {
        self.rank() * 12
    }
}

/// What the current shift is moving, and in what.
#[derive(Default)]
pub struct Load {
    pub left: u32,
    pub address: String,
    /// Condition of the goods, 0..1.
    pub goods: f32,
    car: u32,
    health: f32,
    leg: f32,
    pub lent: u32,
    /// The player is holding a parcel.
    pub held: bool,
}

/// The firm that runs a warehouse.
pub fn owner(building: u32) -> usize {
    hash(building ^ 0x3a17) as usize % FIRMS.len()
}
/// Texture strip of a firm's board: aspect and corners, bottom left first and counter-clockwise.
pub fn strip(firm: usize) -> (f32, [[f32; 2]; 4]) {
    let (a, b) = (firm as f32 / 4.0 + 0.004, (firm + 1) as f32 / 4.0 - 0.004);
    (4.0, [[0.0, b], [1.0, b], [1.0, a], [0.0, a]])
}
/// Firm and body colour for part of the vans and lorries on the road.
pub fn marked(kind: usize, seed: u32) -> Option<(u8, [f32; 4])> {
    let h = hash(seed ^ 0x77e1);
    let k = if kind == cars::TRUCK { 3 } else { h as usize % 3 };
    (h >> 8 & 15 < 9).then(|| (k as u8 + 1, body_paint(k)))
}
pub fn body_paint(firm: usize) -> [f32; 4] {
    let c = if firm == 1 { [232, 228, 218, 255] } else { at(firm).color };
    let [r, g, b, _] = c.map(|v| f32::from(v) / 255.0);
    [r, g, b, 0.86]
}
fn at(i: usize) -> &'static Firm {
    FIRMS.get(i).unwrap_or(&FIRMS[0])
}

/// Paints the four boards one under another, lettered with the system's sign face.
pub fn boards() -> Vec<u8> {
    let (size, tall) = (tex::SIZE, tex::SIZE / 4);
    let mut out: Vec<u8> = (0..size * size)
        .flat_map(|i| {
            let [r, g, b, _] = at(i / size / tall).color;
            [r, g, b, 70]
        })
        .collect();
    let mut px = vec![0u8; 256 * 256];
    for (k, f) in FIRMS.iter().enumerate() {
        let (first, rest) = f.name.rsplit_once(' ').unwrap_or((f.name, ""));
        let mut dot = |x: i32, y: i32, a: u32, c: Col| {
            if x >= 0 && (x as usize) < size && y >= 0 && (y as usize) < tall {
                let at = ((k * tall + y as usize) * size + x as usize) * 4;
                for (n, v) in c.iter().take(3).enumerate() {
                    if let Some(d) = out.get_mut(at + n) {
                        *d = ((u32::from(*d) * (255 - a) + u32::from(*v) * a) / 255) as u8;
                    }
                }
            }
        };
        // A mark of slanted bars, one more for every firm.
        for y in 0..64 {
            for bar in 0..=k as i32 {
                for x in 0..11 {
                    dot(30 + bar * 19 + x + (64 - y) / 3, 32 + y, 255, f.ink);
                }
            }
        }
        let left = 78 + k as i32 * 19;
        for (text, tall, weight, top) in [(first.to_string(), 62, 700, 14), (rest.to_uppercase(), 27, 400, 80)] {
            let (font, ascent, _) = ffi::font_open("Bahnschrift", tall, weight);
            let glyphs: Vec<_> = text.chars().filter_map(|c| ffi::font_glyph(font, c as u32, &mut px).map(|g| (g, px.clone()))).collect();
            let wide: f32 = glyphs.iter().map(|g| g.0.advance).sum();
            let squeeze = ((size as f32 - left as f32 - 16.0) / wide.max(1.0)).min(1.0);
            let mut pen = left as f32;
            for (g, bits) in &glyphs {
                for y in 0..g.h as i32 {
                    for x in 0..g.w as i32 {
                        let a = bits.get((y * g.w as i32 + x) as usize).copied().unwrap_or(0);
                        dot((pen + (x + g.x) as f32 * squeeze) as i32, top + ascent - g.y + y, a.into(), f.ink);
                    }
                }
                pen += g.advance * squeeze;
            }
        }
    }
    out
}

impl Game {
    pub fn deliveries(&self) -> u32 {
        self.cell.firms.iter().map(|r| r.done).sum()
    }
    /// Takes a shift with a firm; the answer is what its office says back.
    pub fn sign_on(&mut self, firm: usize) -> [&'static str; 2] {
        let Some(f) = FIRMS.get(firm) else { return ["", ""] };
        if self.deliveries() < f.after {
            return ["Bize biraz deneyim lazım. Önce diğer firmalarda çalış.", "We need someone with experience. Work for the other firms first."];
        }
        if self.script.is_some() || self.wanted > 0 {
            return ["Şu an müsait görünmüyorsun. Sonra ara.", "You don't sound free right now. Call back later."];
        }
        if self.job.is_some() {
            return ["Elindeki işi bitir, sonra konuşalım.", "Finish the job you have, then we'll talk."];
        }
        let Some(b) = self.nearest_by(&|b| b.usage == Use::Hall && owner(b.id) == firm) else {
            return ["Bu bölgede açık depomuz yok.", "We have no depot open in this area."];
        };
        let door = b.door_pos().xz();
        let load = Load { left: f.drops, address: format!("{} {}", self.world.district(door), tr("deposu", "depot")), goods: 1.0, ..Load::default() };
        self.job = Some(Job { kind: JobKind::Cargo(firm), stage: 0, target: door, timer: 90.0 + (door - self.me.pos.xz()).len() / 5.0, reward: 0, fare: 0, load });
        self.reroute();
        ["Tamam, seni depoda bekliyoruz.", "Good, we'll be waiting at the depot."]
    }
    /// Firm that would hire for the vehicle being driven.
    pub fn firm_for(kind: usize) -> Option<usize> {
        match kind {
            cars::VAN | cars::PICKUP => Some(1),
            cars::TRUCK => Some(3),
            _ => None,
        }
    }
    /// A place at the kerb beside `p`, with the direction traffic runs there.
    pub fn kerb(&self, p: V2) -> (V2, f32) {
        let best = self.world.edges_near(p).iter().map(|e| (e.nearest(p), e.class)).min_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let Some(((_, q, d), class)) = best else { return (p, 0.0) };
        let side = if (p - q).dot(d.perp()) >= 0.0 { d } else { d * -1.0 };
        (q + side.perp() * (HALF_W.at(class as usize) - 1.15).max(1.2), yaw_of(side.at(0.0)))
    }
    fn address(&mut self, near: f32, far: f32, depot: bool) -> Option<(V2, String)> {
        let here = self.me.pos.xz();
        for _ in 0..400 {
            let a = self.rng.range(0.0, TAU);
            let (i, j) = World::cell_of(here + v2(a.cos(), a.sin()) * self.rng.range(near, far));
            let zone = self.world.zone.at(ci(i, j));
            if !zone.paved() || depot && !matches!(zone, Zone::Industry | Zone::Port) {
                continue;
            }
            let list: Vec<Building> =
                city::buildings(&self.world, (i, j)).into_iter().filter(|b| if depot { b.usage == Use::Hall } else { matches!(b.usage, Use::Home | Use::Office) || b.usage.is_shop() }).collect();
            if let Some(b) = list.get(self.rng.below(list.len().max(1))) {
                let p = b.door_pos().xz();
                return Some((p, format!("{} No {}", self.world.district(p), b.id % 140 + 1)));
            }
        }
        None
    }
    fn next_drop(&mut self, f: &Firm) {
        let found = self.address(f.reach[0], f.reach[1], f.heavy);
        let here = self.me.pos.xz();
        let (Some((to, address)), Some(j)) = (found, &mut self.job) else {
            self.fail(["", ""]);
            return;
        };
        let d = (to - here).len();
        j.stage += 1;
        j.target = to;
        j.timer = 55.0 + d * 1.3 / f.haste;
        j.load.address = address;
        j.load.leg = d;
        self.reroute();
    }
    /// Puts one of the firm's own vehicles at the kerb outside the depot.
    fn lend(&mut self, firm: usize, f: &Firm, door: V2) -> u32 {
        let (p, yaw) = self.kerb(door);
        let kind = f.fleet.first().copied().unwrap_or(cars::VAN);
        self.cars.retain(|c| c.role == Role::Player || (c.car.pos.xz() - p).len() > 5.0);
        let i = self.add_car(kind, p.at(0.0), yaw, Role::Loose, 1);
        let Some(u) = self.cars.get_mut(i) else { return 0 };
        u.touched = true;
        (u.car.livery, u.car.tint) = (firm as u8 + 1, body_paint(firm));
        u.car.id
    }
    /// True while the parcel in hand belongs at the door in front of the player.
    pub fn at_address(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.load.held && (j.target - self.me.pos.xz()).len() < 2.6)
    }

    pub fn run_shift(&mut self, firm: usize, input: &Input, set: &Settings, dt: f32) {
        let Some(f) = FIRMS.get(firm) else { return };
        let here = self.me.pos.xz();
        let ride = self.riding_car().map(|u| (u.car.id, u.car.kind, u.car.vel.len(), u.car.health));
        let still = ride.is_none_or(|r| r.2 < 1.2);
        let Some(j) = &mut self.job else { return };
        j.timer -= dt;
        let (stage, target, lent) = (j.stage, j.target, j.load.lent);
        let gap = (target - here).len();
        if stage == 0 {
            if self.room.is_some() || gap > 22.0 || !still {
                return;
            }
            match ride {
                Some((id, kind, _, health)) if f.fleet.contains(&kind) => {
                    (j.load.car, j.load.health) = (id, health);
                    audio::play(Snd::CarDoor, self.me.pos, 0.9);
                    self.next_drop(f);
                    self.note(tr("Yük araca kondu.", "Loaded up."));
                }
                _ if lent == 0 => {
                    let id = self.lend(firm, f, target);
                    if let Some(j) = &mut self.job {
                        j.load.lent = id;
                    }
                    self.note(tr("Firmanın aracı deponun önünde.", "The firm's vehicle is outside the depot."));
                }
                _ => {}
            }
            return;
        }
        let van = self.cars.iter().find(|c| c.car.id == j.load.car).map(|c| (c.car.pos, c.car.health, c.car.dead()));
        let Some((at, health, false)) = van else {
            self.note(tr("Yük araçla birlikte gitti.", "The goods went with the vehicle."));
            self.fail(["", ""]);
            return;
        };
        j.load.goods = (j.load.goods - (j.load.health - health).max(0.0) * 0.01 * f.frail).clamp(0.05, 1.0);
        j.load.health = health;
        let mine = ride.map(|r| r.0) == Some(j.load.car);
        if f.heavy {
            if mine && still && gap < 20.0 {
                self.drop_off(firm, f);
            }
            return;
        }
        let out = ride.is_none() && self.room.is_none() && !self.me.swim && gap < 70.0 && (at - self.me.pos).len() < 60.0;
        j.load.held = out;
        if out {
            self.me.weapon = 0;
            if gap < 2.6 {
                self.prompt = Some(format!("{}  {}", config::key_name(set.key(Act::Use)), tr("Paketi teslim et", "Hand over the parcel")));
                if input.pressed(set, Act::Use) {
                    audio::play(Snd::Door, self.me.pos, 0.7);
                    self.drop_off(firm, f);
                }
            }
        } else if mine && still && gap < 40.0 && self.prompt.is_none() {
            self.prompt = Some(format!("{}  {}", config::key_name(set.key(Act::Enter)), tr("Paketi al, kapıya götür", "Take the parcel to the door")));
        }
    }
    fn drop_off(&mut self, firm: usize, f: &Firm) {
        let Some(j) = &mut self.job else { return };
        let late = j.timer < 0.0;
        let bonus = self.cell.firms.get(firm).map_or(0, Record::bonus);
        let full = (f.base as f32 + j.load.leg * f.rate) * (1.0 + bonus as f32 / 100.0);
        let tip = j.timer.max(0.0) * 0.5;
        let pay = (full * j.load.goods * if late { 0.5 } else { 1.0 } + tip) as i64;
        let stars = 5.0 * j.load.goods * if late { 0.6 } else { 1.0 };
        j.reward += pay;
        j.load.left = j.load.left.saturating_sub(1);
        j.load.held = false;
        let (left, total) = (j.load.left, j.reward);
        let mut raised = false;
        if let Some(r) = self.cell.firms.get_mut(firm) {
            let before = r.rank();
            r.stars = (r.stars * r.done as f32 + stars) / (r.done + 1) as f32;
            r.done += 1;
            raised = r.rank() > before;
        }
        self.stats.jobs += 1;
        self.cell.why = Some([f.name.into(), f.name.into()]);
        self.earn(pay);
        if left > 0 {
            self.next_drop(f);
            return;
        }
        self.job = None;
        self.reroute();
        let who = [f.name.to_string(), f.name.to_string()];
        self.receive(
            who.clone(),
            [
                format!("Vardiya tamam. Toplam ₺{total} hesabına geçti.{}", if late { " Son teslimat gecikti, dikkat." } else { "" }),
                format!("Shift done. ₺{total} is in your account.{}", if late { " The last drop was late, mind the clock." } else { "" }),
            ],
            None,
        );
        if raised {
            let b = self.cell.firms.get(firm).map_or(0, Record::bonus);
            self.receive(who, [format!("İşinden memnunuz. Bundan sonra her teslimatta %{b} fazla ödüyoruz."), format!("We like your work. From now on every drop pays {b}% more.")], None);
        }
        if let Some(n) = FIRMS.iter().find(|x| x.after > 0 && x.after == self.deliveries()) {
            self.receive([n.name.into(), n.name.into()], ["Adını duyduk. İstersen bizimle de çalışabilirsin.".into(), "We've heard about you. There's work here if you want it.".into()], None);
        }
    }
    /// One line for the top of the screen.
    pub fn job_goal(&self) -> String {
        let Some(j) = &self.job else { return String::new() };
        match (j.kind, j.stage) {
            (JobKind::Taxi, s) if s % 2 == 0 => tr("Yolcuyu al", "Pick up the passenger").into(),
            (JobKind::Taxi, _) => tr("Yolcuyu adresine götür", "Take the passenger to the address").into(),
            (JobKind::Cargo(_), 0) if j.load.lent > 0 && self.riding.is_none() => tr("Firmanın aracına bin", "Get in the firm's vehicle").into(),
            (JobKind::Cargo(_), 0) if j.load.lent > 0 => tr("Depo kapısına yanaş", "Pull up at the depot").into(),
            (JobKind::Cargo(k), 0) => format!("{} · {}", at(k).name, j.load.address),
            (JobKind::Cargo(_), _) => {
                let more = if j.load.left > 1 { format!("  ({} {})", j.load.left, tr("teslimat kaldı", "drops left")) } else { String::new() };
                format!("{}: {}{more}", tr("Teslimat", "Deliver to"), j.load.address)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_firm_has_a_depot_near_a_city() {
        let w = World::generate();
        for k in 0..FIRMS.len() {
            let n = (0..crate::world::N as i32)
                .flat_map(|j| (0..crate::world::N as i32).map(move |i| (i, j)))
                .filter(|c| matches!(w.zone.at(ci(c.0, c.1)), Zone::Industry | Zone::Port))
                .flat_map(|c| city::buildings(&w, c))
                .filter(|b| b.usage == Use::Hall && owner(b.id) == k)
                .count();
            assert!(n > 5, "firm {k} has {n} depots");
        }
    }
    #[test]
    fn rank_pays_and_stops_rising() {
        let r = |done| Record { done, stars: 0.0 }.bonus();
        assert_eq!((r(0), r(4), r(400)), (0, 12, 48));
    }
}
