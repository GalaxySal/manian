//! Rigid-body vehicles with raycast suspension. Vehicle space follows `VehicleSpec`: origin on
//! the ground under the middle of the wheelbase, -Z forward, +X right.

use super::tyre::{self, Shift};
use super::{Collider, GRAVITY, PhysicsWorld, Shape, geom};
use crate::math::{Aabb, Mat4, Quat, Vec2, Vec3, vec2, vec3};
use crate::mesh::vehicle::WheelMount;
use crate::mesh::vehicle_spec::VehicleSpec;

const AIR_DENSITY: f32 = 1.225;
const DRIVETRAIN_EFFICIENCY: f32 = 0.88;
const RESTITUTION: f32 = 0.15;
const WALL_FRICTION: f32 = 0.45;

/// Driver inputs: pedals 0..1, steer -1 (left) ..1 (right).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleControls {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
}

#[derive(Clone, Debug)]
pub struct WheelState {
    pub mount: Vec3,
    pub radius: f32,
    pub steer: bool,
    pub driven: bool,
    pub front: bool,
    pub compression: f32,
    pub omega: f32,
    pub spin: f32,
    pub contact: bool,
    pub load: f32,
    pub slip_ratio: f32,
    pub slip_angle: f32,
    pub contact_point: Vec3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drivetrain {
    /// -1 reverse, 0 neutral, 1.. forward gears.
    pub gear: i32,
    pub rpm: f32,
    pub shift_timer: f32,
    pending: i32,
    shift_block: f32,
    reverse_timer: f32,
    /// Effective pedals after the reverse mapping, for lights and sound.
    pub throttle: f32,
    pub brake: f32,
}

/// A collision this body took part in during the last step (world space).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub point: Vec3,
    /// Points away from what was hit, into this body.
    pub normal: Vec3,
    pub speed: f32,
    pub other_vehicle: bool,
}

#[derive(Clone, Debug)]
pub struct VehicleBody {
    pub spec: VehicleSpec,
    pub com: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub wheels: Vec<WheelState>,
    pub drivetrain: Drivetrain,
    pub controls: VehicleControls,
    pub steer_angle: f32,
    pub has_driver: bool,
    pub asleep: bool,
    /// Road wetness 0..1 (rain), lowers grip.
    pub wet: f32,
    pub contacts: Vec<Contact>,
    /// Local box used for collisions: centre and half extents.
    pub box_center: Vec3,
    pub half: Vec3,
    com_local: Vec3,
    inv_inertia: Vec3,
    wheel_inertia: f32,
    still: f32,
    scratch: Vec<Collider>,
}

fn inv_world(rot: Quat, inv: Vec3, v: Vec3) -> Vec3 {
    rot.rotate(inv.mul_elem(rot.conjugate().rotate(v)))
}

fn integrate(q: Quat, w: Vec3, h: f32) -> Quat {
    let d = Quat { x: w.x, y: w.y, z: w.z, w: 0.0 } * q;
    Quat { x: q.x + d.x * 0.5 * h, y: q.y + d.y * 0.5 * h, z: q.z + d.z * 0.5 * h, w: q.w + d.w * 0.5 * h }.normalize()
}

