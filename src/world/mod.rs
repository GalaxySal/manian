pub mod debug;
pub mod roads;
pub mod stream;

use crate::core::math::{Vec2, Vec3, vec2, vec3};
use crate::procgen::props::PropKind;
pub use roads::RoadNetwork;

pub const MAP_CELLS: usize = 512;
pub const WORLD_SIZE: f32 = 30000.0;
pub const WORLD_HALF: f32 = WORLD_SIZE * 0.5;
pub const CELL_SIZE: f32 = WORLD_SIZE / MAP_CELLS as f32;
pub const SEA_LEVEL: f32 = 0.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Zone {
    #[default]
    Sea,
    Beach,
    Farmland,
    Forest,
    Mountain,
    Village,
    CityCenter,
    CityResidential,
    OldTown,
    Industrial,
    Port,
    Park,
    Prison,
    River,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Asphalt,
    Cobble,
    Concrete,
    Sidewalk,
    Grass,
    Dirt,
    Sand,
    Rock,
    Water,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CityKind {
    PortMetropolis,
    HistoricHill,
    Industrial,
}

#[derive(Clone, Debug)]
pub struct City {
    pub name: String,
    pub kind: CityKind,
    pub center: Vec2,
    pub radius: f32,
    pub districts: Vec<District>,
}

#[derive(Clone, Debug)]
pub struct District {
    pub name: String,
    pub center: Vec2,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BuildingStyle {
    Apartment,
    ApartmentModern,
    OfficeTower,
    StoneHouse,
    TimberBayHouse,
    ShopRow,
    Bazaar,
    VillageHouse,
    Villa,
    Warehouse,
    Factory,
    BlockHousing,
    PoliceStation,
    Hospital,
    GasStation,
    PrisonBlock,
    Garage,
    Hotel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BuildingSpec {
    pub id: u32,
    pub center: Vec2,
    pub half: Vec2,
    pub yaw: f32,
    pub base_y: f32,
    pub height: f32,
    pub floors: u8,
    pub style: BuildingStyle,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropSpec {
    pub kind: PropKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PoiKind {
    SafeHouse,
    PoliceStation,
    JandarmaPost,
    Hospital,
    Garage,
    GasStation,
    Shop,
    Prison,
    TaxiStand,
    CourierDepot,
    TruckDepot,
    MissionGiver,
    PlayerSpawn,
    Beach,
    Viewpoint,
}

#[derive(Clone, Debug)]
pub struct Poi {
    pub kind: PoiKind,
    pub pos: Vec3,
    pub heading: f32,
    pub name: String,
    pub city: Option<usize>,
}

pub struct Map {
    pub seed: u64,
    pub zones: Vec<Zone>,
    pub roads: RoadNetwork,
    pub cities: Vec<City>,
    pub pois: Vec<Poi>,
    pub buildings: Vec<BuildingSpec>,
    pub props: Vec<PropSpec>,
}

pub fn cell_to_world(i: usize, j: usize) -> Vec2 {
    vec2((i as f32 + 0.5) * CELL_SIZE - WORLD_HALF, (j as f32 + 0.5) * CELL_SIZE - WORLD_HALF)
}

pub fn world_to_cell(x: f32, z: f32) -> Option<(usize, usize)> {
    let fx = (x + WORLD_HALF) / CELL_SIZE;
    let fz = (z + WORLD_HALF) / CELL_SIZE;
    if fx < 0.0 || fz < 0.0 || !fx.is_finite() || !fz.is_finite() {
        return None;
    }
    let (i, j) = (fx as usize, fz as usize);
    (i < MAP_CELLS && j < MAP_CELLS).then_some((i, j))
}

impl Map {
    pub fn generate(seed: u64) -> Map {
        Map {
            seed,
            zones: vec![Zone::Farmland; MAP_CELLS * MAP_CELLS],
            roads: RoadNetwork::default(),
            cities: Vec::new(),
            pois: vec![Poi { kind: PoiKind::PlayerSpawn, pos: vec3(0.0, 0.0, 0.0), heading: 0.0, name: String::new(), city: None }],
            buildings: Vec::new(),
            props: Vec::new(),
        }
    }

    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let _ = (x, z);
        2.0
    }

    pub fn normal_at(&self, x: f32, z: f32) -> Vec3 {
        let e = 1.0;
        let hx = self.height_at(x + e, z) - self.height_at(x - e, z);
        let hz = self.height_at(x, z + e) - self.height_at(x, z - e);
        vec3(-hx, 2.0 * e, -hz).normalize_or(Vec3::Y)
    }

    pub fn zone_at(&self, x: f32, z: f32) -> Zone {
        world_to_cell(x, z).and_then(|(i, j)| self.zones.get(j * MAP_CELLS + i).copied()).unwrap_or(Zone::Sea)
    }

    pub fn surface_at(&self, x: f32, z: f32) -> Surface {
        if self.height_at(x, z) < SEA_LEVEL { Surface::Water } else { Surface::Grass }
    }

    pub fn city_at(&self, x: f32, z: f32) -> Option<usize> {
        let p = vec2(x, z);
        self.cities.iter().position(|c| c.center.distance(p) < c.radius)
    }

    pub fn area_name(&self, x: f32, z: f32) -> String {
        let p = vec2(x, z);
        for c in &self.cities {
            if c.center.distance(p) < c.radius {
                if let Some(d) = c.districts.iter().find(|d| d.center.distance(p) < d.radius) {
                    return d.name.clone();
                }
                return c.name.clone();
            }
        }
        String::new()
    }

    pub fn find_poi(&self, kind: PoiKind, near: Vec3) -> Option<&Poi> {
        self.pois.iter().filter(|p| p.kind == kind).min_by(|a, b| a.pos.distance_sq(near).total_cmp(&b.pos.distance_sq(near)))
    }

    pub fn buildings_near(&self, p: Vec2, radius: f32, out: &mut Vec<u32>) {
        out.clear();
        for b in &self.buildings {
            if b.center.distance(p) < radius + b.half.length() {
                out.push(b.id);
            }
        }
    }

    pub fn building(&self, id: u32) -> Option<&BuildingSpec> {
        self.buildings.get(id as usize)
    }

    pub fn props_near(&self, p: Vec2, radius: f32, out: &mut Vec<u32>) {
        out.clear();
        for (i, pr) in self.props.iter().enumerate() {
            if pr.pos.xz().distance(p) < radius {
                out.push(i as u32);
            }
        }
    }
}
