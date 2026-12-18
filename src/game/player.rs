use super::Controls;
use super::vehicles::Vehicle;
use crate::anim::clips::SEATED_HIP_HEIGHT;
use crate::anim::{Bone, Clip, ClipEvent, ClipId, ClipLibrary, Pose, Skeleton, crossfade, ik, locomotion};
use crate::ffi::Gfx;
use crate::math::{Mat4, Quat, Vec2, Vec3, lerp, smoothstep, vec2, vec3, wrap_angle};
use crate::mesh::human::{HumanParams, build_human};
use crate::mesh::{Lod, SkinnedMesh};
use crate::physics::{CharacterController, MoveInput, MoveMode, PhysicsWorld, StepEvents};
use crate::render::{DrawOpts, Renderer, SkinHandle};

pub const ENTER_RADIUS: f32 = 2.5;
const WALK: f32 = 1.55;
const JOG: f32 = 3.4;
const SPRINT: f32 = 6.2;
const CROUCH: f32 = 1.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlayerState {
    OnFoot,
    ToDoor { vehicle: usize, timeout: f32 },
    Entering { vehicle: usize, t: f32 },
    Driving { vehicle: usize, leaving: bool },
    Exiting { vehicle: usize, t: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Ground,
    Crouch,
    Turn(bool),
    Air,
    Land,
    Swim,
    Enter,
    Exit,
    Sit,
}

struct Anim {
    phase: f32,
    crouch_phase: f32,
    clock: f32,
    motion: Motion,
    motion_t: f32,
    from: Option<Pose>,
    last: Pose,
    jumped: bool,
    land_speed: f32,
}

pub struct Player {
    pub ctrl: CharacterController,
    pub yaw: f32,
    pub state: PlayerState,
    pub params: HumanParams,
    pub skel: Skeleton,
    pub speed: f32,
    pub crouch: bool,
    meshes: Vec<SkinnedMesh>,
    skins: Vec<SkinHandle>,
    prev_pos: Vec3,
    prev_yaw: f32,
    turn_left: f32,
    anim: Anim,
    rows: Vec<[[f32; 4]; 3]>,
    eye: Vec3,
    root: Mat4,
}

fn event_time(c: &Clip, e: ClipEvent) -> Option<f32> {
    c.events.iter().find(|x| x.1 == e).map(|x| x.0)
}

/// Door opening 0..1 over a clip, from its DoorOpen/DoorClose events.
pub fn door_open(c: &Clip, t: f32) -> f32 {
    let open = event_time(c, ClipEvent::DoorOpen).unwrap_or(0.0);
    let close = event_time(c, ClipEvent::DoorClose).unwrap_or(c.duration);
    smoothstep(open, open + 0.4, t) * (1.0 - smoothstep(close, (close + 0.3).min(c.duration).max(close + 0.05), t))
}

/// Fraction of the clip's sideways root travel done by `t` (0..1).
fn root_progress(c: &Clip, skel: &Skeleton, t: f32) -> f32 {
    let total = c.root_motion(0.0, c.duration, skel).0.x;
    if total.abs() < 0.01 {
        return (t / c.duration.max(1e-3)).clamp(0.0, 1.0);
    }
    (c.root_motion(0.0, t, skel).0.x / total).clamp(0.0, 1.0)
}

fn seat_root(v: &Vehicle, skel: &Skeleton) -> Vec3 {
    let hip = v.body.spec.seats.iter().find(|s| s.driver).map_or(vec3(-0.36, 0.5, 0.0), |s| s.hip);
    hip - vec3(0.0, SEATED_HIP_HEIGHT * skel.translation_scale(), 0.0)
}

fn entry_local(v: &Vehicle) -> Vec3 {
    v.driver_door().and_then(|(d, _)| v.body.spec.doors.get(d)).map_or(vec3(-1.4, 0.0, 0.0), |d| d.entry)
}

impl Player {
    pub fn new(pos: Vec3, yaw: f32) -> Player {
        let params = HumanParams::protagonist();
        let meshes: Vec<SkinnedMesh> = Lod::ALL.iter().map(|&l| build_human(&params, l)).collect();
        let skel = meshes.first().map_or_else(|| crate::mesh::human::skeleton(&params), |m| m.skeleton.clone());
        let last = Pose::rest(&skel);
        Player {
            ctrl: CharacterController::new(pos),
            yaw,
            state: PlayerState::OnFoot,
            params,
            skel,
            speed: 0.0,
            crouch: false,
            meshes,
            skins: Vec::new(),
            prev_pos: pos,
            prev_yaw: yaw,
            turn_left: 0.0,
            anim: Anim { phase: 0.0, crouch_phase: 0.0, clock: 0.0, motion: Motion::Ground, motion_t: 0.0, from: None, last, jumped: false, land_speed: 0.0 },
            rows: Vec::new(),
            eye: pos,
            root: Mat4::IDENTITY,
        }
    }

    pub fn upload(&mut self, r: &mut Renderer, gfx: &Gfx) {
        if self.skins.is_empty() {
            self.skins = self.meshes.iter().filter_map(|m| r.upload_skinned(gfx, m)).collect();
        }
    }

    pub fn release(&mut self, r: &mut Renderer, gfx: &Gfx) {
        for s in self.skins.drain(..) {
            r.destroy_skinned(gfx, s);
        }
    }

    pub fn vehicle(&self) -> Option<usize> {
        match self.state {
            PlayerState::Driving { vehicle, .. } | PlayerState::Entering { vehicle, .. } | PlayerState::Exiting { vehicle, .. } => Some(vehicle),
            _ => None,
        }
    }

    pub fn driving(&self) -> Option<usize> {
        match self.state {
            PlayerState::Driving { vehicle, .. } => Some(vehicle),
            _ => None,
        }
    }

    pub fn begin_step(&mut self) {
        self.prev_pos = self.ctrl.pos;
        self.prev_yaw = self.yaw;
    }

    /// Feet position interpolated for rendering.
    pub fn render_pos(&self, alpha: f32) -> Vec3 {
        self.prev_pos.lerp(self.ctrl.pos, alpha)
    }

    /// First-person eye from the last animated pose.
    pub fn eye(&self) -> Vec3 {
        self.eye
    }

    /// Nearest vehicle whose driver door is within reach (or that the player stands right next to).
    pub fn door_in_reach(&self, vehicles: &[Vehicle]) -> Option<usize> {
        let p = self.ctrl.pos.xz();
        vehicles
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                let d = v.door_entry_world()?.xz().distance(p);
                let beside = crate::physics::geom::quad_dist(&v.body.footprint(), p).0 < 1.0;
                (d < ENTER_RADIUS || (beside && d < ENTER_RADIUS * 1.8)).then_some((i, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// Next point on the way to the driver door, walking around the body when on the far side.
    fn door_waypoint(&self, v: &Vehicle) -> Option<Vec3> {
        let e = entry_local(v);
        let p = v.body.to_local(self.ctrl.pos);
        let (hx, hz) = (v.body.half.x + 0.55, v.body.half.z + 0.7);
        let end = if p.z < v.body.box_center.z { -hz } else { hz } + v.body.box_center.z;
        let local = if p.x * e.x >= 0.0 || p.x.abs() < hx - 0.3 && (p.z - v.body.box_center.z).abs() > hz - 0.2 {
            if p.x * e.x < 0.0 { vec3(e.x.signum() * hx, 0.0, end) } else { e }
        } else if (p.z - v.body.box_center.z).abs() < hz - 0.2 {
            vec3(p.x.signum() * hx, 0.0, end)
        } else {
            vec3(e.x.signum() * hx, 0.0, end)
        };
        Some(v.body.to_world(local))
    }

    /// One fixed simulation step. `cam_yaw` orients stick input; `first_person` makes the body
    /// follow the camera.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, phys: &PhysicsWorld, vehicles: &mut [Vehicle], clips: &ClipLibrary, c: &Controls, cam_yaw: f32, first_person: bool, dt: f32) {
        self.begin_step();
        match self.state {
            PlayerState::OnFoot => {
                if c.interact
                    && let Some(v) = self.door_in_reach(vehicles)
                {
                    self.state = PlayerState::ToDoor { vehicle: v, timeout: 8.0 };
                }
                if c.crouch {
                    self.crouch = !self.crouch;
                }
                let (dir, mag) = match c.move_world {
                    Some(w) => (w.normalize_or_zero(), w.length().min(1.0)),
                    None => {
                        let m = c.move_axis;
                        let (s, co) = cam_yaw.sin_cos();
                        let fwd = vec2(-s, -co);
                        let right = vec2(co, -s);
                        let w = right * m.x + fwd * m.y;
                        (w.normalize_or_zero(), w.length().min(1.0))
                    }
                };
                self.walk(phys, dir, mag, c.sprint, c.jump, first_person, cam_yaw, dt);
            }
            PlayerState::ToDoor { vehicle, timeout } => {
                let (Some(target), Some(way)) = (vehicles.get(vehicle).and_then(Vehicle::door_entry_world), vehicles.get(vehicle).and_then(|v| self.door_waypoint(v))) else {
                    self.state = PlayerState::OnFoot;
                    return;
                };
                let d = (target.xz() - self.ctrl.pos.xz()).length();
                let to = way.xz() - self.ctrl.pos.xz();
                if d < 0.22 || timeout <= 0.0 || c.interact && timeout < 7.9 {
                    if d < 0.6 {
                        self.ctrl.pos = vec3(target.x, self.ctrl.pos.y, target.z);
                        self.ctrl.vel = Vec3::ZERO;
                        if let Some(v) = vehicles.get_mut(vehicle) {
                            v.body.asleep = false;
                            self.yaw = v.yaw();
                        }
                        self.state = PlayerState::Entering { vehicle, t: 0.0 };
                    } else {
                        self.state = PlayerState::OnFoot;
                    }
                    return;
                }
                self.state = PlayerState::ToDoor { vehicle, timeout: timeout - dt };
                if d < 1.2 {
                    let dir = (target.xz() - self.ctrl.pos.xz()).normalize_or_zero();
                    let step = (1.3 * dt).min(d);
                    let p = self.ctrl.pos.xz() + dir * step;
                    let g = phys.ground(p.x, p.y, self.ctrl.pos.y + 0.4, self.ctrl.radius);
                    self.ctrl.pos = vec3(p.x, g.height, p.y);
                    self.ctrl.vel = (dir * 1.3).extend(0.0);
                    self.speed = 1.3;
                    if let Some(v) = vehicles.get(vehicle) {
                        self.yaw = wrap_angle(self.yaw + wrap_angle(v.yaw() - self.yaw) * (1.0 - (-8.0 * dt).exp()));
                    }
                    return;
                }
                let mag = if to.length() > 1.5 { 1.0 } else { (d / 2.0).clamp(0.3, 1.0) * 0.6 };
                self.walk(phys, to.normalize_or_zero(), mag, false, false, false, cam_yaw, dt);
            }
            PlayerState::Entering { vehicle, t } => {
                let Some(v) = vehicles.get_mut(vehicle) else {
                    self.state = PlayerState::OnFoot;
                    return;
                };
                let Some(clip) = clips.get(ClipId::EnterCar) else { return };
                let t = t + dt;
                if let Some((_, part)) = v.driver_door() {
                    v.set_door(part, door_open(clip, t));
                }
                self.follow(v, root_progress(clip, &self.skel, t));
                self.state = if t >= clip.duration { PlayerState::Driving { vehicle, leaving: false } } else { PlayerState::Entering { vehicle, t } };
                if t >= clip.duration {
                    v.body.has_driver = true;
                    v.body.asleep = false;
                }
            }
            PlayerState::Driving { vehicle, leaving } => {
                let Some(v) = vehicles.get_mut(vehicle) else {
                    self.state = PlayerState::OnFoot;
                    return;
                };
                let leaving = leaving || c.interact;
                v.body.has_driver = true;
                v.body.asleep = false;
                v.body.controls = if leaving {
                    crate::physics::VehicleControls { brake: if v.body.forward_speed() > 0.3 { 1.0 } else { 0.0 }, handbrake: true, ..Default::default() }
                } else {
                    crate::physics::VehicleControls { throttle: c.throttle, brake: c.brake, steer: c.steer, handbrake: c.handbrake }
                };
                if c.headlights {
                    v.headlights = !v.headlights;
                }
                self.follow(v, 1.0);
                self.state = if leaving && v.body.kmh() < 3.0 { PlayerState::Exiting { vehicle, t: 0.0 } } else { PlayerState::Driving { vehicle, leaving } };
            }
            PlayerState::Exiting { vehicle, t } => {
                let Some(v) = vehicles.get_mut(vehicle) else {
                    self.state = PlayerState::OnFoot;
                    return;
                };
                let Some(clip) = clips.get(ClipId::ExitCar) else { return };
                let t = t + dt;
                v.body.controls = crate::physics::VehicleControls { handbrake: true, ..Default::default() };
                if let Some((_, part)) = v.driver_door() {
                    v.set_door(part, door_open(clip, t));
                }
                self.follow(v, 1.0 - root_progress(clip, &self.skel, t));
                if t >= clip.duration {
                    v.body.has_driver = false;
                    v.headlights = false;
                    let e = v.body.to_world(entry_local(v));
                    let g = phys.ground(e.x, e.z, e.y + 1.0, self.ctrl.radius);
                    self.ctrl.teleport(vec3(e.x, g.height, e.z));
                    self.prev_pos = self.ctrl.pos;
                    self.yaw = v.yaw();
                    self.state = PlayerState::OnFoot;
                } else {
                    self.state = PlayerState::Exiting { vehicle, t };
                }
            }
        }
    }

    /// Places the capsule along the path between the door and the seat (`k` = 0 door, 1 seat).
    fn follow(&mut self, v: &Vehicle, k: f32) {
        let p = entry_local(v).lerp(seat_root(v, &self.skel), k);
        self.ctrl.pos = v.body.to_world(p);
        self.ctrl.vel = v.body.vel;
        self.yaw = v.yaw();
        self.speed = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(&mut self, phys: &PhysicsWorld, dir: Vec2, mag: f32, sprint: bool, jump: bool, first_person: bool, cam_yaw: f32, dt: f32) {
        let swimming = self.ctrl.mode == MoveMode::Swimming;
        let target = if self.crouch && !swimming {
            CROUCH * mag
        } else if sprint && mag > 0.5 {
            SPRINT * mag
        } else if mag < 0.55 {
            WALK * mag / 0.55
        } else {
            lerp(WALK, JOG, (mag - 0.55) / 0.45)
        };
        let want_yaw = if first_person { cam_yaw } else if mag > 0.05 { (-dir.x).atan2(-dir.y) } else { self.yaw };
        let diff = wrap_angle(want_yaw - self.yaw);
        let grounded = self.ctrl.on_ground();
        if self.turn_left.abs() > 0.0 {
            let step = (7.0 * dt).min(self.turn_left.abs()) * self.turn_left.signum();
            self.yaw = wrap_angle(self.yaw + step);
            self.turn_left -= step;
            if self.turn_left.abs() < 1e-3 {
                self.turn_left = 0.0;
            }
        } else if !first_person && grounded && self.speed < 0.6 && mag > 0.3 && diff.abs() > 2.2 {
            self.turn_left = diff;
        } else {
            let rate = if first_person { 30.0 } else if grounded { lerp(14.0, 6.0, (self.speed / SPRINT).min(1.0)) } else { 2.0 };
            self.yaw = wrap_angle(self.yaw + diff * (1.0 - (-rate * dt).exp()));
        }
        let wish = if self.turn_left.abs() > 0.0 {
            Vec2::ZERO
        } else if first_person {
            dir * target
        } else {
            let f = vec2(-self.yaw.sin(), -self.yaw.cos());
            f * (target * f.dot(dir).max(0.0).powf(0.5))
        };
        let ev: StepEvents = self.ctrl.step(phys, &MoveInput { wish, jump, crouch: self.crouch && !swimming }, dt);
        if ev.jumped {
            self.anim.jumped = true;
        }
        if let Some(v) = ev.landed {
            self.anim.land_speed = v;
            self.anim.jumped = false;
        }
        self.crouch = self.crouch && self.ctrl.crouched;
        self.speed = self.ctrl.vel.xz().length();
    }

    fn motion(&self, clips: &ClipLibrary) -> Motion {
        match self.state {
            PlayerState::Entering { .. } => return Motion::Enter,
            PlayerState::Exiting { .. } => return Motion::Exit,
            PlayerState::Driving { .. } => return Motion::Sit,
            _ => {}
        }
        if self.ctrl.mode == MoveMode::Swimming {
            return Motion::Swim;
        }
        if self.ctrl.mode == MoveMode::Airborne && (self.ctrl.air_time > 0.15 || self.anim.jumped) {
            return Motion::Air;
        }
        let land = clips.get(ClipId::JumpLand).map_or(0.4, |c| c.duration);
        let landing = self.anim.motion == Motion::Air || (self.anim.motion == Motion::Land && self.anim.motion_t < land);
        if landing && self.anim.land_speed > 3.5 && self.speed < 3.0 {
            return Motion::Land;
        }
        if self.turn_left.abs() > 0.0 {
            return Motion::Turn(self.turn_left > 0.0);
        }
        if self.ctrl.crouched {
            return Motion::Crouch;
        }
        Motion::Ground
    }

    fn sample(&mut self, clips: &ClipLibrary, m: Motion, vehicles: &[Vehicle], dt: f32, out: &mut Pose) {
        let skel = &self.skel;
        let s_ref = self.speed / skel.translation_scale().max(0.1);
        let a = &mut self.anim;
        let t = a.motion_t;
        let get = |id: ClipId| clips.get(id);
        match m {
            Motion::Ground => {
                let walk = get(ClipId::Walk).map_or(1.4, |c| c.speed).max(0.1);
                let mut idle = Pose::rest(skel);
                if let Some(c) = get(ClipId::Idle) {
                    c.sample(a.clock, skel, true, &mut idle);
                }
                if s_ref < 0.05 {
                    *out = idle;
                    return;
                }
                let w = (s_ref / walk).min(1.0);
                let dur = locomotion(clips, &ClipId::LOCOMOTION, s_ref.max(walk), a.phase, skel, out);
                a.phase = (a.phase + dt / dur.max(0.1) * w).fract();
                if w < 1.0 {
                    idle.blend(out, w, None);
                    *out = idle;
                }
            }
            Motion::Crouch => {
                let cw = get(ClipId::CrouchWalk);
                let speed = cw.map_or(1.0, |c| c.speed).max(0.1);
                let w = (s_ref / speed).min(1.0);
                if let Some(c) = get(ClipId::CrouchIdle) {
                    c.sample(a.clock, skel, true, out);
                }
                if let Some(c) = cw
                    && w > 0.01
                {
                    let mut p = Pose::rest(skel);
                    c.sample(a.crouch_phase * c.duration, skel, true, &mut p);
                    a.crouch_phase = (a.crouch_phase + dt / c.duration.max(0.1) * (s_ref / speed).max(0.3)).fract();
                    out.blend(&p, w, None);
                }
            }
            Motion::Turn(left) => {
                if let Some(c) = get(if left { ClipId::TurnLeft } else { ClipId::TurnRight }) {
                    c.sample(t.min(c.duration * 0.6), skel, true, out);
                }
            }
            Motion::Air => {
                let start = get(ClipId::JumpStart);
                match start {
                    Some(c) if a.jumped && t < c.duration => c.sample(t, skel, true, out),
                    _ => {
                        let id = if self.ctrl.vel.y > -4.0 { ClipId::JumpAir } else { ClipId::Fall };
                        if let Some(c) = get(id) {
                            c.sample(a.clock, skel, true, out);
                        }
                    }
                }
            }
            Motion::Land => {
                if let Some(c) = get(ClipId::JumpLand) {
                    c.sample(t, skel, true, out);
                }
            }
            Motion::Swim => {
                let dur = locomotion(clips, &ClipId::LOCOMOTION, get(ClipId::Walk).map_or(1.4, |c| c.speed), a.phase, skel, out);
                a.phase = (a.phase + dt / dur.max(0.1) * 0.6).fract();
                out.rotate_local(Bone::UpperArmL, Quat::from_axis_angle(Vec3::X, -1.2));
                out.rotate_local(Bone::UpperArmR, Quat::from_axis_angle(Vec3::X, -1.2));
            }
            Motion::Enter | Motion::Exit => {
                let (id, st) = match self.state {
                    PlayerState::Entering { t, .. } => (ClipId::EnterCar, t),
                    PlayerState::Exiting { t, .. } => (ClipId::ExitCar, t),
                    _ => (ClipId::SitDrive, 0.0),
                };
                if let Some(c) = get(id) {
                    c.sample(st, skel, true, out);
                }
            }
            Motion::Sit => {
                if let Some(c) = get(ClipId::SitDrive) {
                    c.sample(a.clock, skel, true, out);
                }
                let steer = match self.state {
                    PlayerState::Driving { vehicle, .. } => vehicles.get(vehicle).map_or(0.0, |v| v.body.steer_angle / v.body.spec.steer_lock.max(0.1)),
                    _ => 0.0,
                };
                let id = if steer > 0.0 { ClipId::SteerRight } else { ClipId::SteerLeft };
                if let Some(c) = get(id) {
                    let mut p = Pose::rest(skel);
                    c.sample(0.0, skel, true, &mut p);
                    out.blend(&p, steer.abs().min(1.0), None);
                }
            }
        }
    }

    /// Animates and skins the character for this frame; returns the root transform.
    #[allow(clippy::too_many_arguments)]
    pub fn animate(&mut self, clips: &ClipLibrary, phys: &PhysicsWorld, vehicles: &[Vehicle], dt: f32, alpha: f32, look_at: Option<Vec3>, hide_head: bool) -> Mat4 {
        let m = self.motion(clips);
        if m != self.anim.motion {
            self.anim.from = Some(self.anim.last.clone());
            self.anim.motion = m;
            self.anim.motion_t = 0.0;
        } else {
            self.anim.motion_t += dt;
        }
        self.anim.clock += dt;
        let mut pose = Pose::rest(&self.skel);
        self.sample(clips, m, vehicles, dt, &mut pose);
        let fade = match m {
            Motion::Enter | Motion::Exit => 0.12,
            Motion::Land | Motion::Air => 0.1,
            _ => 0.22,
        };
        if let Some(from) = &self.anim.from {
            let w = crossfade(self.anim.motion_t, fade);
            if w >= 1.0 {
                self.anim.from = None;
            } else {
                let mut p = from.clone();
                p.blend(&pose, w, None);
                pose = p;
            }
        }
        pose.apply_twist(&self.skel);

        let veh = self.vehicle().and_then(|i| vehicles.get(i));
        let root = match (self.state, veh) {
            (PlayerState::OnFoot | PlayerState::ToDoor { .. }, _) | (_, None) => {
                let p = self.render_pos(alpha);
                let yaw = self.prev_yaw + wrap_angle(self.yaw - self.prev_yaw) * alpha;
                let mut m = Mat4::from_trs(p, Quat::from_yaw(yaw), Vec3::ONE);
                if self.ctrl.mode == MoveMode::Swimming {
                    let hip = self.skel.joint(Bone::Pelvis);
                    m = m * Mat4::translation(hip) * Mat4::from_quat(Quat::from_axis_angle(Vec3::X, -1.25)) * Mat4::translation(-hip);
                }
                m
            }
            (state, Some(v)) => {
                let k = match state {
                    PlayerState::Entering { t, .. } => clips.get(ClipId::EnterCar).map_or(1.0, |c| root_progress(c, &self.skel, t)),
                    PlayerState::Exiting { t, .. } => clips.get(ClipId::ExitCar).map_or(0.0, |c| 1.0 - root_progress(c, &self.skel, t)),
                    _ => 1.0,
                };
                let yaw_off = match state {
                    PlayerState::Entering { t, .. } => clips.get(ClipId::EnterCar).map_or(0.0, |c| c.root_motion(0.0, t, &self.skel).1),
                    PlayerState::Exiting { t, .. } => clips.get(ClipId::ExitCar).map_or(0.0, |c| c.root_motion(0.0, t, &self.skel).1),
                    _ => 0.0,
                };
                let local = entry_local(v).lerp(seat_root(v, &self.skel), k);
                v.render_transform(alpha) * Mat4::translation(local) * Mat4::from_quat(Quat::from_yaw(yaw_off))
            }
        };
        let inv = root.inverse_affine();

        let grounded = matches!(m, Motion::Ground | Motion::Crouch | Motion::Turn(_) | Motion::Land) && self.ctrl.on_ground();
        if grounded {
            let model = pose.model(&self.skel);
            let ry = root.transform_point(Vec3::ZERO).y;
            let mut g = [0.0f32; 2];
            let mut n = [Vec3::Y; 2];
            for (k, b) in [Bone::FootL, Bone::FootR].into_iter().enumerate() {
                let a = model.get(b.index()).map_or(Vec3::ZERO, |x| x.t);
                let w = root.transform_point(a);
                let gr = phys.ground(w.x, w.z, ry + 0.6, 0.05);
                if let (Some(gs), Some(ns)) = (g.get_mut(k), n.get_mut(k)) {
                    *gs = gr.height - ry;
                    *ns = inv.transform_vector(gr.normal).normalize_or(Vec3::Y);
                }
            }
            ik::ground_feet(&mut pose, &self.skel, g, n);
        }
        if let Some(target) = look_at
            && matches!(m, Motion::Ground | Motion::Crouch | Motion::Sit)
        {
            let local = inv.transform_point(target);
            let fwd = vec3(0.0, 0.0, -1.0);
            let w = if local.normalize_or(fwd).dot(fwd) > -0.2 { 0.75 } else { 0.0 };
            if w > 0.0 {
                ik::look_at(&mut pose, &self.skel, local, w);
            }
        }
        if m == Motion::Sit
            && let Some(v) = veh
            && let Some(sw) = v.mesh.parts.iter().find(|p| p.kind == crate::mesh::vehicle::PartKind::SteeringWheel)
        {
            let seat = seat_root(v, &self.skel);
            let axis = sw.axis.normalize_or(Vec3::Z);
            let up = axis.cross(Vec3::X).normalize_or(Vec3::Y);
            let spin = Quat::from_axis_angle(axis, v.body.steer_angle * 8.0);
            for left in [true, false] {
                let sx = if left { -1.0 } else { 1.0 };
                let rim = (Vec3::X * (sx * 0.19 * 0.87) + up * (0.19 * 0.5)) + axis * 0.02;
                let target = sw.pivot + spin.rotate(rim) - seat;
                ik::reach(&mut pose, &self.skel, left, target, 0.9);
            }
        }
        let model = pose.model(&self.skel);
        if let Some(h) = model.get(Bone::Head.index()) {
            self.eye = root.transform_point(h.point(vec3(0.0, 0.07, -0.1)));
        }
        pose.skin_rows(&self.skel, &mut self.rows);
        if hide_head {
            for b in [Bone::Head, Bone::Jaw] {
                let p = model.get(Bone::Neck.index()).map_or(Vec3::ZERO, |x| x.t);
                if let Some(r) = self.rows.get_mut(b.index()) {
                    *r = [[0.0, 0.0, 0.0, p.x], [0.0, 0.0, 0.0, p.y], [0.0, 0.0, 0.0, p.z]];
                }
            }
        }
        self.anim.last = pose;
        self.root = root;
        root
    }

    pub fn draw(&self, r: &mut Renderer, first_person: bool) {
        let c = self.root.transform_point(vec3(0.0, 0.9, 0.0));
        let lod = if first_person { Lod::L0 } else { r.lod(c, 1.0) };
        let Some(&skin) = self.skins.get(lod.index()).or(self.skins.first()) else { return };
        r.draw_character(skin, &self.root, &self.rows, &DrawOpts::default());
    }
}