impl VehicleBody {
    pub fn new(spec: VehicleSpec, mounts: &[WheelMount], bounds: Aabb, origin: Vec3, yaw: f32) -> VehicleBody {
        let m = spec.mass.max(50.0);
        let (l, w, h) = (spec.length, spec.width, spec.height);
        let inertia = vec3(m / 12.0 * (h * h + l * l), m / 12.0 * (w * w + l * l), m / 12.0 * (w * w + h * h));
        let com_local = vec3(0.0, spec.com_height, 0.0);
        let wheels = mounts
            .iter()
            .map(|mt| WheelState {
                mount: mt.pos,
                radius: mt.radius.max(0.1),
                steer: mt.steer,
                driven: mt.driven,
                front: mt.pos.z < 0.0,
                compression: spec.travel,
                omega: 0.0,
                spin: 0.0,
                contact: false,
                load: 0.0,
                slip_ratio: 0.0,
                slip_angle: 0.0,
                contact_point: Vec3::ZERO,
            })
            .collect();
        let bottom = (bounds.min.y + 0.25).max(0.2);
        let top = bounds.max.y.max(bottom + 0.5);
        let half = vec3(bounds.half().x * 0.97, (top - bottom) * 0.5, bounds.half().z * 0.98);
        let box_center = vec3(bounds.center().x, (top + bottom) * 0.5, bounds.center().z);
        let rot = Quat::from_yaw(yaw);
        let wheel_mass = (m / 60.0).clamp(6.0, 60.0);
        let r = spec.wheel_radius.max(0.15);
        VehicleBody {
            com: origin + rot.rotate(com_local),
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            wheels,
            drivetrain: Drivetrain { gear: 1, rpm: spec.idle_rpm, ..Drivetrain::default() },
            controls: VehicleControls::default(),
            steer_angle: 0.0,
            has_driver: false,
            asleep: false,
            wet: 0.0,
            contacts: Vec::new(),
            box_center,
            half,
            com_local,
            inv_inertia: vec3(1.0 / inertia.x, 1.0 / inertia.y, 1.0 / inertia.z),
            wheel_inertia: 0.6 * wheel_mass * r * r,
            still: 0.0,
            scratch: Vec::new(),
            spec,
        }
    }

    pub fn origin(&self) -> Vec3 {
        self.com - self.rot.rotate(self.com_local)
    }

    pub fn transform(&self) -> Mat4 {
        Mat4::from_trs(self.origin(), self.rot, Vec3::ONE)
    }

    pub fn place(&mut self, origin: Vec3, yaw: f32) {
        self.rot = Quat::from_yaw(yaw);
        self.com = origin + self.rot.rotate(self.com_local);
        self.vel = Vec3::ZERO;
        self.ang = Vec3::ZERO;
        self.asleep = false;
    }

    pub fn to_world(&self, local: Vec3) -> Vec3 {
        self.origin() + self.rot.rotate(local)
    }

    pub fn to_local(&self, world: Vec3) -> Vec3 {
        self.rot.conjugate().rotate(world - self.origin())
    }

    pub fn forward(&self) -> Vec3 {
        self.rot.forward()
    }

    pub fn forward_speed(&self) -> f32 {
        self.vel.dot(self.forward())
    }

    pub fn kmh(&self) -> f32 {
        self.vel.length() * 3.6
    }

    pub fn mass(&self) -> f32 {
        self.spec.mass.max(50.0)
    }

    /// Suspension offset per wheel for `VehicleDraw::wheel_drop`.
    pub fn wheel_drops(&self, out: &mut Vec<f32>) {
        out.clear();
        out.extend(self.wheels.iter().map(|w| w.compression - self.spec.travel));
    }

    pub fn wheel_spin(&self) -> f32 {
        let n = self.wheels.len().max(1) as f32;
        self.wheels.iter().map(|w| w.spin).sum::<f32>() / n
    }

    /// Footprint of the collision box in world x/z, counter-clockwise from front-left.
    pub fn footprint(&self) -> [Vec2; 4] {
        let c = self.box_center;
        let h = self.half;
        [vec3(-h.x, 0.0, -h.z), vec3(h.x, 0.0, -h.z), vec3(h.x, 0.0, h.z), vec3(-h.x, 0.0, h.z)].map(|o| self.to_world(c + o).xz())
    }

    pub fn y_range(&self) -> (f32, f32) {
        let c = self.to_world(self.box_center).y;
        let up = self.rot.up().y.abs().max(0.3);
        (c - self.half.y * up - 0.1, c + self.half.y * up + 0.1)
    }

    /// The body as a dynamic collider for characters and camera casts.
    pub fn collider(&self, id: u32) -> Collider {
        let (y0, y1) = self.y_range();
        Collider { shape: Shape::Quad(self.footprint()), y0, y1, building: None, vehicle: Some(id) }
    }

