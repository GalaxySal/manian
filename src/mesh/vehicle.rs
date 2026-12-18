//! Procedural vehicles lofted from side profile, plan and section curves.
//!
//! Light vertices use material class `Light` with full emissive; `uv.x` holds the `LightKind`
//! index so the renderer can switch head, tail, brake, indicator, reverse and beacon lights.

use super::vehicle_spec::{LightKind, VehicleSpec, spec};
use super::{Geo, Lod, StaticMesh, Surf, mix, rgb, shade};
use crate::gfx::{Material, material};
use crate::math::{Aabb, PI, TAU, Vec2, Vec3, smoothstep, vec2, vec3};
use crate::noise::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VehicleModel {
    Hatchback,
    Sedan,
    ClassicSedan,
    Wagon,
    Crossover,
    Taxi,
    Police,
    Dolmus,
    PanelVan,
    Pickup,
    JandarmaPickup,
    CityBus,
    LightTruck,
    SportsCoupe,
    Scooter,
}

impl VehicleModel {
    pub const ALL: [VehicleModel; 15] = [
        VehicleModel::Hatchback,
        VehicleModel::Sedan,
        VehicleModel::ClassicSedan,
        VehicleModel::Wagon,
        VehicleModel::Crossover,
        VehicleModel::Taxi,
        VehicleModel::Police,
        VehicleModel::Dolmus,
        VehicleModel::PanelVan,
        VehicleModel::Pickup,
        VehicleModel::JandarmaPickup,
        VehicleModel::CityBus,
        VehicleModel::LightTruck,
        VehicleModel::SportsCoupe,
        VehicleModel::Scooter,
    ];

