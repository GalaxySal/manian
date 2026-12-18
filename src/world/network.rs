use super::geo::{chaikin, point_in_poly, resample, rnd, seg_closest, seg_intersect};
use super::names;
use super::plan::{CityKind, Plan};
use super::roads::{Builder, RoadClass, Spec};
use super::terrain::Terrain;
use super::{CELL, CELLS, MAP};
use crate::math::{PI, Vec2, vec2};
use crate::noise::{fbm2, hash2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DistrictKind {
    Waterfront,
    Bazaar,
    Centre,
    Business,
    Boulevard,
    Hillside,
    Apartments,
    Industrial,
    Port,
    Stadium,
    Suburb,
    Citadel,
    OldTown,
    MassHousing,
    RailYard,
    PowerPlant,
    BeachFront,
    Village,
    Prison,
}

impl DistrictKind {
    fn pattern(self) -> (f32, f32, f32, f32, bool) {
        match self {
            DistrictKind::Waterfront => (80.0, 58.0, 6.0, 0.05, false),
            DistrictKind::Bazaar | DistrictKind::OldTown => (58.0, 42.0, 14.0, 0.22, true),
            DistrictKind::Citadel => (48.0, 36.0, 10.0, 0.3, true),
            DistrictKind::Centre => (96.0, 72.0, 8.0, 0.04, false),
            DistrictKind::Business => (140.0, 110.0, 5.0, 0.05, false),
            DistrictKind::Boulevard => (112.0, 78.0, 3.0, 0.02, false),
            DistrictKind::Hillside => (66.0, 46.0, 16.0, 0.2, true),
            DistrictKind::Apartments => (88.0, 66.0, 14.0, 0.08, false),
            DistrictKind::Industrial | DistrictKind::RailYard => (210.0, 150.0, 10.0, 0.15, false),
            DistrictKind::MassHousing => (230.0, 170.0, 8.0, 0.05, false),
            DistrictKind::Suburb => (92.0, 62.0, 22.0, 0.12, false),
            DistrictKind::BeachFront => (92.0, 56.0, 6.0, 0.05, false),
            DistrictKind::Village => (70.0, 55.0, 18.0, 0.35, true),
            DistrictKind::Stadium => (96.0, 70.0, 12.0, 0.1, false),
            DistrictKind::PowerPlant => (210.0, 150.0, 10.0, 0.15, false),
            DistrictKind::Port | DistrictKind::Prison => (300.0, 300.0, 0.0, 1.0, false),
        }
    }
}

#[derive(Clone, Debug)]
pub struct District {
    pub id: u16,
    pub name: String,
    pub kind: DistrictKind,
    pub city: Option<CityKind>,
    pub village: Option<u16>,
    pub center: Vec2,
    pub radius: f32,
    pub orient: f32,
}

#[derive(Clone, Debug)]
pub struct Village {
    pub name: &'static str,
    pub center: Vec2,
    pub radius: f32,
    pub district: u16,
}

pub struct Layout {
    pub districts: Vec<District>,
    pub district_map: Vec<u16>,
    pub villages: Vec<Village>,
    pub rails: Vec<Vec<Vec2>>,
    pub stations: Vec<Vec2>,
    pub plazas: Vec<(Vec2, f32)>,
    pub reserved: Vec<(Vec2, f32)>,
    pub stadium: Vec2,
    pub power_plant: Vec2,
}

pub const NO_DISTRICT: u16 = u16::MAX;
const AG: usize = 256;
const AS: f32 = MAP / AG as f32;

struct SegGrid {
    segs: Vec<(Vec2, Vec2)>,
    buckets: Vec<Vec<u32>>,
}

impl SegGrid {
    fn new(segs: Vec<(Vec2, Vec2)>) -> SegGrid {
        let mut buckets = vec![Vec::new(); 150 * 150];
        let c = |v: f32| (v / 200.0).floor().clamp(0.0, 149.0) as usize;
        for (k, (a, b)) in segs.iter().enumerate() {
            for z in c(a.y.min(b.y) - 30.0)..=c(a.y.max(b.y) + 30.0) {
                for x in c(a.x.min(b.x) - 30.0)..=c(a.x.max(b.x) + 30.0) {
                    if let Some(v) = buckets.get_mut(z * 150 + x) {
                        v.push(k as u32);
                    }
                }
            }
        }
        SegGrid { segs, buckets }
    }
    fn near(&self, p: Vec2) -> impl Iterator<Item = &(Vec2, Vec2)> {
        let c = |v: f32| (v / 200.0).floor().clamp(0.0, 149.0) as usize;
        self.buckets.get(c(p.y) * 150 + c(p.x)).into_iter().flatten().filter_map(|k| self.segs.get(*k as usize))
    }
    fn crosses(&self, a: Vec2, b: Vec2) -> bool {
        self.near((a + b) * 0.5).any(|(c, d)| seg_intersect(a, b, *c, *d).is_some()) || self.near(a).any(|(c, d)| seg_intersect(a, b, *c, *d).is_some())
    }
    fn dist(&self, p: Vec2) -> f32 {
        self.near(p).map(|(a, b)| seg_closest(p, *a, *b).1.sqrt()).fold(1e9, f32::min)
    }
}

pub struct Env<'a> {
    pub plan: &'a Plan,
    pub ter: &'a Terrain,
    river: SegGrid,
    rail: SegGrid,
    ah: Vec<f32>,
    awet: Vec<bool>,
    acw: Vec<f32>,
}