    fn apply_impulse(&mut self, j: Vec3, at: Vec3) {
        self.vel += j * (1.0 / self.mass());
        self.ang += inv_world(self.rot, self.inv_inertia, (at - self.com).cross(j));
    }

    fn inv_mass_at(&self, r: Vec3, n: Vec3) -> f32 {
        1.0 / self.mass() + n.dot(inv_world(self.rot, self.inv_inertia, r.cross(n)).cross(r))
    }

    fn update_gearbox(&mut self, dt: f32) {
        let fwd = self.forward_speed();
        let c = self.controls;
        let dtn = &mut self.drivetrain;
        dtn.shift_block = (dtn.shift_block - dt).max(0.0);
        if dtn.gear >= 0 {
            if c.brake > 0.2 && c.throttle < 0.1 && fwd < 0.6 {
                dtn.reverse_timer += dt;
                if dtn.reverse_timer > 0.35 {
                    dtn.gear = -1;
                    dtn.reverse_timer = 0.0;
                }
            } else {
                dtn.reverse_timer = 0.0;
            }
        } else if c.throttle > 0.2 && fwd > -0.6 {
            dtn.gear = 1;
        }
        let (throttle, brake) = if dtn.gear < 0 { (c.brake, c.throttle) } else { (c.throttle, c.brake) };
        dtn.throttle = throttle;
        dtn.brake = brake;
        if dtn.shift_timer > 0.0 {
            dtn.shift_timer -= dt;
            if dtn.shift_timer <= 0.0 {
                dtn.gear = dtn.pending;
                dtn.shift_block = 0.8;
            }
            return;
        }
        if dtn.gear < 1 || dtn.shift_block > 0.0 {
            return;
        }
        let gears = self.spec.gears.len();
        let g = dtn.gear as usize;
        let wheel_rpm = self.driven_omega().abs() * 60.0 / std::f32::consts::TAU;
        let rpm_in = |k: usize| self.spec.gears.get(k.wrapping_sub(1)).map_or(0.0, |r| wheel_rpm * r * self.spec.final_drive);
        let d = tyre::shift_decision(g, gears, rpm_in(g), rpm_in(g.saturating_sub(1).max(1)), throttle, self.spec.idle_rpm, self.spec.redline);
        let dtn = &mut self.drivetrain;
        let shift_time = if self.spec.mass > 3000.0 { 0.55 } else { 0.28 };
        match d {
            Shift::Up => {
                dtn.pending = dtn.gear + 1;
                dtn.shift_timer = shift_time;
            }
            Shift::Down => {
                dtn.pending = dtn.gear - 1;
                dtn.shift_timer = shift_time * 0.7;
            }
            Shift::Hold => {}
        }
    }

    fn driven_omega(&self) -> f32 {
        let (s, n) = self.wheels.iter().filter(|w| w.driven).fold((0.0, 0.0), |(s, n), w| (s + w.omega, n + 1.0));
        if n > 0.0 { s / n } else { 0.0 }
    }

    fn ratio(&self) -> f32 {
        let g = self.drivetrain.gear;
        let r = if g < 0 { -self.spec.reverse_gear } else if g == 0 { 0.0 } else { self.spec.gears.get(g as usize - 1).copied().unwrap_or(1.0) };
        r * self.spec.final_drive
    }

    /// Total torque at the driven wheels and the engine speed.
    fn engine(&self) -> (f32, f32) {
        let s = &self.spec;
        let d = &self.drivetrain;
        let ratio = self.ratio();
        let wheel_rpm = self.driven_omega() * 60.0 / std::f32::consts::TAU;
        let geared = (wheel_rpm * ratio).abs();
        let launch = s.idle_rpm + (s.redline * 0.42 - s.idle_rpm).max(0.0) * d.throttle;
        let shifting = d.shift_timer > 0.0;
        let rpm = if shifting || ratio == 0.0 { launch.max(s.idle_rpm) } else { geared.max(launch).min(s.redline * 1.02) };
        if shifting || ratio == 0.0 {
            return (0.0, rpm);
        }
        let mut t = if rpm >= s.redline { 0.0 } else { s.torque_at(rpm) * d.throttle };
        if d.throttle < 0.05 && geared > s.idle_rpm * 1.1 {
            t = -s.peak_torque() * 0.12 * (geared / s.redline).min(1.0) * wheel_rpm.signum() * ratio.signum();
        }
        (t * ratio * DRIVETRAIN_EFFICIENCY, rpm)
    }

