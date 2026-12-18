use super::World;
use super::network::DistrictKind;
use crate::math::{Vec2, vec2};
use crate::noise::{fbm2, hash32, unit, worley2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zone {
    Sea,
    Lake,
    River,
    Beach,
    Urban(DistrictKind),
    Wheat,
    Sunflower,
    Orchard,
    Olive,
    Vineyard,
    Pasture,
    PineForest,
    Deciduous,
    Scrub,
    Rock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Asphalt,
    Cobble,
    Paving,
    Grass,
    Field,
    Sand,
    Dirt,
    Gravel,
    Rock,
    Water,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TreeKind {
    Pine,
    Cypress,
    Plane,
    Oak,
    Poplar,
    Olive,
    Fruit,
    Palm,
    Shrub,
}

impl World {
    pub fn rural_zone(&self, p: Vec2) -> Zone {
        let h = self.terrain.base_height(p.x, p.y);
        let n = self.terrain.normal_at(p.x, p.y);
        let slope = 1.0 - n.y;
        let s = self.seed;
        if h > 1450.0 || slope > 0.5 {
            return Zone::Rock;
        }
        let forest = fbm2(p * (1.0 / 2800.0), 4, 2.0, 0.5, s ^ 201);
        if h > 600.0 || (slope > 0.22 && h > 260.0) || forest > 0.32 {
            return if h > 380.0 || forest > 0.45 { Zone::PineForest } else { Zone::Deciduous };
        }
        if self.terrain.river_near(p).is_some_and(|r| r.3 < 140.0) {
            return Zone::Deciduous;
        }
        let (_, id) = worley2(p * (1.0 / 240.0) + vec2(fbm2(p * (1.0 / 600.0), 2, 2.0, 0.5, s), 0.0) * 0.6, s ^ 202);
        let r = unit(hash32(id));
        let coastal = self.terrain.coast_d(p) < 9000.0;
        if slope > 0.09 {
            return if coastal && h < 380.0 && r < 0.5 {
                Zone::Olive
            } else if r < 0.75 {
                Zone::Vineyard
            } else {
                Zone::Scrub
            };
        }
        match (r * 100.0) as u32 {
            0..=34 => Zone::Wheat,
            35..=54 => Zone::Sunflower,
            55..=69 => Zone::Pasture,
            70..=81 => Zone::Orchard,
            82..=91 if coastal => Zone::Olive,
            _ => Zone::Pasture,
        }
    }

    pub fn zone_at(&self, x: f32, z: f32) -> Zone {
        let p = vec2(x, z);
        if self.terrain.coast_d(p) < 0.0 {
            return Zone::Sea;
        }
        if let Some(l) = self.terrain.water_level(p) {
            return if (l - self.terrain.lake_level).abs() < 0.01 { Zone::Lake } else { Zone::River };
        }
        if let Some(d) = self.district_at(x, z) {
            return Zone::Urban(d.kind);
        }
        let (b, _) = self.terrain.shore_weights(p);
        if b > 0.45 && self.terrain.coast_d(p) < 110.0 {
            return Zone::Beach;
        }
        self.rural_zone(p)
    }

    pub fn surface_at(&self, x: f32, z: f32) -> Surface {
        let p = vec2(x, z);
        if self.is_water(x, z) {
            return Surface::Water;
        }
        if let Some(h) = self.roads.nearest(p, 30.0, &|_| true) {
            if let Some(e) = self.roads.edges.get(h.edge as usize) {
                if h.dist <= e.carriage_half() {
                    return match e.class.surface() {
                        super::roads::RoadSurface::Asphalt => Surface::Asphalt,
                        super::roads::RoadSurface::Cobble => Surface::Cobble,
                        super::roads::RoadSurface::Dirt => Surface::Dirt,
                        super::roads::RoadSurface::Paving => Surface::Paving,
                    };
                }
                if h.dist <= e.half_width() {
                    return Surface::Paving;
                }
            }
        }
        self.zone_surface(self.zone_at(x, z), p)
    }

    pub fn zone_surface(&self, zone: Zone, p: Vec2) -> Surface {
        let n = self.terrain.normal_at(p.x, p.y);
        if n.y < 0.62 {
            return Surface::Rock;
        }
        match zone {
            Zone::Sea | Zone::Lake | Zone::River => Surface::Water,
            Zone::Beach => Surface::Sand,
            Zone::Urban(k) => match k {
                DistrictKind::Suburb | DistrictKind::Hillside | DistrictKind::Village | DistrictKind::MassHousing | DistrictKind::Stadium | DistrictKind::Citadel => Surface::Grass,
                DistrictKind::Industrial | DistrictKind::RailYard | DistrictKind::PowerPlant | DistrictKind::Prison => Surface::Gravel,
                DistrictKind::Port => Surface::Paving,
                DistrictKind::BeachFront if self.terrain.coast_d(p) < 120.0 => Surface::Sand,
                _ => Surface::Paving,
            },
            Zone::Wheat | Zone::Sunflower => Surface::Field,
            Zone::Vineyard | Zone::Olive | Zone::Orchard => Surface::Dirt,
            Zone::Rock => Surface::Rock,
            Zone::Scrub => Surface::Dirt,
            _ => Surface::Grass,
        }
    }

    /// Tree species and density (trees per 100 m²) for vegetation spawning at `p`.
    pub fn vegetation_at(&self, p: Vec2) -> Option<(TreeKind, f32)> {
        let z = self.zone_at(p.x, p.y);
        let h = self.terrain.base_height(p.x, p.y);
        match z {
            Zone::PineForest => Some((if h < 300.0 && unit(hash32(p.x as u32 ^ p.y as u32)) < 0.2 { TreeKind::Cypress } else { TreeKind::Pine }, 1.4)),
            Zone::Deciduous => Some((if self.terrain.river_near(p).is_some_and(|r| r.3 < 80.0) { TreeKind::Poplar } else { TreeKind::Oak }, 1.2)),
            Zone::Olive => Some((TreeKind::Olive, 0.6)),
            Zone::Orchard => Some((TreeKind::Fruit, 0.7)),
            Zone::Scrub => Some((TreeKind::Shrub, 0.5)),
            Zone::Pasture => Some((TreeKind::Oak, 0.02)),
            Zone::Rock if h < 1300.0 => Some((TreeKind::Pine, 0.08)),
            Zone::Urban(DistrictKind::Suburb | DistrictKind::Hillside | DistrictKind::Village | DistrictKind::MassHousing) => Some((TreeKind::Plane, 0.12)),
            Zone::Urban(DistrictKind::BeachFront) => Some((TreeKind::Palm, 0.08)),
            _ => None,
        }
    }
}
