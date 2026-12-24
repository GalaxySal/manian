//! Shopping from the phone and the laptop: two marketplaces, second-hand listings, the parcels between them and what Selim sells himself.
use crate::agents::Role;
use crate::audio::{self, Snd};
use crate::cargo::FIRMS;
use crate::cars::{self, SPECS};
use crate::city::{self, Building, Use};
use crate::clips::CLIPS;
use crate::drapes::CLOTHS;
use crate::gadgets::{BANK, CASES, DISC, HANDSETS, PARTS, QUICK, cover_price};
use crate::game::{Buy, Game, Item, Shop};
use crate::math::*;
use crate::mesh::Shared;
use crate::opinions;
use crate::render::Object;
use crate::rig::GEAR;
use crate::ui::{Col, icon, tr};
use crate::wear::{GOODS, SLOTS};
use crate::world::{Kind, World, ni};
use std::collections::BTreeMap;

pub const KERVAN: usize = 0;
pub const MANDAL: usize = 1;
pub const RIHTIM: usize = 2;
pub struct Front {
    pub name: [&'static str; 2],
    pub line: [&'static str; 2],
    pub sign: char,
    pub color: Col,
    /// Letters before an order's number.
    code: &'static str,
    /// Basket from which the way to the door costs nothing.
    pub free: i64,
}
pub const FRONTS: [Front; 3] = [
    Front { name: ["Kervansepet", "Kervansepet"], line: ["Aradığın yolda", "Whatever you need, on its way"], sign: icon::PARCEL, color: [16, 88, 82, 255], code: "KS", free: 250 },
    Front { name: ["Mandallı", "Mandallı"], line: ["Dolabını tazele", "Freshen up your wardrobe"], sign: icon::TAG, color: [126, 40, 74, 255], code: "MN", free: 400 },
    Front { name: ["Rıhtım İlan", "Rıhtım Listings"], line: ["Sahibinden, aracısız", "Straight from the owner"], sign: icon::CAR, color: [214, 128, 28, 255], code: "RI", free: i64::MAX },
];
pub fn front(store: usize) -> &'static Front {
    FRONTS.get(store).unwrap_or(&FRONTS[0])
}
pub const POSTAGE: i64 = 15;
pub const EXPRESS: i64 = 30;
/// Hours an express parcel takes, the hour couriers begin, and the hours clothes can go back within.
const RUSH: f32 = 3.0;
const ROUND: f32 = 10.0;
const GRACE: f32 = 72.0;
/// Hours a bid stands.
const STANDS: f32 = 24.0;
const FINDS: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ware {
    Phone(usize),
    Cover(usize),
    Quick,
    Bank,
    /// The magnetic charging disc.
    Disc,
    /// Something for the ring of the best phone.
    Clip(usize),
    Part(usize),
    Gear(usize),
    Wear(usize),
    /// A set of curtains.
    Cloth(usize),
}
/// Numbers are kept in saves, so what came later stands at the end.
const COVERS: usize = 4;
const POWER: usize = COVERS + 4;
const BATTERY: usize = POWER + 1;
const FITTINGS: usize = BATTERY + 1;
const DESKTOP: usize = FITTINGS + PARTS.len();
pub const CLOTHES: usize = DESKTOP + GEAR.len();
const HOME: usize = CLOTHES + GOODS.len();
const LATER: usize = HOME + CLOTHS.len();
const PLATE: usize = LATER + HANDSETS.len() - COVERS;
const RINGED: usize = PLATE + 1;
const CLIPPED: usize = RINGED + CASES.len() - 4;
pub const WARES: usize = CLIPPED + CLIPS.len();
/// Things to wear are sold by Mandallı, everything else by Kervansepet.
pub fn worn(code: usize) -> bool {
    (CLOTHES..HOME).contains(&code)
}
pub fn ware(code: usize) -> Ware {
    match code {
        0..COVERS => Ware::Phone(code),
        COVERS..POWER => Ware::Cover(code - COVERS),
        POWER => Ware::Quick,
        BATTERY => Ware::Bank,
        FITTINGS..DESKTOP => Ware::Part(code - FITTINGS),
        DESKTOP..CLOTHES => Ware::Gear(code - DESKTOP),
        CLOTHES..HOME => Ware::Wear(code - CLOTHES),
        HOME..LATER => Ware::Cloth(code - HOME),
        LATER..PLATE => Ware::Phone(code - LATER + COVERS),
        PLATE => Ware::Disc,
        RINGED..CLIPPED => Ware::Cover(code - RINGED + 4),
        _ => Ware::Clip(code - CLIPPED),
    }
}
/// Departments of the two marketplaces.
pub const AISLES: [&[[&str; 2]]; 2] =
    [&[["Telefon", "Phones"], ["Aksesuar", "Accessories"], ["Bilgisayar", "Computing"], ["Oyuncu", "Gaming"], ["Ev", "Home"]], &[SLOTS[0].1, SLOTS[1].1, SLOTS[2].1, SLOTS[3].1, SLOTS[4].1]];
pub fn aisle(store: usize, k: usize) -> impl Iterator<Item = usize> {
    (1..WARES).filter(move |c| {
        let at = match ware(*c) {
            Ware::Phone(_) => (KERVAN, 0),
            Ware::Cover(_) | Ware::Quick | Ware::Bank | Ware::Disc | Ware::Clip(_) => (KERVAN, 1),
            Ware::Part(_) => (KERVAN, 2),
            Ware::Gear(_) => (KERVAN, 3),
            Ware::Cloth(_) => (KERVAN, 4),
            Ware::Wear(i) => (MANDAL, GOODS.get(i).map_or(0, |g| g.slot as usize)),
        };
        at == (store, k)
    })
}
fn pair(a: [&str; 2]) -> [String; 2] {
    a.map(String::from)
}
pub fn name(code: usize) -> [String; 2] {
    match ware(code) {
        Ware::Phone(k) => pair([HANDSETS.get(k).map_or("", |h| h.name); 2]),
        Ware::Cover(k) => CASES.get(k).map_or_else(Default::default, |c| [format!("{} kılıf", c.0[0]), format!("{} cover", c.0[1])]),
        Ware::Quick => pair(["Hızlı şarj aleti", "Fast charger"]),
        Ware::Bank => pair(["Taşınabilir şarj", "Pocket battery"]),
        Ware::Clip(k) => pair(CLIPS.get(k).map_or(["", ""], |c| c.0)),
        Ware::Disc => pair(["Mıknatıslı şarj diski", "Magnetic charging disc"]),
        Ware::Part(k) => pair([PARTS.get(k).map_or("", |g| g.name); 2]),
        Ware::Gear(k) => pair([GEAR.get(k).map_or("", |g| g.name); 2]),
        Ware::Wear(k) => pair(GOODS.get(k).map_or(["", ""], |g| g.name)),
        Ware::Cloth(k) => pair(CLOTHS.get(k).map_or(["", ""], |c| c.name)),
    }
}
pub fn about(code: usize) -> [&'static str; 2] {
    match ware(code) {
        Ware::Phone(k) => HANDSETS.get(k).map_or(["", ""], |h| h.about),
        Ware::Cover(k) if crate::gadgets::magnetic(k) => ["Halkası vardır, telefon diske kılıfla da tutunur", "Has a ring, so the phone holds on to the disc with it on"],
        Ware::Cover(_) => ["Telefonun kenarını ve arkasını sarar", "Wraps the back and the edges of your phone"],
        Ware::Quick => ["Lodos 9, 9 Uzun, 10 Zirve ve laptop için; %80'e kadar hızlı", "For the Lodos 9, 9 Uzun, 10 Zirve and the laptop; fast up to 80%"],
        Ware::Clip(k) => CLIPS.get(k).map_or(["", ""], |c| c.1),
        Ware::Disc => ["Lodos 10 Zirve ister, mıknatıssız kılıfla tutunmaz", "Needs a Lodos 10 Zirve; won't hold through a plain cover"],
        Ware::Bank => ["Pil yüzde 20'ye inince devreye girer", "Steps in when the phone drops to 20 percent"],
        Ware::Part(k) => PARTS.get(k).map_or(["", ""], |g| g.about),
        Ware::Gear(k) => GEAR.get(k).map_or(["", ""], |g| g.about),
        Ware::Cloth(k) => CLOTHS.get(k).map_or(["", ""], |c| c.about),
        Ware::Wear(_) => ["Fotoğraf senin üzerinde çekildi", "Pictured on you"],
    }
}
/// What the shops in town ask for it.
pub fn list_price(code: usize) -> i64 {
    match ware(code) {
        Ware::Phone(k) => HANDSETS.get(k).map_or(0, |h| h.price),
        Ware::Cover(k) => cover_price(k),
        Ware::Disc => DISC,
        Ware::Clip(k) => CLIPS.get(k).map_or(0, |c| c.2),
        Ware::Quick => QUICK,
        Ware::Bank => BANK,
        Ware::Part(k) => PARTS.get(k).map_or(0, |g| g.price),
        Ware::Gear(k) => GEAR.get(k).map_or(0, |g| g.price),
        Ware::Wear(k) => GOODS.get(k).map_or(0, |g| g.price),
        Ware::Cloth(k) => CLOTHS.get(k).map_or(0, |c| c.price),
    }
}
/// Per cent off today; Fridays are generous.
pub fn cut(day: u32, code: usize) -> i64 {
    let h = hash2(day as i32, code as i32, 0x5A1E);
    let friday = crate::desk::weekday(day) == 4;
    if h % 100 < if friday { 45 } else { 20 } { [10, 15, 20, 25, 30].at((h >> 9) as usize % 5) } else { 0 }
}
pub fn price(day: u32, code: usize) -> i64 {
    list_price(code) * (100 - cut(day, code)) / 100
}

const PEOPLE: [&str; 10] = ["Tuncay", "Filiz", "Cemre", "Oktay", "Suzan", "Barış", "Nevin", "Kerem", "Aylin", "Hüseyin"];
pub fn person(k: usize) -> &'static str {
    PEOPLE.at(k % PEOPLE.len())
}
const WORN: [([&str; 2], i64); 3] =
    [(["Kutusunda, hediye gelmiş", "Boxed, an unwanted gift"], 80), (["Az kullanılmış, temiz", "Lightly used, clean"], 68), (["İzi var, işini görür", "Marked, but does its job"], 52)];
