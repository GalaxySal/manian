//! The people who live in the blocks: who they are, when they are home, and what neighbours do for each other.
use crate::agents::{Mind, Person};
use crate::audio::{self, Snd};
use crate::city::Building;
use crate::flats::{self, units};
use crate::folk::{Nature, Temper};
use crate::game::{Buy, Game, Item, Shop};
use crate::interior::{Fit, Interior, floor_y};
use crate::math::*;
use crate::people::Dress;
use crate::render::Object;
use crate::stairs::{Span, Well};
use crate::ui::tr;
use std::collections::{BTreeMap, BTreeSet};

/// Real seconds in an hour of the game.
const HOUR: f32 = 120.0;
const PACE: f32 = 1.15;
/// How many of them are about at once.
const ABOUT: usize = 6;
const WEEK: f32 = 24.0 * 7.0;
/// The colours the residents can have the hall painted in.
pub const PAINTS: [([&str; 2], [u8; 4]); 3] = [(["Krem", "Cream"], [236, 226, 200, 24]), (["Su yeşili", "Pale green"], [196, 216, 202, 24]), (["Gök mavisi", "Sky blue"], [196, 210, 226, 24])];

struct Known {
    no: u32,
    name: &'static str,
    /// First name, trade, temper, a woman, grey-haired, a child.
    people: &'static [(&'static str, &'static str, Temper, [bool; 3])],
}
/// Selim's own neighbours, by the number on their door.
const NEIGHBOURS: [Known; 8] = [
    Known { no: 2, name: "Aksoy", people: &[("Nurten", "retired", Temper::Reserved, [true, true, false])] },
    Known { no: 3, name: "Er", people: &[("Tolga", "student", Temper::Friendly, [false, false, false])] },
    Known { no: 5, name: "Kurt", people: &[("Sibel", "nurse", Temper::Hasty, [true, false, false])] },
    Known { no: 6, name: "Demir", people: &[("Hatice", "retired", Temper::Friendly, [true, true, false]), ("Cemil", "retired", Temper::Plain, [false, true, false])] },
    Known { no: 7, name: "Yıldız", people: &[("Orhan", "driver", Temper::Plain, [false, false, false])] },
    Known {
        no: 8,
        name: "Tekin",
        people: &[("Esra", "tailor", Temper::Friendly, [true, false, false]), ("Levent", "clerk", Temper::Reserved, [false, false, false]), ("Ada", "pupil", Temper::Plain, [true, false, true])],
    },
    Known { no: 9, name: "Soylu", people: &[("Meral", "teacher", Temper::Plain, [true, false, false]), ("Bülent", "cook", Temper::Friendly, [false, false, false])] },
    Known { no: 10, name: "Uslu", people: &[("Kadir", "sailor", Temper::Friendly, [false, false, false])] },
];
const FAMILIES: [&str; 24] = [
    "Aydın", "Koç", "Çelik", "Şahin", "Özkan", "Arslan", "Polat", "Güneş", "Korkmaz", "Taş", "Bulut", "Avcı", "Erdem", "Sezer", "Ünal", "Bozkurt", "Yavuz", "Tuna", "Kaplan", "Duman", "Işık",
    "Keskin", "Turan", "Balcı",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Key,
    Parcel,
    Boxes,
    Ashure,
    Noise,
}
impl Ask {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Parcel => "parcel",
            Self::Boxes => "boxes",
            Self::Ashure => "ashure",
            Self::Noise => "noise",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Dweller {
    pub soul: u32,
    trade: &'static str,
    child: bool,
}
#[derive(Clone, Debug)]
pub struct Household {
    pub floor: u32,
    pub unit: usize,
    pub no: u32,
    pub id: u32,
    pub name: String,
    pub people: Vec<Dweller>,
}
/// Somebody on the way between a flat and the street.
struct Move {
    who: u32,
    path: Vec<V3>,
    s: f32,
    /// Floor and number of the door it goes through.
    gate: (u32, usize),
    /// Where along the way the cabin is entered and left, and the floors it goes between.
    ride: Option<(f32, f32, u32, u32)>,
    waited: f32,
    /// How long Selim has stood in the way.
    held: f32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Favour {
    ask: Ask,
    no: u32,
    soul: u32,
    /// When there is something to do, in hours since the first day.
    from: f32,
    left: u32,
    held: bool,
    watered: bool,
}
/// A flat Selim rents, or has bought.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lease {
    pub block: u32,
    pub floor: u32,
    pub unit: usize,
    /// When the next rent falls due; none for a flat of his own.
    pub due: Option<f32>,
    pub rent: i64,
}
#[derive(Default)]
pub struct Block {
    pub id: u32,
    pub homes: Vec<Household>,
    natures: BTreeMap<u32, Nature>,
    moves: Vec<Move>,
    /// Comings and goings already seen to, by person and hour.
    seen: BTreeSet<(u32, i32)>,
    /// The bell he rang: which door, how long ago, and who answers.
    rang: Option<(usize, f32, Option<u32>)>,
    /// The one in the doorway, and the door.
    host: Option<(u32, usize)>,
    /// The flat he was asked into.
    guest: Option<u32>,
    caller: Option<(u32, Ask, f32)>,
    favour: Option<Favour>,
    pub leases: BTreeMap<u32, Lease>,
    /// Day by day: the last tea of every flat, the last visit, the last quarrel, the last favour.
    tea: BTreeMap<u32, u32>,
    called: [u32; 3],
    loud: f32,
    pub paint: Option<usize>,
    vote: Option<usize>,
    check: f32,
    steps: f32,
    /// Those who stand about in the entrance for the meeting.
    gathered: Vec<u32>,
}
impl Block {
    pub fn nature(&self, soul: u32) -> Option<Nature> {
        self.natures.get(&soul).copied()
    }
    fn of(&self, soul: u32) -> Option<&Household> {
        self.homes.iter().find(|h| h.people.iter().any(|p| p.soul == soul))
    }
    pub fn carrying(&self) -> bool {
        self.favour.is_some_and(|f| f.held)
    }
    pub fn owned_in(&self, block: u32) -> bool {
        self.leases.values().any(|l| l.block == block)
    }
}

/// When somebody is out on a day, as pairs of hours; the second may lie past midnight.
pub fn outings(soul: u32, trade: &str, day: u32) -> [(f32, f32); 2] {
    let j = |k: u32| (unit(hash(soul ^ day.wrapping_mul(97) ^ k)) - 0.5) * 0.7;
    let none = (99.0, 99.0);
    let free = day % 7 >= 5;
    let of = |a: f32, b: f32| (a + j(1), b + j(2));
    match trade {
        "retired" => [of(10.0, 11.6), if j(5) > 0.0 { (16.2 + j(3), 17.6 + j(4)) } else { none }],
        "nurse" if day.wrapping_add(soul).is_multiple_of(3) => [of(19.6, 32.0), none],
        "nurse" if day.wrapping_add(soul) % 3 == 1 => [of(16.0, 18.0), none],
        "sailor" if (day + soul % 5) % 5 < 2 => [of(5.6, 29.0), none],
        "cook" => [of(11.0, 22.6), none],
        "nightguard" => [of(20.5, 30.5), none],
        "baker" => [of(3.6, 12.6), none],
        "driver" if day % 7 != 6 => [of(6.4, 19.2), none],
        _ if free => [of(11.4, 14.8), if j(6) > 0.1 { (18.8 + j(3), 21.8 + j(4)) } else { none }],
        "pupil" => [(7.7, 15.2), none],
        "student" => [of(9.4, 16.0), (18.4 + j(3), 22.2 + j(4))],
        "teacher" => [of(7.6, 16.2), none],
        _ => [of(8.1, 18.3), none],
    }
}
/// Whether somebody is home at an hour of a day, past midnight counting for the day before.
pub fn home_at(soul: u32, trade: &str, day: u32, hour: f32) -> bool {
    let out = |d: u32, h: f32| outings(soul, trade, d).iter().any(|(a, b)| (*a..*b).contains(&h));
    !out(day, hour) && !(day > 0 && out(day - 1, hour + 24.0))
}
/// One flat in seven is to let.
fn empty(id: u32) -> bool {
    hash(id ^ 3).is_multiple_of(7)
}
/// Who lives in every flat of a block; `made` finds a person of the given looks.
fn settle(b: &Building, whole: Option<u32>, own: bool, made: &dyn Fn(u32, bool, bool) -> u32) -> (Vec<Household>, BTreeMap<u32, Nature>) {
    let (mut out, mut natures) = (Vec::new(), BTreeMap::new());
    for floor in (1..b.floors).filter(|f| whole != Some(*f)) {
        for (k, u) in units(b, floor, whole).iter().enumerate() {
            let id = flats::id(b, u.no);
            let h = |n: u32| hash(id ^ n);
            let mut home = Household { floor, unit: k, no: u.no, id, name: String::new(), people: Vec::new() };
            if own {
                if let Some(n) = NEIGHBOURS.iter().find(|n| n.no == u.no) {
                    home.name = n.name.into();
                    for (i, (name, trade, temper, [female, grey, child])) in n.people.iter().enumerate() {
                        let soul = if *child { h(90) | 1 } else { made(h(i as u32 + 1), *female, *grey) };
                        natures.insert(soul, Nature { name, temper: *temper, trade, club: (h(7) % 2 == 0).then_some(h(8) as usize % 2) });
                        home.people.push(Dweller { soul, trade, child: *child });
                    }
                }
            } else if !empty(id) {
                home.name = FAMILIES.at(h(4) as usize % FAMILIES.len()).into();
                let two = u.bays > 1 && h(5) % 3 > 0;
                let first = h(6) % 2 == 0;
                for i in 0..if two { 2 } else { 1 } {
                    let trade = ["clerk", "retired", "cook", "nurse", "tailor", "driver", "student", "electrician"].at(h(20 + i) as usize % 8);
                    home.people.push(Dweller { soul: made(h(i + 1), first ^ (i == 1), trade == "retired"), trade, child: false });
                }
            }
            out.push(home);
        }
    }
    (out, natures)
}
/// The way from a door on a floor down to the street, in the frame of the building with heights from the ground.
fn way_down(b: &Building, floor: u32, door: f32, lift: Option<V3>) -> (Vec<V3>, Option<(f32, f32)>) {
    let s = Span::of(b, 1);
    let w = Well::of(b, s);
    let level = |f: u32| floor_y(b, f) - b.y;
    let (y, lane) = (level(floor), w.z1 - 0.48);
    let (near, far) = ((w.zm + w.z1) * 0.5, (w.z0 + w.zm) * 0.5);
    let mut p = vec![v3(door, y, w.z1 + 0.95), v3(door, y, lane)];
    let mut ride = None;
    if let Some(c) = lift {
        let front = c.z + 1.05;
        p.extend([v3(c.x, y, front), v3(c.x, y, c.z)]);
        let at = length(&p);
        p.extend([v3(c.x, 0.0, c.z), v3(c.x, 0.0, front)]);
        ride = Some((at, at + y));
    } else {
        let (foot, land) = (w.foot, w.land());
        for f in (0..floor).rev() {
            let (top, low) = (level(f + 1), level(f));
            let mid = (top + low) * 0.5;
            p.extend([
                v3(foot + 0.35, top, far),
                v3(foot, top, far),
                v3(land, mid, far),
                v3(land - 0.4, mid, far),
                v3(land - 0.4, mid, near),
                v3(land, mid, near),
                v3(foot, low, near),
                v3(foot + 0.35, low, near),
            ]);
        }
    }
    let front = -0.2;
    p.extend([v3(b.door(), 0.0, w.z1 + 0.5), v3(b.door(), 0.0, front - 0.3)]);
    (p, ride)
}
fn length(p: &[V3]) -> f32 {
    p.windows(2).map(|w| (w.at(1) - w.at(0)).len()).sum()
}
/// The place so far along a way, and where it leads from there.
fn along(p: &[V3], s: f32) -> (V3, V3) {
    let mut s = s.max(0.0);
    for w in p.windows(2) {
        let (a, b) = (w.at(0), w.at(1));
        let l = (b - a).len();
        if s <= l && l > 1e-4 {
            return (a.lerp(b, s / l), (b - a) * (1.0 / l));
        }
        s -= l;
    }
    (p.last().copied().unwrap_or_default(), V3::default())
}

impl Game {
    /// Whether there is a home to be had: a house, or a flat nobody lives in.
    pub fn vacancy(&self, b: &Building) -> bool {
        let own = self.homes.first() == Some(&b.id);
        !flats::block(b) || !own && (1..b.floors).flat_map(|f| units(b, f, None)).any(|u| empty(flats::id(b, u.no)) && !self.homes.contains(&flats::id(b, u.no)))
    }
    /// The floor of a block that is one home of Selim's.
    pub fn whole_floor(&self, b: &Building) -> Option<u32> {
        (flats::block(b) && self.homes.contains(&b.id)).then_some(1)
    }
    fn made(&self, base: u32, female: bool, grey: bool) -> u32 {
        let one = |k: u32| hash(base ^ k.wrapping_mul(0x9e37_79b9)) | 1;
        let looks = |s: u32| self.looks(&Person::new(0, Dress::Civil, s, V3::default(), self.bodies.len()));
        (0..400).map(one).find(|s| looks(*s) == (female, grey)).or_else(|| (0..40).map(one).find(|s| looks(*s).0 == female)).unwrap_or(base | 1)
    }
    /// Learns who lives in the block he steps into.
    pub fn know_block(&mut self, b: &Building) {
        if self.block.id == b.id {
            return;
        }
        let own = self.homes.first() == Some(&b.id);
        let (homes, natures) = if flats::block(b) { settle(b, self.whole_floor(b), own, &|s, f, g| self.made(s, f, g)) } else { Default::default() };
        let k = &mut self.block;
        (k.id, k.homes, k.natures) = (b.id, homes, natures);
        k.moves.clear();
        k.seen.clear();
        (k.host, k.guest, k.caller, k.rang) = (None, None, None, None);
    }
    fn dweller_home(&self, d: &Dweller) -> bool {
        // Whoever left a key with Selim is on a journey.
        let away = self.block.favour.is_some_and(|f| f.ask == Ask::Key && f.soul == d.soul && self.hours() < f.from);
        !away && home_at(d.soul, d.trade, self.day, self.hour)
    }
    /// Another floor or another flat, around him and whoever is on the stairs.
    fn refit(&mut self, b: &Building, floor: u32, unit: Option<usize>) {
        let lift = self.room.as_mut().and_then(|r| r.way.as_mut()?.lift.take());
        let mut r = self.furnish(b, floor, unit);
        if let Some(w) = &mut r.way {
            w.lift = lift;
        }
        self.room = Some(r);
        self.fill_desks();
    }
    /// Those who stay on their way when the rooms around them change.
    pub fn stays(&self, p: &Person) -> bool {
        p.tenant && (self.block.moves.iter().any(|m| m.who == p.id) || self.block.host.is_some_and(|h| h.0 == p.id) || self.block.caller.is_some_and(|c| c.0 == p.id))
    }
    /// Somebody of a household is up and home.
    fn answers(&self, h: &Household) -> Option<u32> {
        let up = (7.5..22.8).contains(&self.hour);
        let busy = |s: u32| self.people.iter().any(|p| p.soul == s);
        h.people.iter().filter(|d| up && !d.child && self.dweller_home(d) && !busy(d.soul)).map(|d| d.soul).next()
    }
    fn household(&self, floor: u32, unit: usize) -> Option<&Household> {
        self.block.homes.iter().find(|h| h.floor == floor && h.unit == unit)
    }
    fn own_block(&self) -> bool {
        self.homes.first() == Some(&self.block.id)
    }
    /// How a floor of the block is to be fitted out for him.
    pub fn setup(&self, b: &Building, floor: u32, unit: Option<usize>) -> flats::Setup {
        let whole = self.whole_floor(b);
        let own = self.homes.first() == Some(&b.id);
        let set = flats::Setup { den: own, whole, unit: None, paint: self.block.paint.filter(|_| own).map(|k| PAINTS.at(k).1), taste: 0 };
        if !set.shared(b, floor) {
            return flats::Setup { unit: (floor > 0).then_some(0), den: own && Some(floor) == whole.or(Some(floor)), ..set };
        }
        // His own door is open to him whenever he is on the floor.
        let unit = unit.or_else(|| self.block.homes.iter().find(|h| h.floor == floor && self.homes.contains(&h.id)).map(|h| h.unit));
        let id = unit.and_then(|k| self.household(floor, k)).map_or(0, |h| h.id);
        flats::Setup { unit, taste: hash(id), den: false, ..set }
    }
    /// Which home a freshly fitted floor belongs to.
    pub fn home_id(&self, r: &Interior) -> u32 {
        if !flats::block(&r.building) || self.whole_floor(&r.building) == Some(r.floor) {
            return r.building.id;
        }
        r.unit.and_then(|k| self.household(r.floor, k)).map_or(0, |h| h.id)
    }
    /// What the bell of a door says.
    pub fn doorbell_label(&self, i: usize) -> Option<String> {
        let (r, k) = self.bell(i)?;
        let h = self.household(r.floor, k)?;
        if self.homes.contains(&h.id) || self.block.guest == Some(h.id) {
            return None;
        }
        if h.people.is_empty() {
            return Some(format!("{} {}: {}", tr("Daire", "Flat"), h.no, tr("boş, ilana bak", "vacant, see the notice")));
        }
        if self.own_block()
            && let Some(f) = self.block.favour.filter(|f| f.no == h.no)
        {
            match f.ask {
                Ask::Boxes if f.held => return Some(tr("Koliyi kapıya bırak", "Leave the box at the door").into()),
                Ask::Key if self.hours() < f.from => return Some(format!("{} {}", h.name, tr("dairesine anahtarla gir", "flat: use the key"))),
                _ => {}
            }
        }
        Some(format!("{}: {} {}", tr("Zili çal", "Ring the bell"), h.no, h.name))
    }
    fn bell(&self, i: usize) -> Option<(&Interior, usize)> {
        let r = self.room.as_ref()?;
        let bells = r.fixtures.iter().take(i + 1).filter(|f| f.kind == Fit::Doorbell).count();
        Some((r, bells.checked_sub(1)?))
    }
    pub fn ring_bell(&mut self, i: usize) {
        let Some((r, k)) = self.bell(i) else { return };
        let (floor, at) = (r.floor, r.fixtures.get(i).map_or(self.me.pos, |f| r.frame.point(f.pos)));
        let Some(h) = self.household(floor, k).cloned() else { return };
        if self.homes.contains(&h.id) || self.block.rang.is_some() || self.block.host.is_some() {
            return;
        }
        if h.people.is_empty() {
            return self.open_lease(&h);
        }
        if self.own_block()
            && let Some(mut f) = self.block.favour.filter(|f| f.no == h.no)
        {
            if f.ask == Ask::Boxes && f.held {
                (f.held, f.left) = (false, f.left - 1);
                self.block.favour = Some(f);
                audio::play(Snd::StepWood, at - UP, 0.9);
                self.learn(crate::skill::Skill::Power, 8.0);
                if f.left > 0 {
                    return self.note(format!("{} {}", tr("Kalan koli:", "Boxes left:"), f.left));
                }
            }
            if f.ask == Ask::Key && self.hours() < f.from {
                audio::play(Snd::Door, at, 0.7);
                return self.open_unit(k, h.id);
            }
        }
        audio::play(Snd::Bell, at + heading(self.me.yaw) * 1.2, 0.8);
        self.block.rang = Some((k, 0.0, self.answers(&h)));
    }
    /// All the bells at the street door: who lives where, and who is in.
    pub fn open_names(&mut self) {
        let items = self
            .block
            .homes
            .iter()
            .map(|h| {
                let name = |none: &str| if h.people.is_empty() { none.to_owned() } else { h.name.clone() };
                Item { name: [format!("{}  {}", h.no, name("Boş daire")), format!("{}  {}", h.no, name("Vacant"))], price: 0, act: Buy::Buzz(h.no) }
            })
            .collect::<Vec<_>>();
        if !items.is_empty() {
            self.shop = Some(Shop { usage: crate::city::Use::Home, title: Some(tr("Ziller ve posta kutuları", "Bells and letter boxes")), cursor: 0, items });
            audio::ui(Snd::Click);
        }
    }
    pub fn buzz(&mut self, no: u32) {
        self.shop = None;
        let Some(h) = self.block.homes.iter().find(|h| h.no == no).cloned() else { return };
        audio::play(Snd::Bell, self.me.pos + UP * 2.0, 0.35);
        let floor = h.floor;
        if h.people.is_empty() {
            return self.note(format!("{} {floor}. {}", tr("Boş daire:", "Vacant:"), tr("katta. Kapısında ilan var.", "floor. There is a notice on its door.")));
        }
        if self.answers(&h).is_some() {
            self.speak_line(h.name.clone(), [format!("Buyur, {floor}. kattayım, kapı {no}."), format!("Yes? I'm on floor {floor}, door {no}.")]);
        } else {
            self.note(format!("{}: {}", h.name, tr("yanıt yok", "no answer")));
        }
    }
    fn open_lease(&mut self, h: &Household) {
        let bays = self.room.as_ref().and_then(|r| r.units.get(h.unit)).map_or(2, |u| u.bays);
        let (price, rent) = (4200 + i64::from(bays) * 3100, 90 + i64::from(bays) * 70);
        let kind = [["Stüdyo", "Studio"], ["1+1 daire", "One-bedroom flat"], ["2+1 daire", "Two-bedroom flat"], ["3+1 daire", "Three-bedroom flat"]].at(bays.clamp(1, 4) as usize - 1);
        let items = vec![
            Item { name: ["Kirala, haftalık".into(), "Rent, by the week".into()], price: rent, act: Buy::Lease(h.no, false) },
            Item { name: ["Satın al".into(), "Buy".into()], price, act: Buy::Lease(h.no, true) },
        ];
        self.shop = Some(Shop { usage: crate::city::Use::Home, title: Some(tr(kind[0], kind[1])), cursor: 0, items });
        audio::ui(Snd::Click);
    }
    /// Signs for a vacant flat; the price has been paid.
    pub fn sign_lease(&mut self, no: u32, buy: bool, price: i64) {
        self.shop = None;
        let Some(h) = self.block.homes.iter().find(|h| h.no == no).cloned() else { return };
        let due = (!buy).then(|| self.hours() + WEEK);
        self.block.leases.insert(h.id, Lease { block: self.block.id, floor: h.floor, unit: h.unit, due, rent: price });
        self.homes.push(h.id);
        self.note(if buy {
            tr("Daire artık senin.", "The flat is yours.")
        } else {
            tr("Anahtar sende. Kira haftada bir hesabından alınır.", "You have the key. Rent is taken from your account every week.")
        });
        self.open_unit(h.unit, h.id);
    }
    fn run_leases(&mut self) {
        let now = self.hours();
        let due: Vec<u32> = self.block.leases.iter().filter(|(_, l)| l.due.is_some_and(|d| d < now)).map(|l| *l.0).collect();
        for id in due {
            let Some(l) = self.block.leases.get_mut(&id) else { continue };
            if self.me.money >= l.rent {
                self.me.money -= l.rent;
                l.due = l.due.map(|d| d + WEEK);
                let rent = l.rent;
                self.note(format!("{} ₺{rent}", tr("Kira ödendi:", "Rent paid:")));
            } else if self.room.as_ref().is_none_or(|r| r.home != id) {
                self.block.leases.remove(&id);
                self.homes.retain(|h| *h != id);
                self.note(tr("Kira ödenemedi, kiralık daire bırakıldı.", "The rent could not be paid, so the rented flat was given up."));
            }
        }
    }
    /// Fits out a flat on this floor and unlocks its door; he stays where he stands.
    fn open_unit(&mut self, unit: usize, id: u32) {
        self.block.guest = Some(id);
        let Some((b, floor)) = self.room.as_ref().map(|r| (r.building, r.floor)) else { return };
        self.refit(&b, floor, Some(unit));
        // Whoever is home is in there with him.
        let Some(h) = self.block.homes.iter().find(|h| h.id == id).cloned() else { return };
        let host = self.block.host.take();
        self.people.retain(|p| host.is_none_or(|q| p.id != q.0));
        let lit = !(7.5..17.2).contains(&self.hour) && h.people.iter().any(|d| self.dweller_home(d));
        let Some(r) = &mut self.room else { return };
        for f in r.fixtures.iter_mut().skip(r.common).filter(|f| lit && f.kind == Fit::Light) {
            f.on = true;
        }
        let at = |k: Fit, off: f32| {
            let f = r.fixtures.iter().skip(r.common).find(|f| f.kind == k)?;
            let out = r.frame.dir(f.out());
            Some((r.slide(r.frame.point(f.pos.xz().at(0.0)) + out * off, 0.25), yaw_of(-out)))
        };
        let spots = [at(Fit::Seat, 0.75), at(Fit::Stove, 0.65), at(Fit::Tv, 1.3)];
        let place = |i: usize| spots.iter().flatten().nth(i).copied();
        let home: Vec<Dweller> = h.people.iter().filter(|d| self.dweller_home(d) && !self.people.iter().any(|p| p.soul == d.soul)).copied().collect();
        let new: Vec<(Dweller, (V3, f32))> = home.iter().enumerate().filter_map(|(i, d)| Some((*d, place(i)?))).collect();
        for (d, (p, yaw)) in new {
            self.put_tenant(&d, p, yaw);
        }
    }
    fn put_tenant(&mut self, d: &Dweller, at: V3, yaw: f32) -> u32 {
        let id = self.next_id();
        let mut p = Person::new(id, if d.child { Dress::Pupil } else { Dress::Civil }, d.soul, at, self.bodies.len());
        (p.mind, p.inside, p.tenant, p.soul, p.yaw, p.ground) = (Mind::Stand, true, true, if d.child { 0 } else { d.soul }, yaw, at.y);
        self.people.push(p);
        id
    }
    /// Everything the neighbours do while he is in their house.
    pub fn run_block(&mut self, dt: f32) {
        self.block.check -= dt;
        let tick = self.block.check <= 0.0;
        if tick {
            self.block.check = 0.5;
            self.run_leases();
            self.run_favour();
        }
        let Some(b) = self.room.as_ref().map(|r| r.building).filter(flats::block) else {
            // From the street, too, the windows of the family house show who is in.
            let home = self.homes.first().copied().unwrap_or(0);
            if tick
                && self.block.id != home
                && (self.home_door() - self.me.pos.xz()).len() < 200.0
                && let Some(b) = self.search(&|b| b.id == home, self.home_door()).filter(flats::block)
            {
                self.know_block(&b);
            }
            self.block.moves.clear();
            self.block.gathered.clear();
            (self.block.host, self.block.rang, self.block.caller, self.block.guest) = (None, None, None, None);
            return;
        };
        self.know_block(&b);
        if tick {
            self.comings(&b);
            self.callers();
            self.hold_meeting();
        }
        self.run_moves(dt);
        self.run_rang(dt);
        self.run_caller(dt);
        self.overhead(dt);
        // Once he is well away from a door that is not his, it is locked again.
        if let Some(r) = &self.room
            && let Some(u) = r.unit.filter(|_| self.whole_floor(&b) != Some(r.floor)).and_then(|k| r.units.get(k))
            && !self.homes.contains(&r.home)
        {
            let (l, w) = (r.frame.inv_point(self.me.pos), r.way.as_ref().map_or(0.0, |w| w.well.z1));
            let out = l.z < w - 0.1 && (l.x - u.door).abs() > 1.7;
            let floor = r.floor;
            if out && !self.mate_at().is_some_and(|p| r.inside_unit(p).is_some()) {
                self.block.guest = None;
                let going: Vec<u32> = self.people.iter().filter(|p| p.tenant && !self.stays(p) && !self.block.gathered.contains(&p.id)).map(|p| p.id).collect();
                self.people.retain(|p| !going.contains(&p.id));
                self.refit(&b, floor, None);
            }
        }
        let (me, gates) = (self.me.pos, self.gates());
        let folks = &self.people;
        if let Some(r) = &mut self.room {
            let (floor, frame) = (r.floor, r.frame);
            for (k, d) in r.doors.iter_mut().enumerate().filter(|d| d.1.shut) {
                let c = frame.point(d.mid());
                d.ajar = gates.iter().any(|(id, g)| *g == (floor, k) && folks.iter().any(|p| p.id == *id && (p.pos - c).len() < 1.15));
            }
        }
        for p in self.people.iter_mut().filter(|p| p.tenant && p.heed > 0.0) {
            p.heed -= dt;
            let to = (me - p.pos).xz();
            p.yaw = wrap_angle(p.yaw + wrap_angle(yaw_of(to.at(0.0)) - p.yaw) * (1.0 - (-6.0 * dt).exp()));
        }
    }
    /// Who may open which door from within.
    fn gates(&self) -> Vec<(u32, (u32, usize))> {
        let floor = self.room.as_ref().map_or(0, |r| r.floor);
        self.block.moves.iter().map(|m| (m.who, m.gate)).chain(self.block.host.map(|h| (h.0, (floor, h.1)))).collect()
    }
    /// Sends those on their way whose hour has come.
    fn comings(&mut self, b: &Building) {
        let now = self.hours();
        let floor = self.room.as_ref().map_or(0, |r| r.floor);
        let mut todo = Vec::new();
        for h in &self.block.homes {
            let Some(door) = units(b, h.floor, self.whole_floor(b)).get(h.unit).map(|u| u.door) else { continue };
            let long = length(&way_down(b, h.floor, door, None).0);
            for d in h.people.iter().filter(|d| !d.child) {
                for day in [self.day.saturating_sub(1), self.day] {
                    for (out, back) in outings(d.soul, d.trade, day) {
                        let (l, r) = (day as f32 * 24.0 + out, day as f32 * 24.0 + back);
                        let took = long / PACE / HOUR;
                        for (from, home) in [(l, false), (r - took, true)] {
                            let mark = (d.soul, (from * 4.0) as i32);
                            if (from..from + took).contains(&now) && !self.block.seen.contains(&mark) {
                                todo.push((*d, h.floor, h.unit, door, (now - from) * HOUR * PACE, home, mark));
                            }
                        }
                    }
                }
            }
        }
        for (d, up, unit, door, gone, home, mark) in todo {
            let known = self.people.iter().any(|p| p.soul == d.soul);
            if known || self.block.moves.len() >= ABOUT || self.block.rang.is_some_and(|r| r.2 == Some(d.soul)) || up == floor && self.room.as_ref().is_some_and(|r| r.unit == Some(unit)) {
                continue;
            }
            self.block.seen.insert(mark);
            let lift = self.room.as_ref().and_then(|r| r.way.as_ref()?.lift.as_ref()).map(|l| l.middle()).filter(|_| up > 1 && gone < 4.0 && d.soul % 5 < 3);
            let (mut path, ride) = way_down(b, up, door, lift);
            let long = length(&path);
            let mut ride = ride.map(|r| (r.0, r.1, up, 0));
            if home {
                path.reverse();
                ride = ride.map(|r| (long - r.1, long - r.0, 0, up));
            }
            let f = b.frame();
            let path: Vec<V3> = path.into_iter().map(|p| f.point(p) + UP * 0.02).collect();
            let who = self.put_tenant(&d, along(&path, gone).0, 0.0);
            self.block.moves.push(Move { who, path, s: gone, gate: (up, unit), ride, waited: 0.0, held: 0.0 });
        }
    }
    fn run_moves(&mut self, dt: f32) {
        let me = self.me.pos;
        let mut moves = std::mem::take(&mut self.block.moves);
        moves.retain_mut(|m| {
            let end = length(&m.path);
            let Some(p) = self.people.iter_mut().find(|p| p.id == m.who) else { return false };
            let (at, dir) = along(&m.path, m.s);
            let mut go = PACE;
            let mut at = at;
            // Politely waits while spoken to, or with Selim in the way.
            let to = me - at;
            m.held = if to.len() < 0.85 && to.dot(dir) > 0.2 { m.held + dt } else { 0.0 };
            if p.heed > 0.0 || m.held > 0.0 && m.held < 1.8 {
                go = 0.0;
            } else if m.held > 0.0 {
                go = PACE * 0.6;
            }
            let lift = self.room.as_mut().and_then(|r| r.way.as_mut()?.lift.as_mut());
            if let (Some((a, z, from, to)), Some(l)) = (m.ride, lift) {
                let (front, inside) = (a - 1.05, m.s > a - 0.1 && m.s < z + 0.1);
                if m.s > front - 0.05 && m.s < front + 0.15 && !l.open_at(from) {
                    go = 0.0;
                    l.send(from);
                    m.waited += dt;
                    if m.waited > 40.0 {
                        // Nobody waits for ever: the last stretch is made out of sight.
                        return false;
                    }
                } else if inside {
                    go = 0.0;
                    at.y = l.height(m.path.first().map_or(0.0, |p| p.y), from);
                    if l.open_at(to) {
                        m.s = z + 0.12;
                    } else {
                        m.s = a.midpoint(z);
                        l.send(to);
                    }
                }
            }
            m.s += go * dt;
            p.pos = at;
            p.ground = at.y;
            if go > 0.0 && dir.xz().len() > 0.3 {
                p.yaw = wrap_angle(p.yaw + wrap_angle(yaw_of(dir) - p.yaw) * (1.0 - (-8.0 * dt).exp()));
            }
            p.vel = if go > 0.0 { dir * go } else { V3::default() };
            p.anim.step(v2(0.0, go), dt);
            m.s < end
        });
        let gone: Vec<u32> = self.people.iter().filter(|p| p.tenant && p.vel.len() > 0.0 && !moves.iter().any(|m| m.who == p.id)).map(|p| p.id).collect();
        self.people.retain(|p| !gone.contains(&p.id));
        self.block.moves = moves;
    }
    /// Steps behind the door, then somebody in it, or nobody.
    fn run_rang(&mut self, dt: f32) {
        if let Some((unit, t, who)) = &mut self.block.rang {
            *t += dt;
            let (unit, t, who) = (*unit, *t, *who);
            let near = self
                .room
                .as_ref()
                .and_then(|r| Some((r, r.doors.get(unit)?)))
                .filter(|(r, d)| d.shut && (r.frame.point(d.mid()) - self.me.pos).len() < 3.0)
                .map(|(r, d)| (r.frame.point(d.mid() + v3(0.0, 0.0, 0.62)), yaw_of(-r.frame.z)));
            let Some((at, yaw)) = near else {
                self.block.rang = None;
                return;
            };
            match who {
                Some(soul) if t > 1.7 => {
                    self.block.rang = None;
                    let Some(d) = self.block.of(soul).and_then(|h| h.people.iter().find(|d| d.soul == soul)).copied() else { return };
                    let id = self.put_tenant(&d, at, yaw);
                    self.block.host = Some((id, unit));
                    audio::play(Snd::Door, at, 0.6);
                    self.introduce(soul);
                    self.greet(id);
                }
                None if t > 4.0 => {
                    self.block.rang = None;
                    self.note(tr("Kapı açılmadı, evde yoklar.", "No answer. Nobody seems to be home."));
                }
                _ => {}
            }
        }
        // The door closes once there is nothing more to say.
        if let Some((id, unit)) = self.block.host
            && self.folk.partner() != Some(id)
            && self.line.is_none()
        {
            let asked = self.room.as_ref().and_then(|r| self.household(r.floor, unit)).map(|h| h.id).filter(|h| self.block.guest == Some(*h));
            if let Some(home) = asked {
                return self.open_unit(unit, home);
            }
            self.block.host = None;
            self.people.retain(|p| p.id != id);
            audio::play(Snd::Door, self.me.pos, 0.4);
        }
    }
    /// A hand at Selim's own door: aşure, a word about the music.
    fn callers(&mut self) {
        let r = self.room.as_ref().filter(|r| self.own_block() && self.whole_floor(&r.building) == Some(r.floor) && r.frame.inv_point(self.me.pos).z > r.way.as_ref().map_or(0.0, |w| w.well.z1));
        let Some(r) = r.filter(|_| self.block.caller.is_none() && !self.sleep.on && self.film.is_none() && self.script.is_none() && self.wanted == 0) else {
            self.block.loud = 0.0;
            return;
        };
        let playing = r.fixtures.iter().any(|f| f.kind == Fit::Radio && f.on);
        let night = !(7.0..23.0).contains(&self.hour);
        self.block.loud = if playing && night { self.block.loud + 0.5 } else { 0.0 };
        let from =
            |no: u32| self.block.homes.iter().find(|h| h.no == no).and_then(|h| h.people.iter().find(|d| self.dweller_home(d) && !d.child && !self.people.iter().any(|p| p.soul == d.soul))).copied();
        let loud = (self.block.loud > 45.0 && self.block.called.at(1) != self.day).then(|| from(5).or_else(|| from(3)).or_else(|| from(2))).flatten();
        let sweet = (self.day % 9 == 3 && self.block.called.at(0) != self.day && (17.5..20.5).contains(&self.hour)).then(|| from(6)).flatten();
        let Some((d, ask)) = loud.map(|d| (d, Ask::Noise)).or_else(|| sweet.map(|d| (d, Ask::Ashure))) else { return };
        let w = r.way.as_ref().map(|w| w.well);
        let Some(at) = w.map(|w| r.frame.point(v3(w.gap, 0.0, w.z1 - 0.75))) else { return };
        let yaw = yaw_of(r.frame.z);
        put(&mut self.block.called, usize::from(ask == Ask::Noise), self.day);
        let id = self.put_tenant(&d, at, yaw);
        self.introduce(d.soul);
        self.block.caller = Some((id, ask, 0.0));
        audio::play(Snd::Bell, at + UP * 1.9, 0.9);
        let who = self.block.nature(d.soul).map_or("", |n| n.name);
        self.note(format!("{}: {who}", tr("Dürbünden bakınca", "Through the peephole")));
    }
    fn run_caller(&mut self, dt: f32) {
        let Some((id, _, t)) = &mut self.block.caller else { return };
        *t += dt;
        let (id, t) = (*id, *t);
        let talking = self.folk.partner() == Some(id);
        if t > 14.0 && t - dt <= 14.0 && !talking {
            audio::play(Snd::Bell, self.me.pos + UP * 1.9, 0.7);
        }
        if t > 60.0 && !talking && self.line.is_none() {
            self.block.caller = None;
            self.people.retain(|p| p.id != id);
        }
    }
    /// What somebody at the door came for.
    pub fn errand_of(&self, id: u32) -> Option<Ask> {
        self.block.caller.filter(|c| c.0 == id && c.2 < 900.0).map(|c| c.1)
    }
    /// Life above: a few steps now and then while the people upstairs are home.
    fn overhead(&mut self, dt: f32) {
        self.block.steps -= dt;
        let Some(r) = self.room.as_ref().filter(|r| self.block.steps <= 0.0 && self.homes.contains(&r.home)) else { return };
        let up = self.block.homes.iter().any(|h| h.floor == r.floor + 1 && h.people.iter().any(|d| self.dweller_home(d)));
        let awake = (7.0..23.6).contains(&self.hour);
        let at = self.me.pos + v3(self.rng.range(-2.0, 2.0), 2.9, self.rng.range(-2.0, 2.0));
        let run = self.block.steps > -0.6;
        self.block.steps = if run && self.rng.chance(0.8) { 0.52 } else { self.rng.range(9.0, 40.0) };
        if up && awake {
            audio::vary(Snd::StepWood, at, 0.16, 0.55);
        }
    }
    /// A set behind the wall, when his own rooms are quiet.
    pub fn through_wall(&self) -> Option<(V3, usize)> {
        let r = self.room.as_ref().filter(|r| self.homes.contains(&r.home) && (18.5..23.0).contains(&self.hour))?;
        let h = self.block.homes.iter().find(|h| h.floor == r.floor + 1 && h.people.iter().any(|d| self.dweller_home(d)))?;
        Some((r.frame.point(v3((r.lo.x + r.size.x) * 0.5, r.size.y + 1.2, r.lo.y - 3.0)), h.id as usize % 3))
    }
    fn introduce(&mut self, soul: u32) {
        if self.block.nature(soul).is_some() {
            self.folk.meet(soul);
        }
    }

