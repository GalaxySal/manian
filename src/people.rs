use crate::bikes::Saddle;
use crate::face::{self, Face, Grip};
use crate::ffi::{self, SkinVertex, Vertex};
use crate::hair::Scalp;
use crate::math::*;
use crate::render::{Skin, SkinGpu};
use crate::typist::Touch;
use std::rc::Rc;

pub const DATA: &[u8] = include_bytes!("../assets/people.bin");
pub const BONES: usize = 66;
/// The bones above and two more, one at each hip.
pub const RIG: usize = BONES + 2;
/// Upper legs, left and right.
const THIGHS: [u8; 2] = [16, 20];
/// Matches the joint order written by `tools/bake`.
const PARENT: [usize; BONES] = [
    0, 0, 1, 2, 3, 4, 2, 6, 7, 8, 9, 2, 11, 12, 13, 14, 0, 16, 17, 18, 0, 20, 21, 22, 9, 24, 25, 9, 27, 28, 10, 30, 9, 32, 33, 9, 35, 36, 14, 38, 39, 14, 41, 42, 15, 44, 14, 46, 47, 14, 49, 50, 4, 4,
    4, 4, 4, 4, 4, 4, 4, 5, 4, 4, 4, 4,
];
const FINGERS: [usize; 2] = [24, 38];
const FACE: usize = 52;
/// Turn that brings the upper lid down over the eye.
const LID: f32 = 0.52;
const X: V3 = v3(1.0, 0.0, 0.0);
const Z: V3 = v3(0.0, 0.0, 1.0);

pub struct Body {
    pub female: bool,
    joints: [V3; BONES],
    lods: [Rc<SkinGpu>; 3],
    /// Points of the trunk, measured from the chest joint.
    trunk: Vec<V3>,
    /// Points of the coarse skin with the bones that carry them.
    hull: Vec<SkinVertex>,
    /// Half the width of the dressed hips.
    flank: f32,
}
/// Height of the resting hand on the belly, from the chest joint.
const BELLY: f32 = -0.17;
impl Body {
    /// How far the clothes stand out from the chest joint near a point, on the breast (-1) or the back (1).
    pub fn girth(&self, x: f32, y: f32, side: f32) -> f32 {
        self.trunk.iter().filter(|p| (p.x - x).abs() < 0.03 && (p.y - y).abs() < 0.03).map(|p| p.z * side).fold(0.0, f32::max)
    }
}

pub struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at_checked(n).unwrap_or((self.0, &[]));
        self.0 = b;
        a
    }
    pub fn bytes<const K: usize>(&mut self) -> [u8; K] {
        self.take(K).try_into().unwrap_or([0; K])
    }
    pub fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.bytes())
    }
    pub fn f32(&mut self) -> f32 {
        f32::from_le_bytes(self.bytes())
    }
    pub fn v3(&mut self) -> V3 {
        v3(self.f32(), self.f32(), self.f32())
    }
}

type Raw = (Vec<SkinVertex>, Vec<u16>);
pub struct Plain {
    female: bool,
    joints: [V3; BONES],
    lods: [Raw; 3],
}
/// The bodies, and the scalps of Selim and Defne.
pub fn parse(data: &[u8]) -> (Vec<Plain>, [Scalp; 2]) {
    let mut r = Reader(data);
    let n = r.u32().min(64);
    let bodies: Vec<Plain> = (0..n)
        .map(|_| {
            let female = r.bytes::<4>().at(0) == 1;
            let joints = std::array::from_fn(|_| r.v3());
            let lods = std::array::from_fn(|_| {
                let (nv, ni) = ((r.u32() as usize).min(r.0.len() / 36), (r.u32() as usize).min(r.0.len() / 2));
                let mut verts: Vec<SkinVertex> =
                    (0..nv).map(|_| SkinVertex { v: Vertex { pos: r.v3().arr(), nrm: r.bytes(), uv: [r.f32(), r.f32()], col: r.bytes() }, bones: r.bytes(), weights: r.bytes() }).collect();
                verts.iter_mut().for_each(round_hips);
                let idx: Vec<u16> = (0..ni).map(|_| u16::from_le_bytes(r.bytes())).collect();
                if ni % 2 == 1 {
                    r.take(2);
                }
                (verts, idx)
            });
            Plain { female, joints, lods }
        })
        .collect();
    let (his, mut hers) = (Scalp::read(&mut r), Scalp::read(&mut r));
    if let Some(b) = bodies.get(crate::spouse::BODY) {
        hers.drape(b.lods.iter().take(1).flat_map(|l| &l.0).map(|v| {
            let ([x, y, z], [a, b, c, _]) = (v.v.pos, v.v.nrm.map(|n| f32::from(n) / 127.5 - 1.0));
            (v3(x, y, z), v3(a, b, c).norm())
        }));
    }
    (bodies, [his, hers])
}
/// Hands the skin shared by the pelvis and an upper leg to the bone between them, which keeps the hip full when the leg folds.
fn round_hips(v: &mut SkinVertex) {
    let slot = |v: &SkinVertex, b: u8| v.bones.iter().zip(v.weights).position(|(x, w)| *x == b && w > 0);
    for (k, thigh) in THIGHS.into_iter().enumerate() {
        let (Some(a), Some(b)) = (slot(v, 0), slot(v, thigh)) else { continue };
        let (wa, wb) = (v.weights.at(a), v.weights.at(b));
        let m = wa.min(wb);
        let free = v.weights.iter().position(|w| *w == 0).unwrap_or(if wa < wb { a } else { b });
        put(&mut v.weights, a, wa - m);
        put(&mut v.weights, b, wb - m);
        // Without a free slot the emptied one takes both halves.
        put(&mut v.bones, free, (BONES + k) as u8);
        put(&mut v.weights, free, m.saturating_mul(2));
    }
}
/// The bone that carries most of a point.
fn carrier(v: &SkinVertex) -> usize {
    v.bones.iter().zip(v.weights).max_by_key(|x| x.1).map_or(0, |x| usize::from(*x.0))
}
const LAP: [usize; 5] = [0, THIGHS[0] as usize, THIGHS[1] as usize, BONES, BONES + 1];
fn flank(b: &Plain) -> f32 {
    let low = b.joints.at(0).y - 0.2..b.joints.at(0).y + 0.05;
    b.lods.iter().take(1).flat_map(|l| &l.0).filter(|v| low.contains(&v.v.pos.at(1)) && LAP.contains(&carrier(v))).map(|v| v.v.pos.at(0).abs()).fold(0.0, f32::max)
}
fn hull(b: &Plain) -> Vec<SkinVertex> {
    b.lods.get(1).map(|l| l.0.clone()).unwrap_or_default()
}
/// Bodies without their meshes, for checks that need no graphics.
#[cfg(test)]
pub fn load_plain() -> Vec<Body> {
    let (list, _) = parse(DATA);
    list.into_iter().map(|b| Body { female: b.female, joints: b.joints, trunk: Vec::new(), hull: hull(&b), flank: flank(&b), lods: Default::default() }).collect()
}
pub fn load() -> (Vec<Body>, [Scalp; 2]) {
    let (mut bodies, mut scalps) = parse(DATA);
    // A file from an older version lacks bodies or hair roots and is passed over.
    if let Ok(own) = std::fs::read("mods/people.bin") {
        let (b, s) = parse(&own);
        if b.len() == bodies.len() && !s.iter().any(Scalp::bald) {
            (bodies, scalps) = (b, s);
        }
    }
    let up = |(v, i): Raw| Rc::new(SkinGpu { vb: ffi::buffer(0, &v), ib: ffi::buffer(1, &i), count: i.len() as u32 });
    let trunk = |b: &Plain| {
        let (c, near) = (b.joints.at(2), |p: &V3| p.x.abs() < 0.2 && p.y.abs() < 0.3);
        b.lods.iter().take(1).flat_map(|l| &l.0).map(|v| v.v.pos).map(|[x, y, z]| v3(x, y, z) - c).filter(near).collect()
    };
    (bodies.into_iter().map(|b| Body { female: b.female, joints: b.joints, trunk: trunk(&b), hull: hull(&b), flank: flank(&b), lods: b.lods.map(up) }).collect(), scalps)
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Hold {
    #[default]
    None,
    Pistol,
    Long,
}

/// Everything the pose depends on; owners advance it with `step`.
#[derive(Clone, Copy, Default)]
pub struct Anim {
    pub phase: f32,
    pub speed: f32,
    pub dir: V2,
    pub crouch: f32,
    pub aim: f32,
    pub pitch: f32,
    pub hold: Hold,
    pub air: f32,
    pub sit: f32,
    /// Set on a two-wheeler: where the hands and feet go.
    pub saddle: Option<Saddle>,
    pub steer: f32,
    pub fall: f32,
    pub bout: Stance,
    pub recoil: f32,
    pub reload: f32,
    pub fear: f32,
    pub phone: f32,
    /// Whether the phone is at the ear rather than in front of the eyes, 0..1.
    pub call: f32,
    /// Both arms round a box, 0..1.
    pub carry: f32,
    /// Bent over and cutting with a sickle; resting in an armchair; a cup in the right hand, and how close it is to the lips.
    pub reap: f32,
    pub lounge: f32,
    pub cup: f32,
    pub sip: f32,
    /// Seen through the drinker's own eyes the cup is held higher, so it stays in view.
    pub shown: f32,
    /// Right hand on the handle of a pot at `reach`.
    pub pour: f32,
    pub reach: V3,
    /// Right hand holding a curtain or a chain at `reach`.
    pub pull: f32,
    /// Both hands on a bar at `reach`.
    pub grab: f32,
    /// Arms round somebody standing close, 0..1.
    pub hug: f32,
    /// Hand signals to traffic: how far they are given, and where the hands are.
    pub signal: f32,
    pub hands: [V3; 2],
    pub look: f32,
    /// Fingers on a keyboard.
    pub touch: Touch,
    /// Face down, the left side is the one spread out.
    pub flip: bool,
    /// Lying in bed, in which of the ways to sleep, and how far the eyes have closed.
    pub rest: f32,
    pub lay: usize,
    /// The way being rolled over into, and how far.
    pub over: (usize, f32),
    pub drowse: f32,
    /// Sideways tilt into a turn, forward tilt while gaining speed, and knee give after landing.
    pub lean: f32,
    pub surge: f32,
    pub thud: f32,
    /// Right foot swinging through a ball, 1 at the start; both arms thrown up.
    pub kick: f32,
    pub joy: f32,
    /// Right arm straight up, with a card or a flag in the hand.
    pub raise: f32,
    /// Swimming: in water, lying flat, below the surface, and the climb angle.
    pub swim: f32,
    pub flat: f32,
    pub under: f32,
    pub climb: f32,
    pub face: Face,
    pub time: f32,
    pub seed: f32,
}
/// A body in a fight. Points are in the frame of whoever strikes, before any spin.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stance {
    /// Fists up and feet apart, 0..1; and how far the fists have opened to take hold.
    pub guard: f32,
    pub open: f32,
    /// Where the left and the right hand and foot go, and how surely.
    pub hands: [(V3, f32); 2],
    pub feet: [(V3, f32); 2],
    /// Turn of the shoulders, bend forward, tip to the left, hips lowered in metres.
    pub twist: f32,
    pub bow: f32,
    pub tip: f32,
    pub drop: f32,
    /// Whole-body turn about the upright, and head over heels backwards about the hips.
    pub spin: f32,
    pub tumble: f32,
    /// Hips on the floor, 0..1; hips thrown up in metres; head knocked back.
    pub low: f32,
    pub lift: f32,
    pub reel: f32,
}
impl Anim {
    pub fn new(seed: u32) -> Self {
        let s = unit(hash(seed));
        Self { seed: s, phase: s, time: s * 40.0, dir: v2(0.0, 1.0), ..Self::default() }
    }
    /// One of three values by the way of lying, blended while rolling over.
    fn lain(&self, v: [f32; 3]) -> f32 {
        lerp(v.at(self.lay), v.at(self.over.0), self.over.1)
    }
    pub fn cycle(speed: f32) -> f32 {
        0.8 + 0.32 * speed
    }
    /// `vel` is the local ground velocity: x right, y forward.
    pub fn step(&mut self, vel: V2, dt: f32) {
        let v = vel.len();
        self.time += dt;
        self.kick = (self.kick - dt * 2.6).max(0.0);
        self.speed = damp(self.speed, v, 9.0, dt);
        if v > 0.15 {
            self.dir = self.dir.lerp(vel.norm(), 1.0 - (-9.0 * dt).exp());
        }
        let rate = self.speed / Self::cycle(self.speed);
        let stroke = lerp(0.62, lerp(0.3 + self.speed * 0.24, 0.22 + self.speed * 0.26, self.under), self.flat);
        self.phase = (self.phase + lerp(rate, stroke, self.swim) * dt).fract();
        self.surge = damp(self.surge, ((v - self.speed) * 0.09).clamp(-0.2, 0.22), 10.0, dt);
        self.thud = damp(self.thud, 0.0, 7.0, dt);
        self.recoil = damp(self.recoil, 0.0, 11.0, dt);
        self.face.effort = damp(self.face.effort, smooth(4.2, 6.2, self.speed) * (1.0 - self.swim), 0.6, dt);
        self.face.step(self.time, self.seed, dt);
    }
}