impl Env<'_> {
    pub fn water_near(&self, p: Vec2, margin: f32) -> bool {
        if self.ter.coast_d(p) < margin || self.plan.lake_shape(p) < 1.08 {
            return true;
        }
        self.river.dist(p) < margin + 25.0
    }
}

fn astar(env: &Env, a: Vec2, b: Vec2, slope_cost: f32, city_pen: f32) -> Option<Vec<Vec2>> {
    let idx = |p: Vec2| ((p.x / AS).clamp(0.0, (AG - 1) as f32) as usize, (p.y / AS).clamp(0.0, (AG - 1) as f32) as usize);
    let (sx, sz) = idx(a);
    let (tx, tz) = idx(b);
    let h = &env.ah;
    let wet = &env.awet;
    let goal = tz * AG + tx;
    let mut dist = vec![f32::MAX; AG * AG];
    let mut prev = vec![u32::MAX; AG * AG];
    let mut heap = BinaryHeap::new();
    let start = sz * AG + sx;
    if let Some(d) = dist.get_mut(start) {
        *d = 0.0;
    }
    heap.push(Reverse((0u32, start as u32)));
    let hfun = |i: usize| {
        let (x, z) = (i % AG, i / AG);
        ((x as f32 - tx as f32).hypot(z as f32 - tz as f32)) * AS
    };
    while let Some(Reverse((_, cur))) = heap.pop() {
        let cur = cur as usize;
        if cur == goal {
            break;
        }
        let dc = dist.get(cur).copied().unwrap_or(f32::MAX);
        let (x, z) = (cur % AG, cur / AG);
        let hc = h.get(cur).copied().unwrap_or(0.0);
        for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let nx = x as i32 + dx;
            let nz = z as i32 + dz;
            if nx < 0 || nz < 0 || nx >= AG as i32 || nz >= AG as i32 {
                continue;
            }
            let ni = nz as usize * AG + nx as usize;
            if wet.get(ni).copied().unwrap_or(true) && ni != goal {
                continue;
            }
            let len = if dx != 0 && dz != 0 { AS * std::f32::consts::SQRT_2 } else { AS };
            let slope = (h.get(ni).copied().unwrap_or(0.0) - hc).abs() / len;
            let c = len * (1.0 + slope_cost * slope * slope * 100.0 + if slope > 0.12 { 30.0 } else { 0.0 } + env.acw.get(ni).copied().unwrap_or(0.0) * city_pen);
            let nd = dc + c;
            if nd < dist.get(ni).copied().unwrap_or(0.0) {
                if let Some(d) = dist.get_mut(ni) {
                    *d = nd;
                }
                if let Some(p) = prev.get_mut(ni) {
                    *p = cur as u32;
                }
                heap.push(Reverse(((nd + hfun(ni)).to_bits(), ni as u32)));
            }
        }
    }
    if prev.get(goal).copied().unwrap_or(u32::MAX) == u32::MAX {
        return None;
    }
    let mut path = Vec::new();
    let mut c = goal;
    while c != start {
        path.push(vec2((c % AG) as f32 * AS + AS * 0.5, (c / AG) as f32 * AS + AS * 0.5));
        c = prev.get(c).copied().unwrap_or(start as u32) as usize;
        if path.len() > AG * AG {
            return None;
        }
    }
    path.reverse();
    let mut pts = vec![a];
    pts.extend(path.iter().enumerate().filter(|(i, _)| i % 3 == 1).map(|(_, p)| *p));
    pts.push(b);
    Some(resample(&chaikin(&pts, 3), 30.0))
}

