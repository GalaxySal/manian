//! Number plates: a region, three digits and three letters, all held in one number.
use crate::agents::Unit;
use crate::audio::{self, Snd};
use crate::cars::{self, Spec};
use crate::config::Input;
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::render::Object;
use crate::tex;
use crate::ui::{Font, INK, OXIDE, PAPER, Ui, fade, tr};
use crate::wear::sign;
use std::collections::{HashMap, hash_map::Entry};
use std::rc::Rc;

const REGIONS: [&str; crate::world::CITIES] = ["KD", "TH", "DK", "HK", "ÇD", "MR", "VL"];
const LETTERS: [u8; 23] = *b"ABCDEFGHIJKLMNOPRSTUVYZ";
const N: u32 = LETTERS.len() as u32;
/// Initials kept for the state, cabs and farm vehicles.
const RESERVED: [u8; 3] = *b"RTZ";
/// Letters nobody should have to drive behind, in either language, and abbreviations of real groups.
const RUDE: [&str; 40] = [
    "AMK", "AMC", "AMI", "SIK", "SKM", "SKT", "GOT", "GTN", "PIC", "PIS", "OCU", "ORO", "KKK", "PKK", "PUS", "SEX", "SEK", "FUC", "FUK", "FAK", "ASS", "TIT", "CUM", "DIC", "DIK", "COK", "KOK", "NAZ",
    "NIG", "HIV", "GAY", "GEY", "IBN", "PEZ", "YRK", "YAR", "BOK", "LAN", "MAL", "SAL",
];
pub const CUSTOM: i64 = 400;
pub const WASH: i64 = 25;
/// Plates cannot be read from further away and are not drawn.
const READABLE: f32 = 22.0;
const DUST: [f32; 3] = [0.46, 0.38, 0.28];

/// What an unpainted number stands for: `region` by city, `number` 1..=999, `letters` as places in [`LETTERS`].
pub fn code(region: u32, number: u32, letters: [u32; 3]) -> u32 {
    letters.iter().fold(region * 1000 + number, |c, l| c * N + l) + 1
}
fn split(code: u32) -> (usize, u32, [u32; 3]) {
    let c = code.saturating_sub(1);
    let head = c / (N * N * N);
    ((head / 1000) as usize, head % 1000, [c / (N * N) % N, c / N % N, c % N])
}
fn triple(l: [u32; 3]) -> String {
    l.iter().map(|k| char::from(LETTERS.at(*k as usize % LETTERS.len()))).collect()
}
/// "KD 214 ALV"; nothing for a vehicle without a plate.
pub fn text(code: u32) -> String {
    if code == 0 {
        return String::new();
    }
    let (r, n, l) = split(code);
    format!("{} {n:03} {}", REGIONS.at(r.min(REGIONS.len() - 1)), triple(l))
}
fn polite(l: [u32; 3]) -> bool {
    !RUDE.contains(&triple(l).as_str())
}
/// The plate that belongs to a seed: the same car always carries the same one.
pub fn issue(kind: usize, seed: u32, home: usize) -> u32 {
    if kind == cars::BIKE {
        return 0;
    }
    let first = match kind {
        cars::POLICE | cars::GENDARME | cars::BUS => Some(b'R'),
        cars::TAXI => Some(b'T'),
        cars::TRACTOR => Some(b'Z'),
        _ => None,
    };
    let place = |b: u8| LETTERS.iter().position(|l| *l == b).unwrap_or(0) as u32;
    // Most vehicles are from around here, some have come from further away.
    let region = if first.is_some() || !hash(seed ^ 0x71A7).is_multiple_of(5) { home as u32 } else { hash(seed ^ 0x9E3) % REGIONS.len() as u32 };
    let mut r = Rng::new(hash(seed ^ 0x504C) ^ 0x4154);
    let number = 100 + r.below(900) as u32;
    let mut l = [0; 3];
    for _ in 0..24 {
        l = [0; 3].map(|_| r.below(LETTERS.len()) as u32);
        match first {
            Some(b) => l[0] = place(b),
            None if RESERVED.map(place).contains(&l[0]) => continue,
            None => {}
        }
        if polite(l) {
            break;
        }
    }
    code(region.min(REGIONS.len() as u32 - 1), number, l)
}
/// How dirty a vehicle is when first seen.
pub fn grime(kind: usize, seed: u32) -> f32 {
    let k = unit(hash(seed ^ 0xD127));
    match kind {
        cars::TRACTOR => 0.55 + k * 0.4,
        cars::POLICE | cars::GENDARME | cars::TAXI | cars::BUS => k * 0.25,
        cars::PICKUP | cars::TRUCK | cars::LIGHT | cars::HEAVY | cars::RIG..=cars::LOWBED => k * 0.7,
        _ => k * k * 0.75,
    }
}
/// Paint under a coat of dust.
pub fn dusty(tint: [f32; 4], mud: f32) -> [f32; 4] {
    let k = mud.clamp(0.0, 1.0) * 0.55;
    let [r, g, b, a] = tint;
    let [x, y, z] = DUST;
    [lerp(r, x, k), lerp(g, y, k), lerp(b, z, k), a * (1.0 - k * 0.25)]
}

