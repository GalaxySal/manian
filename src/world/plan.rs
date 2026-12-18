use super::geo::rnd;
use super::{MAP, names};
use crate::math::{Vec2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CityKind {
    Port,
    Hill,
    Industrial,
    Beach,
}

#[derive(Clone, Debug)]
pub struct CityPlan {
    pub kind: CityKind,
    pub name: &'static str,
    pub center: Vec2,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub struct LakePlan {
    pub center: Vec2,
    pub rx: f32,
    pub rz: f32,
    pub rot: f32,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub seed: u32,
    pub cities: Vec<CityPlan>,
    pub coast_ctrl: Vec<(Vec2, f32)>,
    pub island: (Vec2, f32),
    pub rivers: Vec<Vec<Vec2>>,
    pub lake: LakePlan,
    pub mtn: (Vec2, Vec2),
    pub pass: Vec2,
    pub prison: Vec2,
    pub village_sites: Vec<Vec2>,
}

pub fn wp(u: f32, v: f32) -> Vec2 {
    vec2(u * MAP, v * MAP)
}

impl Plan {
    pub fn new(seed: u32) -> Plan {
        let mut k = 0;
        let mut j = |u: f32, v: f32, amt: f32| {
            k += 1;
            wp(u + (rnd(seed, k, 1) - 0.5) * 2.0 * amt, v + (rnd(seed, k, 2) - 0.5) * 2.0 * amt)
        };
        let ctrl = [
            (-0.03, 0.30, 0.30),
            (0.055, 0.40, 0.30),
            (0.05, 0.52, 0.30),
            (0.085, 0.62, 0.30),
            (0.075, 0.72, 0.28),
            (0.13, 0.80, 0.25),
            (0.18, 0.79, 0.15),
            (0.205, 0.75, 0.04),
            (0.23, 0.725, 0.02),
            (0.27, 0.712, 0.02),
            (0.31, 0.722, 0.08),
            (0.345, 0.765, 0.28),
            (0.37, 0.81, 0.30),
            (0.45, 0.835, 0.30),
            (0.55, 0.85, 0.22),
            (0.63, 0.862, 0.05),
            (0.70, 0.868, 0.03),
            (0.78, 0.866, 0.05),
            (0.86, 0.845, 0.30),
            (0.94, 0.855, 0.30),
            (1.03, 0.84, 0.30),
        ];
        let n = ctrl.len();
        let coast_ctrl = ctrl
            .iter()
            .enumerate()
            .map(|(i, &(u, v, r))| {
                let amt = if i == 0 || i + 1 == n || (7..=10).contains(&i) { 0.0 } else { 0.006 };
                (j(u, v, amt), r)
            })
            .collect();
        let cities = vec![
            CityPlan { kind: CityKind::Port, name: names::PORT_CITY, center: j(0.27, 0.688, 0.002), radius: 3600.0 },
            CityPlan { kind: CityKind::Hill, name: names::HILL_CITY, center: j(0.17, 0.355, 0.008), radius: 2000.0 },
            CityPlan { kind: CityKind::Industrial, name: names::IND_CITY, center: j(0.76, 0.42, 0.01), radius: 2800.0 },
            CityPlan { kind: CityKind::Beach, name: names::BEACH_TOWN, center: j(0.74, 0.853, 0.0), radius: 1500.0 },
        ];
        let river_a = [(0.36, 0.16), (0.29, 0.24), (0.215, 0.31), (0.195, 0.385), (0.15, 0.47), (0.12, 0.58), (0.10, 0.67), (0.08, 0.765)];
        let river_b = [(0.475, 0.262), (0.50, 0.33), (0.55, 0.45), (0.60, 0.58), (0.63, 0.72), (0.655, 0.91)];
        let river_c = [(0.43, 0.07), (0.455, 0.15), (0.465, 0.20)];
        let mut riv = |pts: &[(f32, f32)]| {
            let last = pts.len().saturating_sub(1);
            pts.iter().enumerate().map(|(i, &(u, v))| j(u, v, if i == 0 || i == last { 0.0 } else { 0.008 })).collect::<Vec<_>>()
        };
        let rivers = vec![riv(&river_a), riv(&river_b), riv(&river_c)];
        let sites = [
            (0.36, 0.50),
            (0.48, 0.62),
            (0.53, 0.43),
            (0.40, 0.36),
            (0.30, 0.45),
            (0.57, 0.75),
            (0.88, 0.62),
            (0.90, 0.30),
            (0.10, 0.22),
            (0.28, 0.31),
            (0.66, 0.31),
            (0.44, 0.76),
        ];
        let village_sites = sites.iter().map(|&(u, v)| j(u, v, 0.012)).collect();
        Plan {
            seed,
            cities,
            coast_ctrl,
            island: (wp(0.42, 0.93), 0.022 * MAP),
            rivers,
            lake: LakePlan { center: wp(0.47, 0.215), rx: 1700.0, rz: 900.0, rot: 0.35 },
            mtn: (wp(0.28, 0.165), wp(0.90, 0.16)),
            pass: wp(0.705, 0.17),
            prison: wp(0.62, 0.065),
            village_sites,
        }
    }

    pub fn city(&self, kind: CityKind) -> Option<&CityPlan> {
        self.cities.iter().find(|c| c.kind == kind)
    }

    pub fn city_weight(&self, p: Vec2) -> (f32, Option<CityKind>) {
        let mut best = (0.0, None);
        for c in &self.cities {
            if c.center.distance(p) > c.radius * 1.4 {
                continue;
            }
            let r = self.city_radius(c, p);
            let w = crate::math::smoothstep(r * 1.1, r * 0.55, p.distance(c.center));
            if w > best.0 {
                best = (w, Some(c.kind));
            }
        }
        best
    }

    pub fn city_radius(&self, c: &CityPlan, p: Vec2) -> f32 {
        let d = (p - c.center).normalize_or_zero();
        c.radius * (1.0 + 0.24 * crate::noise::fbm2(d * 1.7 + vec2(c.radius * 0.001, 0.0), 3, 2.0, 0.5, self.seed ^ 0x77))
    }

    pub fn lake_shape(&self, p: Vec2) -> f32 {
        lake_shape(&self.lake, self.seed, p)
    }
}

pub fn lake_shape(l: &LakePlan, seed: u32, p: Vec2) -> f32 {
    let far = p.distance(l.center) / l.rx.max(l.rz);
    if far > 1.8 {
        return far;
    }
    let d = (p - l.center).rotate(-l.rot);
    let warp = crate::noise::fbm2(p * (1.0 / 900.0), 3, 2.0, 0.5, seed ^ 0x1a4e) * 0.22;
    ((d.x / l.rx).powi(2) + (d.y / l.rz).powi(2)).sqrt() * (1.0 + warp)
}
