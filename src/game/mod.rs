//! Gameplay: the player, vehicles, cameras, clock and weather on top of `physics` and `world`.
//!
//! Hooks for other systems:
//! - `Game::spawn_vehicle` adds a vehicle; `Game::vehicles` holds them (index = handle).
//! - `Game::phys` answers ray/sphere/capsule casts and ground queries.
//! - `Game::player` exposes state (`PlayerState`), position and the driven vehicle.
//! - `Game::camera` (view mode, yaw/pitch) and `Game::last_camera`.
//! - `Game::clock` / `Game::weather` drive `Game::environment`.

pub mod camera;
pub mod clock;
pub mod player;
pub mod vehicles;

use crate::anim::ClipLibrary;
use crate::ffi::Gfx;
use crate::input::{Action, Input};
use crate::math::{Vec2, Vec3, vec2, vec3};
use crate::mesh::vehicle::VehicleModel;
use crate::noise::Rng;
use crate::physics::{PhysicsWorld, Shape, geom, vehicle::collide_pair};
use crate::render::{Camera, DrawOpts, Environment, Renderer, VehicleDraw};
use crate::settings::Settings;
use crate::world::buildings::PoiKind;
use crate::world::roads::RoadClass;
use crate::world::{World, names};
use camera::{CameraRig, Focus, View};
use clock::{GameClock, Weather, WeatherKind};
use player::{Player, PlayerState};
use std::sync::Arc;
use vehicles::{PARKED_MODELS, Vehicle, kerb_slot, parking_slots};

/// Player intent for one frame. Edge flags (`jump`, `interact`, ...) are true on the frame the
/// button went down; `look` is in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// Stick/keys relative to the camera: x right, y forward, -1..1.
    pub move_axis: Vec2,
    /// Scripted world-space movement (x, z) with magnitude 0..1; overrides `move_axis`.
    pub move_world: Option<Vec2>,
    pub sprint: bool,
    pub jump: bool,
    pub crouch: bool,
    pub interact: bool,
    pub toggle_camera: bool,
    pub headlights: bool,
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
    pub look_behind: bool,
    pub look: Vec2,
}

impl Controls {
    pub fn from_input(i: &Input, s: &Settings, dt: f32) -> Controls {
        let sens = 0.0022 * s.mouse_sensitivity;
        let pad = s.pad_sensitivity * dt;
        let inv = if s.invert_y { -1.0 } else { 1.0 };
        Controls {
            move_axis: vec2(i.axis(Action::MoveLeft, Action::MoveRight), i.axis(Action::MoveBack, Action::MoveForward)),
            move_world: None,
            sprint: i.held(Action::Sprint),
            jump: i.pressed(Action::Jump),
            crouch: i.pressed(Action::Crouch),
            interact: i.pressed(Action::Interact),
            toggle_camera: i.pressed(Action::ToggleCamera),
            headlights: i.pressed(Action::Headlights),
            throttle: i.value(Action::Accelerate),
            brake: i.value(Action::Brake),
            steer: i.axis(Action::SteerLeft, Action::SteerRight),
            handbrake: i.held(Action::Handbrake),
            look_behind: i.held(Action::LookBehind),
            look: vec2(-i.mouse_delta.0 * sens - i.look_pad.0 * 2.8 * pad, (-i.mouse_delta.1 * sens + i.look_pad.1 * 2.0 * pad) * inv),
        }
    }

    /// Keeps edge flags from `self` that no simulation step has consumed yet.
    pub fn carry_edges(&mut self, older: &Controls) {
        self.jump |= older.jump;
        self.crouch |= older.crouch;
        self.interact |= older.interact;
        self.toggle_camera |= older.toggle_camera;
        self.headlights |= older.headlights;
    }

    pub fn clear_edges(&mut self) {
        self.jump = false;
        self.crouch = false;
        self.interact = false;
        self.toggle_camera = false;
        self.headlights = false;
    }
}

/// Where the game starts: deterministic for a world.
#[derive(Clone, Debug, PartialEq)]
pub struct SpawnPlan {
    pub player: Vec3,
    pub player_yaw: f32,
    pub car: (VehicleModel, u32, Vec3, f32),
    pub parked: Vec<(VehicleModel, u32, Vec3, f32)>,
}