    fn update_steering(&mut self, dt: f32) {
        let v = self.vel.length();
        let reduce = 1.0 / (1.0 + (v / 22.0).powi(2));
        let target = self.controls.steer.clamp(-1.0, 1.0) * self.spec.steer_lock * reduce;
        let back = target.abs() < self.steer_angle.abs() || target * self.steer_angle < 0.0;
        let rate = self.spec.steer_lock * if back { 3.6 } else { 2.4 };
        self.steer_angle = crate::math::approach(self.steer_angle, target, rate * dt);
    }

    /// Advances the body by `dt` (substepped internally) against the static world.
    pub fn step(&mut self, phys: &PhysicsWorld, dt: f32) {
        self.contacts.clear();
        if self.asleep {
            return;
        }
        self.update_gearbox(dt);
        self.update_steering(dt);
        let speed = self.vel.length() + self.ang.length() * self.spec.length * 0.5;
        let n = ((speed * dt / 0.1).ceil() as usize).clamp(4, 16);
        let h = dt / n as f32;
        let (lo, hi) = self.query_bounds(speed * dt + 1.0);
        let (y0, y1) = self.y_range();
        phys.query_static(lo, hi, y0 - 2.0, y1 + 2.0, &mut self.scratch);
        for _ in 0..n {
            self.substep(phys, h);
            self.collide_world(phys);
        }
        let (_, rpm) = self.engine();
        self.drivetrain.rpm = rpm;
        let idle = !self.has_driver && self.vel.length() < 0.08 && self.ang.length() < 0.08;
        self.still = if idle { self.still + dt } else { 0.0 };
        if self.still > 1.5 {
            self.asleep = true;
            self.vel = Vec3::ZERO;
            self.ang = Vec3::ZERO;
        }
    }

    fn query_bounds(&self, grow: f32) -> (Vec2, Vec2) {
        let fp = self.footprint();
        let mut lo = vec2(f32::MAX, f32::MAX);
        let mut hi = vec2(f32::MIN, f32::MIN);
        for p in fp {
            lo = vec2(lo.x.min(p.x), lo.y.min(p.y));
            hi = vec2(hi.x.max(p.x), hi.y.max(p.y));
        }
        (lo - vec2(grow, grow), hi + vec2(grow, grow))
    }

