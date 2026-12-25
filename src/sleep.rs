//! Going to bed: three ways to lie, a blanket that follows the body, and hours that pass while Selim sleeps.
use crate::audio::{self, Snd};
use crate::config::{Act, Input, Settings};
use crate::game::{After, Game};
use crate::interior::Fit;
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::people::{self, Anim, Body, Dress};
use crate::render::{Object, Scene};
use crate::tex;
use crate::ui::{Col, Font, INK, MUSTARD, OXIDE, PAPER, Ui, fade, tr};
use std::rc::Rc;

pub const SIDE: usize = 0;
pub const BACK: usize = 1;
const NAMES: [[&str; 2]; 3] = [["Yan yatış", "On the side"], ["Sırtüstü", "On the back"], ["Yüzüstü", "Face down"]];
const ABOUT: [[&str; 2]; 3] = [["Dizler karna çekili", "Knees drawn up"], ["Bir el karında", "One hand on the belly"], ["Bir kol yastıkta", "One arm on the pillow"]];
/// Colours of bed linen, shared with the beds themselves.
pub const LINEN: [[u8; 4]; 4] = [[112, 126, 142, 15], [168, 118, 92, 15], [126, 138, 112, 15], [206, 196, 178, 15]];
/// Seconds one night takes on screen.
const NIGHT: f32 = 8.0;
/// Seconds Defne lets pass before she turns over too.
const FOLLOW: f32 = 1.3;
/// Moments the quilt is laid anew for while somebody turns over.
const STEPS: f32 = 12.0;
/// Where the edge of the folded quilt lies, along the bed.
const FOOT: f32 = -0.5;
/// Hours awake before tiredness starts to show.
const TIRED: f32 = 17.0;

/// Rolling over from one way of lying to another.
#[derive(Clone, Copy)]
struct Roll {
    from: usize,
    to: usize,
    t: f32,
}
impl Roll {
    fn still(pose: usize) -> Self {
        Self { from: pose, to: pose, t: 1.0 }
    }
    fn begin(&mut self, to: usize) {
        if self.t >= 1.0 && self.to != to {
            *self = Self { from: self.to, to, t: 0.0 };
        }
    }
    fn step(&mut self, dt: f32) {
        self.t = approach(self.t, 1.0, dt * 1.1);
    }
    /// The nearest of the moments the quilt is laid for, and that moment itself.
    fn moment(self) -> [u8; 3] {
        [self.from as u8, self.to as u8, (self.t * STEPS).round() as u8]
    }
    fn at([from, to, t]: [u8; 3]) -> Self {
        Self { from: from.into(), to: to.into(), t: f32::from(t) / STEPS }
    }
    /// A body on its way over moves between two moments; the cloth gives it that much room.
    fn slack(self) -> f32 {
        if self.t < 1.0 { (self.t * PI).sin() } else { 0.0 }
    }
    /// The body's frame above the bed and what its limbs do.
    fn lie(self, body: &Body, x: f32) -> (Xf, Anim) {
        let k = smooth(0.0, 1.0, self.t);
        let a = Anim { rest: 1.0, lay: self.from, over: (self.to, k), flip: x > 0.0, ..Anim::new(1) };
        let (from, to) = (lying(self.from, x), lying(self.to, x));
        if self.t >= 1.0 {
            return (to, a);
        }
        let hip = body.hip();
        let roll = lerp(ROLL.at(self.from), ROLL.at(self.to), k);
        let (y, z) = (v3(0.0, 0.0, 1.0), v3(-roll.sin(), -roll.cos(), 0.0));
        let f = Xf { x: y.cross(z), y, z, t: V3::default() };
        let at = from.point(hip).lerp(to.point(hip), k) + UP * (0.05 * self.slack());
        (Xf { t: at - f.dir(hip), ..f }, a)
    }
}
/// How far each way of lying is turned from the back.
const ROLL: [f32; 3] = [PI * 0.5, 0.0, PI];

