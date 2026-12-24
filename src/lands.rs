//! The four lands around the first country: their coasts and hills, who lives there, and the motorways, bridges and tunnels that join them.
use crate::farm;
use crate::math::*;
use crate::roadbook::Roadbook;
use crate::world::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

pub const EAST: u8 = 1;
pub const NORTH: u8 = 2;
pub const SOUTH: u8 = 3;
pub const WEST: u8 = 4;

struct Land {
    id: u8,
    /// Roughly where its city stands.
    heart: (i32, i32),
    city: &'static str,
    radius: f32,
    towns: &'static [&'static str],
    villages: &'static [&'static str],
}
const LANDS: [Land; 4] = [
    Land {
        id: EAST,
        heart: (632, 246),
        city: "Harmankent",
        radius: 31.0,
        towns: &["Siloyanı", "Başakpınar", "Tekerova", "Akambar", "Düzova", "Kantarlı", "Sarıharman", "Kervansaray"],
        villages: &["Değirmenönü", "Buğdaylı Han", "Ayçiçeği", "Gündöndü", "Kağnıyolu", "Tınazlı", "Yabalı", "Orakçı", "Dövenli", "Samanpazarı", "Leylekli Köy", "Boztarla", "Kuyubaşı", "Nadaslı"],
    },
    Land {
        id: NORTH,
        heart: (262, -128),
        city: "Çamdoruk",
        radius: 23.0,
        towns: &["Kerestelik", "Sisligeçit", "Karayayla", "Ladinli", "Buzluca", "Aksırt"],
        villages: &[
            "Tomruk Deresi",
            "Göknarlı",
            "Kuzyaka",
            "Ayıpınarı",
            "Çığlık",
            "Oluklu",
            "Mantarlı",
            "Karcı Yaylası",
            "Yukarı Ladin",
            "Taşoluk Yaylası",
            "Kestaneboğaz",
            "Dumanlıtepe",
            "Eğreltili",
        ],
    },
    Land {
        id: SOUTH,
        heart: (262, 634),
        city: "Mirasol",
        radius: 21.0,
        towns: &["Ağlıkoy", "Santa Lira", "Mercanlı", "Dalyanönü", "Süngerci"],
        villages: &["Yengeçli", "Palamut Koyu", "Isla Bruna", "Kaptanlar", "Deniz Kestanesi", "Sakızcı", "Çapaburnu", "Porto Vela", "Kefalli"],
    },
    Land {
        id: WEST,
        heart: (-126, 268),
        city: "Valdara",
        radius: 26.0,
        towns: &["Bağbozumu", "Şırahane", "Mahzenli", "Zeytinhisar", "Asmaköy", "Küpçüler", "Salkımtepe"],
        villages: &["Koruklu", "Vernata", "Fıçıcı", "Yağhane", "Sütunbaşı", "Delicelik", "Montalba", "Kemeraltı Köyü", "Üzümlü Dere", "Taşmahzen", "Olivera", "Kuruçeşme Hanı", "Sarmaşıklı"],
    },
];
/// Things to find in the new lands, by kind, in the order of the first country's.
pub const SIGHTS: [(Kind, &[&str]); 6] = [
    (
        Kind::Wind,
        &[
            "Harman Yeli Santrali",
            "Bozkır Santrali",
            "Yayla Sırtı Santrali",
            "Kuzey Rüzgârı Santrali",
            "Adalar Santrali",
            "Bağtepe Santrali",
            "Çifte Kanat Santrali",
            "Akpervane Santrali",
            "Sırtlan Beli Santrali",
        ],
    ),
    (Kind::Mast, &["Kuzey Zirvesi Vericisi", "Ladin Vericisi", "Çamdoruk Vericisi", "Kartalgözü Vericisi", "Buzluca Vericisi", "Bağtepe Vericisi", "Uzak Ada Vericisi", "Sis Vericisi"]),
    (Kind::Castle, &["Geçit Kalesi", "Ladin Burcu", "Korsan Kalesi", "Valdara Hisarı", "Yel Kalesi", "Deniz Kapısı Kalesi", "Boğazkesen Burcu", "Karakule", "Kervan Hisarı"]),
    (Kind::Ruins, &["Eski Valdara", "Akmermer", "Batık Liman", "Kırksütun", "Bağ Tapınağı", "Arkadya Yıkıntıları", "Taşyol Kenti", "Üç Tiyatro", "Ada Manastırı"]),
    (Kind::Camp, &["Ladin Kampı", "Yayla Ateşi Kampı", "Fener Altı Kampı", "Mercan Kampı", "Göçebe Kampı", "Samanyolu Kampı", "Bağ Arası Kampı", "Derin Koy Kampı", "Taşköprü Kampı"]),
    (Kind::Glasshouse, &["Altınbaşak Seraları", "Ova Seraları", "Adalar Seraları", "Bağyanı Seraları", "Uzun Yaz Seraları", "Yeşilcam Seraları", "Doğu Seraları", "Kuyubaşı Seraları"]),
];
pub const STOPS: [&str; 20] = [
    "Silo Altı Tesisleri",
    "Ova Molası",
    "Yarıyol Tesisleri",
    "Sarı Tarla Molası",
    "Uzunyol Dinlenme",
    "Tünel Ağzı Tesisleri",
    "Ladin Molası",
    "Yayla Sofrası",
    "Geçit Tesisleri",
    "Kar Molası",
    "Martı Sofrası",
    "Koy Üstü Tesisleri",
    "Balıkçı Molası",
    "Köprü Ayağı Tesisleri",
    "Bağ Molası",
    "Zeytindalı Tesisleri",
    "Asma Altı Dinlenme",
    "Şıra Molası",
    "Taş Kemer Tesisleri",
    "Son Benzin Molası",
];
/// Owner numbers of the settlements here; those of the first country end below them.
const TOWNS: u8 = TOWN + 14;

