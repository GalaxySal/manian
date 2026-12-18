//! Skeletal animation: poses, clips, blending, root motion, IK and skinning matrices.

pub mod clips;
pub mod ik;
pub mod skeleton;

pub use clips::{ClipId, ClipLibrary};
pub use skeleton::{BONE_COUNT, Bone, Skeleton};

use crate::math::{Mat4, Quat, Vec3, lerp, smoothstep, vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xform {
    pub t: Vec3,
    pub r: Quat,
}

impl Default for Xform {
    fn default() -> Self {
        Xform::IDENTITY
    }
}

impl std::ops::Mul for Xform {
    type Output = Xform;
    fn mul(self, o: Xform) -> Xform {
        Xform { t: self.t + self.r.rotate(o.t), r: (self.r * o.r).normalize() }
    }
}

impl Xform {
    pub const IDENTITY: Xform = Xform { t: Vec3::ZERO, r: Quat::IDENTITY };

    pub fn inverse(self) -> Xform {
        let r = self.r.conjugate();
        Xform { t: -r.rotate(self.t), r }
    }

    pub fn point(self, p: Vec3) -> Vec3 {
        self.t + self.r.rotate(p)
    }

    pub fn matrix(self) -> Mat4 {
        Mat4::from_trs(self.t, self.r, Vec3::ONE)
    }
}

pub fn quat_mirror(q: Quat) -> Quat {
    Quat { x: q.x, y: -q.y, z: -q.z, w: q.w }
}

fn quat_align(q: Quat, reference: Quat) -> Quat {
    if q.dot(reference) < 0.0 { Quat { x: -q.x, y: -q.y, z: -q.z, w: -q.w } } else { q }
}

fn quat_scale(q: Quat, w: f32) -> Quat {
    Quat::IDENTITY.slerp(q, w)
}

/// Twist part of `q` about unit `axis` (swing-twist decomposition).
pub fn twist(q: Quat, axis: Vec3) -> Quat {
    let d = vec3(q.x, q.y, q.z).dot(axis);
    let t = Quat { x: axis.x * d, y: axis.y * d, z: axis.z * d, w: q.w };
    if t.dot(t) < 1e-10 { Quat::IDENTITY } else { t.normalize() }
}

fn catmull(p0: f32, p1: f32, p2: f32, p3: f32, f: f32) -> f32 {
    0.5 * (2.0 * p1 + (p2 - p0) * f + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f * f + (3.0 * p1 - p0 - 3.0 * p2 + p3) * f * f * f)
}

fn catmull_v(a: Vec3, b: Vec3, c: Vec3, d: Vec3, f: f32) -> Vec3 {
    vec3(catmull(a.x, b.x, c.x, d.x, f), catmull(a.y, b.y, c.y, d.y, f), catmull(a.z, b.z, c.z, d.z, f))
}

fn catmull_q(a: Quat, b: Quat, c: Quat, d: Quat, f: f32) -> Quat {
    let a = quat_align(a, b);
    let c = quat_align(c, b);
    let d = quat_align(d, c);
    Quat { x: catmull(a.x, b.x, c.x, d.x, f), y: catmull(a.y, b.y, c.y, d.y, f), z: catmull(a.z, b.z, c.z, d.z, f), w: catmull(a.w, b.w, c.w, d.w, f) }.normalize()
}

/// Local bone transforms. Pelvis and root carry translation; other bones keep rest offsets.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub local: [Xform; BONE_COUNT],
}

impl Pose {
    pub fn rest(skel: &Skeleton) -> Pose {
        Pose { local: skel.rest }
    }

    pub fn get(&self, b: Bone) -> Xform {
        self.local.get(b.index()).copied().unwrap_or_default()
    }

    pub fn set_rot(&mut self, b: Bone, r: Quat) {
        if let Some(x) = self.local.get_mut(b.index()) {
            x.r = r;
        }
    }

    pub fn rotate_local(&mut self, b: Bone, r: Quat) {
        if let Some(x) = self.local.get_mut(b.index()) {
            x.r = (x.r * r).normalize();
        }
    }

    /// Model-space transforms; parents precede children in `Bone` order.
    pub fn model(&self, skel: &Skeleton) -> [Xform; BONE_COUNT] {
        let mut out = [Xform::IDENTITY; BONE_COUNT];
        for i in 0..BONE_COUNT {
            let l = self.local.get(i).copied().unwrap_or_default();
            let m = match skel.parent(i).and_then(|p| out.get(p).copied()) {
                Some(p) => p * l,
                None => l,
            };
            if let Some(o) = out.get_mut(i) {
                *o = m;
            }
        }
        out
    }