    fn substep(&mut self, phys: &PhysicsWorld, h: f32) {
        let m = self.mass();
        let up = self.rot.up();
        let down = -up;
        let mut force = vec3(0.0, -m * GRAVITY, 0.0);
        let mut torque = Vec3::ZERO;
        let v = self.vel;
        force += v * (-0.5 * AIR_DENSITY * self.spec.drag_area * v.length());
        let (axle_torque, _) = self.engine();
        let driven = self.wheels.iter().filter(|w| w.driven).count().max(1) as f32;
        let front_driven = self.wheels.iter().filter(|w| w.driven && w.front).count();
        let rear_driven = self.wheels.iter().filter(|w| w.driven && !w.front).count();
        let split = |front: bool| -> f32 {
            if front_driven > 0 && rear_driven > 0 {
                if front { 0.4 / front_driven as f32 } else { 0.6 / rear_driven as f32 }
            } else {
                1.0 / driven
            }
        };
        let axle_avg = |front: bool, ws: &[WheelState]| {
            let (s, k) = ws.iter().filter(|w| w.driven && w.front == front).fold((0.0, 0.0), |(s, k), w| (s + w.omega, k + 1.0));
            if k > 0.0 { s / k } else { 0.0 }
        };
        let avg_f = axle_avg(true, &self.wheels);
        let avg_r = axle_avg(false, &self.wheels);
        let n_front = self.wheels.iter().filter(|w| w.front).count().max(1) as f32;
        let n_rear = self.wheels.iter().filter(|w| !w.front).count().max(1) as f32;
        let brake_pedal = self.drivetrain.brake.clamp(0.0, 1.0);
        let mu = self.spec.tyre_grip * (1.0 - 0.22 * self.wet.clamp(0.0, 1.0));
        let wheel_static = m * GRAVITY / self.wheels.len().max(1) as f32;
        let spec_travel = self.spec.travel.max(0.05);
        let (k_spring, c_damp) = (self.spec.spring, self.spec.damping);
        let rr = self.spec.rolling_resistance;
        let parked_brake = !self.has_driver;
        let com = self.com;
        let rot = self.rot;
        let origin = self.origin();
        let steer_angle = self.steer_angle;
        let ratio = if self.drivetrain.shift_timer > 0.0 { 0.0 } else { self.ratio() };
        let reflected = (0.05 + 0.035 * self.spec.engine.displacement) * ratio * ratio / driven;
        let wheel_inertia = self.wheel_inertia;
        let handbrake = self.controls.handbrake || parked_brake;
        let brake_force = self.spec.brake_force;
        let lift = self.spec.com_height * 0.3;
        for w in self.wheels.iter_mut() {
            let anchor = origin + rot.rotate(w.mount + vec3(0.0, spec_travel, 0.0));
            let len = 2.0 * spec_travel + w.radius;
            let g = phys.ground(anchor.x, anchor.z, anchor.y, 0.2);
            let d = if down.y < -0.3 { (anchor.y - g.height) / -down.y } else { f32::MAX };
            let i_w = wheel_inertia + if w.driven { reflected } else { 0.0 };
            let mut t_drive = if w.driven { axle_torque * split(w.front) } else { 0.0 };
            if w.driven {
                t_drive += 40.0 * ((if w.front { avg_f } else { avg_r }) - w.omega);
            }
            let mut t_brake = brake_pedal * brake_force * w.radius * if w.front { 0.62 / n_front } else { 0.38 / n_rear };
            if handbrake && !w.front {
                t_brake += brake_force * w.radius * 0.7 / n_rear * if parked_brake { 1.5 } else { 1.0 };
            }
            if parked_brake {
                t_brake += brake_force * w.radius * 0.3;
            }
            if d > len || d < 0.0 {
                w.contact = false;
                w.load = 0.0;
                w.compression = crate::math::approach(w.compression, 0.0, h * 3.0);
                w.omega += h * t_drive / i_w;
                let db = h * t_brake / i_w;
                w.omega = if w.omega.abs() <= db { 0.0 } else { w.omega - w.omega.signum() * db };
                w.omega *= 1.0 - 0.3 * h;
                w.spin += w.omega * h;
                continue;
            }
            let x = (len - d).min(2.0 * spec_travel);
            let rate = (x - w.compression) / h;
            w.compression = x;
            let mut fs = wheel_static + k_spring * (x - spec_travel) + c_damp * rate;
            if x > 1.85 * spec_travel {
                fs += k_spring * 12.0 * (x - 1.85 * spec_travel);
            }
            let fs = fs.max(0.0);
            let n = g.normal;
            let load = fs;
            let p = anchor + down * d;
            let local_dir = if w.steer { Quat::from_yaw(-steer_angle).rotate(vec3(0.0, 0.0, -1.0)) } else { vec3(0.0, 0.0, -1.0) };
            let fw = rot.rotate(local_dir);
            let f = (fw - n * fw.dot(n)).normalize_or(fw);
            let r = f.cross(n);
            let vc = self.vel + self.ang.cross(p - com);
            let vx = vc.dot(f);
            let vy = vc.dot(r);
            let den = vx.abs().max(2.5);
            let alpha = (vy / den).atan();
            let kappa = |om: f32| (om * w.radius - vx) / den;
            let fx_at = |om: f32| tyre::forces(kappa(om), alpha, load, mu).0;
            let eps = 0.02 * den / w.radius;
            let slope = ((fx_at(w.omega + eps) - fx_at(w.omega - eps)) / (2.0 * eps)).max(0.0);
            let i_eff = i_w + h * w.radius * slope;
            let mut om = w.omega + h * (t_drive - w.radius * fx_at(w.omega)) / i_eff;
            let abs = !(handbrake && !w.front) && kappa(om) < -0.14 && vx.abs() > 2.0;
            let tb = if abs { t_brake * 0.3 } else { t_brake };
            let db = h * tb / i_eff;
            om = if om.abs() <= db { 0.0 } else { om - om.signum() * db };
            w.omega = om;
            w.spin += om * h;
            let (fx, fy) = tyre::forces(kappa(om), alpha, load, mu);
            w.slip_ratio = kappa(om);
            w.slip_angle = alpha;
            w.load = load;
            w.contact = true;
            w.contact_point = p;
            let roll = -f * (rr * load * (vx / 0.5).clamp(-1.0, 1.0));
            let fw_total = n * fs + f * fx + r * fy + roll;
            let at = p + n * lift;
            force += fw_total;
            torque += (at - com).cross(fw_total);
        }
        if self.wheels.len() < 3 {
            let lean = up.cross(Vec3::Y);
            torque += lean * (m * 60.0) - self.ang * (m * 4.0);
        }
        self.vel += force * (h / m);
        self.ang += inv_world(self.rot, self.inv_inertia, torque) * h;
        self.com += self.vel * h;
        self.rot = integrate(self.rot, self.ang, h);
    }

