use super::{Collider, GRAVITY, PhysicsWorld};
use crate::math::{Vec2, Vec3, vec2, vec3};

pub const MAX_SLOPE_DEG: f32 = 40.0;
pub const STEP_HEIGHT: f32 = 0.4;
const SNAP_DOWN: f32 = 0.45;
const SWIM_DEPTH: f32 = 1.35;
const WADE_DEPTH: f32 = 0.35;
const JUMP_SPEED: f32 = 4.7;
const MAX_FALL: f32 = 55.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveMode {
    Grounded,
    Airborne,
    Wading,
    Swimming,
}

/// Desired motion for one step: horizontal velocity in m/s (world space).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveInput {
    pub wish: Vec2,
    pub jump: bool,
    pub crouch: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepEvents {
    pub jumped: bool,
    /// Downward speed at touchdown.
    pub landed: Option<f32>,
    pub hit_wall: bool,
}

/// Kinematic vertical capsule: `pos` is the feet point.
#[derive(Clone, Debug)]
pub struct CharacterController {
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub stand_height: f32,
    pub crouch_height: f32,
    pub crouched: bool,
    pub mode: MoveMode,
    pub ground_normal: Vec3,
    pub water_depth: f32,
    pub air_time: f32,
    scratch: Vec<Collider>,
}

pub fn walkable(normal: Vec3) -> bool {
    normal.y >= MAX_SLOPE_DEG.to_radians().cos()
}

impl CharacterController {
    pub fn new(pos: Vec3) -> CharacterController {
        CharacterController {
            pos,
            vel: Vec3::ZERO,
            radius: 0.32,
            stand_height: 1.8,
            crouch_height: 1.2,
            crouched: false,
            mode: MoveMode::Airborne,
            ground_normal: Vec3::Y,
            water_depth: 0.0,
            air_time: 0.0,
            scratch: Vec::new(),
        }
    }

    pub fn height(&self) -> f32 {
        if self.crouched { self.crouch_height } else { self.stand_height }
    }

    pub fn on_ground(&self) -> bool {
        matches!(self.mode, MoveMode::Grounded | MoveMode::Wading)
    }

    pub fn teleport(&mut self, pos: Vec3) {
        self.pos = pos;
        self.vel = Vec3::ZERO;
        self.mode = MoveMode::Airborne;
    }

    fn blockers(&mut self, phys: &PhysicsWorld, at: Vec2, reach: f32) {
        let r = vec2(reach, reach);
        let (lo, hi) = (self.pos.y + STEP_HEIGHT, self.pos.y + self.height());
        phys.query(at - r, at + r, lo, hi, &mut self.scratch);
    }

