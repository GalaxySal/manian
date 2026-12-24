//! Kıyı Ligi, the racing game on Selim's gaming computer: one circuit, five rivals, three laps.
use crate::audio::{self, Snd};
use crate::cars::{self, Model};
use crate::desk::{Pen, WHITE, within};
use crate::ffi;
use crate::math::*;
use crate::mesh::{Mesh, Shared, shade};
use crate::phys::Car;
use crate::props;
use crate::render::{Env, Lamp, Object, Renderer, Scene};
use crate::tex;
use crate::ui::{Col, Font, fade, tr};
use std::rc::Rc;

pub const LAPS: u32 = 3;
const FIELD: usize = 6;
const PICTURE: [u32; 2] = [1280, 756];
const STEP: f32 = 4.0;
const HALF: f32 = 6.0;
const RAIL: f32 = 10.6;
/// Sections the circuit is drawn in.
const PART: usize = 18;
const TOP: f32 = 63.0;
/// Circuits of the season, up in the hills and round the docks.
pub const TRACKS: [[&str; 2]; 2] = [["Tepe Pisti", "Hill Circuit"], ["Liman Pisti", "Harbour Circuit"]];
const DOCKS: usize = 1;
/// Bends of each circuit seen from above, with their heights.
const PLANS: [&[[f32; 3]]; 2] = [
    &[
        [0.0, 0.0, 0.0],
        [0.0, 1.0, -170.0],
        [40.0, 4.0, -290.0],
        [160.0, 9.0, -335.0],
        [275.0, 12.0, -275.0],
        [285.0, 9.0, -155.0],
        [215.0, 5.0, -65.0],
        [250.0, 3.0, 40.0],
        [365.0, 5.0, 80.0],
        [425.0, 10.0, 180.0],
        [355.0, 14.0, 280.0],
        [220.0, 11.0, 275.0],
        [125.0, 6.0, 215.0],
        [40.0, 3.0, 240.0],
        [-55.0, 1.0, 225.0],
        [-60.0, 0.0, 115.0],
    ],
    &[
        [0.0, 1.0, 80.0],
        [0.0, 1.0, -60.0],
        [0.0, 1.0, -180.0],
        [45.0, 1.0, -255.0],
        [130.0, 1.4, -265.0],
        [190.0, 2.0, -215.0],
        [195.0, 2.0, -140.0],
        [250.0, 1.6, -95.0],
        [330.0, 1.0, -120.0],
        [385.0, 1.0, -70.0],
        [380.0, 1.0, 20.0],
        [320.0, 1.0, 70.0],
        [225.0, 1.0, 60.0],
        [165.0, 1.0, 105.0],
        [175.0, 1.0, 180.0],
        [130.0, 1.0, 235.0],
        [50.0, 1.0, 225.0],
        [5.0, 1.0, 170.0],
    ],
];
/// Kind and paint of every car on the grid, the player's first.
const GRID: [(usize, [f32; 3]); FIELD] = [
    (cars::COUPE, [0.78, 0.09, 0.07]),
    (cars::COUPE, [0.08, 0.2, 0.62]),
    (cars::SEDAN, [0.86, 0.86, 0.84]),
    (cars::HATCH, [0.92, 0.56, 0.08]),
    (cars::COUPE, [0.1, 0.42, 0.24]),
    (cars::HATCH, [0.12, 0.12, 0.14]),
];
const NAMES: [&str; FIELD] = ["Selim", "Tuna", "M. Aral", "Defne", "Kaan", "Ece"];

