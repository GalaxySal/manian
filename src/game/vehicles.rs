use crate::math::{Mat4, Quat, Vec2, Vec3};
use crate::mesh::Lod;
use crate::mesh::vehicle::{Paint, PartKind, VehicleMesh, VehicleModel, build_vehicle};
use crate::noise::Rng;
use crate::physics::{PhysicsWorld, VehicleBody};
use crate::render::{VehicleHandle, VehicleLights};
use crate::world::roads::{RoadClass, RoadEdge};

/// A vehicle in the world: physics body, CPU mesh (kept for damage), and its GPU handle.
pub struct Vehicle {
    pub id: u32,
    pub model: VehicleModel,
    pub body: VehicleBody,
    pub mesh: VehicleMesh,
    pub gpu: Option<VehicleHandle>,
    /// Mesh changed since the last upload (damage).
    pub dirty: bool,
    pub part_angles: Vec<f32>,
    pub headlights: bool,
    pub damage: f32,
    prev_origin: Vec3,
    prev_rot: Quat,
    upload_wait: f32,
}

fn yaw_of(rot: Quat) -> f32 {
    let f = rot.forward();
    (-f.x).atan2(-f.z)
}

impl Vehicle {
    pub fn new(id: u32, model: VehicleModel, paint_seed: u32, origin: Vec3, yaw: f32) -> Vehicle {
        let mesh = build_vehicle(model, Paint::stock(model, paint_seed), Lod::L0);
        let body = VehicleBody::new(model.spec(), &mesh.wheels, mesh.bounds, origin, yaw);
        let part_angles = vec![0.0; mesh.parts.len()];
        Vehicle { id, model, prev_origin: origin, prev_rot: body.rot, body, mesh, gpu: None, dirty: false, part_angles, headlights: false, damage: 0.0, upload_wait: 0.0 }
    }

    pub fn yaw(&self) -> f32 {
        yaw_of(self.body.rot)
    }

    /// Index into `spec.doors` and into `mesh.parts` of the driver's door.
    pub fn driver_door(&self) -> Option<(usize, usize)> {
        let seat = self.body.spec.seats.iter().find(|s| s.driver)?;
        let door = seat.door?;
        let part = self.mesh.parts.iter().position(|p| p.kind == PartKind::Door(door as u8))?;
        Some((door, part))
    }

    pub fn door_entry_world(&self) -> Option<Vec3> {
        let (d, _) = self.driver_door()?;
        let e = self.body.spec.doors.get(d)?.entry;
        Some(self.body.to_world(e))
    }

    pub fn set_door(&mut self, part: usize, open: f32) {
        let (max, spec_open) = match (self.mesh.parts.get(part), self.driver_door().and_then(|(d, _)| self.body.spec.doors.get(d))) {
            (Some(p), Some(d)) => (p.max_angle, d.open_angle),
            (Some(p), None) => (p.max_angle, p.max_angle),
            _ => return,
        };
        if let Some(a) = self.part_angles.get_mut(part) {
            *a = open.clamp(0.0, 1.0) * spec_open.min(max);
        }
    }

    pub fn begin_step(&mut self) {
        self.prev_origin = self.body.origin();
        self.prev_rot = self.body.rot;
    }

    pub fn step(&mut self, phys: &PhysicsWorld, dt: f32) {
        self.body.step(phys, dt);
        self.upload_wait = (self.upload_wait - dt).max(0.0);
    }

