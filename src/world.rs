//! The country: heights, cities, villages, landmarks and the road graph, the same every time it is made.
use crate::farm::{self, Farm};
use crate::lands::{Spans, Survey, pack, unpack};
use crate::math::*;
use crate::roadbook::Roadbook;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// The first country fills cells 0 to 512. Its numbers never change, for homes and saved games hang on them; later lands lie around it.
pub const OLD: i32 = 512;
pub const LO: i32 = -256;
pub const HI: i32 = 768;
const WIDE: usize = (HI - LO) as usize;
/// Nodes along one side.
pub const M: usize = WIDE + 1;
pub const CELL: f32 = 58.593_75;
/// How far the first node of the first country lies from the middle, and how far the edge of the map does.
pub const ORIGIN: f32 = OLD as f32 * CELL * 0.5;
pub const EDGE: f32 = WIDE as f32 * CELL * 0.5;
pub const SEED: u32 = 0x4d41_4e49;

pub const ALLEY: u8 = 1;
pub const STREET: u8 = 2;
pub const AVENUE: u8 = 3;
pub const COUNTRY: u8 = 4;
pub const HIGHWAY: u8 = 5;
/// Half carriageway width per road class.
pub const HALF_W: [f32; 6] = [0.0, 2.2, 4.7, 6.6, 3.9, 7.0];
/// Lane centre, measured from the middle of the road; leaves room for cars parked at the kerb.
pub const LANE: [f32; 6] = [0.0, 1.1, 1.4, 2.9, 1.95, 4.6];
/// Distance of a parked car's centre from the kerb.
pub const KERB: f32 = 0.9;
pub const WALK_W: [f32; 6] = [0.0, 0.4, 2.3, 3.6, 0.0, 0.0];
pub const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (-1, 1)];

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Zone {
    #[default]
    Wild,
    Center,
    Old,
    Housing,
    Suburb,
    Industry,
    Park,
    Square,
    Village,
    Prison,
    Airfield,
    Port,
    /// A rest stop on a country road.
    Stop,
    /// Kept clear of trees for what stands there.
    Yard,
    /// A football ground, with nothing growing on it at all.
    Turf,
}
impl Zone {
    pub fn paved(self) -> bool {
        !matches!(self, Self::Wild | Self::Prison | Self::Airfield | Self::Yard | Self::Turf)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    City,
    Village,
    Beach,
    Prison,
    Airfield,
    Lighthouse,
    Town,
    Stop,
    Wind,
    Mast,
    Castle,
    Ruins,
    Camp,
    Glasshouse,
    Stadium,
    /// Where the ferry lies.
    Quay,
}
#[derive(Clone, Debug)]
pub struct Place {
    pub name: &'static str,
    pub kind: Kind,
    pub node: (i32, i32),
    pub radius: f32,
}
#[derive(Clone, Debug)]
pub struct Edge {
    pub a: usize,
    pub dir: usize,
    pub class: u8,
    pub pts: Vec<V2>,
}
impl Edge {
    pub fn nearest(&self, p: V2) -> (f32, V2, V2) {
        let mut best = (f32::MAX, p, v2(1.0, 0.0));
        for (a, b) in self.pts.iter().zip(self.pts.iter().skip(1)) {
            let d = *b - *a;
            let t = ((p - *a).dot(d) / d.len2().max(1e-4)).clamp(0.0, 1.0);
            let q = *a + d * t;
            let l = (p - q).len();
            if l < best.0 {
                best = (l, q, d.norm());
            }
        }
        best
    }
}

pub struct World {
    pub h: Vec<f32>,
    pub off: Vec<V2>,
    pub wild: Vec<f32>,
    pub road: Vec<[u8; 4]>,
    pub zone: Vec<Zone>,
    pub owner: Vec<u8>,
    /// Which of the new lands a cell belongs to, none for the first country and the open sea.
    pub land: Vec<u8>,
    /// Height of the road at nodes where it leaves the ground.
    pub decks: HashMap<usize, f32>,
    pub spans: Spans,
    /// Stops the coaches between the cities leave from, by city.
    pub coaches: Vec<V2>,
    /// The piers the ferries lie at, in the order of the quays.
    pub piers: Vec<crate::ferry::Pier>,
    pub places: Vec<Place>,
    pub farms: Vec<Farm>,
    /// The headman's office of each settlement, and the feet of the tall flagpoles.
    pub offices: Vec<(u32, &'static str)>,
    pub posts: Vec<(u32, &'static str)>,
    /// Branches of the two marketplaces: building, brand and door.
    pub hubs: Vec<(u32, crate::city::Use, V2)>,
    pub flags: Vec<V3>,
    pub schools: Vec<crate::school::School>,
}

const CITY_NAMES: [&str; 3] = ["Kordelya", "Taşhisar", "Demirkent"];
const VILLAGES: [&str; 26] = [
    "Zeytinli Dere",
    "Karaçam",
    "Sazlık",
    "Değirmenler",
    "Alvona",
    "Pınarbel",
    "Kestanelik",
    "Monteri",
    "Bağyolu",
    "Üçkuyu",
    "Sarnova",
    "Yelkaya",
    "Çınardibi",
    "Ovacık Han",
    "Lavena",
    "Taşköprü Altı",
    "Gümüşsu",
    "Kumluca Burnu",
    "Ardıçlı",
    "Belvano",
    "Söğütözü",
    "Kızılyar",
    "Marenza",
    "Dutluk",
    "Akpelit",
    "Sisli Yayla",
];
/// Small towns: name and roughly where they stand, in stretches that had nothing.
const TOWNS: [(&str, (i32, i32)); 14] = [
    ("Taşlıbük", (221, 44)),
    ("Kuzgunlu", (172, 56)),
    ("Vardana", (286, 51)),
    ("Poyrazlı", (378, 51)),
    ("Gökçepınar", (404, 105)),
    ("Limoniye", (444, 125)),
    ("Santorva", (461, 167)),
    ("Doğankaya", (453, 280)),
    ("Martılı", (417, 369)),
    ("Orsena", (347, 433)),
    ("Kervanlı", (34, 247)),
    ("Yaylakent", (183, 207)),
    ("Demirhan", (351, 316)),
    ("Kavakönü", (108, 265)),
];
/// First owner number of the towns; villages count from ten.
pub const TOWN: u8 = 40;
pub const HAMLETS: u8 = 100;
pub const CITIES: usize = 7;
/// Whether an owner number stands for a city, and whether it does for a town.
pub fn is_city(own: u8) -> bool {
    (1..=CITIES as u8).contains(&own)
}
pub fn is_town(own: u8) -> bool {
    (TOWN..HAMLETS).contains(&own)
}
/// Which of the three ways of building it follows: on a harbour, up a hill, round its works.
pub fn style(own: u8) -> u8 {
    match own {
        4 => 3,
        5 | 7 => 2,
        6 => 1,
        _ => own,
    }
}
const STOPS: [&str; 9] =
    ["Çamlık Tesisleri", "Üç Yol Molası", "Köprübaşı Dinlenme", "Yeşil Vadi Tesisleri", "Ayazma Molası", "Son Çay", "Kuzey Yolu Tesisleri", "Gelincik Molası", "Taş Fırın Tesisleri"];
/// Things to find in the country, by kind.
const SIGHTS: [(Kind, &[&str]); 6] = [
    (Kind::Wind, &["Rüzgârlı Sırt Santrali", "Kartal Boğazı Santrali", "Akyel Santrali", "Uçurtma Tepesi Santrali", "Yelbiçen Santrali"]),
    (Kind::Mast, &["Karlık Vericisi", "Bulut Geçidi Vericisi", "Sivri Tepe Vericisi", "Dumanlı Vericisi", "Şahin Vericisi"]),
    (Kind::Castle, &["Keçi Kalesi", "Gözcü Kalesi", "Kara Burç", "Sarnıçlı Kale", "Yedi Köşe Kalesi"]),
    (Kind::Ruins, &["Orsa Tiyatrosu", "Eski Pelane", "Mermer Kent", "Sütunlu Ova", "Thalassa Harabeleri"]),
    (Kind::Camp, &["Çamaltı Kampı", "Gece Mavisi Kampı", "Dere Boyu Kampı", "Yıldızlı Koy Kampı", "Turna Kampı"]),
    (Kind::Glasshouse, &["Bereket Seraları", "Güneyova Seraları", "Al Yazma Seraları", "Sıcak Toprak Seraları", "Filiz Seraları"]),
];

pub fn ni(i: i32, j: i32) -> usize {
    (j.clamp(LO, HI) - LO) as usize * M + (i.clamp(LO, HI) - LO) as usize
}
pub fn ci(i: i32, j: i32) -> usize {
    (j.clamp(LO, HI - 1) - LO) as usize * WIDE + (i.clamp(LO, HI - 1) - LO) as usize
}
pub fn node_ij(n: usize) -> (i32, i32) {
    ((n % M) as i32 + LO, (n / M) as i32 + LO)
}
/// Every cell of the map, row by row.
pub fn cells() -> impl Iterator<Item = (i32, i32)> {
    (LO..HI).flat_map(|j| (LO..HI).map(move |i| (i, j)))
}
fn base(i: i32, j: i32) -> V2 {
    v2(i as f32 * CELL - ORIGIN, j as f32 * CELL - ORIGIN)
}

/// Marks the questions about places in the road book, which are asked with no road in mind.
pub const SPOT: usize = 0xffff_ffff;
pub fn cell_words(c: (i32, i32)) -> [u32; 2] {
    [c.0 as u32, c.1 as u32]
}
pub fn cell_from(w: &[u32]) -> (i32, i32) {
    (w.at(0) as i32, w.at(1) as i32)
}

impl World {
    /// The country as the game opens it, along the roads found last time.
    pub fn opened() -> Self {
        let (w, book) = Self::built(true, Roadbook::open());
        book.close();
        w
    }
    #[cfg(test)]
    pub fn generate() -> Self {
        Self::raised(true)
    }
    #[cfg(test)]
    pub fn raised(whole: bool) -> Self {
        Self::built(whole, Roadbook::default()).0
    }
    /// The country with or without its football grounds and the new lands, which must not disturb anything else.
    pub fn built(whole: bool, book: Roadbook) -> (Self, Roadbook) {
        let mut w = Self {
            h: vec![0.0; M * M],
            off: vec![V2::default(); M * M],
            wild: vec![1.0; M * M],
            road: vec![[0; 4]; M * M],
            zone: vec![Zone::Wild; WIDE * WIDE],
            owner: vec![0; WIDE * WIDE],
            land: vec![0; WIDE * WIDE],
            decks: HashMap::new(),
            spans: Spans::default(),
            coaches: Vec::new(),
            piers: Vec::new(),
            places: Vec::new(),
            farms: Vec::new(),
            offices: Vec::new(),
            posts: Vec::new(),
            hubs: Vec::new(),
            flags: Vec::new(),
            schools: Vec::new(),
        };
        let mut s = Survey::new(book);
        w.relief();
        w.found();
        w.villages();
        w.link(&mut s);
        w.settle(&[]);
        w.roughen();
        w.farms = farm::lay_out(&w, |p| p.kind == Kind::Village);
        // What follows only adds to the country, so homes, farms and saved games keep their places.
        w.towns(&mut s);
        w.sights(&mut s, false);
        w.stops(false);
        if whole {
            w.grounds(&mut s);
        }
        w.roughen();
        if whole {
            w.expand(&mut s);
            w.quays();
            w.stations();
        }
        let offices = crate::town::offices(&w);
        w.offices = offices.iter().map(|(b, name)| (b.id, *name)).collect();
        w.flags = crate::flag::poles(&w, &offices.into_iter().map(|o| o.0).collect::<Vec<_>>());
        w.schools = crate::school::found(&w);
        let poles: Vec<V3> = w.schools.iter().map(|s| s.yard(&w).at(-0.82, 0.8)).map(|p| p.at(w.height(p))).collect();
        w.flags.extend(poles);
        w.posts = crate::mail::branches(&w);
        w.hubs = crate::mall::branches(&w);
        let taken: Vec<u32> = w.hubs.iter().map(|h| h.0).chain(w.posts.iter().map(|p| p.0)).chain(w.offices.iter().map(|o| o.0)).collect();
        let clubs = crate::club::clubs(&w, &taken);
        w.hubs.extend(clubs);
        (w, s.book)
    }

    fn relief(&mut self) {
        let rows: Vec<(usize, &mut [f32])> = self.h.chunks_mut(M).enumerate().collect();
        let work = std::sync::Mutex::new(rows);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    while let Some((j, row)) = work.lock().ok().and_then(|mut l| l.pop()) {
                        for (i, out) in row.iter_mut().enumerate() {
                            // Beyond the first country there is nothing yet but the sea.
                            if !(0..=OLD).contains(&(i as i32 + LO)) || !(0..=OLD).contains(&(j as i32 + LO)) {
                                *out = -70.8;
                                continue;
                            }
                            let (x, y) = ((i as i32 + LO) as f32 / OLD as f32, (j as i32 + LO) as f32 / OLD as f32);
                            let warp = v2(fbm(x * 5.0, y * 5.0, SEED, 4, 0) - 0.5, fbm(x * 5.0, y * 5.0, SEED + 1, 4, 0) - 0.5) * 0.24;
                            let (wx, wy) = (x + warp.x, y + warp.y);
                            let d = v2((wx - 0.5) * 2.05, (wy - 0.5) * 2.25).len();
                            let bay = smooth(0.17, 0.0, v2(wx - 0.27, wy - 0.83).len()) * 0.5 + smooth(0.1, 0.0, v2(wx - 0.92, wy - 0.45).len()) * 0.4;
                            let land = 0.93 - d - bay + (fbm(x * 14.0, y * 14.0, SEED + 2, 4, 0) - 0.5) * 0.16;
                            let ridge = 1.0 - (fbm(wx * 6.0, wy * 6.0, SEED + 3, 5, 0) - 0.5).abs() * 3.2;
                            let massif = smooth(0.42, 0.06, v2(wx - 0.66, wy - 0.27).len());
                            let hills = fbm(x * 11.0, y * 11.0, SEED + 4, 4, 0);
                            let inland = smooth(0.0, 0.32, land);
                            *out = if land < 0.0 { (land * 260.0).max(-70.0) - 0.8 } else { land.min(0.06) * 60.0 + inland * (hills * 95.0 + 6.0) + massif * inland * ridge.max(0.0) * 720.0 };
                        }
                    }
                });
            }
        });
    }

    /// Which nodes have a road.
    pub fn roads(&self) -> Vec<bool> {
        let mut out = vec![false; M * M];
        for (n, r) in self.road.iter().enumerate().filter(|r| *r.1 != [0; 4]) {
            let (i, j) = node_ij(n);
            put(&mut out, n, true);
            for ((dx, dy), _) in DIRS.into_iter().zip(r).filter(|d| *d.1 > 0) {
                put(&mut out, ni(i + dx, j + dy), true);
            }
        }
        out
    }
    /// Nodes that can be driven to from the first city.
    pub fn reached(&self) -> Vec<bool> {
        let mut seen = vec![false; M * M];
        let mut todo: Vec<usize> = self.places.first().map(|p| ni(p.node.0, p.node.1)).into_iter().collect();
        while let Some(n) = todo.pop() {
            if !std::mem::replace(seen.get_mut(n).unwrap_or(&mut false), true) {
                todo.extend(self.neighbours(n).map(|e| e.0));
            }
        }
        seen
    }
    fn towns(&mut self, s: &mut Survey) {
        let before = self.roads();
        let mut fresh = Vec::new();
        for (k, (name, (x, y))) in TOWNS.into_iter().enumerate() {
            let ask = [SPOT, 1, k];
            let known = s.book.recall(ask);
            let mut best = (f32::MIN, known.as_deref().map_or((0, 0), cell_from));
            for j in (y - 8..=y + 8).filter(|_| known.is_none()) {
                for i in x - 8..=x + 8 {
                    let here = self.node(ni(i, j));
                    if self.farms.iter().any(|f| (f.mid - here).len() < 9.0 * CELL) {
                        continue;
                    }
                    let mut s = -v2((i - x) as f32, (j - y) as f32).len() * 0.004;
                    for b in -5..=5 {
                        for a in -5..=5 {
                            let n = ni(i + a, j + b);
                            s -= self.slope(i + a, j + b) * 0.06 + f32::from(self.h.at(n) < 2.0) * 0.04 + f32::from(before.at(n)) * 0.1;
                        }
                    }
                    if s > best.0 && self.h.at(ni(i, j)) > 3.0 {
                        best = (s, (i, j));
                    }
                }
            }
            let c = best.1;
            if known.is_none() {
                s.book.note(ask, &cell_words(c));
            }
            if c == (0, 0) {
                continue;
            }
            self.flatten(c, 5.0, 0.9);
            self.town(c, 4.7, TOWN + k as u8);
            self.places.push(Place { name, kind: Kind::Town, node: c, radius: 340.0 });
            fresh.push(c);
        }
        for c in &fresh {
            let far = |p: &Place| v2((p.node.0 - c.0) as f32, (p.node.1 - c.1) as f32).len();
            let mut near: Vec<(f32, usize)> =
                self.places.iter().filter(|p| p.node != *c && matches!(p.kind, Kind::City | Kind::Village | Kind::Town)).map(|p| (far(p), ni(p.node.0, p.node.1))).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, n) in near.into_iter().take(2) {
                self.path(s, ni(c.0, c.1), n, COUNTRY, &[]);
            }
        }
        self.settle(&before);
        self.roughen();
        let more = farm::lay_out(self, |p| p.kind == Kind::Town);
        self.farms.extend(more);
    }
    /// Direction in which a road that ends at `n` would lead on.
    pub fn away(&self, n: usize) -> V2 {
        self.neighbours(n).next().map_or(v2(0.0, 1.0), |e| (self.node(n) - self.node(e.0)).norm())
    }
    /// Gives the emptiest stretches of the map something to find, chosen by the lie of the land.
    pub fn sights(&mut self, s: &mut Survey, new: bool) {
        let (list, most, side) = if new { (crate::lands::SIGHTS, 48, (LO + 16)..(HI - 16)) } else { (SIGHTS, 24, 16..OLD - 16) };
        let before = self.roads();
        let gap = |a: (i32, i32), b: (i32, i32)| v2((a.0 - b.0) as f32, (a.1 - b.1) as f32).len();
        let ask = [SPOT, 3, usize::from(new)];
        let known = s.book.recall(ask);
        let mut spots: Vec<((i32, i32), f32)> = known.iter().flatten().copied().collect::<Vec<u32>>().as_chunks::<3>().0.iter().map(|w| (cell_from(w), f32::from_bits(w[2]))).collect();
        for j in side.clone().step_by(3).filter(|_| known.is_none()) {
            for i in side.clone().step_by(3) {
                let h = self.h.at(ni(i, j));
                if h <= 4.0 || (self.land_of((i, j)) > 0) != new {
                    continue;
                }
                let here = self.node(ni(i, j));
                let steep = (-1..=1).map(|b| (-1..=1).map(|a| self.slope(i + a * 2, j + b * 2)).fold(0.0, f32::max)).fold(0.0, f32::max);
                let open = (-3..=3).all(|b| (-3..=3).all(|a| !before.at(ni(i + a, j + b)) && self.h.at(ni(i + a, j + b)) > 1.6));
                if h < 640.0 && steep < 0.42 && open && !self.farms.iter().any(|f| (f.mid - here).len() < 7.0 * CELL) {
                    let near = self.places.iter().map(|p| gap(p.node, (i, j))).fold(f32::MAX, f32::min);
                    spots.push(((i, j), near - steep * 12.0));
                }
            }
        }
        if known.is_none() {
            let words: Vec<u32> = spots.iter().flat_map(|(c, v)| [c.0 as u32, c.1 as u32, v.to_bits()]).collect();
            s.book.note(ask, &words);
        }
        let joined = self.reached();
        let mut count = [0usize; 6];
        let mut fresh = Vec::new();
        let caps = list.map(|l| l.1.len());
        let roads: Vec<usize> = (0..M * M).filter(|m| joined.at(*m) && !self.decks.contains_key(m)).collect();
        for _ in 0..most + 16 {
            if fresh.len() >= most {
                break;
            }
            let Some(&(c, far)) = spots.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else { break };
            if far < 15.0 {
                break;
            }
            for s in &mut spots {
                s.1 = s.1.min(gap(s.0, c));
            }
            let h = self.h.at(ni(c.0, c.1));
            let shore = (-2..=2).any(|b| (-2..=2).any(|a| self.h.at(ni(c.0 + a * 4, c.1 + b * 4)) < 0.0));
            let even = self.slope(c.0, c.1) < 0.09;
            let fits: &[usize] = if h > 330.0 {
                &[1, 2]
            } else if h > 85.0 {
                &[0, 2, 4]
            } else if shore {
                &[4, 3, 0]
            } else if even {
                &[5, 3]
            } else {
                &[2, 4, 3]
            };
            let Some(k) = fits.iter().copied().filter(|k| count.at(*k) < caps.at(*k)).min_by_key(|k| count.at(*k)) else { continue };
            let Some((kind, names)) = list.get(k) else { continue };
            let n = ni(c.0, c.1);
            let road = roads.iter().copied().min_by_key(|m| {
                let q = node_ij(*m);
                (q.0 - c.0).pow(2) + (q.1 - c.1).pow(2)
            });
            let Some(road) = road else { break };
            if new {
                self.lay(s, n, road, COUNTRY, &joined)
            } else {
                self.path(s, n, road, COUNTRY, &joined)
            }
            if self.neighbours(n).next().is_none() {
                continue;
            }
            self.places.push(Place { name: names.at(count.at(k)), kind: *kind, node: c, radius: 170.0 });
            let more = count.at(k) + 1;
            put(&mut count, k, more);
            let ahead = self.away(n);
            for b in -3..=2 {
                for a in -3..=2 {
                    let d = v2(a as f32 + 0.5, b as f32 + 0.5) - ahead * 0.7;
                    if d.len() < 1.7 {
                        put(&mut self.zone, ci(c.0 + a, c.1 + b), Zone::Yard);
                    }
                }
            }
            fresh.push((n, *kind));
        }
        if new {
            self.ease(&before)
        } else {
            self.settle(&before)
        }
        for (n, kind) in fresh {
            if matches!(kind, Kind::Wind | Kind::Mast) {
                continue;
            }
            let (c, h, ahead) = (node_ij(n), self.h.at(n), self.away(n));
            for b in -3..=3 {
                for a in -3..=3 {
                    let m = ni(c.0 + a, c.1 + b);
                    let k = smooth(2.9, 1.7, (v2(a as f32, b as f32) - ahead * 0.6).len());
                    if m != n && self.neighbours(m).next().is_none() {
                        let level = lerp(self.h.at(m), h, k);
                        put(&mut self.h, m, level);
                    }
                }
            }
        }
    }
    /// A football ground outside each city, on the most level open land near by.
    fn grounds(&mut self, s: &mut Survey) {
        let before = self.roads();
        let joined = self.reached();
        let cities: Vec<(i32, i32)> = self.places.iter().filter(|p| p.kind == Kind::City).map(|p| p.node).collect();
        let mut fresh = Vec::new();
        for (city, name) in cities.into_iter().zip(crate::league::GROUNDS) {
            let ask = [SPOT, 2, ni(city.0, city.1)];
            let known = s.book.recall(ask);
            let mut best: Option<(f32, (i32, i32))> = known.as_deref().filter(|w| !w.is_empty()).map(|w| (0.0, cell_from(w)));
            let wide = if known.is_some() { 0..0 } else { -60..61 };
            for (a, b) in wide.clone().flat_map(|b| wide.clone().map(move |a| (a, b))) {
                let c = (city.0 + a, city.1 + b);
                let far = v2(a as f32, b as f32).len();
                if !(12.0..60.0).contains(&far) || c.0 < 12 || c.1 < 12 || c.0 > OLD - 12 || c.1 > OLD - 12 {
                    continue;
                }
                let (h, here) = (self.h.at(ni(c.0, c.1)), self.node(ni(c.0, c.1)));
                if h < 4.0 || best.is_some_and(|b| far * 0.35 > b.0) {
                    continue;
                }
                let mut rough = 0.0f32;
                let open = (-5..=5).all(|b| {
                    (-5..=5).all(|a| {
                        let m = ni(c.0 + a, c.1 + b);
                        rough = rough.max((self.h.at(m) - h).abs());
                        !before.at(m) && self.h.at(m) > 2.0 && self.zone.at(ci(c.0 + a, c.1 + b)) == Zone::Wild
                    })
                });
                if !open || self.farms.iter().any(|f| (f.mid - here).len() < 8.0 * CELL) || self.places.iter().any(|p| v2((p.node.0 - c.0) as f32, (p.node.1 - c.1) as f32).len() < 11.0) {
                    continue;
                }
                let cost = far * 0.35 + rough * 1.2;
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, c));
                }
            }
            if known.is_none() {
                s.book.note(ask, &best.map(|b| cell_words(b.1).to_vec()).unwrap_or_default());
            }
            let Some((_, c)) = best else { continue };
            let n = ni(c.0, c.1);
            // Only country roads are joined, so no street or house changes its shape.
            let road = (0..M * M).filter(|m| joined.at(*m) && !self.node_urban(*m) && self.neighbours(*m).all(|e| e.3 >= COUNTRY)).min_by_key(|m| {
                let q = node_ij(*m);
                (q.0 - c.0).pow(2) + (q.1 - c.1).pow(2)
            });
            let Some(road) = road else { continue };
            self.path(s, n, road, COUNTRY, &joined);
            if self.neighbours(n).next().is_none() {
                continue;
            }
            self.places.push(Place { name, kind: Kind::Stadium, node: c, radius: 190.0 });
            let mid = self.away(n) * 1.44;
            for (a, b) in (-5..=4).flat_map(|b| (-5..=4).map(move |a| (a, b))) {
                if (v2(a as f32 + 0.5, b as f32 + 0.5) - mid).len() < 2.3 {
                    put(&mut self.zone, ci(c.0 + a, c.1 + b), Zone::Turf);
                }
            }
            fresh.push(n);
        }
        self.settle(&before);
        for n in fresh {
            let (c, h, mid) = (node_ij(n), self.h.at(n), self.away(n) * 1.44);
            for (a, b) in (-7..=7).flat_map(|b| (-7..=7).map(move |a| (a, b))) {
                let m = ni(c.0 + a, c.1 + b);
                let far = (v2(a as f32, b as f32) - mid).len();
                if !before.at(m) && (far < 3.3 || self.neighbours(m).next().is_none()) {
                    let level = lerp(self.h.at(m), h, smooth(6.0, 3.3, far));
                    put(&mut self.h, m, level);
                }
            }
        }
    }
    /// Rest stops on level ground beside long empty roads.
    pub fn stops(&mut self, new: bool) {
        let joined = self.reached();
        let mut found: Vec<(f32, usize, usize, (i32, i32))> = Vec::new();
        for n in (0..M * M).filter(|n| joined.at(*n)) {
            let (i, j) = node_ij(n);
            if (self.land_of((i, j)) > 0) != new {
                continue;
            }
            for d in 0..2usize {
                if self.road.at(n).at(d) < COUNTRY {
                    continue;
                }
                let m = ni(i + DIRS.at(d).0, j + DIRS.at(d).1);
                if [n, m].iter().any(|q| self.neighbours(*q).count() != 2 || self.node_urban(*q) || self.decks.contains_key(q)) {
                    continue;
                }
                let clear = self.places.iter().map(|p| v2((p.node.0 - i) as f32, (p.node.1 - j) as f32).len()).fold(f32::MAX, f32::min);
                let here = self.node(n);
                if clear < 11.0 || self.farms.iter().any(|f| (f.mid - here).len() < 6.0 * CELL) {
                    continue;
                }
                for s in [0, -1] {
                    let c = if d == 0 { (i, j + s) } else { (i + s, j) };
                    let far = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| ni(c.0 + a, c.1 + b));
                    let bare = far.iter().filter(|q| **q != n && **q != m).all(|q| self.neighbours(*q).next().is_none());
                    let hs = far.map(|q| self.h.at(q));
                    let span = hs.iter().copied().fold(f32::MIN, f32::max) - hs.iter().copied().fold(f32::MAX, f32::min);
                    if bare && self.zone.at(ci(c.0, c.1)) == Zone::Wild && hs.iter().all(|h| *h > 4.0) && span < 7.0 && (hs[0] - hs[3]).abs() < 5.0 {
                        found.push((span - clear.min(30.0) * 0.15 - f32::from(self.road.at(n).at(d) == HIGHWAY) * 2.0, n, m, c));
                    }
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut used: Vec<(i32, i32)> = Vec::new();
        let mut names = if new { crate::lands::STOPS.iter() } else { STOPS.iter() };
        for (_, n, m, c) in found {
            if used.iter().any(|u| v2((u.0 - c.0) as f32, (u.1 - c.1) as f32).len() < 42.0) {
                continue;
            }
            let Some(name) = names.next() else { break };
            used.push(c);
            put(&mut self.zone, ci(c.0, c.1), Zone::Stop);
            let h = (self.h.at(n) + self.h.at(m)) * 0.5;
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let q = ni(c.0 + a, c.1 + b);
                if q != n && q != m {
                    put(&mut self.h, q, h);
                    put(&mut self.off, q, V2::default());
                }
            }
            self.places.push(Place { name, kind: Kind::Stop, node: node_ij(n), radius: 110.0 });
        }
    }

    pub fn slope(&self, i: i32, j: i32) -> f32 {
        let g = |a, b| self.h.at(ni(a, b));
        ((g(i + 1, j) - g(i - 1, j)).abs() + (g(i, j + 1) - g(i, j - 1)).abs()) / (2.0 * CELL)
    }

    fn site(&self, score: impl Fn(f32, f32, f32) -> f32, avoid: &[(i32, i32)], gap: f32, step: usize) -> (i32, i32) {
        let mut best = (f32::MIN, (256, 256));
        for j in (24..OLD - 24).step_by(step) {
            for i in (24..OLD - 24).step_by(step) {
                if avoid.iter().any(|a| v2((a.0 - i) as f32, (a.1 - j) as f32).len() < gap) {
                    continue;
                }
                let (mut wet, mut sl, mut n) = (0.0, 0.0, 0.0);
                for b in -4..=4 {
                    for a in -4..=4 {
                        let (p, q) = (i + a * 5, j + b * 5);
                        n += 1.0;
                        wet += f32::from(self.h.at(ni(p, q)) < 0.5);
                        sl += self.slope(p, q);
                    }
                }
                let s = score(self.h.at(ni(i, j)), wet / n, sl / n);
                if s > best.0 {
                    best = (s, (i, j));
                }
            }
        }
        best.1
    }

    fn found(&mut self) {
        let port = self.site(|h, wet, sl| if h > 2.0 { 1.0 - (wet - 0.3).abs() * 6.0 - sl * 9.0 } else { -99.0 }, &[], 0.0, 4);
        let hill = self.site(|h, wet, sl| -(h - 170.0).abs() * 0.01 - wet * 9.0 - (sl - 0.13).abs() * 14.0, &[port], 150.0, 4);
        let works = self.site(|h, wet, sl| if h > 8.0 { -sl * 26.0 - wet * 7.0 - h * 0.004 } else { -99.0 }, &[port, hill], 130.0, 4);
        for (k, (c, r)) in [(port, 41.0), (hill, 25.0), (works, 32.0)].into_iter().enumerate() {
            self.flatten(c, r + 8.0, if k == 1 { 0.55 } else { 0.96 });
            self.town(c, r, k as u8 + 1);
            self.places.push(Place { name: CITY_NAMES.at(k), kind: Kind::City, node: c, radius: r * CELL });
        }
    }

    pub fn flatten(&mut self, c: (i32, i32), r: f32, k: f32) {
        let reach = r as i32 + 12;
        let side = 2 * reach + 5;
        for _ in 0..14 {
            let mut old = Vec::with_capacity((side * side) as usize);
            for j in 0..side {
                old.extend((0..side).map(|i| self.h.at(ni(c.0 - reach - 2 + i, c.1 - reach - 2 + j))));
            }
            let was = |i: i32, j: i32| old.at(((j - c.1 + reach + 2) * side + i - c.0 + reach + 2) as usize);
            for j in c.1 - reach..=c.1 + reach {
                for i in c.0 - reach..=c.0 + reach {
                    let d = v2((i - c.0) as f32, (j - c.1) as f32).len();
                    let m = smooth(r + 10.0, r - 2.0, d) * k;
                    let here = was(i, j);
                    if m <= 0.0 || here < 0.4 {
                        continue;
                    }
                    let mut s = 0.0;
                    for (a, b) in [(2, 0), (-2, 0), (0, 2), (0, -2), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                        s += was(i + a, j + b).max(2.4);
                    }
                    put(&mut self.h, ni(i, j), lerp(here, s / 8.0, m).max(2.4));
                }
            }
        }
    }

    pub fn town(&mut self, c: (i32, i32), r: f32, id: u8) {
        let style = style(id);
        let reach = r as i32 + 8;
        for j in c.1 - reach..=c.1 + reach {
            for i in c.0 - reach..=c.0 + reach {
                let p = v2((i - c.0) as f32, (j - c.1) as f32);
                let ang = p.y.atan2(p.x);
                let rim = r * (0.74 + 0.5 * fbm(ang.cos() * 1.7 + 9.0, ang.sin() * 1.7 + 9.0, SEED + id as u32 * 7, 3, 0));
                let t = p.len() / rim + (noise(i as f32 * 0.35, j as f32 * 0.35, SEED + 40, 0) - 0.5) * 0.16;
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| self.h.at(ni(i + a, j + b)));
                if t > 1.0 || corners.iter().any(|h| *h < 1.6) || (style == 2 && self.slope(i, j) > 0.3) {
                    continue;
                }
                let h = unit(hash2(i, j, SEED + 50));
                let sector = noise(i as f32 * 0.11, j as f32 * 0.11, SEED + 60 + id as u32, 0);
                let near_sea = (-3..=3).any(|a| (-3..=3).any(|b: i32| self.h.at(ni(i + a, j + b)) < 0.0));
                let mut z = match style {
                    2 if t < 0.55 => Zone::Old,
                    2 => Zone::Suburb,
                    1 if near_sea && sector > 0.56 => Zone::Port,
                    TOWN.. if t < 0.55 => Zone::Old,
                    TOWN.. if sector > 0.6 => Zone::Housing,
                    TOWN.. => Zone::Suburb,
                    3 if sector > 0.56 && t > 0.3 => Zone::Industry,
                    _ if t < 0.26 => Zone::Center,
                    1 if t < 0.5 && sector < 0.42 => Zone::Old,
                    _ if t < 0.82 => Zone::Housing,
                    _ => Zone::Suburb,
                };
                if h < 0.045 && z != Zone::Port {
                    z = Zone::Park;
                } else if h < 0.07 && matches!(z, Zone::Center | Zone::Old | Zone::Housing) || (i, j) == c {
                    z = Zone::Square;
                }
                put(&mut self.zone, ci(i, j), z);
                put(&mut self.owner, ci(i, j), id);
            }
        }
        for j in c.1 - reach..=c.1 + reach {
            for i in c.0 - reach..=c.0 + reach {
                for (d, side) in [(0, (0, -1)), (1, (-1, 0))] {
                    let (z1, z2) = (self.zone.at(ci(i, j)), self.zone.at(ci(i + side.0, j + side.1)));
                    if !z1.paved() && !z2.paved() {
                        continue;
                    }
                    let line = if d == 0 { j - c.1 } else { i - c.0 };
                    let h = unit(hash2(i * 2 + d as i32, j, SEED + 70));
                    let class = if line.rem_euclid(6) == 0 {
                        AVENUE
                    } else if h < if z1 == Zone::Old { 0.4 } else { 0.08 } {
                        ALLEY
                    } else {
                        STREET
                    };
                    if let Some(e) = self.road.get_mut(ni(i, j)).and_then(|r| r.get_mut(d)) {
                        *e = class;
                    }
                }
                let n = ni(i, j);
                let touches = [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().any(|(a, b)| self.zone.at(ci(i + a, j + b)).paved());
                if touches {
                    let (x, y) = (i as f32, j as f32);
                    let k = if style == 2 { 1.0 } else { 0.72 };
                    let o = v2(noise(x * 0.13, y * 0.13, SEED + 80, 0) - 0.5, noise(x * 0.13, y * 0.13, SEED + 81, 0) - 0.5) * 36.0
                        + v2(noise(x * 0.7, y * 0.7, SEED + 82, 0) - 0.5, noise(x * 0.7, y * 0.7, SEED + 83, 0) - 0.5) * 12.0;
                    put(&mut self.off, n, o * k);
                }
            }
        }
    }

    /// A cluster of lanes and lots round a small square.
    pub fn hamlet(&mut self, c: (i32, i32), seed: u32, id: u8) {
        let mut rng = Rng::new(seed ^ 0xabc);
        let mut p = c;
        for step in 0..9 + rng.below(8) {
            let old = self.zone.at(ci(p.0, p.1));
            if old == Zone::Wild && self.h.at(ni(p.0, p.1)) > 2.0 {
                put(&mut self.zone, ci(p.0, p.1), if step == 0 { Zone::Square } else { Zone::Village });
                put(&mut self.owner, ci(p.0, p.1), id);
                for (i, j, d) in [(p.0, p.1, 0), (p.0, p.1, 1), (p.0, p.1 + 1, 0), (p.0 + 1, p.1, 1)] {
                    if let Some(e) = self.road.get_mut(ni(i, j)).and_then(|r| r.get_mut(d)) {
                        *e = STREET;
                    }
                }
                for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let o = v2(rng.f() - 0.5, rng.f() - 0.5) * 26.0;
                    put(&mut self.off, ni(p.0 + a, p.1 + b), o);
                }
            }
            let q = rng.pick(&[(1, 0), (-1, 0), (0, 1), (0, -1)]);
            p = if rng.chance(0.3) { c } else { (p.0 + q.0, p.1 + q.1) };
        }
    }

    fn villages(&mut self) {
        let mut used: Vec<(i32, i32)> = self.places.iter().map(|p| p.node).collect();
        for (k, name) in VILLAGES.into_iter().enumerate() {
            let jitter = SEED + 100 + k as u32;
            let gap = if k < 12 { 52.0 } else { 34.0 };
            let c = {
                let u = &used;
                let mut rng = Rng::new(jitter);
                let mut best = (f32::MIN, (0, 0));
                for _ in 0..500 {
                    let p = (30 + rng.below(OLD as usize - 60) as i32, 30 + rng.below(OLD as usize - 60) as i32);
                    let h = self.h.at(ni(p.0, p.1));
                    let near = u.iter().map(|a| v2((a.0 - p.0) as f32, (a.1 - p.1) as f32).len()).fold(f32::MAX, f32::min);
                    let s = rng.f() * 0.2 - self.slope(p.0, p.1) * 5.0 - (gap - near).max(0.0) * 0.2;
                    if h > 5.0 && h < 420.0 && s > best.0 && self.owner.at(ci(p.0, p.1)) == 0 {
                        best = (s, p);
                    }
                }
                best.1
            };
            if c == (0, 0) {
                continue;
            }
            used.push(c);
            self.flatten(c, 4.0, 0.7);
            self.hamlet(c, jitter, 10 + k as u8);
            self.places.push(Place { name, kind: Kind::Village, node: c, radius: 260.0 });
        }
        let field = self.site(|h, wet, sl| if h > 5.0 { -sl * 40.0 - wet * 8.0 } else { -99.0 }, &used, 30.0, 5);
        used.push(field);
        let jail = self.site(|h, wet, sl| if h > 10.0 { -sl * 20.0 - wet * 3.0 + h * 0.004 } else { -99.0 }, &used, 38.0, 5);
        used.push(jail);
        for (c, name, zone, kind, w, l) in [(field, "Manian Havaalanı", Zone::Airfield, Kind::Airfield, 16, 5), (jail, "Karakol Tepe Cezaevi", Zone::Prison, Kind::Prison, 3, 3)] {
            self.flatten(c, w as f32 * 0.8 + 3.0, 1.0);
            let level = self.h.at(ni(c.0, c.1)).max(4.0);
            for j in c.1 - l / 2 - 1..=c.1 + l / 2 + 2 {
                for i in c.0 - w / 2 - 1..=c.0 + w / 2 + 2 {
                    put(&mut self.h, ni(i, j), level);
                }
            }
            for j in c.1 - l / 2..=c.1 + l / 2 {
                for i in c.0 - w / 2..=c.0 + w / 2 {
                    put(&mut self.zone, ci(i, j), zone);
                }
            }
            self.places.push(Place { name, kind, node: (c.0, c.1 + l / 2 + 1), radius: w as f32 * CELL * 0.6 });
        }
        let mut beaches = 0;
        let mut rng = Rng::new(SEED + 300);
        for _ in 0..60000 {
            let (i, j) = (20 + rng.below(OLD as usize - 40) as i32, 20 + rng.below(OLD as usize - 40) as i32);
            let h = self.h.at(ni(i, j));
            let sea = self.h.at(ni(i + 2, j)).min(self.h.at(ni(i - 2, j))).min(self.h.at(ni(i, j + 2))).min(self.h.at(ni(i, j - 2)));
            let clear = used.iter().all(|a| v2((a.0 - i) as f32, (a.1 - j) as f32).len() > 34.0);
            if h > 1.2 && h < 4.0 && sea < -2.0 && self.slope(i, j) < 0.14 && clear && self.zone.at(ci(i, j)) == Zone::Wild {
                let names = [("Altınkum Plajı", Kind::Beach), ("Martı Feneri", Kind::Lighthouse), ("Sakin Koy", Kind::Beach), ("Kervan Plajı", Kind::Beach), ("Poyraz Feneri", Kind::Lighthouse)];
                let Some((name, kind)) = names.get(beaches) else { break };
                self.places.push(Place { name, kind: *kind, node: (i, j), radius: 240.0 });
                used.push((i, j));
                beaches += 1;
            }
        }
    }

    pub fn neighbours(&self, n: usize) -> impl Iterator<Item = (usize, usize, usize, u8)> + '_ {
        let (i, j) = node_ij(n);
        DIRS.into_iter()
            .enumerate()
            .flat_map(move |(d, (dx, dy))| {
                let fwd = (i + dx, j + dy);
                let back = (i - dx, j - dy);
                [(fwd, n, d), (back, ni(back.0, back.1), d)]
            })
            .filter_map(move |((a, b), owner, d)| {
                if a < LO || b < LO || a > HI || b > HI {
                    return None;
                }
                let class = self.road.get(owner).map_or(0, |r| r.at(d));
                (class > 0).then_some((ni(a, b), owner, d, class))
            })
    }

    pub fn node_urban(&self, n: usize) -> bool {
        let (i, j) = node_ij(n);
        [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().any(|(a, b)| self.zone.at(ci(i + a, j + b)).paved())
    }

    /// Nodes no road may cross because somebody farms there.
    pub fn fields(&self) -> HashSet<usize> {
        let near = |f: &Farm| {
            let (i, j) = Self::cell_of(f.mid);
            (-5..=5).flat_map(|b| (-5..=5).map(move |a| ni(i + a, j + b))).filter(|n| f.owns(self.node(*n), 34.0)).collect::<Vec<_>>()
        };
        self.farms.iter().flat_map(near).collect()
    }

    /// Lays a road; it ends early where it meets one of the nodes in `ends`.
    fn path(&mut self, s: &mut Survey, from: usize, to: usize, class: u8, ends: &[bool]) {
        let ask = [from, to, usize::from(class)];
        let way = s.book.recall(ask).map(|w| unpack(&w)).unwrap_or_else(|| {
            let way = self.trace(s, from, to, ends);
            s.book.note(ask, &pack(&way));
            way
        });
        // From the far end back to the start.
        for w in way.windows(2) {
            let ((n, code), (p, _)) = (w.at(0), w.at(1));
            let owner = if code & 8 == 0 { p } else { n };
            let urban = self.node_urban(n) && self.node_urban(p);
            if let Some(e) = self.road.get_mut(owner).and_then(|r| r.get_mut(usize::from(code & 7))) {
                *e = if urban { (*e).max(if class == HIGHWAY { AVENUE } else { STREET }) } else { (*e).max(class) };
            }
        }
    }
    fn trace(&self, s: &mut Survey, from: usize, to: usize, ends: &[bool]) -> Vec<(usize, u8)> {
        let mut to = to;
        let goal = node_ij(to);
        let guess = |n: usize| {
            let (i, j) = node_ij(n);
            v2((i - goal.0) as f32, (j - goal.1) as f32).len() * 9.0
        };
        let fields = self.fields();
        let mut heap = BinaryHeap::new();
        s.start();
        s.set(from, 0.0, from, 0);
        heap.push(Reverse(((guess(from) * 16.0) as u32, from)));
        while let Some(Reverse((_, n))) = heap.pop() {
            if n == to || ends.get(n) == Some(&true) {
                to = n;
                break;
            }
            let (i, j) = node_ij(n);
            let here = self.h.at(n);
            let base_cost = s.cost(n);
            let urban = self.node_urban(n);
            for (d, (dx, dy)) in DIRS.into_iter().enumerate() {
                for sg in [1, -1] {
                    let (a, b) = (i + dx * sg, j + dy * sg);
                    if a < 4 || b < 4 || a > OLD - 4 || b > OLD - 4 {
                        continue;
                    }
                    let m = ni(a, b);
                    let owner = if sg == 1 { n } else { m };
                    let have = self.road.get(owner).map_or(0, |r| r.at(d));
                    let h = self.h.at(m);
                    let solid = self.zone.at(ci(a, b)) == Zone::Airfield || matches!(self.zone.at(ci(a, b)), Zone::Prison | Zone::Yard | Zone::Turf);
                    if have == 0 && fields.contains(&m) {
                        continue;
                    }
                    if have == 0 && (h < -9.0 || (d > 1 && (urban || self.node_urban(m))) || (solid && m != to)) {
                        continue;
                    }
                    if d > 1 && have == 0 {
                        let (o, dd) = if d == 2 { (ni(i.min(a) + 1, j.min(b)), 3) } else { (ni(i.min(a), j.min(b)), 2) };
                        if self.road.get(o).map_or(0, |r| r.at(dd)) > 0 {
                            continue;
                        }
                    }
                    let l = if d > 1 { 1.414 } else { 1.0 };
                    let grade = (h - here).abs() / (CELL * l);
                    let mut step = l * (12.0 + grade * 420.0 + (grade - 0.1).max(0.0) * 5000.0);
                    if have > 0 {
                        step = l * if have >= AVENUE { 9.0 } else { 11.0 };
                    }
                    if have == 0 && h < 1.5 {
                        step += l * (90.0 + (1.5 - h) * 40.0);
                    }
                    let c = base_cost + step;
                    if c < s.cost(m) {
                        s.set(m, c, n, d as u8 | if sg == 1 { 0 } else { 8 });
                        heap.push(Reverse((((c + guess(m)) * 16.0) as u32, m)));
                    }
                }
            }
        }
        let mut way = Vec::new();
        if s.cost(to) == f32::MAX {
            return way;
        }
        let mut n = to;
        while n != from {
            let (p, code) = s.prev(n);
            way.push((n, code));
            n = p;
        }
        way.push((from, 0));
        way
    }

    fn link(&mut self, s: &mut Survey) {
        let id = |p: &Place| ni(p.node.0, p.node.1);
        let cities: Vec<usize> = self.places.iter().filter(|p| p.kind == Kind::City).map(id).collect();
        for (a, b) in [(0, 1), (1, 2), (0, 2)] {
            self.path(s, cities.at(a), cities.at(b), HIGHWAY, &[]);
        }
        let mut done: Vec<usize> = cities;
        let mut rest: Vec<usize> = self.places.iter().filter(|p| p.kind != Kind::City).map(id).collect();
        let gap = |a: usize, b: usize| {
            let (p, q) = (node_ij(a), node_ij(b));
            v2((p.0 - q.0) as f32, (p.1 - q.1) as f32).len()
        };
        while !rest.is_empty() {
            let mut best = (f32::MAX, 0, 0);
            for (k, r) in rest.iter().enumerate() {
                for d in &done {
                    let l = gap(*r, *d);
                    if l < best.0 {
                        best = (l, k, *d);
                    }
                }
            }
            let n = rest.swap_remove(best.1);
            self.path(s, best.2, n, COUNTRY, &[]);
            done.push(n);
        }
        let villages: Vec<usize> = self.places.iter().filter(|p| p.kind == Kind::Village).map(id).collect();
        for (k, a) in villages.iter().enumerate() {
            if let Some(b) = villages.iter().skip(k + 1).filter(|b| gap(*a, **b) > 45.0).min_by(|x, y| gap(*a, **x).total_cmp(&gap(*a, **y))) {
                self.path(s, *a, *b, COUNTRY, &[]);
            }
        }
    }

    /// Eases roads into the land and the land up to them, leaving nodes in `done` as they are.
    fn settle(&mut self, done: &[bool]) {
        let mut on_road: Vec<(usize, Vec<usize>)> = Vec::new();
        for (n, _) in self.roads().into_iter().enumerate().filter(|r| r.1 && done.get(r.0) != Some(&true)) {
            on_road.push((n, self.neighbours(n).map(|e| e.0).collect()));
        }
        for _ in 0..24 {
            for (n, near) in &on_road {
                if self.node_urban(*n) {
                    continue;
                }
                let k = 1.0 / near.len() as f32;
                let (mut h, mut p) = (0.0, V2::default());
                for m in near {
                    h += self.h.at(*m) * k;
                    p += self.node(*m) * k;
                }
                let eased = lerp(self.h.at(*n), h, 0.4).max(1.6);
                put(&mut self.h, *n, eased);
                let (i, j) = node_ij(*n);
                let o = p - base(i, j);
                let lim = CELL * 0.4;
                let moved = self.off.at(*n).lerp(v2(o.x.clamp(-lim, lim), o.y.clamp(-lim, lim)), 0.5);
                put(&mut self.off, *n, moved);
            }
        }
        for (n, _) in &on_road {
            let (i, j) = node_ij(*n);
            let h = self.h.at(*n);
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let m = ni(i + a, j + b);
                if self.neighbours(m).next().is_none() && self.h.at(m) > 0.0 {
                    let eased = lerp(self.h.at(m), h, 0.45);
                    put(&mut self.h, m, eased);
                }
            }
        }
    }
    /// How rough the open ground is, smooth beside anything built.
    pub fn roughen(&mut self) {
        let mut wild = std::mem::take(&mut self.wild);
        let w = &*self;
        let rows = std::sync::Mutex::new(wild.chunks_mut(M).enumerate().collect::<Vec<_>>());
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    while let Some((j, row)) = rows.lock().ok().and_then(|mut l| l.pop()) {
                        for (i, k) in row.iter_mut().enumerate() {
                            *k = w.wildness(j * M + i);
                        }
                    }
                });
            }
        });
        drop(rows);
        self.wild = wild;
    }
    /// How much the ground at a node may roll; not at all where something is built.
    fn wildness(&self, n: usize) -> f32 {
        let (i, j) = node_ij(n);
        let built = |a: i32, b: i32| {
            let m = ni(i + a, j + b);
            self.road.get(m).is_some_and(|r| r.iter().any(|c| *c > 0)) || self.node_urban(m) || self.zone.at(ci(i + a, j + b)) != Zone::Wild
        };
        if (-1..=1).any(|b| (-1..=1).any(|a| built(a, b))) {
            return 0.0;
        }
        smooth(1.0, 14.0, self.h.at(n)) * (0.3 + self.slope(i, j) * 2.4).min(1.6)
    }

    pub fn node(&self, n: usize) -> V2 {
        let (i, j) = node_ij(n);
        base(i, j) + self.off.at(n)
    }
    pub fn cell_of(p: V2) -> (i32, i32) {
        (((p.x + ORIGIN) / CELL).floor() as i32, ((p.y + ORIGIN) / CELL).floor() as i32)
    }

    /// Height of the ground, or of the road where a bridge or a tunnel carries it.
    pub fn height(&self, p: V2) -> f32 {
        self.deck(p).map_or_else(|| self.bed(p), |d| d.y)
    }
    /// The same for something already at a height, which may be under the bridge or on the hill above the tunnel.
    pub fn height_by(&self, p: V3) -> f32 {
        self.deck(p.xz()).filter(|d| d.holds(p.y)).map_or_else(|| self.bed(p.xz()), |d| d.y)
    }
    /// Height of the land itself.
    pub fn bed(&self, p: V2) -> f32 {
        let (x, y) = ((p.x + ORIGIN) / CELL, (p.y + ORIGIN) / CELL);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let (u, v) = (x - x.floor(), y - y.floor());
        let spline = |t: f32| {
            let (a, b) = (t * t, t * t * t);
            [(1.0 - 3.0 * t + 3.0 * a - b) / 6.0, (4.0 - 6.0 * a + 3.0 * b) / 6.0, (1.0 + 3.0 * t + 3.0 * a - 3.0 * b) / 6.0, b / 6.0]
        };
        let (wx, wy) = (spline(u), spline(v));
        let mut h = 0.0;
        for (b, ky) in wy.iter().enumerate() {
            let mut row = 0.0;
            for (a, kx) in wx.iter().enumerate() {
                row += kx * self.h.at(ni(i - 1 + a as i32, j - 1 + b as i32));
            }
            h += ky * row;
        }
        let g = |a, b| self.wild.at(ni(i + a, j + b));
        let w = lerp(lerp(g(0, 0), g(1, 0), u), lerp(g(0, 1), g(1, 1), u), v);
        if w > 0.001 {
            h += w * ((fbm(p.x * 0.017, p.y * 0.017, SEED + 7, 4, 0) - 0.5) * 34.0);
        }
        h
    }
    pub fn normal(&self, p: V2) -> V3 {
        if let Some(d) = self.deck(p) {
            return v3(-d.along.x * d.grade, 1.0, -d.along.y * d.grade).norm();
        }
        let e = 1.5;
        let d = |q: V2| self.bed(p + q) - self.bed(p - q);
        v3(-d(v2(e, 0.0)), 2.0 * e, -d(v2(0.0, e))).norm()
    }

    pub fn edge(&self, a: usize, dir: usize) -> Option<Edge> {
        let class = self.road.get(a)?.at(dir);
        if class == 0 {
            return None;
        }
        let (i, j) = node_ij(a);
        let (dx, dy) = DIRS.at(dir);
        let b = ni(i + dx, j + dy);
        let (p, q) = (self.node(a), self.node(b));
        if self.node_urban(a) && self.node_urban(b) {
            return Some(Edge { a, dir, class, pts: vec![p, q] });
        }
        let tangent = |n: usize, other: usize, sign: f32| {
            let mut it = self.neighbours(n).filter(|e| e.0 != other);
            match (it.next(), it.next()) {
                (Some(e), None) if !self.node_urban(n) => (self.node(other) - self.node(e.0)) * (0.5 * sign),
                _ => q - p,
            }
        };
        let (t0, t1) = (tangent(a, b, 1.0), tangent(b, a, -1.0));
        let pts = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                let (t2, t3) = (t * t, t * t * t);
                p * (2.0 * t3 - 3.0 * t2 + 1.0) + t0 * (t3 - 2.0 * t2 + t) + q * (3.0 * t2 - 2.0 * t3) + t1 * (t3 - t2)
            })
            .collect();
        Some(Edge { a, dir, class, pts })
    }

    pub fn edges_in(&self, i0: i32, j0: i32, i1: i32, j1: i32) -> Vec<Edge> {
        let mut out = Vec::new();
        for j in j0.max(LO)..=j1.min(HI) {
            for i in i0.max(LO)..=i1.min(HI) {
                for d in 0..4 {
                    out.extend(self.edge(ni(i, j), d));
                }
            }
        }
        out
    }
    pub fn edges_near(&self, p: V2) -> Vec<Edge> {
        let (i, j) = Self::cell_of(p);
        self.edges_in(i - 1, j - 1, i + 2, j + 1)
    }

    /// The paved cell whose warped quad contains `p`.
    pub fn block_at(&self, p: V2) -> Option<(i32, i32)> {
        let (i, j) = Self::cell_of(p);
        for b in -1..=1 {
            for a in -1..=1 {
                let c = (i + a, j + b);
                if self.zone.at(ci(c.0, c.1)).paved() && inside(&self.corners(c), p) {
                    return Some(c);
                }
            }
        }
        None
    }
    pub fn corners(&self, (i, j): (i32, i32)) -> [V2; 4] {
        [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| self.node(ni(i + a, j + b)))
    }
    /// Road class on each side of a cell, in corner order.
    pub fn sides(&self, (i, j): (i32, i32)) -> [u8; 4] {
        [(i, j, 0), (i + 1, j, 1), (i, j + 1, 0), (i, j, 1)].map(|(a, b, d)| self.road.get(ni(a, b)).map_or(0, |r| r.at(d)))
    }
    /// Walkable ground height and the surface underfoot: 0 soil, 1 road, 2 pavement, 3 sand.
    pub fn ground(&self, p: V2) -> (f32, u8) {
        self.deck(p).map_or_else(|| self.soil(p), |d| (d.y, 1))
    }
    /// The same for somebody at a height, who may stand under the bridge or on the hill above the tunnel.
    pub fn ground_by(&self, p: V3) -> (f32, u8) {
        self.deck(p.xz()).filter(|d| d.holds(p.y)).map_or_else(|| self.soil(p.xz()), |d| (d.y, 1))
    }
    fn soil(&self, p: V2) -> (f32, u8) {
        let h = self.bed(p);
        let (i, j) = Self::cell_of(p);
        let built = (-1..=1).any(|b| (-1..=1).any(|a| self.zone.at(ci(i + a, j + b)).paved()));
        if built && let Some(c) = self.block_at(p) {
            let inner = inset(self.corners(c), self.sides(c).map(|k| HALF_W.at(k as usize)));
            return if inside(&inner, p) { (h + 0.14, 2) } else { (h, 1) };
        }
        let on = self.deck(p).is_none() && self.edges_near(p).iter().any(|e| e.nearest(p).0 < HALF_W.at(e.class as usize) + 0.4);
        (
            h,
            if on {
                1
            } else if h < 3.2 {
                3
            } else {
                0
            },
        )
    }
    pub fn place_near(&self, p: V2) -> Option<&Place> {
        self.places.iter().filter(|q| (self.node(ni(q.node.0, q.node.1)) - p).len() < q.radius).min_by(|a, b| a.radius.total_cmp(&b.radius))
    }
    /// The cities, in the order of their owner numbers.
    pub fn cities(&self) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(|p| p.kind == Kind::City)
    }
    pub fn district(&self, p: V2) -> &'static str {
        let (i, j) = Self::cell_of(p);
        let own = self.owner.at(ci(i, j));
        let zone = self.zone.at(ci(i, j));
        match (own, zone) {
            (_, z) if is_city(own) => {
                let k = own as usize - 1;
                let names: [&str; CITIES] = match z {
                    Zone::Center => ["Meydan", "Kale İçi", "Çarşı", "Buğday Meydanı", "Saat Kulesi", "Palmiye Meydanı", "Kemerli Çarşı"],
                    Zone::Old => ["Eski Liman", "Kale İçi", "Bakırcılar", "Zahireciler", "Ahşap Konaklar", "Balıkçılar", "Taş Sokaklar"],
                    Zone::Housing => ["Yeni Mahalle", "Alt Mahalle", "İşçi Blokları", "Traktör Blokları", "Vadi Evleri", "Akdere", "Ihlamur"],
                    Zone::Suburb => ["Bağ Evleri", "Yamaç", "İstasyon", "Harman Yeri", "Kozalak", "Yelkenli", "Sarnıç"],
                    Zone::Industry => ["Tersane", "Taş Ocağı", "Dökümhane", "Un Fabrikaları", "Hızarhane", "Konserveciler", "Fıçıhane"],
                    Zone::Port => ["Rıhtım", "Rıhtım", "Ambarlar", "Silolar", "Göl İskelesi", "Balık Hali", "Yük İskelesi"],
                    Zone::Park => ["Çınaraltı", "Seyir Terası", "Halk Bahçesi", "Gelincik Parkı", "Ladin Korusu", "Kordon Bahçesi", "Asma Bahçesi"],
                    _ => ["Saat Meydanı", "Hisar Meydanı", "Pazar Yeri", "Değirmen Meydanı", "Çeşme Başı", "Fener Meydanı", "Sütunlu Meydan"],
                };
                names.at(k)
            }
            _ => self.place_near(p).map_or("", |q| q.name),
        }
    }
}