/// A point of the road: its middle, the way ahead, and how sharply it turns to the right.
#[derive(Clone, Copy, Default)]
struct Spot {
    p: V3,
    d: V3,
    k: f32,
}
struct Course {
    list: Vec<Spot>,
    step: f32,
    len: f32,
    docks: bool,
}
impl Course {
    fn new(track: usize) -> Self {
        let plan = PLANS.at(track);
        let n = plan.len() as i32;
        let at = |i: i32| plan.get(i.rem_euclid(n) as usize).map_or(V3::default(), |p| v3(p[0], p[1], p[2]));
        let curve = |i: i32, t: f32| {
            let [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
            (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t) + (b * 3.0 - a - c * 3.0 + d) * (t * t * t)) * 0.5
        };
        let fine: Vec<V3> = (0..n).flat_map(|i| (0..60).map(move |k| (i, k as f32 / 60.0))).map(|(i, t)| curve(i, t)).collect();
        let gaps: Vec<f32> = fine.iter().zip(fine.iter().cycle().skip(1)).map(|(a, b)| (*b - *a).len()).collect();
        let len: f32 = gaps.iter().sum();
        let count = (len / STEP).round() as usize;
        let step = len / count as f32;
        let (mut points, mut gone, mut next) = (Vec::with_capacity(count), 0.0, 0.0);
        for ((a, b), g) in fine.iter().zip(fine.iter().cycle().skip(1)).zip(&gaps) {
            while next < gone + g && points.len() < count {
                points.push(a.lerp(*b, (next - gone) / g));
                next += step;
            }
            gone += g;
        }
        let m = points.len();
        let p = |i: usize| points.get(i % m).copied().unwrap_or_default();
        let turn = |i: usize| {
            let (a, b) = ((p(i + 1) - p(i + m - 1)).norm(), (p(i + 2) - p(i)).norm());
            (b - a).dot(a.cross(UP).norm()) / step
        };
        let list = (0..m).map(|i| Spot { p: p(i), d: (p(i + 1) - p(i + m - 1)).norm(), k: (0..5).map(|j| turn(i + m + j - 2)).sum::<f32>() / 5.0 }).collect();
        Self { list, step, len, docks: track == DOCKS }
    }
    fn get(&self, i: usize) -> Spot {
        self.list.get(i % self.list.len().max(1)).copied().unwrap_or_default()
    }
    fn at(&self, s: f32) -> Spot {
        let f = s.rem_euclid(self.len) / self.step;
        let (a, b, t) = (self.get(f as usize), self.get(f as usize + 1), f.fract());
        Spot { p: a.p.lerp(b.p, t), d: a.d.lerp(b.d, t).norm(), k: lerp(a.k, b.k, t) }
    }
    /// Distance along the ground from the middle of the road, and its height there.
    fn off(&self, p: V2) -> (f32, f32) {
        self.list.iter().step_by(2).map(|s| ((s.p.xz() - p).len(), s.p.y)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((999.0, 0.0))
    }
}

#[derive(Clone, Copy, Default)]
struct Racer {
    /// Metres since the start line, sideways place, and heading against the road's own.
    s: f32,
    x: f32,
    a: f32,
    v: f32,
    steer: f32,
    roll: f32,
    /// How well a rival drives and the line it likes.
    skill: f32,
    line: f32,
    done: Option<f32>,
}
#[derive(Clone, Copy, Default)]
pub struct Hands {
    pub gas: f32,
    pub brake: f32,
    pub steer: f32,
    pub start: bool,
    pub again: bool,
    pub view: bool,
}
struct Ground {
    road: Vec<Shared>,
    lit: Vec<Shared>,
    land: Shared,
}
pub struct Race {
    pub track: usize,
    course: Course,
    cars: [Racer; FIELD],
    /// Seconds since the lights went out; below zero while they count down.
    clock: Option<f32>,
    lap_from: f32,
    lap: u32,
    pub best: f32,
    last: f32,
    /// Nobody plays: every car drives itself, for television.
    auto: bool,
    near: bool,
    bump: f32,
    ground: Option<Ground>,
    target: u32,
    rng: Rng,
}
impl Default for Race {
    fn default() -> Self {
        let mut r = Self {
            track: 0,
            course: Course::new(0),
            cars: Default::default(),
            clock: None,
            lap_from: 0.0,
            lap: 0,
            best: 0.0,
            last: 0.0,
            auto: false,
            near: false,
            bump: 0.0,
            ground: None,
            target: 0,
            rng: Rng::new(77),
        };
        r.line_up();
        r
    }
}
/// Speed a car can hold through a bend.
fn hold(k: f32, grip: f32) -> f32 {
    (grip / k.abs().max(0.0005)).sqrt()
}
fn clock_face(t: f32) -> String {
    format!("{}:{:05.2}", (t / 60.0) as u32, t % 60.0)
}

/// Where the race is watched from.
#[derive(Clone, Copy, PartialEq)]
pub enum Eye {
    Chase,
    Hood,
    Trackside,
}

impl Race {
    /// A race that runs by itself.
    pub fn film() -> Self {
        Self { auto: true, clock: Some(-3.6), ..Self::default() }
    }
    /// Changes the circuit while no race is on.
    pub fn choose(&mut self, track: usize) {
        if track != self.track && !self.running() && track < TRACKS.len() {
            (self.track, self.course, self.ground, self.clock) = (track, Course::new(track), None, None);
            self.line_up();
        }
    }
    pub fn demo(&mut self, dt: f32) {
        self.step(Hands::default(), dt);
    }
    pub fn round(&self) -> u32 {
        (self.lap + 1).min(LAPS)
    }
    fn beep(&self, s: Snd) {
        if !self.auto {
            audio::ui(s);
        }
    }
    fn line_up(&mut self) {
        let mut skill = [0.86, 0.9, 0.94, 0.97, 1.0];
        for i in (1..skill.len()).rev() {
            skill.swap(i, self.rng.below(i + 1));
        }
        for (i, c) in self.cars.iter_mut().enumerate() {
            // The player starts from the back.
            let place = if i == 0 { FIELD - 1 } else { i - 1 };
            *c = Racer {
                s: -9.0 - place as f32 * 8.0,
                x: if place.is_multiple_of(2) { -2.6 } else { 2.6 },
                skill: skill.get(i.wrapping_sub(1)).copied().unwrap_or(1.0),
                line: self.rng.range(-1.4, 1.4),
                ..Racer::default()
            };
        }
        (self.lap, self.lap_from, self.last, self.best) = (0, 0.0, 0.0, 0.0);
    }
    pub fn running(&self) -> bool {
        self.clock.is_some() && self.cars[0].done.is_none()
    }
    pub fn place(&self) -> usize {
        let me = self.cars[0];
        1 + self
            .cars
            .iter()
            .skip(1)
            .filter(|c| match (c.done, me.done) {
                (Some(a), Some(b)) => a < b,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                _ => c.s > me.s,
            })
            .count()
    }
    /// Engine speed, load and road speed of the player's car.
    pub fn motor(&self) -> [f32; 3] {
        let v = self.cars[0].v;
        let gear = (v / 11.5).min(4.6);
        [900.0 + 5200.0 * (0.25 + 0.75 * gear.fract()) * (v / 6.0).min(1.0), if self.running() { 0.9 } else { 0.1 }, v]
    }
    /// Advances the race; returns true at the moment the player finishes.
    pub fn step(&mut self, h: Hands, dt: f32) -> bool {
        if h.view {
            self.near = !self.near;
        }
        if h.again || h.start && !self.running() {
            self.line_up();
            self.clock = Some(-3.6);
        }
        let Some(before) = self.clock else { return false };
        let now = before + dt.min(0.05);
        self.clock = Some(now);
        for k in [-3.0, -2.0, -1.0] {
            if before < k && now >= k {
                self.beep(Snd::Click);
            }
        }
        if before < 0.0 && now >= 0.0 {
            self.beep(Snd::Bell);
        }
        if now < 0.0 {
            return false;
        }
        let steps = (dt.min(0.05) / 0.009).ceil().max(1.0);
        for _ in 0..steps as u32 {
            self.drive(h, dt.min(0.05) / steps);
            self.touch();
        }
        self.bump = (self.bump - dt).max(0.0);
        let len = self.course.len;
        for c in self.cars.iter_mut().filter(|c| c.done.is_none() && c.s >= len * LAPS as f32) {
            c.done = Some(now);
        }
        let lap = (self.cars[0].s / len).max(0.0) as u32;
        if lap <= self.lap {
            return false;
        }
        self.last = now - self.lap_from;
        self.best = if self.best > 0.0 { self.best.min(self.last) } else { self.last };
        (self.lap, self.lap_from) = (lap, now);
        self.beep(if lap == LAPS { Snd::Cash } else { Snd::Tick });
        lap == LAPS
    }
    fn drive(&mut self, h: Hands, dt: f32) {
        let all = self.cars;
        let me = all[0];
        let player = !self.auto;
        for (i, c) in self.cars.iter_mut().enumerate() {
            let here = self.course.at(c.s);
            let k = here.k;
            if i == 0 && player {
                let live = c.done.is_none();
                let (gas, brake) = if live { (h.gas, h.brake) } else { (0.0, 0.35) };
                let off = c.x.abs() > HALF + 1.0;
                c.steer = damp(c.steer, if live { h.steer } else { 0.0 }, 9.0, dt);
                // Above some speed the tyres, not the wheel, decide how tight the car turns.
                let grip = if off { 7.0 } else { 15.5 };
                let rate = c.steer * (1.7 * (c.v / 7.0).min(1.0)).min(grip / c.v.max(1.0));
                let scrub = c.steer.abs() * smooth(20.0, 50.0, c.v) * 2.2;
                let limit = if off { 19.0 } else { TOP };
                c.v += (gas * 10.5 * (1.0 - c.v / limit) - brake * 19.0 - scrub - 0.4) * dt;
                c.v = c.v.max(0.0);
                c.a = (c.a + (rate - k * c.v * c.a.cos()) * dt).clamp(-1.3, 1.3);
                c.x += c.v * c.a.sin() * dt;
            } else {
                // Looks down the road for the slowest bend it has to be ready for.
                let grip = 14.0 * c.skill;
                let want = (0..14).map(|j| j as f32 * 9.0).map(|d| (hold(self.course.at(c.s + d).k, grip).powi(2) + 2.0 * 10.0 * d).sqrt()).fold(TOP * (0.86 + 0.1 * c.skill), f32::min);
                // Nobody drops hopelessly far behind or out of sight.
                let chase = ((me.s - c.s) / 500.0).clamp(-0.06, 0.06);
                let want = if c.done.is_some() { 18.0 } else { want * (1.0 + chase) };
                let gain = if want > c.v { 9.6 * (1.0 - c.v / TOP) } else { -13.0 };
                c.v = if want > c.v { (c.v + gain * dt).min(want) } else { (c.v + gain * dt).max(want) };
                let ahead = self.course.at(c.s + 26.0).k;
                let mut to = (ahead * 260.0).clamp(-3.4, 3.4) + c.line;
                for (j, o) in all.iter().enumerate() {
                    let gap = o.s - c.s;
                    if j != i && (0.0..16.0).contains(&gap) && (o.x - c.x).abs() < 2.4 && o.v < c.v + 1.0 {
                        to = if o.x > 0.0 { o.x - 3.2 } else { o.x + 3.2 };
                    }
                }
                let side = ((to.clamp(-4.6, 4.6) - c.x) * 0.9).clamp(-3.6, 3.6) * (c.v / 12.0).min(1.0);
                c.x += side * dt;
                c.a = damp(c.a, (side / c.v.max(6.0)).atan(), 6.0, dt);
                c.steer = damp(c.steer, (k * 9.0).clamp(-0.6, 0.6), 6.0, dt);
            }
            c.s += c.v * c.a.cos() * dt / (1.0 - k * c.x).max(0.4);
            c.roll += c.v * dt / 0.31;
            let edge = RAIL - 1.2;
            if c.x.abs() > edge {
                let hit = (c.v * c.a.sin()).abs();
                c.x = c.x.clamp(-edge, edge);
                c.a *= -0.25;
                c.v *= 1.0 - (hit * 0.03).min(0.5);
                if i == 0 && player && hit > 1.5 && self.bump <= 0.0 {
                    self.bump = 0.35;
                    audio::ui(Snd::Metal);
                }
            }
        }
    }
    /// Pushes touching cars apart; the one behind loses speed to the one in front.
    fn touch(&mut self) {
        for i in 0..FIELD {
            for j in i + 1..FIELD {
                let (mut a, mut b) = (self.cars.at(i), self.cars.at(j));
                let (ds, dx) = (b.s - a.s, b.x - a.x);
                if ds.abs() > 4.2 || dx.abs() > 1.85 {
                    continue;
                }
                if dx.abs() > 1.2 || ds.abs() < 2.0 {
                    let push = (1.85 - dx.abs()) * 0.5 * if dx < 0.0 { -1.0 } else { 1.0 };
                    a.x -= push;
                    b.x += push;
                } else {
                    let (back, front) = if ds > 0.0 { (&mut a, &mut b) } else { (&mut b, &mut a) };
                    let extra = (back.v - front.v).max(0.0);
                    front.v += extra * 0.55;
                    back.v -= extra * 0.65;
                    back.s = front.s - 4.2;
                }
                if i == 0 && self.bump <= 0.0 {
                    self.bump = 0.5;
                    self.beep(Snd::Metal);
                }
                put(&mut self.cars, i, a);
                put(&mut self.cars, j, b);
            }
        }
    }

