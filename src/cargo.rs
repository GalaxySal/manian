//! Haulage firms: who hires, what they pay, and the delivery shift from depot to door.
use crate::agents::Role;
use crate::audio::{self, Snd};
use crate::cars::{self, SPECS};
use crate::city::{self, Building, Use};
use crate::config::{self, Act, Input, Settings};
use crate::ffi;
use crate::game::{Game, Job, JobKind};
use crate::haul::{Haul, Place};
use crate::lands;
use crate::longhaul::{LICENCE, LONG};
use crate::lorry::Form;
use crate::math::*;
use crate::skill::Skill;
use crate::tex;
use crate::ui::{Col, tr};
use crate::world::{HALF_W, World, Zone, ci};
use std::collections::BTreeMap;

pub struct Firm {
    pub name: &'static str,
    pub line: [&'static str; 2],
    pub color: Col,
    pub ink: Col,
    /// Vehicles the firm loads, the first being the one it lends.
    pub fleet: &'static [usize],
    pub drops: u32,
    pub reach: [f32; 2],
    pub base: i64,
    pub rate: f32,
    /// Average speed in m/s the schedule expects.
    haste: f32,
    /// Unloaded at the depot gate instead of carried to a door.
    pub heavy: bool,
    /// How much a knock on the vehicle spoils the goods.
    pub frail: f32,
    /// Finished deliveries, for any firm, before this one hires.
    pub after: u32,
    /// Work for a light lorry, loaded and unloaded by hand or with the tub.
    pub haul: Option<Haul>,
    /// The only land it works in, if there is one.
    pub land: u8,
}
pub const FIRMS: [Firm; 12] = [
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
        haul: None,
        land: 0,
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
        haul: None,
        land: 0,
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
        haul: None,
        land: 0,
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
        haul: None,
        land: 0,
    },
    Firm {
        name: "Bağlar Hal",
        line: ["Köyden hale sebze ve süt", "Vegetables and milk from the villages"],
        color: [94, 122, 44, 255],
        ink: [246, 242, 222, 255],
        fleet: &[cars::LIGHT, cars::HEAVY],
        drops: 1,
        reach: [900.0, 6500.0],
        base: 240,
        rate: 0.19,
        haste: 9.0,
        heavy: true,
        frail: 1.4,
        after: 0,
        haul: Some(Haul { lends: [Form::Open, Form::Cold], forms: &[Form::Open, Form::Cold, Form::Tent], from: Place::Farm, to: Place::Depot, vines: false }),
        land: 0,
    },
    Firm {
        name: "Taşkıran Malzeme",
        line: ["Sanayiye mıcır, damperli kamyonet", "Gravel for the works, by tipper"],
        color: [178, 84, 34, 255],
        ink: [250, 240, 220, 255],
        fleet: &[cars::HEAVY],
        drops: 1,
        reach: [700.0, 4000.0],
        base: 260,
        rate: 0.21,
        haste: 8.0,
        heavy: true,
        frail: 0.5,
        after: 2,
        haul: Some(Haul { lends: [Form::Tip; 2], forms: &[Form::Tip], from: Place::Depot, to: Place::Depot, vines: false }),
        land: 0,
    },
    Firm {
        name: "Eşik Taşımacılık",
        line: ["Evden eve taşıma", "House moves, door to door"],
        color: [62, 64, 104, 255],
        ink: [240, 222, 178, 255],
        fleet: &[cars::LIGHT, cars::HEAVY],
        drops: 1,
        reach: [400.0, 2600.0],
        base: 280,
        rate: 0.2,
        haste: 7.5,
        heavy: false,
        frail: 2.2,
        after: 4,
        haul: Some(Haul { lends: [Form::Box, Form::Tent], forms: &[Form::Box, Form::Tent], from: Place::Home, to: Place::Home, vines: false }),
        land: 0,
    },
    Firm {
        name: "Uzunyol Lojistik",
        line: ["Şehirler arası dorse, belge ister", "Trailers between cities, licence needed"],
        color: [30, 88, 96, 255],
        ink: [244, 226, 180, 255],
        fleet: &[cars::RIG],
        drops: 1,
        reach: [2200.0, 13000.0],
        base: 900,
        rate: 0.2,
        haste: 9.0,
        heavy: true,
        frail: 0.8,
        after: 0,
        haul: None,
        land: 0,
    },
    Firm {
        name: "Başak Tahıl",
        line: ["Harman Ovası, tarladan değirmene", "The eastern plain, from field to mill"],
        color: [206, 158, 44, 255],
        ink: [52, 36, 18, 255],
        fleet: &[cars::HEAVY],
        drops: 1,
        reach: [900.0, 6000.0],
        base: 300,
        rate: 0.2,
        haste: 9.0,
        heavy: true,
        frail: 0.4,
        after: 0,
        haul: Some(Haul { lends: [Form::Tip; 2], forms: &[Form::Tip], from: Place::Farm, to: Place::Depot, vines: false }),
        land: lands::EAST,
    },
    Firm {
        name: "Doruk Orman",
        line: ["Kuzey dağları, ormandan hızara", "The northern hills, from wood to sawmill"],
        color: [52, 70, 50, 255],
        ink: [236, 214, 170, 255],
        fleet: &[cars::LIGHT, cars::HEAVY],
        drops: 1,
        reach: [900.0, 6000.0],
        base: 380,
        rate: 0.24,
        haste: 7.5,
        heavy: true,
        frail: 0.5,
        after: 0,
        haul: Some(Haul { lends: [Form::Open; 2], forms: &[Form::Open], from: Place::Wood, to: Place::Depot, vines: false }),
        land: lands::NORTH,
    },
    Firm {
        name: "Mirasol Balık",
        line: ["Güney adaları, buz erimeden", "The southern isles, before the ice melts"],
        color: [34, 118, 148, 255],
        ink: [244, 248, 250, 255],
        fleet: &[cars::LIGHT, cars::HEAVY],
        drops: 1,
        reach: [700.0, 5000.0],
        base: 340,
        rate: 0.24,
        haste: 10.0,
        heavy: true,
        frail: 0.8,
        after: 0,
        haul: Some(Haul { lends: [Form::Cold; 2], forms: &[Form::Cold], from: Place::Quay, to: Place::Shop, vines: false }),
        land: lands::SOUTH,
    },
    Firm {
        name: "Asma Bağcılık",
        line: ["Batı bağları, üzüm ezilmeden", "The western vineyards, without a crushed grape"],
        color: [104, 38, 72, 255],
        ink: [244, 226, 206, 255],
        fleet: &[cars::LIGHT, cars::HEAVY],
        drops: 1,
        reach: [900.0, 6000.0],
        base: 360,
        rate: 0.22,
        haste: 7.0,
        heavy: true,
        frail: 2.0,
        after: 0,
        haul: Some(Haul { lends: [Form::Open; 2], forms: &[Form::Open, Form::Tent], from: Place::Farm, to: Place::Depot, vines: true }),
        land: lands::WEST,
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
    pub car: u32,
    pub health: f32,
    pub leg: f32,
    pub lent: u32,
    /// The player is holding a parcel.
    pub held: bool,
}

/// The firm that runs a warehouse.
pub fn owner(building: u32) -> usize {
    hash(building ^ 0x3a17) as usize % 4
}
/// Texture of a firm's board and its corners there, bottom left first and counter-clockwise.
pub fn strip(firm: usize) -> (usize, [[f32; 2]; 4]) {
    let row = (firm % 4) as f32;
    let (a, b) = (row / 4.0 + 0.004, (row + 1.0) / 4.0 - 0.004);
    (tex::LIVERY + firm / 4, [[0.0, b], [1.0, b], [1.0, a], [0.0, a]])
}
/// Firm and body colour for part of the vans and lorries on the road.
pub fn marked(kind: usize, seed: u32) -> Option<(u8, [f32; 4])> {
    let h = hash(seed ^ 0x77e1);
    let k = if kind == cars::TRUCK { 3 } else { h as usize % 3 };
    (h >> 8 & 15 < 9).then(|| (k as u8 + 1, body_paint(k)))
}
/// The same for light lorries, whose body says what they carry.
pub fn marked_lorry(form: Form, seed: u32, land: u8) -> Option<(u8, [f32; 4])> {
    let list: Vec<usize> = (0..FIRMS.len()).filter(|k| at(*k).land == 0 || at(*k).land == land).filter(|k| at(*k).haul.as_ref().is_some_and(|h| h.forms.contains(&form))).collect();
    let h = hash(seed ^ 0x77e2);
    let k = list.get(h as usize % list.len().max(1)).copied()?;
    (h >> 8 & 15 < 7).then(|| (k as u8 + 1, body_paint(k)))
}
pub fn body_paint(firm: usize) -> [f32; 4] {
    let c = if firm == 1 { [232, 228, 218, 255] } else { at(firm).color };
    let [r, g, b, _] = c.map(|v| f32::from(v) / 255.0);
    [r, g, b, 0.86]
}
fn at(i: usize) -> &'static Firm {
    FIRMS.get(i).unwrap_or(&FIRMS[0])
}