/// Steepest grade of a motorway and of a country road.
const GRADE: [f32; 2] = [0.05, 0.085];
/// Beyond these the road leaves the ground: on piers above it, or through the mountain.
const PIERS: f32 = 6.0;
const BORE: f32 = 11.0;

/// A stretch of road that leaves the ground.
pub struct Span {
    /// The node it starts from and its direction there.
    pub from: (usize, usize),
    pub class: u8,
    pub pts: Vec<V2>,
    /// Height of the road at either end.
    pub h: [f32; 2],
    pub half: f32,
    pub bore: bool,
    /// Which ends stand on the ground.
    pub land: [bool; 2],
    len: f32,
}
impl Span {
    /// Under the hill from one end to the other.
    pub fn deep(&self) -> bool {
        self.bore && !self.land.iter().any(|l| *l)
    }
    /// Distance from the middle of the road, height there, and the way along.
    pub fn at(&self, p: V2) -> (f32, f32, V2) {
        let mut best = (f32::MAX, 0.0, V2::default());
        let mut run = 0.0;
        for (a, b) in self.pts.iter().zip(self.pts.iter().skip(1)) {
            let d = *b - *a;
            let l = d.len().max(1e-3);
            let t = ((p - *a).dot(d) / (l * l)).clamp(0.0, 1.0);
            let far = (p - *a - d * t).len();
            if far < best.0 {
                best = (far, run + l * t, d * (1.0 / l));
            }
            run += l;
        }
        (best.0, lerp(self.h[0], self.h[1], best.1 / self.len.max(1e-3)), best.2)
    }
}
/// Where the road is when it is not on the ground.
#[derive(Clone, Copy)]
pub struct Deck {
    pub y: f32,
    pub along: V2,
    pub grade: f32,
    bore: bool,
}
impl Deck {
    /// Whether something at height `y` is on this road rather than under the bridge or on the hill above.
    pub fn holds(&self, y: f32) -> bool {
        if self.bore { y < self.y + 7.0 } else { y > self.y - 2.6 }
    }
}
#[derive(Default)]
pub struct Spans {
    pub list: Vec<Span>,
    /// Which of them come near a cell, and a quick answer for the many cells without any.
    near: HashMap<usize, Vec<u32>>,
    any: Vec<bool>,
}
impl Spans {
    pub fn of(&self, c: (i32, i32), from: usize, dir: usize) -> Option<&Span> {
        self.near(c).find(|s| s.from == (from, dir))
    }
    pub fn bores(&self) -> impl Iterator<Item = (usize, &Span)> {
        self.list.iter().enumerate().filter(|s| s.1.bore)
    }
    pub fn near(&self, c: (i32, i32)) -> impl Iterator<Item = &Span> {
        let k = ci(c.0, c.1);
        let list = if self.any.at(k) { self.near.get(&k) } else { None };
        list.into_iter().flatten().filter_map(|i| self.list.get(*i as usize))
    }
}