pub struct Sleep {
    pub on: bool,
    pub pose: usize,
    hours: u32,
    /// Share of the night gone by while asleep.
    gone: Option<f32>,
    pub awake: f32,
    warned: u8,
    /// Bed: its frame, the sleeper's place across it, its width and its linen.
    bed: Xf,
    place: V3,
    stand: V3,
    anim: Anim,
    /// From standing at the bedside (0) to lying down (1), and how far the quilt is pulled up.
    settle: f32,
    quilt: f32,
    rising: bool,
    roll: Roll,
    /// Defne lies the way Selim likes to; she turns over a little after him.
    mate: Roll,
    wait: f32,
    /// How far the quilt is turned down, and what the player asked for instead of what the season suggests.
    fold: f32,
    pub open: Option<bool>,
    cover: Option<(Sleepers, Shared)>,
}
/// Who lies under a quilt and how: Selim, and his wife beside him.
/// The last tells whether the quilt lies folded at the foot.
type Sleepers = (Option<([u8; 3], u8)>, Option<[u8; 3]>, bool);
impl Default for Sleep {
    fn default() -> Self {
        Self {
            on: false,
            pose: SIDE,
            hours: 8,
            gone: None,
            awake: 2.0,
            warned: 0,
            bed: Xf::ID,
            place: V3::default(),
            stand: V3::default(),
            anim: Anim::default(),
            settle: 0.0,
            quilt: 0.0,
            rising: false,
            roll: Roll::still(SIDE),
            mate: Roll::still(SIDE),
            wait: 0.0,
            fold: 0.0,
            open: None,
            cover: None,
        }
    }
}
impl Sleep {
    /// Lying down with the quilt up, neither getting in nor out.
    pub fn ready(&self) -> bool {
        self.settle >= 1.0 && self.quilt >= 1.0 && !self.rising
    }
    pub fn rested(&mut self) {
        self.warned = 0;
    }
    /// How much breath a tired body still has.
    pub fn wind(&self) -> f32 {
        lerp(1.0, 0.5, smooth(TIRED, TIRED + 13.0, self.awake))
    }
}