/// Board, letters and the field of the region, by who the vehicle belongs to.
fn colours(kind: usize) -> [[u8; 4]; 3] {
    let white = [236, 236, 230, 120];
    match kind {
        cars::TAXI => [[232, 176, 40, 120], [28, 26, 22, 90], [28, 26, 22, 90]],
        cars::POLICE => [[30, 52, 104, 120], white, [16, 30, 66, 100]],
        cars::GENDARME => [[34, 82, 60, 120], white, [20, 50, 38, 100]],
        cars::BUS => [[40, 88, 94, 120], white, [22, 54, 60, 100]],
        cars::TRACTOR => [[230, 230, 218, 120], [30, 96, 52, 90], [30, 96, 52, 90]],
        _ => [[232, 230, 220, 120], [34, 34, 38, 90], [146, 62, 44, 100]],
    }
}
pub fn board(kind: usize) -> [u8; 4] {
    colours(kind)[0]
}
/// Motorcycles and tractors carry a short plate with two rows.
fn short(kind: usize) -> bool {
    matches!(kind, cars::MOTO | cars::TRACTOR)
}
fn half(kind: usize) -> V2 {
    if short(kind) { v2(0.112, 0.075) } else { v2(0.26, 0.055) }
}
/// Seats of the front and the rear plate on a body, each facing outwards along z.
pub fn mounts(kind: usize, s: &Spec) -> [Option<Xf>; 2] {
    let seat = |a: V3, b: V3, out: f32| {
        let y = (b - a).norm();
        let x = y.cross(v3(0.0, 0.0, out)).norm();
        Xf { x, y, z: x.cross(y), t: (a + b) * 0.5 }
    };
    let flat = |p: V3| Some(Xf::at(p));
    match kind {
        cars::BIKE => [None, None],
        cars::MOTO => [None, Some(Xf { t: v3(0.0, 0.598, 1.012), ..Xf::axis(v3(1.0, 0.0, 0.0), 0.3) })],
        cars::TRACTOR => [None, flat(v3(-0.84, 1.26, 1.772))],
        _ if crate::semi::is_trailer(kind) => [None, Some(crate::lorry::plate(s))],
        _ => {
            let on = |st: f32, y: f32, off: f32| seat(s.skin(st, y, off), s.skin(st, y + 0.11, off), if st < 1.0 { -1.0 } else { 1.0 });
            let (low, off) = s.plate_seat();
            let front = on(0.0, low, off);
            let rear = if s.framed() {
                crate::lorry::plate(s)
            } else if kind == cars::TRUCK {
                Xf::at(v3(0.0, 0.79, s.l * 0.5 + 0.058))
            } else {
                on(3.0, s.ride + (s.tail - s.ride) * 0.5, 0.022)
            };
            [Some(front), Some(rear)]
        }
    }
}
/// One plate; `dirt` runs from 0 to 3.
fn make(number: u32, kind: usize, dirt: u8) -> Mesh {
    let mut m = Mesh::default();
    let k = f32::from(dirt) / 3.0 * 0.6;
    let soil = DUST.map(|c| c * 255.0);
    let dull = |c: [u8; 4]| {
        let [r, g, b, a] = c;
        [lerp(f32::from(r), soil[0], k) as u8, lerp(f32::from(g), soil[1], k) as u8, lerp(f32::from(b), soil[2], k) as u8, (f32::from(a) * (1.0 - k)) as u8]
    };
    let [ground, ink, field] = colours(kind).map(dull);
    let pale = dull([240, 238, 230, 60]);
    let h = half(kind);
    let mut face = |x: [f32; 2], y: [f32; 2], z: f32, c: [u8; 4]| {
        m.quad(tex::FLAT, [v3(x[0], y[0], z), v3(x[1], y[0], z), v3(x[1], y[1], z), v3(x[0], y[1], z)], [[0.0; 2]; 4], c);
    };
    // A frame in the colour of the letters, the board, then the field of the region.
    // Nothing lies on top of anything else but the letters, or it would flicker from a few steps away.
    let e = 0.0035;
    for side in [-1.0, 1.0] {
        let [a, b] = [side * h.x, side * (h.x - e)];
        face([a.min(b), a.max(b)], [-h.y, h.y], 0.0, ink);
        let [a, b] = [side * h.y, side * (h.y - e)];
        face([-h.x + e, h.x - e], [a.min(b), a.max(b)], 0.0, ink);
    }
    let (r, n, l) = split(number);
    let (region, digits, letters) = (REGIONS.at(r.min(REGIONS.len() - 1)), format!("{n:03}"), triple(l));
    let mut words: Vec<(&str, f32, V2, [u8; 4])> = Vec::new();
    if short(kind) {
        let edge = -0.03;
        face([-h.x + e, edge], [0.004, h.y - e], 0.0, field);
        face([edge, h.x - e], [0.004, h.y - e], 0.0, ground);
        face([-h.x + e, h.x - e], [-h.y + e, 0.004], 0.0, ground);
        words.extend([(region, 0.036, v2((edge - h.x) * 0.5, 0.021), pale), (&digits, 0.047, v2(0.039, 0.015), ink), (&letters, 0.052, v2(0.0, -0.061), ink)]);
    } else {
        let edge = -h.x + 0.105;
        face([-h.x + e, edge], [-h.y + e, h.y - e], 0.0, field);
        face([edge, h.x - e], [-h.y + e, h.y - e], 0.0, ground);
        words.extend([(region, 0.052, v2((edge - h.x) * 0.5, -0.026), pale), (&digits, 0.07, v2(-0.066, -0.035), ink), (&letters, 0.07, v2(0.142, -0.035), ink)]);
    }
    for (w, tall, p, c) in words {
        m.append(&sign(w, tall, c), Xf::at(v3(p.x, p.y, 0.004)), None);
    }
    // Mud thrown up by the wheels, thickest along the lower edge.
    let mut rng = Rng::new(number ^ 0x3D);
    for _ in 0..usize::from(dirt) * 7 {
        let c = v2(rng.range(-h.x, h.x) * 0.95, h.y * (rng.range(0.0, 1.0).powi(2) * 1.6 - 0.95));
        let size = rng.range(0.003, 0.012);
        let ring: Vec<V3> = (0..=8)
            .map(|i| {
                let a = i as f32 / 8.0 * TAU;
                let r = size * if i % 8 == 0 { 1.0 } else { rng.range(0.6, 1.25) };
                v3((c.x + a.cos() * r * 1.3).clamp(-h.x, h.x), (c.y + a.sin() * r).clamp(-h.y, h.y), 0.0055)
            })
            .collect();
        for w in ring.windows(3).step_by(2) {
            m.quad(tex::FLAT, [v3(c.x, c.y, 0.0055), w.at(0), w.at(1), w.at(2)], [[0.0; 2]; 4], [112, 92, 66, 20]);
        }
    }
    m
}

