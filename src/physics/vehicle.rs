use super::StaticWorld;
use crate::core::geom::Obb;
use crate::core::math::{Quat, Vec3};
use crate::procgen::vehicle::VehicleSpec;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleInput {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelState {
    pub compression: f32,
    pub spin: f32,
    pub steer: f32,
    pub grounded: bool,
    pub slip: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleEvents {
    pub impact: f32,
    pub impact_pos: Vec3,
    pub skid: f32,
}

#[derive(Clone, Debug)]
pub struct VehicleBody {
    pub spec: VehicleSpec,
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang_vel: Vec3,
    pub wheels: Vec<WheelState>,
    pub rpm: f32,
    pub gear: i32,
    pub damage: [f32; 4],
    pub health: f32,
    pub events: VehicleEvents,
}

impl VehicleBody {
    pub fn new(spec: VehicleSpec, pos: Vec3, yaw: f32) -> VehicleBody {
        let n = spec.wheels.len();
        let idle = spec.idle_rpm;
        VehicleBody {
            spec,
            pos,
            rot: Quat::from_yaw(yaw),
            vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
            wheels: vec![WheelState::default(); n],
            rpm: idle,
            gear: 1,
            damage: [0.0; 4],
            health: 1000.0,
            events: VehicleEvents::default(),
        }
    }

    pub fn speed_kmh(&self) -> f32 {
        self.vel.dot(self.rot.forward()) * 3.6
    }

    pub fn obb(&self) -> Obb {
        Obb::new(self.pos + self.rot.rotate(self.spec.center_of_mass.with_y(self.spec.half_extents.y)), self.spec.half_extents, self.rot)
    }

    pub fn step(&mut self, input: &VehicleInput, world: &StaticWorld, dt: f32) {
        let fwd = self.rot.forward();
        let accel = input.throttle * 6.0 - input.brake * 9.0 * self.vel.dot(fwd).signum();
        self.vel += fwd * accel * dt;
        self.vel *= 1.0 - (0.4 * dt).min(1.0);
        let yaw_rate = input.steer * self.vel.dot(fwd) * 0.12;
        self.rot = (Quat::from_yaw(yaw_rate * dt) * self.rot).normalize();
        self.pos += self.vel * dt;
        self.pos.y = world.ground_height(self.pos.x, self.pos.z);
        self.events = VehicleEvents::default();
    }
}

pub fn resolve_pair(a: &mut VehicleBody, b: &mut VehicleBody) {
    let _ = (a, b);
}