/// Working memory of the road builder, kept between roads.
pub struct Survey {
    cost: Vec<f32>,
    prev: Vec<(u32, u8)>,
    turn: Vec<u16>,
    now: u16,
    pub book: Roadbook,
}
impl Survey {
    pub fn new(book: Roadbook) -> Self {
        Self { cost: vec![0.0; M * M], prev: vec![(0, 0); M * M], turn: vec![0; M * M], now: 0, book }
    }
    pub fn start(&mut self) {
        self.now += 1;
    }
    pub fn cost(&self, n: usize) -> f32 {
        if self.turn.at(n) == self.now { self.cost.at(n) } else { f32::MAX }
    }
    pub fn set(&mut self, n: usize, cost: f32, from: usize, code: u8) {
        put(&mut self.turn, n, self.now);
        put(&mut self.cost, n, cost);
        put(&mut self.prev, n, (from as u32, code));
    }
    pub fn prev(&self, n: usize) -> (usize, u8) {
        let p = self.prev.at(n);
        (p.0 as usize, p.1)
    }
}

impl World {
    /// Raises the new lands out of the sea and settles them; nothing of the first country moves but where a new road meets it.
    pub fn expand(&mut self, s: &mut Survey) {
        self.rise();
        let old = self.reached();
        let before = self.roads();
        let mut used: Vec<(i32, i32)> = Vec::new();
        for (k, l) in LANDS.iter().enumerate() {
            let c = self.seat(l);
            self.flatten(c, l.radius + 8.0, if l.id == NORTH { 0.6 } else { 0.94 });
            self.town(c, l.radius, 4 + k as u8);
            self.places.push(Place { name: l.city, kind: Kind::City, node: c, radius: l.radius * CELL });
            used.push(c);
        }
        let mut no = 0;
        for l in &LANDS {
            for name in l.towns {
                let Some(c) = self.clearing(l, &used, 58.0, SEED + 700 + no) else { continue };
                self.flatten(c, 5.0, 0.9);
                self.town(c, 4.7, TOWNS + no as u8);
                self.places.push(Place { name, kind: Kind::Town, node: c, radius: 340.0 });
                used.push(c);
                no += 1;
            }
        }
        let mut no = 0;
        for l in &LANDS {
            for name in l.villages {
                let Some(c) = self.clearing(l, &used, 36.0, SEED + 800 + no) else { continue };
                self.flatten(c, 4.0, 0.7);
                self.hamlet(c, SEED + 800 + no, HAMLETS + no as u8);
                self.places.push(Place { name, kind: Kind::Village, node: c, radius: 260.0 });
                used.push(c);
                no += 1;
            }
        }
        self.motorways(s, &old);
        self.byways(s);
        self.landings(s);
        self.ease(&before);
        self.roughen();
        let more: Vec<_> = [Kind::Village, Kind::Town].into_iter().flat_map(|k| farm::lay_out(self, |p| p.kind == k && self.land_of(p.node) > 0)).collect();
        self.farms.extend(more);
        self.sights(s, true);
        self.stops(true);
        self.roughen();
        self.span();
    }
    /// The land around a point, none in the first country.
    pub fn land_at(&self, p: V2) -> u8 {
        let (i, j) = World::cell_of(p);
        self.land.at(ci(i, j))
    }
    /// How sunburnt the grass is, and how much snow lies on it.
    pub fn climate(&self, p: V2, h: f32) -> [f32; 2] {
        let patch = noise(p.x * 0.0021, p.y * 0.0021, SEED + 830, 0);
        match self.land_at(p) {
            EAST => [0.5 + patch * 0.5, 0.0],
            SOUTH => [0.25 + patch * 0.3, 0.0],
            WEST => [0.1 + patch * 0.35, 0.0],
            NORTH => [0.0, smooth(300.0, 400.0, h + patch * 90.0)],
            _ => [0.0; 2],
        }
    }
    pub fn land_of(&self, c: (i32, i32)) -> u8 {
        self.land.at(ci(c.0, c.1))
    }