pub fn inside(q: &[V2; 4], p: V2) -> bool {
    let [a, b, c, d] = *q;
    [(a, b), (b, c), (c, d), (d, a)].iter().all(|(s, e)| (*e - *s).cross(p - *s) >= 0.0)
}
/// Moves each side of a convex quad inwards by its own distance.
pub fn inset(q: [V2; 4], d: [f32; 4]) -> [V2; 4] {
    let [a, b, c, e] = q;
    let lines = [(a, b, d[0]), (b, c, d[1]), (c, e, d[2]), (e, a, d[3])].map(|(p, r, k)| {
        let t = (r - p).norm();
        (p + t.perp() * k, t)
    });
    let meet = |(p, t): (V2, V2), (r, s): (V2, V2)| {
        let k = t.cross(s);
        if k.abs() < 1e-4 { r } else { p + t * ((r - p).cross(s) / k) }
    };
    let [l0, l1, l2, l3] = lines;
    [meet(l3, l0), meet(l0, l1), meet(l1, l2), meet(l2, l3)]
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Sums up the first country in squares of 16 cells: ground, roads and every building.
    fn squares(w: &World) -> Vec<u64> {
        let mix = |a: u64, b: u32| (a ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
        let mut out = vec![0xcbf2_9ce4_8422_2325u64; 1024];
        for (i, j) in (0..512).flat_map(|j| (0..512).map(move |i| (i, j))) {
            let (n, c) = (ni(i, j), ci(i, j));
            let k = (j / 16 * 32 + i / 16) as usize;
            let new = w.land.at(c) > 0;
            let mut d = mix(mix(out.at(k), if new { 0 } else { w.zone.at(c) as u32 }), if new { 0 } else { u32::from(w.owner.at(c)) });
            if new {
                put(&mut out, k, d);
                continue;
            }
            let h = w.h.at(n);
            if h > 0.0 {
                let (o, road) = (w.off.at(n), w.road.at(n));
                d = [h.to_bits(), w.wild.at(n).to_bits(), o.x.to_bits(), o.y.to_bits(), u32::from_le_bytes(road)].into_iter().fold(d, mix);
            }
            for b in crate::city::buildings(w, (i, j)) {
                d = mix(mix(d, b.id), b.usage as u32);
                d = b.q.iter().flat_map(|q| [q.x.to_bits(), q.y.to_bits()]).chain([b.y.to_bits(), b.floors]).fold(d, mix);
            }
            put(&mut out, k, d);
        }
        out
    }
    /// What saved games refer to by number or by place, in order.
    fn roll(w: &World) -> Vec<String> {
        let mut out: Vec<String> = w.places.iter().map(|p| format!("place {} {} {}", p.name, p.node.0, p.node.1)).collect();
        out.extend(w.farms.iter().map(|f| format!("farm {:.2} {:.2}", f.mid.x, f.mid.y)));
        out.extend(w.schools.iter().map(|s| format!("school {} {} {}", s.name, s.cell.0, s.cell.1)));
        out.extend(w.offices.iter().map(|o| format!("office {} {}", o.0, o.1)));
        out.extend(w.posts.iter().map(|o| format!("post {} {}", o.0, o.1)));
        out.extend(w.hubs.iter().map(|o| format!("hub {} {:?}", o.0, o.1)));
        out
    }
    #[test]
    fn the_first_country_stays_as_it_was() {
        let w = World::generate();
        let text = include_str!("old.txt");
        let was: Vec<u64> = text.lines().take(32).flat_map(str::split_whitespace).filter_map(|d| u64::from_str_radix(d, 16).ok()).collect();
        let changed: Vec<(usize, usize)> = squares(&w).iter().zip(&was).enumerate().filter(|(_, (a, b))| a != b).map(|(k, _)| (k % 32 * 16, k / 32 * 16)).collect();
        println!("{} of {} squares changed: {changed:?}", changed.len(), was.len());
        // The only exceptions are the bays where a new road comes ashore, and every house there keeps its number and its use.
        let shores = [(224, 32), (464, 176), (480, 176), (32, 240), (272, 448), (272, 464)];
        assert!(was.len() == 1024 && changed.iter().all(|c| shores.contains(c)));
        let first = World::raised(false);
        let homes = |w: &World| {
            let cells = shores.iter().flat_map(|(a, b)| (0..256).map(move |k| ((a + k % 16) as i32, (b + k / 16) as i32)));
            cells.flat_map(|c| crate::city::buildings(w, c)).map(|b| (b.id, b.usage, b.q[0].lerp(b.q[2], 0.5).at(b.y))).collect::<Vec<_>>()
        };
        let (now, was) = (homes(&w), homes(&first));
        let moved = now.iter().zip(&was).map(|(a, b)| (a.2 - b.2).len()).fold(0.0, f32::max);
        println!("{} homes on the shores, moved by {moved:.2} m at most", now.len());
        assert!(now.len() == was.len() && now.iter().zip(&was).all(|(a, b)| (a.0, a.1) == (b.0, b.1)) && moved < 4.0);
        let now: std::collections::HashSet<String> = roll(&w).into_iter().collect();
        let gone: Vec<&str> = text.lines().skip(32).filter(|l| !now.contains(*l)).collect();
        assert!(gone.is_empty(), "{gone:?}");
    }
    #[test]
    fn every_place_is_dry_and_reachable() {
        let clock = std::time::Instant::now();
        let w = World::generate();
        println!("made in {:.0} ms, {} farms", clock.elapsed().as_secs_f32() * 1000.0, w.farms.len());
        let start = w.places.first().map_or(0, |p| crate::agents::road_node(&w, w.node(ni(p.node.0, p.node.1))));
        for p in &w.places {
            let c = w.node(ni(p.node.0, p.node.1));
            let n = crate::agents::road_node(&w, c);
            let gap = (w.node(n) - c).len();
            println!("{} {:?} {:?} h {:.0} road {gap:.0}", p.name, p.kind, p.node, w.height(c));
            assert!(w.height(c) > 0.0, "{} is under water", p.name);
            assert!(gap < 130.0, "{} has no road", p.name);
            assert!(!crate::agents::route(&w, start, n).is_empty(), "{} is cut off", p.name);
        }
    }
}
