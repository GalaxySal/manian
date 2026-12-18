use crate::math::{PI, Quat, Vec2, Vec3, damp, vec3, wrap_angle};
use crate::physics::PhysicsWorld;
use crate::render::Camera;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Third,
    First,
}

/// What the camera follows this frame (already interpolated for rendering).
#[derive(Clone, Copy, Debug)]
pub enum Focus {
    OnFoot { pivot: Vec3, eye: Vec3 },
    Vehicle { id: u32, origin: Vec3, rot: Quat, eye: Vec3, length: f32, height: f32, kmh: f32 },
}

pub struct CameraRig {
    pub view: View,
    pub yaw: f32,
    pub pitch: f32,
    /// Look offset relative to the vehicle in first person.
    pub seat_yaw: f32,
    pub seat_pitch: f32,
    pos: Option<Vec3>,
    dist: f32,
    fov_extra: f32,
    idle: f32,
}

const CAM_RADIUS: f32 = 0.22;

pub fn yaw_of(f: Vec3) -> f32 {
    (-f.x).atan2(-f.z)
}

impl CameraRig {
    pub fn new(view: View, yaw: f32) -> CameraRig {
        CameraRig { view, yaw, pitch: -0.12, seat_yaw: 0.0, seat_pitch: 0.0, pos: None, dist: 3.0, fov_extra: 0.0, idle: 10.0 }
    }

    pub fn toggle(&mut self) {
        self.view = if self.view == View::Third { View::First } else { View::Third };
        self.pos = None;
    }

    /// Applies look input (radians), then places the camera. `look_behind` turns a chase view around.
    pub fn update(&mut self, phys: &PhysicsWorld, focus: Focus, look: Vec2, look_behind: bool, dt: f32, fov_deg: f32) -> Camera {
        let looking = look.x.abs() + look.y.abs() > 1e-5;
        self.idle = if looking { 0.0 } else { self.idle + dt };
        match focus {
            Focus::OnFoot { pivot, eye } => {
                self.yaw = wrap_angle(self.yaw + look.x);
                let lim = if self.view == View::First { 1.45 } else { 1.2 };
                self.pitch = (self.pitch + look.y).clamp(-lim, if self.view == View::First { 1.45 } else { 0.95 });
                self.fov_extra = damp(self.fov_extra, 0.0, 4.0, dt);
                if self.view == View::First {
                    self.pos = None;
                    let mut c = Camera::yaw_pitch(eye, self.yaw, self.pitch, fov_deg);
                    c.near = 0.08;
                    return c;
                }
                let rot = Quat::from_euler_yxz(self.yaw, self.pitch, 0.0);
                let shoulder = pivot + rot.right() * 0.42;
                let want = 3.1;
                let back = -rot.forward();
                let (start, allowed) = self.clear_distance(phys, pivot, shoulder, back, want, None);
                self.dist = if allowed < self.dist { allowed } else { damp(self.dist, allowed, 3.0, dt) };
                let target = start + back * self.dist;
                let p = match self.pos {
                    Some(p) if p.distance(target) < 3.0 => p.lerp(target, 1.0 - (-25.0 * dt).exp()),
                    _ => target,
                };
                let p = if self.dist < allowed + 0.01 { p } else { target };
                self.pos = Some(p);
                Camera::yaw_pitch(p, self.yaw, self.pitch, fov_deg)
            }
            Focus::Vehicle { id, origin, rot, eye, length, height, kmh } => {
                let heading = yaw_of(rot.forward());
                if self.view == View::First {
                    self.seat_yaw = (self.seat_yaw + look.x).clamp(-2.2, 2.2);
                    self.seat_pitch = (self.seat_pitch + look.y).clamp(-0.9, 0.7);
                    if self.idle > 1.5 {
                        self.seat_yaw = damp(self.seat_yaw, 0.0, 3.0, dt);
                        self.seat_pitch = damp(self.seat_pitch, 0.0, 3.0, dt);
                    }
                    let behind = if look_behind { PI * 0.85 } else { 0.0 };
                    let q = rot * Quat::from_euler_yxz(self.seat_yaw + behind, self.seat_pitch, 0.0);
                    self.yaw = heading;
                    self.pos = None;
                    self.fov_extra = damp(self.fov_extra, (kmh * 0.04).min(8.0), 2.0, dt);
                    return Camera { pos: eye, rot: q, fov_y: (fov_deg + self.fov_extra).to_radians(), near: 0.08, ..Camera::yaw_pitch(eye, 0.0, 0.0, fov_deg) };
                }
                self.yaw = wrap_angle(self.yaw + look.x);
                self.pitch = (self.pitch + look.y).clamp(-1.1, 0.6);
                if self.idle > 1.2 && kmh > 5.0 {
                    let d = wrap_angle(heading - self.yaw);
                    self.yaw = wrap_angle(self.yaw + d * (1.0 - (-2.2 * dt).exp()));
                    self.pitch = damp(self.pitch, -0.14, 1.5, dt);
                }
                let yaw = if look_behind { self.yaw + PI } else { self.yaw };
                let pitch = if look_behind { -0.12 } else { self.pitch };
                self.fov_extra = damp(self.fov_extra, (kmh * 0.06).min(14.0), 1.5, dt);
                let want = length * 0.62 + 3.4 + (kmh * 0.012).min(2.5);
                let pivot = origin + rot.up() * (height * 0.8 + 0.35);
                let q = Quat::from_euler_yxz(yaw, pitch, 0.0);
                let back = -q.forward();
                let (start, allowed) = self.clear_distance(phys, pivot, pivot, back, want, Some(id));
                self.dist = if allowed < self.dist { allowed } else { damp(self.dist, allowed, 2.0, dt) };
                let p = start + back * self.dist + vec3(0.0, 0.25, 0.0);
                self.pos = Some(p);
                Camera::yaw_pitch(p, yaw, pitch, fov_deg + self.fov_extra)
            }
        }
    }

    /// Where the boom starts (the shoulder, or the pivot when the shoulder is blocked) and how
    /// far back the camera can sit from there without clipping.
    fn clear_distance(&self, phys: &PhysicsWorld, pivot: Vec3, from: Vec3, back: Vec3, want: f32, ignore: Option<u32>) -> (Vec3, f32) {
        let side = from - pivot;
        let sl = side.length();
        let start = if sl > 1e-3 && phys.sphere_cast_ex(pivot, side * (1.0 / sl), sl, CAM_RADIUS, ignore).is_some() { pivot } else { from };
        match phys.sphere_cast_ex(start, back, want, CAM_RADIUS, ignore) {
            Some(h) => (start, (h.t - 0.08).max(0.3)),
            None => (start, want),
        }
    }
}