    fn resolve(&mut self, p: Vec3, n: Vec3, depth: f32, friction: f32, other_vehicle: bool) {
        self.com += n * depth;
        let r = p - self.com;
        let vrel = self.vel + self.ang.cross(r);
        let vn = vrel.dot(n);
        if vn >= 0.0 {
            return;
        }
        let k = self.inv_mass_at(r, n);
        let j = -(1.0 + RESTITUTION) * vn / k;
        self.apply_impulse(n * j, p);
        let vt = vrel - n * vn;
        let tl = vt.length();
        if tl > 1e-4 {
            let t = vt * (1.0 / tl);
            let kt = self.inv_mass_at(r, t);
            let jt = (tl / kt).min(friction * j);
            self.apply_impulse(t * -jt, p);
        }
        self.contacts.push(Contact { point: p, normal: n, speed: -vn, other_vehicle });
    }

    fn collide_world(&mut self, phys: &PhysicsWorld) {
        let fp = self.footprint();
        let (y0, y1) = self.y_range();
        let ymid = (y0 + y1) * 0.5;
        let mut hits: Vec<(Vec3, Vec3, f32)> = Vec::new();
        for c in &self.scratch {
            if c.y1 < y0 + 0.25 || c.y0 > y1 {
                continue;
            }
            let hit = match c.shape {
                Shape::Quad(q) => geom::sat(&fp, &q),
                Shape::Circle { center, radius } => geom::poly_circle(&fp, center, radius),
            };
            if let Some((n, depth, at)) = hit {
                hits.push((vec3(at.x, ymid.clamp(c.y0, c.y1), at.y), vec3(n.x, 0.0, n.y), depth));
            }
        }
        for (p, n, depth) in hits {
            self.resolve(p, n, depth, WALL_FRICTION, false);
        }
        let h = self.half;
        let c = self.box_center;
        let env = phys.env();
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            for y in [0.3f32.max(c.y - h.y), c.y + h.y] {
                let p = self.to_world(vec3(c.x + sx * h.x, y, c.z + sz * h.z));
                let g = env.ground_at(p.x, p.z);
                if p.y < g {
                    let n = env.normal_at(p.x, p.z);
                    self.resolve(p, n, (g - p.y) * n.y.max(0.2), 0.6, false);
                }
            }
        }
    }
}