fn district_templates(kind: CityKind) -> Vec<(f32, f32, DistrictKind)> {
    use DistrictKind as D;
    match kind {
        CityKind::Port => vec![
            (0.0, 420.0, D::Waterfront),
            (-950.0, 80.0, D::Bazaar),
            (500.0, -320.0, D::Centre),
            (1750.0, -520.0, D::Business),
            (1900.0, 380.0, D::Boulevard),
            (-1550.0, -1250.0, D::Hillside),
            (250.0, -2350.0, D::Hillside),
            (-300.0, -1350.0, D::Apartments),
            (1300.0, -1650.0, D::Apartments),
            (2800.0, -650.0, D::Apartments),
            (-2600.0, -150.0, D::Industrial),
            (2600.0, -2150.0, D::Stadium),
            (3300.0, -1500.0, D::Suburb),
            (-2900.0, -1700.0, D::Suburb),
        ],
        CityKind::Hill => vec![
            (-150.0, -650.0, D::Citadel),
            (-100.0, -250.0, D::OldTown),
            (450.0, 250.0, D::Bazaar),
            (700.0, -450.0, D::Hillside),
            (-800.0, -100.0, D::Hillside),
            (1000.0, 800.0, D::Apartments),
            (-900.0, 850.0, D::Suburb),
            (200.0, 1300.0, D::Apartments),
        ],
        CityKind::Industrial => vec![
            (0.0, 0.0, D::OldTown),
            (-650.0, 700.0, D::RailYard),
            (1900.0, 800.0, D::Industrial),
            (-1300.0, -800.0, D::MassHousing),
            (-1600.0, 700.0, D::MassHousing),
            (1200.0, -1400.0, D::MassHousing),
            (2400.0, -1100.0, D::PowerPlant),
            (-300.0, 1900.0, D::Industrial),
            (750.0, 250.0, D::Centre),
            (-2300.0, -100.0, D::Suburb),
        ],
        CityKind::Beach => vec![(0.0, 160.0, D::BeachFront), (0.0, -380.0, D::Centre), (950.0, -200.0, D::BeachFront), (-950.0, -150.0, D::BeachFront), (300.0, -800.0, D::Suburb)],
    }
}

fn district_names(kind: CityKind) -> &'static [&'static str] {
    match kind {
        CityKind::Port => &names::PORT_DISTRICTS,
        CityKind::Hill => &names::HILL_DISTRICTS,
        CityKind::Industrial => &names::IND_DISTRICTS,
        CityKind::Beach => &["Plaj", "Çarşı", "Doğu Plajı", "Batı Plajı", "Bağevleri"],
    }
}