    /// How many cells each node lies from the first country.
    fn offshore(&self) -> Vec<f32> {
        let mut d: Vec<f32> = self.h.iter().map(|h| if *h > 0.0 { 0.0 } else { 1e6 }).collect();
        let span = |back: bool| (LO..=HI).map(move |k| if back { HI + LO - k } else { k });
        for back in [false, true] {
            let s = if back { 1 } else { -1 };
            for j in span(back) {
                for i in span(back) {
                    let mut best = d.at(ni(i, j));
                    for (a, b, l) in [(s, 0, 1.0), (0, s, 1.0), (s, s, 1.414), (-s, s, 1.414)] {
                        if (LO..=HI).contains(&(i + a)) && (LO..=HI).contains(&(j + b)) {
                            best = best.min(d.at(ni(i + a, j + b)) + l);
                        }
                    }
                    put(&mut d, ni(i, j), best);
                }
            }
        }
        d
    }
    fn rise(&mut self) {
        let far = self.offshore();
        let mut whose = vec![0u8; M * M];
        let work = std::sync::Mutex::new(self.h.chunks_mut(M).zip(whose.chunks_mut(M)).enumerate().collect::<Vec<_>>());
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    while let Some((j, (row, whose))) = work.lock().ok().and_then(|mut l| l.pop()) {
                        for (i, (out, whose)) in row.iter_mut().zip(whose).enumerate() {
                            let (i, j) = (i as i32 + LO, j as i32 + LO);
                            let d = far.at(ni(i, j));
                            if d > 0.0 {
                                let (h, id) = relief(i, j, d);
                                *out = out.max(h);
                                *whose = if *out > -4.0 { id } else { 0 };
                            }
                        }
                    }
                });
            }
        });
        for (i, j) in cells() {
            put(&mut self.land, ci(i, j), whose.at(ni(i, j)));
        }
    }
    /// The best ground for a land's city near where it belongs.
    fn seat(&self, l: &Land) -> (i32, i32) {
        let mut best = (f32::MIN, l.heart);
        for b in (-44..=44).step_by(4) {
            for a in (-44..=44).step_by(4) {
                let (i, j) = (l.heart.0 + a, l.heart.1 + b);
                let (mut wet, mut steep) = (0.0, 0.0);
                for (p, q) in (-4..=4).flat_map(|q| (-4..=4).map(move |p| (i + p * 5, j + q * 5))) {
                    wet += f32::from(self.h.at(ni(p, q)) < 0.5) / 81.0;
                    steep += self.slope(p, q) / 81.0;
                }
                let shore = if l.id == SOUTH { (wet - 0.2f32).abs() } else { wet };
                let s = -shore * 6.0 - steep * 11.0 - v2(a as f32, b as f32).len() * 0.006;
                if s > best.0 && self.h.at(ni(i, j)) > 2.0 {
                    best = (s, (i, j));
                }
            }
        }
        best.1
    }
    /// Room for a settlement: level, dry and away from the others.
    fn clearing(&self, l: &Land, used: &[(i32, i32)], gap: f32, seed: u32) -> Option<(i32, i32)> {
        let mut rng = Rng::new(seed);
        let mut best = (-9.0, None);
        for _ in 0..900 {
            let c = (LO + 20 + rng.below((HI - LO) as usize - 40) as i32, LO + 20 + rng.below((HI - LO) as usize - 40) as i32);
            let h = self.h.at(ni(c.0, c.1));
            if self.land_of(c) != l.id || !(4.0..460.0).contains(&h) || self.owner.at(ci(c.0, c.1)) > 0 {
                continue;
            }
            let near = used.iter().map(|a| v2((a.0 - c.0) as f32, (a.1 - c.1) as f32).len()).fold(f32::MAX, f32::min);
            let dry = (-1..=1).all(|b| (-1..=1).all(|a| self.h.at(ni(c.0 + a * 4, c.1 + b * 4)) > 1.0));
            let s = rng.f() * 0.3 - self.slope(c.0, c.1) * 6.0 - (gap - near).max(0.0) * 0.14 - f32::from(!dry) * 1.5;
            if s > best.0 && near > 20.0 {
                best = (s, Some(c));
            }
        }
        best.1
    }

    /// Joins each new city to the first country and to its neighbours round the ring.
    fn motorways(&mut self, s: &mut Survey, old: &[bool]) {
        let cities: Vec<usize> = LANDS.iter().filter_map(|l| self.places.iter().find(|p| p.name == l.city)).map(|p| ni(p.node.0, p.node.1)).collect();
        // Only open country roads are met, so no street or house of the old towns changes its shape.
        let open: Vec<bool> = (0..M * M).map(|n| old.at(n) && !self.node_urban(n) && self.neighbours(n).all(|e| e.3 >= COUNTRY)).collect();
        for c in &cities {
            if let Some(to) = nearest(*c, &open) {
                self.lay(s, *c, to, HIGHWAY, &open);
            }
        }
        for (a, b) in [(0, 1), (1, 3), (3, 2), (2, 0)] {
            self.lay(s, cities.at(a), cities.at(b), HIGHWAY, &[]);
        }
    }
    /// Country roads: every settlement to the nearest road there is, then a few ways round.
    fn byways(&mut self, s: &mut Survey) {
        let mut joined = self.reached();
        let mut rest: Vec<usize> = self.places.iter().filter(|p| self.land_of(p.node) > 0 && matches!(p.kind, Kind::Town | Kind::Village)).map(|p| ni(p.node.0, p.node.1)).collect();
        let all = rest.clone();
        let mut near: Vec<(f32, usize)> = rest.iter().map(|n| nearest(*n, &joined).map_or((f32::MAX, 0), |m| (gap(*n, m), m))).collect();
        while let Some(k) = (0..rest.len()).min_by(|a, b| near.at(*a).0.total_cmp(&near.at(*b).0)) {
            let (n, (_, to)) = (rest.swap_remove(k), near.swap_remove(k));
            self.lay(s, n, to, COUNTRY, &joined);
            // Whatever this road reached can be met by the next.
            let mut todo = vec![n];
            while let Some(m) = todo.pop() {
                if !std::mem::replace(joined.get_mut(m).unwrap_or(&mut false), true) {
                    todo.extend(self.neighbours(m).map(|e| e.0));
                    for (r, b) in rest.iter().zip(&mut near) {
                        if gap(*r, m) < b.0 {
                            *b = (gap(*r, m), m);
                        }
                    }
                }
            }
        }
        for (k, a) in all.iter().enumerate() {
            let far = |b: &usize| gap(*a, *b);
            if let Some(b) = all.iter().skip(k + 1).filter(|b| (34.0..95.0).contains(&far(b))).min_by(|x, y| far(x).total_cmp(&far(y))) {
                self.lay(s, *a, *b, COUNTRY, &[]);
            }
        }
    }

    /// Height of the road at a node.
    fn road_h(&self, n: usize) -> f32 {
        self.decks.get(&n).copied().unwrap_or_else(|| self.h.at(n))
    }
    /// Lays a road with a grade cars can climb; it bridges water and valleys and goes through mountains where it must.
    pub fn lay(&mut self, s: &mut Survey, from: usize, to: usize, class: u8, ends: &[bool]) {
        let Some(way) = self.survey(s, from, to, class, ends) else { return };
        let had: Vec<bool> = way.iter().map(|(n, _)| self.neighbours(*n).next().is_some()).collect();
        for w in way.windows(2) {
            let ((p, _), (n, code)) = (w.at(0), w.at(1));
            let owner = if code & 8 == 0 { p } else { n };
            let urban = self.node_urban(n) && self.node_urban(p);
            // Roads of the first country stay what they are.
            let mine = [p, n].iter().any(|m| self.decks.contains_key(m) || self.land_of(node_ij(*m)) > 0);
            if let Some(e) = self.road.get_mut(owner).and_then(|r| r.get_mut(usize::from(code & 7))).filter(|e| mine || **e == 0) {
                *e = if urban { (*e).max(if class == HIGHWAY { AVENUE } else { STREET }) } else { (*e).max(class) };
            }
        }
        let y = self.profile(&way, &had, GRADE.at(usize::from(class != HIGHWAY)));
        for (((n, _), y), had) in way.iter().zip(y).zip(had) {
            if had {
                continue;
            }
            let h = self.h.at(*n);
            if h < 0.8 || y - h > PIERS || h - y > BORE {
                self.decks.insert(*n, y);
            } else {
                put(&mut self.h, *n, y);
            }
        }
    }
    fn survey(&self, s: &mut Survey, from: usize, to: usize, class: u8, ends: &[bool]) -> Option<Vec<(usize, u8)>> {
        let ask = [from, to, usize::from(class)];
        if let Some(known) = s.book.recall(ask) {
            return Some(unpack(&known)).filter(|w| !w.is_empty());
        }
        let way = self.search(s, from, to, class, ends);
        s.book.note(ask, &pack(way.as_deref().unwrap_or_default()));
        way
    }
    fn search(&self, s: &mut Survey, from: usize, to: usize, class: u8, ends: &[bool]) -> Option<Vec<(usize, u8)>> {
        let mut to = to;
        let goal = to;
        let fast = class == HIGHWAY;
        // New road costs more than this, so only ways along old ones may be a little longer than they could be.
        let guess = |n: usize| gap(n, goal) * 12.0;
        // Nodes no new road may touch: fields, and decks in the air or under a hill.
        let mut shut = vec![false; M * M];
        for n in self.fields().into_iter().chain(self.decks.keys().copied()) {
            put(&mut shut, n, true);
        }
        s.start();
        s.set(from, 0.0, from, 255);
        let mut heap = BinaryHeap::from([(Reverse((guess(from) * 16.0) as u32), from)]);
        let mut found = false;
        while let Some((_, n)) = heap.pop() {
            if n == goal || ends.get(n) == Some(&true) && !self.decks.contains_key(&n) {
                (to, found) = (n, true);
                break;
            }
            let (i, j) = node_ij(n);
            let (here, so_far, came) = (self.h.at(n), s.cost(n), s.prev(n).1);
            let (urban, high) = (self.node_urban(n), self.decks.contains_key(&n));
            for (d, (dx, dy)) in DIRS.into_iter().enumerate() {
                for sg in [1, -1] {
                    let (a, b) = (i + dx * sg, j + dy * sg);
                    if a < LO + 5 || b < LO + 5 || a > HI - 5 || b > HI - 5 {
                        continue;
                    }
                    let m = ni(a, b);
                    let owner = if sg == 1 { n } else { m };
                    let have = self.road.get(owner).map_or(0, |r| r.at(d));
                    let zone = self.zone.at(ci(a, b));
                    let h = self.h.at(m);
                    let slant = d > 1;
                    if have == 0 {
                        let solid = matches!(zone, Zone::Airfield | Zone::Prison | Zone::Yard | Zone::Turf) && m != goal;
                        if solid || shut.at(m) || high || slant && (urban || self.node_urban(m)) {
                            continue;
                        }
                    }
                    if slant && have == 0 {
                        let (o, dd) = if d == 2 { (ni(i.min(a) + 1, j.min(b)), 3) } else { (ni(i.min(a), j.min(b)), 2) };
                        if self.road.get(o).map_or(0, |r| r.at(dd)) > 0 {
                            continue;
                        }
                    }
                    let l = if slant { 1.414 } else { 1.0 };
                    let grade = (h - here).abs() / (CELL * l);
                    let mut step = l * (12.0 + if fast { (grade * 210.0).min(56.0) } else { grade * 330.0 + (grade - 0.12).max(0.0) * 900.0 });
                    let old = h > 0.0 && self.land.at(ci(a, b)) == 0;
                    if have > 0 {
                        // A motorway goes round the first country, not through it.
                        step = l * if fast && old && ends.is_empty() {
                            60.0
                        } else if have >= AVENUE {
                            9.0
                        } else {
                            11.0
                        };
                    } else {
                        if h < 1.5 {
                            step += l * if fast { 34.0 } else { 120.0 };
                        }
                        // The first country keeps its ground wherever there is another way.
                        if old {
                            step += l * 26.0;
                        }
                        if fast && zone.paved() {
                            step += 20.0;
                        }
                    }
                    let code = d as u8 | if sg == 1 { 0 } else { 8 };
                    if came != 255 && came != code {
                        step += if fast { 7.0 } else { 2.5 };
                    }
                    let c = so_far + step;
                    if c < s.cost(m) {
                        s.set(m, c, n, code);
                        heap.push((Reverse(((c + guess(m)) * 16.0) as u32), m));
                    }
                }
            }
        }
        if !found {
            return None;
        }
        let mut way = Vec::new();
        let mut n = to;
        while n != from {
            let (p, code) = s.prev(n);
            way.push((n, code));
            n = p;
        }
        way.push((from, 0));
        way.reverse();
        Some(way)
    }
    /// Heights along a road, no steeper than `g` and unchanged where there was a road already.
    fn profile(&self, way: &[(usize, u8)], had: &[bool], g: f32) -> Vec<f32> {
        let n = way.len();
        let at = |k: usize| way.at(k).0;
        let rise: Vec<f32> = (0..n).map(|k| if k == 0 { 0.0 } else { (self.node(at(k)) - self.node(at(k - 1))).len() * g }).collect();
        let sea: Vec<bool> = (0..n).map(|k| self.h.at(at(k)) < 0.8).collect();
        let mut shore = vec![0.0f32; n];
        for k in 1..n {
            let v = if sea.at(k) { shore.at(k - 1) + 1.0 } else { 0.0 };
            put(&mut shore, k, v);
        }
        for k in (0..n.saturating_sub(1)).rev() {
            let v = shore.at(k).min(if sea.at(k) { shore.at(k + 1) + 1.0 } else { 0.0 });
            put(&mut shore, k, v);
        }
        let wish: Vec<f32> = (0..n).map(|k| if sea.at(k) { (3.4 + shore.at(k) * 2.2).min(17.0) } else { self.h.at(at(k)).max(2.4) }).collect();
        // The tightest lines above and below that keep to the grade.
        let cone = |v: &[f32], up: bool| {
            let mut v = v.to_vec();
            for k in 1..n {
                let (a, b) = (v.at(k - 1), v.at(k));
                put(&mut v, k, if up { b.max(a - rise.at(k)) } else { b.min(a + rise.at(k)) });
            }
            for k in (0..n.saturating_sub(1)).rev() {
                let (a, b) = (v.at(k + 1), v.at(k));
                put(&mut v, k, if up { b.max(a - rise.at(k + 1)) } else { b.min(a + rise.at(k + 1)) });
            }
            v
        };
        let (over, under) = (cone(&wish, true), cone(&wish, false));
        let pin = |none: f32| (0..n).map(|k| if had.at(k) { self.road_h(at(k)) } else { none }).collect::<Vec<_>>();
        let (floor, roof) = (cone(&pin(-1e6), true), cone(&pin(1e6), false));
        let mut y: Vec<f32> = (0..n)
            .map(|k| {
                let y = ((over.at(k) + under.at(k)) * 0.5).min(under.at(k) + 26.0);
                if floor.at(k) > roof.at(k) { (floor.at(k) + roof.at(k)) * 0.5 } else { y.clamp(floor.at(k), roof.at(k)) }
            })
            .collect();
        for _ in 0..3 {
            let was = y.clone();
            for k in 1..n.saturating_sub(1) {
                if !had.at(k) {
                    put(&mut y, k, (was.at(k - 1) + was.at(k) * 2.0 + was.at(k + 1)) * 0.25);
                }
            }
        }
        for (k, v) in y.iter_mut().enumerate() {
            *v = if had.at(k) { self.road_h(at(k)) } else { v.max(if sea.at(k) { 3.2 } else { 2.0 }) };
        }
        y
    }
    /// Rounds the new roads and beds them into the land beside them.
    pub fn ease(&mut self, done: &[bool]) {
        let fresh: Vec<(usize, Vec<usize>)> = self
            .roads()
            .into_iter()
            .enumerate()
            .filter(|r| r.1 && done.get(r.0) != Some(&true) && !self.node_urban(r.0))
            .map(|(n, _)| (n, self.neighbours(n).map(|e| e.0).collect::<Vec<_>>()))
            .collect();
        for _ in 0..24 {
            for (n, near) in &fresh {
                let mid = near.iter().fold(V2::default(), |p, m| p + self.node(*m)) * (1.0 / near.len() as f32);
                let o = mid - (self.node(*n) - self.off.at(*n));
                let lim = CELL * 0.4;
                let moved = self.off.at(*n).lerp(v2(o.x.clamp(-lim, lim), o.y.clamp(-lim, lim)), 0.5);
                put(&mut self.off, *n, moved);
            }
        }
        for (n, _) in fresh.iter().filter(|e| !self.decks.contains_key(&e.0)).collect::<Vec<_>>() {
            let (i, j) = node_ij(*n);
            let h = self.h.at(*n);
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let m = ni(i + a, j + b);
                if self.neighbours(m).next().is_none() && self.h.at(m) > 0.0 {
                    let eased = lerp(self.h.at(m), h, 0.5);
                    put(&mut self.h, m, eased);
                }
            }
        }
    }
    /// Notes every stretch of road that is not on the ground.
    fn span(&mut self) {
        // A tunnel needs a hill of some width above it.
        let hills: Vec<(usize, f32)> = self.decks.iter().filter(|(n, y)| **y < self.h.at(**n)).map(|(n, y)| (*n, *y)).collect();
        for (n, y) in hills {
            let (i, j) = node_ij(n);
            for (a, b) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))) {
                let m = ni(i + a, j + b);
                let h = self.h.at(m);
                let under = self.decks.get(&m).map_or_else(|| self.neighbours(m).next().is_none(), |d| *d < h);
                if under {
                    put(&mut self.h, m, h.max(y + BORE));
                }
            }
        }
        let mut ends: Vec<usize> = self.decks.keys().flat_map(|n| self.neighbours(*n).map(|e| (e.1 * 4) + e.2)).collect();
        ends.sort_unstable();
        ends.dedup();
        let mut out = Spans { any: vec![false; self.zone.len()], ..Spans::default() };
        for k in ends {
            let (n, d) = (k / 4, k % 4);
            let Some(e) = self.edge(n, d) else { continue };
            let ((i, j), (dx, dy)) = (node_ij(n), DIRS.at(d));
            let two = [n, ni(i + dx, j + dy)];
            let land = two.map(|m| !self.decks.contains_key(&m));
            let h = two.map(|m| self.decks.get(&m).copied().unwrap_or_else(|| self.bed(self.node(m))));
            let bore = two.iter().any(|m| self.decks.get(m).is_some_and(|y| *y < self.h.at(*m)));
            let len = e.pts.windows(2).map(|w| (w.at(1) - w.at(0)).len()).sum();
            let id = out.list.len() as u32;
            let (lo, hi) = e.pts.iter().fold((v2(1e9, 1e9), v2(-1e9, -1e9)), |(a, b), p| (v2(a.x.min(p.x), a.y.min(p.y)), v2(b.x.max(p.x), b.y.max(p.y))));
            let (a, b) = (Self::cell_of(lo - v2(20.0, 20.0)), Self::cell_of(hi + v2(20.0, 20.0)));
            // The cell of its first node counts too, for that is where the road is looked up.
            let around: HashSet<usize> = (a.1..=b.1).flat_map(|j| (a.0..=b.0).map(move |i| ci(i, j))).chain([ci(i, j)]).collect();
            for c in around {
                put(&mut out.any, c, true);
                out.near.entry(c).or_default().push(id);
            }
            out.list.push(Span { from: (n, d), class: e.class, pts: e.pts, h, half: HALF_W.at(e.class as usize), bore, land, len });
        }
        self.spans = out;
    }

    /// The bridge or tunnel at `p`, if there is one.
    pub fn deck(&self, p: V2) -> Option<Deck> {
        let mut best: Option<(f32, Deck)> = None;
        for s in self.spans.near(Self::cell_of(p)) {
            let (far, y, along) = s.at(p);
            if far < s.half + 1.3 && best.is_none_or(|b| far < b.0) {
                best = Some((far, Deck { y, along, grade: (s.h[1] - s.h[0]) / s.len.max(1.0), bore: s.bore }));
            }
        }
        best.map(|b| b.1).or_else(|| {
            let (y, along, grade) = self.piers.iter().find_map(|q| q.at(p))?;
            Some(Deck { y, along, grade, bore: false })
        })
    }
}
/// A way as single numbers: the node and how the road came to it.
pub fn pack(way: &[(usize, u8)]) -> Vec<u32> {
    way.iter().map(|(n, code)| (*n as u32) << 4 | u32::from(*code)).collect()
}
pub fn unpack(way: &[u32]) -> Vec<(usize, u8)> {
    way.iter().map(|w| ((w >> 4) as usize, (w & 15) as u8)).collect()
}
fn gap(a: usize, b: usize) -> f32 {
    let (p, q) = (node_ij(a), node_ij(b));
    v2((p.0 - q.0) as f32, (p.1 - q.1) as f32).len()
}
pub fn nearest(n: usize, among: &[bool]) -> Option<usize> {
    among.iter().enumerate().filter(|m| *m.1).map(|m| m.0).min_by(|a, b| gap(n, *a).total_cmp(&gap(n, *b)))
}