fn yaw_to(d: Vec2) -> f32 {
    (-d.x).atan2(-d.y)
}

pub fn plan_spawn(world: &World) -> SpawnPlan {
    let city = world.plan.cities.iter().find(|c| c.name == names::PORT_CITY).or(world.plan.cities.first());
    let center = city.map_or(vec2(crate::world::MAP * 0.5, crate::world::MAP * 0.5), |c| c.center);
    let in_city = |p: Vec3| world.city_at(p.x, p.z).is_some_and(|c| c.name == names::PORT_CITY);
    let safe = world
        .pois
        .iter()
        .filter(|p| p.kind == PoiKind::Safehouse)
        .min_by(|a, b| {
            let k = |p: &crate::world::buildings::Poi| (!in_city(p.pos), p.pos.xz().distance(center));
            let (ka, kb) = (k(a), k(b));
            ka.0.cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
        });
    let door = safe.map_or(center.extend(0.0), |p| p.pos);
    let bc = safe.and_then(|p| p.building).and_then(|b| world.building(b)).map_or(door.xz() - vec2(1.0, 0.0), |b| b.center());
    let out = (door.xz() - bc).normalize_or(vec2(1.0, 0.0));
    let start = door.xz() + out * 1.6;
    let mut player = vec3(start.x, world.ground_at(start.x, start.y), start.y);
    let drivable = |e: &crate::world::roads::RoadEdge| e.class.drivable() && e.class != RoadClass::Motorway && e.length > 20.0;
    let seed = u64::from(world.seed);
    let mut rng = Rng::new(seed ^ 0x5EED);
    let hit = world.roads.nearest(start, 150.0, &drivable);
    let car = hit.and_then(|h| {
        let e = world.roads.edges.get(h.edge as usize)?;
        let mut s = 0.0;
        for (i, w) in e.pts.windows(2).enumerate() {
            let [a, b] = w else { continue };
            let l = a.xz().distance(b.xz());
            if i as u32 == h.seg {
                s += l * h.t;
                break;
            }
            s += l;
        }
        let seg = world.roads.seg(h.edge, h.seg)?;
        let d = (seg.1.xz() - seg.0.xz()).normalize_or(vec2(1.0, 0.0));
        let right = (start - h.point.xz()).dot(d.perp()) > 0.0;
        let along = if s + 4.0 < e.length - 6.0 { s + 4.0 } else { (s - 4.0).max(6.0) };
        kerb_slot(e, along, right)
    });
    let (car_pos, car_yaw) = car.unwrap_or((player + vec3(4.0, 0.0, 0.0), 0.0));
    let car_pos = vec3(car_pos.x, world.ground_at(car_pos.x, car_pos.z), car_pos.z);
    if car.is_none() {
        player = vec3(start.x, world.ground_at(start.x, start.y), start.y);
    }
    let player_yaw = yaw_to(car_pos.xz() - player.xz());
    let hero = (VehicleModel::ClassicSedan, rng.next_u32(), car_pos, car_yaw);
    let parked = parking_slots(&world.roads.edges, start, 220.0, 14, seed, 9.0)
        .into_iter()
        .filter(|s| s.pos.xz().distance(car_pos.xz()) > 9.0 && s.pos.xz().distance(start) > 6.0)
        .take(8)
        .map(|s| {
            let m = PARKED_MODELS.get(rng.index(PARKED_MODELS.len())).copied().unwrap_or(VehicleModel::Sedan);
            (m, rng.next_u32(), vec3(s.pos.x, world.ground_at(s.pos.x, s.pos.z), s.pos.z), s.yaw)
        })
        .collect();
    SpawnPlan { player, player_yaw, car: hero, parked }
}

pub struct Game {
    pub world: Arc<World>,
    pub phys: PhysicsWorld,
    pub player: Player,
    pub vehicles: Vec<Vehicle>,
    pub camera: CameraRig,
    pub clock: GameClock,
    pub weather: Weather,
    pub clips: ClipLibrary,
    pub time: f64,
    pub last_camera: Option<Camera>,
    next_id: u32,
    drops: Vec<f32>,
}

const SIM_RADIUS: f32 = 450.0;