/// Paints four of the boards one under another, lettered with the sign face.
pub fn boards(sheet: usize) -> Vec<u8> {
    let (size, tall) = (tex::SIZE, tex::SIZE / 4);
    let mut out: Vec<u8> = (0..size * size)
        .flat_map(|i| {
            let [r, g, b, _] = at(sheet * 4 + i / size / tall).color;
            [r, g, b, 70]
        })
        .collect();
    let mut px = vec![0u8; 256 * 256];
    for (k, f) in FIRMS.iter().skip(sheet * 4).take(4).enumerate() {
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
                    dot(30 + bar * 19 + x + if sheet == 0 { 64 - y } else { y } / 3, 32 + y, 255, f.ink);
                }
            }
        }
        let left = 78 + k as i32 * 19;
        for (text, tall, weight, top) in [(first.to_string(), 62, 700, 14), (rest.to_uppercase(), 27, 400, 80)] {
            let (font, ascent, _) = ffi::font_open(crate::ui::SIGN, tall * 5 / 4, weight);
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
        if f.land > 0 && self.world.land_at(self.me.pos.xz()) != f.land {
            return ["Biz yalnız kendi bölgemizde çalışıyoruz. Buraya gelince ara.", "We only work in our own region. Call us when you're here."];
        }
        if firm == LONG && !self.done.contains(LICENCE) {
            return ["Ağır vasıta belgen yok. Önce Kılavuz Sürüş Kursu'nu bitir.", "You have no heavy goods licence. Take the Kılavuz driving course first."];
        }
        let yard = if firm == LONG { self.trailer_yard() } else { None };
        let door = match &f.haul {
            _ if firm == LONG => yard.as_ref().map(|y| y.0),
            Some(h) => self.haul_from(h, firm),
            None => self.nearest_by(&|b| b.usage == Use::Hall && owner(b.id) == firm).map(|b| b.door_pos().xz()),
        };
        let Some(door) = door else {
            return ["Bu bölgede açık depomuz yok.", "We have no depot open in this area."];
        };
        let district = self.world.district(door);
        let address = if let Some((_, name)) = yard {
            name
        } else if f.haul.is_some() {
            district.to_string()
        } else {
            format!("{district} {}", tr("deposu", "depot"))
        };
        let load = Load { left: f.drops, address, goods: 1.0, ..Load::default() };
        self.job = Some(Job { kind: JobKind::Cargo(firm), stage: 0, target: door, timer: 90.0 + (door - self.me.pos.xz()).len() / 5.0, reward: 0, fare: 0, load });
        self.reroute();
        if firm == LONG {
            return ["Dorse yüklü bekliyor. Acele etme, sağlam git.", "The trailer is loaded and waiting. No rush, drive safely."];
        }
        if f.haul.is_some() {
            return ["Tamam, yükleme yerinde bekliyoruz. Acele etme.", "Good, we'll be at the loading place. No rush."];
        }
        ["Tamam, seni depoda bekliyoruz.", "Good, we'll be waiting at the depot."]
    }
    /// Firm that would hire for the vehicle being driven.
    pub fn firm_for(kind: usize, form: Form, land: u8) -> Option<usize> {
        match kind {
            cars::LIGHT | cars::HEAVY => {
                let hires = |own: u8| FIRMS.iter().position(|f| f.land == own && f.haul.as_ref().is_some_and(|h| h.lends.contains(&form)));
                hires(land).or_else(|| hires(0))
            }
            cars::VAN | cars::PICKUP => Some(1),
            cars::TRUCK => Some(3),
            cars::RIG => Some(LONG),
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
    fn address(&mut self, near: f32, far: f32, to: Place) -> Option<(V2, String)> {
        let here = self.me.pos.xz();
        let depot = to == Place::Depot;
        let land = self.world.land_at(here);
        for _ in 0..400 {
            let a = self.rng.range(0.0, TAU);
            let (i, j) = World::cell_of(here + v2(a.cos(), a.sin()) * self.rng.range(near, far));
            let zone = self.world.zone.at(ci(i, j));
            // Nobody is sent across the water for a single round.
            if self.world.land_of((i, j)) != land || !zone.paved() || depot && !matches!(zone, Zone::Industry | Zone::Port) {
                continue;
            }
            let list: Vec<Building> = city::buildings(&self.world, (i, j))
                .into_iter()
                .filter(|b| match to {
                    Place::Depot => b.usage == Use::Hall,
                    Place::Home => b.usage == Use::Home,
                    Place::Shop => matches!(b.usage, Use::Market | Use::Cafe | Use::Grill),
                    _ => matches!(b.usage, Use::Home | Use::Office) || b.usage.is_shop(),
                })
                .collect();
            if let Some(b) = list.get(self.rng.below(list.len().max(1))) {
                let p = b.door_pos().xz();
                return Some((p, format!("{} No {}", self.world.district(p), b.id % 140 + 1)));
            }
        }
        None
    }
    pub fn next_drop(&mut self, f: &Firm) {
        let to = f.haul.as_ref().map_or(if f.heavy { Place::Depot } else { Place::Door }, |h| h.to);
        let found = self.address(f.reach[0], f.reach[1], to);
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
        if firm == LONG {
            return self.run_long((firm, f), dt);
        }
        if let Some(h) = &f.haul {
            return self.run_haul((firm, f, h), input, set, dt);
        }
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
    /// A haulage shift under way, with the vehicle it is done in.
    pub fn save_job(&self, m: &mut BTreeMap<String, String>) {
        let Some(j) = &self.job else { return };
        let JobKind::Cargo(firm) = j.kind else { return };
        let l = &j.load;
        let id = if j.stage > 0 && firm != LONG { l.car } else { l.lent };
        if let Some(u) = self.cars.iter().find(|u| u.car.id == id && !u.car.dead()) {
            m.insert("job_car".into(), u.row());
        } else if j.stage > 0 && firm != LONG {
            return;
        }
        let v = [firm as f32, j.stage as f32, j.target.x, j.target.y, j.timer, j.reward as f32, l.left as f32, l.goods, l.leg, f32::from(l.lent > 0 && l.lent == id)];
        m.insert("job".into(), v.map(|x| x.to_string()).join(" "));
        m.insert("job_address".into(), l.address.clone());
    }
    pub fn load_job(&mut self, m: &BTreeMap<String, String>) {
        let [firm, stage, x, z, timer, reward, left, goods, leg, lent] = config::list(m, "job")[..] else { return };
        if firm as usize >= FIRMS.len() {
            return;
        }
        let row = config::list(m, "job_car");
        // The same vehicle may already stand there as the last one driven.
        let there = self.cars.iter().find(|u| u.car.id == self.last_car && (u.car.pos.xz() - v2(row.at(1), row.at(2))).len() < 0.5).map(|u| u.car.id);
        let id = there.or_else(|| self.add_row(&row)).unwrap_or(0);
        let long = firm as usize == LONG;
        if stage > 0.0 && id == 0 && !long {
            return;
        }
        let health = self.cars.iter().find(|u| u.car.id == id).map_or(100.0, |u| u.car.health);
        let load = Load {
            left: left as u32,
            address: m.get("job_address").cloned().unwrap_or_default(),
            goods,
            car: if stage > 0.0 && !long { id } else { 0 },
            health,
            leg,
            lent: if lent > 0.5 { id } else { 0 },
            held: false,
        };
        self.job = Some(Job { kind: JobKind::Cargo(firm as usize), stage: stage as u32, target: v2(x, z), timer, reward: reward as i64, fare: 0, load });
    }
    pub fn drop_off(&mut self, firm: usize, f: &Firm) {
        let Some(j) = &mut self.job else { return };
        let bonus = self.cell.firms.get(firm).map_or(0, Record::bonus);
        let full = (f.base as f32 + j.load.leg * f.rate) * (1.0 + bonus as f32 / 100.0);
        let tip = j.tip().unwrap_or(0);
        let pay = (full * j.load.goods) as i64 + tip;
        let stars = 5.0 * j.load.goods;
        j.reward += pay;
        j.load.left = j.load.left.saturating_sub(1);
        j.load.held = false;
        let (left, total) = (j.load.left, j.reward);
        let mut raised = false;
        self.learn(Skill::Power, 6.0);
        if f.haul.is_some() || f.fleet.contains(&cars::TRUCK) || firm == LONG {
            self.learn(Skill::Heavy, 25.0);
        }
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
        self.receive(who.clone(), [format!("Vardiya tamam. Toplam ₺{total} hesabına geçti."), format!("Shift done. ₺{total} is in your account.")], None);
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
        if j.kind == JobKind::Course {
            return self.course_goal();
        }
        if j.kind == JobKind::Cargo(LONG) {
            return self.long_goal();
        }
        if let JobKind::Cargo(k) = j.kind
            && let Some(s) = at(k).haul.as_ref().and_then(|h| self.haul_goal(h, &j.load.address))
        {
            return s;
        }
        match (j.kind, j.stage) {
            (JobKind::Taxi, s) if s % 2 == 0 => tr("Yolcuyu al", "Pick up the passenger").into(),
            (JobKind::Course, _) => String::new(),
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
    fn being_late_costs_nothing_but_the_tip() {
        let job = |stage, timer| Job { kind: JobKind::Cargo(0), stage, target: V2::default(), timer, reward: 0, fare: 0, load: Load::default() };
        assert_eq!([job(1, 60.0), job(1, 0.0), job(1, -400.0), job(0, 60.0)].map(|j| j.tip()), [Some(30), None, None, None]);
    }
    #[test]
    fn every_firm_has_a_depot_near_a_city() {
        let w = World::generate();
        for k in 0..4 {
            let n = crate::world::cells()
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
