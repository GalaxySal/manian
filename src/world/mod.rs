pub mod buildings;
pub mod collision;
pub mod facade;
pub mod geo;
pub mod mesh;
pub mod meshing;
pub mod names;
pub mod network;
pub mod plan;
pub mod props;
pub mod roads;
pub mod stream;
pub mod terrain;
pub mod zones;

#[cfg(test)]
mod tests;

use crate::math::{Aabb, Vec2, Vec3, vec2, vec3};
use buildings::{Building, BuildingSet, Poi, Structure};
use network::{District, NO_DISTRICT, Village};
use plan::{CityPlan, Plan};
use roads::RoadNetwork;
use terrain::Terrain;

pub const CELLS: usize = 512;
pub const CELL: f32 = 58.59375;
pub const MAP: f32 = CELL * CELLS as f32;
pub const CHUNK_CELLS: usize = 16;
pub const CHUNKS: usize = CELLS / CHUNK_CELLS;
pub const CHUNK: f32 = CELL * CHUNK_CELLS as f32;
pub const TILES: usize = 4;
pub const TILE: f32 = CHUNK / TILES as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    City,
    District,
    Village,
    Site,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub name: String,
    pub kind: PlaceKind,
    pub center: Vec2,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Timings {
    pub terrain_ms: f32,
    pub roads_ms: f32,
    pub buildings_ms: f32,
    pub total_ms: f32,
}

pub struct World {
    pub seed: u32,
    pub plan: Plan,
    pub terrain: Terrain,
    pub roads: RoadNetwork,
    pub districts: Vec<District>,
    pub district_map: Vec<u16>,
    pub villages: Vec<Village>,
    pub buildings: Vec<Building>,
    pub structures: Vec<Structure>,
    pub pois: Vec<Poi>,
    pub places: Vec<Place>,
    pub plazas: Vec<(Vec2, f32)>,
    pub timings: Timings,
    bcell_off: Vec<u32>,
    bcell_idx: Vec<u32>,
}

fn ms(t: std::time::Instant) -> f32 {
    t.elapsed().as_secs_f32() * 1000.0
}