impl Game {
    pub fn new(world: Arc<World>, first_person: bool) -> Game {
        let plan = plan_spawn(&world);
        let mut phys = PhysicsWorld::new(world.clone());
        phys.load_now(plan.player);
        let view = if first_person { View::First } else { View::Third };
        let mut g = Game {
            phys,
            player: Player::new(plan.player, plan.player_yaw),
            vehicles: Vec::new(),
            camera: CameraRig::new(view, plan.player_yaw),
            clock: GameClock::new(0, 17.5),
            weather: Weather::new(u64::from(world.seed), WeatherKind::Clear),
            clips: ClipLibrary::build(),
            time: 0.0,
            last_camera: None,
            next_id: 1,
            drops: Vec::new(),
            world,
        };
        let (m, seed, p, yaw) = plan.car;
        g.spawn_vehicle(m, seed, p, yaw);
        for (m, seed, p, yaw) in plan.parked {
            g.spawn_vehicle(m, seed, p, yaw);
        }
        g.settle();
        g
    }

    /// Adds a vehicle if its footprint is clear of static geometry; returns its index.
    pub fn spawn_vehicle(&mut self, model: VehicleModel, paint_seed: u32, origin: Vec3, yaw: f32) -> Option<usize> {
        let v = Vehicle::new(self.next_id, model, paint_seed, origin, yaw);
        let fp = v.body.footprint();
        let (y0, y1) = v.body.y_range();
        let (lo, hi) = fp.iter().fold((vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN)), |(lo, hi), p| (vec2(lo.x.min(p.x), lo.y.min(p.y)), vec2(hi.x.max(p.x), hi.y.max(p.y))));
        let mut cs = Vec::new();
        self.phys.query(lo, hi, y0 + 0.3, y1, &mut cs);
        let blocked = cs.iter().any(|c| match c.shape {
            Shape::Quad(q) => geom::sat(&fp, &q).is_some(),
            Shape::Circle { center, radius } => geom::poly_circle(&fp, center, radius).is_some(),
        });
        if blocked {
            return None;
        }
        self.next_id += 1;
        self.vehicles.push(v);
        Some(self.vehicles.len() - 1)
    }

    /// Lets freshly spawned vehicles sink onto their suspension, then sleep.
    fn settle(&mut self) {
        for _ in 0..200 {
            for v in self.vehicles.iter_mut() {
                v.begin_step();
                v.step(&self.phys, 1.0 / 60.0);
            }
        }
    }

    pub fn environment(&self) -> Environment {
        self.weather.environment(self.clock.hours())
    }

    pub fn focus(&self) -> Vec3 {
        self.player.ctrl.pos
    }

    /// One fixed simulation step.
    pub fn step(&mut self, c: &Controls, dt: f32) {
        self.time += f64::from(dt);
        self.clock.advance(dt);
        self.weather.advance(dt * self.clock.rate);
        let wet = self.environment().rain;
        self.phys.update(self.player.ctrl.pos);
        let riding = self.player.vehicle();
        self.phys.dynamic.clear();
        for (i, v) in self.vehicles.iter().enumerate() {
            if Some(i) != riding {
                self.phys.dynamic.push(v.body.collider(v.id));
            }
        }
        if c.toggle_camera {
            self.camera.toggle();
        }
        let fp = self.camera.view == View::First;
        for v in self.vehicles.iter_mut() {
            v.begin_step();
        }
        self.player.step(&self.phys, &mut self.vehicles, &self.clips, c, self.camera.yaw, fp, dt);
        self.phys.dynamic.clear();
        let focus = self.player.ctrl.pos;
        for v in self.vehicles.iter_mut() {
            v.body.wet = wet;
            if v.body.origin().distance(focus) < SIM_RADIUS {
                v.step(&self.phys, dt);
            }
        }
        let n = self.vehicles.len();
        for i in 0..n {
            let (head, tail) = self.vehicles.split_at_mut(i + 1);
            let Some(a) = head.last_mut() else { continue };
            for b in tail.iter_mut() {
                if a.body.asleep && b.body.asleep {
                    continue;
                }
                if a.body.com.distance(b.body.com) < (a.body.spec.length + b.body.spec.length) * 0.6 {
                    collide_pair(&mut a.body, &mut b.body);
                }
            }
        }
        for v in self.vehicles.iter_mut() {
            v.take_damage();
        }
    }

    /// Per-frame animation and camera. `alpha` interpolates between the last two steps.
    pub fn frame(&mut self, c: &Controls, dt: f32, alpha: f32, fov_deg: f32) -> Camera {
        let fp = self.camera.view == View::First;
        let look = self.last_camera.map(|k| k.pos + k.forward() * 25.0);
        self.phys.dynamic.clear();
        let riding = self.player.vehicle();
        for (i, v) in self.vehicles.iter().enumerate() {
            if Some(i) != riding {
                self.phys.dynamic.push(v.body.collider(v.id));
            }
        }
        let root = self.player.animate(&self.clips, &self.phys, &self.vehicles, dt, alpha, if fp { None } else { look }, fp);
        let focus = match (self.player.state, self.player.vehicle().and_then(|i| self.vehicles.get(i))) {
            (PlayerState::Driving { .. }, Some(v)) | (PlayerState::Entering { .. } | PlayerState::Exiting { .. }, Some(v)) if !fp || matches!(self.player.state, PlayerState::Driving { .. }) => {
                let m = v.render_transform(alpha);
                let eye_local = v.body.spec.seats.iter().find(|s| s.driver).map_or(vec3(-0.36, 1.2, 0.0), |s| s.eye);
                Focus::Vehicle {
                    id: v.id,
                    origin: m.transform_point(Vec3::ZERO),
                    rot: v.body.rot,
                    eye: m.transform_point(eye_local),
                    length: v.body.spec.length,
                    height: v.body.spec.height,
                    kmh: v.body.kmh(),
                }
            }
            _ => {
                let base = root.transform_point(Vec3::ZERO);
                let h = if self.player.ctrl.crouched { 1.05 } else { 1.55 };
                Focus::OnFoot { pivot: base + vec3(0.0, h, 0.0), eye: self.player.eye() }
            }
        };
        let cam = self.camera.update(&self.phys, focus, c.look, c.look_behind, dt, fov_deg);
        self.last_camera = Some(cam);
        cam
    }

    /// Uploads new or damaged meshes and submits the player and vehicles.
    pub fn draw(&mut self, r: &mut Renderer, gfx: &Gfx, alpha: f32, night: bool) {
        self.player.upload(r, gfx);
        for v in self.vehicles.iter_mut() {
            if v.wants_upload() {
                if let Some(h) = v.gpu.take() {
                    r.destroy_vehicle(gfx, h);
                }
                v.gpu = r.upload_vehicle(gfx, &v.mesh);
            }
        }
        let fp = self.camera.view == View::First;
        let cam = self.last_camera.map_or(self.player.ctrl.pos, |c| c.pos);
        for v in &self.vehicles {
            let Some(h) = v.gpu else { continue };
            v.body.wheel_drops(&mut self.drops);
            let world = v.render_transform(alpha);
            let near = world.transform_point(Vec3::ZERO).distance(cam) < 90.0;
            let d = VehicleDraw { world, part_angles: &v.part_angles, wheel_spin: v.body.wheel_spin(), steer: v.body.steer_angle, wheel_drop: &self.drops, lights: v.lights(night), cast_lights: near };
            r.draw_vehicle(h, &d, &DrawOpts::default());
        }
        self.player.draw(r, fp);
    }

    pub fn release(&mut self, r: &mut Renderer, gfx: &Gfx) {
        self.player.release(r, gfx);
        for v in self.vehicles.iter_mut() {
            if let Some(h) = v.gpu.take() {
                r.destroy_vehicle(gfx, h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_is_deterministic_and_in_selvara() {
        let world = World::generate(1);
        let a = plan_spawn(&world);
        let b = plan_spawn(&world);
        assert_eq!(a, b);
        let city = world.city_at(a.player.x, a.player.z).map(|c| c.name);
        assert_eq!(city, Some(names::PORT_CITY));
        assert!(a.car.2.distance(a.player) < 25.0, "car parked next to the safehouse: {:?} vs {:?}", a.car.2, a.player);
        assert!(a.parked.len() >= 4, "{}", a.parked.len());
        let game = Game::new(Arc::new(world), false);
        assert!(game.vehicles.len() >= 4);
        for v in &game.vehicles {
            assert!(v.body.asleep && v.body.rot.up().y > 0.98, "{:?} at {:?}: asleep {} up {:?} vel {:?}", v.model, v.body.origin(), v.body.asleep, v.body.rot.up(), v.body.vel);
        }
    }
}