/// Box-vs-box collision between two vehicles; wakes both when they touch.
pub fn collide_pair(a: &mut VehicleBody, b: &mut VehicleBody) {
    let (ay0, ay1) = a.y_range();
    let (by0, by1) = b.y_range();
    if ay1 < by0 || by1 < ay0 {
        return;
    }
    let Some((n2, depth, at)) = geom::sat(&a.footprint(), &b.footprint()) else { return };
    let n = vec3(n2.x, 0.0, n2.y);
    let p = vec3(at.x, (ay0.max(by0) + ay1.min(by1)) * 0.5, at.y);
    let (ma, mb) = (a.mass(), b.mass());
    let wa = mb / (ma + mb);
    a.com += n * (depth * wa);
    b.com -= n * (depth * (1.0 - wa));
    let (ra, rb) = (p - a.com, p - b.com);
    let va = a.vel + a.ang.cross(ra);
    let vb = b.vel + b.ang.cross(rb);
    let vn = (va - vb).dot(n);
    if vn >= 0.0 {
        return;
    }
    a.asleep = false;
    b.asleep = false;
    let k = a.inv_mass_at(ra, n) + b.inv_mass_at(rb, n);
    let j = -(1.0 + RESTITUTION) * vn / k;
    a.apply_impulse(n * j, p);
    b.apply_impulse(n * -j, p);
    let vt = (va - vb) - n * vn;
    let tl = vt.length();
    if tl > 1e-4 {
        let t = vt * (1.0 / tl);
        let kt = a.inv_mass_at(ra, t) + b.inv_mass_at(rb, t);
        let jt = (tl / kt).min(0.35 * j);
        a.apply_impulse(t * -jt, p);
        b.apply_impulse(t * jt, p);
    }
    a.contacts.push(Contact { point: p, normal: n, speed: -vn, other_vehicle: true });
    b.contacts.push(Contact { point: p, normal: -n, speed: -vn, other_vehicle: true });
}

#[cfg(test)]
mod tests {
    use super::super::testenv::flat_with;
    use super::*;
    use crate::mesh::Lod;
    use crate::mesh::vehicle::{Paint, VehicleModel, build_vehicle};

    fn car(model: VehicleModel) -> VehicleBody {
        let mesh = build_vehicle(model, Paint::stock(model, 1), Lod::L2);
        let mut b = VehicleBody::new(model.spec(), &mesh.wheels, mesh.bounds, vec3(0.0, 0.0, 0.0), 0.0);
        b.has_driver = true;
        b
    }

    fn drive(phys: &PhysicsWorld, b: &mut VehicleBody, c: VehicleControls, secs: f32) {
        b.controls = c;
        for _ in 0..(secs * 60.0) as usize {
            b.step(phys, 1.0 / 60.0);
        }
    }

    #[test]
    fn settles_at_ride_height_and_accelerates() {
        let phys = flat_with(Vec::new());
        let mut b = car(VehicleModel::Sedan);
        drive(&phys, &mut b, VehicleControls::default(), 2.0);
        assert!(b.origin().y.abs() < 0.06 && b.vel.length() < 0.05, "settled: {:?} {:?}", b.origin(), b.vel);
        assert!(b.wheels.iter().all(|w| w.contact));
        drive(&phys, &mut b, VehicleControls { throttle: 1.0, ..VehicleControls::default() }, 10.0);
        let kmh = b.kmh();
        assert!(kmh > 55.0 && kmh < 120.0, "0-10 s: {kmh} km/h");
        assert!(b.drivetrain.gear >= 2, "shifted up: {}", b.drivetrain.gear);
        assert!(b.origin().x.abs() < 2.0, "drove straight: {:?}", b.origin());
        b.controls = VehicleControls { brake: 1.0, ..VehicleControls::default() };
        let mut slowest = f32::MAX;
        for _ in 0..300 {
            b.step(&phys, 1.0 / 60.0);
            slowest = slowest.min(b.kmh());
        }
        assert!(slowest < 1.0, "stopped: {slowest}");
        assert!(b.drivetrain.gear == -1 && b.forward_speed() < -1.0, "holding brake reverses");
    }