/// A plate being chosen at the garage: three digits, then three places in the alphabet.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Slate {
    region: u32,
    marks: [u32; 6],
    slot: usize,
}
impl Slate {
    fn new(code: u32, region: usize) -> Self {
        let (_, n, [a, b, c]) = split(code);
        Self { region: region as u32, marks: [n / 100, n / 10 % 10, n % 10, a, b, c], slot: 0 }
    }
    fn code(&self) -> u32 {
        let [a, b, c, x, y, z] = self.marks;
        code(self.region, a * 100 + b * 10 + c, [x, y, z])
    }
    fn turn(&mut self, by: u32) {
        let n = if self.slot < 3 { 10 } else { N };
        if let Some(m) = self.marks.get_mut(self.slot) {
            *m = (*m + if by == 0 { n - 1 } else { 1 }) % n;
        }
    }
    /// Takes a typed character if it fits the place it lands on.
    fn strike(&mut self, c: char) -> bool {
        let c = match c {
            'ı' | 'i' | 'İ' => 'I',
            'ç' | 'Ç' => 'C',
            'ş' | 'Ş' => 'S',
            'ğ' | 'Ğ' => 'G',
            'ö' | 'Ö' => 'O',
            'ü' | 'Ü' => 'U',
            c => c.to_ascii_uppercase(),
        };
        let mark = if self.slot < 3 { c.to_digit(10) } else { LETTERS.iter().position(|l| char::from(*l) == c).map(|k| k as u32) };
        let Some(k) = mark else { return false };
        put(&mut self.marks, self.slot, k);
        self.slot = (self.slot + 1).min(5);
        true
    }
    /// Why a plate cannot be given out.
    fn fault(&self, taken: bool) -> Option<&'static str> {
        let [a, b, c, x, y, z] = self.marks;
        if a + b + c == 0 {
            Some(tr("Sayı 000 olamaz.", "The number can't be 000."))
        } else if RESERVED.contains(&LETTERS.at(x as usize)) {
            Some(tr("R, T ve Z ile başlayanlar resmî araç, taksi ve çiftliğe ayrılmış.", "R, T and Z are kept for official, cab and farm vehicles."))
        } else if !polite([x, y, z]) {
            Some(tr("Bu harfler verilmiyor.", "These letters aren't issued."))
        } else {
            taken.then(|| tr("Bu plaka başka bir araçta.", "Another vehicle has this plate."))
        }
    }
}

