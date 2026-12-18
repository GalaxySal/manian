use super::geo::{outward, point_in_poly, quad_overlap, quad_seg_dist, rnd, rnd_u, signed_area};
use super::names::{SHOPS, ShopKind, shop_sign};
use super::network::{DistrictKind, Layout, NO_DISTRICT};
use super::plan::{CityKind, Plan};
use super::roads::{RoadClass, RoadNetwork};
use super::terrain::Terrain;
use super::{CELL, CELLS};
use crate::math::{Vec2, Vec3, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    Apartman,
    Belle,
    Timber,
    StoneHouse,
    Whitewashed,
    Warehouse,
    Factory,
    Block,
    Tower,
    Villa,
    Hotel,
    Civic,
    Mosque,
    Church,
    Prison,
    Shed,
    GasStation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    Flat,
    Hip,
    Gable,
    Sawtooth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CivicKind {
    Police,
    Jandarma,
    Hospital,
    School,
    Station,
    Garage,
    PrisonBlock,
    TownHall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundUse {
    Residential,
    Shop(ShopKind),
    Office,
    Industrial,
    Civic(CivicKind),
    Worship,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntranceKind {
    Main,
    Shop,
    Service,
}

#[derive(Clone, Copy, Debug)]
pub struct Entrance {
    pub pos: Vec3,
    pub normal: Vec2,
    pub kind: EntranceKind,
}

pub const F_BALCONY: u8 = 1;
pub const F_BAY: u8 = 2;
pub const F_SHUTTERS: u8 = 4;
pub const F_SOLAR: u8 = 8;
pub const F_CORNICE: u8 = 16;

#[derive(Clone, Debug)]
pub struct Building {
    pub id: u32,
    pub corners: [Vec2; 4],
    pub ground_y: f32,
    pub base_y: f32,
    pub floors: u8,
    pub floor_h: f32,
    pub ground_h: f32,
    pub style: Style,
    pub roof: Roof,
    pub wall: [u8; 3],
    pub trim: [u8; 3],
    pub roof_rgb: [u8; 3],
    pub ground: GroundUse,
    pub district: u16,
    pub road: u32,
    pub flags: u8,
    pub party: [bool; 4],
    pub entrances: Vec<Entrance>,
}

impl Building {
    pub fn height(&self) -> f32 {
        self.ground_h + f32::from(self.floors.saturating_sub(1)) * self.floor_h
    }
    pub fn top_y(&self) -> f32 {
        self.ground_y + self.height()
    }
    pub fn center(&self) -> Vec2 {
        (self.corners[0] + self.corners[1] + self.corners[2] + self.corners[3]) * 0.25
    }
    pub fn seed(&self) -> u32 {
        rnd_u(self.id, 0x5eed)
    }
    pub fn sign_text(&self) -> Option<String> {
        match self.ground {
            GroundUse::Shop(k) => Some(shop_sign(k, self.seed())),
            GroundUse::Civic(CivicKind::Police) => Some("Polis Merkezi".to_string()),
            GroundUse::Civic(CivicKind::Jandarma) => Some("Jandarma Karakolu".to_string()),
            GroundUse::Civic(CivicKind::Hospital) => Some("Devlet Hastanesi".to_string()),
            GroundUse::Civic(CivicKind::School) => Some("İlkokulu".to_string()),
            GroundUse::Civic(CivicKind::Station) => Some("Gar".to_string()),
            GroundUse::Civic(CivicKind::Garage) => Some("Oto Tamir".to_string()),
            GroundUse::Civic(CivicKind::TownHall) => Some("Belediye".to_string()),
            _ => None,
        }
    }
    pub fn side(&self, i: usize) -> (Vec2, Vec2) {
        (self.corners[i % 4], self.corners[(i + 1) % 4])
    }
}

#[derive(Clone, Debug)]
pub enum Structure {
    Wall { pts: Vec<Vec2>, height: f32, thick: f32, stone: bool },
    Tower { pos: Vec2, radius: f32, height: f32, stone: bool },
    CoolingTower { pos: Vec2, radius: f32, height: f32 },
    Chimney { pos: Vec2, radius: f32, height: f32 },
    Crane { pos: Vec2, yaw: f32 },
    Stadium { center: Vec2, rx: f32, rz: f32, yaw: f32, height: f32 },
    Pier { a: Vec2, b: Vec2, width: f32 },
    Dam { a: Vec2, b: Vec2, crest: f32 },
    Lighthouse { pos: Vec2 },
    Containers { pos: Vec2, yaw: f32, rows: u8, cols: u8, tiers: u8 },
    Canopy { corners: [Vec2; 4], height: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PoiKind {
    Police,
    Jandarma,
    Hospital,
    GasStation,
    Garage,
    Safehouse,
    FerryPier,
    Prison,
    TrainStation,
    Mosque,
    Church,
    Teahouse,
    Fountain,
    Stadium,
    Dam,
    Lighthouse,
    Citadel,
    PowerPlant,
    Port,
    Beach,
    TownHall,
}

#[derive(Clone, Debug)]
pub struct Poi {
    pub kind: PoiKind,
    pub pos: Vec3,
    pub building: Option<u32>,
    pub name: String,
}

struct LotRule {
    front: (f32, f32),
    depth: (f32, f32),
    setback: (f32, f32),
    gap: (f32, f32),
    floors: (u8, u8),
    styles: &'static [Style],
    shop: f32,
    slope: f32,
}

fn rule(k: DistrictKind, city: Option<CityKind>) -> LotRule {
    use DistrictKind as D;
    use Style as S;
    let lr = |front, depth, setback, gap, floors, styles, shop, slope| LotRule { front, depth, setback, gap, floors, styles, shop, slope };
    match k {
        D::Waterfront => lr((16.0, 30.0), (16.0, 26.0), (0.0, 0.5), (0.0, 0.5), (3, 5), &[S::Warehouse, S::Belle, S::Belle], 0.75, 4.0),
        D::Bazaar => lr((7.0, 12.0), (9.0, 14.0), (0.0, 0.3), (0.0, 0.2), (2, 4), &[S::Belle, S::Timber, S::Belle], 0.95, 6.0),
        D::Centre => lr((12.0, 20.0), (14.0, 20.0), (0.0, 0.5), (0.0, 0.3), (5, 8), &[S::Apartman, S::Apartman, S::Belle], 0.85, 5.0),
        D::Business => lr((22.0, 34.0), (20.0, 30.0), (3.0, 6.0), (6.0, 12.0), (10, 28), &[S::Tower, S::Tower, S::Apartman], 0.4, 4.0),
        D::Boulevard => lr((14.0, 22.0), (14.0, 20.0), (0.0, 0.4), (0.0, 0.2), (5, 6), &[S::Belle, S::Belle, S::Apartman], 0.8, 4.0),
        D::Hillside if city == Some(CityKind::Hill) => lr((8.0, 13.0), (8.0, 12.0), (0.5, 2.0), (1.0, 4.0), (2, 3), &[S::StoneHouse, S::Timber, S::StoneHouse], 0.12, 7.0),
        D::Hillside => lr((10.0, 16.0), (10.0, 14.0), (1.0, 3.0), (1.5, 4.0), (3, 5), &[S::Apartman, S::Timber, S::Apartman], 0.2, 7.0),
        D::Apartments => lr((14.0, 22.0), (12.0, 18.0), (2.0, 4.0), (2.0, 5.0), (5, 9), &[S::Apartman], 0.45, 5.0),
        D::Industrial | D::RailYard => lr((30.0, 70.0), (25.0, 50.0), (8.0, 15.0), (8.0, 20.0), (1, 2), &[S::Factory, S::Factory, S::Warehouse], 0.0, 3.0),
        D::Port => lr((50.0, 90.0), (25.0, 40.0), (10.0, 20.0), (15.0, 25.0), (1, 2), &[S::Warehouse], 0.0, 3.0),
        D::Suburb => lr((14.0, 18.0), (10.0, 14.0), (5.0, 9.0), (6.0, 12.0), (2, 3), &[S::Villa], 0.04, 5.0),
        D::Citadel | D::OldTown => lr((7.0, 11.0), (8.0, 11.0), (0.0, 0.5), (0.0, 1.0), (2, 3), &[S::Timber, S::Timber, S::StoneHouse], 0.25, 8.0),
        D::MassHousing => lr((55.0, 75.0), (12.0, 14.0), (16.0, 24.0), (25.0, 40.0), (10, 14), &[S::Block], 0.0, 4.0),
        D::BeachFront => lr((16.0, 26.0), (12.0, 18.0), (3.0, 6.0), (4.0, 8.0), (3, 6), &[S::Hotel, S::Whitewashed, S::Hotel], 0.4, 4.0),
        D::Village => lr((9.0, 13.0), (8.0, 11.0), (2.0, 5.0), (4.0, 10.0), (1, 2), &[S::StoneHouse, S::Whitewashed, S::StoneHouse], 0.06, 4.0),
        D::Stadium => lr((14.0, 22.0), (12.0, 18.0), (2.0, 4.0), (2.0, 5.0), (4, 7), &[S::Apartman], 0.3, 5.0),
        D::PowerPlant => lr((30.0, 70.0), (25.0, 50.0), (8.0, 15.0), (8.0, 20.0), (1, 2), &[S::Factory, S::Warehouse], 0.0, 3.0),
        D::Prison => lr((0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0, 0), &[], 0.0, 0.0),
    }
}

fn palette(style: Style, h: u32) -> ([u8; 3], [u8; 3], [u8; 3]) {
    let pick = |l: &[[u8; 3]], k: u32| l.get(rnd_u(h, k) as usize % l.len().max(1)).copied().unwrap_or([200, 190, 170]);
    let plaster = [[226, 214, 186], [214, 180, 140], [196, 120, 92], [224, 196, 170], [200, 200, 192], [232, 220, 160], [238, 236, 228], [180, 196, 190], [214, 160, 120]];
    let stone = [[186, 172, 150], [168, 156, 138], [200, 188, 164], [150, 140, 126]];
    let tiles = [[168, 80, 52], [150, 70, 48], [182, 98, 64], [130, 66, 50]];
    let dark = [[70, 50, 36], [60, 70, 60], [80, 60, 44], [50, 60, 80]];
    match style {
        Style::Apartman | Style::Hotel => (pick(&plaster, 1), [240, 238, 230], pick(&tiles, 2)),
        Style::Belle | Style::Civic => (pick(&[[222, 208, 180], [206, 196, 176], [214, 186, 150], [228, 222, 206], [196, 170, 140]], 1), [238, 232, 216], pick(&tiles, 2)),
        Style::Timber => (pick(&[[238, 232, 214], [226, 200, 150], [210, 170, 130], [236, 224, 200]], 1), pick(&dark, 3), pick(&tiles, 2)),
        Style::StoneHouse | Style::Mosque | Style::Church => (pick(&stone, 1), [220, 212, 196], pick(&tiles, 2)),
        Style::Whitewashed => ([238, 238, 232], pick(&[[40, 90, 140], [50, 110, 90], [120, 60, 40]], 3), pick(&tiles, 2)),
        Style::Warehouse => (pick(&[[160, 120, 96], [176, 160, 138], [150, 96, 70]], 1), [200, 190, 170], [120, 110, 100]),
        Style::Factory | Style::Shed => (pick(&[[170, 172, 170], [150, 160, 166], [190, 180, 160], [120, 130, 120]], 1), [90, 96, 100], [140, 140, 138]),
        Style::Block | Style::Prison => (pick(&[[196, 194, 186], [214, 206, 190], [180, 186, 190]], 1), [160, 156, 150], [120, 120, 118]),
        Style::Tower => (pick(&[[160, 176, 186], [120, 140, 150], [180, 186, 186]], 1), [90, 100, 110], [100, 100, 100]),
        Style::Villa => (pick(&plaster, 1), [240, 240, 236], pick(&tiles, 2)),
        Style::GasStation => ([230, 230, 226], [40, 120, 90], [200, 200, 200]),
    }
}

fn roof_for(style: Style, h: u32) -> Roof {
    let r = (h >> 3) % 10;
    match style {
        Style::Apartman => {
            if r < 5 {
                Roof::Flat
            } else {
                Roof::Hip
            }
        }
        Style::Belle | Style::Timber | Style::Villa | Style::Civic => Roof::Hip,
        Style::StoneHouse | Style::Church => {
            if r < 6 {
                Roof::Gable
            } else {
                Roof::Hip
            }
        }
        Style::Whitewashed => {
            if r < 6 {
                Roof::Flat
            } else {
                Roof::Gable
            }
        }
        Style::Warehouse | Style::Shed => Roof::Gable,
        Style::Factory => {
            if r < 5 {
                Roof::Sawtooth
            } else {
                Roof::Gable
            }
        }
        _ => Roof::Flat,
    }
}

pub struct BuildingSet {
    pub buildings: Vec<Building>,
    pub structures: Vec<Structure>,
    pub pois: Vec<Poi>,
    pub cell_off: Vec<u32>,
    pub cell_idx: Vec<u32>,
}

struct Placer<'a> {
    ter: &'a Terrain,
    net: &'a RoadNetwork,
    lay: &'a Layout,
    grid: Vec<Vec<u32>>,
    out: Vec<Building>,
    rail_segs: Vec<(Vec2, Vec2)>,
    rail_cells: Vec<Vec<u32>>,
}

fn cell_range(min: Vec2, max: Vec2) -> (usize, usize, usize, usize) {
    let c = |v: f32| (v / CELL).floor().clamp(0.0, (CELLS - 1) as f32) as usize;
    (c(min.x), c(max.x), c(min.y), c(max.y))
}

fn bbox(q: &[Vec2; 4]) -> (Vec2, Vec2) {
    let mut lo = vec2(f32::MAX, f32::MAX);
    let mut hi = vec2(f32::MIN, f32::MIN);
    for p in q {
        lo = vec2(lo.x.min(p.x), lo.y.min(p.y));
        hi = vec2(hi.x.max(p.x), hi.y.max(p.y));
    }
    (lo, hi)
}

impl Placer<'_> {
    fn water(&self, p: Vec2) -> bool {
        self.ter.coast_d(p) < 8.0 || self.ter.lake_shape(p) < 1.15 || self.ter.river_near(p).is_some_and(|r| r.3 < 35.0)
    }

    fn fits(&self, q: &[Vec2; 4], max_slope: f32, reserved: bool) -> Option<()> {
        let (lo, hi) = bbox(q);
        let qc = (q[0] + q[2]) * 0.5;
        let qr = q.iter().map(|p| p.distance(qc)).fold(0.0, f32::max);
        let (x0, x1, z0, z1) = cell_range(lo - vec2(2.0, 2.0), hi + vec2(2.0, 2.0));
        for z in z0..=z1 {
            for x in x0..=x1 {
                for &bi in self.grid.get(z * CELLS + x).into_iter().flatten() {
                    if let Some(o) = self.out.get(bi as usize) {
                        if quad_overlap(q, &o.corners, -0.15) {
                            return None;
                        }
                    }
                }
            }
        }
        for z in z0..=z1 {
            for x in x0..=x1 {
                for &k in self.rail_cells.get(z * CELLS + x).into_iter().flatten() {
                    if let Some((a, b)) = self.rail_segs.get(k as usize) {
                        if quad_seg_dist(q, *a, *b) < 9.0 {
                            return None;
                        }
                    }
                }
                for &(e, s) in self.net.segs_in_cell(x, z) {
                    let (Some(ed), Some((a, b))) = (self.net.edges.get(e as usize), self.net.seg(e, s)) else { continue };
                    let need = ed.half_width() + 0.4;
                    if super::geo::seg_dist(qc, a.xz(), b.xz()) > qr + need {
                        continue;
                    }
                    if quad_seg_dist(q, a.xz(), b.xz()) < need {
                        return None;
                    }
                }
            }
        }
        if reserved && self.lay.reserved.iter().chain(self.lay.plazas.iter()).any(|(c, r)| q.iter().any(|p| p.distance(*c) < *r) || point_in_poly(*c, q)) {
            return None;
        }
        let mut lo_h = f32::MAX;
        let mut hi_h = f32::MIN;
        for p in q.iter().copied().chain(std::iter::once((q[0] + q[2]) * 0.5)) {
            if self.water(p) {
                return None;
            }
            let h = self.ter.base_height(p.x, p.y);
            lo_h = lo_h.min(h);
            hi_h = hi_h.max(h);
        }
        (hi_h - lo_h <= max_slope).then_some(())
    }

    fn push(&mut self, b: Building) {
        let id = self.out.len() as u32;
        let (lo, hi) = bbox(&b.corners);
        let (x0, x1, z0, z1) = cell_range(lo, hi);
        for z in z0..=z1 {
            for x in x0..=x1 {
                if let Some(c) = self.grid.get_mut(z * CELLS + x) {
                    c.push(id);
                }
            }
        }
        self.out.push(b);
    }
}

fn make_quad(fc: Vec2, t: Vec2, n: Vec2, w: f32, d: f32) -> [Vec2; 4] {
    let f0 = fc - t * (w * 0.5);
    let f1 = fc + t * (w * 0.5);
    let q = [f0, f1, f1 + n * d, f0 + n * d];
    if signed_area(&q) < 0.0 { [f1, f0, f0 + n * d, f1 + n * d] } else { q }
}

pub fn generate(plan: &Plan, ter: &Terrain, net: &RoadNetwork, lay: &Layout) -> BuildingSet {
    let seed = plan.seed;
    let mut rail_segs = Vec::new();
    let mut rail_cells = vec![Vec::new(); CELLS * CELLS];
    for r in &net.rails {
        for w in r.pts.windows(2) {
            if let [a, b] = w {
                let k = rail_segs.len() as u32;
                rail_segs.push((a.xz(), b.xz()));
                let (x0, x1, z0, z1) = cell_range(vec2(a.x.min(b.x), a.z.min(b.z)) - vec2(12.0, 12.0), vec2(a.x.max(b.x), a.z.max(b.z)) + vec2(12.0, 12.0));
                for z in z0..=z1 {
                    for x in x0..=x1 {
                        if let Some(c) = rail_cells.get_mut(z * CELLS + x) {
                            c.push(k);
                        }
                    }
                }
            }
        }
    }
    let mut pl = Placer { ter, net, lay, grid: vec![Vec::new(); CELLS * CELLS], out: Vec::new(), rail_segs, rail_cells };
    let mut structures = Vec::new();
    let mut pois = Vec::new();
    let mut quota: Vec<(u16, Style)> = Vec::new();
    for d in &lay.districts {
        match (d.kind, d.city) {
            (DistrictKind::Bazaar | DistrictKind::OldTown, _) => quota.push((d.id, Style::Mosque)),
            (DistrictKind::Centre, Some(CityKind::Port | CityKind::Hill)) => quota.push((d.id, Style::Church)),
            (DistrictKind::Boulevard, _) => quota.push((d.id, Style::Church)),
            (DistrictKind::Village, _) => quota.push((d.id, if d.id % 3 == 0 { Style::Church } else { Style::Mosque })),
            (DistrictKind::Apartments | DistrictKind::MassHousing, _) => quota.push((d.id, Style::Mosque)),
            _ => {}
        }
        if d.city.is_some() && matches!(d.kind, DistrictKind::Centre | DistrictKind::Apartments | DistrictKind::OldTown | DistrictKind::MassHousing) {
            quota.push((d.id, Style::Civic));
        }
    }
    let mut civic_count: std::collections::HashMap<u16, u32> = std::collections::HashMap::new();
    let mut edge_order: Vec<u32> = (0..net.edges.len() as u32).collect();
    edge_order.sort_by_key(|e| net.edges.get(*e as usize).map_or(9, |x| x.class as u8));
    for ei in edge_order {
        let Some(e) = net.edges.get(ei as usize) else { continue };
        if matches!(e.class, RoadClass::Motorway | RoadClass::Track | RoadClass::Stairs | RoadClass::Promenade) {
            continue;
        }
        let pts: Vec<Vec2> = e.pts2().collect();
        let (ta, tb) = net.trim(ei);
        for side in [1.0f32, -1.0] {
            let mut s = ta + 3.0 + rnd(seed, ei as i32, side as i32) * 4.0;
            let mut k = 0i32;
            while s < e.length - tb - 3.0 {
                k += 1;
                let (p, t) = super::geo::polyline_point(&pts, s);
                let cx = (p.x / CELL) as usize;
                let cz = (p.y / CELL) as usize;
                let did = lay.district_map.get(cz * CELLS + cx).copied().unwrap_or(NO_DISTRICT);
                let Some(d) = lay.districts.get(did as usize) else {
                    s += 40.0;
                    continue;
                };
                let r = rule(d.kind, d.city);
                if r.styles.is_empty() || (e.class == RoadClass::Country && d.kind != DistrictKind::Village && d.city.is_none()) {
                    s += 30.0;
                    continue;
                }
                let h = rnd_u(seed ^ ei, (k as u32) << 1 | u32::from(side > 0.0));
                let rf = |a: (f32, f32), salt: u32| a.0 + (a.1 - a.0) * crate::noise::unit(rnd_u(h, salt));
                let want = quota.iter().position(|(qd, _)| *qd == did);
                let special = want.and_then(|i| quota.get(i).map(|q| q.1)).filter(|_| crate::noise::unit(rnd_u(h, 99)) < 0.12);
                let (w, dep) = match special {
                    Some(Style::Mosque) => (22.0, 22.0),
                    Some(Style::Church) => (14.0, 26.0),
                    Some(_) => (26.0, 18.0),
                    None => (rf(r.front, 1), rf(r.depth, 2)),
                };
                let n = t.perp() * side;
                let fc = p + t * (w * 0.5) + n * (e.half_width() + 0.6 + rf(r.setback, 3));
                let q = make_quad(fc, t, n, w, dep);
                if pl.fits(&q, if special.is_some() { 3.0 } else { r.slope }, true).is_none() {
                    s += 4.0;
                    continue;
                }
                let lo_h = q.iter().map(|p| ter.height_at(p.x, p.y)).fold(f32::MAX, f32::min);
                let mut style = special.unwrap_or_else(|| r.styles.get(rnd_u(h, 4) as usize % r.styles.len()).copied().unwrap_or(Style::Apartman));
                let mut floors = r.floors.0 + (rnd_u(h, 5) % u32::from(r.floors.1 - r.floors.0 + 1)) as u8;
                let mut ground = GroundUse::Residential;
                if style == Style::Warehouse && e.class != RoadClass::Arterial && d.kind == DistrictKind::Waterfront {
                    floors = floors.min(4);
                }
                match special {
                    Some(Style::Mosque) | Some(Style::Church) => {
                        floors = 1;
                        ground = GroundUse::Worship;
                    }
                    Some(Style::Civic) => {
                        let c = civic_count.entry(did).or_insert(0);
                        *c += 1;
                        ground = GroundUse::Civic(match (d.kind, *c) {
                            (DistrictKind::Village, _) => CivicKind::Jandarma,
                            (DistrictKind::Centre, 1) => CivicKind::Police,
                            (DistrictKind::OldTown, 1) => CivicKind::TownHall,
                            (DistrictKind::Apartments, 1) => CivicKind::Hospital,
                            (DistrictKind::MassHousing, 1) => CivicKind::School,
                            _ => CivicKind::Police,
                        });
                        style = Style::Civic;
                        floors = 3 + (h % 3) as u8;
                    }
                    _ => {
                        if crate::noise::unit(rnd_u(h, 6)) < r.shop && matches!(e.class, RoadClass::Arterial | RoadClass::Collector | RoadClass::Lane | RoadClass::Local) {
                            let kind = SHOPS.get(rnd_u(h, 7) as usize % SHOPS.len()).copied().unwrap_or(ShopKind::Grocery);
                            ground = if style == Style::Tower && h % 3 == 0 { GroundUse::Office } else { GroundUse::Shop(kind) };
                        }
                        if matches!(style, Style::Factory | Style::Warehouse) {
                            ground = if h % 11 == 0 { GroundUse::Civic(CivicKind::Garage) } else { GroundUse::Industrial };
                        }
                    }
                }
                if special.is_some() {
                    if let Some(i) = want {
                        quota.remove(i);
                    }
                }
                let (wall, trim, roof_rgb) = palette(style, h);
                let shop = matches!(ground, GroundUse::Shop(_));
                let (floor_h, ground_h) = match style {
                    Style::Factory | Style::Warehouse => (5.5, 6.5),
                    Style::Mosque => (12.0, 12.0),
                    Style::Church => (11.0, 11.0),
                    Style::Belle => (3.6, if shop { 4.6 } else { 4.0 }),
                    Style::Tower => (3.7, 5.0),
                    _ => (3.05, if shop { 4.2 } else { 3.2 }),
                };
                let front_mid = (q[0] + q[1]) * 0.5;
                let fy = ter.height_at(front_mid.x, front_mid.y);
                let ground_y = fy.max(lo_h) + 0.15;
                let mut flags = 0u8;
                let fr = |k: u32| crate::noise::unit(rnd_u(h, k));
                if matches!(style, Style::Apartman | Style::Hotel | Style::Block) && fr(10) < 0.8 {
                    flags |= F_BALCONY;
                }
                if matches!(style, Style::Timber | Style::Belle) && fr(11) < 0.5 {
                    flags |= F_BAY;
                }
                if matches!(style, Style::Timber | Style::StoneHouse | Style::Whitewashed | Style::Belle) && fr(12) < 0.7 {
                    flags |= F_SHUTTERS;
                }
                if matches!(style, Style::Apartman | Style::Whitewashed | Style::Hotel | Style::Block) && fr(13) < 0.6 {
                    flags |= F_SOLAR;
                }
                if matches!(style, Style::Belle | Style::Civic | Style::Apartman) {
                    flags |= F_CORNICE;
                }
                let id = pl.out.len() as u32;
                let normal = -n;
                let mut entrances = vec![Entrance { pos: front_mid.extend(ground_y), normal, kind: if shop { EntranceKind::Shop } else { EntranceKind::Main } }];
                if shop && w > 9.0 {
                    let side_door = q[0].lerp(q[1], 0.15);
                    entrances.push(Entrance { pos: side_door.extend(ground_y), normal, kind: EntranceKind::Main });
                }
                let back = (q[2] + q[3]) * 0.5;
                entrances.push(Entrance { pos: back.extend(ter.height_at(back.x, back.y)), normal: n, kind: EntranceKind::Service });
                let base_y = lo_h - 0.4;
                let b = Building {
                    id,
                    corners: q,
                    ground_y,
                    base_y,
                    floors: floors.max(1),
                    floor_h,
                    ground_h,
                    style,
                    roof: if matches!(style, Style::Mosque | Style::Church) { Roof::Gable } else { roof_for(style, h) },
                    wall,
                    trim,
                    roof_rgb,
                    ground,
                    district: did,
                    road: ei,
                    flags,
                    party: [false; 4],
                    entrances,
                };
                match b.ground {
                    GroundUse::Civic(c) => {
                        let kind = match c {
                            CivicKind::Police => Some(PoiKind::Police),
                            CivicKind::Jandarma => Some(PoiKind::Jandarma),
                            CivicKind::Hospital => Some(PoiKind::Hospital),
                            CivicKind::Garage => Some(PoiKind::Garage),
                            CivicKind::TownHall => Some(PoiKind::TownHall),
                            _ => None,
                        };
                        if let Some(kind) = kind {
                            pois.push(Poi { kind, pos: front_mid.extend(ground_y), building: Some(id), name: format!("{} {}", d.name, b.sign_text().unwrap_or_default()) });
                        }
                    }
                    GroundUse::Worship => pois.push(Poi {
                        kind: if style == Style::Mosque { PoiKind::Mosque } else { PoiKind::Church },
                        pos: front_mid.extend(ground_y),
                        building: Some(id),
                        name: format!("{} {}", d.name, if style == Style::Mosque { "Camii" } else { "Kilisesi" }),
                    }),
                    GroundUse::Shop(ShopKind::Coffeehouse) if d.kind == DistrictKind::Village => {
                        pois.push(Poi { kind: PoiKind::Teahouse, pos: front_mid.extend(ground_y), building: Some(id), name: b.sign_text().unwrap_or_default() })
                    }
                    _ => {}
                }
                pl.push(b);
                s += w + rf(r.gap, 8);
            }
        }
    }

    for v in &lay.villages {
        let y = ter.height_at(v.center.x, v.center.y);
        pois.push(Poi { kind: PoiKind::Fountain, pos: v.center.extend(y), building: None, name: format!("{} Çeşmesi", v.name) });
        let tea = pl.out.iter().filter(|b| b.district == v.district && matches!(b.ground, GroundUse::Residential)).min_by(|a, b| a.center().distance(v.center).total_cmp(&b.center().distance(v.center))).map(|b| b.id);
        if let Some(t) = tea {
            if let Some(b) = pl.out.get_mut(t as usize) {
                b.ground = GroundUse::Shop(ShopKind::Coffeehouse);
                let pos = b.entrances.first().map_or(Vec3::ZERO, |e| e.pos);
                pois.push(Poi { kind: PoiKind::Teahouse, pos, building: Some(t), name: format!("{} Kahvehanesi", v.name) });
            }
        }
    }

    special_sites(plan, ter, net, lay, &mut pl, &mut structures, &mut pois);

    let mut party_updates = Vec::new();
    for b in &pl.out {
        let mut party = [false; 4];
        let (lo, hi) = bbox(&b.corners);
        let (x0, x1, z0, z1) = cell_range(lo - vec2(2.0, 2.0), hi + vec2(2.0, 2.0));
        for (i, pv) in party.iter_mut().enumerate() {
            let (a, c) = b.side(i);
            let probe = (a + c) * 0.5 + outward(a, c) * 1.2;
            'search: for z in z0..=z1 {
                for x in x0..=x1 {
                    for &o in pl.grid.get(z * CELLS + x).into_iter().flatten() {
                        if o != b.id && pl.out.get(o as usize).is_some_and(|ob| point_in_poly(probe, &ob.corners) && ob.height() + ob.ground_y >= b.ground_y + b.ground_h) {
                            *pv = true;
                            break 'search;
                        }
                    }
                }
            }
        }
        party_updates.push(party);
    }
    for (b, p) in pl.out.iter_mut().zip(party_updates) {
        b.party = p;
    }

    let mut safe = 0;
    for b in &pl.out {
        if safe < 24 && b.ground == GroundUse::Residential && matches!(b.style, Style::Apartman | Style::Timber | Style::Villa | Style::StoneHouse) && b.seed() % 97 == 0 {
            safe += 1;
            let pos = b.entrances.first().map_or(Vec3::ZERO, |e| e.pos);
            pois.push(Poi { kind: PoiKind::Safehouse, pos, building: Some(b.id), name: lay.districts.get(b.district as usize).map_or(String::new(), |d| d.name.clone()) });
        }
    }

    let mut lists: Vec<Vec<u32>> = pl.grid;
    let mut off = Vec::with_capacity(CELLS * CELLS + 1);
    let mut idx = Vec::new();
    off.push(0u32);
    for l in lists.iter_mut() {
        idx.append(l);
        off.push(idx.len() as u32);
    }
    BuildingSet { buildings: pl.out, structures, pois, cell_off: off, cell_idx: idx }
}

fn special_sites(plan: &Plan, ter: &Terrain, net: &RoadNetwork, lay: &Layout, pl: &mut Placer, st: &mut Vec<Structure>, pois: &mut Vec<Poi>) {
    let seed = plan.seed;
    let y_at = |p: Vec2| ter.height_at(p.x, p.y);
    let add_block = |pl: &mut Placer, c: Vec2, yaw: f32, w: f32, d: f32, floors: u8, style: Style, ground: GroundUse, district: u16| -> Option<u32> {
        let t = vec2(yaw.cos(), yaw.sin());
        let n = t.perp();
        let q = make_quad(c - n * (d * 0.5), t, n, w, d);
        pl.fits(&q, 6.0, false)?;
        let lo = q.iter().map(|p| ter.height_at(p.x, p.y)).fold(f32::MAX, f32::min);
        let h = rnd_u(seed, c.x as u32 ^ (c.y as u32) << 8);
        let (wall, trim, roof_rgb) = palette(style, h);
        let id = pl.out.len() as u32;
        let front_mid = (q[0] + q[1]) * 0.5;
        let road = net.nearest(front_mid, 400.0, &|e| e.class.drivable()).map_or(0, |r| r.edge);
        let (floor_h, ground_h) = match style {
            Style::Factory | Style::Warehouse => (6.0, 7.0),
            _ => (3.2, 3.6),
        };
        pl.push(Building {
            id,
            corners: q,
            ground_y: lo + 0.15,
            base_y: lo - 0.4,
            floors,
            floor_h,
            ground_h,
            style,
            roof: roof_for(style, h),
            wall,
            trim,
            roof_rgb,
            ground,
            district,
            road,
            flags: 0,
            party: [false; 4],
            entrances: vec![Entrance { pos: front_mid.extend(lo + 0.15), normal: -n, kind: EntranceKind::Main }],
        });
        Some(id)
    };
    let pid = lay.districts.iter().find(|d| d.kind == DistrictKind::Prison).map_or(NO_DISTRICT, |d| d.id);
    let pc = plan.prison;
    let mut wall = Vec::new();
    for k in 0..=4 {
        let c = [vec2(-170.0, -130.0), vec2(170.0, -130.0), vec2(170.0, 130.0), vec2(-170.0, 130.0), vec2(-170.0, -130.0)];
        if let Some(v) = c.get(k) {
            wall.push(pc + v.rotate(0.2));
        }
    }
    for v in wall.iter().take(4) {
        st.push(Structure::Tower { pos: *v, radius: 2.6, height: 11.0, stone: false });
    }
    st.push(Structure::Wall { pts: wall, height: 6.5, thick: 0.6, stone: false });
    for (k, off) in [vec2(-90.0, -50.0), vec2(0.0, -50.0), vec2(90.0, -50.0), vec2(-60.0, 60.0), vec2(60.0, 60.0)].iter().enumerate() {
        let c = pc + off.rotate(0.2);
        let style = if k < 3 { Style::Prison } else { Style::Civic };
        let ground = if k < 3 { GroundUse::Civic(CivicKind::PrisonBlock) } else { GroundUse::Civic(CivicKind::Police) };
        let _ = add_block(pl, c, 0.2, if k < 3 { 60.0 } else { 34.0 }, 14.0, if k < 3 { 3 } else { 2 }, style, ground, pid);
    }
    pois.push(Poi { kind: PoiKind::Prison, pos: pc.extend(y_at(pc)), building: None, name: super::names::PRISON.to_string() });

    if lay.stadium != Vec2::ZERO {
        st.push(Structure::Stadium { center: lay.stadium, rx: 125.0, rz: 95.0, yaw: 0.3, height: 24.0 });
        pois.push(Poi { kind: PoiKind::Stadium, pos: lay.stadium.extend(y_at(lay.stadium)), building: None, name: "Selvara Stadyumu".to_string() });
    }
    if lay.power_plant != Vec2::ZERO {
        let p = lay.power_plant;
        st.push(Structure::CoolingTower { pos: p + vec2(-110.0, -60.0), radius: 48.0, height: 110.0 });
        st.push(Structure::CoolingTower { pos: p + vec2(20.0, -140.0), radius: 48.0, height: 110.0 });
        st.push(Structure::Chimney { pos: p + vec2(120.0, 40.0), radius: 4.5, height: 160.0 });
        let pp = lay.districts.iter().find(|d| d.kind == DistrictKind::PowerPlant).map_or(NO_DISTRICT, |d| d.id);
        let _ = add_block(pl, p + vec2(60.0, 120.0), 0.0, 90.0, 40.0, 2, Style::Factory, GroundUse::Industrial, pp);
        pois.push(Poi { kind: PoiKind::PowerPlant, pos: p.extend(y_at(p)), building: None, name: "Demirgrad Termik Santrali".to_string() });
    }
    let t = ter.terminal;
    let along = (t[1] - t[0]).normalize_or(vec2(1.0, 0.0));
    let sea = (t[3] - t[0]).normalize_or(vec2(0.0, 1.0));
    let port_d = lay.districts.iter().find(|d| d.kind == DistrictKind::Port).map_or(NO_DISTRICT, |d| d.id);
    for k in 0..5 {
        let p = t[3].lerp(t[2], (k as f32 + 0.7) / 5.6) - sea * 22.0;
        st.push(Structure::Crane { pos: p, yaw: along.y.atan2(along.x) });
    }
    for i in 0..6 {
        for j in 0..3 {
            let p = t[0] + along * (180.0 + i as f32 * 180.0) + sea * (150.0 + j as f32 * 70.0);
            st.push(Structure::Containers { pos: p, yaw: along.y.atan2(along.x), rows: 4 + (rnd_u(seed, i * 7 + j) % 3) as u8, cols: 10, tiers: 2 + (rnd_u(seed, i * 3 + j) % 3) as u8 });
        }
    }
    for i in 0..3 {
        let c = t[0].lerp(t[1], 0.2 + i as f32 * 0.3) + sea * 55.0;
        let _ = add_block(pl, c, along.y.atan2(along.x), 120.0, 40.0, 1, Style::Warehouse, GroundUse::Industrial, port_d);
    }
    pois.push(Poi { kind: PoiKind::Port, pos: ((t[0] + t[2]) * 0.5).extend(2.6), building: None, name: "Selvara Konteyner Limanı".to_string() });

    if let Some(port) = plan.city(CityKind::Port) {
        let mut best = (f32::MAX, Vec2::ZERO, Vec2::ZERO);
        for (a, b, k) in &ter.coastline {
            if *k == super::terrain::ShoreKind::Quay && !point_in_poly(*a, &t) {
                let d = a.distance(port.center + vec2(0.0, 700.0));
                if d < best.0 {
                    best = (d, *a, outward_sea(ter, *a, *b));
                }
            }
        }
        if best.0 < 3000.0 {
            let a = best.1 - best.2 * 4.0;
            let b = best.1 + best.2 * 160.0;
            st.push(Structure::Pier { a, b, width: 14.0 });
            pois.push(Poi { kind: PoiKind::FerryPier, pos: b.extend(2.6), building: None, name: "Selvara Vapur İskelesi".to_string() });
            let lh = t[2] + sea * 10.0;
            st.push(Structure::Lighthouse { pos: lh });
            pois.push(Poi { kind: PoiKind::Lighthouse, pos: lh.extend(3.0), building: None, name: "Liman Feneri".to_string() });
        }
    }
    let (ic, _) = plan.island;
    st.push(Structure::Lighthouse { pos: ic });
    pois.push(Poi { kind: PoiKind::Lighthouse, pos: ic.extend(y_at(ic)), building: None, name: super::names::ISLAND.to_string() });

    let cit = super::terrain::citadel(plan);
    let mut ring = Vec::new();
    for k in 0..=14 {
        let a = k as f32 / 14.0 * crate::math::TAU;
        let r = 140.0 * (1.0 + 0.15 * (a * 3.0 + 1.0).sin());
        ring.push(cit + vec2(a.cos(), a.sin()) * r);
    }
    for (k, p) in ring.iter().enumerate().take(14) {
        if k % 2 == 0 {
            st.push(Structure::Tower { pos: *p, radius: 5.0, height: 15.0, stone: true });
        }
    }
    st.push(Structure::Wall { pts: ring, height: 10.0, thick: 2.5, stone: true });
    pois.push(Poi { kind: PoiKind::Citadel, pos: cit.extend(y_at(cit)), building: None, name: "Drenkale Kalesi".to_string() });

    let (da, db) = ter.dam;
    let crest = ter.lake_level + 4.0;
    st.push(Structure::Dam { a: da, b: db, crest });
    let dm = (da + db) * 0.5;
    pois.push(Poi { kind: PoiKind::Dam, pos: dm.extend(crest), building: None, name: super::names::DAM.to_string() });

    for (i, s) in lay.stations.iter().enumerate() {
        let road = net.nearest(*s, 300.0, &|e| e.class.drivable());
        let yaw = road.and_then(|r| net.seg(r.edge, r.seg)).map_or(0.0, |(a, b)| (b.z - a.z).atan2(b.x - a.x));
        let off = road.map_or(Vec2::ZERO, |r| (*s - r.point.xz()).normalize_or_zero() * 10.0);
        if let Some(id) = add_block(pl, *s + off, yaw, 46.0, 16.0, 2, Style::Civic, GroundUse::Civic(CivicKind::Station), NO_DISTRICT) {
            let pos = pl.out.get(id as usize).and_then(|b| b.entrances.first()).map_or(Vec3::ZERO, |e| e.pos);
            pois.push(Poi { kind: PoiKind::TrainStation, pos, building: Some(id), name: format!("{} Garı", if i == 0 { super::names::PORT_CITY } else { super::names::IND_CITY }) });
        }
    }

    let mut gas = 0;
    for (ei, e) in net.edges.iter().enumerate() {
        if gas >= 12 || !matches!(e.class, RoadClass::Country | RoadClass::Arterial) || e.length < 600.0 || rnd_u(seed, ei as u32) % 6 != 0 {
            continue;
        }
        let pts: Vec<Vec2> = e.pts2().collect();
        let (p, t) = super::geo::polyline_point(&pts, e.length * 0.5);
        if plan.city_weight(p).0 > 0.9 {
            continue;
        }
        let n = t.perp();
        let c = p + n * (e.half_width() + 22.0);
        let yaw = t.y.atan2(t.x);
        if let Some(id) = add_block(pl, c + n * 10.0, yaw, 16.0, 10.0, 1, Style::GasStation, GroundUse::Shop(ShopKind::Market), NO_DISTRICT) {
            let canopy = [c - t * 12.0 - n * 7.0, c + t * 12.0 - n * 7.0, c + t * 12.0 + n * 4.0, c - t * 12.0 + n * 4.0];
            let canopy = if signed_area(&canopy) < 0.0 { [canopy[3], canopy[2], canopy[1], canopy[0]] } else { canopy };
            st.push(Structure::Canopy { corners: canopy, height: 5.2 });
            let pos = pl.out.get(id as usize).and_then(|b| b.entrances.first()).map_or(Vec3::ZERO, |e| e.pos);
            pois.push(Poi { kind: PoiKind::GasStation, pos, building: Some(id), name: "Akaryakıt İstasyonu".to_string() });
            gas += 1;
        }
    }
    if let Some(bc) = plan.city(CityKind::Beach) {
        pois.push(Poi { kind: PoiKind::Beach, pos: bc.center.extend(2.0), building: None, name: format!("{} Plajı", bc.name) });
    }
}

fn outward_sea(ter: &Terrain, a: Vec2, b: Vec2) -> Vec2 {
    let n = outward(a, b);
    if ter.coast_d((a + b) * 0.5 + n * 30.0) < 0.0 { n } else { -n }
}

pub fn buildings_in_cells<'a>(set: &'a BuildingSet, cx: usize, cz: usize) -> &'a [u32] {
    if cx >= CELLS || cz >= CELLS {
        return &[];
    }
    let c = cz * CELLS + cx;
    match (set.cell_off.get(c), set.cell_off.get(c + 1)) {
        (Some(&a), Some(&b)) => set.cell_idx.get(a as usize..b as usize).unwrap_or(&[]),
        _ => &[],
    }
}