pub fn build(plan: &Plan, ter: &Terrain) -> (Builder, Layout) {
    let seed = plan.seed;
    let mut rsegs = Vec::new();
    for r in &ter.rivers {
        for w in r.pts.windows(2) {
            if let [a, b] = w {
                rsegs.push((*a, *b));
            }
        }
    }
    let mut ah = vec![0.0f32; AG * AG];
    let mut awet = vec![false; AG * AG];
    let mut acw = vec![0.0f32; AG * AG];
    for (i, ((h, w), c)) in ah.iter_mut().zip(awet.iter_mut()).zip(acw.iter_mut()).enumerate() {
        let p = vec2(((i % AG) as f32 + 0.5) * AS, ((i / AG) as f32 + 0.5) * AS);
        *h = ter.base_height(p.x, p.y);
        *w = ter.coast_d(p) < 60.0 || plan.lake_shape(p) < 1.15;
        *c = plan.city_weight(p).0;
    }
    let mut env = Env { plan, ter, river: SegGrid::new(rsegs), rail: SegGrid::new(Vec::new()), ah, awet, acw };

    let mut districts: Vec<District> = Vec::new();
    for c in &plan.cities {
        let names_list = district_names(c.kind);
        let scale = c.radius / match c.kind {
            CityKind::Port => 3600.0,
            CityKind::Hill => 2000.0,
            CityKind::Industrial => 2800.0,
            CityKind::Beach => 1500.0,
        };
        for (k, (dx, dz, kind)) in district_templates(c.kind).into_iter().enumerate() {
            let mut p = c.center + vec2(dx, dz) * scale;
            for _ in 0..40 {
                if ter.coast_d(p) > 150.0 {
                    break;
                }
                p.y -= 40.0;
            }
            let g = vec2(ter.base_height(p.x + 20.0, p.y) - ter.base_height(p.x - 20.0, p.y), ter.base_height(p.x, p.y + 20.0) - ter.base_height(p.x, p.y - 20.0));
            let orient = match kind {
                DistrictKind::Hillside | DistrictKind::OldTown | DistrictKind::Citadel | DistrictKind::Bazaar if g.length() > 0.4 => g.y.atan2(g.x) + PI * 0.5,
                _ => {
                    let cg = vec2(ter.coast_d(p + vec2(60.0, 0.0)) - ter.coast_d(p - vec2(60.0, 0.0)), ter.coast_d(p + vec2(0.0, 60.0)) - ter.coast_d(p - vec2(0.0, 60.0)));
                    if c.kind == CityKind::Port || c.kind == CityKind::Beach { cg.y.atan2(cg.x) } else { 0.12 + rnd(seed, k as i32, 9) * 0.3 }
                }
            };
            let name = names_list.get(k).copied().unwrap_or(c.name).to_string();
            districts.push(District { id: districts.len() as u16, name, kind, city: Some(c.kind), village: None, center: p, radius: c.radius * 0.45, orient });
        }
    }
    let mut villages = Vec::new();
    let mut vnames: Vec<&'static str> = names::VILLAGES.to_vec();
    for i in (1..vnames.len()).rev() {
        let j = (hash2(i as i32, 7, seed) as usize) % (i + 1);
        vnames.swap(i, j);
    }
    for site in &plan.village_sites {
        let ok = ter.coast_d(*site) > 250.0
            && plan.cities.iter().all(|c| c.center.distance(*site) > c.radius * 1.35)
            && ter.base_height(site.x, site.y) < 950.0
            && !env.water_near(*site, 120.0)
            && villages.iter().all(|v: &Village| v.center.distance(*site) > 2500.0);
        if !ok {
            continue;
        }
        let Some(name) = vnames.get(villages.len()).copied() else { break };
        let id = districts.len() as u16;
        districts.push(District { id, name: name.to_string(), kind: DistrictKind::Village, city: None, village: Some(villages.len() as u16), center: *site, radius: 420.0, orient: rnd(seed, villages.len() as i32, 3) * PI });
        villages.push(Village { name, center: *site, radius: 420.0, district: id });
    }
    let prison_id = districts.len() as u16;
    districts.push(District { id: prison_id, name: names::PRISON.to_string(), kind: DistrictKind::Prison, city: None, village: None, center: plan.prison, radius: 450.0, orient: 0.2 });

    let mut district_map = vec![NO_DISTRICT; CELLS * CELLS];
    let dref = &districts;
    let terminal = ter.terminal;
    super::terrain::par_rows(&mut district_map, CELLS, &|j, row| {
        for (i, cell) in row.iter_mut().enumerate() {
            let p = vec2((i as f32 + 0.5) * CELL, (j as f32 + 0.5) * CELL);
            let near_city = plan.cities.iter().find(|c| c.center.distance(p) < c.radius * 1.4);
            let near_other = dref.iter().any(|d| d.city.is_none() && d.center.distance(p) < d.radius + 300.0);
            if near_city.is_none() && !near_other {
                continue;
            }
            if ter.coast_d(p) < 0.0 {
                continue;
            }
            if point_in_poly(p, &terminal) {
                *cell = u16::MAX - 1;
                continue;
            }
            let warp = vec2(fbm2(p * (1.0 / 700.0), 2, 2.0, 0.5, seed ^ 31), fbm2(p * (1.0 / 700.0), 2, 2.0, 0.5, seed ^ 32)) * 260.0;
            let q = p + warp;
            let city_lim = near_city.map(|c| (c.kind, plan.city_radius(c, p) * 1.02));
            let mut best = (f32::MAX, NO_DISTRICT);
            for d in dref {
                let ok = match (d.city, city_lim) {
                    (Some(k), Some((ck, lim))) => k == ck && plan.city(k).is_some_and(|c| c.center.distance(q) <= lim),
                    (Some(_), None) => false,
                    (None, _) => d.center.distance(q) <= d.radius,
                };
                if !ok {
                    continue;
                }
                let dd = d.center.distance(q);
                if dd < best.0 {
                    best = (dd, d.id);
                }
            }
            *cell = best.1;
        }
    });
    let port_id = districts.len() as u16;
    districts.push(District {
        id: port_id,
        name: "Konteyner Limanı".to_string(),
        kind: DistrictKind::Port,
        city: Some(CityKind::Port),
        village: None,
        center: (ter.terminal[0] + ter.terminal[2]) * 0.5,
        radius: 700.0,
        orient: 0.0,
    });
    for c in district_map.iter_mut() {
        if *c == u16::MAX - 1 {
            *c = port_id;
        }
    }

    let stadium = districts.iter().find(|d| d.kind == DistrictKind::Stadium).map_or(Vec2::ZERO, |d| d.center);
    let power_plant = districts.iter().find(|d| d.kind == DistrictKind::PowerPlant).map_or(Vec2::ZERO, |d| d.center);
    let mut reserved = vec![(stadium, 230.0), (power_plant, 380.0), (plan.prison, 330.0)];
    let mut plazas = Vec::new();
    for v in &villages {
        plazas.push((v.center, 26.0));
    }
    let mut b = Builder::new();
    let mut name_id = 0u32;
    let mut next_name = || {
        name_id += 1;
        name_id
    };

    let port = plan.city(CityKind::Port).map_or(Vec2::ZERO, |c| c.center);
    let port_r = plan.city(CityKind::Port).map_or(1.0, |c| c.radius);
    let hill = plan.city(CityKind::Hill).map_or(Vec2::ZERO, |c| c.center);
    let hill_r = plan.city(CityKind::Hill).map_or(1.0, |c| c.radius);
    let ind = plan.city(CityKind::Industrial).map_or(Vec2::ZERO, |c| c.center);
    let ind_r = plan.city(CityKind::Industrial).map_or(1.0, |c| c.radius);
    let beach = plan.city(CityKind::Beach).map_or(Vec2::ZERO, |c| c.center);

    let m_hill = land_point(&env, hill, port - hill, hill_r * 0.95);
    let m_port = land_point(&env, port, vec2(0.1, -1.0), port_r * 0.92);
    let m_ind = land_point(&env, ind, port - ind, ind_r * 0.95);
    for (a, z) in [(m_hill, m_port), (m_port, m_ind)] {
        if let Some(path) = astar(&env, a, z, 6.0, 25.0) {
            let s = Spec { class: RoadClass::Motorway, name: next_name() };
            b.add(&path, s);
        }
    }

    let st_port = land_point(&env, port, vec2(1.0, -0.2), port_r * 0.6);
    let st_ind = ind + vec2(-650.0, 700.0) * (ind_r / 2800.0);
    let mut rails = Vec::new();
    if let Some(path) = astar(&env, st_port, st_ind, 14.0, 4.0) {
        rails.push(path);
    }
    let stations = vec![st_port, st_ind];
    let mut rail_segs = Vec::new();
    for r in &rails {
        for w in r.windows(2) {
            if let [a, c] = w {
                rail_segs.push((*a, *c));
            }
        }
    }
    env.rail = SegGrid::new(rail_segs);

    for c in &plan.cities {
        let n_rad = match c.kind {
            CityKind::Port => 9,
            CityKind::Industrial => 8,
            CityKind::Hill => 6,
            CityKind::Beach => 4,
        };
        let mut targets: Vec<Vec2> = Vec::new();
        for (m, k) in [(m_hill, CityKind::Hill), (m_port, CityKind::Port), (m_ind, CityKind::Industrial)] {
            if k == c.kind {
                targets.push(m);
            }
        }
        for i in 0..n_rad {
            let a = i as f32 / n_rad as f32 * 2.0 * PI + rnd(seed, i, c.radius as i32) * 0.4;
            targets.push(c.center + vec2(a.cos(), a.sin()) * c.radius * 1.02);
        }
        let class = if c.kind == CityKind::Hill || c.kind == CityKind::Beach { RoadClass::Collector } else { RoadClass::Arterial };
        for (ti, t) in targets.iter().enumerate() {
            let mut pts = Vec::new();
            let steps = (c.center.distance(*t) / 90.0) as i32;
            let dir = (*t - c.center).normalize_or_zero();
            for k in 0..=steps {
                let f = k as f32 / steps.max(1) as f32;
                let base = c.center.lerp(*t, f);
                let wig = fbm2(base * (1.0 / 900.0), 2, 2.0, 0.5, seed ^ ti as u32) * 160.0 * (f * (1.0 - f) * 4.0);
                let p = base + dir.perp() * wig;
                if env.water_near(p, 40.0) && k > 0 {
                    break;
                }
                pts.push(p);
            }
            if let (Some(l), true) = (pts.last().copied(), ti == 0 && targets.len() > n_rad as usize)
                && l.distance(*t) > 1.0 {
                    pts.push(*t);
                }
            if pts.len() >= 3 {
                b.add(&pts, Spec { class: if ti == 0 && targets.len() > n_rad as usize { RoadClass::Arterial } else { class }, name: next_name() });
            }
        }
        if c.kind != CityKind::Beach {
            let rr = c.radius * 0.5;
            let mut arc = Vec::new();
            let nm = next_name();
            for k in 0..=72 {
                let a = k as f32 / 72.0 * 2.0 * PI;
                let p = c.center + vec2(a.cos(), a.sin()) * rr * (1.0 + 0.12 * fbm2(vec2(a.cos(), a.sin()) * 2.0, 2, 2.0, 0.5, seed ^ 3));
                if env.water_near(p, 60.0) {
                    if arc.len() > 4 {
                        b.add(&arc, Spec { class, name: nm });
                    }
                    arc.clear();
                } else {
                    arc.push(p);
                }
            }
            if arc.len() > 4 {
                b.add(&arc, Spec { class, name: nm });
            }
        }
        if c.kind == CityKind::Port || c.kind == CityKind::Beach {
            let off = if c.kind == CityKind::Port { 70.0 } else { 140.0 };
            let mut line = Vec::new();
            let nm = next_name();
            let mut x = c.center.x - c.radius;
            while x <= c.center.x + c.radius {
                let mut z = c.center.y - c.radius * 0.5;
                let mut found = None;
                while z < c.center.y + c.radius {
                    if ter.coast_d(vec2(x, z)) < off {
                        found = Some(vec2(x, z - 10.0));
                        break;
                    }
                    z += 10.0;
                }
                match found {
                    Some(p) if line.last().is_none_or(|q: &Vec2| q.distance(p) < 140.0) && p.distance(c.center) < c.radius => line.push(p),
                    _ => {
                        if line.len() > 4 {
                            b.add(&chaikin(&line, 2), Spec { class: RoadClass::Arterial, name: nm });
                        }
                        line.clear();
                        if let Some(p) = found.filter(|p| p.distance(c.center) < c.radius) {
                            line.push(p);
                        }
                    }
                }
                x += 60.0;
            }
            if line.len() > 4 {
                b.add(&chaikin(&line, 2), Spec { class: RoadClass::Arterial, name: nm });
            }
        }
    }

    let connect = |b: &mut Builder, from: Vec2, to: Vec2, class: RoadClass, nm: u32| -> bool {
        let Some(path) = astar(&env, from, to, if class == RoadClass::Track { 3.0 } else { 5.0 }, 1.0) else { return false };
        let mut pts = path;
        if let Some(n) = b.nearest_node(from, 300.0).and_then(|n| b.nodes.get(n as usize)).map(|n| n.0)
            && let Some(f) = pts.first_mut() {
                *f = n;
            }
        if let Some(n) = b.nearest_node(to, 300.0).and_then(|n| b.nodes.get(n as usize)).map(|n| n.0)
            && let Some(l) = pts.last_mut() {
                *l = n;
            }
        b.add(&pts, Spec { class, name: nm })
    };
    let city_edge = |c: Vec2, r: f32, toward: Vec2| land_point(&env, c, toward - c, r * 1.0);
    let dam_mid = (ter.dam.0 + ter.dam.1) * 0.5;
    let dam_road = dam_mid + (dam_mid - plan.lake.center).normalize_or_zero() * 220.0;
    let pass_n = plan.pass + vec2(0.0, -900.0);
    let routes = [
        (city_edge(hill, hill_r, dam_road), dam_road),
        (dam_road, plan.pass + vec2(0.0, 1200.0)),
        (plan.pass + vec2(0.0, 1200.0), pass_n),
        (plan.pass + vec2(0.0, 1200.0), city_edge(ind, ind_r, plan.pass)),
        (city_edge(port, port_r, beach), city_edge(beach, 1500.0, port)),
        (city_edge(beach, 1500.0, ind), city_edge(ind, ind_r, beach)),
        (city_edge(hill, hill_r, ind), city_edge(ind, ind_r, hill)),
        (pass_n, plan.prison + vec2(0.0, 380.0)),
    ];
    for (a, z) in routes {
        connect(&mut b, a, z, RoadClass::Country, next_name());
    }
    let t = ter.terminal;
    let sea = (t[3] - t[0]).normalize_or(vec2(0.0, 1.0));
    let (q0, q1) = (t[0] + sea * 20.0 + (t[1] - t[0]) * 0.03, t[1] + sea * 20.0 - (t[1] - t[0]) * 0.03);
    b.add(&[q0, q1], Spec { class: RoadClass::Collector, name: next_name() });
    for q in [q0, q1] {
        let near = b.nodes_near(q, 450.0).into_iter().filter_map(|n| b.nodes.get(n as usize).map(|x| x.0)).filter(|p| p.distance(q) > 30.0 && !point_in_poly(*p, &t)).min_by(|a, c| a.distance(q).total_cmp(&c.distance(q)));
        if let Some(p) = near {
            b.add(&[p, q], Spec { class: RoadClass::Collector, name: next_name() });
        }
    }
    let pr = |v: Vec2| plan.prison + v.rotate(0.2);
    b.add(&[pr(vec2(0.0, 380.0)), pr(vec2(0.0, 150.0)), pr(vec2(0.0, 0.0))], Spec { class: RoadClass::Local, name: next_name() });
    b.add(&[pr(vec2(-150.0, 0.0)), pr(vec2(0.0, 0.0)), pr(vec2(150.0, 0.0))], Spec { class: RoadClass::Local, name: next_name() });
    for v in &villages {
        let mut best: Option<Vec2> = None;
        let mut bd = 9000.0f32;
        for (p, edges) in &b.nodes {
            if edges.is_empty() {
                continue;
            }
            let major = edges.iter().any(|e| matches!(b.edge_class(*e), Some(RoadClass::Country | RoadClass::Arterial | RoadClass::Collector)));
            let d = p.distance(v.center);
            if major && d < bd && d > 600.0 {
                bd = d;
                best = Some(*p);
            }
        }
        if let Some(t) = best {
            connect(&mut b, v.center + vec2(0.0, 30.0), t, RoadClass::Country, next_name());
        }
    }
    for (i, v) in villages.iter().enumerate() {
        let mut others: Vec<&Village> = villages.iter().filter(|o| o.center.distance(v.center) < 6500.0 && o.center.x > v.center.x).collect();
        others.sort_by(|a, c| a.center.distance(v.center).total_cmp(&c.center.distance(v.center)));
        if let Some(o) = others.first()
            && rnd(seed, i as i32, 44) < 0.7 {
                connect(&mut b, v.center + vec2(30.0, 0.0), o.center - vec2(30.0, 0.0), RoadClass::Country, next_name());
            }
    }

    let mut order: Vec<&District> = districts.iter().collect();
    order.sort_by_key(|d| match d.kind {
        DistrictKind::Centre | DistrictKind::Boulevard | DistrictKind::Business => 0,
        DistrictKind::Waterfront | DistrictKind::Apartments | DistrictKind::MassHousing => 1,
        _ => 2,
    });
    for d in order {
        let (sx, sy, warp, drop, organic) = d.kind.pattern();
        if drop >= 1.0 {
            continue;
        }
        let ext = if d.kind == DistrictKind::Village { d.radius } else { d.city.and_then(|k| plan.city(k)).map_or(d.radius, |c| c.radius) * 0.9 };
        let ni = (ext / sx) as i32 + 1;
        let nj = (ext / sy) as i32 + 1;
        let (s, c) = d.orient.sin_cos();
        let ax = vec2(c, s);
        let az = vec2(-s, c);
        let dseed = seed ^ (u32::from(d.id) * 977);
        let point = |i: i32, j: i32| -> Option<Vec2> {
            let base = d.center + ax * (i as f32 * sx) + az * (j as f32 * sy);
            let w = vec2(fbm2(base * (1.0 / 380.0), 2, 2.0, 0.5, dseed), fbm2(base * (1.0 / 380.0), 2, 2.0, 0.5, dseed ^ 5)) * warp * 2.0;
            let p = base + w;
            let cx = (p.x / CELL) as usize;
            let cz = (p.y / CELL) as usize;
            let dm = district_map.get(cz * CELLS + cx).copied().unwrap_or(NO_DISTRICT);
            if dm != d.id || env.water_near(p, 35.0) || reserved.iter().any(|(rc, rr)| rc.distance(p) < *rr) || env.rail.dist(p) < 18.0 {
                return None;
            }
            if d.kind == DistrictKind::Village && p.distance(d.center) > d.radius {
                return None;
            }
            Some(p)
        };
        let local = match d.kind {
            DistrictKind::OldTown | DistrictKind::Citadel | DistrictKind::Bazaar => RoadClass::Lane,
            DistrictKind::Village => RoadClass::Local,
            _ => RoadClass::Local,
        };
        for j in -nj..=nj {
            for i in -ni..=ni {
                let Some(p) = point(i, j) else { continue };
                for (di, dj, axis) in [(1, 0, 0), (0, 1, 1)] {
                    let Some(q) = point(i + di, j + dj) else { continue };
                    let h = hash2(i * 3 + axis, j, dseed);
                    if crate::noise::unit(h) < drop {
                        continue;
                    }
                    let collector = !organic && d.kind != DistrictKind::Village && ((axis == 0 && j.rem_euclid(4) == 0) || (axis == 1 && i.rem_euclid(4) == 0));
                    let mut cls = if collector { RoadClass::Collector } else { local };
                    let dh = (ter.base_height(p.x, p.y) - ter.base_height(q.x, q.y)).abs() / p.distance(q).max(1.0);
                    if dh > 0.16 {
                        if organic && dh < 0.32 {
                            cls = RoadClass::Stairs;
                        } else {
                            continue;
                        }
                    }
                    if env.rail.crosses(p, q) && cls != RoadClass::Collector {
                        continue;
                    }
                    let pts = if organic {
                        let m = (p + q) * 0.5 + (q - p).perp() * ((crate::noise::unit(hash32_2(h)) - 0.5) * 0.25);
                        chaikin(&[p, m, q], 2)
                    } else {
                        vec![p, q]
                    };
                    let nm = if collector { (dseed ^ (j as u32).wrapping_mul(31).wrapping_add((i as u32).wrapping_mul(axis as u32 + 1))) % 4096 + 10_000 } else { h % 4096 + 20_000 };
                    b.add(&pts, Spec { class: cls, name: nm });
                }
            }
        }
    }

    let n_nodes = b.nodes.len();
    for n in 0..n_nodes as u32 {
        if b.node_degree(n) != 1 {
            continue;
        }
        let Some((p, edges)) = b.nodes.get(n as usize).cloned() else { continue };
        let Some(&e) = edges.first() else { continue };
        let Some(cls) = b.edge_class(e) else { continue };
        if !matches!(cls, RoadClass::Local | RoadClass::Lane | RoadClass::Collector) {
            continue;
        }
        let pts = b.edge_pts(e);
        let tail = if pts.first().is_some_and(|q| q.distance(p) < 0.1) { pts.get(1) } else { pts.get(pts.len().wrapping_sub(2)) };
        let dir = tail.map_or(vec2(1.0, 0.0), |q| (p - *q).normalize_or(vec2(1.0, 0.0)));
        let mut best: Option<(f32, Vec2)> = None;
        for k in b.nodes_near(p, 110.0) {
            if k == n {
                continue;
            }
            let Some((q, qe)) = b.nodes.get(k as usize) else { continue };
            let d = q.distance(p);
            if d < 25.0 || d > 110.0 || qe.is_empty() {
                continue;
            }
            let along = (*q - p).normalize_or_zero().dot(dir);
            if along < 0.5 {
                continue;
            }
            let score = d * (2.0 - along);
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, *q));
            }
        }
        if let Some((_, q)) = best
            && !env.water_near((p + q) * 0.5, 30.0) && !env.rail.crosses(p, q) {
                b.add(&[p, q], Spec { class: cls, name: 30_000 + n });
            }
    }

    let mut tracks = 0;
    let ne = b.edge_count() as u32;
    for e in 0..ne {
        if b.edge_class(e) != Some(RoadClass::Country) {
            continue;
        }
        let pts = b.edge_pts(e).to_vec();
        let mut acc = 0.0;
        for w in pts.windows(2) {
            let [p, q] = w else { continue };
            acc += p.distance(*q);
            if acc < 900.0 {
                continue;
            }
            acc = 0.0;
            let side = if hash2(p.x as i32, p.y as i32, seed) & 1 == 0 { 1.0 } else { -1.0 };
            let dir = (*q - *p).normalize_or_zero().perp() * side;
            let len = 250.0 + rnd(seed, p.x as i32, 5) * 450.0;
            let mut line = vec![*p + dir * 2.0];
            let mut cur = *p;
            let mut d = dir;
            let mut okk = true;
            for k in 0..(len / 40.0) as i32 {
                d = d.rotate((rnd(seed, k, p.y as i32) - 0.5) * 0.35).normalize_or(dir);
                cur += d * 40.0;
                if env.water_near(cur, 40.0) || plan.city_weight(cur).0 > 0.05 {
                    okk = false;
                    break;
                }
                line.push(cur);
            }
            if okk && line.len() > 4 && b.add(&line, Spec { class: RoadClass::Track, name: 40_000 + tracks }) {
                tracks += 1;
            }
        }
    }
    reserved.push((plan.prison, 330.0));
    let layout = Layout { districts, district_map, villages, rails, stations, plazas, reserved, stadium, power_plant };
    (b, layout)
}

fn hash32_2(h: u32) -> u32 {
    crate::noise::hash32(h ^ 0x6a09_e667)
}

fn land_point(env: &Env, from: Vec2, dir: Vec2, dist: f32) -> Vec2 {
    let mut p = from + dir.normalize_or(vec2(0.0, -1.0)) * dist;
    for _ in 0..30 {
        if !env.water_near(p, 200.0) {
            break;
        }
        p.y -= 80.0;
    }
    p
}
