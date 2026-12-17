use super::Lod;
use super::mesh::{Model, Surf};
use crate::assets::MatKey;
use crate::core::math::{Quat, Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VehicleKind {
    Hatchback,
    Sedan,
    Wagon,
    Taxi,
    Police,
    Jandarma,
    Minibus,
    Pickup,
    Van,
    Bus,
    Truck,
    Sports,
    Suv,
    Tractor,
}

impl VehicleKind {
    pub const ALL: [VehicleKind; 14] = [
        VehicleKind::Hatchback,
        VehicleKind::Sedan,
        VehicleKind::Wagon,
        VehicleKind::Taxi,
        VehicleKind::Police,
        VehicleKind::Jandarma,
        VehicleKind::Minibus,
        VehicleKind::Pickup,
        VehicleKind::Van,
        VehicleKind::Bus,
        VehicleKind::Truck,
        VehicleKind::Sports,
        VehicleKind::Suv,
        VehicleKind::Tractor,
    ];
}

#[derive(Clone, Debug)]
pub struct VehicleSpec {
    pub kind: VehicleKind,
    pub name: &'static str,
    pub half_extents: Vec3,
    pub mass: f32,
    pub engine_power_kw: f32,
    pub max_rpm: f32,
    pub idle_rpm: f32,
    pub gear_ratios: Vec<f32>,
    pub final_drive: f32,
    pub wheel_radius: f32,
    pub wheel_width: f32,
    pub wheels: Vec<Vec3>,
    pub driven_front: bool,
    pub driven_rear: bool,
    pub steer_max: f32,
    pub suspension_rest: f32,
    pub suspension_stiffness: f32,
    pub suspension_damping: f32,
    pub grip: f32,
    pub center_of_mass: Vec3,
    pub seats: Vec<Vec3>,
    pub driver_door: Vec3,
    pub headlights: Vec<Vec3>,
    pub taillights: Vec<Vec3>,
    pub siren: bool,
    pub price: u32,
    pub engine_cylinders: u32,
}

pub struct VehicleModel {
    pub body: Model,
    pub wheel: Model,
    pub spec: VehicleSpec,
}

pub fn spec(kind: VehicleKind) -> VehicleSpec {
    let half = vec3(0.9, 0.72, 2.2);
    VehicleSpec {
        kind,
        name: "Vehicle",
        half_extents: half,
        mass: 1250.0,
        engine_power_kw: 80.0,
        max_rpm: 6200.0,
        idle_rpm: 850.0,
        gear_ratios: vec![3.4, 2.1, 1.4, 1.05, 0.85],
        final_drive: 3.9,
        wheel_radius: 0.31,
        wheel_width: 0.2,
        wheels: vec![vec3(-0.75, 0.31, 1.35), vec3(0.75, 0.31, 1.35), vec3(-0.75, 0.31, -1.3), vec3(0.75, 0.31, -1.3)],
        driven_front: true,
        driven_rear: false,
        steer_max: 0.6,
        suspension_rest: 0.25,
        suspension_stiffness: 32000.0,
        suspension_damping: 3200.0,
        grip: 1.0,
        center_of_mass: vec3(0.0, 0.45, 0.1),
        seats: vec![vec3(0.38, 0.5, 0.1), vec3(-0.38, 0.5, 0.1)],
        driver_door: vec3(1.1, 0.0, 0.2),
        headlights: vec![vec3(-0.6, 0.65, 2.15), vec3(0.6, 0.65, 2.15)],
        taillights: vec![vec3(-0.65, 0.8, -2.15), vec3(0.65, 0.8, -2.15)],
        siren: matches!(kind, VehicleKind::Police | VehicleKind::Jandarma),
        price: 18000,
        engine_cylinders: 4,
    }
}

pub fn build(kind: VehicleKind, lod: Lod) -> VehicleModel {
    let _ = lod;
    let s = spec(kind);
    let mut body = Model::default();
    body.part(MatKey::CarPaint).add_box(vec3(0.0, s.half_extents.y + 0.2, 0.0), s.half_extents * 0.95, Quat::IDENTITY, 1.0, &Surf::default());
    let mut wheel = Model::default();
    wheel.part(MatKey::CarRubber).add_cylinder(
        vec3(-s.wheel_width * 0.5, 0.0, 0.0),
        vec3(s.wheel_width, 0.0, 0.0),
        (s.wheel_radius, s.wheel_radius),
        16,
        true,
        &Surf::default(),
    );
    VehicleModel { body, wheel, spec: s }
}