#[derive(Default)]
pub struct Plates {
    made: HashMap<(u32, u8, u8), Shared>,
    pub slate: Option<Slate>,
    /// The plate last read out on the police radio.
    called: u32,
}

impl Game {
    /// The city whose plates are given out around a place.
    pub fn region(&self, p: V2) -> usize {
        let far = |c: &crate::world::Place| (self.world.node(crate::world::ni(c.node.0, c.node.1)) - p).len() - c.radius;
        self.world.cities().enumerate().map(|(k, c)| (k, far(c))).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |x| x.0)
    }
    fn taken(&self, plate: u32, but: u32) -> bool {
        self.cars.iter().any(|c| c.car.plate == plate && c.car.id != but)
    }
    /// A plate for a vehicle that is about to appear; no two on the road share one.
    pub fn register(&self, kind: usize, seed: u32, p: V2) -> u32 {
        let home = self.region(p);
        (0..16).map(|k| issue(kind, seed ^ (k * 0x1_0001), home)).find(|c| *c == 0 || !self.taken(*c, 0)).unwrap_or(0)
    }
    /// Plate of a vehicle in the day's listings, which it keeps once bought.
    pub fn offered(&self, day: u32, i: usize, kind: usize) -> u32 {
        let h = hash2(day as i32, i as i32, 0x1A7);
        issue(kind, h, hash(h) as usize % 3)
    }
    /// Colour, make and plate as they are read out.
    pub fn describe(&self, u: &Unit) -> String {
        let name = crate::lorry::title(u.car.kind, u.car.bed.form);
        let [t, e] = cars::colour_name(u.car.tint);
        format!("{} {name}, {}", tr(t, e), text(u.car.plate))
    }
    fn car_outside(&mut self) -> Option<&mut Unit> {
        let near = self.me.pos;
        self.cars.iter_mut().filter(|c| c.touched && (c.car.pos - near).len() < 45.0 && !c.car.dead()).min_by(|a, b| (a.car.pos - near).len2().total_cmp(&(b.car.pos - near).len2()))
    }
    pub fn wash_car(&mut self) -> bool {
        self.car_outside().filter(|u| u.car.mud > 0.05).map(|u| u.car.mud = 0.0).is_some()
    }
    pub fn open_slate(&mut self) {
        let region = self.region(self.me.pos.xz());
        match self.car_outside().map(|u| u.car.plate) {
            Some(0) => self.note(tr("Bisiklete plaka takılmıyor.", "Bicycles don't carry plates.")),
            Some(p) => self.plates.slate = Some(Slate::new(p, region)),
            None => self.note(tr("Önce arabanı kapının önüne getir.", "Bring your car to the door first.")),
        }
    }
    /// Keys while a plate is being chosen.
    pub fn choosing(&mut self, input: &Input) {
        let Some(mut s) = self.plates.slate else { return };
        let before = s;
        for c in input.typed.chars() {
            s.strike(c);
        }
        if input.key(0x26) || input.pad_key(1) || input.wheel > 0 {
            s.turn(1);
        }
        if input.key(0x28) || input.pad_key(2) || input.wheel < 0 {
            s.turn(0);
        }
        if input.key(0x25) || input.key(0x08) || input.pad_key(4) {
            s.slot = s.slot.saturating_sub(1);
        }
        if input.key(0x27) || input.pad_key(8) {
            s.slot = (s.slot + 1).min(5);
        }
        if s != before {
            audio::ui(Snd::Tick);
        }
        self.plates.slate = Some(s);
        if input.key(0x1B) || input.pad_key(0x2000) {
            self.plates.slate = None;
        } else if input.key(0x0D) || input.pad_key(0x1000) {
            self.fit_plate(s);
        }
    }
    fn fit_plate(&mut self, s: Slate) {
        let id = self.car_outside().map_or(0, |u| u.car.id);
        if let Some(f) = s.fault(self.taken(s.code(), id)) {
            return self.note(f);
        }
        if self.me.money < CUSTOM {
            return self.note(tr("Paran yetmiyor.", "Not enough money."));
        }
        let Some(u) = self.car_outside() else { return };
        u.car.plate = s.code();
        self.me.money -= CUSTOM;
        self.plates.slate = None;
        audio::ui(Snd::Cash);
        self.note(format!("{} {}", tr("Plaka takıldı:", "Plate fitted:"), text(s.code())));
    }
    /// Puts a vehicle before Selim with the given coat of mud.
    #[cfg(feature = "probe")]
    pub fn probe_plate(&mut self, kind: usize, mud: f32) -> u32 {
        let n = crate::agents::road_node(&self.world, self.me.pos.xz());
        let c = self.world.node(n);
        let d = self.world.neighbours(n).max_by_key(|x| x.3).map_or(v2(0.0, 1.0), |x| (self.world.node(x.0) - c).norm());
        self.cars.clear();
        let i = self.add_car(kind, (c + d * 14.0).at(0.0), yaw_of(d.at(0.0)), crate::agents::Role::Loose, 77 + kind as u32);
        let Some(u) = self.cars.get_mut(i) else { return 0 };
        (u.touched, u.car.lights, u.car.mud) = (true, self.env_night > 0.35, mud);
        println!("  plate {} {}", cars::SPECS.get(kind).map_or("", |s| s.name), text(u.car.plate));
        u.car.id
    }
    /// Reads the plate of the car the police are after out on their radio.
    pub fn run_plates(&mut self) {
        if self.wanted == 0 {
            self.plates.called = 0;
            return;
        }
        let Some(u) = self.riding_car().filter(|u| u.car.plate != 0 && u.car.plate != self.plates.called && self.unseen < 1.0 && !self.bus.aboard) else { return };
        let (plate, says) = (u.car.plate, self.describe(u));
        self.plates.called = plate;
        self.note(format!("{} {says}", tr("Telsiz, aranan araç:", "Police radio, vehicle wanted:")));
    }
    pub fn draw_plates(&mut self, out: &mut Vec<Object>, night: bool) {
        let eye = self.cam.t;
        let forward = -self.cam.z;
        if self.plates.made.len() > 160 {
            self.plates.made.clear();
        }
        let mut fresh = 0;
        for u in &self.cars {
            let d = u.car.pos - eye;
            if u.car.plate == 0 || d.len() > READABLE || d.dot(forward) < -8.0 {
                continue;
            }
            let Some(m) = self.models.get(u.car.kind) else { continue };
            let xf = u.car.xf();
            for (k, seat) in m.mounts.iter().enumerate() {
                let Some(seat) = seat else { continue };
                let mut f = xf.then(*seat);
                f.t = xf.point(seat.t + u.car.bent.at(k));
                if (eye - f.t).dot(f.z) < 0.0 {
                    continue;
                }
                let key = (u.car.plate, u.car.kind as u8, (u.car.mud * 3.4) as u8);
                let mesh = match self.plates.made.entry(key) {
                    Entry::Occupied(e) => e.into_mut(),
                    // A street full of new cars is written out over a few frames.
                    Entry::Vacant(_) if fresh >= 4 => continue,
                    Entry::Vacant(e) => {
                        fresh += 1;
                        e.insert(Rc::new(make(key.0, u.car.kind, key.2.min(3)).upload()))
                    }
                };
                // A small lamp lights the rear plate along with the tail lamps.
                let lit = k == 1 && u.car.lights && night && !u.car.dead();
                out.push(Object { mesh: mesh.clone(), xf: f, tint: [1.0; 4], shadow: false, emissive: if lit { 0.42 } else { 0.0 } });
            }
        }
    }
}