pub struct Posed {
    pub bones: Vec<[f32; 4]>,
    pub hand: Xf,
    /// Crown of the head, for anything worn on it.
    pub crown: Xf,
    /// Between the shoulder blades, for lettering on a vest.
    pub chest: Xf,
    /// Whatever the right hand drinks from, upright.
    pub cup: Xf,
    /// Left and right wrist, for gloves.
    pub fists: [Xf; 2],
}

/// Eased interpolation through (time, position) keys over 0..1.
fn track(keys: &[(f32, V3)], t: f32) -> V3 {
    let mut last = keys.first().copied().unwrap_or_default();
    for k in keys {
        if t < k.0 {
            return last.1.lerp(k.1, smooth(last.0, k.0, t));
        }
        last = *k;
    }
    last.1
}

fn basis(d: V3, hint: V3) -> Xf {
    let y = d.norm();
    let x = y.cross(hint).norm();
    Xf { x, y, z: x.cross(y), t: V3::default() }
}
fn turn(from: Xf, to: Xf) -> Xf {
    let col = |v: V3| to.dir(from.inv_dir(v));
    Xf { x: col(X), y: col(UP), z: col(Z), t: V3::default() }
}
/// Returns the joint position and the reachable end for a two-bone limb.
fn reach(a: V3, target: V3, pole: V3, l1: f32, l2: f32) -> (V3, V3) {
    let d = target - a;
    let len = d.len().clamp((l1 - l2).abs() + 0.02, (l1 + l2) * 0.998);
    let n = d.norm();
    let c = (l1 * l1 + len * len - l2 * l2) / (2.0 * len);
    let h = (l1 * l1 - c * c).max(0.0).sqrt();
    let side = (pole - n * pole.dot(n)).norm();
    (a + n * c + side * h, a + n * len)
}
pub fn about(n: V3, a: f32) -> Xf {
    let (s, c) = a.sin_cos();
    let col = |v: V3| v * c + n.cross(v) * s + n * (n.dot(v) * (1.0 - c));
    Xf { x: col(X), y: col(UP), z: col(Z), t: V3::default() }
}
fn swing(a: f32, out: f32) -> V3 {
    v3(out.sin(), -a.cos() * out.cos(), -a.sin() * out.cos())
}

/// Where the fingers point while holding a cup.
const CUP_TO: V3 = v3(-0.5, 0.05, -0.864);

impl Body {
    fn j(&self, i: usize) -> V3 {
        self.joints.at(i)
    }

    /// Bends every finger about its own knuckle axis, taken from the joints of the bound hand.
    fn fingers(&self, g: &mut [Xf; BONES], side: usize, grip: Grip, stir: impl Fn(f32) -> f32) {
        let (hand, f) = (9 + side * 5, FINGERS.at(side));
        let [base, tip, index, middle, ring, little, spread] = grip;
        let (first, last) = (self.j(f + 3), self.j(f + 11));
        let across = (first - last).norm();
        let n = (first - self.j(hand)).cross(last - self.j(hand)).norm();
        let palm = if n.y > 0.0 { n * -1.0 } else { n };
        let mut set = |i: usize, r: Xf| {
            let p = PARENT.at(i);
            let parent = g.get(p).copied().unwrap_or_default();
            put(g, i, parent.then(Xf { t: self.j(i) - self.j(p), ..r }));
        };
        let rows = [([f + 3, f + 4, f + 5], index, 1.5f32), ([hand + 1, f + 6, f + 7], middle, 0.5), ([f + 8, f + 9, f + 10], ring, -0.5), ([f + 11, f + 12, f + 13], little, -1.5)];
        for (k, ([a, b, c], curl, place)) in rows.into_iter().enumerate() {
            let along = (self.j(b) - self.j(a)).norm();
            let bend = along.cross(palm).norm();
            let curl = curl + stir(k as f32);
            let fan = spread * place * palm.cross(along).dot(across).signum();
            set(a, about(palm, fan).then(about(bend, curl * 0.85)));
            set(b, about(bend, curl * 1.1));
            set(c, about(bend, curl * 0.72));
        }
        let (a, b, c) = (f, f + 1, f + 2);
        let along = (self.j(b) - self.j(a)).norm();
        let goal = self.j(hand + 1) + palm * 0.045 - self.j(a);
        let close = along.cross(goal).norm();
        let tip = tip + stir(4.0);
        set(a, about(close, base));
        set(b, about(close, tip * 0.8));
        set(c, about(close, tip));
    }