/// The body's frame above the bed. Beds run from the headboard at +z to the foot at −z.
pub fn lying(pose: usize, x: f32) -> Xf {
    let (across, up) = (v3(1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0));
    match pose {
        SIDE => Xf { x: -UP, y: up, z: -across, t: v3(x - 0.14, 0.16, -0.77) },
        BACK => Xf { x: across, y: up, z: -UP, t: v3(x, 0.065, -0.8) },
        _ => Xf { x: -across, y: up, z: UP, t: v3(x * 0.85, 0.07, -0.73) },
    }
}
/// Selim's place in a double bed is on the left; his wife keeps the other half.
fn wife_place(place: V3) -> V3 {
    v3(-place.x, place.y, place.z)
}
/// Moves the one who turned over last a step further.
fn settle_mate(s: &mut Sleep, dt: f32) {
    if !s.on {
        (s.mate, s.wait) = (Roll::still(s.pose), 0.0);
        return;
    }
    s.mate.step(dt);
    s.wait = if s.mate.to == s.pose || s.mate.t < 1.0 { 0.0 } else { s.wait + dt };
    if s.wait > FOLLOW {
        s.mate.begin(s.pose);
    }
}
/// A body between standing by the bed, sitting on its edge and lying in it.
fn settling(body: &Body, pose: usize, place: V3, stand: V3, t: f32) -> (Xf, Anim) {
    let side = if place.x > 0.0 { 1.0 } else { -1.0 };
    let edge = side * (place.y * 0.5 - 0.16);
    let out = v3(side, 0.0, 0.0);
    let anim = |sit: f32, rest: f32| Anim { sit, lounge: 1.0, rest, lay: pose, ..Anim::new(1) };
    let down = smooth(0.18, 0.45, t);
    let turn = smooth(0.45, 1.0, t);
    let hip = body.hip();
    if turn <= 0.0 {
        // Two steps to the bedside, then down onto the edge.
        let foot = v3(edge + side * 0.36, stand.y, -0.05);
        let near = stand.lerp(foot, smooth(0.0, 0.18, t));
        let seat = v3(edge, 0.03, -0.05);
        return (Xf::yaw(yaw_of(out), near.lerp(seat, down)), anim(down, 0.0));
    }
    let last = lying(pose, place.x);
    let (tip, roll) = (smooth(0.0, 0.62, turn), smooth(0.4, 1.0, turn) * ROLL.at(pose));
    let y = UP.lerp(v3(0.0, 0.0, 1.0), tip).norm();
    let flat = v3(-roll.sin(), -roll.cos(), 0.0);
    let z = (-out).lerp(flat, tip);
    let z = (z - y * z.dot(y)).norm();
    let at = v3(edge, 0.03, -0.05).lerp(last.point(hip), turn) + UP * (0.09 * (turn * PI).sin());
    let f = Xf { x: y.cross(z), y, z, t: V3::default() };
    (Xf { t: at - f.dir(hip * turn), ..f }, anim(1.0 - turn, turn))
}
/// How far up the bed the quilt reaches.
fn chin(pose: usize, x: f32) -> f32 {
    lying(pose, x).point(v3(0.0, [1.17, 1.24, 1.2].at(pose), 0.0)).z
}
/// Cloth lying over the limbs, in the bed's frame.
fn blanket(sleepers: &[(&Body, Roll, V3, f32)], place: V3, open: bool) -> Mesh {
    const NX: usize = 40;
    const NZ: usize = 54;
    let skin: Vec<V3> = sleepers
        .iter()
        .flat_map(|(body, roll, at, up)| {
            let (f, a) = roll.lie(body, at.x);
            body.surface(&body.pose(&a).bones).into_iter().map(move |p| {
                let q = f.point(p);
                v3(q.x, lerp(-0.05, q.y, *up), q.z)
            })
        })
        .collect();
    let half = place.y * 0.5 + 0.03;
    let top = sleepers.iter().map(|(_, roll, at, _)| lerp(chin(roll.from, at.x), chin(roll.to, at.x), smooth(0.0, 1.0, roll.t))).fold(f32::MAX, f32::min);
    // Folded, it lies three layers thick over the feet.
    let (top, base, thick) = if open { (FOOT, 0.005, 0.05) } else { (top, -0.045, 0.02) };
    let xs = |i: usize| lerp(-half, half, i as f32 / NX as f32);
    let zs = |k: usize| lerp(top, -0.88, k as f32 / NZ as f32);
    let mut h: Vec<f32> = vec![base; (NX + 1) * (NZ + 1)];
    let id = |i: usize, k: usize| k * (NX + 1) + i;
    let (dx, dz) = (half * 2.0 / NX as f32, (top + 0.88) / NZ as f32);
    // Every point of the skin lifts the cloth around it.
    for p in &skin {
        let (i, k) = ((p.x + half) / dx, (top - p.z) / dz);
        for b in -1..=2 {
            for a in -1..=2 {
                let (x, z) = (i.floor() as i32 + a, k.floor() as i32 + b);
                if (0..=NX as i32).contains(&x) && (0..=NZ as i32).contains(&z) {
                    let n = id(x as usize, z as usize);
                    let y = h.at(n).max(p.y + thick);
                    put(&mut h, n, y);
                }
            }
        }
    }
    let raw = h.clone();
    // From there it slopes down no steeper than cloth will hang.
    for turn in 0..24 {
        for k in 0..=NZ {
            for i in 0..=NX {
                let (i, k) = if turn % 2 == 0 { (i, k) } else { (NX - i, NZ - k) };
                let mut y = h.at(id(i, k));
                for (a, b, d) in [(-1, 0, dx), (1, 0, dx), (0, -1, dz), (0, 1, dz)] {
                    let (x, z) = (i as i32 + a, k as i32 + b);
                    if (0..=NX as i32).contains(&x) && (0..=NZ as i32).contains(&z) {
                        y = y.max(h.at(id(x as usize, z as usize)) - d * 1.15);
                    }
                }
                put(&mut h, id(i, k), y);
            }
        }
    }
    for _ in 0..3 {
        let old = h.clone();
        for k in 0..=NZ {
            for i in 0..=NX {
                let (l, r, u, d) = (i.saturating_sub(1), (i + 1).min(NX), k.saturating_sub(1), (k + 1).min(NZ));
                let near = old.at(id(l, k)) + old.at(id(r, k)) + old.at(id(i, u)) + old.at(id(i, d));
                let fold = (noise(xs(i) * 9.0, zs(k) * 5.0, 3, 0) - 0.3).max(0.0) * 0.006;
                put(&mut h, id(i, k), (old.at(id(i, k)) * 0.3 + near * 0.175 + fold).max(raw.at(id(i, k))));
            }
        }
    }
    let at = |i: usize, k: usize| {
        let hang = if i == 0 || i == NX { 0.24 } else { 0.0 } + if k == NZ { 0.12 } else { 0.0 };
        v3(xs(i), h.at(id(i, k)) - hang, zs(k))
    };
    let col = LINEN.at(place.z as usize);
    let mut m = Mesh::default();
    for k in 0..=NZ {
        for i in 0..=NX {
            let (l, r) = (at(i.saturating_sub(1), k), at((i + 1).min(NX), k));
            let (u, d) = (at(i, k.saturating_sub(1)), at(i, (k + 1).min(NZ)));
            // A turned-back edge shows the pale lining.
            let tone = if k < 4 { [232, 230, 224, 10] } else { col };
            m.vert(at(i, k), (r - l).cross(u - d).norm() * -1.0, [xs(i) / 0.5, zs(k) / 0.5], tone, 1.0);
        }
    }
    for k in 0..NZ {
        for i in 0..NX {
            let (a, b, c, d) = (id(i, k) as u32, id(i + 1, k) as u32, id(i + 1, k + 1) as u32, id(i, k + 1) as u32);
            m.tri(tex::FABRIC, [a, c, d]);
            m.tri(tex::FABRIC, [a, b, c]);
        }
    }
    m
}