    pub fn spec(self) -> VehicleSpec {
        spec(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Livery {
    Plain,
    Taxi,
    Police,
    Jandarma,
    Dolmus,
    Municipal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub body: [u8; 4],
    pub secondary: [u8; 4],
    pub livery: Livery,
    /// Seed for the licence plate text.
    pub plate: u32,
    pub metallic: bool,
}

impl Paint {
    /// A plausible factory/fleet finish for the model; service vehicles always get their livery.
    pub fn stock(model: VehicleModel, seed: u32) -> Paint {
        let mut r = Rng::new(u64::from(seed) ^ 0xCA2_5EED);
        let civil = [
            (rgb(236, 236, 232), 0.24),
            (rgb(30, 30, 32), 0.14),
            (rgb(150, 152, 156), 0.18),
            (rgb(92, 96, 102), 0.12),
            (rgb(28, 44, 86), 0.08),
            (rgb(130, 24, 28), 0.08),
            (rgb(200, 196, 180), 0.05),
            (rgb(52, 70, 54), 0.04),
            (rgb(112, 64, 34), 0.03),
            (rgb(214, 150, 40), 0.02),
            (rgb(60, 120, 170), 0.02),
        ];
        let mut x = r.f32() * civil.iter().map(|c| c.1).sum::<f32>();
        let mut body = civil[0].0;
        for (c, w) in civil {
            if x < w {
                body = c;
                break;
            }
            x -= w;
        }
        let (body, secondary, livery) = match model {
            VehicleModel::Taxi => (rgb(242, 196, 24), rgb(20, 20, 20), Livery::Taxi),
            VehicleModel::Police => (rgb(240, 242, 244), rgb(24, 40, 96), Livery::Police),
            VehicleModel::JandarmaPickup => (rgb(66, 82, 56), rgb(236, 236, 230), Livery::Jandarma),
            VehicleModel::Dolmus => (rgb(232, 226, 204), rgb(28, 132, 140), Livery::Dolmus),
            VehicleModel::CityBus => (rgb(240, 240, 236), rgb(26, 120, 150), Livery::Municipal),
            VehicleModel::ClassicSedan => {
                let old = [rgb(186, 160, 110), rgb(150, 40, 30), rgb(230, 226, 210), rgb(60, 80, 110), rgb(100, 110, 70)];
                (old.get(r.index(old.len())).copied().unwrap_or(old[0]), rgb(0, 0, 0), Livery::Plain)
            }
            _ => (body, rgb(0, 0, 0), Livery::Plain),
        };
        Paint { body, secondary, livery, plate: r.next_u32(), metallic: livery == Livery::Plain && model != VehicleModel::ClassicSedan && r.chance(0.6) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Body,
    Interior,
    Bonnet,
    Trunk,
    BumperFront,
    BumperRear,
    SteeringWheel,
    Door(u8),
}

/// A rigid piece with its own pivot. Vertices are relative to `pivot`; the renderer draws
/// `vehicle * translate(pivot) * rotate(axis, angle)` with `angle` in [0, max_angle].
#[derive(Clone, Debug)]
pub struct Part {
    pub kind: PartKind,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub max_angle: f32,
    pub opaque: StaticMesh,
    pub glass: StaticMesh,
    pub detachable: bool,
    /// Per opaque vertex crush softness for [front, rear, left, right, roof] impacts.
    pub zones: Vec<[u8; 5]>,
    pub rest: Vec<Vec3>,
    pub glass_broken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelMount {
    pub pos: Vec3,
    pub radius: f32,
    pub width: f32,
    pub steer: bool,
    pub driven: bool,
    /// Left wheels use `wheel` as is; right wheels rotate it 180 degrees about Y.
    pub left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    pub center: Vec3,
    pub radius: f32,
    pub normal: Vec3,
    pub rpm: bool,
}

#[derive(Clone, Debug)]
pub struct VehicleMesh {
    pub model: VehicleModel,
    pub parts: Vec<Part>,
    pub wheel: StaticMesh,
    pub wheels: Vec<WheelMount>,
    pub dials: Vec<Dial>,
    pub plate_text: String,
    pub bounds: Aabb,
}

impl VehicleMesh {
    pub fn triangle_count(&self) -> usize {
        self.parts.iter().map(|p| p.opaque.triangle_count() + p.glass.triangle_count()).sum::<usize>() + self.wheel.triangle_count() * self.wheels.len()
    }

    /// Dents the bodywork: vertices within `radius` of `point` (vehicle space) move along `dir`
    /// by up to `depth`, limited per vertex by its crush zone. Returns a bitmask of changed parts.
    pub fn impact(&mut self, point: Vec3, dir: Vec3, depth: f32, radius: f32) -> u64 {
        let d = dir.normalize_or(Vec3::ZERO);
        let zone = |v: &[u8; 5]| {
            let w = [-d.z, d.z, d.x, -d.x, -d.y];
            v.iter().zip(w).map(|(&z, k)| f32::from(z) / 255.0 * k.max(0.0)).sum::<f32>().clamp(0.15, 1.0)
        };
        let mut mask = 0u64;
        for (pi, part) in self.parts.iter_mut().enumerate() {
            let mut changed = false;
            for ((v, rest), z) in part.opaque.vertices.iter_mut().zip(part.rest.iter()).zip(part.zones.iter()) {
                let wp = part.pivot + vec3(v.pos[0], v.pos[1], v.pos[2]);
                let dist = (wp - point).length();
                if dist >= radius {
                    continue;
                }
                let fall = 1.0 - smoothstep(0.0, radius, dist);
                let cur = vec3(v.pos[0], v.pos[1], v.pos[2]);
                let target = cur + d * (depth * fall * zone(z));
                let off = target - *rest;
                let lim = 0.3 * zone(z);
                let off = if off.length() > lim { off.normalize_or(Vec3::ZERO) * lim } else { off };
                let np = *rest + off;
                v.pos = np.to_array();
                changed = true;
            }
            if changed {
                if depth > 0.08 && !part.glass.is_empty() && part.glass.bounds.is_valid() {
                    let gb = part.glass.bounds;
                    let c = part.pivot + gb.center();
                    if (c - point).length() < radius + gb.half().length() {
                        part.glass_broken = true;
                    }
                }
                mask |= 1 << pi.min(63);
            }
        }
        mask
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    Car,
    Pickup(f32),
    Truck(f32),
    Bus,
    Scooter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rim {
    Alloy5,
    Alloy10,
    Steel,
    Truck,
}

pub(crate) struct BodyDef {
    pub name: &'static str,
    pub length: f32,
    pub width: f32,
    pub height: f32,
    pub wheelbase: f32,
    pub front_oh: f32,
    pub track: f32,
    pub wheel_r: f32,
    tyre_w: f32,
    pub clearance: f32,
    pub belt: f32,
    top: &'static [(f32, f32)],
    u_cowl: f32,
    pub u_roof0: f32,
    u_roof1: f32,
    u_deck: f32,
    taper: f32,
    box_e: f32,
    /// Door spans along the body (u0, u1, side: -1 left only, 1 right only, 0 both).
    pub doors: &'static [(f32, f32, i8)],
    glass: &'static [(f32, f32)],
    kind: Kind,
    rim: Rim,
    trim: [u8; 4],
    interior: [u8; 4],
    lamp: (f32, f32),
}

const DARK: [u8; 4] = [34, 34, 36, 255];

pub(crate) fn body_def(m: VehicleModel) -> BodyDef {
    use VehicleModel as V;
    let car = |name, length, width, height, wheelbase, front_oh, track, wheel_r, clearance, belt, top, cuts: [f32; 4], doors, glass, rim, trim| BodyDef {
        name,
        length,
        width,
        height,
        wheelbase,
        front_oh,
        track,
        wheel_r,
        tyre_w: 0.2,
        clearance,
        belt,
        top,
        u_cowl: cuts[0],
        u_roof0: cuts[1],
        u_roof1: cuts[2],
        u_deck: cuts[3],
        taper: 0.8,
        box_e: 2.6,
        doors,
        glass,
        kind: Kind::Car,
        rim,
        trim,
        interior: rgb(58, 58, 62),
        lamp: (0.3, 0.11),
    };
    const D4: &[(f32, f32, i8)] = &[(0.31, 0.515, 0), (0.515, 0.71, 0)];
    match m {
        V::Hatchback => car("Anka Serce", 4.05, 1.73, 1.45, 2.58, 0.82, 1.5, 0.31, 0.15, 0.96, &[(0.0, 0.62), (0.03, 0.76), (0.1, 0.84), (0.27, 0.93), (0.43, 1.38), (0.6, 1.45), (0.8, 1.41), (0.93, 1.2), (0.975, 0.98), (1.0, 0.88)], [0.27, 0.43, 0.8, 0.95], &[(0.33, 0.535, 0), (0.535, 0.73, 0)], &[(0.3, 0.52), (0.55, 0.76)], Rim::Alloy5, DARK),
        V::Sedan | V::Taxi | V::Police => {
            let mut b = car(
                match m {
                    V::Taxi => "Anka Doruk Taksi",
                    V::Police => "Anka Doruk Polis",
                    _ => "Anka Doruk",
                },
                4.53,
                1.79,
                1.5,
                2.64,
                0.9,
                1.55,
                0.31,
                0.15,
                0.98,
                &[(0.0, 0.64), (0.03, 0.78), (0.1, 0.86), (0.27, 0.95), (0.41, 1.4), (0.55, 1.5), (0.69, 1.46), (0.84, 1.06), (0.95, 1.03), (1.0, 0.92)],
                [0.27, 0.41, 0.69, 0.84],
                D4,
                &[(0.29, 0.505), (0.53, 0.69)],
                if m == V::Sedan { Rim::Alloy10 } else { Rim::Steel },
                if m == V::Sedan { rgb(0, 0, 0) } else { DARK },
            );
            b.lamp = (0.32, 0.1);
            b
        }
        V::ClassicSedan => {
            let mut b = car("Anka Yayla 1.6", 4.27, 1.65, 1.4, 2.49, 0.86, 1.38, 0.29, 0.17, 0.96, &[(0.0, 0.7), (0.012, 0.86), (0.25, 0.9), (0.31, 0.93), (0.4, 1.35), (0.52, 1.4), (0.7, 1.39), (0.78, 1.04), (0.985, 1.0), (1.0, 0.86)], [0.31, 0.4, 0.7, 0.78], &[(0.33, 0.52, 0), (0.52, 0.7, 0)], &[(0.33, 0.505), (0.53, 0.69)], Rim::Steel, rgb(180, 182, 186));
            b.box_e = 3.6;
            b.taper = 0.86;
            b.lamp = (0.24, 0.15);
            b
        }
        V::Wagon => car("Brenner Karawan", 4.7, 1.8, 1.48, 2.69, 0.9, 1.55, 0.32, 0.15, 0.98, &[(0.0, 0.64), (0.03, 0.77), (0.1, 0.86), (0.26, 0.95), (0.39, 1.4), (0.5, 1.48), (0.88, 1.45), (0.965, 1.28), (0.99, 1.0), (1.0, 0.9)], [0.26, 0.39, 0.88, 0.97], &[(0.3, 0.51, 0), (0.51, 0.7, 0)], &[(0.29, 0.5), (0.525, 0.69), (0.71, 0.87)], Rim::Alloy5, rgb(0, 0, 0)),
        V::Crossover => {
            let mut b = car("Velora Duna", 4.34, 1.8, 1.65, 2.67, 0.86, 1.56, 0.34, 0.21, 1.1, &[(0.0, 0.75), (0.03, 0.9), (0.1, 0.98), (0.26, 1.07), (0.41, 1.56), (0.55, 1.65), (0.8, 1.62), (0.92, 1.45), (0.97, 1.15), (1.0, 1.02)], [0.26, 0.41, 0.8, 0.95], &[(0.32, 0.52, 0), (0.52, 0.72, 0)], &[(0.3, 0.505), (0.535, 0.71), (0.73, 0.82)], Rim::Alloy10, DARK);
            b.tyre_w = 0.22;
            b
        }
        V::Dolmus => {
            let mut b = car("Brenner Kervan", 6.0, 2.0, 2.65, 3.66, 1.0, 1.7, 0.37, 0.2, 1.3, &[(0.0, 0.75), (0.03, 1.05), (0.09, 1.22), (0.14, 1.35), (0.23, 2.45), (0.3, 2.62), (0.97, 2.62), (0.995, 2.4), (1.0, 2.2)], [0.14, 0.24, 0.97, 0.995], &[(0.14, 0.25, 0), (0.28, 0.4, 1)], &[(0.15, 0.24), (0.29, 0.39), (0.41, 0.52), (0.54, 0.65), (0.67, 0.78), (0.8, 0.93)], Rim::Steel, DARK);
            b.box_e = 4.5;
            b.taper = 0.92;
            b.tyre_w = 0.22;
            b.lamp = (0.26, 0.14);
            b
        }
        V::PanelVan => {
            let mut b = car("Velora Kargo", 4.4, 1.83, 1.85, 2.75, 0.86, 1.56, 0.31, 0.17, 1.15, &[(0.0, 0.7), (0.03, 0.9), (0.12, 1.02), (0.22, 1.12), (0.36, 1.78), (0.45, 1.85), (0.97, 1.84), (0.995, 1.7), (1.0, 1.5)], [0.22, 0.37, 0.97, 0.995], &[(0.25, 0.45, 0)], &[(0.26, 0.44)], Rim::Steel, DARK);
            b.box_e = 4.0;
            b.taper = 0.9;
            b
        }
        V::Pickup | V::JandarmaPickup => {
            let mut b = car(if m == V::Pickup { "Anka Kaya" } else { "Anka Kaya Jandarma" }, 5.33, 1.86, 1.82, 3.09, 0.95, 1.56, 0.38, 0.27, 1.22, &[(0.0, 0.95), (0.03, 1.05), (0.1, 1.12), (0.2, 1.19), (0.32, 1.76), (0.4, 1.82), (0.6, 1.8), (0.618, 1.3), (0.63, 1.24), (1.0, 1.2)], [0.2, 0.32, 0.6, 0.62], &[(0.22, 0.42, 0), (0.42, 0.59, 0)], &[(0.23, 0.41), (0.435, 0.58)], if m == V::Pickup { Rim::Alloy5 } else { Rim::Steel }, DARK);
            b.kind = Kind::Pickup(0.63);
            b.box_e = 3.4;
            b.tyre_w = 0.26;
            b.lamp = (0.26, 0.14);
            b
        }
        V::CityBus => {
            let mut b = car("Otokent 12", 12.0, 2.55, 3.1, 5.9, 2.7, 2.1, 0.5, 0.32, 1.1, &[(0.0, 0.45), (0.004, 1.0), (0.012, 2.9), (0.03, 3.08), (0.98, 3.08), (0.995, 2.9), (1.0, 0.5)], [0.006, 0.03, 0.98, 0.995], &[(0.015, 0.09, 1), (0.45, 0.53, 1)], &[(0.016, 0.09), (0.1, 0.18), (0.19, 0.27), (0.28, 0.36), (0.37, 0.445), (0.455, 0.525), (0.535, 0.62), (0.63, 0.71), (0.72, 0.8), (0.81, 0.89), (0.9, 0.965)], Rim::Truck, DARK);
            b.kind = Kind::Bus;
            b.box_e = 7.0;
            b.taper = 0.96;
            b.tyre_w = 0.3;
            b.interior = rgb(90, 96, 104);
            b.lamp = (0.24, 0.14);
            b
        }
        V::LightTruck => {
            let mut b = car("Brenner Hamal 7.5", 6.4, 2.1, 2.9, 3.4, 1.1, 1.75, 0.42, 0.3, 1.35, &[(0.0, 0.6), (0.01, 1.3), (0.02, 2.05), (0.045, 2.3), (0.25, 2.3), (0.27, 2.25)], [0.02, 0.045, 0.25, 0.27], &[(0.06, 0.24, 0)], &[(0.07, 0.23)], Rim::Truck, DARK);
            b.kind = Kind::Truck(0.27);
            b.box_e = 5.0;
            b.taper = 0.94;
            b.tyre_w = 0.26;
            b.lamp = (0.24, 0.14);
            b
        }
        V::SportsCoupe => {
            let mut b = car("Velora Ruzgar", 4.4, 1.85, 1.3, 2.57, 0.9, 1.6, 0.33, 0.12, 0.88, &[(0.0, 0.52), (0.03, 0.66), (0.1, 0.74), (0.31, 0.86), (0.45, 1.22), (0.55, 1.3), (0.66, 1.25), (0.86, 0.98), (0.97, 0.94), (1.0, 0.84)], [0.31, 0.45, 0.66, 0.86], &[(0.32, 0.6, 0)], &[(0.33, 0.58), (0.6, 0.66)], Rim::Alloy10, rgb(0, 0, 0));
            b.taper = 0.72;
            b.tyre_w = 0.24;
            b.lamp = (0.34, 0.08);
            b
        }
        V::Scooter => {
            let mut b = car("Anka Vizz 125", 1.9, 0.7, 1.15, 1.3, 0.3, 0.0, 0.27, 0.12, 0.6, &[(0.0, 0.9), (1.0, 0.9)], [0.0, 0.0, 1.0, 1.0], &[], &[], Rim::Alloy5, DARK);
            b.kind = Kind::Scooter;
            b.tyre_w = 0.11;
            b
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cls {
    Paint,
    Trim,
    Glass,
    Under,
    Liner,
    Bed,
}

type CapTri = (Vec3, Vec3, [u8; 4], [u8; 4], bool);

struct PB {
    kind: PartKind,
    pivot: Vec3,
    axis: Vec3,
    max_angle: f32,
    detachable: bool,
    opaque: Geo,
    glass: Geo,
}

impl PB {
    fn new(kind: PartKind, pivot: Vec3, axis: Vec3, max_angle: f32, detachable: bool) -> PB {
        PB { kind, pivot, axis, max_angle, detachable, opaque: Geo::new(), glass: Geo::new() }
    }
}

struct Ctx<'a> {
    d: &'a BodyDef,
    paint: Paint,
    lod: Lod,
    z_front: f32,
    parts: Vec<PB>,
    dials: Vec<Dial>,
}

fn paint_mat(p: &Paint) -> [u8; 4] {
    material(if p.metallic { 0.28 } else { 0.38 }, if p.metallic { 0.6 } else { 0.0 }, 0.0, Material::CarPaint)
}

impl Ctx<'_> {
    fn z(&self, u: f32) -> f32 {
        self.z_front + u * self.d.length
    }

    fn livery(&self, u: f32, y: f32, x: f32) -> [u8; 4] {
        let p = self.paint;
        let d = self.d;
        let side = x.abs() > d.width * 0.38;
        match p.livery {
            Livery::Plain => p.body,
            Livery::Taxi => {
                let band = side && (y - (d.belt - 0.14)).abs() < 0.035 && u > 0.3 && u < 0.72;
                if band && ((u * d.length / 0.07).floor() as i32 + ((y - d.belt) / 0.035).floor() as i32).rem_euclid(2) == 0 { p.secondary } else if band { rgb(240, 240, 240) } else { p.body }
            }
            Livery::Police => {
                if side && y > d.belt - 0.32 && y < d.belt - 0.08 && u > 0.08 && u < 0.92 {
                    p.secondary
                } else if side && (y - (d.belt - 0.06)).abs() < 0.015 && u > 0.08 && u < 0.92 {
                    rgb(40, 110, 200)
                } else {
                    p.body
                }
            }
            Livery::Jandarma => {
                if side && (y - (d.belt - 0.15)).abs() < 0.05 && u < 0.62 {
                    p.secondary
                } else {
                    p.body
                }
            }
            Livery::Dolmus => {
                if side && (y - (d.belt - 0.12)).abs() < 0.06 {
                    p.secondary
                } else {
                    p.body
                }
            }
            Livery::Municipal => {
                if y < d.belt - 0.15 {
                    p.secondary
                } else {
                    p.body
                }
            }
        }
    }

    fn top(&self, u: f32) -> f32 {
        super::curve(self.d.top, u)
    }

    fn arch(&self, z: f32) -> Option<f32> {
        let d = self.d;
        let ra = d.wheel_r + 0.05;
        [-d.wheelbase * 0.5, d.wheelbase * 0.5].iter().find_map(|&az| {
            let dz = z - az;
            if dz.abs() < ra { Some(d.wheel_r + (ra * ra - dz * dz).max(0.0).sqrt()) } else { None }
        })
    }

    /// Right half section from bottom centre to top centre: (point, segment id).
    fn section(&self, u: f32) -> Vec<(Vec2, u8)> {
        let d = self.d;
        let z = self.z(u);
        let end_f = 1.0 - smoothstep(0.0, 0.1, u);
        let end_r = 1.0 - smoothstep(1.0, 0.92, u);
        let round = if d.box_e > 4.0 { 0.04 } else { 0.16 };
        let w = d.width * 0.5 * (1.0 - round * end_f * end_f - round * 0.8 * end_r * end_r);
        let top = self.top(u);
        let glass = u > d.u_cowl && u < d.u_deck;
        let yb = d.clearance + 0.02;
        let mut ys = d.clearance + 0.14;
        let mut belt = d.belt.min(top - 0.04);
        if let Kind::Pickup(bed) = d.kind
            && u >= bed
        {
            belt = top - 0.02;
        }
        let arch = self.arch(z);
        let inner = d.track * 0.5 - d.tyre_w * 0.5 - 0.04;
        let (p1, p2, p3) = match arch {
            Some(ay) => {
                ys = ys.max(ay);
                (vec2(inner.min(w * 0.8), yb), vec2(inner.min(w * 0.8), ay), vec2(w * 1.01, ay))
            }
            None => (vec2(w * 0.84, yb), vec2(w * 0.95, yb + 0.05), vec2(w * 0.99, ys)),
        };
        let shoulder = vec2(w, belt - 0.04);
        let mut pts = vec![(vec2(0.0, yb), 0), (p1, 1), (p2, 1), (p3, 2), (vec2(w * 1.005, (ys + belt) * 0.5), 2), (shoulder, 3)];
        let crown = d.width * 0.012;
        match d.kind {
            Kind::Pickup(bed) if u >= bed => {
                let floor = d.clearance + 0.45;
                pts.extend_from_slice(&[(vec2(w * 0.99, top), 3), (vec2(w * 0.93, top), 7), (vec2(w * 0.92, floor), 7), (vec2(0.0, floor), 7)]);
            }
            _ if glass => {
                let wr = w * d.taper;
                pts.extend_from_slice(&[(vec2(w * 0.985, belt), 4), (vec2(wr, top - 0.06), 5), (vec2(wr * 0.8, top - 0.01), 6), (vec2(0.0, top + crown * 0.5), 6)]);
            }
            _ => {
                pts.extend_from_slice(&[(vec2(w * 0.97, top - 0.03), 3), (vec2(w * 0.88, top - 0.008), 5), (vec2(w * 0.55, top), 6), (vec2(0.0, top + crown), 6)]);
            }
        }
        pts
    }

    fn quad_class(&self, u: f32, seg: u8, x: f32) -> (Cls, usize) {
        let d = self.d;
        let side = x.abs() > 0.05;
        let in_glass = |a: f32| d.glass.iter().any(|g| a > g.0 && a < g.1);
        let ws = u > d.u_cowl && u < d.u_roof0;
        let rw = u > d.u_roof1 && u < d.u_deck;
        let cls = match seg {
            0 => Cls::Under,
            1 => Cls::Liner,
            7 => Cls::Bed,
            4 if in_glass(u) => Cls::Glass,
            5 | 6 if ws || rw => Cls::Glass,
            2 if d.trim != rgb(0, 0, 0) && d.box_e < 4.0 && (u < 0.06 || u > 0.95) => Cls::Trim,
            _ => Cls::Paint,
        };
        let mut part = 0;
        if (2..=4).contains(&seg) && side {
            let mut k = 0;
            for dr in d.doors {
                for left in [true, false] {
                    if (dr.2 < 0 && !left) || (dr.2 > 0 && left) {
                        continue;
                    }
                    if (x < 0.0) == left && u > dr.0 && u < dr.1 {
                        part = 7 + k;
                    }
                    k += 1;
                }
            }
        }
        if matches!(d.kind, Kind::Car) && part == 0 {
            if (3..=6).contains(&seg) && u > 0.035 && u < d.u_cowl - 0.005 && cls == Cls::Paint {
                part = 2;
            }
            if (3..=6).contains(&seg) && u > d.u_deck + 0.005 && u < 0.985 && cls == Cls::Paint {
                part = 3;
            }
        }
        (cls, part)
    }

    fn color_of(&self, cls: Cls, u: f32, p: Vec3) -> ([u8; 4], [u8; 4]) {
        match cls {
            Cls::Paint => (self.livery(u, p.y, p.x), paint_mat(&self.paint)),
            Cls::Trim => (self.d.trim, material(0.6, 0.0, 0.0, Material::Rubber)),
            Cls::Glass => (rgb(40, 52, 60), material(0.05, 0.0, 0.0, Material::Glass)),
            Cls::Under | Cls::Liner => (rgb(24, 24, 26), material(0.9, 0.0, 0.0, Material::Generic)),
            Cls::Bed => (rgb(30, 30, 32), material(0.8, 0.0, 0.0, Material::Rubber)),
        }
    }

    fn stations(&self) -> Vec<f32> {
        let d = self.d;
        let n = self.lod.pick(16, 12, 7);
        let end = if let Kind::Truck(cab) = d.kind { cab } else { 1.0 };
        let mut us: Vec<f32> = (0..=n).map(|k| end * k as f32 / n as f32).collect();
        if self.lod != Lod::L2 {
            for c in [d.u_cowl, d.u_roof0, d.u_roof1, d.u_deck] {
                us.push(c);
            }
            for g in d.glass {
                us.push(g.0);
                us.push(g.1);
            }
            for dr in d.doors {
                us.push(dr.0);
                us.push(dr.1);
            }
            if let Kind::Pickup(bed) = d.kind {
                us.push(bed - 0.002);
                us.push(bed);
            }
            let ra = d.wheel_r + 0.05;
            for az in [-d.wheelbase * 0.5, d.wheelbase * 0.5] {
                let k = self.lod.pick(5, 3, 2);
                for i in 0..=k {
                    let z = az - ra + 2.0 * ra * i as f32 / k as f32;
                    us.push((z - self.z_front) / d.length);
                }
            }
            us.extend_from_slice(&[0.012, 0.035, 0.965, 0.988].map(|u| u * end));
        }
        us.retain(|u| (0.0..=end).contains(u));
        us.sort_by(f32::total_cmp);
        us.dedup_by(|a, b| (*a - *b).abs() < 0.004);
        us
    }

    fn body(&mut self) {
        let us = self.stations();
        let sub = self.lod == Lod::L0;
        let mut rings: Vec<Vec<(Vec3, u8)>> = Vec::new();
        for &u in &us {
            let half = self.section(u);
            let half: Vec<(Vec2, u8)> = if self.lod == Lod::L2 { half.iter().enumerate().filter(|(k, _)| matches!(k, 0 | 2 | 3 | 5 | 6 | 7 | 9)).map(|x| *x.1).collect() } else { half };
            let mut half2: Vec<(Vec2, u8)> = Vec::new();
            for (k, &(p, s)) in half.iter().enumerate() {
                half2.push((p, s));
                if sub
                    && let Some(&(q, _)) = half.get(k + 1)
                    && (3..=6).contains(&k)
                {
                    let bulge = if k == 3 { 0.008 } else { 0.004 };
                    half2.push(((p + q) * 0.5 + vec2(bulge, bulge * 0.5), s));
                }
            }
            let z = self.z(u);
            let mut ring = Vec::new();
            for &(p, s) in half2.iter().rev() {
                ring.push((vec3(p.x, p.y, z), s));
            }
            for &(p, s) in half2.iter().skip(1).take(half2.len().saturating_sub(2)) {
                ring.push((vec3(-p.x, p.y, z), s));
            }
            rings.push(ring);
        }
        let nr = rings.first().map_or(0, |r| r.len());
        if rings.iter().any(|r| r.len() != nr) || nr < 4 {
            return;
        }
        let ns = rings.len();
        let at = |j: usize, i: usize| rings.get(j).and_then(|r| r.get(i % nr)).map_or(Vec3::ZERO, |x| x.0);
        let mut nrm = vec![Vec3::Y; ns * nr];
        for j in 0..ns {
            for i in 0..nr {
                let dv = at((j + 1).min(ns - 1), i) - at(j.saturating_sub(1), i);
                let du = at(j, i + 1) - at(j, i + nr - 1);
                let c = vec3(0.0, at(j, i).y.min(self.d.height * 0.5), at(j, i).z);
                let mut n = dv.cross(du).normalize_or(Vec3::Y);
                if n.dot(at(j, i) - c) < 0.0 {
                    n = -n;
                }
                if let Some(s) = nrm.get_mut(j * nr + i) {
                    *s = n;
                }
            }
        }
        let mut maps: Vec<Vec<u32>> = Vec::new();
        let half_n = nr / 2;
        for j in 0..ns - 1 {
            let u = (us.get(j).copied().unwrap_or(0.0) + us.get(j + 1).copied().unwrap_or(0.0)) * 0.5;
            for i in 0..nr {
                let i2 = (i + 1) % nr;
                let seg = {
                    let (Some(a), Some(b)) = (rings.get(j).and_then(|r| r.get(i)), rings.get(j).and_then(|r| r.get(i2))) else { continue };
                    if i < half_n { b.1 } else { a.1 }
                };
                let cx = (at(j, i).x + at(j, i2).x) * 0.5;
                let (cls, part) = self.quad_class(u, seg, cx);
                let glass = cls == Cls::Glass;
                let key = part * 2 + usize::from(glass);
                while maps.len() <= key {
                    maps.push(vec![u32::MAX; ns * nr]);
                }
                let corners = [(j, i), (j + 1, i), (j + 1, i2), (j, i2)];
                let mut idx = [0u32; 4];
                for (c, &(jj, ii)) in corners.iter().enumerate() {
                    let gi = jj * nr + ii;
                    let existing = maps.get(key).and_then(|m| m.get(gi)).copied().unwrap_or(u32::MAX);
                    let id = if existing != u32::MAX {
                        existing
                    } else {
                        let p = at(jj, ii);
                        let uu = us.get(jj).copied().unwrap_or(0.0);
                        let (col, mat) = self.color_of(cls, uu, p);
                        let n = nrm.get(gi).copied().unwrap_or(Vec3::Y);
                        let Some(pb) = self.parts.get_mut(part) else { continue };
                        let g = if glass { &mut pb.glass } else { &mut pb.opaque };
                        let v = g.vertex(Surf::new(p - pb.pivot, col, mat), n);
                        if let Some(m) = maps.get_mut(key).and_then(|m| m.get_mut(gi)) {
                            *m = v;
                        }
                        v
                    };
                    if let Some(s) = idx.get_mut(c) {
                        *s = id;
                    }
                }
                if let Some(pb) = self.parts.get_mut(part) {
                    let g = if glass { &mut pb.glass } else { &mut pb.opaque };
                    g.quad(idx[0], idx[1], idx[2], idx[3]);
                }
            }
        }
        for (j, front) in [(0usize, true), (ns - 1, false)] {
            let Some(ring) = rings.get(j) else { continue };
            let pts: Vec<Vec3> = ring.iter().map(|x| x.0).collect();
            self.cap(&pts, front);
        }
        for pb in self.parts.iter_mut().take(4) {
            if matches!(pb.kind, PartKind::Bonnet | PartKind::Trunk) {
                pb.opaque.double_side(0, 0, pb.opaque.idx.len());
            }
        }
    }

    fn cap(&mut self, ring: &[Vec3], front: bool) {
        let d = self.d;
        let n = ring.len();
        if n < 3 {
            return;
        }
        let c = ring.iter().fold(Vec3::ZERO, |a, &p| a + p) / n as f32;
        let truck_back = !front && matches!(d.kind, Kind::Truck(_));
        let dir = if front { vec3(0.0, 0.0, -1.0) } else { Vec3::Z };
        let bulge: f32 = if front { -0.05 } else { 0.04 } * if d.box_e > 4.0 { 0.2 } else { 1.0 };
        let body_col = |p: Vec3| {
            let gl = !front && d.u_deck > 0.97 && p.y > d.belt + 0.05 && p.y < d.height - 0.12 && p.x.abs() < d.width * 0.5 * d.taper - 0.08;
            let ws = front && d.u_cowl < 0.03 && p.y > d.belt + 0.1 && p.y < d.height - 0.1 && p.x.abs() < d.width * 0.45;
            if (gl || ws) && !truck_back {
                (rgb(40, 52, 60), material(0.05, 0.0, 0.0, Material::Glass), true)
            } else if p.y < d.clearance + 0.06 {
                (rgb(24, 24, 26), material(0.9, 0.0, 0.0, Material::Generic), false)
            } else {
                (self.livery(if front { 0.0 } else { 1.0 }, p.y, p.x), paint_mat(&self.paint), false)
            }
        };
        let mid = c + dir * bulge.abs();
        let tris: Vec<CapTri> = (0..n)
            .filter_map(|i| {
                let (Some(&a), Some(&b)) = (ring.get(i), ring.get((i + 1) % n)) else { return None };
                let (col, mat, glass) = body_col((a + b + mid) / 3.0);
                Some((a, b, col, mat, glass))
            })
            .collect();
        let Some(pb) = self.parts.get_mut(0) else { return };
        for (a, b, col, mat, glass) in tris {
            let nrm = dir;
            let g = if glass { &mut pb.glass } else { &mut pb.opaque };
            let ia = g.vertex(Surf::new(a, col, mat), (nrm + (a - c).normalize_or(Vec3::ZERO) * 0.3).normalize_or(nrm));
            let ib = g.vertex(Surf::new(b, col, mat), (nrm + (b - c).normalize_or(Vec3::ZERO) * 0.3).normalize_or(nrm));
            let ic = g.vertex(Surf::new(mid, col, mat), nrm);
            let e = (b - a).cross(mid - a);
            if e.dot(dir) >= 0.0 { g.tri(ia, ib, ic) } else { g.tri(ia, ic, ib) }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lamp(&mut self, part: usize, c: Vec3, w: f32, h: f32, normal: Vec3, color: [u8; 4], kind: LightKind) {
        let Some(pb) = self.parts.get_mut(part) else { return };
        let right = Vec3::Y.cross(normal).normalize_or(Vec3::X);
        let up = normal.cross(right).normalize_or(Vec3::Y);
        let mat = material(0.1, 0.0, 1.0, Material::Light);
        let g = &mut pb.opaque;
        let cols = if self.lod == Lod::L2 { 1 } else { 3 };
        let start = g.len();
        for j in 0..2 {
            for i in 0..=cols {
                let s = i as f32 / cols as f32 - 0.5;
                let t = j as f32 - 0.5;
                let wrap = -normal * (s * s * w * 0.25);
                let p = c - pb.pivot + right * (s * w) + up * (t * h) + wrap;
                let mut sf = Surf::new(p, color, mat);
                sf.uv = [kind as u8 as f32, 0.0];
                g.vertex(sf, normal);
            }
        }
        let s = start as u32;
        let cw = cols as u32 + 1;
        for i in 0..cols as u32 {
            let (a, b, cc, dd) = (s + i, s + i + 1, s + cw + i + 1, s + cw + i);
            let e = (g.pos.get(b as usize).copied().unwrap_or_default() - g.pos.get(a as usize).copied().unwrap_or_default()).cross(g.pos.get(dd as usize).copied().unwrap_or_default() - g.pos.get(a as usize).copied().unwrap_or_default());
            if e.dot(normal) >= 0.0 { g.quad(a, b, cc, dd) } else { g.quad(a, dd, cc, b) }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn panel(&mut self, part: usize, c: Vec3, w: f32, h: f32, normal: Vec3, color: [u8; 4], mat: [u8; 4]) {
        let Some(pb) = self.parts.get_mut(part) else { return };
        let right = if normal.y.abs() > 0.9 { Vec3::X } else { Vec3::Y.cross(normal).normalize_or(Vec3::X) };
        let up = normal.cross(right).normalize_or(Vec3::Y);
        let c = c - pb.pivot;
        let p = [c - right * (w * 0.5) - up * (h * 0.5), c + right * (w * 0.5) - up * (h * 0.5), c + right * (w * 0.5) + up * (h * 0.5), c - right * (w * 0.5) + up * (h * 0.5)];
        let e = (p[1] - p[0]).cross(p[3] - p[0]);
        if e.dot(normal) >= 0.0 { pb.opaque.flat_quad(p, color, mat) } else { pb.opaque.flat_quad([p[0], p[3], p[2], p[1]], color, mat) }
    }

    /// Rounded box between `lo` and `hi` (part-space corners), every face outward.
    fn block(g: &mut Geo, lo: Vec3, hi: Vec3, color: [u8; 4], mat: [u8; 4]) {
        let c = (lo + hi) * 0.5;
        let h = (hi - lo) * 0.5;
        let start = g.len();
        let istart = g.idx.len();
        for (n, u, v) in [(Vec3::X, Vec3::Z, Vec3::Y), (-Vec3::X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::Z), (-Vec3::Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (-Vec3::Z, Vec3::X, Vec3::Y)] {
            let o = c + n.mul_elem(h);
            let du = u.mul_elem(h);
            let dv = v.mul_elem(h);
            let p = [o - du - dv, o + du - dv, o + du + dv, o - du + dv];
            let e = (p[1] - p[0]).cross(p[3] - p[0]);
            if e.dot(n) >= 0.0 { g.flat_quad(p, color, mat) } else { g.flat_quad([p[0], p[3], p[2], p[1]], color, mat) }
        }
        let _ = (start, istart);
    }

    fn details(&mut self) {
        let d = self.d;
        let lod = self.lod;
        let zf = self.z(0.0);
        let zr = self.z(if let Kind::Truck(_) = d.kind { 1.0 } else { 1.0 });
        let hw = d.width * 0.5;
        let lamp_y = if d.kind == Kind::Bus { 0.75 } else { d.belt - 0.13 };
        let front_top = self.top(0.0);
        let ly = lamp_y.min(front_top - 0.08);
        let (lw, lh) = d.lamp;
        let fz = zf - 0.012;
        for s in [-1.0f32, 1.0] {
            let x = s * (hw * 0.86 - lw * 0.5 - 0.02);
            if lod == Lod::L2 {
                let ty = (d.belt - 0.06).min(self.top(1.0) - 0.06);
                self.lamp(0, vec3(x, ly, fz), lw, lh, vec3(0.0, 0.0, -1.0), rgb(235, 240, 245), LightKind::Head);
                self.lamp(0, vec3(s * (hw * 0.82 - 0.12), ty, zr + 0.012), lw * 0.8, lh * 1.2, Vec3::Z, rgb(200, 20, 24), LightKind::Tail);
                continue;
            }
            self.lamp(0, vec3(x, ly, fz), lw, lh, vec3(s * 0.25, 0.0, -1.0).normalize_or(Vec3::Z), rgb(235, 240, 245), LightKind::Head);
            self.lamp(0, vec3(s * (hw * 0.86 + 0.01), ly - lh * 0.4, fz + 0.06), 0.06, 0.04, vec3(s, 0.0, -0.6).normalize_or(Vec3::Z), rgb(250, 160, 30), if s < 0.0 { LightKind::IndicatorLeft } else { LightKind::IndicatorRight });
            let ty = if matches!(d.kind, Kind::Truck(_)) { 0.75 } else if d.kind == Kind::Bus { 1.0 } else { (d.belt - 0.06).min(self.top(1.0) - 0.06) };
            let tz = if let Kind::Truck(_) = d.kind { zr + 0.02 } else { zr + 0.012 };
            self.lamp(0, vec3(s * (hw * 0.82 - 0.12), ty, tz), lw * 0.8, lh * 1.2, vec3(s * 0.2, 0.0, 1.0).normalize_or(Vec3::Z), rgb(200, 20, 24), LightKind::Tail);
            self.lamp(0, vec3(s * (hw * 0.82 - 0.12 - lw * 0.55), ty - lh * 0.3, tz), 0.06, 0.05, Vec3::Z, rgb(240, 240, 240), LightKind::Reverse);
            self.lamp(0, vec3(s * (hw * 0.82 - 0.12 + lw * 0.45), ty, tz), 0.04, lh, vec3(s * 0.3, 0.0, 1.0).normalize_or(Vec3::Z), rgb(250, 150, 20), if s < 0.0 { LightKind::IndicatorLeft } else { LightKind::IndicatorRight });
        }
        let grille_w = (hw * 1.72 - lw * 2.0 - 0.08).max(0.25);
        let grille_c = if d.trim == rgb(180, 182, 186) { rgb(150, 150, 152) } else { rgb(20, 20, 22) };
        self.panel(0, vec3(0.0, ly - 0.01, zf - 0.008), grille_w, lh * 1.1, vec3(0.0, 0.0, -1.0), grille_c, material(0.5, 0.6, 0.0, Material::Metal));
        self.panel(0, vec3(0.0, ly - 0.01, zf - 0.012), 0.08, 0.04, vec3(0.0, 0.0, -1.0), rgb(200, 202, 206), material(0.2, 1.0, 0.0, Material::Metal));
        let bump_y = d.clearance + 0.17;
        self.bumper(4, zf, bump_y, true);
        self.bumper(5, zr, bump_y, false);
        if lod != Lod::L2 {
            self.plate(4, vec3(0.0, bump_y + 0.02, zf - 0.075), vec3(0.0, 0.0, -1.0));
            let py = if matches!(d.kind, Kind::Truck(_) | Kind::Bus) { 0.55 } else { (d.belt - 0.2).max(bump_y + 0.18) };
            self.plate(if d.kind == Kind::Car { 3 } else { 0 }, vec3(0.0, py, zr + 0.016), Vec3::Z);
        }
        if lod != Lod::L2 && d.kind != Kind::Bus {
            let mz = self.z(d.u_cowl + 0.05);
            let mut k = 0usize;
            let mut door_of = [None, None];
            for dr in d.doors {
                for left in [true, false] {
                    if (dr.2 < 0 && !left) || (dr.2 > 0 && left) {
                        continue;
                    }
                    if dr.0 <= d.u_cowl + 0.06 {
                        let slot = usize::from(!left);
                        if door_of.get(slot).copied().flatten().is_none()
                            && let Some(s) = door_of.get_mut(slot)
                        {
                            *s = Some(7 + k);
                        }
                    }
                    k += 1;
                }
            }
            for (slot, s) in [(0usize, -1.0f32), (1, 1.0)] {
                let part = door_of.get(slot).copied().flatten().unwrap_or(0);
                let mirror_col = self.livery(0.3, d.belt, s);
                let mirror_mat = paint_mat(&self.paint);
                let Some(pb) = self.parts.get_mut(part) else { continue };
                let base = vec3(s * (hw + 0.02), d.belt + 0.06, mz) - pb.pivot;
                let lo = base + vec3(s.min(0.0) * 0.17, -0.05, -0.04);
                let hi = base + vec3(s.max(0.0) * 0.17, 0.06, 0.05);
                Ctx::block(&mut pb.opaque, vec3(lo.x.min(hi.x), lo.y, lo.z), vec3(lo.x.max(hi.x), hi.y, hi.z), mirror_col, mirror_mat);
                let face = vec3(base.x + s * 0.11, base.y + 0.005, base.z + 0.052) + pb.pivot;
                self.panel(part, face, 0.1, 0.07, Vec3::Z, rgb(150, 170, 185), material(0.05, 1.0, 0.0, Material::Metal));
            }
        }
        match self.paint.livery {
            Livery::Police | Livery::Jandarma => {
                let rz = self.z(d.u_roof0 + 0.12);
                let ry = self.top(d.u_roof0 + 0.12);
                if let Some(pb) = self.parts.get_mut(0) {
                    Ctx::block(&mut pb.opaque, vec3(-0.6, ry, rz - 0.12), vec3(0.6, ry + 0.05, rz + 0.12), rgb(30, 30, 32), material(0.5, 0.2, 0.0, Material::Metal));
                }
                for s in [-1.0f32, 1.0] {
                    let col = if s < 0.0 { rgb(40, 80, 240) } else { rgb(240, 40, 40) };
                    let kind = if s < 0.0 { LightKind::BeaconBlue } else { LightKind::BeaconRed };
                    for n in [vec3(0.0, 0.0, -1.0), Vec3::Z, vec3(s, 0.0, 0.0)] {
                        let c = vec3(s * 0.33, ry + 0.09, rz) + vec3(n.x * 0.27, 0.0, n.z * 0.1);
                        self.lamp(0, c, if n.x.abs() > 0.5 { 0.2 } else { 0.5 }, 0.08, n, col, kind);
                    }
                }
            }
            Livery::Taxi => {
                let rz = self.z(d.u_roof0 + 0.1);
                let ry = self.top(d.u_roof0 + 0.1);
                if let Some(pb) = self.parts.get_mut(0) {
                    Ctx::block(&mut pb.opaque, vec3(-0.3, ry, rz - 0.09), vec3(0.3, ry + 0.03, rz + 0.09), rgb(20, 20, 20), material(0.5, 0.0, 0.0, Material::Generic));
                }
                for n in [vec3(0.0, 0.0, -1.0), Vec3::Z] {
                    self.lamp(0, vec3(0.0, ry + 0.09, rz + n.z * 0.075), 0.5, 0.11, n, rgb(250, 220, 90), LightKind::Sign);
                }
            }
            Livery::Municipal | Livery::Dolmus => {
                let u = d.u_roof0 * 0.85;
                let y = self.top(u) - 0.14;
                self.lamp(0, vec3(0.0, y, self.z(u) - 0.03), d.width * 0.6, 0.16, vec3(0.0, 0.0, -1.0), rgb(250, 170, 40), LightKind::Sign);
            }
            Livery::Plain => {}
        }
        if let Kind::Truck(cab) = d.kind {
            let z0 = self.z(cab) + 0.08;
            let z1 = zr;
            let y0 = d.clearance + 0.55;
            let col = mix(self.paint.body, rgb(230, 230, 226), 0.7);
            let zc = self.z(cab);
            if let Some(pb) = self.parts.get_mut(0) {
                Ctx::block(&mut pb.opaque, vec3(-hw, y0, z0), vec3(hw, d.height, z1), col, material(0.6, 0.3, 0.0, Material::Metal));
                Ctx::block(&mut pb.opaque, vec3(-0.45, d.clearance + 0.2, zc - 0.05), vec3(0.45, y0, z1 - 0.1), rgb(30, 30, 30), material(0.7, 0.5, 0.0, Material::Metal));
            }
        }
    }

    fn bumper(&mut self, part: usize, z_end: f32, y: f32, front: bool) {
        let d = self.d;
        let hw = d.width * 0.5;
        let s = if front { 1.0 } else { -1.0 };
        let depth = if d.box_e > 4.0 { 0.06 } else { 0.1 };
        let full = [vec2(-hw * 0.99, z_end + s * 0.32), vec2(-hw * 0.95, z_end + s * 0.08), vec2(-hw * 0.8, z_end - s * 0.01), vec2(0.0, z_end - s * 0.03), vec2(hw * 0.8, z_end - s * 0.01), vec2(hw * 0.95, z_end + s * 0.08), vec2(hw * 0.99, z_end + s * 0.32)];
        let path: Vec<Vec2> = if self.lod == Lod::L2 { vec![full[1], full[3], full[5]] } else { full.to_vec() };
        let painted = d.trim == rgb(0, 0, 0);
        let col = if painted { self.livery(if front { 0.0 } else { 1.0 }, y, 0.0) } else { d.trim };
        let mat = if painted { paint_mat(&self.paint) } else if d.trim == rgb(180, 182, 186) { material(0.2, 1.0, 0.0, Material::Metal) } else { material(0.6, 0.0, 0.0, Material::Rubber) };
        let hh = if d.kind == Kind::Bus { 0.3 } else { 0.11 };
        let Some(pb) = self.parts.get_mut(part) else { return };
        let g = &mut pb.opaque;
        let vstart = g.len();
        let istart = g.idx.len();
        let ring = [(-depth * 0.5, -hh), (depth * 0.5, -hh * 0.8), (depth * 0.6, hh * 0.6), (-depth * 0.3, hh)];
        let piv = pb.pivot;
        g.grid(ring.len(), path.len(), true, false, |i, j| {
            let p = path.get(j).copied().unwrap_or(Vec2::ZERO);
            let a = path.get(j.saturating_sub(1)).copied().unwrap_or(p);
            let b = path.get((j + 1).min(path.len() - 1)).copied().unwrap_or(p);
            let t = (b - a).normalize_or_zero();
            let n2 = vec2(t.y, -t.x) * -s;
            let (o, h) = ring.get(i).copied().unwrap_or((0.0, 0.0));
            let pos = vec3(p.x + n2.x * o, y + h, p.y + n2.y * o);
            Surf::new(pos - piv, col, mat)
        });
        let centers: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(Vec3::ZERO, |q| vec3(q.x * 0.8, y - piv.y, z_end + s * 0.4 - piv.z))).collect();
        g.orient_outward(vstart, istart, &centers);
    }

    fn plate(&mut self, part: usize, c: Vec3, n: Vec3) {
        let text = plate_text(self.paint);
        let lod = self.lod;
        let Some(pb) = self.parts.get_mut(part) else { return };
        let g = &mut pb.opaque;
        let c = c - pb.pivot;
        let right = Vec3::Y.cross(n).normalize_or(Vec3::X);
        let up = Vec3::Y;
        let (w, h) = (0.52, 0.11);
        let quad = |g: &mut Geo, x0: f32, y0: f32, x1: f32, y1: f32, off: f32, col: [u8; 4]| {
            let o = c + n * off;
            let p = [o + right * x0 + up * y0, o + right * x1 + up * y0, o + right * x1 + up * y1, o + right * x0 + up * y1];
            let e = (p[1] - p[0]).cross(p[3] - p[0]);
            let m = material(0.4, 0.0, 0.0, Material::Generic);
            if e.dot(n) >= 0.0 { g.flat_quad(p, col, m) } else { g.flat_quad([p[0], p[3], p[2], p[1]], col, m) }
        };
        let sign = if n.z < 0.0 { 1.0 } else { -1.0 };
        let xs = |x: f32| x * sign;
        quad(g, xs(-w * 0.5), -h * 0.5, xs(w * 0.5), h * 0.5, 0.0, rgb(236, 236, 230));
        quad(g, xs(-w * 0.5), -h * 0.5, xs(-w * 0.5 + 0.045), h * 0.5, 0.002, rgb(30, 60, 160));
        if lod != Lod::L0 {
            quad(g, xs(-w * 0.5 + 0.06), -h * 0.25, xs(w * 0.5 - 0.02), h * 0.25, 0.002, rgb(60, 60, 62));
            return;
        }
        let px = 0.0105;
        let mut x = -w * 0.5 + 0.065;
        for ch in text.chars() {
            if ch == ' ' {
                x += px * 2.0;
                continue;
            }
            let rows = glyph(ch);
            for (r, bits) in rows.iter().enumerate() {
                let mut col = 0;
                while col < 3 {
                    if bits & (4 >> col) != 0 {
                        let start = col;
                        while col < 3 && bits & (4 >> col) != 0 {
                            col += 1;
                        }
                        let y1 = h * 0.33 - r as f32 * px * 1.35;
                        quad(g, xs(x + start as f32 * px), y1 - px * 1.35, xs(x + col as f32 * px), y1, 0.003, rgb(18, 18, 20));
                    } else {
                        col += 1;
                    }
                }
            }
            x += px * 4.0;
        }
    }

    fn interior(&mut self) {
        let d = self.d;
        let lod = self.lod;
        if lod == Lod::L2 || d.kind == Kind::Scooter {
            return;
        }
        let sp = spec_seats(d);
        let floor = d.clearance + 0.14;
        let ic = d.interior;
        let fabric = material(0.9, 0.0, 0.0, Material::Fabric);
        let plastic = material(0.7, 0.0, 0.0, Material::Generic);
        let hw = d.width * 0.5 - 0.1;
        let z0 = self.z(d.u_cowl) - 0.1;
        let z1 = if let Kind::Truck(c) = d.kind { self.z(c) - 0.05 } else if let Kind::Pickup(b) = d.kind { self.z(b) - 0.05 } else { self.z(d.u_deck.min(0.97)) };
        let dash_y = d.belt - 0.02;
        let dash_z = self.z(d.u_cowl) + 0.12;
        let rz0 = self.z(d.u_roof0) + 0.05;
        let rz1 = self.z(d.u_roof1) - 0.05;
        let mz = self.z(d.u_roof0);
        let Some(pb) = self.parts.get_mut(1) else { return };
        let g = &mut pb.opaque;
        Ctx::block(g, vec3(-hw, floor - 0.02, z0), vec3(hw, floor, z1), shade(ic, 0.6), plastic);
        Ctx::block(g, vec3(-hw, dash_y - 0.22, dash_z - 0.25), vec3(hw, dash_y, dash_z), shade(ic, 0.8), plastic);
        Ctx::block(g, vec3(-hw, floor, dash_z - 0.32), vec3(hw, dash_y - 0.22, dash_z - 0.26), shade(ic, 0.5), plastic);
        Ctx::block(g, vec3(-0.1, floor, dash_z - 0.25), vec3(0.1, floor + 0.22, z0 + 1.0), shade(ic, 0.7), plastic);
        Ctx::block(g, vec3(-hw - 0.02, floor, z0), vec3(-hw, d.belt - 0.05, z1), shade(ic, 0.9), plastic);
        Ctx::block(g, vec3(hw, floor, z0), vec3(hw + 0.02, d.belt - 0.05, z1), shade(ic, 0.9), plastic);
        let roof_y = d.height - 0.08;
        if rz1 > rz0 {
            let n = g.len();
            let ii = g.idx.len();
            g.flat_quad([vec3(-hw, roof_y, rz0), vec3(-hw, roof_y, rz1), vec3(hw, roof_y, rz1), vec3(hw, roof_y, rz0)], shade(ic, 1.25), fabric);
            let _ = (n, ii);
        }
        let mut dials = Vec::new();
        for (k, seat) in sp.iter().enumerate() {
            let (sx, sy, sz) = (seat.x, seat.y, seat.z);
            let wseat = if d.kind == Kind::Bus { 0.22 } else { 0.25 };
            Ctx::block(g, vec3(sx - wseat, floor, sz - 0.25), vec3(sx + wseat, sy - 0.02, sz + 0.25), shade(ic, 0.85), fabric);
            Ctx::block(g, vec3(sx - wseat, sy - 0.02, sz + 0.12), vec3(sx + wseat, sy + 0.08, sz + 0.28), ic, fabric);
            Ctx::block(g, vec3(sx - wseat * 0.95, sy + 0.08, sz + 0.18), vec3(sx + wseat * 0.95, sy + 0.6, sz + 0.3), ic, fabric);
            if lod == Lod::L0 && d.kind != Kind::Bus {
                Ctx::block(g, vec3(sx - 0.12, sy + 0.62, sz + 0.2), vec3(sx + 0.12, sy + 0.8, sz + 0.29), shade(ic, 0.95), fabric);
            }
            if k == 0 {
                for (j, rpm) in [(0, false), (1, true)] {
                    let c = vec3(sx - 0.07 + j as f32 * 0.14, dash_y - 0.06, dash_z - 0.252);
                    dials.push(Dial { center: c, radius: 0.05, normal: vec3(0.0, 0.25, -1.0).normalize_or(Vec3::Z), rpm });
                }
            }
        }
        for dl in &dials {
            let n = dl.normal;
            let right = Vec3::X;
            let up = n.cross(right).normalize_or(Vec3::Y);
            let segs = if lod == Lod::L0 { 12 } else { 6 };
            let ci = g.vertex(Surf::new(dl.center, rgb(20, 22, 24), material(0.3, 0.0, 0.15, Material::Screen)), n);
            let start = g.len() as u32;
            for s in 0..segs {
                let a = s as f32 / segs as f32 * TAU;
                let tick = if s % 2 == 0 { rgb(210, 210, 200) } else { rgb(40, 42, 44) };
                g.vertex(Surf::new(dl.center + (right * a.cos() + up * a.sin()) * dl.radius, tick, material(0.3, 0.0, 0.3, Material::Screen)), n);
            }
            for s in 0..segs as u32 {
                let a = start + s;
                let b = start + (s + 1) % segs as u32;
                let e = (g.pos.get(a as usize).copied().unwrap_or_default() - dl.center).cross(g.pos.get(b as usize).copied().unwrap_or_default() - dl.center);
                if e.dot(n) >= 0.0 { g.tri(ci, a, b) } else { g.tri(ci, b, a) }
            }
        }
        Ctx::block(g, vec3(-0.08, d.height - 0.16, mz - 0.02), vec3(0.08, d.height - 0.1, mz + 0.01), rgb(30, 30, 32), plastic);
        let driver = sp.first().copied().unwrap_or(vec3(-0.36, 0.5, 0.0));
        let hub = vec3(driver.x, dash_y - 0.02, dash_z - 0.38);
        if let Some(sw) = self.parts.get_mut(6) {
            sw.pivot = hub;
            sw.axis = vec3(0.0, 0.42, 0.9).normalize_or(Vec3::Z);
            steering_wheel(&mut sw.opaque, sw.axis, lod);
        }
        self.dials = dials;
    }

    fn wheels(&self, drive: super::vehicle_spec::Drive) -> (StaticMesh, Vec<WheelMount>) {
        let d = self.d;
        let r = d.wheel_r;
        let w = d.tyre_w;
        let mut g = Geo::new();
        let segs = self.lod.pick(14, 10, 6);
        let tyre: &[(f32, f32)] = match self.lod {
            Lod::L0 => &[(0.62, -0.5), (0.86, -0.52), (1.0, -0.38), (1.0, 0.38), (0.86, 0.52), (0.62, 0.5)],
            Lod::L1 => &[(0.62, -0.5), (0.92, -0.5), (1.0, -0.3), (1.0, 0.3), (0.62, 0.5)],
            Lod::L2 => &[(0.62, -0.5), (1.0, -0.4), (1.0, 0.4), (0.62, 0.5)],
        };
        let rubber = material(0.85, 0.0, 0.0, Material::Rubber);
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(segs, tyre.len(), true, true, |i, j| {
            let a = i as f32 / segs as f32 * TAU;
            let (rr, x) = tyre.get(j).copied().unwrap_or((1.0, 0.0));
            let tread = if self.lod == Lod::L0 && rr > 0.99 && i % 2 == 0 { 0.92 } else { 1.0 };
            Surf::new(vec3(x * w, a.sin() * rr * r, a.cos() * rr * r), shade(rgb(30, 30, 32), tread), rubber)
        });
        let centers = vec![Vec3::ZERO; g.len() - vstart];
        g.orient_outward(vstart, istart, &centers);
        let (spokes, metal, col) = match d.rim {
            Rim::Alloy5 => (5, material(0.25, 1.0, 0.0, Material::Metal), rgb(190, 192, 196)),
            Rim::Alloy10 => (10, material(0.25, 1.0, 0.0, Material::Metal), rgb(160, 162, 168)),
            Rim::Steel => (0, material(0.4, 0.8, 0.0, Material::Metal), rgb(70, 72, 76)),
            Rim::Truck => (0, material(0.5, 0.6, 0.0, Material::Metal), rgb(200, 200, 196)),
        };
        let rim_segs = if spokes > 0 && self.lod == Lod::L0 { (spokes * 4).max(segs) } else { segs };
        let rings: &[(f32, f32)] = if self.lod == Lod::L0 { &[(0.0, -0.36), (0.3, -0.33), (0.55, -0.3), (0.62, -0.46)] } else { &[(0.0, -0.36), (0.62, -0.46)] };
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(rim_segs, rings.len(), true, false, |i, j| {
            let a = i as f32 / rim_segs as f32 * TAU;
            let (rr, x) = rings.get(j).copied().unwrap_or((0.0, 0.0));
            let spoke = spokes == 0 || ((a / TAU * spokes as f32).fract() - 0.5).abs() > 0.22;
            let hole = j == 2 || j == 3;
            let (xx, c) = if hole && !spoke { (x + 0.25, rgb(26, 26, 28)) } else { (x, col) };
            let c = if spokes == 0 && j == 2 && i % 3 == 0 { rgb(20, 20, 22) } else { c };
            Surf::new(vec3(xx * w, a.sin() * rr * r, a.cos() * rr * r), c, metal)
        });
        let centers = vec![vec3(0.5 * w, 0.0, 0.0); g.len() - vstart];
        g.orient_outward(vstart, istart, &centers);
        let wheel = g.to_static();
        let mut mounts = Vec::new();
        let y = r;
        for (z, steer, rear) in [(-d.wheelbase * 0.5, true, false), (d.wheelbase * 0.5, false, true)] {
            let tr = if rear { d.track - if matches!(d.kind, Kind::Bus | Kind::Truck(_)) { 0.15 } else { 0.01 } } else { d.track };
            for left in [true, false] {
                let x = if left { -tr * 0.5 } else { tr * 0.5 };
                let driven = match drive {
                    super::vehicle_spec::Drive::Front => !rear,
                    super::vehicle_spec::Drive::Rear => rear,
                    super::vehicle_spec::Drive::All => true,
                };
                mounts.push(WheelMount { pos: vec3(x, y, z), radius: r, width: w, steer, driven, left });
            }
        }
        (wheel, mounts)
    }
}

fn steering_wheel(g: &mut Geo, axis: Vec3, lod: Lod) {
    let right = Vec3::X;
    let up = axis.cross(right).normalize_or(Vec3::Y);
    let segs = lod.pick(16, 10, 6);
    let r = 0.19;
    let t = 0.016;
    let mat = material(0.5, 0.0, 0.0, Material::Leather);
    let col = rgb(28, 28, 30);
    let vstart = g.len();
    let istart = g.idx.len();
    g.grid(segs, 5, true, false, |i, j| {
        let a = i as f32 / segs as f32 * TAU;
        let b = j as f32 / 4.0 * TAU;
        let c = (right * a.cos() + up * a.sin()) * r;
        let n = c.normalize_or(right);
        Surf::new(c + (n * b.cos() + axis * b.sin()) * t, col, mat)
    });
    let ring_c: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(Vec3::ZERO, |p| p.normalize_or(right) * r)).collect();
    g.orient_outward(vstart, istart, &ring_c);
    let tris_end = g.idx.len();
    let _ = tris_end;
    for a in [0.0f32, PI, PI * 1.5] {
        let dir = right * a.cos() + up * a.sin();
        let side = axis.cross(dir).normalize_or(up);
        let p0 = dir * 0.04 - side * 0.02;
        let p1 = dir * r - side * 0.02;
        let p2 = dir * r + side * 0.02;
        let p3 = dir * 0.04 + side * 0.02;
        g.flat_quad([p0, p1, p2, p3], col, mat);
        g.flat_quad([p0, p3, p2, p1], col, mat);
    }
    Ctx::block(g, vec3(-0.05, -0.05, -0.03), vec3(0.05, 0.05, 0.02), rgb(36, 36, 38), mat);
}

fn spec_seats(d: &BodyDef) -> Vec<Vec3> {
    let z_front = -d.wheelbase * 0.5 - d.front_oh;
    let floor = d.clearance + 0.14;
    let hw = d.width * 0.5;
    let u = match d.kind {
        Kind::Truck(_) => 0.12,
        Kind::Bus => 0.06,
        _ => d.u_roof0 + 0.08,
    };
    let x = if matches!(d.kind, Kind::Bus) { -0.6 } else { -(hw * 0.4).min(0.42) };
    let y = if d.kind == Kind::Bus { 0.95 } else { floor + 0.28 };
    let z = z_front + u * d.length + 0.25;
    let mut v = vec![vec3(x, y, z)];
    if d.kind != Kind::Bus {
        v.push(vec3(-x, y, z));
        if matches!(d.kind, Kind::Car | Kind::Pickup(_)) && d.doors.len() > 1 {
            let rz = z + 0.19 * d.length.min(5.0) + 0.05;
            v.push(vec3(x, y, rz));
            v.push(vec3(-x, y, rz));
        }
    }
    v
}

fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 3, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 2, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [7, 4, 4, 4, 7],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [7, 4, 5, 5, 7],
        'H' => [5, 5, 7, 5, 5],
        'J' => [1, 1, 1, 5, 7],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'P' => [7, 5, 7, 4, 4],
        'R' => [6, 5, 6, 5, 5],
        'S' => [7, 4, 7, 1, 7],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        _ => [0, 0, 0, 0, 0],
    }
}

/// Plate text in the setting's format: two-digit region (82-86), letters, digits. Police plates
/// carry an `A`, taxis a `T`, jandarma vehicles a `J` series.
pub fn plate_text(p: Paint) -> String {
    let mut r = Rng::new(u64::from(p.plate) ^ 0x91A7E);
    let region = 82 + r.range_i(0, 5);
    const L: &[u8] = b"ABCDEFGHJKLMNPRSTUVYZ";
    let mut letter = || char::from(L.get(r.index(L.len())).copied().unwrap_or(b'A'));
    match p.livery {
        Livery::Police => format!("{region} A {:04}", r.range_i(100, 9999)),
        Livery::Jandarma => format!("J {:05}", r.range_i(10000, 99999)),
        Livery::Taxi => format!("{region} T {:04}", r.range_i(1000, 9999)),
        _ => {
            let a = letter();
            let b = letter();
            format!("{region} {a}{b} {:03}", r.range_i(100, 999))
        }
    }
}

fn zones_for(part_pivot: Vec3, g: &StaticMesh, d: &BodyDef, z_front: f32) -> (Vec<[u8; 5]>, Vec<Vec3>) {
    let hw = d.width * 0.5;
    let zr = z_front + d.length;
    let mut zones = Vec::with_capacity(g.vertices.len());
    let mut rest = Vec::with_capacity(g.vertices.len());
    for v in &g.vertices {
        let p = part_pivot + vec3(v.pos[0], v.pos[1], v.pos[2]);
        let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
        let front = 1.0 - smoothstep(z_front, z_front + d.length * 0.3, p.z);
        let rear = smoothstep(zr - d.length * 0.3, zr, p.z);
        let left = smoothstep(-hw * 0.3, -hw, p.x);
        let right = smoothstep(hw * 0.3, hw, p.x);
        let roof = smoothstep(d.belt, d.height, p.y);
        zones.push([q(front), q(rear), q(left), q(right), q(roof)]);
        rest.push(vec3(v.pos[0], v.pos[1], v.pos[2]));
    }
    (zones, rest)
}

pub fn build_vehicle(model: VehicleModel, paint: Paint, lod: Lod) -> VehicleMesh {
    let d = body_def(model);
    if d.kind == Kind::Scooter {
        return build_scooter(&d, model, paint, lod);
    }
    let sp = spec(model);
    let z_front = -d.wheelbase * 0.5 - d.front_oh;
    let mut parts = vec![
        PB::new(PartKind::Body, Vec3::ZERO, Vec3::Y, 0.0, false),
        PB::new(PartKind::Interior, Vec3::ZERO, Vec3::Y, 0.0, false),
        PB::new(PartKind::Bonnet, vec3(0.0, d.belt, z_front + d.u_cowl * d.length), Vec3::X, 1.1, true),
        PB::new(PartKind::Trunk, vec3(0.0, d.belt + 0.05, z_front + d.u_deck * d.length), -Vec3::X, 1.3, true),
        PB::new(PartKind::BumperFront, vec3(0.0, d.clearance + 0.17, z_front + 0.1), Vec3::Y, 0.0, true),
        PB::new(PartKind::BumperRear, vec3(0.0, d.clearance + 0.17, z_front + d.length - 0.1), Vec3::Y, 0.0, true),
        PB::new(PartKind::SteeringWheel, Vec3::ZERO, Vec3::Z, TAU * 1.5, false),
    ];
    for (k, door) in sp.doors.iter().enumerate() {
        parts.push(PB::new(PartKind::Door(k as u8), door.hinge, door.axis, door.open_angle, true));
    }
    let mut cx = Ctx { d: &d, paint, lod, z_front, parts, dials: Vec::new() };
    cx.body();
    cx.details();
    cx.interior();
    let (wheel, wheels) = cx.wheels(sp.drive);
    let dials = std::mem::take(&mut cx.dials);
    finish(model, cx.parts, wheel, wheels, dials, paint, &d, z_front)
}

#[allow(clippy::too_many_arguments)]
fn finish(model: VehicleModel, parts: Vec<PB>, wheel: StaticMesh, wheels: Vec<WheelMount>, dials: Vec<Dial>, paint: Paint, d: &BodyDef, z_front: f32) -> VehicleMesh {
    let mut out = Vec::new();
    let mut bounds = Aabb::EMPTY;
    for pb in parts {
        let o = pb.opaque.to_static();
        let gl = pb.glass.to_static();
        if o.is_empty() && gl.is_empty() && pb.kind != PartKind::Body {
            continue;
        }
        if o.bounds.is_valid() {
            bounds = bounds.union(&Aabb::new(o.bounds.min + pb.pivot, o.bounds.max + pb.pivot));
        }
        let (zones, rest) = zones_for(pb.pivot, &o, d, z_front);
        out.push(Part { kind: pb.kind, pivot: pb.pivot, axis: pb.axis, max_angle: pb.max_angle, opaque: o, glass: gl, detachable: pb.detachable, zones, rest, glass_broken: false });
    }
    for w in &wheels {
        let e = vec3(w.width * 0.5, w.radius, w.radius);
        bounds = bounds.union(&Aabb::new(w.pos - e, w.pos + e));
    }
    VehicleMesh { model, parts: out, wheel, wheels, dials, plate_text: plate_text(paint), bounds }
}

fn build_scooter(d: &BodyDef, model: VehicleModel, paint: Paint, lod: Lod) -> VehicleMesh {
    let mut body = Geo::new();
    let pm = paint_mat(&paint);
    let dark = material(0.7, 0.0, 0.0, Material::Rubber);
    let n = lod.pick(10, 7, 5);
    let wb = d.wheelbase;
    let r = d.wheel_r;
    let sect = |g: &mut Geo, pts: &[(f32, f32, f32, f32)], col: [u8; 4], mat: [u8; 4]| {
        let vstart = g.len();
        let istart = g.idx.len();
        g.grid(n, pts.len(), true, false, |i, j| {
            let (z, y, w, h) = pts.get(j).copied().unwrap_or((0.0, 0.5, 0.1, 0.1));
            let a = i as f32 / n as f32 * TAU;
            Surf::new(vec3(a.cos() * w, y + a.sin() * h, z), col, mat)
        });
        let centers: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(Vec3::ZERO, |p| vec3(0.0, p.y, p.z))).collect();
        let cs: Vec<Vec3> = centers
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let j = k / n;
                let (z, y, _, _) = pts.get(j).copied().unwrap_or((c.z, c.y, 0.0, 0.0));
                vec3(0.0, y, z)
            })
            .collect();
        g.orient_outward(vstart, istart, &cs);
    };
    let fz = -wb * 0.5;
    let rz = wb * 0.5;
    sect(&mut body, &[(rz + 0.25, 0.62, 0.02, 0.02), (rz + 0.2, 0.66, 0.12, 0.1), (rz - 0.1, 0.62, 0.17, 0.16), (rz - 0.45, 0.55, 0.15, 0.13), (-0.05, 0.36, 0.14, 0.1), (fz + 0.35, 0.34, 0.15, 0.1), (fz + 0.25, 0.55, 0.16, 0.2), (fz + 0.2, 0.85, 0.15, 0.17), (fz + 0.16, 1.0, 0.1, 0.06), (fz + 0.15, 1.02, 0.02, 0.02)], paint.body, pm);
    sect(&mut body, &[(rz + 0.12, 0.84, 0.02, 0.02), (rz + 0.05, 0.86, 0.12, 0.05), (rz - 0.4, 0.83, 0.13, 0.05), (rz - 0.55, 0.82, 0.02, 0.02)], rgb(26, 24, 22), material(0.5, 0.0, 0.0, Material::Leather));
    sect(&mut body, &[(fz + 0.12, 1.02, 0.02, 0.02), (fz + 0.12, 1.03, 0.34, 0.025), (fz + 0.12, 1.04, 0.36, 0.02), (fz + 0.12, 1.05, 0.02, 0.02)], rgb(30, 30, 32), dark);
    sect(&mut body, &[(fz, r, 0.02, 0.02), (fz + 0.04, r + 0.2, 0.03, 0.03), (fz + 0.1, 0.75, 0.035, 0.035), (fz + 0.12, 1.02, 0.03, 0.03)], rgb(60, 60, 64), material(0.4, 0.8, 0.0, Material::Metal));
    let mut cx = Ctx { d, paint, lod, z_front: fz - d.front_oh, dials: Vec::new(), parts: vec![PB::new(PartKind::Body, Vec3::ZERO, Vec3::Y, 0.0, false), PB::new(PartKind::SteeringWheel, vec3(0.0, 1.03, fz + 0.12), vec3(0.0, 1.0, 0.25).normalize_or(Vec3::Y), 0.8, false)] };
    if let Some(p) = cx.parts.get_mut(0) {
        p.opaque = body;
    }
    cx.lamp(0, vec3(0.0, 0.92, fz + 0.03), 0.12, 0.07, vec3(0.0, 0.0, -1.0), rgb(235, 240, 245), LightKind::Head);
    cx.lamp(0, vec3(0.0, 0.72, rz + 0.235), 0.12, 0.04, Vec3::Z, rgb(200, 20, 24), LightKind::Tail);
    if lod != Lod::L2 {
        cx.plate(0, vec3(0.0, 0.5, rz + 0.25), Vec3::Z);
    }
    if let Some(pb) = cx.parts.get_mut(0) {
        Ctx::block(&mut pb.opaque, vec3(-0.22, 0.86, rz - 0.15), vec3(0.22, 1.2, rz + 0.25), rgb(200, 40, 30), material(0.6, 0.0, 0.0, Material::Generic));
    }
    let (wheel, mut wheels) = cx.wheels(spec(model).drive);
    wheels.retain(|w| w.left);
    for w in wheels.iter_mut() {
        w.pos.x = 0.0;
        w.driven = !w.steer;
    }
    finish(model, cx.parts, wheel, wheels, Vec::new(), paint, d, fz - d.front_oh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vehicles_build_within_budget() {
        for m in VehicleModel::ALL {
            let paint = Paint::stock(m, 3);
            for lod in Lod::ALL {
                let v = build_vehicle(m, paint, lod);
                let t = v.triangle_count();
                let (lo, hi) = if m == VehicleModel::Scooter { lod.pick((600, 2000), (250, 1000), (100, 400)) } else { lod.pick((2500, 5000), (800, 2800), (150, 600)) };
                assert!(t >= lo && t <= hi, "{m:?} {lod:?}: {t}");
                for p in &v.parts {
                    assert!(p.opaque.vertices.iter().all(|x| x.pos.iter().all(|c| c.is_finite())));
                    assert!(p.opaque.indices.iter().all(|&i| usize::from(i) < p.opaque.vertices.len()));
                    assert_eq!(p.zones.len(), p.opaque.vertices.len());
                }
                let s = m.spec();
                assert!(v.bounds.max.y > s.height * 0.85 && v.bounds.max.y < s.height + 0.35, "{m:?} height {}", v.bounds.max.y);
                assert!((v.bounds.max.z - v.bounds.min.z) > s.length * 0.9, "{m:?} length");
            }
        }
    }

    #[test]
    fn impact_dents_and_is_bounded() {
        let mut v = build_vehicle(VehicleModel::Sedan, Paint::stock(VehicleModel::Sedan, 1), Lod::L1);
        let front = v.bounds.min.z;
        let mask = v.impact(vec3(0.0, 0.6, front), Vec3::Z, 0.5, 0.8);
        assert!(mask != 0);
        for p in &v.parts {
            for (x, r) in p.opaque.vertices.iter().zip(&p.rest) {
                assert!((vec3(x.pos[0], x.pos[1], x.pos[2]) - *r).length() <= 0.31);
            }
        }
    }

    #[test]
    fn plates_follow_format() {
        let t = plate_text(Paint::stock(VehicleModel::Police, 9));
        assert!(t.contains(" A "));
        assert!(plate_text(Paint::stock(VehicleModel::Hatchback, 4)).chars().all(|c| c == ' ' || c.is_ascii_digit() || c.is_ascii_uppercase()));
    }
}