    /// Bends a finger and turns it at its knuckle until its tip is at `goal`.
    fn point(&self, g: &mut [Xf; BONES], side: usize, k: usize, goal: V3) {
        let hand = 9 + side * 5;
        let f = FINGERS.at(side);
        let [a, b, c] = [[f + 3, f + 4, f + 5], [hand + 1, f + 6, f + 7], [f + 8, f + 9, f + 10], [f + 11, f + 12, f + 13], [f, f + 1, f + 2]].at(k % 5);
        let (root, held) = (g.at(a).t, g.at(PARENT.at(a)));
        let (one, two) = (self.j(b) - self.j(a), self.j(c) - self.j(b));
        let (first, last) = (self.j(f + 3), self.j(f + 11));
        let n = (first - self.j(hand)).cross(last - self.j(hand)).norm();
        let palm = if n.y > 0.0 { n * -1.0 } else { n };
        let to = if k == 4 { self.j(hand + 1) + palm * 0.045 - self.j(a) } else { palm };
        let bend = one.cross(to).norm();
        let shape = |d: f32| {
            let (m, e) = (about(bend, d), about(bend, d * 0.65));
            let end = m.then(e);
            (m, e, one + m.dir(two) + end.dir(two * 0.85))
        };
        // The more it bends, the nearer the tip comes to the knuckle.
        let far = (goal - root).len();
        let (mut lo, mut hi) = (0.05f32, 1.9f32);
        for _ in 0..14 {
            let mid = (lo + hi) * 0.5;
            if shape(mid).2.len() > far {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (m, e, tip) = shape((lo + hi) * 0.5);
        let (from, to) = (held.dir(tip).norm(), (goal - root).norm());
        let r = about(from.cross(to).norm(), from.dot(to).clamp(-1.0, 1.0).acos());
        put(g, a, Xf { t: root, ..r.then(Xf { t: V3::default(), ..held }) });
        for (i, p, off, x) in [(b, a, one, m), (c, b, two, e)] {
            let next = g.at(p).then(Xf { t: off, ..x });
            put(g, i, next);
        }
    }
    /// The pad of a finger; 0 is the index finger, 3 the little one and 4 the thumb.
    fn tip(&self, g: &[Xf; BONES], side: usize, k: usize) -> V3 {
        let f = FINGERS.at(side);
        let (b, c) = [(f + 4, f + 5), (f + 6, f + 7), (f + 9, f + 10), (f + 12, f + 13), (f + 1, f + 2)].at(k % 5);
        let last = self.j(c) - self.j(b);
        g.at(c).point(last * 0.85)
    }
    pub fn pose(&self, a: &Anim) -> Posed {
        let mut g = [Xf::ID; BONES];
        let land = 1.0 - a.swim;
        let run = smooth(1.9, 3.5, a.speed) * land;
        let w = a.bout;
        let mv = smooth(0.05, 0.7, a.speed) * land * (1.0 - a.sit) * (1.0 - a.air) * (1.0 - smooth(0.0, 0.3, a.fall));
        let ph = a.phase * TAU;
        let breath = (a.time * (1.5 + a.speed * 0.3)).sin();
        let shift = (a.time * 0.37 + a.seed * 9.0).sin() * (1.0 - mv) * (1.0 - a.sit) * (1.0 - a.aim * 0.7) * (1.0 - a.rest);
        let crouch = a.crouch.max(a.fear * 0.35).max(a.reap * 0.5);
        let swish = (a.time * 3.4).sin();
        let fwd = a.dir.y;

        let duty = lerp(0.62, 0.36, run);
        let amp = (Anim::cycle(a.speed) * duty * 0.5).min(0.5) * mv;
        let bob = (ph * 2.0 + 0.9).cos() * lerp(0.018, -0.045, run) * mv;
        let hip = self.j(0);
        let drop = 0.003 + mv * lerp(0.03, 0.05, run) + crouch * 0.42 + a.thud * 0.2 + shift.abs() * 0.004 + a.air * 0.05 + w.drop + w.guard * 0.07;
        let mut hips = Xf::axis(UP, ph.cos() * 0.1 * mv * fwd)
            .then(Xf::axis(X, -(0.03 + run * 0.13 + crouch * 0.22) * mv.max(crouch) * fwd.signum() - a.surge * land * fwd - a.thud * 0.22))
            .then(Xf::axis(Z, ph.sin() * if self.female { 0.07 } else { 0.04 } * mv + shift * 0.04 + a.lean + w.tip));
        hips.t = v3(hip.x + shift * 0.03 + ph.sin() * 0.018 * mv, hip.y - drop + bob, hip.z);
        if a.sit > 0.0 {
            hips.t = hips.t.lerp(v3(0.0, 0.0, 0.0), a.sit);
            hips = Xf { t: hips.t, ..Xf::axis(X, a.saddle.map_or(0.2 - a.lounge * 0.06, |s| -s.bend * 0.55) * a.sit) };
        }
        if a.rest > 0.0 {
            // Between the edge of the bed and lying in it the hips stay the pivot.
            hips = Xf { t: hip * (1.0 - a.sit), ..Xf::axis(X, 0.14 * a.sit) };
        }
        put(&mut g, 0, hips);

        let twist = a.reap * swish * 0.28 - ph.cos() * lerp(0.13, 0.22, run) * mv * fwd + w.twist - if a.hold == Hold::Long { a.aim * 0.35 } else { 0.0 };
        let bend = -w.bow - w.guard * 0.08 - (run * 0.06 + crouch * 0.45 + a.fear * 0.25) + a.aim * a.pitch * 0.4 - a.reap * 0.95
            + a.sip * 0.05
            + breath * (0.008 + a.rest * 0.012)
            + a.lain([-0.6, -0.05, 0.04]) * a.rest
            + a.saddle.map_or(a.sit * 0.02, |s| -s.bend * 0.9);
        // The rider's face stays up whatever the back does.
        let raise = a.saddle.map_or(0.0, |s| s.bend * 0.5);
        let chain = |g: &mut [Xf; BONES], i: usize, r: Xf| {
            let p = PARENT.at(i);
            let parent = g.get(p).copied().unwrap_or_default();
            put(g, i, parent.then(Xf { t: self.j(i) - self.j(p) + r.t, ..r }));
        };
        chain(&mut g, 1, Xf::axis(UP, twist * 0.45).then(Xf::axis(X, bend * 0.5)).then(Xf::axis(Z, -shift * 0.03)));
        chain(&mut g, 2, Xf::axis(UP, twist * 0.55).then(Xf::axis(X, bend * 0.5 + breath * 0.01)));
        let glance = (a.time * 0.21 + a.seed * 31.0).sin() * (a.time * 0.53 + a.seed * 7.0).sin() * 0.45 * (1.0 - a.aim) * (1.0 - a.touch.on * 0.85) * (1.0 - mv * 0.6) * (1.0 - a.rest);
        // Face down the head turns to one side to breathe.
        let counter = -twist + glance + a.look + a.lain([0.0, 0.14, if a.flip { -1.25 } else { 1.25 }]) * a.rest;
        // Freestyle: the right arm's angle decides body roll and when the head turns to breathe.
        let crawl = a.swim * a.flat * (1.0 - a.under);
        let sweep = |t: f32| if t < 0.55 { smooth(0.0, 0.55, t) * PI } else { PI + (t - 0.55) / 0.45 * PI };
        let right = sweep((a.phase + 0.5).fract()).sin();
        let flat = a.swim * a.flat;
        let gasp = (right.min(0.0) * 0.75 - 0.3 * right) * crawl;
        let nape = flat * lerp(0.2, 0.34, a.under) + w.reel * 0.3;
        chain(&mut g, 3, Xf::axis(UP, counter * 0.4 + gasp * 0.4).then(Xf::axis(X, -bend * 0.35 + a.pitch * 0.2 * (1.0 - flat) + nape + raise * 0.5)));
        chain(
            &mut g,
            4,
            Xf::axis(UP, counter * 0.6 + gasp * 0.6)
                .then(Xf::axis(X, nape + raise * 0.5))
                .then(Xf::axis(X, -bend * 0.4 + a.pitch * 0.35 - a.phone * (1.0 - a.call) * 0.35 + a.sip * 0.16 + a.reap * 0.35 + run * 0.06)),
        );
        let look = v2(a.look, a.pitch * (1.0 - flat) - nape * 0.6);
        let mut f = a.face.pull(a.time, a.seed, smooth(0.6, 1.0, a.fall), a.under * a.swim, look);
        f.lid = lerp(f.lid, 1.0, a.drowse);
        chain(&mut g, 5, Xf::axis(X, -f.jaw));
        for (k, s) in [(0usize, -1.0f32), (1, 1.0)] {
            // The corner hangs between both jaws, so it takes half of the drop.
            let sag = f.jaw * 0.04;
            chain(&mut g, FACE + k, Xf { t: v3(-s * f.brow.x, f.brow.y, 0.0), ..Xf::axis(Z, s * f.brow_turn) });
            chain(&mut g, FACE + 2 + k, Xf { t: v3(0.0, 0.0, f.lid.max(0.0) * -0.0017), ..Xf::axis(X, -f.lid * LID) });
            chain(&mut g, FACE + 4 + k, Xf::axis(X, f.low * 0.16));
            chain(&mut g, FACE + 6 + k, Xf::axis(UP, f.gaze.x).then(Xf::axis(X, f.gaze.y)));
            chain(&mut g, FACE + 10 + k, Xf { t: v3(s * f.corner.x, f.corner.y - sag, f.corner.z), ..Xf::ID });
            chain(&mut g, FACE + 12 + k, Xf { t: v3(s * f.cheek.x, f.cheek.y - sag * 0.4, 0.0), ..Xf::ID });
        }
        chain(&mut g, FACE + 8, Xf { t: v3(0.0, f.upper.y, -f.upper.x), ..Xf::ID });
        chain(&mut g, FACE + 9, Xf { t: v3(0.0, f.lower.y, -f.lower.x), ..Xf::ID });

        let chest = g.at(2);
        // Halfway between the eyes, turning with the head.
        let ear = Xf { t: g.at(4).point(self.j(52).lerp(self.j(53), 0.5) - self.j(4)), ..g.at(4) };
        let aim = Xf::axis(X, a.pitch);
        let shoulder_mid = chest.point((self.j(7) + self.j(12)) * 0.5 - self.j(2));
        let kick = v3(0.0, a.recoil * 0.035, a.recoil * 0.07);
        let muzzle = |p: V3| shoulder_mid + aim.dir(p + kick);
        let gun = if a.hold == Hold::Long { aim.then(Xf::axis(UP, (1.0 - a.aim) * 0.9)).then(Xf::axis(X, -(1.0 - a.aim) * 0.3)) } else { aim };
        let firm = match a.hold {
            Hold::None => 0.0,
            Hold::Pistol => a.aim,
            Hold::Long => 1.0,
        } * (1.0 - a.fear);
        let mut palm = V3::default();
        for (side, s) in [(1usize, 1.0f32), (0, -1.0)] {
            let b = 6 + side * 5;
            let reach_out = self.j(b + 4) - self.j(b + 3);
            let back = v3(0.82 * s, 0.56, 0.0);
            let bind = basis(reach_out, back);
            let (cl, sh, el, wr) = (self.j(b), self.j(b + 1), self.j(b + 2), self.j(b + 3));
            chain(&mut g, b, Xf::axis(Z, s * (a.aim * 0.06 + a.fear * 0.2 + breath * 0.008)));
            let top = g.at(b).point(sh - cl);
            let (l1, l2) = ((el - sh).len(), (wr - el).len());
            let sw = -s * ph.cos() * lerp(0.34, 0.28 + a.speed.min(6.6) * 0.06, run) * mv * fwd - 0.16 * run * mv;
            let fold = lerp(0.18 + sw.max(0.0) * 0.6, 1.5 + sw * 0.3, run * mv) + a.air * 0.6;
            let out = 0.1 + crouch * 0.12 + a.air * 0.45 + (1.0 - mv) * 0.03;
            let (up, low) = (swing(sw + 0.03 - a.air * 0.2, out * s), swing(sw + fold, s * lerp(out * 0.6, -0.25, run * mv)));
            let mut target = top + chest.dir(up * l1 + low * l2);
            let mut pole = chest.dir(v3(s * 0.25, -0.1, 1.0));
            let mix = |t: &mut V3, p: V3, k: f32| *t = t.lerp(p, k);
            if a.swim > 0.0 {
                let l = l1 + l2;
                let w = ph + if side == 1 { PI } else { 0.0 };
                let tread = v3(s * (0.3 + 0.17 * w.sin()), -0.2 - 0.03 * w.cos(), -0.34 - 0.08 * w.cos());
                let ang = sweep((a.phase + side as f32 * 0.5).fract());
                let (sn, cs) = ang.sin_cos();
                let r = l * (0.97 - if sn > 0.0 { 0.3 } else { 0.42 } * sn.abs());
                let free = v3(s * (0.02 + 0.16 * sn.abs()), r * cs, -r * sn);
                let glide = v3(s * -0.1, l * 0.97, -0.04);
                let keys = [(0.0, glide), (0.28, glide), (0.5, v3(s * 0.4, l * 0.42, -0.12)), (0.66, v3(s * 0.12, -0.02, -0.3)), (0.74, v3(s * -0.06, 0.1, -0.3)), (0.95, glide), (1.0, glide)];
                let stroke = free.lerp(track(&keys, a.phase), a.under);
                let p = tread.lerp(stroke, a.flat);
                mix(&mut target, top + chest.dir(p), a.swim);
                let bent = if sn < 0.0 { v3(s * 0.7, 0.1, 1.0) } else { v3(s, 0.35, 0.25) }.lerp(v3(s, 0.1, 0.35), a.under);
                pole = pole.lerp(chest.dir(v3(s * 0.8, -0.7, 0.5).lerp(bent, a.flat)), a.swim);
            }
            let grip = match a.hold {
                Hold::None => target,
                Hold::Pistol if side == 1 => muzzle(v3(0.07, 0.01, -0.5)),
                Hold::Pistol => palm + gun.dir(v3(-0.055, -0.035, 0.07)),
                Hold::Long if side == 1 => muzzle(v3(0.13, -0.05, -0.24)),
                Hold::Long => palm + gun.dir(v3(-0.035, -0.02, -0.19)),
            };
            if a.hold == Hold::Long {
                let carry = chest.point(if side == 1 { v3(0.17, -0.16, -0.24) } else { V3::default() });
                mix(&mut target, if side == 1 { carry } else { grip }, 1.0 - a.aim);
            }
            mix(&mut target, grip, a.aim);
            if a.aim > 0.0 {
                pole = pole.lerp(v3(s * 0.8, -1.0, 0.25), a.aim);
            }
            let mut hold = if side == 1 { firm.max(a.cup) } else { firm };
            if side == 0 && a.reload > 0.0 {
                hold *= 1.0 - (a.reload * PI).sin();
                let k = (a.reload * PI).sin();
                mix(&mut target, chest.point(v3(-0.05, -0.3 - 0.1 * (a.reload * TAU).sin(), -0.2)), k);
            }
            if w.guard > 0.0 {
                let sway = v3(0.0, (a.time * 5.0 + s).sin() * 0.008, 0.0);
                mix(&mut target, chest.point(v3(s * 0.1, 0.2, if side == 1 { -0.24 } else { -0.33 }) + sway), w.guard);
                pole = pole.lerp(v3(s * 0.4, -1.0, 0.15), w.guard);
            }
            let blow = w.hands.at(side);
            if blow.1 > 0.0 {
                mix(&mut target, blow.0, blow.1);
                pole = pole.lerp(v3(s * 0.8, -0.8, 0.2), blow.1);
            }
            mix(&mut target, g.at(4).point(v3(s * 0.17, 0.05, -0.05)), a.fear * (1.0 - a.aim));
            if side == 1 {
                mix(&mut target, chest.point(v3(0.06, 0.12, -0.3)).lerp(ear.point(v3(0.135, -0.15, 0.035)), a.call), a.phone * (1.0 - a.aim));
                pole = pole.lerp(v3(0.7, -1.0, -0.1), a.phone * a.call);
            }
            mix(&mut target, chest.point(v3(s * 0.2, -0.2, -0.36)), a.carry);
            let wave = v3((a.time * 5.0 + s).sin() * 0.05, (a.time * 9.0).sin() * 0.05, 0.0);
            mix(&mut target, chest.point(v3(s * 0.34, 0.62, -0.1) + wave), a.joy);
            if side == 1 {
                mix(&mut target, chest.point(v3(0.22, 0.72, -0.16)), a.raise);
            }
            // The taller one holds the shoulders, the other the back.
            mix(&mut target, chest.point(v3(s * -0.04, if self.female { 0.12 } else { 0.0 } + s * 0.05, -0.4)), a.hug);
            pole = pole.lerp(v3(s, -0.3, 0.1), a.hug);
            // The left hand gathers the stalks, the right one draws the blade through them.
            let low = if side == 1 { v3(0.2 + 0.24 * swish, 0.42 + 0.05 * swish.abs(), -0.62 + 0.1 * swish) } else { v3(-0.16 + 0.05 * swish, 0.5, -0.66) };
            mix(&mut target, low, a.reap);
            mix(&mut target, if side == 1 { a.reach + v3(0.03, 0.0, 0.03) } else { v3(-0.17, 0.97, -0.38) }, a.pour);
            if side == 1 {
                mix(&mut target, a.reach, a.pull);
            }
            mix(&mut target, a.reach + v3(s * 0.25, -0.07, 0.02), a.grab);
            mix(&mut target, a.hands.at(side), a.signal);
            pole = pole.lerp(v3(s * 0.7, -1.0, -0.25), a.grab);
            let gest = a.face.talk * (1.0 - mv) * (1.0 - a.sit) * (1.0 - a.aim) * (1.0 - a.phone) * (1.0 - a.fear) * land * (1.0 - a.fall) * f32::from(a.hold == Hold::None);
            let beat = |f: f32| (a.time * f + a.seed * 40.0 + s).sin();
            if gest > 0.0 {
                let k = gest * if side == 1 { 0.9 } else { smooth(-0.2, 0.7, beat(0.7)) * 0.8 };
                mix(&mut target, chest.point(v3(s * (0.2 + 0.05 * beat(1.9)), -0.2 + 0.05 * beat(3.1) + 0.03 * beat(5.3), -0.26 - 0.05 * beat(2.3))), k);
            }
            if let Some(q) = a.saddle {
                target = hips.t + q.hands.at(side);
                pole = v3(s * 0.9, -0.75, 0.35);
            } else if a.sit > 0.0 {
                let (sn, cs) = (a.steer * 1.4 + if side == 0 { PI } else { 0.0 } + s * -0.35).sin_cos();
                let wheel = hips.t + v3(cs * 0.17, 0.33 + sn * 0.16, -0.45 - sn * 0.06);
                mix(&mut target, wheel.lerp(hips.t + v3(s * 0.17, 0.09, -0.3), a.lounge), a.sit * (1.0 - a.aim));
                pole = pole.lerp(v3(s * 0.6, -1.0, 0.1).lerp(v3(s * 0.9, -0.5, 0.7), a.lounge), a.sit);
            }
            if a.rest > 0.0 {
                let spot = |lay: usize| match (lay, side) {
                    (crate::sleep::SIDE, 1) => (chest.point(v3(0.06, 0.24, -0.25)), v3(-2.0, -0.6, -1.0)),
                    (crate::sleep::SIDE, _) => (chest.point(v3(0.12, 0.0, -0.36)), v3(-0.3, -1.0, -0.2)),
                    (crate::sleep::BACK, 1) => (chest.point(v3(0.1, BELLY, -0.035 - [0.1, 0.03, -0.04].map(|x| self.girth(x, BELLY, -1.0)).into_iter().fold(0.0, f32::max))), v3(1.0, 0.0, -0.2)),
                    (crate::sleep::BACK, _) => (hips.t + v3(-0.3, -0.04, 0.0), v3(-1.0, 0.0, 0.2)),
                    _ if (side == 1) != a.flip => (chest.point(v3(s * 0.23, 0.45, -0.03)), v3(s, -0.3, 0.0)),
                    _ => (hips.t + v3(s * (self.flank + if self.female { 0.1 } else { 0.06 }), -0.09, -0.02), v3(s, 0.0, 0.5)),
                };
                let ((p, out), (q, next)) = (spot(a.lay), spot(a.over.0));
                target = target.lerp(p.lerp(q, a.over.1), a.rest);
                pole = pole.lerp(out.lerp(next, a.over.1), a.rest);
            }
            if side == 1 && a.cup > 0.0 {
                // Lips at the rim: the cup is held a little below and in front of them.
                let mouth = g.at(4).point(self.j(FACE + 8) - self.j(4));
                let rest = chest.point(v3(0.13, -0.16, -0.31));
                mix(
                    &mut target,
                    rest.lerp(mouth + v3(0.045, -0.05, 0.005), smooth(0.0, 1.0, a.sip)) + v3(0.03, 0.42, -0.24).lerp(v3(0.0, -0.09, -0.24) + v3(0.0, 0.07, -0.15) * a.sit, a.sip) * a.shown
                        - CUP_TO * 0.07
                        + v3(0.028, 0.0, 0.0),
                    a.cup,
                );
                pole = pole.lerp(v3(0.75, -1.0, 0.1), a.cup);
            }
            // Typing, the hands lie flat over the keys and the wrists go wherever the fingertips need them.
            let flat = basis(v3(s * -0.12, -0.15, -1.0), v3(s * 0.55, 1.0, 0.0));
            // Where each finger goes: its own key at home, or the one it strikes, the rest of the hand following part of the way.
            let mut keys = [V3::default(); 5];
            if a.touch.on > 0.0 {
                put(&mut g, b + 3, turn(bind, flat));
                self.fingers(&mut g, side, face::KEYS, |_| 0.0);
                let rest = a.touch.rest.at(side);
                let home = |k: usize| rest + if k == 4 { v3(s * -0.012, 0.0, 0.034) } else { v3(s * 0.019 * k as f32, 0.0, 0.0) };
                let mine = a.touch.hand == side;
                let gap = a.touch.goal - home(a.touch.finger);
                let shift = if mine { v3(gap.x, 0.0, gap.z) * (a.touch.go * 0.85) } else { V3::default() };
                keys = std::array::from_fn(|k| if mine && k == a.touch.finger { home(k).lerp(a.touch.goal, a.touch.go) } else { home(k) + shift });
                target = target.lerp(rest + shift - self.tip(&g, side, 0), a.touch.on);
                pole = pole.lerp(v3(s * 0.55, -1.0, 0.25), a.touch.on);
            }
            let (elbow, end) = reach(top, target, pole, l1, l2);
            let hint = Z;
            let r1 = turn(basis(el - sh, hint), basis(elbow - top, pole));
            let r2 = turn(basis(wr - el, hint), basis(end - elbow, pole));
            put(&mut g, b + 1, Xf { t: top, ..r1 });
            put(&mut g, b + 2, Xf { t: elbow, ..r2 });
            let (to, over) = match (side, a.hold) {
                (1, _) if a.cup > 0.0 => (CUP_TO, v3(0.86, 0.1, -0.5)),
                (1, _) => (v3(-0.1, -0.12, -1.0), v3(1.0, 0.0, 0.0)),
                (_, Hold::Long) => (v3(0.35, 0.0, -1.0), v3(-0.35, -1.0, 0.0)),
                _ => (v3(0.45, -0.1, -1.0), v3(-1.0, -0.2, -0.3)),
            };
            let hand = basis(r2.dir(bind.y).lerp(gun.dir(to.norm()), hold), r2.dir(bind.z).lerp(gun.dir(over.norm()), hold));
            let hand = if a.touch.on > 0.0 { basis(hand.y.lerp(flat.y, a.touch.on), hand.z.lerp(flat.z, a.touch.on)) } else { hand };
            let hand = if side == 1 && a.phone > 0.0 {
                // The palm turns up under the phone, the fingers slanting across its back.
                let (lie, k) = (crate::props::held(), a.phone * (1.0 - a.call) * (1.0 - a.aim));
                basis(hand.y.lerp((lie.y * 0.75 - X * 0.66).norm(), k), hand.z.lerp(lie.z * -1.0, k))
            } else {
                hand
            };
            let hand = if side == 1 && a.rest > 0.0 {
                // On his back the palm lies flat on the belly, fingers across it.
                let k = a.rest * a.lain([0.0, 1.0, 0.0]);
                basis(hand.y.lerp(v3(-0.98, 0.16, 0.05), k), hand.z.lerp(v3(0.0, 0.0, -1.0), k))
            } else {
                hand
            };
            let hand = if a.rest > 0.0 && (side == 1) == a.flip {
                // Face down, the arm along the body ends in a hand half turned to it.
                let k = a.rest * a.lain([0.0, 0.0, 1.0]);
                basis(hand.y.lerp(v3(s * 0.06, -1.0, 0.0), k), hand.z.lerp(v3(s * 0.8, 0.0, -0.6), k))
            } else {
                hand
            };
            let hand = Xf { t: end, ..turn(bind, hand) };
            put(&mut g, b + 3, hand);
            if side == 1 {
                palm = hand.point(reach_out * 0.75 - bind.z * 0.028);
            }
            let mut grip = face::LOOSE;
            let mut take = |to: Grip, k: f32| face::blend(&mut grip, to, k);
            take(face::JOG, run * mv);
            take(face::PALM_UP, gest * (0.6 + 0.4 * beat(2.9)));
            take(face::PADDLE, a.swim);
            take(face::SHIELD, a.fear.max(a.air * 0.7) * (1.0 - a.swim));
            take(face::WHEEL, a.sit * (1.0 - a.lounge));
            take(face::HANDLE, a.reap.max(a.grab));
            take(face::GLASS, a.pour);
            if side == 1 {
                take(face::PHONE, a.phone);
                take(face::GLASS, a.cup);
            }
            take(face::PADDLE, a.carry);
            take(face::FIST, w.guard.max(blow.1) * (1.0 - w.open));
            match (a.hold, side) {
                (Hold::None, _) => {}
                (_, 1) => {
                    take(face::HANDLE, 1.0);
                    if let Some(i) = grip.get_mut(2) {
                        *i += a.aim * 0.42 + a.recoil.min(1.0) * 0.45;
                    }
                }
                (Hold::Pistol, _) => face::blend(&mut grip, face::SUPPORT, a.aim),
                (Hold::Long, _) => face::blend(&mut grip, face::FOREND, 1.0),
            }
            if side == 0 && a.reload > 0.0 {
                face::blend(&mut grip, face::PINCH, (a.reload * PI).sin() * 1.4);
            }
            face::blend(&mut grip, face::LIMP, a.fall);
            face::blend(&mut grip, face::KEYS, a.touch.on);
            // Idle hands never hold perfectly still.
            let idle = (1.0 - firm) * (1.0 - a.touch.on) * (1.0 - a.fall) * (1.0 - w.guard);
            self.fingers(&mut g, side, grip, |k| idle * 0.07 * (a.time * (0.55 + k * 0.17) + a.seed * 30.0 + k * 1.9 + s).sin());
            if a.touch.on > 0.0 {
                for (k, goal) in keys.into_iter().enumerate() {
                    let was = self.tip(&g, side, k);
                    self.point(&mut g, side, k, was.lerp(goal, a.touch.on));
                }
            }
        }

        for (side, s) in [(0usize, -1.0f32), (1, 1.0)] {
            let b = 16 + side * 4;
            let (hj, kn, an) = (self.j(b), self.j(b + 1), self.j(b + 2));
            let top = hips.point(hj - hip);
            let t = (a.phase + side as f32 * 0.5).fract();
            let (mut along, mut lift, mut tilt);
            if t < duty {
                let k = t / duty;
                along = 1.0 - 2.0 * k;
                let heel = smooth(0.62, 1.0, k);
                lift = heel * lerp(0.075, 0.12, run);
                tilt = (1.0 - smooth(0.0, 0.18, k)) * lerp(0.32, 0.08, run) - heel * 0.65;
            } else {
                let k = (t - duty) / (1.0 - duty);
                along = -1.0 + 2.0 * k * k * (3.0 - 2.0 * k);
                lift = lerp((k * PI).sin() * 0.05, (k.powf(0.72) * PI).sin() * (0.16 + a.speed.min(6.6) * 0.045), run) + (1.0 - k).powi(3) * lerp(0.075, 0.12, run);
                tilt = lerp(-0.65, lerp(0.32, 0.08, run), smooth(0.0, 0.8, k));
            }
            along *= amp;
            lift *= mv;
            tilt *= mv * fwd.signum();
            let stance = v3(an.x * lerp(0.7, 0.5, mv) + s * (a.aim * 0.05 + crouch * 0.04), an.y + lift, an.z - s * (a.aim * 0.12 + crouch * 0.14) * (1.0 - mv));
            let stance = stance + v3(s * 0.05, 0.0, if side == 0 { -0.17 } else { 0.2 }) * (w.guard * (1.0 - mv));
            let mut foot = stance + v3(a.dir.x * along, 0.0, -fwd * along);
            if a.air > 0.0 {
                let hang = v3(an.x * 1.1, top.y - 0.72 + s * 0.08, an.z - 0.1 - s * 0.16).lerp(v3(an.x * 0.8, top.y - 0.83, an.z + 0.1 + s * 0.02), a.grab);
                foot = foot.lerp(hang, a.air);
                tilt = lerp(tilt, lerp(-0.5, -0.8, a.grab), a.air);
            }
            if a.kick > 0.0 && s > 0.0 {
                let through = lerp(0.62, -0.4, smooth(0.9, 0.5, a.kick));
                foot = foot.lerp(v3(an.x * 0.6, an.y + 0.1 + 0.16 * (0.62 - through), an.z - 0.62 + through), smooth(0.0, 0.35, a.kick) * smooth(1.0, 0.92, a.kick).max(0.5));
            }
            let blow = w.feet.at(side);
            if blow.1 > 0.0 {
                foot = foot.lerp(blow.0, blow.1);
                tilt = lerp(tilt, 0.15, blow.1);
            }
            let mut pole = v3(s * 0.12, 0.0, -1.0);
            if let Some(q) = a.saddle {
                foot = hips.t + q.feet.at(side);
                tilt = q.toes.at(side);
                pole = v3(s * 0.22, 0.5, -1.0);
            } else if a.sit > 0.0 {
                foot = foot.lerp(hips.t + v3(s * 0.13, -0.28, -0.66).lerp(v3(s * 0.14, -0.41, -0.47), a.lounge), a.sit);
                tilt = lerp(tilt, 0.45 * (1.0 - a.lounge), a.sit);
                pole = pole.lerp(v3(s * 0.15, 1.0, -0.4), a.sit);
            }
            if a.swim > 0.0 {
                let l = (kn - hj).len() + (an - kn).len();
                let w = ph + side as f32 * PI;
                let tread = v3(s * (0.13 + 0.07 * w.sin().max(0.0)), -l * 0.76 + 0.07 * w.sin(), -0.2 + 0.17 * w.cos());
                let beat = (ph * 3.0 + side as f32 * PI).sin();
                let kick = v3(s * 0.05, -l * 0.975, 0.05 + 0.13 * beat);
                let long = v3(s * 0.05, -l * 0.985, 0.03);
                let keys = [(0.0, long), (0.5, long), (0.74, v3(s * 0.12, -l * 0.52, 0.16)), (0.82, v3(s * 0.3, -l * 0.6, 0.12)), (0.92, v3(s * 0.26, -l * 0.9, 0.05)), (1.0, long)];
                let frog = track(&keys, a.phase);
                let p = tread.lerp(kick.lerp(frog, a.under), a.flat);
                foot = foot.lerp(top + hips.dir(p), a.swim);
                let point = lerp(-1.05 - 0.2 * beat, -1.0 + 1.1 * smooth(0.55, 0.74, a.phase) * (1.0 - smooth(0.88, 0.98, a.phase)), a.under);
                tilt = lerp(tilt, lerp(-0.45, point, a.flat), a.swim);
                pole = pole.lerp(v3(s * lerp(0.35, 0.1 + 0.7 * a.under, a.flat), 0.0, -1.0), a.swim);
            }
            if a.rest > 0.0 {
                let straight = an.y - hip.y;
                let spot = |lay: usize| match (lay, side) {
                    (crate::sleep::SIDE, 1) => (v3(0.05, -0.6, -0.12), -0.4, -Z),
                    (crate::sleep::SIDE, _) => (v3(-0.02, -0.46, -0.27), -0.4, -Z),
                    (crate::sleep::BACK, _) => (v3(s * 0.13, straight, 0.0), -0.5, v3(s * 0.4, 0.0, -1.0)),
                    _ if (side == 1) != a.flip => (v3(s * 0.14, -0.67, 0.0), -1.1, v3(s, 0.35, 0.0)),
                    _ => (v3(s * 0.11, straight, 0.0), -1.15, -Z),
                };
                let ((p, toes, out), (q, turned, next)) = (spot(a.lay), spot(a.over.0));
                foot = foot.lerp(hips.t + p.lerp(q, a.over.1), a.rest);
                tilt = lerp(tilt, lerp(toes, turned, a.over.1), a.rest);
                pole = pole.lerp(out.lerp(next, a.over.1), a.rest);
            }
            if a.fall > 0.0 {
                let loose = hips.point(v3(s * 0.16, -0.78 + s * 0.05, -0.14 + s * 0.12));
                foot = foot.lerp(loose, a.fall);
                tilt = lerp(tilt, -0.6, a.fall);
            }
            let (knee, end) = reach(top, foot, pole, (kn - hj).len(), (an - kn).len());
            put(&mut g, b, Xf { t: top, ..turn(basis(kn - hj, -Z), basis(knee - top, pole)) });
            put(&mut g, b + 1, Xf { t: knee, ..turn(basis(an - kn, -Z), basis(end - knee, pole)) });
            put(&mut g, b + 2, Xf { t: end, ..Xf::axis(UP, s * 0.08).then(Xf::axis(X, tilt)) });
            chain(&mut g, b + 3, Xf::axis(X, (-tilt * 0.8).clamp(0.0, 0.55)));
        }

        let mut root = Xf::ID;
        if a.swim > 0.0 {
            let flat = a.flat * a.swim;
            let angle = lerp(-0.14 * a.swim, a.climb - 1.45, flat);
            let r = Xf::axis(X, angle).then(Xf::axis(UP, right * 0.42 * crawl));
            let bob = (a.time * 1.7).sin() * 0.025 * (1.0 - a.flat) * a.swim;
            root = Xf { t: hips.t - r.dir(hips.t) + UP * ((0.31 + 0.12 * (1.0 - a.under)) * flat + bob), ..r };
        }
        if a.fall > 0.0 {
            let k = a.fall * a.fall * (3.0 - 2.0 * a.fall);
            let way = if a.seed > 0.5 { 1.0 } else { -1.0 };
            let water = a.swim;
            root = Xf::axis(UP, (a.seed - 0.5) * 1.2 * k).then(Xf::axis(X, way * k * 1.52));
            root.t = v3(0.0, k * if way > 0.0 { 0.13 } else { 0.15 } + water * k * 1.15, 0.0);
        }
        if w.spin != 0.0 || w.tumble != 0.0 {
            // Thrown, a body turns about its hips rather than its heels.
            let r = Xf::axis(UP, w.spin).then(Xf::axis(X, w.tumble));
            let pivot = v3(hips.t.x, lerp(hips.t.y, 0.17, w.low) + w.lift, hips.t.z);
            root = Xf { t: pivot - r.dir(hips.t), ..r };
        }
        let mut bones = Vec::with_capacity(RIG * 3);
        for (i, m) in g.iter_mut().enumerate() {
            *m = root.then(*m);
            let skin = Xf { t: m.point(-self.j(i)), ..*m };
            bones.extend(skin.rows());
        }
        for b in THIGHS.map(usize::from) {
            let (hip, leg) = (g.at(0), g.at(b));
            let r = basis(hip.y + leg.y, hip.z + leg.z);
            let full = 1.0 + 0.07 * (1.0 - hip.y.dot(leg.y)).clamp(0.0, 1.0);
            let r = Xf { x: r.x * full, y: r.y * full, z: r.z * full, t: leg.t };
            bones.extend(Xf { t: r.point(-self.j(b)), ..r }.rows());
        }
        let wrist = g.at(14);
        let torso = &g.at(2);
        let skull = g.at(4);
        let crown = Xf { t: skull.point(self.j(52).lerp(self.j(53), 0.5) - self.j(4) + v3(0.0, 0.108, 0.088)), ..skull };
        let palm = root.point(palm);
        let point = root.then(gun);
        let dir = if a.hold == Hold::Pistol && a.aim < 0.5 { turn(basis(-Z, UP), basis(wrist.dir(self.j(14) - self.j(13)), root.dir(Z))) } else { point };
        let cup = Xf { t: palm, ..root.then(Xf::axis(X, a.sip * a.sip * 0.75)) };
        let hand = if a.call * a.phone > 0.5 {
            // Flat against the ear, its foot by the mouth.
            let y = v3(0.0, 0.86, 0.5).norm();
            let along = Xf { x: skull.dir(y.cross(-X)), y: skull.dir(y), z: skull.dir(-X), t: V3::default() };
            let at = crown.t + skull.dir(v3(0.097, -0.158, -0.022));
            Xf { t: at - along.dir(v3(0.0, 0.0394, 0.022)), ..along }.then(crate::props::unheld())
        } else if a.phone > 0.5 {
            let lie = crate::props::held();
            let along = Xf { t: V3::default(), ..root.then(lie) };
            Xf { t: palm + along.dir(v3(-0.012, 0.03, 0.004)), ..along }.then(crate::props::unheld())
        } else {
            Xf { t: palm, ..dir }
        };
        let fists = [(9, 0usize), (14, 1)].map(|(i, side)| {
            let f = FINGERS.at(side);
            let y = (self.j(i + 1) - self.j(i)).norm();
            let thumb = self.j(f + 3) - self.j(f + 11);
            let z = (thumb - y * thumb.dot(y)).norm() * -1.0;
            g.at(i).then(Xf { x: y.cross(z), y, z, t: V3::default() })
        });
        Posed { bones, hand, crown, chest: *torso, cup, fists }
    }

    /// Skin of the hand on one side, and of the hips and upper legs, in a pose.
    #[cfg(test)]
    pub fn hand_and_lap(&self, bones: &[[f32; 4]], side: usize) -> [Vec<V3>; 2] {
        let f = FINGERS.at(side);
        let hand = |b: usize| b == [9, 14].at(side) || b == [10, 15].at(side) || (f..f + 14).contains(&b);
        let all = self.surface(bones);
        let pick = |want: &dyn Fn(usize) -> bool| all.iter().zip(&self.hull).filter(|(_, v)| want(carrier(v))).map(|x| *x.0).collect();
        [pick(&hand), pick(&|b| b == 1 || LAP.contains(&b))]
    }
    /// The skin in a pose, as loose points.
    pub fn surface(&self, bones: &[[f32; 4]]) -> Vec<V3> {
        let rows = bones.as_chunks::<3>().0;
        self.hull
            .iter()
            .map(|s| {
                let [x, y, z] = s.v.pos;
                s.bones.into_iter().zip(s.weights).fold(V3::default(), |p, (b, w)| {
                    let q = rows.get(b as usize).map_or([0.0; 3], |r| r.map(|m| m[0] * x + m[1] * y + m[2] * z + m[3]));
                    p + v3(q[0], q[1], q[2]) * (f32::from(w) / 255.0)
                })
            })
            .collect()
    }
    /// All ten fingertips of a posed body.
    #[cfg(test)]
    pub fn tips(&self, bones: &[[f32; 4]]) -> [[V3; 5]; 2] {
        let row = |r: usize| bones.get(r).copied().unwrap_or_default();
        let put = |i: usize, p: V3| {
            v3(
                [p.x, p.y, p.z, 1.0].iter().zip(row(i * 3)).map(|(a, b)| a * b).sum(),
                [p.x, p.y, p.z, 1.0].iter().zip(row(i * 3 + 1)).map(|(a, b)| a * b).sum(),
                [p.x, p.y, p.z, 1.0].iter().zip(row(i * 3 + 2)).map(|(a, b)| a * b).sum(),
            )
        };
        [0, 1].map(|side| {
            let f = FINGERS.at(side);
            [(f + 4, f + 5), (f + 6, f + 7), (f + 9, f + 10), (f + 12, f + 13), (f + 1, f + 2)].map(|(b, c)| put(c, self.j(c) + (self.j(c) - self.j(b)) * 0.85))
        })
    }
    pub fn hip(&self) -> V3 {
        self.j(0)
    }
    /// Where a pose puts every joint.
    #[cfg(test)]
    pub fn joints(&self, bones: &[[f32; 4]]) -> Vec<V3> {
        bones
            .as_chunks::<3>()
            .0
            .iter()
            .zip(self.joints)
            .map(|(r, j)| {
                let [x, y, z] = r.map(|m| m[0] * j.x + m[1] * j.y + m[2] * j.z + m[3]);
                v3(x, y, z)
            })
            .collect()
    }
    /// Shrinks the head to its joint for views from inside it.
    pub fn headless(&self, bones: &mut [[f32; 4]]) {
        let j = self.j(4);
        let part = |i: usize| (12..18).contains(&i) || (FACE * 3..BONES * 3).contains(&i);
        for (_, r) in bones.iter_mut().enumerate().filter(|(i, _)| part(*i)) {
            *r = [0.0, 0.0, 0.0, j.x * r[0] + j.y * r[1] + j.z * r[2] + r[3]];
        }
    }

    pub fn skin(&self, xf: Xf, bones: Vec<[f32; 4]>, palette: [[f32; 4]; 16], dist: f32) -> Skin {
        let l = if dist < 13.0 {
            0
        } else if dist < 38.0 {
            1
        } else {
            2
        };
        let mesh = self.lods.get(l).cloned().unwrap_or_default();
        Skin { mesh, xf, bones, palette }
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Dress {
    #[default]
    Civil,
    Hero,
    Police,
    Gendarme,
    /// Selim's wife.
    Wife,
    /// Shorts and a bathing shirt.
    Swim,
    /// A schoolchild. Nothing in the game can harm one.
    Pupil,
    /// Work vest of the crews who update street cabinets.
    Tech,
    /// Vest and cap of a delivery firm.
    Courier,
    /// Bus drivers: glasses, a light shirt and dark trousers.
    Driver,
    /// Traffic police, traffic gendarmes, ambulance crews and tow truck drivers.
    Warden,
    Ranger,
    Medic,
    Tow,
}
/// Selim in his nightclothes.
pub const NIGHT: usize = 18;
pub fn body_for(dress: Dress, seed: u32, count: usize) -> usize {
    match dress {
        Dress::Hero => 0,
        Dress::Police | Dress::Gendarme | Dress::Tech | Dress::Courier | Dress::Driver | Dress::Warden | Dress::Ranger | Dress::Medic | Dress::Tow => 5,
        Dress::Wife => crate::spouse::BODY,
        Dress::Swim => 19 + hash(seed ^ 78) as usize % 4,
        Dress::Pupil => 23 + hash(seed ^ 79) as usize % 4,
        Dress::Civil => [1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 7, 1].at(hash(seed ^ 77) as usize % 12).min(count.saturating_sub(1)),
    }
}
pub fn palette(dress: Dress, seed: u32) -> [[f32; 4]; 16] {
    let mut r = Rng::new(seed ^ 0xc107);
    let c = |h: u32, g: f32| [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, g];
    let skin = c(
        [0xd3a98d, 0xc99c7e, 0xbe8d6d, 0xa97857, 0xd8b39c, 0x966547].at(match dress {
            Dress::Hero => 2,
            Dress::Wife => 1,
            _ => r.below(6),
        }),
        0.26,
    );
    let hair = c(
        [0x2a211c, 0x1c1815, 0x3c2a1e, 0x5a4330, 0x8a6b45, 0x8d8a86, 0x33251d, 0x6f4d33].at(match dress {
            Dress::Hero => 1,
            Dress::Wife => 7,
            Dress::Pupil => [0, 1, 2, 3, 4, 6, 2].at(r.below(7)),
            _ => r.below(7),
        }),
        0.1,
    );
    let top = [0x4d5a66, 0x7d3b36, 0x3f5242, 0xa89a84, 0x2f3744, 0x6d5a47, 0x8c8f92, 0xb8a58a, 0x54414f, 0x2c2d30, 0x9a5a3a, 0x5f7482, 0xc9c2b4, 0x6b7350];
    let low = [0x2f3a4c, 0x3d4a60, 0x2a2b2e, 0x5a5348, 0x77705f, 0x45413c, 0x1f2226, 0x505864];
    let shoe = [0x2a211b, 0x1a1a1c, 0x5b4030, 0xb9b5ac, 0x3a3f46];
    let (t, l, s, sh, ac, hat) = match dress {
        Dress::Hero => (0x4a3b2f, 0x2f3640, 0x2b1f18, 0xb7b2a6, 0xb7b2a6, 0x222222),
        Dress::Police => (0x27344f, 0x1f2736, 0x161618, 0xdddddd, 0x1b1f28, 0x1d2536),
        Dress::Gendarme => (0x5d6648, 0x4d553c, 0x1c1a17, 0xdddddd, 0x3d4430, 0x4a5238),
        // Cream leather over a black blouse with a sheer yoke.
        Dress::Wife => (0x9f9078, 0x1d1f26, 0x17161a, 0x17171b, 0x4a3b37, 0x333333),
        Dress::Swim => {
            let top = r.pick(&[0x2f6f8c, 0xd9d3c4, 0xb5523b, 0x2a3345, 0xd49a3a, 0x4d8a78]);
            (top, r.pick(&[0x24344c, 0x8a3a30, 0x37605a, 0x3a3a3e, 0xa8824a]), 0x8a6a4a, top, top, r.pick(&[0x2a3345, 0x4d8a78, 0x7a3d4a]))
        }
        // One school shirt for all, trousers of the same cloth.
        Dress::Pupil => (0x7fa3b8, 0x2b3444, r.pick(&[0x22242a, 0xd9d6cf, 0x7a2f2a, 0x31507a]), 0xe4e0d6, 0xe4e0d6, 0x333333),
        Dress::Warden => (0x22304e, 0x1b2335, 0x161618, 0xdddddd, 0xc3d42c, 0xf0f0ec),
        Dress::Ranger => (0x6b6a48, 0x59583b, 0x1c1a17, 0xdddddd, 0xc3d42c, 0x55573a),
        Dress::Medic => (0xb8402c, 0x2a3448, 0x1a1a1c, 0xe6e6e2, 0xd2552f, 0xb8402c),
        Dress::Tow => (0x3c4650, 0x2b3038, 0x2b211a, 0xd9d6cf, 0xd98a1e, 0x2b3038),
        Dress::Driver => (0xa9c0d4, 0x232b3a, 0x1a1a1c, 0xa9c0d4, 0xa9c0d4, 0x333333),
        Dress::Tech | Dress::Courier => (0x3c4650, 0x2f3a4c, 0x3a2c20, 0xd9d6cf, 0xd9702a, 0xe6e2d8),
        Dress::Civil => (r.pick(&top), r.pick(&low), r.pick(&shoe), r.pick(&[0xd9d6cf, 0x9fb0c0, 0xcfc3ae, 0x3a3a3e]), r.pick(&[0x6a2d2c, 0x28384f, 0x4a4a4a]), 0x333333),
    };
    let iris = c(
        [0x3f2a1c, 0x5b4a30, 0x4d6470, 0x55663f].at(match dress {
            Dress::Hero | Dress::Wife => 0,
            _ => r.below(4),
        }),
        0.9,
    );
    let mut p = [skin; 16];
    for (i, v) in [
        (1, c(t, 0.16)),
        (2, c(l, 0.14)),
        (3, c(s, 0.3)),
        (4, hair),
        (5, c(0xd8d2ca, 0.85)),
        (6, iris),
        (7, [skin.at(0) * 0.86, skin.at(1) * 0.66, skin.at(2) * 0.63, 0.45]),
        (8, c(0x17161a, 0.5)),
        (9, c(ac, 0.2)),
        (10, c(sh, 0.16)),
        (11, c(hat, 0.2)),
        (12, c(0x35130f, 0.4)),
        (13, c(0xb9b19f, 0.6)),
    ] {
        put(&mut p, i, v);
    }
    if dress == Dress::Courier {
        put(&mut p, 9, crate::courier::cloth(seed as usize % crate::courier::CREWS));
    }
    if dress == Dress::Wife {
        put(&mut p, 1, c(0x9f9078, 0.3));
        put(&mut p, 11, std::array::from_fn(|k| lerp(skin.at(k), hair.at(k), 0.25)));
        put(&mut p, 7, c(0x9c5a50, 0.55));
        put(&mut p, 4, [hair.at(0), hair.at(1), hair.at(2), 0.17]);
    }
    if dress == Dress::Hero {
        put(&mut p, 7, [skin.at(0) * 0.86, skin.at(1) * 0.75, skin.at(2) * 0.73, 0.35]);
    }
    let hair = p.at(4);
    tint_hair(&mut p, hair);
    p
}
/// Hair colour with the two shades of stubble between it and the skin.
pub fn tint_hair(p: &mut [[f32; 4]; 16], hair: [f32; 4]) {
    let skin = p.at(0);
    put(p, 4, hair);
    let grey = (skin.at(0) + skin.at(1) + skin.at(2)) / 3.0;
    for (i, k) in [(14, 0.34), (15, 0.64)] {
        // The shadow of a beard is cooler than the skin it lies under.
        let cool = |c: usize| if c < 3 { lerp(skin.at(c), grey, k * 0.4) } else { skin.at(c) };
        put(p, i, std::array::from_fn(|c| lerp(cool(c), hair.at(c), k)));
    }
}