    /// Dents the mesh from this step's contacts. Returns true if anything changed.
    pub fn take_damage(&mut self) -> bool {
        let mut changed = false;
        for c in &self.body.contacts {
            if c.speed < 3.5 {
                continue;
            }
            let local = self.body.to_local(c.point);
            let dir = self.body.rot.conjugate().rotate(c.normal);
            let depth = ((c.speed - 3.0) * 0.018).min(0.28);
            let radius = 0.5 + c.speed * 0.025;
            if self.mesh.impact(local, dir, depth, radius) != 0 {
                changed = true;
                self.damage = (self.damage + depth).min(10.0);
            }
        }
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// True when a dirty mesh may be re-uploaded now (limits re-uploads during long scrapes).
    pub fn wants_upload(&mut self) -> bool {
        if self.gpu.is_none() || (self.dirty && self.upload_wait <= 0.0) {
            self.upload_wait = 0.25;
            self.dirty = false;
            return true;
        }
        false
    }

    pub fn render_transform(&self, alpha: f32) -> Mat4 {
        let o = self.prev_origin.lerp(self.body.origin(), alpha);
        let r = self.prev_rot.nlerp(self.body.rot, alpha);
        Mat4::from_trs(o, r, Vec3::ONE)
    }

    pub fn lights(&self, night: bool) -> VehicleLights {
        let d = &self.body.drivetrain;
        let driven = self.body.has_driver;
        VehicleLights {
            head: driven && (self.headlights || night),
            tail: driven && (self.headlights || night),
            brake: driven && d.brake > 0.1,
            reverse: driven && d.gear < 0,
            ..VehicleLights::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkingSlot {
    pub pos: Vec3,
    pub yaw: f32,
    pub edge: u32,
}

/// A kerbside slot on `e` at arc length `s`, on the right of travel (`right_side`) or the left.
pub fn kerb_slot(e: &RoadEdge, s: f32, right_side: bool) -> Option<(Vec3, f32)> {
    let mut acc = 0.0;
    for w in e.pts.windows(2) {
        let [a, b] = w else { continue };
        let l = a.xz().distance(b.xz());
        if l > 1e-3 && acc + l >= s {
            let t = (s - acc) / l;
            let d = (b.xz() - a.xz()) * (1.0 / l);
            let side = if right_side { 1.0 } else { -1.0 };
            let off = d.perp() * ((e.carriage_half() - 1.15).max(1.0) * side);
            let p = a.lerp(*b, t) + off.extend(0.0);
            let dir = if right_side { d } else { -d };
            return Some((p, (-dir.x).atan2(-dir.y)));
        }
        acc += l;
    }
    None
}

fn parkable(e: &RoadEdge) -> bool {
    e.class.drivable() && !matches!(e.class, RoadClass::Motorway) && e.length > 30.0
}

/// Deterministic kerbside parking slots on drivable roads within `radius` of `center`, at least
/// `spacing` apart.
pub fn parking_slots(edges: &[RoadEdge], center: Vec2, radius: f32, count: usize, seed: u64, spacing: f32) -> Vec<ParkingSlot> {
    let mut cands = Vec::new();
    for (i, e) in edges.iter().enumerate() {
        if !parkable(e) || !e.pts.iter().any(|p| p.xz().distance(center) < radius + e.length) {
            continue;
        }
        let mut s = 12.0;
        while s < e.length - 12.0 {
            for right in [true, false] {
                if let Some((pos, yaw)) = kerb_slot(e, s, right)
                    && pos.xz().distance(center) < radius
                {
                    cands.push(ParkingSlot { pos, yaw, edge: i as u32 });
                }
            }
            s += 9.0;
        }
    }
    let mut rng = Rng::new(seed ^ 0x9A4C);
    for i in (1..cands.len()).rev() {
        let j = rng.index(i + 1);
        cands.swap(i, j);
    }
    let mut out: Vec<ParkingSlot> = Vec::new();
    for c in cands {
        if out.len() >= count {
            break;
        }
        if out.iter().all(|o| o.pos.xz().distance(c.pos.xz()) >= spacing) {
            out.push(c);
        }
    }
    out
}

/// Models that appear parked on ordinary streets.
pub const PARKED_MODELS: [VehicleModel; 11] = [
    VehicleModel::Hatchback,
    VehicleModel::Sedan,
    VehicleModel::ClassicSedan,
    VehicleModel::Wagon,
    VehicleModel::Crossover,
    VehicleModel::Taxi,
    VehicleModel::Dolmus,
    VehicleModel::PanelVan,
    VehicleModel::Pickup,
    VehicleModel::LightTruck,
    VehicleModel::SportsCoupe,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{vec2, vec3};

    fn street(x0: f32, z: f32, len: f32) -> RoadEdge {
        RoadEdge {
            a: 0,
            b: 1,
            class: RoadClass::Collector,
            pts: vec![vec3(x0, 1.0, z), vec3(x0 + len * 0.5, 1.0, z), vec3(x0 + len, 1.0, z)],
            lanes_fwd: 1,
            lanes_bwd: 1,
            lane_width: 3.2,
            median: 0.0,
            sidewalk: 2.0,
            speed_kmh: 50,
            name: 0,
            length: len,
        }
    }

    #[test]
    fn hard_contacts_dent_the_mesh() {
        let mut v = Vehicle::new(1, VehicleModel::Hatchback, 3, vec3(0.0, 0.0, 0.0), 0.0);
        assert!(v.wants_upload() && !v.dirty);
        let front = v.body.to_world(vec3(0.0, 0.6, -v.body.half.z));
        v.body.contacts.push(crate::physics::Contact { point: front, normal: vec3(0.0, 0.0, 1.0), speed: 2.0, other_vehicle: false });
        assert!(!v.take_damage(), "a bump leaves no mark");
        v.body.contacts.push(crate::physics::Contact { point: front, normal: vec3(0.0, 0.0, 1.0), speed: 15.0, other_vehicle: false });
        assert!(v.take_damage() && v.dirty && v.damage > 0.0);
    }

    #[test]
    fn slots_are_deterministic_kerbside_and_spaced() {
        let edges = vec![street(0.0, 0.0, 200.0), street(0.0, 60.0, 200.0)];
        let a = parking_slots(&edges, vec2(100.0, 30.0), 150.0, 8, 42, 8.0);
        let b = parking_slots(&edges, vec2(100.0, 30.0), 150.0, 8, 42, 8.0);
        let c = parking_slots(&edges, vec2(100.0, 30.0), 150.0, 8, 43, 8.0);
        assert_eq!(a.len(), 8);
        assert_eq!(a, b);
        assert_ne!(a, c);
        for (i, s) in a.iter().enumerate() {
            let e = edges.get(s.edge as usize).map_or(0.0, |e| e.pts.first().map_or(0.0, |p| p.z));
            let off = (s.pos.z - e).abs();
            assert!(off > 2.0 && off < 4.0, "kerb offset {off}");
            let fwd = Quat::from_yaw(s.yaw).forward();
            assert!(fwd.z.abs() < 1e-3 && fwd.x.abs() > 0.99, "parallel to the street");
            let right = Quat::from_yaw(s.yaw).right();
            assert!(right.z * (s.pos.z - e) > 0.0, "kerb is on the car's right");
            for o in a.iter().skip(i + 1) {
                assert!(o.pos.distance(s.pos) >= 8.0);
            }
        }
    }
}
