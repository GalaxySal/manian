use super::vehicle::{VehicleModel, body_def};
use crate::math::{Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    Front,
    Rear,
    All,
}

/// Parameters for the procedural engine synthesiser.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineSound {
    pub cylinders: u8,
    pub displacement: f32,
    pub idle_rpm: f32,
    pub diesel: bool,
    pub turbo: f32,
    /// Firing-interval unevenness, 0 = perfectly even.
    pub irregularity: f32,
    pub exhaust_hz: f32,
    pub intake: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HornSound {
    pub tones: [f32; 2],
    pub level: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// Hip point; place the character root at `hip - (0, SEATED_HIP_HEIGHT * scale, 0)`.
    pub hip: Vec3,
    pub eye: Vec3,
    pub driver: bool,
    pub door: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorSpec {
    pub hinge: Vec3,
    pub axis: Vec3,
    pub open_angle: f32,
    /// Where a character stands (root) facing -Z to start `EnterCar`.
    pub entry: Vec3,
    pub left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    Head,
    Tail,
    Brake,
    IndicatorLeft,
    IndicatorRight,
    Reverse,
    BeaconBlue,
    BeaconRed,
    Sign,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightSpec {
    pub kind: LightKind,
    pub pos: Vec3,
    pub dir: Vec3,
}

/// Physical, seating and sound data for one model. Vehicle space: origin on the ground under the
/// middle of the wheelbase, -Z forward, +X right, metres, SI units.
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleSpec {
    pub name: &'static str,
    pub mass: f32,
    pub length: f32,
    pub width: f32,
    pub height: f32,
    pub wheelbase: f32,
    pub track_front: f32,
    pub track_rear: f32,
    pub com_height: f32,
    pub wheel_radius: f32,
    /// (rpm, N·m) full-load torque curve.
    pub torque: &'static [(f32, f32)],
    pub idle_rpm: f32,
    pub redline: f32,
    pub gears: &'static [f32],
    pub reverse_gear: f32,
    pub final_drive: f32,
    pub drive: Drive,
    pub drag_area: f32,
    pub rolling_resistance: f32,
    pub brake_force: f32,
    pub spring: f32,
    pub damping: f32,
    pub travel: f32,
    pub tyre_grip: f32,
    pub steer_lock: f32,
    pub seats: Vec<Seat>,
    pub doors: Vec<DoorSpec>,
    pub lights: Vec<LightSpec>,
    pub exhaust: Vec3,
    pub engine: EngineSound,
    pub horn: HornSound,
    pub top_speed_kmh: f32,
}

impl VehicleSpec {
    pub fn torque_at(&self, rpm: f32) -> f32 {
        super::table(self.torque, rpm)
    }

    pub fn peak_torque(&self) -> f32 {
        self.torque.iter().fold(0.0, |m, t| m.max(t.1))
    }
}

struct Base {
    mass: f32,
    com: f32,
    torque: &'static [(f32, f32)],
    idle: f32,
    redline: f32,
    gears: &'static [f32],
    final_drive: f32,
    drive: Drive,
    cda: f32,
    brake: f32,
    spring: f32,
    damping: f32,
    travel: f32,
    grip: f32,
    lock: f32,
    engine: EngineSound,
    horn: [f32; 2],
    vmax: f32,
}

fn base(m: VehicleModel) -> Base {
    use VehicleModel as V;
    let eng = |cylinders, displacement, idle_rpm, diesel, turbo, irregularity, exhaust_hz, intake| EngineSound { cylinders, displacement, idle_rpm, diesel, turbo, irregularity, exhaust_hz, intake };
    match m {
        V::Hatchback => Base { mass: 1110.0, com: 0.52, torque: &[(800.0, 95.0), (1500.0, 150.0), (2000.0, 172.0), (3500.0, 172.0), (5000.0, 150.0), (6200.0, 125.0)], idle: 800.0, redline: 6200.0, gears: &[3.73, 2.05, 1.32, 0.97, 0.76], final_drive: 4.12, drive: Drive::Front, cda: 0.69, brake: 9000.0, spring: 24000.0, damping: 2400.0, travel: 0.16, grip: 1.0, lock: 36.0, engine: eng(3, 1.0, 800.0, false, 0.5, 0.12, 95.0, 0.4), horn: [420.0, 500.0], vmax: 187.0 },
        V::Sedan => Base { mass: 1250.0, com: 0.54, torque: &[(800.0, 88.0), (2500.0, 118.0), (4500.0, 127.0), (6000.0, 116.0), (6500.0, 104.0)], idle: 780.0, redline: 6500.0, gears: &[3.91, 2.16, 1.48, 1.12, 0.89], final_drive: 4.07, drive: Drive::Front, cda: 0.66, brake: 9500.0, spring: 26000.0, damping: 2500.0, travel: 0.17, grip: 0.95, lock: 35.0, engine: eng(4, 1.4, 780.0, false, 0.0, 0.0, 110.0, 0.5), horn: [400.0, 480.0], vmax: 180.0 },
        V::ClassicSedan => Base { mass: 980.0, com: 0.55, torque: &[(800.0, 82.0), (2500.0, 112.0), (3500.0, 120.0), (5000.0, 104.0), (5800.0, 92.0)], idle: 900.0, redline: 5800.0, gears: &[3.67, 2.10, 1.36, 1.0, 0.86], final_drive: 3.91, drive: Drive::Rear, cda: 0.82, brake: 6500.0, spring: 18000.0, damping: 1600.0, travel: 0.20, grip: 0.8, lock: 38.0, engine: eng(4, 1.6, 900.0, false, 0.0, 0.08, 88.0, 0.8), horn: [330.0, 330.0], vmax: 160.0 },
        V::Wagon => Base { mass: 1420.0, com: 0.56, torque: &[(800.0, 120.0), (1750.0, 250.0), (2750.0, 250.0), (4000.0, 190.0), (4800.0, 150.0)], idle: 820.0, redline: 4800.0, gears: &[3.6, 2.05, 1.35, 0.97, 0.76, 0.62], final_drive: 3.65, drive: Drive::Front, cda: 0.68, brake: 10500.0, spring: 27000.0, damping: 2700.0, travel: 0.17, grip: 1.0, lock: 35.0, engine: eng(4, 1.6, 820.0, true, 0.6, 0.05, 80.0, 0.3), horn: [380.0, 460.0], vmax: 198.0 },
        V::Crossover => Base { mass: 1290.0, com: 0.62, torque: &[(800.0, 120.0), (1600.0, 240.0), (3500.0, 240.0), (5000.0, 205.0), (6300.0, 165.0)], idle: 800.0, redline: 6300.0, gears: &[3.73, 2.05, 1.39, 1.03, 0.85, 0.71], final_drive: 4.2, drive: Drive::Front, cda: 0.88, brake: 10000.0, spring: 28000.0, damping: 2800.0, travel: 0.20, grip: 0.95, lock: 36.0, engine: eng(4, 1.3, 800.0, false, 0.7, 0.0, 105.0, 0.4), horn: [410.0, 500.0], vmax: 195.0 },
        V::Taxi => Base { mass: 1300.0, com: 0.56, torque: &[(800.0, 84.0), (2500.0, 112.0), (4500.0, 121.0), (6000.0, 110.0), (6500.0, 98.0)], idle: 760.0, redline: 6500.0, gears: &[3.91, 2.16, 1.48, 1.12, 0.89], final_drive: 4.07, drive: Drive::Front, cda: 0.7, brake: 9200.0, spring: 22000.0, damping: 2000.0, travel: 0.17, grip: 0.9, lock: 35.0, engine: eng(4, 1.4, 760.0, false, 0.0, 0.03, 108.0, 0.5), horn: [440.0, 440.0], vmax: 175.0 },
        V::Police => Base { mass: 1340.0, com: 0.53, torque: &[(800.0, 130.0), (1500.0, 240.0), (4500.0, 240.0), (5500.0, 215.0), (6500.0, 180.0)], idle: 800.0, redline: 6500.0, gears: &[3.62, 2.06, 1.40, 1.08, 0.87, 0.72], final_drive: 4.06, drive: Drive::Front, cda: 0.7, brake: 11500.0, spring: 32000.0, damping: 3200.0, travel: 0.15, grip: 1.05, lock: 35.0, engine: eng(4, 1.6, 800.0, false, 0.8, 0.0, 118.0, 0.6), horn: [520.0, 620.0], vmax: 215.0 },
        V::Dolmus => Base { mass: 3200.0, com: 0.95, torque: &[(800.0, 180.0), (1400.0, 330.0), (2400.0, 330.0), (3500.0, 250.0), (4200.0, 190.0)], idle: 700.0, redline: 4200.0, gears: &[5.0, 2.8, 1.7, 1.2, 1.0, 0.8], final_drive: 4.18, drive: Drive::Rear, cda: 1.98, brake: 22000.0, spring: 70000.0, damping: 7000.0, travel: 0.15, grip: 0.85, lock: 36.0, engine: eng(4, 2.1, 700.0, true, 0.5, 0.05, 62.0, 0.3), horn: [300.0, 360.0], vmax: 140.0 },
        V::PanelVan => Base { mass: 1450.0, com: 0.68, torque: &[(800.0, 120.0), (1750.0, 230.0), (2500.0, 230.0), (3500.0, 180.0), (4500.0, 135.0)], idle: 820.0, redline: 4500.0, gears: &[3.73, 1.96, 1.21, 0.87, 0.67], final_drive: 3.94, drive: Drive::Front, cda: 1.08, brake: 10000.0, spring: 32000.0, damping: 3000.0, travel: 0.17, grip: 0.9, lock: 35.0, engine: eng(4, 1.5, 820.0, true, 0.5, 0.06, 75.0, 0.3), horn: [360.0, 430.0], vmax: 162.0 },
        V::Pickup => Base { mass: 1950.0, com: 0.75, torque: &[(800.0, 160.0), (1600.0, 400.0), (2000.0, 400.0), (3000.0, 330.0), (3800.0, 270.0)], idle: 750.0, redline: 3800.0, gears: &[4.7, 2.5, 1.5, 1.0, 0.8, 0.65], final_drive: 3.91, drive: Drive::Rear, cda: 1.44, brake: 14000.0, spring: 45000.0, damping: 4000.0, travel: 0.22, grip: 0.9, lock: 33.0, engine: eng(4, 2.4, 750.0, true, 0.6, 0.08, 64.0, 0.3), horn: [350.0, 420.0], vmax: 170.0 },
        V::JandarmaPickup => Base { mass: 2080.0, com: 0.78, torque: &[(800.0, 180.0), (1600.0, 420.0), (2200.0, 420.0), (3000.0, 350.0), (3800.0, 280.0)], idle: 750.0, redline: 3800.0, gears: &[4.7, 2.5, 1.5, 1.0, 0.8, 0.65], final_drive: 4.1, drive: Drive::All, cda: 1.5, brake: 15000.0, spring: 52000.0, damping: 4800.0, travel: 0.24, grip: 0.95, lock: 33.0, engine: eng(4, 2.4, 750.0, true, 0.6, 0.08, 64.0, 0.3), horn: [500.0, 600.0], vmax: 165.0 },
        V::CityBus => Base { mass: 11500.0, com: 1.2, torque: &[(600.0, 700.0), (1100.0, 1200.0), (1600.0, 1200.0), (2000.0, 1000.0), (2400.0, 820.0)], idle: 600.0, redline: 2400.0, gears: &[3.4, 1.9, 1.4, 1.0, 0.8, 0.68], final_drive: 5.7, drive: Drive::Rear, cda: 5.1, brake: 90000.0, spring: 300000.0, damping: 25000.0, travel: 0.12, grip: 0.8, lock: 50.0, engine: eng(6, 7.7, 600.0, true, 0.4, 0.0, 38.0, 0.2), horn: [240.0, 300.0], vmax: 85.0 },
        V::LightTruck => Base { mass: 4500.0, com: 1.05, torque: &[(700.0, 250.0), (1600.0, 420.0), (2600.0, 420.0), (3200.0, 350.0), (3400.0, 320.0)], idle: 650.0, redline: 3400.0, gears: &[5.0, 2.9, 1.6, 1.0, 0.78], final_drive: 4.6, drive: Drive::Rear, cda: 3.6, brake: 38000.0, spring: 120000.0, damping: 11000.0, travel: 0.12, grip: 0.82, lock: 42.0, engine: eng(4, 3.0, 650.0, true, 0.4, 0.04, 50.0, 0.3), horn: [280.0, 340.0], vmax: 110.0 },
        V::SportsCoupe => Base { mass: 1380.0, com: 0.46, torque: &[(900.0, 180.0), (2500.0, 400.0), (5000.0, 400.0), (6500.0, 330.0), (7000.0, 300.0)], idle: 850.0, redline: 7000.0, gears: &[3.31, 2.13, 1.55, 1.2, 1.0, 0.82], final_drive: 3.91, drive: Drive::Rear, cda: 0.62, brake: 14000.0, spring: 42000.0, damping: 4200.0, travel: 0.12, grip: 1.15, lock: 34.0, engine: eng(4, 2.0, 850.0, false, 0.9, 0.0, 135.0, 0.8), horn: [460.0, 560.0], vmax: 250.0 },
        V::Scooter => Base { mass: 120.0, com: 0.55, torque: &[(2000.0, 5.0), (5000.0, 9.5), (7500.0, 10.2), (9000.0, 8.5), (9500.0, 7.8)], idle: 1800.0, redline: 9500.0, gears: &[2.4, 0.8], final_drive: 9.0, drive: Drive::Rear, cda: 0.45, brake: 1800.0, spring: 15000.0, damping: 900.0, travel: 0.09, grip: 1.0, lock: 40.0, engine: eng(1, 0.125, 1800.0, false, 0.0, 0.0, 160.0, 0.6), horn: [600.0, 600.0], vmax: 98.0 },
    }
}

pub fn spec(m: VehicleModel) -> VehicleSpec {
    let b = base(m);
    let d = body_def(m);
    let half_w = d.width * 0.5;
    let z_front = -d.wheelbase * 0.5 - d.front_oh;
    let z_at = |u: f32| z_front + u * d.length;
    let floor = d.clearance + 0.12;
    let mut seats = Vec::new();
    let mut doors = Vec::new();
    let scooter = m == VehicleModel::Scooter;
    for (k, dr) in d.doors.iter().enumerate() {
        for left in [true, false] {
            if (dr.2 < 0 && !left) || (dr.2 > 0 && left) {
                continue;
            }
            let sx = if left { -1.0 } else { 1.0 };
            let hz = z_at(dr.0);
            doors.push(DoorSpec {
                hinge: vec3(sx * (half_w - 0.04), d.belt - 0.1, hz),
                axis: vec3(0.0, sx, 0.0),
                open_angle: if k == 0 { 1.15 } else { 1.05 },
                entry: vec3(sx * (half_w + 0.45), 0.0, z_at((dr.0 + dr.1) * 0.5) + 0.2),
                left,
            });
        }
    }
    let rows: &[(f32, &[f32])] = match m {
        VehicleModel::CityBus => &[(0.06, &[-0.6]), (0.3, &[-0.6, 0.6]), (0.5, &[-0.6, 0.6]), (0.7, &[-0.6, 0.6]), (0.9, &[-0.6, -0.15, 0.3, 0.75])],
        VehicleModel::Dolmus => &[(0.2, &[-0.45, 0.45]), (0.42, &[-0.55, 0.05, 0.55]), (0.6, &[-0.55, 0.05, 0.55]), (0.78, &[-0.55, 0.05, 0.55])],
        VehicleModel::SportsCoupe => &[(0.5, &[-0.38, 0.38])],
        VehicleModel::PanelVan | VehicleModel::LightTruck => &[(if m == VehicleModel::LightTruck { 0.12 } else { 0.42 }, &[-0.42, 0.42])],
        VehicleModel::Scooter => &[(0.55, &[0.0])],
        _ => &[(d.u_roof0 + 0.08, &[-0.36, 0.36]), (d.u_roof0 + 0.27, &[-0.4, 0.0, 0.4])],
    };
    for (r, (u, xs)) in rows.iter().enumerate() {
        for (k, x) in xs.iter().enumerate() {
            let scale = if scooter { 1.0 } else { half_w / 0.9 };
            let driver = r == 0 && k == 0;
            let hy = if scooter { 0.78 } else if m == VehicleModel::CityBus { 0.95 } else { floor + 0.28 };
            let hip = vec3(x * scale.min(1.25), hy, z_at(*u) + 0.25);
            let door = doors.iter().position(|dd| dd.left == (*x < 0.0) && (dd.hinge.z - hip.z).abs() < 1.6);
            seats.push(Seat { hip, eye: hip + vec3(0.0, if scooter { 0.72 } else { 0.66 }, 0.05), driver, door: if driver || r < 2 { door } else { None } });
        }
    }
    let fz = z_at(0.0);
    let rz = z_at(1.0);
    let lh = d.belt - 0.12;
    let mut lights = vec![
        LightSpec { kind: LightKind::Head, pos: vec3(-half_w + 0.2, lh, fz), dir: vec3(0.0, -0.05, -1.0) },
        LightSpec { kind: LightKind::Head, pos: vec3(half_w - 0.2, lh, fz), dir: vec3(0.0, -0.05, -1.0) },
        LightSpec { kind: LightKind::Tail, pos: vec3(-half_w + 0.15, lh + 0.05, rz), dir: vec3(0.0, 0.0, 1.0) },
        LightSpec { kind: LightKind::Tail, pos: vec3(half_w - 0.15, lh + 0.05, rz), dir: vec3(0.0, 0.0, 1.0) },
        LightSpec { kind: LightKind::Brake, pos: vec3(0.0, d.height - 0.1, rz + 0.1), dir: vec3(0.0, 0.0, 1.0) },
    ];
    if matches!(m, VehicleModel::Police | VehicleModel::JandarmaPickup) {
        let ry = d.height + 0.08;
        let rz2 = z_at(d.u_roof0 + 0.12);
        lights.push(LightSpec { kind: LightKind::BeaconBlue, pos: vec3(-0.35, ry, rz2), dir: Vec3::Y });
        lights.push(LightSpec { kind: LightKind::BeaconRed, pos: vec3(0.35, ry, rz2), dir: Vec3::Y });
    }
    if m == VehicleModel::Taxi {
        lights.push(LightSpec { kind: LightKind::Sign, pos: vec3(0.0, d.height + 0.1, z_at(d.u_roof0 + 0.1)), dir: Vec3::Y });
    }
    let exhaust = vec3(if m == VehicleModel::Scooter { 0.15 } else { half_w * 0.55 }, d.clearance + 0.05, rz - 0.05);
    let tyre_r = d.wheel_r;
    VehicleSpec {
        name: d.name,
        mass: b.mass,
        length: d.length,
        width: d.width,
        height: d.height,
        wheelbase: d.wheelbase,
        track_front: d.track,
        track_rear: d.track + if matches!(m, VehicleModel::CityBus | VehicleModel::LightTruck) { -0.15 } else { -0.01 },
        com_height: b.com,
        wheel_radius: tyre_r,
        torque: b.torque,
        idle_rpm: b.idle,
        redline: b.redline,
        gears: b.gears,
        reverse_gear: b.gears.first().copied().unwrap_or(3.5) * 0.95,
        final_drive: b.final_drive,
        drive: b.drive,
        drag_area: b.cda,
        rolling_resistance: if scooter { 0.012 } else { 0.011 + 0.002 * (b.mass / 5000.0).min(1.0) },
        brake_force: b.brake,
        spring: b.spring,
        damping: b.damping,
        travel: b.travel,
        tyre_grip: b.grip,
        steer_lock: b.lock.to_radians(),
        seats,
        doors,
        lights,
        exhaust,
        engine: b.engine,
        horn: HornSound { tones: b.horn, level: if b.mass > 3000.0 { 1.0 } else { 0.8 } },
        top_speed_kmh: b.vmax,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_are_plausible_and_distinct() {
        let all: Vec<VehicleSpec> = VehicleModel::ALL.iter().map(|&m| spec(m)).collect();
        for (i, s) in all.iter().enumerate() {
            assert!(s.mass > 80.0 && s.mass < 20000.0, "{}", s.name);
            assert!(s.wheelbase < s.length && s.width < 2.6 && s.height > 1.0 && s.height < 3.3, "{}", s.name);
            assert!(s.com_height < s.height * 0.6, "{}", s.name);
            assert!(s.peak_torque() > 5.0 && s.redline > s.idle_rpm * 2.5, "{}", s.name);
            assert!(s.gears.windows(2).all(|g| g.first() > g.get(1)), "{}", s.name);
            assert!(s.seats.iter().filter(|x| x.driver).count() == 1, "{}", s.name);
            let w_per_kg = s.peak_torque() * s.redline / 9549.0 * 1000.0 / s.mass;
            assert!(w_per_kg > 15.0 && w_per_kg < 300.0, "{} {w_per_kg}", s.name);
            for o in all.iter().skip(i + 1) {
                assert!(s.name != o.name && (s.mass != o.mass || s.torque != o.torque || s.spring != o.spring), "{} vs {}", s.name, o.name);
            }
        }
    }
}