/// Height of the new lands at a node `far` cells from the first country, and which of them it is.
fn relief(i: i32, j: i32, far: f32) -> (f32, u8) {
    let (u, v) = ((i - OLD / 2) as f32 / OLD as f32, (j - OLD / 2) as f32 / OLD as f32);
    let f = |k: f32, s: u32, o: u32| fbm(u * k + 40.0, v * k + 40.0, SEED + 400 + s, o, 0);
    let bend = v2(f(3.0, 0, 3) - 0.5, f(3.0, 1, 3) - 0.5) * 0.5;
    let (wu, wv) = (u + bend.x, v + bend.y);
    let side = |a: f32| smooth(-0.13, 0.13, a);
    let parts = [side(wu - wv.abs()), side(-wv - wu.abs()), side(wv - wu.abs()), side(-wu - wv.abs())];
    let sum = parts.iter().sum::<f32>().max(1e-3);
    let [east, north, south, west] = parts.map(|p| p / sum);
    let id = [(EAST, east), (NORTH, north), (SOUTH, south), (WEST, west)].into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |b| b.0);
    let rim = (0.955 - (u.powi(4) + v.powi(4)).powf(0.25) + (f(6.5, 2, 5) - 0.5) * 0.26).min(0.962 - u.abs().max(v.abs()));
    let moat = (far - 10.0 - 46.0 * smooth(0.34, 0.68, f(5.0, 3, 3))) / OLD as f32;
    let mut land = rim.min(moat);
    let heart = LANDS.iter().map(|l| smooth(64.0, 26.0, v2((l.heart.0 - i) as f32, (l.heart.1 - j) as f32).len())).fold(0.0, f32::max);
    let isles = (f(13.0, 4, 4) - 0.5) * 0.62 + heart * 0.13 + 0.012;
    land = land.min(lerp(1.0, isles, smooth(0.35, 0.65, south)));
    land += (f(28.0, 5, 3) - 0.5) * 0.03;
    if land < 0.0 {
        return ((land * 620.0).max(-70.0) - 0.8, id);
    }
    let inland = smooth(0.0, 0.11, land);
    let hills = f(11.0, 6, 4);
    let ridge = (1.0 - (fbm(wu * 6.0 + 9.0, wv * 6.0 + 9.0, SEED + 410, 5, 0) - 0.5).abs() * 3.2).max(0.0);
    let calm = 1.0 - heart * 0.75;
    let roll = east * 34.0 + north * 130.0 + south * 96.0 + west * 112.0;
    let peak = (north * 640.0 + west * 150.0 + south * 40.0) * smooth(0.02, 0.2, land);
    (land.min(0.026) * 138.0 + inland * (5.0 + (hills * roll + ridge * peak) * calm), id)
}