    /// Pushes the circle at `p` out of every blocking footprint; returns the corrected point and
    /// the contact normals found.
    fn resolve(&self, mut p: Vec2, normals: &mut Vec<Vec2>) -> Vec2 {
        let feet = self.pos.y;
        for _ in 0..4 {
            let mut moved = false;
            for c in &self.scratch {
                if c.y1 <= feet + STEP_HEIGHT || c.y0 >= feet + self.height() {
                    continue;
                }
                let (d, n) = c.dist2(p);
                if d < self.radius {
                    p += n * (self.radius - d + 1e-4);
                    normals.push(n);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        p
    }

    fn crouch_blocked(&mut self, phys: &PhysicsWorld) -> bool {
        let p = self.pos.xz();
        let r = vec2(self.radius, self.radius);
        phys.query(p - r, p + r, self.pos.y + self.crouch_height, self.pos.y + self.stand_height, &mut self.scratch);
        self.scratch.iter().any(|c| c.y0 > self.pos.y + STEP_HEIGHT && c.dist2(p).0 < self.radius)
    }

    pub fn step(&mut self, phys: &PhysicsWorld, input: &MoveInput, dt: f32) -> StepEvents {
        let mut ev = StepEvents::default();
        if dt <= 0.0 {
            return ev;
        }
        if input.crouch != self.crouched && (input.crouch || !self.crouch_blocked(phys)) {
            self.crouched = input.crouch;
        }
        let here = phys.ground(self.pos.x, self.pos.z, self.pos.y + STEP_HEIGHT, self.radius);
        let level = phys.water_level(self.pos.x, self.pos.z).filter(|l| *l > here.height);
        self.water_depth = level.map_or(0.0, |l| (l - here.height).max(0.0));
        let swimming = level.is_some_and(|l| self.water_depth > SWIM_DEPTH && self.pos.y < l - SWIM_DEPTH + 0.3);

        let mut wish = input.wish;
        if self.on_ground() && self.water_depth > WADE_DEPTH {
            wish *= (1.0 - (self.water_depth - WADE_DEPTH) / (SWIM_DEPTH - WADE_DEPTH) * 0.55).clamp(0.4, 1.0);
        }
        if swimming {
            let l = wish.length();
            if l > 1.7 {
                wish *= 1.7 / l;
            }
        }
        let accel = if swimming {
            3.0
        } else if self.on_ground() {
            if wish.length_sq() > 0.01 { 22.0 } else { 28.0 }
        } else {
            3.5
        };
        let h = self.vel.xz();
        let dv = wish - h;
        let max = accel * dt;
        let dv = if dv.length() > max { dv.normalize_or_zero() * max } else { dv };
        let mut hv = h + dv;

        if self.on_ground() && !walkable(self.ground_normal) {
            let down = vec2(self.ground_normal.x, self.ground_normal.z).normalize_or_zero();
            let into = hv.dot(-down);
            if into > 0.0 {
                hv += down * into;
            }
            hv += down * (GRAVITY * (1.0 - self.ground_normal.y) * 2.0 * dt);
        }

        if swimming {
            let l = level.unwrap_or(self.pos.y);
            let target = l - SWIM_DEPTH + 0.15;
            self.vel.y = ((target - self.pos.y) * 3.0).clamp(-2.0, 1.5);
            self.mode = MoveMode::Swimming;
            self.air_time = 0.0;
        } else if self.on_ground() && input.jump && !self.crouched {
            self.vel.y = JUMP_SPEED;
            self.mode = MoveMode::Airborne;
            ev.jumped = true;
        } else if !self.on_ground() {
            self.vel.y = (self.vel.y - GRAVITY * dt).max(-MAX_FALL);
        }

        let travel = hv * dt;
        let n = ((travel.length() / (self.radius * 0.5)).ceil() as usize).clamp(1, 8);
        let mut p = self.pos.xz();
        let mut normals = Vec::new();
        self.blockers(phys, p + travel * 0.5, travel.length() * 0.5 + self.radius + 0.5);
        for _ in 0..n {
            let target = p + travel * (1.0 / n as f32);
            p = self.resolve(target, &mut normals);
        }
        for nrm in &normals {
            let into = hv.dot(*nrm);
            if into < 0.0 {
                hv -= *nrm * into;
                ev.hit_wall = true;
            }
        }

        let feet = self.pos.y;
        let limit = if self.on_ground() { feet + STEP_HEIGHT } else { feet + 0.05 };
        let mut g = phys.ground(p.x, p.y, limit, self.radius);
        if self.on_ground() && g.height > feet + STEP_HEIGHT {
            p = self.pos.xz();
            hv = Vec2::ZERO;
            g = phys.ground(p.x, p.y, limit, self.radius);
        }
        self.vel = vec3(hv.x, self.vel.y, hv.y);

        match self.mode {
            MoveMode::Swimming if swimming => {
                self.pos = vec3(p.x, (self.pos.y + self.vel.y * dt).max(g.height), p.y);
            }
            _ if self.on_ground() || (self.mode == MoveMode::Swimming && !swimming) => {
                if g.height >= feet - SNAP_DOWN || self.mode == MoveMode::Swimming {
                    self.pos = vec3(p.x, g.height, p.y);
                    self.vel.y = 0.0;
                    self.ground_normal = g.normal;
                    self.mode = if self.water_depth > WADE_DEPTH { MoveMode::Wading } else { MoveMode::Grounded };
                    self.air_time = 0.0;
                } else {
                    self.pos = vec3(p.x, feet, p.y);
                    self.mode = MoveMode::Airborne;
                }
            }
            _ => {
                let mut y = feet + self.vel.y * dt;
                if self.vel.y > 0.0 {
                    let r = vec2(self.radius, self.radius);
                    phys.query(p - r, p + r, feet + self.height(), y + self.height(), &mut self.scratch);
                    if let Some(ceil) = self.scratch.iter().filter(|c| c.y0 >= feet + self.height() - 0.05 && c.dist2(p).0 < self.radius * 0.7).map(|c| c.y0).reduce(f32::min)
                        && y + self.height() > ceil
                    {
                        y = ceil - self.height();
                        self.vel.y = 0.0;
                    }
                }
                self.air_time += dt;
                if y <= g.height && self.vel.y <= 0.0 {
                    ev.landed = Some(-self.vel.y);
                    y = g.height;
                    self.vel.y = 0.0;
                    self.ground_normal = g.normal;
                    self.mode = if self.water_depth > WADE_DEPTH { MoveMode::Wading } else { MoveMode::Grounded };
                    self.air_time = 0.0;
                }
                self.pos = vec3(p.x, y, p.y);
            }
        }
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::super::testenv::{Slope, flat_with};
    use super::super::Shape;
    use super::*;
    use std::sync::Arc;

    fn run(phys: &PhysicsWorld, c: &mut CharacterController, wish: Vec2, secs: f32) {
        let steps = (secs * 60.0) as usize;
        for _ in 0..steps {
            c.step(phys, &MoveInput { wish, ..MoveInput::default() }, 1.0 / 60.0);
        }
    }

    fn block(x0: f32, x1: f32, top: f32) -> Collider {
        Collider { shape: Shape::Quad([vec2(x0, -10.0), vec2(x1, -10.0), vec2(x1, 10.0), vec2(x0, 10.0)]), y0: -1.0, y1: top, building: None, vehicle: None }
    }

    #[test]
    fn walks_on_flat_and_lands() {
        let p = flat_with(Vec::new());
        let mut c = CharacterController::new(vec3(0.0, 2.0, 0.0));
        run(&p, &mut c, vec2(3.0, 0.0), 2.0);
        assert_eq!(c.mode, MoveMode::Grounded);
        assert!(c.pos.y.abs() < 1e-4 && c.pos.x > 4.0, "{:?}", c.pos);
    }

    #[test]
    fn climbs_steps_but_not_walls() {
        let p = flat_with(vec![block(3.0, 6.0, 0.35), block(6.0, 9.0, 0.7)]);
        let mut c = CharacterController::new(Vec3::ZERO);
        run(&p, &mut c, vec2(3.0, 0.0), 1.6);
        assert!((c.pos.y - 0.35).abs() < 1e-4, "stood on the step: {:?}", c.pos);
        run(&p, &mut c, vec2(3.0, 0.0), 1.5);
        assert!((c.pos.y - 0.7).abs() < 1e-4, "second step is 0.35 higher: {:?}", c.pos);

        let wall = flat_with(vec![block(3.0, 4.0, 3.0)]);
        let mut c = CharacterController::new(Vec3::ZERO);
        run(&wall, &mut c, vec2(3.0, 0.0), 3.0);
        assert!(c.pos.x <= 3.0 - c.radius + 0.01 && c.pos.y.abs() < 1e-4, "{:?}", c.pos);
    }

    #[test]
    fn slides_along_walls() {
        let p = flat_with(vec![block(3.0, 4.0, 3.0)]);
        let mut c = CharacterController::new(Vec3::ZERO);
        run(&p, &mut c, vec2(3.0, 3.0), 2.0);
        assert!(c.pos.x < 3.0 && c.pos.z > 4.0, "kept the tangential motion: {:?}", c.pos);
    }

    #[test]
    fn slope_limit() {
        assert!(walkable(vec3(-0.5, 1.0, 0.0).normalize_or(Vec3::Y)));
        assert!(!walkable(vec3(-1.2, 1.0, 0.0).normalize_or(Vec3::Y)));
        let gentle = PhysicsWorld::new(Arc::new(Slope(0.5)));
        let mut c = CharacterController::new(vec3(0.0, 0.5, 0.0));
        run(&gentle, &mut c, vec2(3.0, 0.0), 2.0);
        assert!(c.pos.x > 4.0 && (c.pos.y - c.pos.x * 0.5).abs() < 0.01, "walks up 27 degrees: {:?}", c.pos);
        let steep = PhysicsWorld::new(Arc::new(Slope(1.2)));
        let mut c = CharacterController::new(vec3(0.0, 0.5, 0.0));
        run(&steep, &mut c, vec2(3.0, 0.0), 2.0);
        assert!(c.pos.x < 0.5, "cannot climb 50 degrees: {:?}", c.pos);
    }

    #[test]
    fn jump_arc() {
        let p = flat_with(Vec::new());
        let mut c = CharacterController::new(Vec3::ZERO);
        run(&p, &mut c, Vec2::ZERO, 0.2);
        let ev = c.step(&p, &MoveInput { jump: true, ..MoveInput::default() }, 1.0 / 60.0);
        assert!(ev.jumped && c.mode == MoveMode::Airborne);
        let mut peak = 0.0f32;
        let mut landed = None;
        for _ in 0..120 {
            let e = c.step(&p, &MoveInput::default(), 1.0 / 60.0);
            peak = peak.max(c.pos.y);
            if e.landed.is_some() {
                landed = e.landed;
                break;
            }
        }
        assert!(peak > 1.0 && peak < 1.3, "{peak}");
        assert!(landed.is_some_and(|v| v > 4.0));
    }
}