    /// Linear blend toward `o` by `w`, optionally per-bone masked.
    pub fn blend(&mut self, o: &Pose, w: f32, mask: Option<&BoneMask>) {
        for (i, (a, b)) in self.local.iter_mut().zip(o.local.iter()).enumerate() {
            let k = w * mask.map_or(1.0, |m| m.weight(i));
            if k <= 0.0 {
                continue;
            }
            a.t = a.t.lerp(b.t, k);
            a.r = a.r.nlerp(b.r, k);
        }
    }

    /// Adds `add` relative to `reference` (both in the same clip space) with weight `w`.
    pub fn add(&mut self, add: &Pose, reference: &Pose, w: f32, mask: Option<&BoneMask>) {
        for (i, ((a, d), r)) in self.local.iter_mut().zip(add.local.iter()).zip(reference.local.iter()).enumerate() {
            let k = w * mask.map_or(1.0, |m| m.weight(i));
            if k <= 0.0 {
                continue;
            }
            let delta = (r.r.conjugate() * d.r).normalize();
            a.r = (a.r * quat_scale(delta, k)).normalize();
            a.t += (d.t - r.t) * k;
        }
    }

    /// Drives the forearm twist bones from half of the wrist roll.
    pub fn apply_twist(&mut self, skel: &Skeleton) {
        for (fore, tw, hand) in [(Bone::ForearmL, Bone::ForearmTwistL, Bone::HandL), (Bone::ForearmR, Bone::ForearmTwistR, Bone::HandR)] {
            let axis = (skel.joint(hand) - skel.joint(fore)).normalize_or(Vec3::Y);
            let t = twist(self.get(hand).r, axis);
            self.set_rot(tw, quat_scale(t, 0.5));
        }
    }

    /// Skinning rows (model x inverse bind), three vec4 per bone, ready for the vertex shader.
    pub fn skin_rows(&self, skel: &Skeleton, out: &mut Vec<[[f32; 4]; 3]>) {
        out.clear();
        let model = self.model(skel);
        for (m, ib) in model.iter().zip(skel.inv_bind.iter()) {
            out.push((m.matrix() * *ib).rows3());
        }
    }
}

/// Per-bone weights in [0, 1] for layered blending.
#[derive(Clone, Debug, PartialEq)]
pub struct BoneMask(pub [f32; BONE_COUNT]);

impl BoneMask {
    pub fn weight(&self, i: usize) -> f32 {
        self.0.get(i).copied().unwrap_or(0.0)
    }

    pub fn upper_body() -> BoneMask {
        let mut m = [0.0; BONE_COUNT];
        for (i, w) in m.iter_mut().enumerate() {
            *w = match i {
                2 => 0.3,
                3 => 0.7,
                4..=25 => 1.0,
                _ => 0.0,
            };
        }
        BoneMask(m)
    }

    pub fn lower_body() -> BoneMask {
        let u = BoneMask::upper_body();
        BoneMask(u.0.map(|w| 1.0 - w))
    }