impl Game {
    /// Lies down on the bed of the current room.
    pub fn lie_down(&mut self) {
        let Some(r) = &self.room else { return };
        let me = self.me.pos;
        let Some(b) = r.fixtures.iter().filter(|f| f.kind == Fit::Bed).min_by(|a, b| (r.frame.point(a.pos) - me).len2().total_cmp(&(r.frame.point(b.pos) - me).len2())) else { return };
        let s = &mut self.sleep;
        (s.bed, s.place, s.stand) = (r.frame.then(Xf::yaw(b.yaw, b.pos)), b.lamp, me);
        (s.on, s.gone, s.settle, s.quilt, s.rising) = (true, None, 0.0, 0.0, false);
        s.roll = Roll::still(s.pose);
        s.anim = Anim::new(1);
        // Through the night until eight, or a short nap by day.
        s.hours = if !(5.0..18.0).contains(&self.hour) { ((32.0 - self.hour) % 24.0).round().clamp(1.0, 12.0) as u32 } else { 2 };
        self.me.vel = V3::default();
        self.cell.on = false;
    }
    pub fn get_up(&mut self) {
        self.sleep.on = false;
        self.sleep.gone = None;
        self.me.pos = self.sleep.stand;
    }
    /// Whether Selim's wife sleeps in the double bed of this room.
    fn wife_abed(&self) -> bool {
        self.mate.abed && self.room.as_ref().is_some_and(|r| r.fixtures.iter().any(|f| f.kind == Fit::Bed && f.lamp.y > 1.2))
    }
    /// Nobody pulls a quilt up from June to September, or in a hot room, unless told to.
    pub fn uncovered(&self) -> bool {
        self.sleep.open.unwrap_or_else(|| (5..=8).contains(&crate::desk::date(self.day).2) || self.utility.warmth > 25.0)
    }
    /// Keeps a quilt that fits whoever lies in the bed.
    fn make_bed(&mut self) {
        let wife = self.wife_abed();
        if !self.sleep.on {
            let double = self.room.as_ref().and_then(|r| r.fixtures.iter().find(|f| f.kind == Fit::Bed && f.lamp.y > 1.2).map(|b| (r.frame.then(Xf::yaw(b.yaw, b.pos)), b.lamp)));
            let Some((bed, place)) = double.filter(|_| wife) else { return };
            (self.sleep.bed, self.sleep.place, self.sleep.quilt) = (bed, place, 1.0);
        }
        let s = &self.sleep;
        // Beside his wife the cloth rises over Selim as he pulls it up; alone he folds it back whole.
        let up = if wife { (smooth(0.0, 1.0, s.quilt) * 8.0) as u8 } else { 8 };
        let who: Sleepers = (s.on.then_some((s.roll.moment(), up)), (wife && s.place.y > 1.2).then_some(s.mate.moment()), s.fold >= 1.0);
        if s.cover.as_ref().is_some_and(|c| c.0 == who) {
            return;
        }
        let place = s.place;
        let open = who.2;
        let list: Vec<(&Body, Roll, V3, f32)> = [
            who.0.and_then(|(m, up)| self.bodies.get(people::NIGHT).map(|b| (b, Roll::at(m), place, f32::from(up) / 8.0))),
            who.1.and_then(|m| self.bodies.get(crate::spouse::NIGHT).map(|b| (b, Roll::at(m), wife_place(place), 1.0))),
        ]
        .into_iter()
        .flatten()
        .collect();
        let m = Rc::new(blanket(&list, place, open).upload());
        self.sleep.cover = Some((who, m));
    }
    pub fn run_bed(&mut self, input: &Input, set: &Settings, dt: f32) {
        settle_mate(&mut self.sleep, dt);
        let to = f32::from(self.uncovered());
        self.sleep.fold = if self.sleep.on { approach(self.sleep.fold, to, dt * 0.9) } else { to };
        self.make_bed();
        if self.sleep.on {
            self.sleeping(input, set, dt);
        }
    }
    fn sleeping(&mut self, input: &Input, set: &Settings, dt: f32) {
        let dark = self.darkness();
        let s = &mut self.sleep;
        s.roll.step(dt);
        s.anim.time += dt * if s.gone.is_some() { 0.55 } else { 0.8 };
        s.anim.drowse = approach(s.anim.drowse, f32::from(s.gone.is_some()), dt * 1.2);
        if self.after.is_some() {
            return;
        }
        // In: sit, swing round, pull the quilt up. Out: the same backwards.
        if s.rising {
            s.quilt = approach(s.quilt, 0.0, dt * 1.8);
            s.settle = approach(s.settle, 0.0, if s.quilt <= 0.0 { dt * 0.42 } else { 0.0 });
            if s.settle <= 0.0 {
                self.after = Some(After::Rise);
            }
            return;
        }
        s.settle = approach(s.settle, 1.0, dt * 0.36);
        s.quilt = approach(s.quilt, f32::from(s.settle >= 1.0), dt * 1.3);
        if !s.ready() || s.roll.t < 1.0 {
            return;
        }
        if let Some(t) = &mut s.gone {
            let step = (dt / NIGHT).min(1.0 - *t);
            *t += step;
            let over = *t >= 0.9999;
            let h = step * s.hours as f32;
            self.doze(h, dark * self.utility.rest());
            if over {
                let s = &mut self.sleep;
                (s.warned, s.gone, s.rising) = (0, None, true);
                self.save_now = true;
                self.note(if dark > 1.0 {
                    tr("Karanlıkta deliksiz uyudun. Oyun kaydedildi.", "A deep sleep in the dark. Game saved.")
                } else {
                    tr("Dinlendin. Oyun kaydedildi.", "Rested. Game saved.")
                });
            }
            return;
        }
        let side = i32::from(input.pressed(set, Act::Right) || input.key(0x27) || input.pad_key(8)) - i32::from(input.pressed(set, Act::Left) || input.key(0x25) || input.pad_key(4));
        let late = i32::from(input.pressed(set, Act::Forward) || input.key(0x26) || input.pad_key(1)) - i32::from(input.pressed(set, Act::Back) || input.key(0x28) || input.pad_key(2));
        let pick = (0..3).find(|k| input.key(0x31 + k));
        let pose = pick.unwrap_or((s.pose as i32 + side).rem_euclid(3)) as usize;
        if pose != s.pose {
            s.pose = pose;
            s.roll.begin(pose);
            audio::play(Snd::StepSoft, self.sleep.stand, 0.5);
        }
        if input.pressed(set, Act::Reload) {
            self.sleep.open = Some(!self.uncovered());
            audio::play(Snd::StepSoft, self.sleep.stand, 0.6);
        }
        let s = &mut self.sleep;
        if late != 0 {
            s.hours = (s.hours as i32 + late).clamp(1, 12) as u32;
            audio::ui(Snd::Tick);
        }
        if input.pressed(set, Act::Use) || input.key(0x0D) {
            s.gone = Some(0.0);
        } else if input.key(0x1B) || input.pad_key(0x2000) || input.pressed(set, Act::Pause) {
            s.rising = true;
        }
    }
    /// Lets hours pass asleep; `calm` is how good the rest is.
    pub fn doze(&mut self, h: f32, calm: f32) {
        self.sleep.awake = (self.sleep.awake - h * 2.4 * calm).max(0.0);
        self.hour += h;
        self.weather.hold -= h * 120.0;
        self.me.hp = (self.me.hp + h * 12.0 * calm).min(100.0);
        self.mains.slept = self.mains.slept.map(|x| x + h);
    }
    /// Counts the hours since the last sleep.
    pub fn tire(&mut self, dt: f32) {
        let s = &mut self.sleep;
        if s.gone.is_some() {
            return;
        }
        s.awake = (s.awake + dt / 120.0).min(48.0);
        let level = u8::from(s.awake > TIRED) + u8::from(s.awake > TIRED + 7.0);
        if level > s.warned {
            s.warned = level;
            let text = if level == 1 {
                tr("Uykun geldi. Yatağında dinlenebilirsin.", "You're getting sleepy. Rest in your bed.")
            } else {
                tr("Çok yorgunsun, çabuk nefesin kesiliyor.", "You're worn out and quickly out of breath.")
            };
            self.note(text);
        }
    }
    pub fn bed_camera(&mut self) {
        let Some(r) = self.room.as_ref().filter(|_| self.sleep.on) else { return };
        let s = &self.sleep;
        let x = s.place.x;
        let to = s.bed.point(v3(x, 0.05, 0.12));
        let from = [-1.0f32, 1.0]
            .into_iter()
            .map(|k| {
                let d = s.bed.dir(v3(k * 1.25, 1.2, -1.15));
                (r.ray(to, d.norm(), d.len()), d.norm())
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((far, d)) = from else { return };
        let z = d;
        let x = UP.cross(z).norm();
        self.cam = Xf { x, y: z.cross(x), z, t: to + d * (far - 0.12).max(0.6) };
        self.fov = 1.05;
    }
    pub fn draw_sleeper(&self, scene: &mut Scene) {
        let Some(b) = self.bodies.get(people::NIGHT) else { return };
        let s = &self.sleep;
        let mut pal = people::palette(Dress::Hero, 1);
        self.dress_me(&mut pal);
        pyjamas(&mut pal, [0.33, 0.42, 0.5, 0.08], [0.24, 0.29, 0.36, 0.08]);
        let stand = s.bed.inv_point(s.stand);
        let (at, a) = if s.settle < 1.0 { settling(b, s.pose, s.place, stand, s.settle) } else { s.roll.lie(b, s.place.x) };
        let xf = s.bed.then(at);
        let pose = b.pose(&Anim { time: s.anim.time, drowse: s.anim.drowse, ..a });
        if self.hair.free.count > 0 {
            scene.skins.push(crate::render::Skin { mesh: self.hair.free.clone(), xf, bones: self.hair.pose(&pose.bones), palette: pal });
        }
        scene.skins.push(b.skin(xf, pose.bones, pal, 1.0));
    }
    /// The wife asleep, and the quilt over whoever lies there.
    pub fn draw_bed(&self, scene: &mut Scene) {
        let s = &self.sleep;
        let wife = self.wife_abed();
        if wife && let Some(b) = self.bodies.get(crate::spouse::NIGHT) {
            let mut pal = crate::spouse::palette();
            pyjamas(&mut pal, [0.3, 0.36, 0.52, 0.08], [0.25, 0.3, 0.45, 0.08]);
            let (at, a) = s.mate.lie(b, wife_place(s.place).x);
            let xf = s.bed.then(at);
            let a = Anim { time: self.age * 0.55, drowse: 1.0, ..a };
            self.draw_defne(scene, b, xf, b.pose(&a).bones, pal, 1.0);
        }
        if let Some((_, m)) = s.cover.as_ref().filter(|_| wife || s.on) {
            // With somebody asleep already the quilt stays where it is.
            let k = if wife { 1.0 } else { lerp(0.12, 1.0, smooth(0.0, 1.0, s.quilt)) };
            // Turned down it shrinks towards the foot until the folded one takes its place.
            let k = if s.fold >= 1.0 { 1.0 } else { k * lerp(1.0, (FOOT + 0.88) / 1.5, smooth(0.0, 1.0, s.fold)) };
            let turning = if s.on { s.roll.slack() } else { 0.0 }.max(if wife { s.mate.slack() } else { 0.0 });
            let swell = 1.0 + 0.02 * ((s.anim.time + self.age * 0.3) * 1.5).sin() + 0.12 * turning;
            let foot = Xf { t: s.bed.point(v3(0.0, 0.0, -0.88 * (1.0 - k))), ..s.bed };
            if s.settle > 0.75 || wife {
                scene.indoor.push(Object { mesh: m.clone(), xf: foot.scaled(v3(1.0, swell, k)), tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
        }
    }
    /// The phone lying flat, glass up.
    pub fn lay_phone(&self, scene: &mut Scene, flat: Xf) {
        let Some(m) = self.handset.get(2) else { return };
        // The mesh is modelled tilted in a palm; here it lies.
        let turn = Xf { x: flat.x, y: flat.z * -1.0, z: UP, t: flat.t + UP * 0.005 }.then(crate::props::unheld());
        scene.indoor.push(Object { mesh: m.clone(), xf: turn, tint: [1.0; 4], shadow: false, emissive: 0.0 });
    }
    #[cfg(feature = "probe")]
    pub fn probe_sleep(&mut self, pose: usize) {
        self.sleep.pose = pose.min(2);
        self.lie_down();
        self.sleep.mate = Roll::still(self.sleep.pose);
        (self.sleep.settle, self.sleep.quilt) = (0.985, 0.95);
    }
    #[cfg(feature = "probe")]
    pub fn probe_settle(&mut self, t: f32) {
        (self.sleep.settle, self.sleep.quilt) = (t, 0.0);
    }
}
/// Nightclothes and bare feet.
fn pyjamas(pal: &mut [[f32; 4]; 16], top: [f32; 4], low: [f32; 4]) {
    let skin = pal.at(0);
    for (i, c) in [(1, top), (2, low), (3, skin), (9, top), (10, top)] {
        put(pal, i, c);
    }
}

/// A little lying figure made of strokes, seen from above.
fn figure(u: &mut Ui, c: V2, pose: usize, col: Col) {
    let p = |x: f32, y: f32| c + v2(x, y);
    let mut limb = |list: &[V2], w: f32| {
        for (a, b) in list.iter().zip(list.iter().skip(1)) {
            u.line(*a, *b, w, col);
            u.disc(*b, w * 0.5, col);
        }
    };
    match pose {
        SIDE => {
            limb(&[p(-24.0, 1.0), p(-6.0, -5.0), p(8.0, 0.0)], 9.0);
            limb(&[p(8.0, 0.0), p(14.0, 15.0), p(28.0, 7.0)], 7.0);
            limb(&[p(-20.0, 3.0), p(-10.0, 13.0), p(-26.0, 14.0)], 5.0);
        }
        BACK => {
            limb(&[p(-24.0, 0.0), p(8.0, 0.0)], 12.0);
            limb(&[p(8.0, -4.0), p(42.0, -6.0)], 7.0);
            limb(&[p(8.0, 4.0), p(42.0, 6.0)], 7.0);
            limb(&[p(-22.0, 6.0), p(-8.0, 13.0), p(2.0, 3.0)], 5.0);
            limb(&[p(-22.0, -6.0), p(-6.0, -13.0), p(8.0, -14.0)], 5.0);
        }
        _ => {
            limb(&[p(-24.0, 0.0), p(8.0, 0.0)], 12.0);
            limb(&[p(8.0, -4.0), p(42.0, -6.0)], 7.0);
            limb(&[p(8.0, 4.0), p(18.0, 18.0), p(32.0, 9.0)], 7.0);
            limb(&[p(-22.0, 6.0), p(-26.0, 18.0), p(-42.0, 13.0)], 5.0);
            limb(&[p(-22.0, -6.0), p(-26.0, -18.0), p(-42.0, -13.0)], 5.0);
        }
    }
    u.disc(p(-34.0, if pose == SIDE { 3.0 } else { 0.0 }), 8.0, col);
}
fn face(t: f32) -> String {
    format!("{:02}:{:02}", t.rem_euclid(24.0) as u32, (t.fract() * 60.0) as u32)
}
/// Dark, the clock running, and how much of the night is gone.
pub fn veil(u: &mut Ui, hour: f32, t: f32) {
    let (w, h) = (u.w, u.h);
    let dark = (smooth(0.0, 0.08, t) * (1.0 - smooth(0.9, 1.0, t))) * 0.45;
    u.rect(0.0, 0.0, w, h, fade([8, 12, 22, 255], dark));
    u.center(Font::Figure, w * 0.5, h * 0.12 + 40.0, &face(hour), PAPER);
    u.rect(w * 0.5 - 120.0, h * 0.12 + 118.0, 240.0, 3.0, fade(PAPER, 0.25));
    u.rect(w * 0.5 - 120.0, h * 0.12 + 118.0, 240.0 * t, 3.0, MUSTARD);
}
pub fn draw(u: &mut Ui, g: &Game) {
    let s = &g.sleep;
    let (w, h) = (u.w, u.h);
    if let Some(t) = s.gone {
        return veil(u, g.hour, t);
    }
    if !s.ready() {
        return;
    }
    let y = h - 232.0;
    u.blend([v2(0.0, y - 60.0), v2(w, y - 60.0), v2(w, h), v2(0.0, h)], [fade(INK, 0.0), fade(INK, 0.0), fade(INK, 0.95), fade(INK, 0.95)]);
    let left = w * 0.5 - 330.0;
    for k in 0..3 {
        let (x, on) = (left + k as f32 * 150.0, k == s.pose);
        u.rect(x, y, 138.0, 128.0, if on { PAPER } else { fade(INK, 0.7) });
        if on {
            u.rect(x, y + 124.0, 138.0, 4.0, OXIDE);
        }
        figure(u, v2(x + 69.0, y + 40.0), k, if on { INK } else { PAPER });
        u.text(Font::Text, x + 12.0, y + 74.0, tr(NAMES.at(k)[0], NAMES.at(k)[1]), if on { INK } else { PAPER });
        u.text(Font::Tiny, x + 12.0, y + 99.0, tr(ABOUT.at(k)[0], ABOUT.at(k)[1]), fade(if on { INK } else { PAPER }, 0.75));
    }
    let x = left + 474.0;
    u.text(Font::Tiny, x, y + 6.0, tr("Uyanma saati", "Wake at"), fade(PAPER, 0.8));
    u.text(Font::Figure, x, y + 24.0, &face(g.hour + s.hours as f32), PAPER);
    u.text(Font::Text, x, y + 84.0, &format!("{} {}", s.hours, tr("saat uyku", "hours of sleep")), MUSTARD);
    let hint = tr("A D  pozisyon      W S  süre      R  yorgan      E  uyu      Esc  kalk", "A D  position      W S  hours      R  quilt      E  sleep      Esc  get up");
    u.center(Font::Text, w * 0.5, h - 66.0, hint, fade(PAPER, 0.9));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_sleeper_rests_on_the_mattress_with_the_head_on_the_pillow() {
        let list = people::load_plain();
        for body in list.iter().take(2) {
            for pose in [SIDE, BACK, 2] {
                let a = Anim { rest: 1.0, lay: pose, ..Anim::new(1) };
                let f = lying(pose, 0.0);
                let j: Vec<V3> = body.joints(&body.pose(&a).bones).into_iter().map(|p| f.point(p)).collect();
                for k in [0usize, 2, 4, 8, 9, 13, 14, 17, 18, 21, 22] {
                    let p = j.at(k);
                    assert!((-0.06..0.62).contains(&p.y), "pose {pose} joint {k} height {}", p.y);
                    assert!(p.x.abs() < 0.62 && (-0.9..1.12).contains(&p.z), "pose {pose} joint {k} off the bed {p:?}");
                }
                assert!((0.6..1.1).contains(&j.at(4).z), "pose {pose} head at {:?}", j.at(4));
            }
        }
    }
    #[test]
    fn the_arm_along_the_body_lies_clear_of_it() {
        let list = people::load_plain();
        let nearest = |a: &[V3], b: &[V3]| a.iter().flat_map(|p| b.iter().map(move |q| (*p - *q).len())).fold(f32::MAX, f32::min);
        let hands: Vec<_> = [(people::NIGHT, -0.4, 0), (crate::spouse::NIGHT, 0.4, 1)]
            .into_iter()
            .filter_map(|(k, x, side)| {
                let body = list.get(k)?;
                let (f, a) = Roll::still(2).lie(body, x);
                let [hand, lap] = body.hand_and_lap(&body.pose(&a).bones, side).map(|l| l.into_iter().map(|p| f.point(p)).collect::<Vec<_>>());
                let gap = nearest(&hand, &lap);
                println!("body {k}: hand {gap} from the hip");
                Some((hand, gap))
            })
            .collect();
        let between = hands.first().zip(hands.last()).map_or(0.0, |(a, b)| nearest(&a.0, &b.0));
        println!("hands {between} apart");
        assert!(hands.len() == 2 && hands.iter().all(|h| h.1 > 0.03) && between > 0.03);
    }
    #[test]
    fn a_couple_keeps_arms_and_legs_apart() {
        let list = people::load_plain();
        let place = v3(-0.4, 1.6, 0.0);
        let limbs = |k: usize, pose: usize, x: f32| {
            let along = |body: &Body| {
                let (f, a) = Roll::still(pose).lie(body, x);
                let j = body.joints(&body.pose(&a).bones);
                let bone = |(a, b): (usize, usize)| (0..=6).map(move |i| (a, b, i as f32 / 6.0));
                [(7, 8), (8, 9), (12, 13), (13, 14), (16, 17), (17, 18), (20, 21), (21, 22)].into_iter().flat_map(bone).map(|(a, b, t)| f.point(j.at(a).lerp(j.at(b), t))).collect::<Vec<_>>()
            };
            list.get(k).map(along).unwrap_or_default()
        };
        for pose in [SIDE, BACK, 2] {
            let (him, her) = (limbs(people::NIGHT, pose, place.x), limbs(crate::spouse::NIGHT, pose, wife_place(place).x));
            let near = him.iter().flat_map(|p| her.iter().map(move |q| (*p - *q).len())).fold(f32::MAX, f32::min);
            assert!(near > 0.1, "pose {pose}: limbs come within {near}");
        }
    }
    #[test]
    fn a_couple_shares_the_bed_however_they_lie() {
        let list = people::load_plain();
        let place = v3(-0.4, 1.6, 0.0);
        let skin = |k: usize, pose: usize, x: f32| {
            let lie = |body: &Body| {
                let (f, a) = Roll::still(pose).lie(body, x);
                body.surface(&body.pose(&a).bones).into_iter().map(|p| f.point(p)).collect::<Vec<_>>()
            };
            list.get(k).map(lie).unwrap_or_default()
        };
        for pose in [SIDE, BACK, 2] {
            let (him, her) = (skin(people::NIGHT, pose, place.x), skin(crate::spouse::NIGHT, pose, wife_place(place).x));
            assert!(!him.is_empty() && !her.is_empty());
            let edge = him.iter().chain(&her).map(|p| p.x.abs()).fold(0.0, f32::max);
            println!("edge {edge}");
            assert!(edge < 0.86, "pose {pose}: somebody hangs over the edge, {edge}");
            // Skin of one inside the other shows as points closer than their own thickness in many places.
            let close = him.iter().step_by(5).filter(|p| her.iter().step_by(5).any(|q| (**p - *q).len2() < 0.0004)).count();
            println!("pose {pose} close {close}");
            assert!(close < 12, "pose {pose}: {close} points touch");
        }
    }
}