    #[test]
    fn bus_is_heavier_than_a_car() {
        let phys = flat_with(Vec::new());
        let mut bus = car(VehicleModel::CityBus);
        let mut sedan = car(VehicleModel::Sedan);
        drive(&phys, &mut bus, VehicleControls::default(), 2.0);
        drive(&phys, &mut sedan, VehicleControls::default(), 2.0);
        let full = VehicleControls { throttle: 1.0, ..VehicleControls::default() };
        drive(&phys, &mut bus, full, 6.0);
        drive(&phys, &mut sedan, full, 6.0);
        assert!(bus.kmh() < sedan.kmh() * 0.9, "bus {} sedan {}", bus.kmh(), sedan.kmh());
        assert!(bus.kmh() > 15.0);
    }

    #[test]
    fn handbrake_turn_rotates_rear_drive_sedan() {
        let phys = flat_with(Vec::new());
        let mut b = car(VehicleModel::ClassicSedan);
        drive(&phys, &mut b, VehicleControls::default(), 1.5);
        b.vel = b.forward() * 16.0;
        for w in b.wheels.iter_mut() {
            w.omega = 16.0 / w.radius;
        }
        let yaw0 = b.forward();
        drive(&phys, &mut b, VehicleControls { steer: 1.0, handbrake: true, ..VehicleControls::default() }, 1.2);
        let turned = yaw0.dot(b.forward()).clamp(-1.0, 1.0).acos();
        let heading = b.vel.normalize_or(b.forward());
        let drift = heading.dot(b.forward()).clamp(-1.0, 1.0).acos();
        assert!(turned > 0.9, "rotated {turned} rad");
        assert!(drift > 0.2, "rear stepped out: slip {drift} rad");
        assert!(b.rot.up().y > 0.9, "stayed upright");
    }

    #[test]
    fn walls_stop_fast_cars_without_tunnelling() {
        let wall = Collider { shape: Shape::Quad([vec2(-20.0, -60.0), vec2(20.0, -60.0), vec2(20.0, -59.7), vec2(-20.0, -59.7)]), y0: -1.0, y1: 3.0, building: None, vehicle: None };
        let phys = flat_with(vec![wall]);
        let mut b = car(VehicleModel::Sedan);
        drive(&phys, &mut b, VehicleControls::default(), 1.0);
        b.vel = b.forward() * 56.0;
        for w in b.wheels.iter_mut() {
            w.omega = 56.0 / w.radius;
        }
        b.controls = VehicleControls::default();
        let mut hit = 0.0f32;
        for _ in 0..120 {
            b.step(&phys, 1.0 / 60.0);
            hit = b.contacts.iter().map(|c| c.speed).fold(hit, f32::max);
        }
        assert!(b.origin().z > -59.7, "stayed in front of the wall: {:?}", b.origin());
        assert!(hit > 30.0, "reported the impact: {hit}");
    }

    #[test]
    fn cars_push_each_other() {
        let phys = flat_with(Vec::new());
        let mut a = car(VehicleModel::Sedan);
        let mut b = car(VehicleModel::Hatchback);
        b.place(vec3(0.0, 0.0, -8.0), 0.0);
        b.has_driver = false;
        drive(&phys, &mut a, VehicleControls::default(), 1.0);
        drive(&phys, &mut b, VehicleControls::default(), 1.0);
        a.vel = a.forward() * 12.0;
        let mut touched = false;
        for _ in 0..90 {
            a.step(&phys, 1.0 / 60.0);
            b.step(&phys, 1.0 / 60.0);
            collide_pair(&mut a, &mut b);
            touched |= !b.contacts.is_empty();
        }
        assert!(touched && b.origin().z < -8.5, "b was shoved: {:?}", b.origin());
        assert!(geom::sat(&a.footprint(), &b.footprint()).is_none_or(|h| h.1 < 0.05));
    }
}