    pub fn arm(left: bool) -> BoneMask {
        let mut m = [0.0; BONE_COUNT];
        let r = if left { 8..=16 } else { 17..=25 };
        for (i, w) in m.iter_mut().enumerate() {
            if r.contains(&i) {
                *w = 1.0;
            }
        }
        BoneMask(m)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipEvent {
    FootLeft,
    FootRight,
    DoorOpen,
    DoorClose,
    Seated,
    Fire,
    MagOut,
    MagIn,
    Impact,
    Release,
}

#[derive(Clone, Debug)]
pub struct Key {
    pub time: f32,
    pub rot: [Quat; BONE_COUNT],
    /// Pelvis offset from its rest position (reference scale).
    pub pelvis: Vec3,
    /// Root position on the ground plane (reference scale) and heading.
    pub root: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub name: &'static str,
    pub duration: f32,
    pub looping: bool,
    /// Ground speed of the root at reference scale, for locomotion blend spaces.
    pub speed: f32,
    pub keys: Vec<Key>,
    pub events: Vec<(f32, ClipEvent)>,
}

impl Clip {
    fn segment(&self, t: f32) -> (usize, f32) {
        let n = self.keys.len();
        if n < 2 {
            return (0, 0.0);
        }
        for i in 0..n - 1 {
            let (Some(a), Some(b)) = (self.keys.get(i), self.keys.get(i + 1)) else { break };
            if t <= b.time {
                let span = (b.time - a.time).max(1e-5);
                return (i, ((t - a.time) / span).clamp(0.0, 1.0));
            }
        }
        (n - 2, 1.0)
    }

    pub fn wrap(&self, t: f32) -> f32 {
        if self.looping && self.duration > 0.0 { t.rem_euclid(self.duration) } else { t.clamp(0.0, self.duration) }
    }

    fn key_at(&self, i: isize) -> Option<&Key> {
        let n = self.keys.len() as isize;
        if n == 0 {
            return None;
        }
        let j = if self.looping && n > 2 {
            if i < 0 {
                i + n - 1
            } else if i >= n {
                i - n + 1
            } else {
                i
            }
        } else {
            i.clamp(0, n - 1)
        };
        self.keys.get(j.clamp(0, n - 1) as usize)
    }

    /// Writes the sampled pose. `in_place` keeps the root at the origin (use root motion instead).
    pub fn sample(&self, t: f32, skel: &Skeleton, in_place: bool, out: &mut Pose) {
        let t = self.wrap(t);
        let (i, f) = self.segment(t);
        let ii = i as isize;
        let (Some(k0), Some(k1), Some(k2), Some(k3)) = (self.key_at(ii - 1), self.key_at(ii), self.key_at(ii + 1), self.key_at(ii + 2)) else {
            *out = Pose::rest(skel);
            return;
        };
        let s = skel.translation_scale();
        for (b, l) in out.local.iter_mut().enumerate() {
            let q = |k: &Key| k.rot.get(b).copied().unwrap_or(Quat::IDENTITY);
            l.r = catmull_q(q(k0), q(k1), q(k2), q(k3), f);
            l.t = skel.rest.get(b).map_or(Vec3::ZERO, |r| r.t);
        }
        let pelvis = catmull_v(k0.pelvis, k1.pelvis, k2.pelvis, k3.pelvis, f) * s;
        if let Some(p) = out.local.get_mut(Bone::Pelvis.index()) {
            p.t += pelvis;
        }
        let root = if in_place { Xform::IDENTITY } else { self.root_at(t, s) };
        if let Some(r) = out.local.get_mut(Bone::Root.index()) {
            *r = root;
        }
    }

    fn root_at(&self, t: f32, s: f32) -> Xform {
        let (i, f) = self.segment(t);
        match (self.keys.get(i), self.keys.get(i + 1)) {
            (Some(a), Some(b)) => Xform { t: a.root.lerp(b.root, f) * s, r: Quat::from_yaw(lerp(a.yaw, b.yaw, f)) },
            (Some(a), None) => Xform { t: a.root * s, r: Quat::from_yaw(a.yaw) },
            _ => Xform::IDENTITY,
        }
    }

    fn root_raw(&self, t: f32) -> (Vec3, f32) {
        let t = if t >= self.duration { self.duration } else { self.wrap(t) };
        let x = self.root_at(t, 1.0);
        let (i, f) = self.segment(t);
        let yaw = match (self.keys.get(i), self.keys.get(i + 1)) {
            (Some(a), Some(b)) => lerp(a.yaw, b.yaw, f),
            (Some(a), None) => a.yaw,
            _ => 0.0,
        };
        (x.t, yaw)
    }

    /// Root translation (in the clip's start frame, scaled to `skel`) and yaw between `t0` and
    /// `t1`; `t1 < t0` on a looping clip means it wrapped once.
    pub fn root_motion(&self, t0: f32, t1: f32, skel: &Skeleton) -> (Vec3, f32) {
        let s = skel.translation_scale();
        let (p0, y0) = self.root_raw(t0);
        let (p1, y1) = self.root_raw(t1);
        let wrapped = self.looping && self.wrap(t1) < self.wrap(t0);
        let (d, dy) = if wrapped {
            let (pe, ye) = self.root_raw(self.duration);
            let (ps, ys) = self.root_raw(0.0);
            ((pe - p0) + Quat::from_yaw(ye - ys).rotate(p1 - ps), (ye - y0) + (y1 - ys))
        } else {
            (p1 - p0, y1 - y0)
        };
        (Quat::from_yaw(-y0).rotate(d) * s, dy)
    }

    pub fn events_between(&self, t0: f32, t1: f32) -> impl Iterator<Item = ClipEvent> + '_ {
        let (a, b) = (self.wrap(t0), self.wrap(t1));
        let wrapped = self.looping && b < a;
        self.events.iter().filter(move |(t, _)| if wrapped { *t > a || *t <= b } else { *t > a && *t <= b }).map(|e| e.1)
    }
}

/// Smooth crossfade weight for the incoming state.
pub fn crossfade(elapsed: f32, duration: f32) -> f32 {
    if duration <= 0.0 { 1.0 } else { smoothstep(0.0, 1.0, elapsed / duration) }
}

/// Phase-synchronised locomotion blend over clips sorted by `speed` (all start at left contact).
pub fn locomotion(lib: &ClipLibrary, ids: &[ClipId], speed: f32, phase: f32, skel: &Skeleton, out: &mut Pose) -> f32 {
    let clips: Vec<&Clip> = ids.iter().filter_map(|&id| lib.get(id)).collect();
    let (Some(first), Some(last)) = (clips.first(), clips.last()) else {
        *out = Pose::rest(skel);
        return 1.0;
    };
    let mut pair = (*first, *first, 0.0);
    if speed >= last.speed {
        pair = (*last, *last, 0.0);
    } else {
        for w in clips.windows(2) {
            if let [a, b] = w
                && speed >= a.speed
                && speed <= b.speed
            {
                pair = (*a, *b, ((speed - a.speed) / (b.speed - a.speed).max(1e-4)).clamp(0.0, 1.0));
                break;
            }
        }
    }
    let (a, b, w) = pair;
    a.sample(phase * a.duration, skel, true, out);
    if w > 0.0 {
        let mut pb = Pose::rest(skel);
        b.sample(phase * b.duration, skel, true, &mut pb);
        out.blend(&pb, w, None);
    }
    out.apply_twist(skel);
    lerp(a.duration, b.duration, w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::human::{Archetype, HumanParams};

    fn skel() -> Skeleton {
        crate::mesh::human::skeleton(&HumanParams::random(7, Archetype::OfficeWorker))
    }

    #[test]
    fn rest_pose_skins_to_identity() {
        let s = skel();
        let mut rows = Vec::new();
        Pose::rest(&s).skin_rows(&s, &mut rows);
        assert_eq!(rows.len(), BONE_COUNT);
        for r in rows {
            let id = Mat4::IDENTITY.rows3();
            for (a, b) in r.iter().flatten().zip(id.iter().flatten()) {
                assert!((a - b).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn clips_continuous_at_loop() {
        let s = skel();
        let lib = ClipLibrary::build();
        for c in lib.clips.iter().filter(|c| c.looping) {
            let mut a = Pose::rest(&s);
            let mut b = Pose::rest(&s);
            c.sample(c.duration - 1e-3, &s, true, &mut a);
            c.sample(1e-3, &s, true, &mut b);
            for (x, y) in a.local.iter().zip(b.local.iter()) {
                assert!(x.r.dot(y.r).abs() > 0.995, "{} jumps at loop", c.name);
                assert!((x.t - y.t).length() < 0.02, "{} translation jumps", c.name);
            }
        }
    }

    #[test]
    fn clips_have_no_nans_and_events_in_range() {
        let s = skel();
        let lib = ClipLibrary::build();
        assert_eq!(lib.clips.len(), ClipId::ALL.len());
        let mut p = Pose::rest(&s);
        for c in &lib.clips {
            for e in &c.events {
                assert!(e.0 >= 0.0 && e.0 <= c.duration, "{}", c.name);
            }
            for k in 0..20 {
                c.sample(c.duration * k as f32 / 19.0, &s, false, &mut p);
                for x in &p.local {
                    assert!(x.r.w.is_finite() && x.t.x.is_finite() && x.t.y.is_finite());
                }
            }
        }
    }

    #[test]
    fn walk_root_motion_matches_speed() {
        let s = skel();
        let lib = ClipLibrary::build();
        let Some(w) = lib.get(ClipId::Walk) else { return };
        let (d, _) = w.root_motion(0.1, 0.1 + w.duration * 0.5, &s);
        let v = d.length() / (w.duration * 0.5) / s.translation_scale();
        assert!((v - w.speed).abs() < 0.15, "{v} vs {}", w.speed);
        let (d2, _) = w.root_motion(w.duration * 0.8, w.duration * 0.3, &s);
        assert!(d2.z < 0.0 && (d2.length() / (w.duration * 0.5) / s.translation_scale() - w.speed).abs() < 0.2);
    }
}