impl World {
    pub fn generate(seed: u64) -> World {
        let t0 = std::time::Instant::now();
        let seed = (seed ^ (seed >> 32)) as u32;
        let plan = Plan::new(seed);
        let mut terrain = Terrain::bake(&plan);
        let terrain_ms = ms(t0);
        let t1 = std::time::Instant::now();
        let (builder, layout) = network::build(&plan, &terrain);
        let roads = builder.finish(&terrain, &layout.rails);
        let mut corr = Vec::new();
        roads.corridors(&mut corr, &terrain);
        for (p, r) in &layout.plazas {
            let y = terrain.base_height(p.x, p.y);
            corr.push(terrain::CorrSeg { a: *p, b: *p, ya: y, yb: y, flat: *r, bank_a: 10.0, bank_b: 10.0, wa: 1.0, wb: 1.0, layer: terrain::LAYER_MINOR });
        }
        for r in &terrain.rivers {
            for (i, w) in r.pts.windows(2).enumerate() {
                if let [a, b] = w {
                    let wa = r.width.get(i).copied().unwrap_or(10.0);
                    let ya = r.bed.get(i).copied().unwrap_or(0.0);
                    let yb = r.bed.get(i + 1).copied().unwrap_or(0.0);
                    corr.push(terrain::CorrSeg { a: *a, b: *b, ya, yb, flat: wa * 0.5, bank_a: 4.0 + wa * 0.2, bank_b: 4.0 + wa * 0.2, wa: 1.0, wb: 1.0, layer: terrain::LAYER_RIVER });
                }
            }
        }
        terrain.set_corridors(corr);
        let roads_ms = ms(t1);
        let t2 = std::time::Instant::now();
        let BuildingSet { buildings, structures, pois, cell_off, cell_idx } = buildings::generate(&plan, &terrain, &roads, &layout);
        let buildings_ms = ms(t2);
        let mut places = Vec::new();
        for c in &plan.cities {
            places.push(Place { name: c.name.to_string(), kind: PlaceKind::City, center: c.center, radius: c.radius });
        }
        for d in &layout.districts {
            if d.city.is_some() {
                places.push(Place { name: d.name.clone(), kind: PlaceKind::District, center: d.center, radius: d.radius * 0.6 });
            }
        }
        for v in &layout.villages {
            places.push(Place { name: v.name.to_string(), kind: PlaceKind::Village, center: v.center, radius: v.radius });
        }
        places.push(Place { name: names::PRISON.to_string(), kind: PlaceKind::Site, center: plan.prison, radius: 450.0 });
        places.push(Place { name: names::DAM.to_string(), kind: PlaceKind::Site, center: plan.lake.center, radius: 2000.0 });
        places.push(Place { name: names::ISLAND.to_string(), kind: PlaceKind::Site, center: plan.island.0, radius: plan.island.1 });
        places.push(Place { name: names::PASS.to_string(), kind: PlaceKind::Site, center: plan.pass, radius: 1500.0 });
        places.push(Place { name: names::MOUNTAINS.to_string(), kind: PlaceKind::Site, center: (plan.mtn.0 + plan.mtn.1) * 0.5, radius: 9000.0 });
        World {
            seed,
            plan,
            terrain,
            roads,
            districts: layout.districts,
            district_map: layout.district_map,
            villages: layout.villages,
            buildings,
            structures,
            pois,
            places,
            plazas: layout.plazas,
            timings: Timings { terrain_ms, roads_ms, buildings_ms, total_ms: ms(t0) },
            bcell_off: cell_off,
            bcell_idx: cell_idx,
        }
    }

    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        self.terrain.height_at(x, z)
    }

    pub fn normal_at(&self, x: f32, z: f32) -> Vec3 {
        self.terrain.normal_at(x, z)
    }

    pub fn water_level(&self, x: f32, z: f32) -> Option<f32> {
        self.terrain.water_level(vec2(x, z))
    }

    pub fn is_water(&self, x: f32, z: f32) -> bool {
        self.water_level(x, z).is_some_and(|l| l > self.height_at(x, z))
    }

    pub fn district_at(&self, x: f32, z: f32) -> Option<&District> {
        if x < 0.0 || z < 0.0 {
            return None;
        }
        let (cx, cz) = ((x / CELL) as usize, (z / CELL) as usize);
        if cx >= CELLS || cz >= CELLS {
            return None;
        }
        let id = self.district_map.get(cz * CELLS + cx).copied().unwrap_or(NO_DISTRICT);
        self.districts.get(id as usize)
    }

    pub fn city_at(&self, x: f32, z: f32) -> Option<&CityPlan> {
        let p = vec2(x, z);
        self.plan.cities.iter().find(|c| c.center.distance(p) < c.radius)
    }

    /// Best name for a location: "District, City", a village, a site, or the nearest named place.
    pub fn place_name(&self, x: f32, z: f32) -> String {
        let p = vec2(x, z);
        if let Some(d) = self.district_at(x, z) {
            if let Some(c) = d.city.and_then(|k| self.plan.city(k)) {
                return format!("{}, {}", d.name, c.name);
            }
            return d.name.clone();
        }
        self.places
            .iter()
            .filter(|pl| pl.kind != PlaceKind::District)
            .min_by(|a, b| (a.center.distance(p) / a.radius).total_cmp(&(b.center.distance(p) / b.radius)))
            .map_or_else(String::new, |pl| pl.name.clone())
    }

    pub fn buildings_in_cell(&self, cx: usize, cz: usize) -> &[u32] {
        if cx >= CELLS || cz >= CELLS {
            return &[];
        }
        let c = cz * CELLS + cx;
        match (self.bcell_off.get(c), self.bcell_off.get(c + 1)) {
            (Some(&a), Some(&b)) => self.bcell_idx.get(a as usize..b as usize).unwrap_or(&[]),
            _ => &[],
        }
    }

    pub fn buildings_in_aabb(&self, b: &Aabb, out: &mut Vec<u32>) {
        out.clear();
        let c = |v: f32| (v / CELL).floor().clamp(0.0, (CELLS - 1) as f32) as usize;
        for z in c(b.min.z)..=c(b.max.z) {
            for x in c(b.min.x)..=c(b.max.x) {
                for &id in self.buildings_in_cell(x, z) {
                    let Some(bd) = self.buildings.get(id as usize) else { continue };
                    let mut bb = Aabb::EMPTY;
                    for p in bd.corners {
                        bb.grow(vec3(p.x, bd.base_y, p.y));
                        bb.grow(vec3(p.x, bd.top_y() + 4.0, p.y));
                    }
                    if bb.intersects(b) {
                        out.push(id);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
    }

    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.get(id as usize)
    }
}