    fn frame_of(&self, c: &Racer) -> Xf {
        let q = self.course.at(c.s);
        let right = q.d.cross(UP).norm();
        let z = -(q.d * c.a.cos() + right * c.a.sin()).norm();
        let x = UP.cross(z).norm();
        Xf { x, y: z.cross(x), z, t: q.p + right * c.x }
    }
    /// Draws the race into its own picture.
    fn light(&self, age: f32) -> Env {
        Env::at(if self.course.docks { 9.4 } else { 17.35 }, 0.22, 0.0, 0.0, age)
    }
    /// Colours of the race from the top of the picture to its foot.
    pub fn sky(&self) -> [V3; 3] {
        let e = self.light(0.0);
        [e.zenith, e.horizon, e.bounce].map(|c| v3(c.x.min(1.0), c.y.min(1.0), c.z.min(1.0)))
    }
    pub fn shoot(&mut self, models: &[Model], age: f32, shadow: bool, r: &mut Renderer) {
        if self.target == 0 {
            self.target = ffi::target(PICTURE[0], PICTURE[1], 0);
        }
        let s = self.scene(models, age, if self.near { Eye::Hood } else { Eye::Chase });
        r.view(&s, self.target, PICTURE, if shadow { 60.0 } else { 0.0 });
    }
    pub fn scene(&mut self, models: &[Model], age: f32, eye: Eye) -> Scene {
        let env = self.light(age);
        let g = self.ground.get_or_insert_with(|| lay(&self.course));
        let mut s = Scene { env, ..Scene::default() };
        s.env.fog *= 3.0;
        let solid = |mesh: &Shared, emissive: f32| Object { mesh: mesh.clone(), xf: Xf::ID, tint: [1.0; 4], shadow: false, emissive };
        s.objects.push(solid(&g.land, 0.0));
        s.objects.extend(g.road.iter().map(|m| Object { shadow: true, ..solid(m, 0.0) }));
        s.objects.extend(g.lit.iter().filter(|m| m.count > 0).map(|m| solid(m, 1.1)));
        for (i, (c, (kind, paint))) in self.cars.iter().zip(GRID).enumerate() {
            let Some(m) = models.get(kind) else { continue };
            let mut xf = self.frame_of(c);
            // Weight leans outwards in a bend.
            xf = xf.then(Xf::axis(v3(0.0, 0.0, 1.0), c.steer * (c.v / TOP) * 0.05)).then(Xf::yaw(c.steer * smooth(18.0, 45.0, c.v) * -0.09, V3::default()));
            let tint = [paint[0], paint[1], paint[2], 0.9];
            s.shades.push(Object { mesh: m.body[1].clone(), xf, tint, shadow: true, emissive: 0.0 });
            if i == 0 && eye == Eye::Hood {
                continue;
            }
            let mut add = |mesh: &Shared, xf: Xf, emissive: f32| s.objects.push(Object { mesh: mesh.clone(), xf, tint: if emissive > 0.0 { [1.0; 4] } else { tint }, shadow: false, emissive });
            add(&m.body[0], xf, 0.0);
            let still = Car { kind, steer: -c.steer * 0.35, roll_angle: c.roll % TAU, ..Default::default() };
            m.wheels(&still, xf, false, &mut |mesh, xf| add(mesh, xf, 0.0));
            add(&m.lights[0], xf, 1.0);
            add(&m.lights[1], xf, 0.7);
            s.glass.push(Object { mesh: m.glass.clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
        let me = self.cars[0];
        let car = self.frame_of(&me);
        let road = self.course.at(me.s);
        let shake = v3(0.0, (age * 47.0).sin() * 0.05 * self.bump, 0.0);
        let mut fov = 0.95 + me.v * 0.0035;
        let (yaw, pitch, eye) = if eye == Eye::Hood {
            (yaw_of(-car.z), (-car.z).y.asin() - 0.03, car.point(v3(0.0, 1.02, -0.55)))
        } else if eye == Eye::Trackside {
            // Cameras on the lamp posts take over from each other as the car passes.
            let k = (((me.s + 26.0).max(0.0) / self.course.step / 24.0).round() as usize * 24) % self.course.list.len().max(1);
            let (foot, _) = post(&self.course, k);
            let at = foot + UP * 3.4 + self.course.get(k).d * 1.6;
            let d = car.t + UP * 0.6 - at;
            fov = (7.5 / d.len().max(6.0)).clamp(0.2, 1.0);
            (yaw_of(d), d.norm().y.asin(), at)
        } else {
            let look = road.d.lerp(-car.z, 0.6).norm();
            let back = 5.6 + me.v * 0.022;
            (yaw_of(look), road.d.y.asin() - 0.15, car.t - look.xz().norm().at(0.0) * back + UP * (2.15 - road.d.y * back))
        };
        s.cam = Xf::from_yp(yaw, pitch, eye + shake);
        s.fov = fov;
        let mut near: Vec<Lamp> = (0..self.course.list.len() / 12).map(|k| post(&self.course, k * 12).1).map(|p| Lamp { pos: p, color: v3(1.2, 0.86, 0.5), range: 22.0, spot: None }).collect();
        near.sort_by(|a, b| (a.pos - eye).len2().total_cmp(&(b.pos - eye).len2()));
        near.truncate(5);
        s.lamps = near;
        s
    }

    pub fn draw(&self, p: &mut Pen, r: [f32; 4], record: f32, live: bool) {
        let [x, y, w, h] = r;
        let ink = |a: f32| -> Col { fade([10, 14, 20, 255], a) };
        if self.target == 0 {
            p.u.rect(x, y, w, h, ink(1.0));
        } else {
            // Fills the window; what does not fit is cut off evenly.
            let (pw, ph) = (PICTURE[0] as f32, PICTURE[1] as f32);
            let k = (pw / w).min(ph / h);
            let (cu, cv) = ((1.0 - w * k / pw) * 0.5, (1.0 - h * k / ph) * 0.5);
            p.u.image(x, y, w, h, ffi::target_texture(self.target), [cu, cv, 1.0 - cu, 1.0 - cv], WHITE);
        }
        let mid = x + w * 0.5;
        let me = self.cars[0];
        let Some(t) = self.clock else {
            p.u.rect(x, y, w, h, ink(0.42));
            p.u.mid(Font::Name, mid, y + h * 0.5 - 96.0, tr("Kıyı Ligi", "Coast League"), WHITE);
            p.u.mid(Font::Label, mid, y + h * 0.5 - 46.0, &format!("{LAPS} {}", tr("tur · 6 araç", "laps · 6 cars")), [220, 226, 232, 255]);
            self.tracks(p, mid, y + h * 0.5 - 158.0);
            self.start_button(p, v2(mid, y + h * 0.5), tr("Yarışa başla", "Start the race"));
            p.u.mid(
                Font::Small,
                mid,
                y + h * 0.5 + 58.0,
                tr("WASD ya da ok tuşları sürer, C kamerayı değiştirir, R baştan başlatır", "Drive with WASD or the arrows, C changes the camera, R restarts"),
                [214, 220, 228, 255],
            );
            if record > 0.0 {
                p.u.mid(Font::Label, mid, y + h * 0.5 + 84.0, &format!("{}  {}", tr("En iyi tur", "Best lap"), clock_face(record)), [255, 206, 120, 255]);
            }
            return;
        };
        let chip = |p: &mut Pen, r: [f32; 4]| p.u.round(r, 6.0, ink(0.62));
        chip(p, [x + 14.0, y + 14.0, 96.0, 58.0]);
        p.u.text(Font::Figure, x + 26.0, y + 14.0, &self.place().to_string(), WHITE);
        p.u.text(Font::Head, x + 60.0, y + 30.0, &format!("/{FIELD}"), [190, 198, 206, 255]);
        chip(p, [x + 118.0, y + 14.0, 150.0, 58.0]);
        p.u.text(Font::Small, x + 130.0, y + 20.0, &format!("{} {}/{LAPS}", tr("Tur", "Lap"), (self.lap + 1).min(LAPS)), [190, 198, 206, 255]);
        p.u.text(Font::Head, x + 130.0, y + 36.0, &clock_face((me.done.unwrap_or(t) - if me.done.is_some() { 0.0 } else { self.lap_from }).max(0.0)), WHITE);
        chip(p, [x + w - 128.0, y + h - 78.0, 114.0, 64.0]);
        p.u.mid(Font::Figure, x + w - 71.0, y + h - 82.0, &format!("{:.0}", me.v * 3.6), WHITE);
        p.u.mid(Font::Small, x + w - 71.0, y + h - 34.0, "km/h", [190, 198, 206, 255]);
        self.chart(p, [x + w - 146.0, y + 14.0, 132.0, 132.0]);
        if t < 0.0 {
            for k in 0..3 {
                let on = t > -3.0 + k as f32;
                p.u.disc(v2(mid - 60.0 + k as f32 * 60.0, y + h * 0.24), 21.0, ink(0.8));
                p.u.disc(v2(mid - 60.0 + k as f32 * 60.0, y + h * 0.24), 16.0, if on { [226, 44, 36, 255] } else { [58, 30, 30, 255] });
            }
        } else if t < 1.1 {
            for k in 0..3 {
                p.u.disc(v2(mid - 60.0 + k as f32 * 60.0, y + h * 0.24), 16.0, fade([60, 214, 96, 255], 1.1 - t));
            }
        } else if self.last > 0.0 && me.done.is_none() && t - self.lap_from < 3.0 {
            p.u.mid(Font::Head, mid, y + 26.0, &clock_face(self.last), if self.last <= self.best { [255, 206, 120, 255] } else { WHITE });
        }
        let forward = me.a.abs() < 1.25;
        if t > 0.0 && me.done.is_none() && !forward {
            p.u.mid(Font::Head, mid, y + h * 0.3, tr("Yola dön", "Turn back to the road"), [255, 206, 120, 255]);
        }
        if let Some(done) = me.done {
            self.results(p, r, done);
        } else if !live {
            p.u.mid(Font::Label, mid, y + h - 40.0, tr("Duraklatıldı", "Paused"), WHITE);
        }
    }
    fn tracks(&self, p: &mut Pen, mid: f32, y: f32) {
        for (k, name) in TRACKS.iter().enumerate() {
            let b = [mid - 170.0 + k as f32 * 174.0, y, 166.0, 34.0];
            let over = within(p.pointer, b);
            p.tap(b, crate::desk::Tap::Track(k));
            p.u.round(b, 6.0, if k == self.track { [190, 34, 26, 255] } else { [22, 28, 36, if over { 250 } else { 200 }] });
            p.u.mid(Font::Label, b[0] + b[2] * 0.5, y + 6.0, tr(name[0], name[1]), WHITE);
        }
    }
    fn start_button(&self, p: &mut Pen, c: V2, s: &str) {
        let b = [c.x - 96.0, c.y - 4.0, 192.0, 40.0];
        let over = within(p.pointer, b);
        p.tap(b, crate::desk::Tap::Again);
        p.u.round(b, 6.0, if over { [214, 44, 34, 255] } else { [190, 34, 26, 255] });
        p.u.mid(Font::Label, c.x, c.y + 5.0, s, WHITE);
    }
    fn results(&self, p: &mut Pen, [x, y, w, h]: [f32; 4], done: f32) {
        let c = v2(x + w * 0.5, y + h * 0.5);
        p.u.round([c.x - 190.0, c.y - 176.0, 380.0, 352.0], 10.0, [12, 16, 22, 226]);
        let place = self.place();
        let title = if place == 1 { tr("Kazandın", "You won").to_owned() } else { format!("{place}. {}", tr("oldun", "place")) };
        p.u.mid(Font::Name, c.x, c.y - 168.0, &title, WHITE);
        let mut order: Vec<usize> = (0..FIELD).collect();
        let key = |i: &usize| {
            let c = self.cars.at(*i);
            c.done.unwrap_or(9e5 - c.s)
        };
        order.sort_by(|a, b| key(a).total_cmp(&key(b)));
        for (k, i) in order.into_iter().enumerate() {
            let q = c.y - 116.0 + k as f32 * 30.0;
            if i == 0 {
                p.u.round([c.x - 172.0, q - 3.0, 344.0, 28.0], 5.0, [190, 34, 26, 190]);
            }
            p.u.text(Font::Label, c.x - 160.0, q, &format!("{}", k + 1), [190, 198, 206, 255]);
            p.u.text(Font::Label, c.x - 126.0, q, NAMES.at(i), WHITE);
            let end = self.cars.at(i).done.map_or_else(|| tr("yolda", "on track").to_owned(), |t| if i == 0 { clock_face(t) } else { format!("{:+.2}", t - done) });
            p.u.right(Font::Label, c.x + 160.0, q, &end, WHITE);
        }
        p.u.mid(Font::Small, c.x, c.y + 78.0, &format!("{}  {}", tr("Bu yarıştaki en iyi turun", "Your best lap here"), clock_face(self.best)), [255, 206, 120, 255]);
        self.start_button(p, v2(c.x, c.y + 118.0), tr("Yeniden yarış", "Race again"));
        self.tracks(p, c.x, c.y + 184.0);
    }
    fn chart(&self, p: &mut Pen, [x, y, w, h]: [f32; 4]) {
        p.u.round([x, y, w, h], 6.0, [10, 14, 20, 150]);
        let at = |q: V3| v2(x + w * 0.5 + (q.x - 176.0) * w / 610.0, y + h * 0.5 + (q.z + 25.0) * h / 730.0);
        let pts: Vec<V2> = self.course.list.iter().step_by(6).map(|s| at(s.p)).collect();
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            p.u.line(*a, *b, 3.0, [226, 230, 236, 210]);
        }
        for (i, c) in self.cars.iter().enumerate().rev() {
            p.u.disc(at(self.course.at(c.s).p), if i == 0 { 5.0 } else { 3.6 }, if i == 0 { [232, 48, 38, 255] } else { [70, 150, 226, 255] });
        }
    }
}

/// Foot and head of the lamp beside a point of the road.
fn post(c: &Course, i: usize) -> (V3, V3) {
    let q = c.get(i);
    let right = q.d.cross(UP).norm();
    let side = if q.k > 0.0 { -1.0 } else { 1.0 };
    let foot = q.p + right * (side * (RAIL + 0.9));
    (foot, foot + UP * 6.6 - right * (side * 2.6))
}
fn hills(c: &Course, p: V2) -> f32 {
    let (d, y) = c.off(p);
    if c.docks {
        // A level quay with the sea on two sides of it.
        let quay = (p.x + 95.0).min(330.0 - p.y);
        return lerp(-9.0, y - 0.75 + smooth(18.0, 30.0, d) * 0.6, smooth(-6.0, 6.0, quay + 6.0));
    }
    let far = smooth(20.0, 170.0, d);
    let wild = fbm(p.x * 0.007 + 40.0, p.y * 0.007 + 40.0, 31, 4, 0) * 60.0 - 8.0;
    lerp(y - 0.75, wild + d * 0.12, far)
}
/// Builds the road, its surroundings and the lamps.
fn lay(c: &Course) -> Ground {
    let n = c.list.len();
    let mut rng = Rng::new(9);
    let trees: Vec<Mesh> =
        if c.docks { vec![props::build(props::CONTAINER, true)] } else { [props::PINE, props::OLIVE, props::CYPRESS, props::BUSH].map(|k| props::build(k, true)).into_iter().collect() };
    let (verge, green) = if c.docks { (tex::CONCRETE, [168, 166, 160, 30]) } else { (tex::GRASS, [150, 160, 110, 10]) };
    let mut road: Vec<Mesh> = (0..n.div_ceil(PART)).map(|_| Mesh::default()).collect();
    let mut lit: Vec<Mesh> = road.iter().map(|_| Mesh::default()).collect();
    let steel = [168, 172, 178, 190];
    for i in 0..n {
        let Some(m) = road.get_mut(i / PART) else { continue };
        let (a, b) = (c.get(i), c.get(i + 1));
        let (ra, rb) = (a.d.cross(UP).norm(), b.d.cross(UP).norm());
        let (sa, sb) = (i as f32, i as f32 + 1.0);
        let strip = |m: &mut Mesh, x0: f32, x1: f32, h0: f32, h1: f32, mat: usize, scale: f32, col: [u8; 4]| {
            let p = [a.p + ra * x0 + UP * h0, a.p + ra * x1 + UP * h1, b.p + rb * x1 + UP * h1, b.p + rb * x0 + UP * h0];
            let uv = [[x0, sa * c.step], [x1, sa * c.step], [x1, sb * c.step], [x0, sb * c.step]].map(|v| v.map(|t| t / scale));
            m.quad(mat, p, uv, col);
        };
        strip(m, -HALF, HALF, 0.0, 0.0, tex::ASPHALT, 5.0, [150, 150, 154, 60]);
        for s in [-1.0f32, 1.0] {
            let order = |x: f32, y: f32| if s > 0.0 { (x, y) } else { (-y, -x) };
            let slope = |x: f32, y: f32| if s > 0.0 { (x, y) } else { (y, x) };
            let (x0, x1) = order(HALF - 0.32, HALF - 0.14);
            strip(m, x0, x1, 0.012, 0.012, tex::FLAT, 1.0, [222, 222, 216, 60]);
            let bend = a.k.abs() > 0.0075;
            let col = if i.is_multiple_of(2) { [186, 34, 28, 70] } else { [226, 224, 218, 70] };
            let ((x0, x1), (h0, h1)) = (order(HALF, HALF + 1.1), slope(0.0, if bend { 0.06 } else { 0.0 }));
            strip(m, x0, x1, h0, h1, if bend { tex::FLAT } else { verge }, 3.0, if bend { col } else { green });
            let ((x0, x1), (h0, h1)) = (order(HALF + 1.1, RAIL + 1.4), slope(0.0, -0.05));
            strip(m, x0, x1, h0, h1, verge, 3.0, green);
            let ((x0, x1), (h0, h1)) = (order(RAIL + 1.4, RAIL + 7.0), slope(-0.05, -2.2));
            strip(m, x0, x1, h0, h1, verge, 3.0, shade(green, 0.93));
            // Guard rail in two ribs, seen from both sides.
            let (fa, fb) = (a.p + ra * (s * RAIL), b.p + rb * (s * RAIL));
            for y in [0.5, 0.7] {
                m.tube(tex::FLAT, &[(fa + UP * y, 0.075), (fb + UP * y, 0.075)], 6, steel, false);
            }
            m.tube(tex::FLAT, &[(fa - UP * 0.2 + ra * (s * 0.1), 0.05), (fa + UP * 0.74 + ra * (s * 0.1), 0.05)], 5, steel, true);
        }
        if i.is_multiple_of(12) {
            let (foot, head) = post(c, i);
            let arm = v3(head.x, foot.y + 6.3, head.z);
            m.tube(tex::FLAT, &[(foot - UP * 0.5, 0.09), (foot + UP * 5.8, 0.06), (foot.lerp(arm, 0.4) + UP * 3.9, 0.05), (arm + UP * 0.35, 0.05)], 7, [92, 98, 104, 160], true);
            if let Some(l) = lit.get_mut(i / PART) {
                l.tube(tex::FLAT, &[(arm + UP * 0.33, 0.24), (arm + UP * 0.22, 0.16), (arm + UP * 0.2, 0.0)], 12, [255, 222, 168, 255], true);
            }
        }
        if c.docks {
            stack(m, c, &trees, i, &mut rng);
            continue;
        }
        // Trees, thicker away from the road.
        for _ in 0..2 {
            let far = rng.range(20.0, 70.0) * if rng.chance(0.5) { 1.0 } else { -1.0 };
            let p = (a.p + ra * far).xz();
            let kind = rng.below(trees.len());
            if c.off(p).0 > 17.0
                && let Some(t) = trees.get(kind)
            {
                let size = rng.range(0.8, 1.35);
                m.append(t, Xf::yaw(rng.range(0.0, TAU), p.at(hills(c, p) - 0.1)).scaled(v3(size, size, size)), None);
            }
        }
    }
    if let Some(m) = road.first_mut() {
        gantry(m, c.get(0));
    }
    let up = |m: &Mesh| Rc::new(m.upload());
    Ground { road: road.iter().map(up).collect(), lit: lit.iter().map(up).collect(), land: up(&land(c)) }
}
/// Rows of stacked containers and, now and then, a crane behind the rail.
fn stack(m: &mut Mesh, c: &Course, boxes: &[Mesh], i: usize, rng: &mut Rng) {
    let q = c.get(i);
    let right = q.d.cross(UP).norm();
    for s in [-1.0f32, 1.0] {
        let p = (q.p + right * (s * rng.range(26.0, 52.0))).xz();
        if i % 2 == usize::from(s > 0.0) || rng.chance(0.35) || c.off(p).0 < 23.0 || hills(c, p) < 0.0 {
            continue;
        }
        // All of them stand along the quay, as a crane would set them down.
        let p = v2((p.x / 7.0).round() * 7.0, (p.y / 3.2).round() * 3.2);
        if c.off(p).0 < 21.0 {
            continue;
        }
        let ground = hills(c, p);
        for k in 0..1 + rng.below(3) {
            let paint = rng.pick(&[[150, 52, 38, 40], [38, 84, 124, 40], [52, 104, 78, 40], [196, 150, 52, 40], [150, 152, 150, 40]]);
            if let Some(b) = boxes.first() {
                m.append(b, Xf::at(p.at(ground + k as f32 * 2.6)), Some(paint));
            }
        }
    }
    if i.is_multiple_of(47) {
        let p = (q.p + right * 34.0).xz();
        if c.off(p).0 > 30.0 && hills(c, p) > 0.0 {
            m.append(&props::build(props::CRANE, true), Xf::at(p.at(hills(c, p))), Some([198, 92, 34, 50]));
        }
    }
}
/// Start line on the road and the chequered arch over it.
fn gantry(m: &mut Mesh, q: Spot) {
    let right = q.d.cross(UP).norm();
    let f = Xf { x: right, y: UP, z: -q.d, t: q.p };
    let tone = |i: i32, j: i32| if (i + j) % 2 == 0 { [232, 232, 228, 60] } else { [22, 22, 24, 60] };
    for i in 0..12 {
        for j in 0..2 {
            let (x, z) = (i as f32 - 6.0, j as f32 * 0.9 - 0.9);
            m.quad(tex::FLAT, [v3(x, 0.014, z + 0.9), v3(x + 1.0, 0.014, z + 0.9), v3(x + 1.0, 0.014, z), v3(x, 0.014, z)].map(|p| f.point(p)), [[0.0; 2]; 4], tone(i, j));
        }
    }
    for s in [-1.0, 1.0] {
        for (dx, dz) in [(-0.22, -0.22), (0.22, -0.22), (-0.22, 0.22), (0.22, 0.22)] {
            m.tube(tex::FLAT, &[(f.point(v3(s * 9.0 + dx, -0.4, dz)), 0.05), (f.point(v3(s * 9.0 + dx, 6.9, dz)), 0.05)], 6, [178, 182, 188, 180], true);
        }
        for k in 0..12 {
            let (y, t) = (k as f32 * 0.58, if k % 2 == 0 { 0.22 } else { -0.22 });
            for z in [-0.22, 0.22] {
                m.tube(tex::FLAT, &[(f.point(v3(s * 9.0 - t, y, z)), 0.025), (f.point(v3(s * 9.0 + t, y + 0.58, z)), 0.025)], 5, [178, 182, 188, 180], false);
            }
        }
    }
    m.boxed(tex::FLAT, Xf { t: f.point(v3(0.0, 6.2, 0.0)), ..f }, v3(9.3, 0.72, 0.24), 1.0, [178, 30, 24, 90]);
    for i in 0..30 {
        for j in 0..2 {
            for z in [-0.25, 0.25] {
                let (x, y) = (i as f32 * 0.62 - 9.3, 5.5 + j as f32 * 0.31);
                let mut p = [v3(x, y, z), v3(x + 0.62, y, z), v3(x + 0.62, y + 0.31, z), v3(x, y + 0.31, z)].map(|p| f.point(p));
                if z < 0.0 {
                    p.reverse();
                }
                m.quad(tex::FLAT, p, [[0.0; 2]; 4], tone(i, j));
            }
        }
    }
}
fn land(c: &Course) -> Mesh {
    const N: usize = 92;
    const SIZE: f32 = 13.0;
    let mut m = Mesh::default();
    let from = v2(176.0, -25.0) - v2(N as f32 * SIZE * 0.5, N as f32 * SIZE * 0.5);
    let at = |i: usize, j: usize| {
        let p = from + v2(i as f32 * SIZE, j as f32 * SIZE);
        p.at(hills(c, p))
    };
    let grid: Vec<V3> = (0..=N).flat_map(|j| (0..=N).map(move |i| (i, j))).map(|(i, j)| at(i, j)).collect();
    let get = |i: usize, j: usize| grid.get(j.min(N) * (N + 1) + i.min(N)).copied().unwrap_or_default();
    for j in 0..=N {
        for i in 0..=N {
            let nrm = (get(i, j + 1) - get(i, j.saturating_sub(1))).cross(get(i + 1, j) - get(i.saturating_sub(1), j)).norm();
            let p = get(i, j);
            let dry = noise(p.x * 0.02, p.z * 0.02, 12, 0);
            let col = [lerp(120.0, 176.0, dry) as u8, lerp(140.0, 158.0, dry) as u8, 96, 8];
            m.vert(p, nrm, [p.x / 6.0, p.z / 6.0], if c.docks { shade([164, 162, 156, 30], 0.9 + 0.16 * dry) } else { col }, 1.0);
        }
    }
    for j in 0..N {
        for i in 0..N {
            let a = (j * (N + 1) + i) as u32;
            let b = a + N as u32 + 1;
            let mat = if c.docks { tex::CONCRETE } else { tex::GRASS };
            m.tri(mat, [a, b, b + 1]);
            m.tri(mat, [a, b + 1, a + 1]);
        }
    }
    if c.docks {
        let s = 1500.0;
        m.quad(tex::FLAT, [v3(-s, -1.6, s), v3(s, -1.6, s), v3(s, -1.6, -s), v3(-s, -1.6, -s)], [[0.0; 2]; 4], [26, 62, 78, 236]);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_circuits_are_wide_enough_and_never_meet_themselves() {
        for track in 0..TRACKS.len() {
            let c = Course::new(track);
            let sharpest = c.list.iter().map(|s| s.k.abs()).fold(0.0, f32::max);
            assert!(sharpest < 1.0 / (RAIL + 8.0), "radius {}", 1.0 / sharpest);
            assert!((1400.0..2600.0).contains(&c.len), "{}", c.len);
            for (i, a) in c.list.iter().enumerate() {
                for (j, b) in c.list.iter().enumerate().skip(i + 15) {
                    let round = c.list.len() - j + i;
                    assert!(round < 15 || (a.p - b.p).len() > 2.0 * RAIL + 8.0, "{i} {j}");
                }
            }
        }
    }
    #[test]
    fn a_careful_driver_finishes_and_a_blind_one_is_slow() {
        for track in 0..TRACKS.len() {
            let run = |careful: bool| {
                let mut r = Race::default();
                r.choose(track);
                r.step(Hands { start: true, ..Hands::default() }, 0.016);
                for _ in 0..60 * 400 {
                    let me = r.cars[0];
                    let want = (0..12).map(|j| j as f32 * 9.0).map(|d| (hold(r.course.at(me.s + d).k, 12.5).powi(2) + 24.0 * d).sqrt()).fold(TOP, f32::min);
                    let k = r.course.at(me.s).k;
                    let steer = if careful { ((k * me.v - (me.x * 0.04 + me.a) * 2.0) / (15.5 / me.v.max(9.2)).min(1.7)).clamp(-1.0, 1.0) } else { 0.0 };
                    let h = Hands { gas: f32::from(!careful || me.v < want), brake: f32::from(careful && me.v > want + 1.0), steer, ..Hands::default() };
                    if r.step(h, 1.0 / 60.0) {
                        return (r.cars[0].done.unwrap_or(0.0), r.place());
                    }
                }
                (999.0, FIELD)
            };
            let (good, place) = run(true);
            assert!((90.0..260.0).contains(&good) && place <= 4, "{good} s, place {place}");
            assert!(run(false).0 > good * 1.15, "{:?} against {good}", run(false));
        }
    }
}