    /// What is being done for somebody at the moment.
    pub fn favour_tag(&self) -> Option<&'static str> {
        self.block.favour.map(|f| f.ask.tag())
    }
    /// Subjects a neighbour brings to a talk.
    pub fn neighbourly(&self, soul: u32) -> Vec<crate::folk::Topic> {
        use crate::folk::Topic;
        let Some(h) = self.block.of(soul) else { return Vec::new() };
        let mut out = Vec::new();
        if self.own_block() && self.block.favour.is_some_and(|f| f.no == h.no && self.ready(&f)) {
            out.push(Topic::Hand);
        }
        if self.meeting() && h.no == 2 && self.own_block() && self.block.vote.is_none() {
            out.push(Topic::Vote);
        }
        if self.block.host.is_some() || self.room.as_ref().is_some_and(|r| r.home == h.id) {
            out.push(Topic::Tea);
        }
        if self.own_block() {
            out.push(Topic::Help);
        }
        out
    }
    fn ready(&self, f: &Favour) -> bool {
        match f.ask {
            Ask::Key => self.hours() >= f.from,
            Ask::Parcel => f.held,
            _ => f.left == 0,
        }
    }
    /// The answer to one of those: its heading in the word file and what holds for it.
    pub fn neighbour_reply(&mut self, topic: crate::folk::Topic, soul: u32) -> (&'static str, Vec<&'static str>, Option<Ask>) {
        use crate::folk::Topic;
        let Some(h) = self.block.of(soul).cloned() else { return ("bye", Vec::new(), None) };
        match topic {
            Topic::Tea => {
                let inside = self.room.as_ref().is_some_and(|r| r.home == h.id);
                if self.block.tea.get(&h.id) == Some(&self.day) {
                    return ("teanot", Vec::new(), None);
                }
                if inside {
                    self.block.tea.insert(h.id, self.day);
                    self.me.hp = (self.me.hp + 15.0).min(100.0);
                    audio::play(Snd::Pour, self.me.pos + UP, 0.7);
                    ("tea", vec!["inside"], None)
                } else {
                    self.block.guest = Some(h.id);
                    ("tea", vec!["doorway"], None)
                }
            }
            Topic::Help => {
                let ask = match h.no {
                    10 => Some(Ask::Key),
                    5 | 9 => Some(Ask::Parcel),
                    3 | 7 => Some(Ask::Boxes),
                    _ => None,
                };
                match ask.filter(|_| self.block.favour.is_none() && (self.block.called.at(2) == 0 || self.block.called.at(2) + 2 <= self.day)) {
                    Some(a) => ("ask", vec![a.tag()], Some(a)),
                    None => ("helpnone", Vec::new(), None),
                }
            }
            Topic::Hand => {
                let Some(f) = self.block.favour.take() else { return ("helpnone", Vec::new(), None) };
                put(&mut self.block.called, 2, self.day);
                let mut tags = vec![f.ask.tag()];
                if f.watered {
                    tags.push("watered");
                }
                self.folk.please(soul, if f.watered { 3.0 } else { 2.0 });
                ("hand", tags, None)
            }
            _ => ("votes", Vec::new(), None),
        }
    }
    /// Selim's yes or no to what he was asked.
    pub fn answer_ask(&mut self, ask: Ask, yes: bool, soul: u32) {
        let hours = self.hours();
        let no = self.block.of(soul).map_or(0, |h| h.no);
        if yes {
            let new = |from: f32, left: u32| Favour { ask, no, soul, from, left, held: false, watered: false };
            match ask {
                Ask::Key => self.block.favour = Some(new(hours + 60.0, 0)),
                Ask::Parcel => self.block.favour = Some(new(hours + 5.0, 1)),
                Ask::Boxes => self.block.favour = Some(new(hours, 3)),
                Ask::Ashure => {
                    self.me.hp = (self.me.hp + 40.0).min(100.0);
                    audio::play(Snd::Clink, self.me.pos + UP, 0.6);
                }
                Ask::Noise => self.silence(),
            }
            self.folk.please(soul, 1.0);
        } else if ask == Ask::Noise {
            self.folk.please(soul, -2.5);
        }
        // Whoever came to the door goes home again.
        if let Some(c) = &mut self.block.caller {
            c.2 = 1000.1;
        }
    }
    fn silence(&mut self) {
        let Some((b, floor, on)) = self.room.as_ref().map(|r| (r.building.id, r.floor, r.fixtures.iter().enumerate().filter(|(_, f)| f.kind == Fit::Radio && f.on).map(|f| f.0).collect::<Vec<_>>()))
        else {
            return;
        };
        for i in on {
            if let Some(f) = self.room.as_mut().and_then(|r| r.fixtures.get_mut(i)) {
                f.on = false;
            }
            if i < 64 {
                let [state, set] = self.fixtures.entry((b, floor)).or_default();
                *state &= !(1 << i);
                *set |= 1 << i;
            }
        }
    }
    fn run_favour(&mut self) {
        let now = self.hours();
        let Some(mut f) = self.block.favour else { return };
        let name = NEIGHBOURS.iter().find(|n| n.no == f.no).and_then(|n| n.people.first()).map_or("", |p| p.0);
        // `left` of a parcel turns from one to two when it has come, and of a key when its owner is back.
        if f.ask == Ask::Parcel && f.left == 1 && now >= f.from {
            f.left = 2;
            self.block.favour = Some(f);
            self.receive(
                [name.into(), name.into()],
                [format!("Komşu, kolim girişteymiş. Posta kutularının önünde. Daire {}.", f.no), format!("Neighbour, my parcel is downstairs, by the letter boxes. Flat {}.", f.no)],
                None,
            );
        } else if f.ask == Ask::Key && f.left == 0 && now >= f.from {
            f.left = 1;
            self.block.favour = Some(f);
            self.receive(
                [name.into(), name.into()],
                [format!("Döndüm komşu. Anahtarı uygun olunca getirirsin. Daire {}.", f.no), format!("I'm back, neighbour. Bring the key round whenever it suits you. Flat {}.", f.no)],
                None,
            );
        }
    }
    /// Boxes waiting in the entrance, for Selim to carry up.
    fn stack(&self) -> Option<(V3, u32)> {
        let r = self.room.as_ref().filter(|r| r.floor == 0 && self.own_block())?;
        let f = self.block.favour?;
        let n = match f.ask {
            Ask::Parcel if f.left == 2 && !f.held => 1,
            Ask::Boxes => f.left - u32::from(f.held),
            _ => 0,
        };
        Some((r.frame.point(v3((r.building.door() - 1.35).max(r.lo.x + 1.0), 0.0, r.lo.y - 3.3)), n)).filter(|s| s.1 > 0)
    }
    /// Offers the box at his feet; true when it takes the key.
    pub fn lift_box(&mut self, key: &str, hit: bool) -> bool {
        let Some((at, _)) = self.stack().filter(|s| (s.0 - self.me.pos).xz().len() < 1.2) else { return false };
        let Some(f) = self.block.favour.filter(|f| !f.held) else { return false };
        self.prompt = Some(format!("{key}  {} ({} {})", tr("Koliyi al", "Pick up the box"), tr("daire", "flat"), f.no));
        if hit {
            self.block.favour = Some(Favour { held: true, ..f });
            audio::play(Snd::StepWood, at, 0.6);
        }
        true
    }
    /// The tap of a flat he looks after waters the plants.
    pub fn water_plants(&mut self) {
        let here = self.room.as_ref().map_or(0, |r| r.home);
        let no = self.block.homes.iter().find(|h| h.id == here).map_or(0, |h| h.no);
        if let Some(f) = self.block.favour.as_mut().filter(|f| f.ask == Ask::Key && f.no == no && !f.watered) {
            f.watered = true;
            self.note(tr("Çiçekler sulandı.", "The plants have been watered."));
        }
    }
    /// The residents' meeting, one evening every other week.
    pub fn meeting(&self) -> bool {
        self.day % 14 == 5 && (20.5..21.6).contains(&self.hour)
    }
    /// Those who stand about in the entrance for it.
    fn hold_meeting(&mut self) {
        let (due, own) = (self.meeting(), self.own_block());
        let Some((frame, door, front)) = self.room.as_ref().filter(|r| r.floor == 0 && own).map(|r| (r.frame, r.building.door(), r.lo.y)) else { return };
        let there = !self.block.gathered.is_empty();
        if due && !there {
            let all: Vec<Dweller> =
                self.block.homes.iter().filter_map(|h| h.people.iter().find(|d| !d.child && self.dweller_home(d) && !self.people.iter().any(|p| p.soul == d.soul))).take(ABOUT - 1).copied().collect();
            for (k, d) in all.into_iter().enumerate() {
                let a = k as f32 * 0.9 - 1.9;
                let p = v3(door + a.sin() * 1.25, 0.0, front - 4.4 - a.cos() * 0.9);
                let id = self.put_tenant(&d, frame.point(p), yaw_of(frame.dir(v3(door, 0.0, front - 4.0) - p)));
                self.introduce(d.soul);
                self.block.gathered.push(id);
            }
        } else if !due && there {
            let all = std::mem::take(&mut self.block.gathered);
            self.people.retain(|p| !all.contains(&p.id) || self.folk.partner() == Some(p.id));
        }
    }
    pub fn cast_vote(&mut self, k: usize) {
        self.block.vote = Some(k);
    }
    /// The day after a meeting the painter has been; without Selim the others decide.
    pub fn new_day_block(&mut self) {
        if self.day % 14 == 6 {
            let k = self.block.vote.take().unwrap_or(hash(self.day) as usize % PAINTS.len());
            self.block.paint = Some(k);
        }
        if self.day % 14 == 5 && self.married() {
            self.receive(
                ["Nurten Aksoy".into(), "Nurten Aksoy".into()],
                [
                    "Bu akşam 20.30'da girişte apartman toplantısı var. Gelen gelir, gelemeyen üzülmesin.".into(),
                    "Residents' meeting in the entrance tonight at half past eight. Come if you can, and don't worry if you can't.".into(),
                ],
                None,
            );
        }
    }
    pub fn draw_block(&self, out: &mut Vec<Object>) {
        let Some((at, n)) = self.stack() else { return };
        for k in 0..n {
            let xf = Xf::yaw(k as f32 * 0.35 + 0.2, at + UP * (0.131 + k as f32 * 0.262));
            out.push(Object { mesh: self.parcel.clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
    }
    /// The windows of Selim's own block show who is home.
    pub fn lit_windows(&self, b: &Building) -> Vec<(u32, u32, bool)> {
        if self.block.id != b.id {
            return Vec::new();
        }
        let whole = self.whole_floor(b);
        let up = (6.3..23.7).contains(&self.hour);
        let list = |h: &Household| {
            let u = units(b, h.floor, whole).get(h.unit).copied().unwrap_or_default();
            let lit = up && h.people.iter().any(|d| self.dweller_home(d));
            (0..u.bays).map(move |k| (h.floor, u.first + k, lit && (k == 0 || !hash(h.id ^ k).is_multiple_of(3)))).collect::<Vec<_>>()
        };
        self.block.homes.iter().filter(|h| !self.homes.contains(&h.id)).flat_map(list).collect()
    }
    pub fn save_block(&self, m: &mut BTreeMap<String, String>) {
        let k = &self.block;
        let leases = k.leases.iter().map(|(id, l)| format!("{id} {} {} {} {} {}", l.block, l.floor, l.unit, l.due.unwrap_or(-1.0), l.rent));
        m.insert("leases".into(), leases.collect::<Vec<_>>().join(";"));
        m.insert("tea".into(), k.tea.iter().map(|(a, b)| format!("{a} {b}")).collect::<Vec<_>>().join(";"));
        let f = k.favour.map_or(String::new(), |f| format!("{} {} {} {} {} {} {}", f.ask as u8, f.no, f.soul, f.from, f.left, u8::from(f.held), u8::from(f.watered)));
        m.insert("favour".into(), f);
        let [a, b, c] = k.called;
        let code = |v: Option<usize>| v.map_or(0, |v| v + 1);
        m.insert("block".into(), format!("{a} {b} {c} {} {}", code(k.paint), code(k.vote)));
    }
    pub fn load_block(&mut self, m: &BTreeMap<String, String>) {
        let get = |k: &str| m.get(k).map_or("", String::as_str);
        let lease = |r: &str| {
            let mut w = r.split_whitespace();
            let id: u32 = w.next()?.parse().ok()?;
            let (block, floor, unit) = (w.next()?.parse().ok()?, w.next()?.parse().ok()?, w.next()?.parse().ok()?);
            let due: f32 = w.next()?.parse().ok()?;
            Some((id, Lease { block, floor, unit, due: (due >= 0.0).then_some(due), rent: w.next()?.parse().ok()? }))
        };
        let favour = |r: &str| {
            let w: Vec<&str> = r.split_whitespace().collect();
            let ask = [Ask::Key, Ask::Parcel, Ask::Boxes].get(w.first()?.parse::<usize>().ok()?).copied()?;
            let n = |i: usize| w.get(i)?.parse::<u32>().ok();
            Some(Favour { ask, no: n(1)?, soul: n(2)?, from: w.get(3)?.parse().ok()?, left: n(4)?, held: n(5)? == 1, watered: n(6)? == 1 })
        };
        let v = crate::config::list(m, "block");
        let code = |x: f32| (x as usize).checked_sub(1);
        let tea = |r: &str| r.split_once(' ').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        self.block = Block {
            leases: get("leases").split(';').filter_map(lease).collect(),
            tea: get("tea").split(';').filter_map(tea).collect(),
            favour: favour(get("favour")),
            called: [v.at(0) as u32, v.at(1) as u32, v.at(2) as u32],
            paint: code(v.at(3)),
            vote: code(v.at(4)),
            ..Block::default()
        };
    }
    /// On the landing of a floor of his own block, before a door.
    #[cfg(feature = "probe")]
    pub fn probe_landing(&mut self, floor: u32, unit: usize, inside: bool, to: V3) {
        let id = self.homes.first().copied().unwrap_or(0);
        let Some(b) = self.nearest_by(&|b| b.id == id) else { return };
        self.riding = None;
        self.know_block(&b);
        self.open_floor(&b, floor, true);
        let all = units(&b, floor, self.whole_floor(&b));
        for h in self.block.homes.clone() {
            let who: Vec<String> = h.people.iter().map(|d| format!("{} {} {}", self.block.nature(d.soul).map_or("", |n| n.name), d.trade, if self.dweller_home(d) { "home" } else { "out" })).collect();
            println!("  {} floor {} {}: {}", h.no, h.floor, h.name, who.join(", "));
        }
        if inside && let Some(h) = self.household(floor, unit).cloned() {
            self.open_unit(unit, h.id);
        }
        if let (Some(u), Some(r)) = (all.get(unit), &self.room) {
            let z = r.way.as_ref().map_or(0.0, |w| w.well.z1);
            self.me.pos = r.frame.point(v3(u.door - if inside { 0.0 } else { 0.35 }, 0.0, if inside { z + 1.2 } else { z - 0.7 }));
            self.me.look = v2(yaw_of(r.frame.dir(v3(if inside { 0.0 } else { -0.15 }, 0.0, 1.0))), -0.1);
            if to.z > 0.0 {
                self.me.pos = r.frame.point(v3(lerp(u.x0, u.x1, to.x), 0.0, z + to.z));
                self.me.look = v2(yaw_of(r.frame.dir(heading(to.y))), -0.15);
            }
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_moves(&self) {
        for h in &self.block.homes {
            for d in &h.people {
                println!("  {} {:?}", h.no, outings(d.soul, d.trade, self.day));
            }
        }
        for m in &self.block.moves {
            let p = self.people.iter().find(|p| p.id == m.who).map(|p| p.pos).unwrap_or_default();
            println!("  move {} s {:.1}/{:.1} at {p:?} ride {:?} waited {:.1}", m.who, m.s, length(&m.path), m.ride, m.waited);
        }
        println!(
            "  day {} hour {:.2} favour {:?} leases {:?} caller {:?} homes {} paint {:?}",
            self.day,
            self.hour,
            self.block.favour,
            self.block.leases,
            self.block.caller,
            self.homes.len(),
            self.block.paint
        );
    }
    #[cfg(feature = "probe")]
    pub fn probe_ask(&mut self, k: usize) {
        match k {
            0..=2 => {
                let (ask, no) = if k == 0 {
                    (Ask::Key, 10)
                } else if k == 1 {
                    (Ask::Parcel, 5)
                } else {
                    (Ask::Boxes, 3)
                };
                let soul = self.block.homes.iter().find(|h| h.no == no).and_then(|h| h.people.first()).map_or(0, |d| d.soul);
                self.answer_ask(ask, true, soul);
                if let Some(f) = self.block.favour.as_mut().filter(|_| k == 1) {
                    f.from = 0.0;
                }
            }
            3 => {
                if let Some(p) = self.block.caller.and_then(|c| self.people.iter().find(|p| p.id == c.0)) {
                    (self.me.pos, self.me.look) = (p.pos + heading(p.yaw) * 1.2, v2(p.yaw + PI, -0.1));
                }
            }
            _ => {
                if let Some(s) = self.stack() {
                    self.me.pos = s.0 + v3(0.7, 0.0, 0.0);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_have_a_shape() {
        for trade in ["retired", "nurse", "sailor", "cook", "driver", "pupil", "student", "teacher", "clerk", "tailor", "baker", "nightguard"] {
            for soul in 1..60 {
                for day in 1..30 {
                    let o = outings(soul, trade, day);
                    assert!(o[0].0 < o[0].1 && (o[1].0 > o[0].1 || o[1].0 == 99.0), "{trade} {o:?}");
                }
                let home = (0..720).filter(|k| home_at(soul, trade, 1 + k / 24, (k % 24) as f32 + 0.5)).count();
                assert!((180..690).contains(&home), "{trade} is home {home} of 720 hours");
            }
        }
    }
    #[test]
    fn everybody_has_a_flat_and_a_way_out() {
        let w = crate::world::World::generate();
        let mut seen = 0;
        for b in (0..512).step_by(7).flat_map(|i| (0..512).step_by(9).map(move |j| (i, j))).flat_map(|c| crate::city::buildings(&w, c)).filter(flats::block) {
            let (homes, _) = settle(&b, None, false, &|s, _, _| s | 1);
            assert_eq!(homes.len(), (1..b.floors).map(|f| units(&b, f, None).len()).sum::<usize>());
            let ids: BTreeSet<u32> = homes.iter().map(|h| h.id).collect();
            assert_eq!(ids.len(), homes.len());
            for h in &homes {
                let u = units(&b, h.floor, None).get(h.unit).copied().unwrap_or_default();
                let (p, _) = way_down(&b, h.floor, u.door, None);
                assert!(p.last().is_some_and(|q| q.y.abs() < 1e-3) && p.windows(2).all(|q| (q.at(1).y - q.at(0).y).abs() < 2.0));
                assert!(length(&p) / PACE < HOUR, "{} s", length(&p) / PACE);
            }
            seen += 1;
        }
        assert!(seen > 50);
    }
    #[test]
    fn selims_block_has_its_eight_households() {
        let count = |f: fn(&Known) -> bool| NEIGHBOURS.iter().filter(|n| f(n)).count();
        assert_eq!(count(|n| !n.people.is_empty()), 8);
        let all: BTreeSet<&str> = NEIGHBOURS.iter().flat_map(|n| n.people.iter().map(|p| p.0)).collect();
        assert_eq!(all.len(), 12);
    }
}