/// Something second-hand on today's listings.
pub struct Find {
    pub code: usize,
    pub who: usize,
    pub state: [&'static str; 2],
    pub price: i64,
}
pub fn finds(day: u32) -> Vec<Find> {
    let mut r = Rng::new(day.wrapping_mul(6151) ^ 0x2F1E);
    let mut out: Vec<Find> = Vec::new();
    while out.len() < FINDS {
        // Half of them are electronics, though clothes far outnumber those.
        let code = if out.len().is_multiple_of(2) { 1 + r.below(CLOTHES - 1) } else { CLOTHES + r.below(GOODS.len()) };
        let (state, share) = r.pick(&WORN);
        if out.iter().all(|f| f.code != code) {
            out.push(Find { code, who: r.below(PEOPLE.len()), state, price: (list_price(code) * share / 500).max(1) * 5 });
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stage {
    #[default]
    Packing,
    Road,
    /// On the doormat or on the branch's shelf.
    There,
    Open,
    Void,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Fate {
    #[default]
    New,
    Used,
    Returned,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line {
    pub code: usize,
    pub paid: i64,
    pub fate: Fate,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Order {
    pub no: u32,
    pub store: usize,
    pub stage: Stage,
    /// Hours at which it leaves the warehouse and arrives; once opened, the hour of that.
    pub sent: f32,
    pub due: f32,
    /// Building of the branch it goes to; zero is the family's door.
    pub branch: u32,
    pub firm: usize,
    pub postage: i64,
    /// Whoever sold it, on the listings.
    pub who: usize,
    pub lines: Vec<Line>,
}
impl Order {
    pub fn number(&self) -> String {
        format!("{}-{}", front(self.store).code, self.no)
    }
    pub fn paid(&self) -> i64 {
        self.postage + self.lines.iter().map(|l| l.paid).sum::<i64>()
    }
}
/// Something of Selim's on the listings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lot {
    Wear(usize),
    Car(u32),
}
#[derive(Clone, PartialEq, Debug)]
pub struct Ad {
    pub lot: Lot,
    pub ask: i64,
    /// Zero sells in a hurry, two holds out.
    pub level: usize,
    next: f32,
    /// Shown at the top for a fee, so people write sooner.
    pub top: bool,
    pub bids: Vec<Bid>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bid {
    pub who: usize,
    pub sum: i64,
    since: f32,
    /// Has already answered a counter-offer.
    pub firm: bool,
}
/// What a place at the top of the listings costs.
pub const TOP: i64 = 25;
/// Rounds to the five liras people bargain in.
fn fives(v: f32) -> i64 {
    ((v / 5.0).round() as i64).max(1) * 5
}
/// Halfway between a bid and what was asked.
pub fn middle(ask: i64, bid: i64) -> i64 {
    fives((ask + bid) as f32 * 0.5).clamp(bid, ask.max(bid))
}
/// Share of the price paid for a vehicle that it fetches in good condition.
const RESALE: f32 = 0.82;
/// And of the price of new clothes.
const WORN_OUT: i64 = 34;
pub const LEVELS: [([&str; 2], i64); 3] = [(["Acele", "Quick"], 80), (["Değerinde", "Fair"], 100), (["Yüksek", "High"], 120)];
/// A vehicle bought on the listings, which stays his wherever he leaves it.
pub struct Own {
    pub id: u32,
    paid: i64,
}

/// Pages the three shops have in common on both screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leaf {
    Aisle(usize),
    Ware(usize),
    Liked,
    Basket,
    Orders,
    Cars,
    Finds,
    Mine,
    Sell(Lot),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deal {
    Turn(usize, Leaf),
    Basket(usize),
    Like(usize),
    Branch(bool),
    Fast(bool),
    Pay(usize),
    Cancel(u32),
    Return(u32, usize),
    /// Asks for a better price: of a find, or of a vehicle.
    Haggle(usize),
    Take(usize),
    Ride(usize),
    Post(Lot, usize),
    Accept(usize, usize),
    /// Asks a bidder to meet him halfway.
    Counter(usize, usize),
    /// Stars for a product or, after those, for a seller.
    Rate(usize, u8),
    Withdraw(usize),
}
/// Vehicles come after the finds when haggling is written down.
pub const VEHICLES: usize = 50;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Talk {
    #[default]
    Agreed,
    Refused,
    Bought,
}

pub struct Mall {
    pub leaf: [Leaf; 3],
    pub basket: Vec<usize>,
    pub liked: Vec<usize>,
    pub branch: bool,
    pub fast: bool,
    pub orders: Vec<Order>,
    number: u32,
    /// Money on its way back, and when it lands.
    refunds: Vec<(f32, i64)>,
    talks: Vec<(u32, usize, Talk)>,
    pub ads: Vec<Ad>,
    pub garage: Vec<Own>,
    /// Stars he has given.
    pub rated: Vec<(usize, u8)>,
    /// How many things he has sold and the stars he got for them.
    pub sold: [u32; 2],
    /// The day favourites were last looked over.
    told: u32,
    pub shots: Vec<u32>,
    pub taken: usize,
    /// Boxes and bags on the doormat, and the small goods photographed for the shop windows.
    pub parcels: [Shared; 2],
    pub models: Vec<Shared>,
}
impl Mall {
    pub fn new(parcels: [Shared; 2], models: Vec<Shared>) -> Self {
        Self {
            leaf: [Leaf::Aisle(0), Leaf::Aisle(0), Leaf::Cars],
            basket: Vec::new(),
            liked: Vec::new(),
            branch: false,
            fast: false,
            orders: Vec::new(),
            number: 1040,
            refunds: Vec::new(),
            talks: Vec::new(),
            ads: Vec::new(),
            garage: Vec::new(),
            rated: Vec::new(),
            sold: [0; 2],
            told: 0,
            shots: Vec::new(),
            taken: 0,
            parcels,
            models,
        }
    }
    /// A new game on the same machine keeps the pictures.
    pub fn fresh(&mut self) {
        let shots = std::mem::take(&mut self.shots);
        *self = Self { shots, taken: self.taken, ..Self::new(self.parcels.clone(), std::mem::take(&mut self.models)) };
    }
    pub fn talk(&self, day: u32, i: usize) -> Option<Talk> {
        self.talks.iter().find(|t| (t.0, t.1) == (day, i)).map(|t| t.2)
    }
    fn agree(&mut self, day: u32, i: usize, t: Talk) {
        self.talks.retain(|x| x.0 + 1 >= day && (x.0, x.1) != (day, i));
        self.talks.push((day, i, t));
    }
    pub fn in_basket(&self, store: usize) -> impl Iterator<Item = usize> {
        self.basket.iter().copied().filter(move |c| worn(*c) == (store == MANDAL))
    }
}

/// The marketplaces' branches and the office of the listings: one of each in every city, on what would have been a grocer's.
pub fn branches(w: &World) -> Vec<(u32, Use, V2)> {
    let mut out: Vec<(u32, Use, V2)> = Vec::new();
    for p in w.places.iter().filter(|p| p.kind == Kind::City) {
        let c = w.node(ni(p.node.0, p.node.1));
        let mut near: Vec<Building> =
            (-9..9).flat_map(|j| (-9..9).map(move |i| (i, j))).flat_map(|(i, j)| city::buildings(w, (p.node.0 + i, p.node.1 + j))).filter(|b| b.usage == Use::Market && b.id != city::HOUSE).collect();
        near.sort_by(|a, b| (a.door_pos().xz() - c).len2().total_cmp(&(b.door_pos().xz() - c).len2()));
        // The one next door to the first would leave the quarter without a grocer.
        out.extend(near.iter().step_by(2).zip([Use::Kervan, Use::Mandal, Use::Rihtim]).map(|(b, u)| (b.id, u, b.door_pos().xz())));
    }
    out
}

impl Game {
    pub fn holds(&self, code: usize) -> bool {
        match ware(code) {
            Ware::Phone(k) => self.pocket.model >= k,
            Ware::Cover(k) => self.pocket.case == k + 1,
            Ware::Quick => self.pocket.quick,
            Ware::Bank => self.pocket.bank.is_some(),
            Ware::Disc => self.mains.disc,
            Ware::Clip(k) => self.clips.owned.at(k),
            Ware::Part(k) => self.rig.parts.at(k),
            Ware::Gear(k) => self.rig.owned.at(k),
            Ware::Wear(k) => self.me.closet.owned.at(k),
            Ware::Cloth(k) => self.drapes.owned.at(k),
        }
    }
    pub fn coming(&self, code: usize) -> bool {
        let mall = self.mall.orders.iter().any(|o| matches!(o.stage, Stage::Packing | Stage::Road | Stage::There) && o.lines.iter().any(|l| l.code == code));
        mall || matches!(ware(code), Ware::Gear(k) if self.rig.orders.iter().any(|o| o.0 == k))
    }
    /// Goods, way and total of a shop's basket.
    pub fn bill(&self, store: usize) -> [i64; 3] {
        let goods: i64 = self.mall.in_basket(store).map(|c| price(self.day, c)).sum();
        let door = !self.by_branch() && goods < front(store).free;
        let way = if door { POSTAGE } else { 0 } + if self.mall.fast { EXPRESS } else { 0 };
        [goods, way, goods + way]
    }
    /// Without a home of his own there is only the branch.
    pub fn by_branch(&self) -> bool {
        self.mall.branch || self.homes.is_empty()
    }
    /// When an order made now would arrive.
    pub fn arrival(&self, fast: bool) -> f32 {
        if fast && (8.0..19.0).contains(&self.hour) { self.hours() + RUSH } else { (self.day + 1) as f32 * 24.0 + ROUND }
    }
    /// The branch closest to where he is.
    pub fn branch_near(&self, store: usize) -> Option<(u32, V2)> {
        let u = [Use::Kervan, Use::Mandal, Use::Rihtim].at(store);
        let here = self.room.as_ref().map_or(self.me.pos, |r| r.building.door_pos()).xz();
        self.world.hubs.iter().filter(|h| h.1 == u).min_by(|a, b| (a.2 - here).len2().total_cmp(&(b.2 - here).len2())).map(|h| (h.0, h.2))
    }
    fn dispatch(&mut self, store: usize, lines: Vec<Line>, postage: i64, fast: bool, who: usize) {
        let now = self.hours();
        // Sellers with a poor name take a day longer to post.
        let due = self.arrival(fast) + if store == RIHTIM && !opinions::prompt(self, who) { 24.0 } else { 0.0 };
        self.mall.number += 1;
        let no = self.mall.number;
        let branch = if self.by_branch() { self.branch_near(store).map_or(0, |b| b.0) } else { 0 };
        let order = Order { no, store, stage: Stage::Packing, sent: lerp(now, due, 0.6), due, branch, firm: hash(no) as usize % 3, postage, who, lines };
        self.me.money -= order.paid();
        self.cell.why = Some(front(store).name.map(|n| format!("{n} · {}", order.number())));
        audio::ui(Snd::Cash);
        self.mall.orders.insert(0, order);
        // Old, finished orders drop off the list.
        let mut kept = 0;
        self.mall.orders.retain(|o| {
            kept += 1;
            kept <= 24 || !matches!(o.stage, Stage::Open | Stage::Void)
        });
    }
    /// Everything the buttons of the shops do; the answer goes to the bottom of the screen they were pressed on.
    pub fn trade(&mut self, d: Deal) -> Option<[&'static str; 2]> {
        let day = self.day;
        match d {
            Deal::Turn(s, l) => {
                put(&mut self.mall.leaf, s, l);
                None
            }
            Deal::Basket(c) => {
                let had = self.mall.basket.len();
                self.mall.basket.retain(|x| *x != c);
                if self.mall.basket.len() < had {
                    return Some(["Sepetten çıkarıldı.", "Taken out of the basket."]);
                }
                self.mall.basket.push(c);
                Some(["Sepete eklendi.", "Added to the basket."])
            }
            Deal::Like(c) => {
                let had = self.mall.liked.len();
                self.mall.liked.retain(|x| *x != c);
                if self.mall.liked.len() == had {
                    self.mall.liked.push(c);
                    return Some(["Favorilere eklendi. İndirime girerse haber veririz.", "Saved. We'll tell you when it's on offer."]);
                }
                None
            }
            Deal::Branch(b) => {
                self.mall.branch = b;
                None
            }
            Deal::Fast(b) => {
                self.mall.fast = b;
                None
            }
            Deal::Pay(store) => {
                let codes: Vec<usize> = self.mall.in_basket(store).collect();
                let gone: Vec<usize> = codes.iter().copied().filter(|c| self.holds(*c) || self.coming(*c)).collect();
                if !gone.is_empty() {
                    self.mall.basket.retain(|c| !gone.contains(c));
                    return Some(["Sepetteki bazı ürünler zaten sende. Çıkardık, yeniden bak.", "You already have some of these. We took them out, please check again."]);
                }
                let [_, way, total] = self.bill(store);
                if codes.is_empty() {
                    return Some(["Sepetin boş.", "Your basket is empty."]);
                }
                if self.me.money < total {
                    return Some(["Bakiyen yetmiyor.", "Your balance is too low."]);
                }
                let mut lines: Vec<Line> = codes.iter().map(|c| Line { code: *c, paid: price(day, *c), fate: Fate::New }).collect();
                lines.sort_by_key(|l| l.code);
                self.mall.basket.retain(|c| !codes.contains(c));
                self.dispatch(store, lines, way, self.mall.fast, 0);
                Some(["Siparişin alındı, hazırlanıyor.", "Order placed, we're packing it."])
            }
            Deal::Cancel(no) => self.call_off(no),
            Deal::Return(no, k) => Some(self.give_back(no, k)),
            Deal::Haggle(i) => {
                if self.mall.talk(day, i).is_some() {
                    return None;
                }
                let yes = hash2(day as i32, i as i32, 0x9A61) % 100 < 55;
                self.mall.agree(day, i, if yes { Talk::Agreed } else { Talk::Refused });
                Some(if yes { ["\"Hadi senin hatırına olsun.\"", "\"Fine, for you I will.\""] } else { ["\"Son fiyatım bu, kusura bakma.\"", "\"That's my final price, sorry.\""] })
            }
            Deal::Take(i) => {
                let f = finds(day);
                let f = f.get(i)?;
                let sum = self.haggled(i, f.price);
                if self.mall.talk(day, i) == Some(Talk::Bought) || self.holds(f.code) || self.coming(f.code) {
                    return Some(["Bu ürün zaten sende veya yolda.", "You already have this, or it's on its way."]);
                }
                if self.me.money < sum + POSTAGE {
                    return Some(["Bakiyen yetmiyor.", "Your balance is too low."]);
                }
                self.mall.agree(day, i, Talk::Bought);
                self.dispatch(RIHTIM, vec![Line { code: f.code, paid: sum, fate: Fate::New }], POSTAGE, false, f.who);
                Some(if opinions::prompt(self, f.who) {
                    ["Satıcı bugün kargoya veriyor.", "The seller is posting it today."]
                } else {
                    ["Satıcı yarın kargoya veriyor.", "The seller is posting it tomorrow."]
                })
            }
            Deal::Ride(i) => {
                let o = crate::suite::offers(day);
                let o = o.get(i)?;
                let key = VEHICLES + i;
                if self.mall.talk(day, key) == Some(Talk::Bought) {
                    return None;
                }
                let (sum, before) = (self.haggled(key, o.price), self.me.money);
                let said = self.buy_car(o.kind, sum, o.colour, self.offered(day, i, o.kind));
                if self.me.money < before {
                    self.mall.garage.push(Own { id: self.last_car, paid: sum });
                    self.mall.agree(day, key, Talk::Bought);
                }
                Some(said)
            }
            Deal::Post(lot, level) => {
                let worth = self.worth(lot)?;
                if self.mall.ads.iter().any(|a| a.lot == lot) {
                    return None;
                }
                let ask = (worth * LEVELS.at(level.min(2)).1 / 500).max(1) * 5;
                let next = self.hours() + self.patience(level, false);
                self.mall.ads.insert(0, Ad { lot, ask, level: level.min(2), next, top: false, bids: Vec::new() });
                Some(["İlanın yayında. Teklif gelince mesaj atarız.", "Your listing is up. We'll message you when somebody bids."])
            }
            Deal::Withdraw(k) => {
                if k < self.mall.ads.len() {
                    self.mall.ads.remove(k);
                }
                Some(["İlan kaldırıldı.", "Listing removed."])
            }
            Deal::Accept(k, b) => Some(self.sell(k, b)),
            Deal::Counter(k, b) => self.propose(k, b),
            Deal::Rate(c, n) => {
                self.mall.rated.retain(|r| r.0 != c);
                self.mall.rated.push((c, n));
                Some(["Puanın yayınlandı.", "Your rating is up."])
            }
        }
    }
    /// Price of a listing after what was said about it.
    pub fn haggled(&self, i: usize, asked: i64) -> i64 {
        if self.mall.talk(self.day, i) == Some(Talk::Agreed) { (asked * 88 / 500).max(1) * 5 } else { asked }
    }
    fn call_off(&mut self, no: u32) -> Option<[&'static str; 2]> {
        let day = self.day;
        let o = self.mall.orders.iter_mut().find(|o| o.no == no)?;
        let back = match o.stage {
            Stage::Packing => o.paid(),
            // The box goes back unopened; what carrying it cost stays with the courier.
            Stage::There if o.store != RIHTIM => o.paid() - o.postage,
            _ => return Some(["Paket yolda, geldiğinde açmadan geri verebilirsin.", "It's on the road. You can send it back unopened when it arrives."]),
        };
        let (packing, why) = (o.stage == Stage::Packing, front(o.store).name.map(|n| format!("{n} · {}", o.number())));
        o.stage = Stage::Void;
        for l in &mut o.lines {
            l.fate = Fate::Returned;
        }
        if packing {
            self.cell.why = Some(why);
            self.earn(back);
            return Some(["Sipariş iptal edildi, paran geri yattı.", "Order cancelled and refunded."]);
        }
        self.mall.refunds.push(((day + 1) as f32 * 24.0 + ROUND, back));
        Some(["Kurye paketi alacak. Paran yarın hesabında.", "The courier will collect it. Your money is back tomorrow."])
    }
    /// Clothes that were never put on can go back for three days.
    pub fn returnable(&self, o: &Order, l: &Line) -> bool {
        o.stage == Stage::Open && o.store != RIHTIM && worn(l.code) && l.fate == Fate::New && self.hours() - o.due < GRACE
    }
    fn give_back(&mut self, no: u32, k: usize) -> [&'static str; 2] {
        let line = self.mall.orders.iter().find(|o| o.no == no).and_then(|o| o.lines.get(k).filter(|l| self.returnable(o, l))).copied();
        let Some(l) = line else { return ["İade süresi geçmiş ya da ürün giyilmiş.", "Too late, or it has been worn."] };
        put(&mut self.me.closet.owned, l.code - CLOTHES, false);
        self.mall.ads.retain(|a| a.lot != Lot::Wear(l.code - CLOTHES));
        if let Some(x) = self.mall.orders.iter_mut().find(|o| o.no == no).and_then(|o| o.lines.get_mut(k)) {
            x.fate = Fate::Returned;
        }
        self.mall.refunds.push(((self.day + 1) as f32 * 24.0 + ROUND, l.paid));
        ["İade alındı. Paran yarın hesabında.", "Return accepted. Your money is back tomorrow."]
    }

    /// Second-hand value of something he owns; none if it cannot be sold now.
    pub fn worth(&self, lot: Lot) -> Option<i64> {
        match lot {
            Lot::Wear(k) => {
                let c = &self.me.closet;
                (c.owned.at(k) && !c.on.contains(&Some(k))).then(|| GOODS.get(k).map_or(0, |g| g.price * WORN_OUT / 100))
            }
            Lot::Car(id) => {
                let own = self.mall.garage.iter().find(|o| o.id == id)?;
                let u = self.cars.iter().find(|c| c.car.id == id && !c.car.dead())?;
                let new = SPECS.get(u.car.kind).map_or(0.0, |s| s.price as f32);
                // Below what he paid even at the highest asking price, or trading cars would print money.
                Some((((new * 0.72).min(own.paid as f32 * RESALE)) * (0.35 + 0.0065 * u.car.health)) as i64)
            }
        }
    }
    pub fn lot_name(&self, lot: Lot) -> [String; 2] {
        match lot {
            Lot::Wear(k) => name(CLOTHES + k),
            Lot::Car(id) => {
                let u = self.cars.iter().find(|c| c.car.id == id);
                let name = u.map_or(String::new(), |c| crate::lorry::title(c.car.kind, c.car.bed.form));
                let plate = u.map_or(String::new(), |c| crate::plates::text(c.car.plate));
                [(); 2].map(|()| if plate.is_empty() { name.clone() } else { format!("{name} · {plate}") })
            }
        }
    }
    /// What he could put up for sale: his vehicles first, then clothes he is not wearing.
    pub fn lots(&self) -> Vec<Lot> {
        let cars = self.mall.garage.iter().map(|o| Lot::Car(o.id));
        cars.chain((0..GOODS.len()).map(Lot::Wear)).filter(|l| self.worth(*l).is_some() && self.mall.ads.iter().all(|a| a.lot != *l)).collect()
    }
    /// Hours until somebody writes; a good name and a place at the top shorten them.
    fn patience(&mut self, level: usize, top: bool) -> f32 {
        let (a, b) = [(2.0, 5.0), (5.0, 10.0), (12.0, 22.0)].at(level.min(2));
        let name = self.standing().map_or(1.0, |s| lerp(1.35, 0.75, (s - 3.0).clamp(0.0, 2.0) * 0.5));
        self.rng.range(a, b) * name * if top { 0.5 } else { 1.0 }
    }
    /// What the stars beside an opened order are given to: the product, or whoever sold it.
    pub fn rateable(&self, o: &Order, l: &Line) -> Option<usize> {
        (o.stage == Stage::Open && l.fate != Fate::Returned).then_some(if o.store == RIHTIM { opinions::SELLERS + o.who } else { l.code })
    }
    pub fn stars_for(&self, code: usize) -> u8 {
        self.mall.rated.iter().find(|r| r.0 == code).map_or(0, |r| r.1)
    }
    /// His own mean as a seller.
    pub fn standing(&self) -> Option<f32> {
        let [n, sum] = self.mall.sold;
        (n > 0).then(|| sum as f32 / n as f32)
    }
    fn propose(&mut self, k: usize, b: usize) -> Option<[&'static str; 2]> {
        let (ask, bid) = self.mall.ads.get(k).and_then(|a| Some((a.ask, *a.bids.get(b)?)))?;
        if bid.firm {
            return None;
        }
        let sum = middle(ask, bid.sum);
        let gap = (sum - bid.sum) as f32 / ask.max(1) as f32;
        let luck = self.rng.range(0.0, 1.0);
        let yes = luck < 0.85 - gap * 4.0;
        let stays = yes || luck < 0.92;
        let bids = &mut self.mall.ads.get_mut(k)?.bids;
        if stays {
            let x = bids.get_mut(b)?;
            (x.sum, x.firm) = (if yes { sum } else { x.sum }, true);
        } else {
            bids.remove(b);
        }
        Some(if yes {
            ["\"Tamam, ortada buluşalım.\"", "\"All right, let's meet halfway.\""]
        } else if stays {
            ["\"Benden bu kadar, sen bilirsin.\"", "\"That's all I can do. Up to you.\""]
        } else {
            ["\"O fiyata almam, vazgeçtim.\"", "\"Not at that price. I'll pass.\""]
        })
    }
    /// Moves every listing that is not there yet to the top.
    pub fn promote(&mut self) -> bool {
        let now = self.hours();
        let sum = self.promotion();
        if sum == 0 || self.me.money < sum {
            return false;
        }
        for a in self.mall.ads.iter_mut().filter(|a| !a.top) {
            (a.top, a.next) = (true, now + (a.next - now).max(0.0) * 0.5);
        }
        self.cell.why = Some(pair(front(RIHTIM).name));
        self.earn(-sum);
        true
    }
    pub fn promotion(&self) -> i64 {
        self.mall.ads.iter().filter(|a| !a.top).count() as i64 * TOP
    }
    fn sell(&mut self, k: usize, b: usize) -> [&'static str; 2] {
        let Some((lot, sum, level, who)) = self.mall.ads.get(k).and_then(|a| a.bids.get(b).map(|x| (a.lot, x.sum, a.level, x.who))) else {
            return ["Teklif geri çekilmiş.", "The bid has been withdrawn."];
        };
        if self.worth(lot).is_none() {
            return ["Önce üzerinden çıkar.", "Take it off first."];
        }
        let what = self.lot_name(lot);
        let worn = matches!(lot, Lot::Car(id) if self.cars.iter().any(|c| c.car.id == id && c.car.health < 70.0));
        match lot {
            Lot::Wear(i) => put(&mut self.me.closet.owned, i, false),
            Lot::Car(id) => {
                if self.riding == Some(id) {
                    return ["Önce araçtan in.", "Get out of it first."];
                }
                self.cars.retain(|c| c.car.id != id);
                self.mall.garage.retain(|o| o.id != id);
                if self.last_car == id {
                    self.last_car = 0;
                }
            }
        }
        self.mall.ads.remove(k);
        // Bargains please people, and so does a car without dents.
        let stars = (5 - level.min(1) as u32 * (self.rng.below(3) == 0) as u32 - (level == 2) as u32 * self.rng.below(2) as u32 - u32::from(worn)).max(2);
        let [n, all] = &mut self.mall.sold;
        (*n, *all) = (*n + 1, *all + stars);
        let who = person(who);
        self.receive(pair(front(RIHTIM).name), [format!("{who} alışverişinize {stars} yıldız verdi."), format!("{who} gave you {stars} stars.")], None);
        let [a, e] = front(RIHTIM).name;
        let [t, n] = what;
        self.cell.why = Some([format!("{a} · {t}"), format!("{e} · {n}")]);
        self.earn(sum);
        match lot {
            Lot::Wear(_) => ["Satıldı. Kargoya biz veriyoruz.", "Sold. We'll post it for you."],
            Lot::Car(_) => ["Satıldı. Alıcı aracı yerinden aldı.", "Sold. The buyer has picked it up."],
        }
    }

    /// Moves parcels, refunds and bids along with the game's clock.
    pub fn run_mall(&mut self) {
        let now = self.hours();
        for o in &mut self.mall.orders {
            for l in o.lines.iter_mut().filter(|l| l.fate == Fate::New && o.stage == Stage::Open && worn(l.code)) {
                if self.me.closet.on.contains(&Some(l.code - CLOTHES)) {
                    l.fate = Fate::Used;
                }
            }
        }
        // What a courier is carrying to him waits for them, not for the clock.
        let carried = self.visit.as_ref().map_or(&[][..], |v| &v.orders);
        let next = self.mall.orders.iter().position(|o| o.stage == Stage::Packing && now >= o.sent || o.stage == Stage::Road && now >= o.due && !carried.contains(&o.no));
        if let Some(o) = next.and_then(|k| self.mall.orders.get_mut(k)) {
            o.stage = if now >= o.due { Stage::There } else { Stage::Road };
            let (who, no, branch) = (pair(front(o.store).name), o.number(), o.branch);
            let firm = FIRMS.get(o.firm).map_or("", |f| f.name);
            let door = self.world.hubs.iter().find(|h| h.0 == branch).map(|h| h.2);
            let body = match (o.stage, door) {
                (Stage::Road, _) => [format!("{no} yola çıktı. {firm} taşıyor."), format!("{no} is on its way with {firm}.")],
                (_, Some(_)) => [format!("{no} teslim noktasında seni bekliyor. Acelesi yok."), format!("{no} is waiting at the branch. No hurry.")],
                _ => [format!("{no} kapının içine bırakıldı. Eve uğradığında açarsın."), format!("{no} has been left inside your door. Open it whenever you're home.")],
            };
            self.receive(who, body, door);
        }
        if let Some(k) = self.mall.refunds.iter().position(|r| now >= r.0) {
            let sum = self.mall.refunds.remove(k).1;
            self.cell.why = Some(["İade".into(), "Refund".into()]);
            self.earn(sum);
        }
        if self.mall.told < self.day && self.hour >= ROUND - 1.0 {
            self.mall.told = self.day;
            let best = self.mall.liked.iter().copied().filter(|c| !self.holds(*c) && !self.coming(*c)).max_by_key(|c| cut(self.day, *c)).filter(|c| cut(self.day, *c) > 0);
            if let Some(c) = best {
                let (off, [t, e]) = (cut(self.day, c), name(c));
                let sum = price(self.day, c);
                let who = pair(front(if worn(c) { MANDAL } else { KERVAN }).name);
                self.receive(who, [format!("Favorindeki {t} bugün %{off} indirimli: ₺{sum}."), format!("{e} from your favourites is {off}% off today: ₺{sum}.")], None);
            }
        }
        self.run_ads(now);
    }
    fn run_ads(&mut self, now: f32) {
        let (cars, garage) = (&self.cars, &mut self.mall.garage);
        garage.retain(|o| cars.iter().any(|c| c.car.id == o.id && !c.car.dead()));
        let garage = &self.mall.garage;
        self.mall.ads.retain(|a| match a.lot {
            Lot::Wear(k) => self.me.closet.owned.at(k),
            Lot::Car(id) => garage.iter().any(|o| o.id == id),
        });
        for a in &mut self.mall.ads {
            a.bids.retain(|b| now - b.since < STANDS);
        }
        // People write during the day.
        let Some(k) = self.mall.ads.iter().position(|a| now >= a.next && a.bids.len() < 3).filter(|_| (8.0..22.5).contains(&self.hour)) else { return };
        let Some((lot, ask, level, top)) = self.mall.ads.get(k).map(|a| (a.lot, a.ask, a.level, a.top)) else { return };
        let (low, high) = [(0.94, 1.02), (0.86, 1.02), (0.74, 0.97)].at(level);
        let share = self.rng.range(low, high).min(1.0);
        let (who, sum) = (self.rng.below(PEOPLE.len()), fives(ask as f32 * share));
        let next = now + self.patience(level, top);
        if let Some(a) = self.mall.ads.get_mut(k) {
            a.next = next;
            a.bids.push(Bid { who, sum, since: now, firm: false });
        }
        let [t, e] = self.lot_name(lot);
        let p = person(who);
        self.receive(pair(front(RIHTIM).name), [format!("{p}, {t} ilanına ₺{sum} verdi."), format!("{p} offers ₺{sum} for your {e}.")], None);
    }

    /// Takes the goods out of the box; what he got hold of in the meantime is paid back.
    pub fn unpack(&mut self, no: u32) {
        let now = self.hours();
        let Some(o) = self.mall.orders.iter_mut().find(|o| o.no == no && o.stage == Stage::There) else { return };
        (o.stage, o.due) = (Stage::Open, now);
        let lines = o.lines.clone();
        let mut names: [Vec<String>; 2] = Default::default();
        for (k, l) in lines.iter().enumerate() {
            if self.holds(l.code) {
                self.mall.refunds.push((now, l.paid));
                if let Some(x) = self.mall.orders.iter_mut().find(|o| o.no == no).and_then(|o| o.lines.get_mut(k)) {
                    x.fate = Fate::Returned;
                }
                continue;
            }
            match ware(l.code) {
                Ware::Phone(k) => self.take_gadget(Buy::Handset(k)),
                Ware::Cover(k) => self.take_gadget(Buy::Cover(k + 1)),
                Ware::Quick => self.take_gadget(Buy::Quick),
                Ware::Bank => self.take_gadget(Buy::Bank),
                Ware::Disc => self.take_gadget(Buy::Disc),
                Ware::Clip(k) => self.take_gadget(Buy::Clip(k)),
                Ware::Part(k) => self.take_gadget(Buy::Fitting(k)),
                Ware::Gear(k) => self.take_gadget(Buy::Gear(k)),
                Ware::Cloth(k) => {
                    put(&mut self.drapes.owned, k, true);
                    self.put_up(Some(k));
                    true
                }
                Ware::Wear(k) => {
                    put(&mut self.me.closet.owned, k, true);
                    true
                }
            };
            let [t, e] = name(l.code);
            names[0].push(t);
            names[1].push(e);
        }
        audio::ui(Snd::Click);
        if !names[0].is_empty() {
            self.note(format!("{}: {}", tr("Paketten çıktı", "In the parcel"), tr(&names[0].join(", "), &names[1].join(", "))));
        }
    }
    /// Parcels on the doormat, newest on top.
    fn at_door(&self) -> Option<(Xf, Vec<&Order>)> {
        let r = self.room.as_ref().filter(|r| r.floor == 0 && self.homes.first() == Some(&r.building.id))?;
        let list: Vec<&Order> = self.mall.orders.iter().rev().filter(|o| o.stage == Stage::There && o.branch == 0).collect();
        (!list.is_empty()).then(|| (r.frame.then(Xf::yaw(0.3, r.entry + v3(-0.42, 0.0, 0.18))), list))
    }
    pub fn read_parcel(&mut self, key: &str, hit: bool) -> bool {
        if self.film.is_some() || self.script.is_some() && self.line.is_some() {
            return false;
        }
        let Some((no, title)) = self.at_door().filter(|d| (d.0.t - self.me.pos).xz().len() < 1.0).and_then(|d| d.1.last().map(|o| (o.no, front(o.store).name))) else { return false };
        self.prompt = Some(format!("{key}  {}: {}", tr("Paketi aç", "Open the parcel"), tr(title[0], title[1])));
        if hit {
            self.unpack(no);
        }
        true
    }
    pub fn draw_parcels(&self, out: &mut Vec<Object>) {
        let Some((xf, list)) = self.at_door() else { return };
        for (k, o) in list.iter().take(3).enumerate() {
            let bag = usize::from(o.store == MANDAL);
            let f = Xf::yaw(k as f32 * 0.4, v3(0.0, k as f32 * 0.2, 0.0));
            if let Some(m) = self.mall.parcels.get(bag) {
                out.push(Object { mesh: m.clone(), xf: xf.then(f), tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
        }
    }

    pub fn open_hub(&mut self) {
        let Some(b) = self.room.as_ref().map(|r| r.building) else { return };
        let item = |t: String, e: String, act: Buy| Item { name: [t, e], price: 0, act };
        let mut items: Vec<Item> = self
            .mall
            .orders
            .iter()
            .filter(|o| o.stage == Stage::There && o.branch == b.id)
            .map(|o| item(format!("{} numaralı paketi al", o.number()), format!("Collect parcel {}", o.number()), Buy::Collect(o.no)))
            .collect();
        if b.usage == Use::Mandal {
            items.push(item("Kıyafetleri dene".into(), "Try on clothes".into(), Buy::Browse));
        }
        if b.usage == Use::Rihtim {
            items.push(item("Bugün hangi araçlar var?".into(), "Which vehicles are in today?".into(), Buy::Advice));
            let sum = self.promotion();
            if sum > 0 {
                items.push(Item { price: sum, ..item("İlanlarımı öne çıkar".into(), "Move my listings to the top".into(), Buy::Promote) });
            }
        }
        let ready = items.iter().filter(|i| matches!(i.act, Buy::Collect(_))).count();
        items.push(item("Siparişlerim nerede?".into(), "Where are my orders?".into(), Buy::Track));
        let [t, e] = crate::game::usage_name(b.usage);
        self.shop = Some(Shop { usage: b.usage, title: Some(tr(t, e)), cursor: 0, items });
        audio::ui(Snd::Click);
        let bids: usize = self.mall.ads.iter().map(|a| a.bids.len()).sum();
        let said = match (ready, b.usage) {
            (1, _) => ["Hoş geldiniz. Paketiniz geldi, arkada duruyor.".into(), "Welcome. Your parcel is here, just behind me.".into()],
            (n, _) if n > 1 => [format!("Hoş geldiniz. {n} paketiniz bekliyor."), format!("Welcome. {n} parcels are waiting for you.")],
            (_, Use::Rihtim) if bids > 0 => {
                [format!("Selim Bey, ilanlarınıza {bids} teklif var. Uygulamadan bakabilirsiniz."), format!("Mr Karaca, you have {bids} bids on your listings. They're in the app.")]
            }
            (_, Use::Rihtim) => ["Buyurun. Alıyor musunuz, satıyor musunuz?".into(), "Come in. Are you buying or selling?".into()],
            (_, Use::Mandal) => ["Hoş geldiniz. Kabin sağda, istediğinizi deneyin.".into(), "Welcome. The fitting room is on the right, try on whatever you like.".into()],
            _ => ["Hoş geldiniz. Paket mi alacaksınız?".into(), "Welcome. Picking up a parcel?".into()],
        };
        self.clerk_says(said);
    }
    fn clerk_says(&mut self, text: [String; 2]) {
        self.speak_line(tr("Görevli", "Clerk").into(), text);
    }
    pub fn answer_hub(&mut self, act: Buy) {
        self.shop = None;
        match act {
            Buy::Collect(no) => {
                self.unpack(no);
                self.clerk_says(["Buyurun. İyi günlerde kullanın.".into(), "Here you are. Enjoy it.".into()]);
            }
            Buy::Advice => {
                let list = crate::suite::offers(self.day);
                let free: Vec<_> = list.iter().enumerate().filter(|(i, _)| self.mall.talk(self.day, VEHICLES + i) != Some(Talk::Bought)).collect();
                let named = |i: usize, o: &crate::suite::Offer| crate::lorry::title(o.kind, crate::lorry::Form::of(o.kind, self.offered(self.day, i, o.kind)));
                let least = free.iter().min_by_key(|(_, o)| o.price).map(|(i, o)| (named(*i, o), crate::suite::money(o.price)));
                let said = match least {
                    Some((n, sum)) => [
                        format!("Bugün {} araç var. En uygunu {n}, {sum}. Bir kere pazarlık payı olur.", free.len()),
                        format!("{} vehicles today. The cheapest is the {n} at {sum}. There's room to haggle once.", free.len()),
                    ],
                    None => ["Bugünkülerin hepsini siz aldınız. Yarın yenileri gelir.".into(), "You bought every one of today's. New ones come tomorrow.".into()],
                };
                self.clerk_says(said);
            }
            Buy::Promote => {
                let said = if self.promote() {
                    ["Tamam, ilanlarınız en üstte. Teklifler hızlanır.", "Done, your listings are at the top. Bids will come quicker."]
                } else {
                    ["Bakiyeniz yetmedi.", "Your balance is too low."]
                };
                self.clerk_says(said.map(String::from));
            }
            Buy::Browse => self.face_mirror(crate::mirror::Place::Tailor, self.me.pos, self.me.look.x + PI),
            _ => {
                let usage = self.room.as_ref().map(|r| r.building.usage);
                let store = [Use::Kervan, Use::Mandal, Use::Rihtim].iter().position(|u| Some(*u) == usage).unwrap_or(KERVAN);
                let here = |o: &&Order| o.store == store && !matches!(o.stage, Stage::Open | Stage::Void);
                let Some(o) = self.mall.orders.iter().rev().find(here) else {
                    self.clerk_says(["Yolda paketiniz görünmüyor.".into(), "I can't see any parcels on the way.".into()]);
                    return;
                };
                let s = format!("{}: {}.", o.number(), self.progress(o));
                self.clerk_says([s.clone(), s]);
            }
        }
    }
    /// Where an order stands, in words.
    pub fn progress(&self, o: &Order) -> String {
        let when = |h: f32| {
            let (d, t) = ((h / 24.0) as u32, h.rem_euclid(24.0));
            let day = match d.saturating_sub(self.day) {
                0 => tr("bugün", "today"),
                1 => tr("yarın", "tomorrow"),
                _ => tr("yakında", "soon"),
            };
            format!("{day} {:02}:{:02}", t as u32, (t.fract() * 60.0) as u32)
        };
        match o.stage {
            Stage::Packing => format!("{}, {}", tr("Hazırlanıyor", "Being packed"), when(o.due)),
            Stage::Road => format!("{}, {}", FIRMS.get(o.firm).map_or("", |f| f.name), when(o.due)),
            Stage::There if o.branch == 0 => tr("Evde, kapının içinde", "At home, inside the door").into(),
            Stage::There => tr("Teslim noktasında", "At the branch").into(),
            Stage::Open => tr("Teslim alındı", "Received").into(),
            Stage::Void => tr("İptal edildi", "Cancelled").into(),
        }
    }

    pub fn save_mall(&self, m: &mut BTreeMap<String, String>) {
        let a = &self.mall;
        let list = |v: &[usize]| v.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        m.insert("mall".into(), format!("{} {} {} {}", a.number, a.told, u8::from(a.branch), u8::from(a.fast)));
        m.insert("mall_basket".into(), list(&a.basket));
        m.insert("mall_rated".into(), a.rated.iter().map(|r| format!("{} {}", r.0, r.1)).collect::<Vec<_>>().join(" "));
        m.insert("mall_sold".into(), format!("{} {}", a.sold[0], a.sold[1]));
        m.insert("mall_sellers".into(), a.orders.iter().filter(|o| o.store == RIHTIM).map(|o| format!("{} {}", o.no, o.who)).collect::<Vec<_>>().join(" "));
        m.insert("mall_liked".into(), list(&a.liked));
        let orders = a.orders.iter().map(|o| {
            let lines = o.lines.iter().map(|l| format!(" {} {} {}", l.code, l.paid, l.fate as u8)).collect::<String>();
            format!("{} {} {} {} {} {} {} {}{lines}", o.no, o.store, o.stage as u8, o.sent, o.due, o.branch, o.firm, o.postage)
        });
        m.insert("mall_orders".into(), orders.collect::<Vec<_>>().join(";"));
        m.insert("mall_refunds".into(), a.refunds.iter().map(|r| format!("{} {}", r.0, r.1)).collect::<Vec<_>>().join(" "));
        m.insert("mall_talks".into(), a.talks.iter().map(|t| format!("{} {} {}", t.0, t.1, t.2 as u8)).collect::<Vec<_>>().join(" "));
        let mine: Vec<(&Own, &crate::agents::Unit)> = a.garage.iter().filter_map(|o| self.cars.iter().find(|c| c.car.id == o.id && !c.car.dead()).map(|c| (o, c))).collect();
        let garage = mine.iter().map(|(o, u)| {
            let c = &u.car;
            let [r, g, b, _] = c.tint;
            format!("{} {} {} {} {} {} {r} {g} {b} {} {} {} {}", u8::from(o.id == self.last_car), o.paid, c.kind, c.pos.x, c.pos.z, c.yaw, c.health, c.plate, c.mud, c.bed.form.index())
        });
        m.insert("mall_garage".into(), garage.collect::<Vec<_>>().join(";"));
        // Bidders who gave their last word and listings at the top are counted past the end of their lists.
        // A vehicle is written down by its place in the garage, since its number changes.
        let ads = a.ads.iter().filter_map(|x| {
            let (k, i) = match x.lot {
                Lot::Wear(k) => (0, k),
                Lot::Car(id) => (1, mine.iter().position(|o| o.0.id == id)?),
            };
            let bids = x.bids.iter().map(|b| format!(" {} {} {}", b.who + if b.firm { PEOPLE.len() } else { 0 }, b.sum, b.since)).collect::<String>();
            Some(format!("{k} {i} {} {} {}{bids}", x.ask, x.level + if x.top { LEVELS.len() } else { 0 }, x.next))
        });
        m.insert("mall_ads".into(), ads.collect::<Vec<_>>().join(";"));
    }
    pub fn load_mall(&mut self, m: &BTreeMap<String, String>) {
        let rows = |k: &str| -> Vec<Vec<f64>> {
            let all = m.get(k).map_or("", String::as_str);
            all.split(';').map(|r| r.split_whitespace().filter_map(|x| x.parse().ok()).collect::<Vec<f64>>()).filter(|r| !r.is_empty()).collect()
        };
        let row = |k: &str| rows(k).into_iter().next().unwrap_or_default();
        self.mall.fresh();
        let head = row("mall");
        if head.len() == 4 {
            (self.mall.number, self.mall.told) = (head.at(0) as u32, head.at(1) as u32);
            (self.mall.branch, self.mall.fast) = (head.at(2) > 0.5, head.at(3) > 0.5);
        }
        let codes = |k: &str| row(k).into_iter().map(|c| c as usize).filter(|c| (1..WARES).contains(c)).collect::<Vec<_>>();
        self.mall.basket = codes("mall_basket");
        self.mall.liked = codes("mall_liked");
        self.mall.rated = row("mall_rated").as_chunks::<2>().0.iter().map(|r| (r.at(0) as usize, (r.at(1) as u8).clamp(1, 5))).collect();
        self.mall.sold = std::array::from_fn(|k| row("mall_sold").at(k) as u32);
        let sellers = row("mall_sellers");
        self.mall.orders = rows("mall_orders")
            .into_iter()
            .filter(|r| r.len() >= 11)
            .map(|r| Order {
                no: r.at(0) as u32,
                store: (r.at(1) as usize).min(RIHTIM),
                stage: [Stage::Packing, Stage::Road, Stage::There, Stage::Open, Stage::Void].at((r.at(2) as usize).min(4)),
                sent: r.at(3) as f32,
                due: r.at(4) as f32,
                branch: r.at(5) as u32,
                firm: r.at(6) as usize,
                postage: r.at(7) as i64,
                who: sellers.as_chunks::<2>().0.iter().find(|s| s.at(0) == r.at(0)).map_or(0, |s| s.at(1) as usize),
                lines: r
                    .get(8..)
                    .unwrap_or_default()
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|l| Line { code: (l.at(0) as usize).clamp(1, WARES - 1), paid: l.at(1) as i64, fate: [Fate::New, Fate::Used, Fate::Returned].at((l.at(2) as usize).min(2)) })
                    .collect(),
            })
            .collect();
        self.mall.refunds = row("mall_refunds").as_chunks::<2>().0.iter().map(|r| (r.at(0) as f32, r.at(1) as i64)).collect();
        self.mall.talks = row("mall_talks").as_chunks::<3>().0.iter().map(|t| (t.at(0) as u32, t.at(1) as usize, [Talk::Agreed, Talk::Refused, Talk::Bought].at((t.at(2) as usize).min(2)))).collect();
        for r in rows("mall_garage").into_iter().filter(|r| matches!(r.len(), 10 | 12 | 13) && (r.at(2) as usize) < cars::COUNT) {
            let f = |i: usize| r.at(i) as f32;
            if r.at(0) > 0.5 && self.last_car != 0 {
                self.mall.garage.push(Own { id: self.last_car, paid: r.at(1) as i64 });
                continue;
            }
            let i = self.add_car(r.at(2) as usize, v3(f(3), 0.0, f(4)), f(5), Role::Loose, 1);
            if let Some(u) = self.cars.get_mut(i) {
                u.touched = true;
                (u.car.health, u.car.livery) = (f(9), 0);
                u.car.tint = [f(6), f(7), f(8), 0.86];
                if let Some(k) = r.get(12) {
                    u.car.bed = crate::lorry::Bed::new(crate::lorry::Form::from_index(*k as usize));
                }
                if r.len() >= 12 {
                    (u.car.plate, u.car.mud) = (r.at(10) as u32, f(11));
                }
                self.mall.garage.push(Own { id: u.car.id, paid: r.at(1) as i64 });
            }
        }
        for r in rows("mall_ads").into_iter().filter(|r| r.len() >= 5) {
            let i = r.at(1) as usize;
            let lot = if r.at(0) < 0.5 { Some(Lot::Wear(i)) } else { self.mall.garage.get(i).map(|o| Lot::Car(o.id)) };
            let bids = r
                .get(5..)
                .unwrap_or_default()
                .as_chunks::<3>()
                .0
                .iter()
                .map(|b| (b.at(0) as usize, b.at(1) as i64, b.at(2) as f32))
                .map(|(who, sum, since)| Bid { who: who % PEOPLE.len(), sum, since, firm: who >= PEOPLE.len() })
                .collect();
            self.mall.ads.extend(lot.map(|lot| Ad { lot, ask: r.at(2) as i64, level: r.at(3) as usize % LEVELS.len(), top: r.at(3) as usize >= LEVELS.len(), next: r.at(4) as f32, bids }));
        }
        // A flat bought before the branch opened there is bought back.
        let w = self.world.clone();
        let taken = |id: &u32| w.hubs.iter().any(|h| h.0 == *id);
        self.me.money += self.homes.iter().filter(|id| taken(id)).map(|id| crate::game::flat_price(*id)).sum::<i64>();
        self.homes.retain(|id| !taken(id));
    }
    /// An order from the basket to the doormat, a return and a sale, told line by line.
    #[cfg(feature = "probe")]
    pub fn probe_mall(&mut self) {
        self.family_flat();
        self.hour = 9.0;
        self.me.money = 90000;
        let shirt = CLOTHES + 12;
        for d in [
            Deal::Basket(1),
            Deal::Basket(POWER),
            Deal::Like(shirt),
            Deal::Pay(KERVAN),
            Deal::Basket(shirt),
            Deal::Fast(true),
            Deal::Pay(MANDAL),
            Deal::Take(1),
            Deal::Ride(0),
            Deal::Post(Lot::Wear(3), 0),
        ] {
            let said = self.trade(d);
            println!("  {d:?}: {:?} money {}", said.map(|s| s[1]), self.me.money);
        }
        let car = Lot::Car(self.last_car);
        println!("  car worth {:?}", self.worth(car));
        self.trade(Deal::Post(car, 1));
        for step in 0..60 {
            self.hour += 1.0;
            if self.hour >= 24.0 {
                self.hour -= 24.0;
                self.day += 1;
            }
            for _ in 0..4 {
                self.run_mall();
            }
            if step == 30 {
                let mut m = BTreeMap::new();
                self.save_mall(&mut m);
                self.load_mall(&m);
                let mut n = BTreeMap::new();
                self.save_mall(&mut n);
                println!("  saved and loaded alike: {}", m == n);
            }
        }
        for t in self.cell.inbox.iter().rev() {
            println!("  {} {}", t.stamp, t.body[1]);
        }
        let there: Vec<u32> = self.mall.orders.iter().filter(|o| o.stage == Stage::There).map(|o| o.no).collect();
        for no in there {
            self.unpack(no);
        }
        println!("  standing {:?}", self.standing());
        println!("  model {} quick {} shirt {}", self.pocket.model, self.pocket.quick, self.holds(shirt));
        if let Some(no) = self.mall.orders.iter().find(|o| o.store == MANDAL).map(|o| o.no) {
            println!("  return: {:?} shirt {}", self.trade(Deal::Return(no, 0)).map(|s| s[1]), self.holds(shirt));
        }
        println!("  top: {} money {}", self.promote(), self.me.money);
        for (k, b) in self.mall.ads.iter().enumerate().flat_map(|(k, a)| (0..a.bids.len()).rev().map(move |b| (k, b))).collect::<Vec<_>>() {
            println!("  counter: {:?}", self.trade(Deal::Counter(k, b)).map(|s| s[1]));
        }
        println!("  rated: {:?}", self.trade(Deal::Rate(1, 4)).map(|s| s[1]));
        while let Some(k) = self.mall.ads.iter().position(|a| !a.bids.is_empty()) {
            println!("  sale: {:?} money {}", self.trade(Deal::Accept(k, 0)).map(|s| s[1]), self.me.money);
        }
    }
    /// Stands him in front of three parcels inside his own door.
    #[cfg(feature = "probe")]
    pub fn probe_parcels(&mut self) {
        self.probe_doormat();
        for (store, code) in [(KERVAN, 2), (MANDAL, CLOTHES + 12)] {
            self.mall.number += 1;
            let line = Line { code, paid: 100, fate: Fate::New };
            self.mall.orders.push(Order { no: self.mall.number, store, stage: Stage::There, sent: 0.0, due: 0.0, branch: 0, firm: 0, postage: 0, who: 0, lines: vec![line] });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_ware_is_on_one_shelf() {
        let shelved: Vec<usize> = AISLES.iter().enumerate().flat_map(|(s, a)| (0..a.len()).flat_map(move |k| aisle(s, k))).collect();
        assert_eq!(shelved.len(), WARES - 1);
        for c in 1..WARES {
            assert_eq!(shelved.iter().filter(|x| **x == c).count(), 1, "{c}");
            assert!(list_price(c) > 0 && name(c).iter().all(|n| !n.is_empty()), "{c}");
        }
    }
    #[test]
    fn offers_are_real_but_not_everyday() {
        for c in 1..WARES {
            let off = (1..=60).filter(|d| cut(*d, c) > 0).count();
            assert!((3..40).contains(&off), "{c} {off}");
            assert!((1..=60).all(|d| price(d, c) <= list_price(c) && price(d, c) > 0));
        }
    }
    #[test]
    fn finds_are_cheaper_than_new_and_differ() {
        for d in 1..200 {
            let f = finds(d);
            assert_eq!(f.len(), FINDS);
            for (i, x) in f.iter().enumerate() {
                assert!(x.code > 0 && x.price < list_price(x.code), "{d} {}", x.code);
                assert!(f.iter().skip(i + 1).all(|y| y.code != x.code));
            }
        }
    }
    /// Buying as cheaply as possible and selling as dearly as possible must never pay.
    #[test]
    fn trading_with_oneself_loses_money() {
        let dearest = |worth: i64| (worth * LEVELS[2].1 / 500).max(1) * 5;
        let haggled = |asked: i64| (asked * 88 / 500).max(1) * 5;
        for d in 1..400 {
            for f in finds(d).iter().filter(|f| worn(f.code)) {
                let back = dearest(list_price(f.code) * WORN_OUT / 100);
                assert!(back < haggled(f.price) + POSTAGE, "{d} {:?}", name(f.code));
            }
            for o in crate::suite::offers(d) {
                let paid = haggled(o.price);
                assert!(dearest((paid as f32 * RESALE) as i64) < paid, "{d} {paid}");
            }
        }
        for c in CLOTHES..HOME {
            assert!((1..400).all(|d| dearest(list_price(c) * WORN_OUT / 100) < price(d, c)), "{c}");
        }
    }
    /// A parcel round pays about 250: small things are an errand away, the best phone a few days.
    #[test]
    fn prices_fit_what_work_pays() {
        let round = (FIRMS[0].base as f32 + FIRMS[0].rate * (FIRMS[0].reach[0] + FIRMS[0].reach[1]) * 0.5) as i64;
        for c in 1..WARES {
            assert!(list_price(c) <= round * 5, "{c} {} {round}", list_price(c));
        }
        assert!(POSTAGE + EXPRESS < round / 5);
    }
    #[test]
    fn halfway_lies_between() {
        for (ask, bid) in [(100, 80), (15560, 14000), (15, 15), (40, 35)] {
            assert!((bid..=ask).contains(&middle(ask, bid)));
        }
    }
    #[test]
    fn every_city_has_all_branches() {
        let w = World::generate();
        let cities = w.places.iter().filter(|p| p.kind == Kind::City).count();
        for u in [Use::Kervan, Use::Mandal, Use::Rihtim] {
            assert_eq!(w.hubs.iter().filter(|h| h.1 == u).count(), cities);
        }
        for (id, u, at) in &w.hubs {
            let (i, j) = World::cell_of(*at);
            let found = (-2..=2).flat_map(|y| (-2..=2).map(move |x| (x, y))).flat_map(|(x, y)| city::buildings(&w, (i + x, j + y))).find(|b| b.id == *id);
            assert!(found.is_some_and(|b| b.usage == *u), "{id}");
            assert!(w.posts.iter().all(|p| p.0 != *id) && w.offices.iter().all(|o| o.0 != *id));
        }
    }
}