/// The form filled in at the garage.
pub fn form(u: &mut Ui, g: &Game, s: &Slate, [x, y, w]: [f32; 3]) {
    u.rect(x, y, w, 236.0, PAPER);
    u.rect(x, y, w, 5.0, OXIDE);
    u.text(Font::Name, x + 22.0, y + 18.0, tr("Özel plaka", "Your own plate"), INK);
    let price = format!("₺{CUSTOM}");
    u.text(Font::Text, x + w - 22.0 - u.measure(Font::Text, &price), y + 24.0, &price, if g.me.money < CUSTOM { OXIDE } else { INK });
    let [ground, ink, field] = colours(cars::SEDAN).map(|[r, g, b, _]| [r, g, b, 255]);
    let (px, py, pw, ph) = (x + 22.0, y + 74.0, w - 44.0, 76.0);
    u.rect(px, py, pw, ph, ink);
    u.rect(px + 2.0, py + 2.0, pw - 4.0, ph - 4.0, ground);
    u.rect(px + 2.0, py + 2.0, 70.0, ph - 4.0, field);
    u.center(Font::Name, px + 37.0, py + 20.0, REGIONS.at((s.region as usize).min(REGIONS.len() - 1)), PAPER);
    let cell = (pw - 72.0 - 34.0) / 6.0;
    for (i, m) in s.marks.iter().enumerate() {
        let c = px + 82.0 + cell * (i as f32 + 0.5) + if i > 2 { 14.0 } else { 0.0 };
        let on = i == s.slot;
        if on {
            u.rect(c - cell * 0.5 + 3.0, py + 10.0, cell - 6.0, ph - 20.0, ink);
        }
        let word = if i < 3 { m.to_string() } else { char::from(LETTERS.at(*m as usize)).to_string() };
        u.center(Font::Name, c, py + 20.0, &word, if on { ground } else { ink });
    }
    let id = g.cars.iter().filter(|c| c.touched).min_by(|a, b| (a.car.pos - g.me.pos).len2().total_cmp(&(b.car.pos - g.me.pos).len2())).map_or(0, |c| c.car.id);
    let (says, col) = s.fault(g.taken(s.code(), id)).map_or((tr("Bu plaka boşta.", "This plate is free."), fade(INK, 0.7)), |f| (f, OXIDE));
    u.text(Font::Tiny, x + 22.0, y + 164.0, says, col);
    u.text(Font::Tiny, x + 22.0, y + 204.0, tr("Yaz veya oklarla seç    Enter: tak    Esc: vazgeç", "Type or use the arrows    Enter: fit    Esc: cancel"), INK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plate_reads_back_as_it_was_written() {
        for (r, n, l) in [(0, 214, [0, 10, 20]), (6, 999, [22; 3]), (1, 1, [0; 3])] {
            let c = code(r, n, l);
            assert_eq!(split(c), (r as usize, n, l));
        }
        assert_eq!(text(code(0, 214, [0, 11, 20])), "KD 214 ALV");
        assert_eq!(text(0), "");
    }
    #[test]
    fn plates_are_polite_steady_and_told_apart() {
        let mut seen = std::collections::HashSet::new();
        for seed in 0..20_000 {
            let c = issue(cars::SEDAN, seed, 1);
            assert_eq!(c, issue(cars::SEDAN, seed, 1));
            let (_, n, l) = split(c);
            assert!(polite(l) && (100..1000).contains(&n), "{}", text(c));
            assert!(!RESERVED.contains(&LETTERS.at(l[0] as usize)), "{}", text(c));
            seen.insert(c);
        }
        assert!(seen.len() > 19_950, "{}", seen.len());
        assert!(text(issue(cars::TAXI, 5, 0)).starts_with("KD ") && text(issue(cars::TAXI, 5, 0)).contains(" T"));
        assert_eq!(issue(cars::BIKE, 5, 0), 0);
        assert!(RUDE.iter().all(|w| w.len() == 3));
    }
    #[test]
    fn a_chosen_plate_is_typed_and_checked() {
        let mut s = Slate::new(code(0, 214, [0; 3]), 2);
        for c in "061şiz".chars() {
            assert!(s.strike(c), "{c}");
        }
        assert_eq!(text(s.code()), "DK 061 SIZ");
        assert!(s.fault(false).is_none() && s.fault(true).is_some());
        assert!(!s.strike('q') && !s.strike('7'));
        s.slot = 3;
        "sik".chars().for_each(|c| _ = s.strike(c));
        assert!(s.fault(false).is_some());
        s.slot = 0;
        "000".chars().for_each(|c| _ = s.strike(c));
        assert!(s.fault(false).is_some());
    }
    #[test]
    fn every_plate_sits_on_the_body_and_faces_outwards() {
        for (k, s) in cars::SPECS.iter().enumerate() {
            for (side, f) in mounts(k, s).iter().enumerate().filter_map(|(i, f)| f.map(|f| (i, f))) {
                assert!(f.z.z * if side == 0 { -1.0 } else { 1.0 } > 0.8 && f.x.cross(f.y).dot(f.z) > 0.99, "{} {side}", s.name);
                assert!(f.t.z.abs() < s.l * 0.5 + 0.2 && f.t.y > 0.2 && f.t.y < 1.4, "{} {side} {:?}", s.name, f.t);
            }
        }
    }
}
