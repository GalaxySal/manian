use super::{Bone, Pose, Skeleton};
use crate::math::{Quat, Vec3, vec3};

pub fn from_to(u: Vec3, v: Vec3) -> Quat {
    let a = u.normalize_or(Vec3::Y);
    let b = v.normalize_or(Vec3::Y);
    let d = a.dot(b);
    if d < -0.9999 {
        return Quat::from_axis_angle(a.any_orthonormal(), crate::math::PI);
    }
    let c = a.cross(b);
    Quat { x: c.x, y: c.y, z: c.z, w: 1.0 + d }.normalize()
}

fn model_rot(pose: &Pose, skel: &Skeleton, b: Bone) -> Quat {
    pose.model(skel).get(b.index()).map_or(Quat::IDENTITY, |x| x.r)
}

fn parent_rot(pose: &Pose, skel: &Skeleton, b: Bone) -> Quat {
    b.parent().map_or(Quat::IDENTITY, |p| model_rot(pose, skel, p))
}

/// Applies a model-space rotation `delta` to bone `b` (rotating its whole subtree about its joint).
pub fn rotate_model(pose: &mut Pose, skel: &Skeleton, b: Bone, delta: Quat) {
    let p = parent_rot(pose, skel, b);
    let m = model_rot(pose, skel, b);
    pose.set_rot(b, (p.conjugate() * delta * m).normalize());
}

/// Analytic two-bone IK on the chain `a -> b -> c` (b child of a) so `c` reaches `target`
/// (model space); the middle joint bends toward `pole`. `weight` blends with the input pose.
pub fn two_bone(pose: &mut Pose, skel: &Skeleton, chain: [Bone; 3], target: Vec3, pole: Vec3, weight: f32) {
    if weight <= 0.0 {
        return;
    }
    let [a, b, c] = chain;
    let orig_a = pose.get(a).r;
    let orig_b = pose.get(b).r;
    let m = pose.model(skel);
    let pos = |x: Bone| m.get(x.index()).map_or(Vec3::ZERO, |t| t.t);
    let (pa, pb, pc) = (pos(a), pos(b), pos(c));
    let l1 = (pb - pa).length();
    let l2 = (pc - pb).length();
    if l1 < 1e-4 || l2 < 1e-4 {
        return;
    }
    let d = (target - pa).length().clamp((l1 - l2).abs() + 1e-3, l1 + l2 - 1e-3);
    let cur = (pa - pb).normalize_or(Vec3::Y).dot((pc - pb).normalize_or(Vec3::Y)).clamp(-1.0, 1.0).acos();
    let want = ((l1 * l1 + l2 * l2 - d * d) / (2.0 * l1 * l2)).clamp(-1.0, 1.0).acos();
    let mut n = (pb - pa).cross(pc - pb);
    if n.length_sq() < 1e-8 {
        n = pole.cross(pc - pa);
    }
    let n = n.normalize_or(Vec3::X);
    rotate_model(pose, skel, b, Quat::from_axis_angle(n, cur - want));
    let m = pose.model(skel);
    let pc2 = m.get(c.index()).map_or(pc, |t| t.t);
    let pb2 = m.get(b.index()).map_or(pb, |t| t.t);
    let to_t = target - pa;
    let q1 = from_to(pc2 - pa, to_t);
    let axis = to_t.normalize_or(Vec3::Y);
    let knee = q1.rotate(pb2 - pa);
    let kp = knee - axis * knee.dot(axis);
    let pp = pole - axis * pole.dot(axis);
    let q2 = if kp.length_sq() > 1e-8 && pp.length_sq() > 1e-8 { from_to(kp, pp) } else { Quat::IDENTITY };
    rotate_model(pose, skel, a, (q2 * q1).normalize());
    if weight < 1.0 {
        let na = pose.get(a).r;
        let nb = pose.get(b).r;
        pose.set_rot(a, orig_a.nlerp(na, weight));
        pose.set_rot(b, orig_b.nlerp(nb, weight));
    }
}

/// Plants the feet on uneven ground. `ground` is the terrain height under each foot relative to
/// the character root, `normal` the terrain normal there (model space).
pub fn ground_feet(pose: &mut Pose, skel: &Skeleton, ground: [f32; 2], normal: [Vec3; 2]) {
    let m = pose.model(skel);
    let ankle = |b: Bone| m.get(b.index()).map_or(Vec3::ZERO, |x| x.t);
    let fwd = m.get(Bone::Pelvis.index()).map_or(vec3(0.0, 0.0, -1.0), |x| x.r.forward());
    let targets = [ankle(Bone::FootL) + vec3(0.0, ground[0].clamp(-0.4, 0.5), 0.0), ankle(Bone::FootR) + vec3(0.0, ground[1].clamp(-0.4, 0.5), 0.0)];
    let drop = ground[0].min(ground[1]).clamp(-0.4, 0.0);
    if let Some(p) = pose.local.get_mut(Bone::Pelvis.index()) {
        p.t.y += drop;
    }
    let legs = [(Bone::ThighL, Bone::CalfL, Bone::FootL), (Bone::ThighR, Bone::CalfR, Bone::FootR)];
    for ((th, ca, ft), (target, nrm)) in legs.into_iter().zip(targets.into_iter().zip(normal)) {
        two_bone(pose, skel, [th, ca, ft], target, fwd, 1.0);
        rotate_model(pose, skel, ft, from_to(Vec3::Y, nrm));
    }
}

/// Places a hand at `target` (model space) with the elbow pointing out and down.
pub fn reach(pose: &mut Pose, skel: &Skeleton, left: bool, target: Vec3, weight: f32) {
    let (u, f, h, sx) = if left { (Bone::UpperArmL, Bone::ForearmL, Bone::HandL, -1.0) } else { (Bone::UpperArmR, Bone::ForearmR, Bone::HandR, 1.0) };
    two_bone(pose, skel, [u, f, h], target, vec3(sx, -0.6, 0.35), weight);
}

fn distribute(pose: &mut Pose, skel: &Skeleton, bones: &[(Bone, f32)], yaw: f32, pitch: f32) {
    for &(b, w) in bones {
        let fwd = model_rot(pose, skel, Bone::Pelvis).rotate(Vec3::Y);
        let side = model_rot(pose, skel, b.parent().unwrap_or(Bone::Root)).rotate(Vec3::X);
        let q = Quat::from_axis_angle(fwd, yaw * w) * Quat::from_axis_angle(side, pitch * w);
        rotate_model(pose, skel, b, q.normalize());
    }
}

/// Turns spine, neck and head toward a model-space point, within natural limits.
pub fn look_at(pose: &mut Pose, skel: &Skeleton, target: Vec3, weight: f32) {
    let m = pose.model(skel);
    let Some(head) = m.get(Bone::Head.index()).copied() else { return };
    let eye = head.point(vec3(0.0, 0.08, -0.05));
    let d = (target - eye).normalize_or(vec3(0.0, 0.0, -1.0));
    let yaw = (-d.x).atan2(-d.z).clamp(-1.3, 1.3) * weight;
    let pitch = d.y.clamp(-1.0, 1.0).asin().clamp(-0.6, 0.5) * weight;
    distribute(pose, skel, &[(Bone::Spine2, 0.1), (Bone::Chest, 0.2), (Bone::Neck, 0.3), (Bone::Head, 0.4)], yaw, pitch);
}

/// Weapon aim offset: yaw and pitch (radians, relative to the body) spread over the spine.
pub fn aim(pose: &mut Pose, skel: &Skeleton, yaw: f32, pitch: f32) {
    distribute(pose, skel, &[(Bone::Spine1, 0.25), (Bone::Spine2, 0.35), (Bone::Chest, 0.4)], yaw.clamp(-1.4, 1.4), pitch.clamp(-1.2, 1.2));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::human::{Archetype, HumanParams, skeleton};

    #[test]
    fn two_bone_reaches_target() {
        let s = skeleton(&HumanParams::random(3, Archetype::Student));
        let mut p = Pose::rest(&s);
        let target = s.joint(Bone::UpperArmR) + vec3(0.1, -0.3, -0.35);
        reach(&mut p, &s, false, target, 1.0);
        let m = p.model(&s);
        let hand = m.get(Bone::HandR.index()).map_or(Vec3::ZERO, |x| x.t);
        assert!((hand - target).length() < 0.01, "{:?} vs {:?}", hand, target);
    }

    #[test]
    fn feet_follow_ground() {
        let s = skeleton(&HumanParams::random(4, Archetype::Labourer));
        let mut p = Pose::rest(&s);
        let before = p.model(&s).get(Bone::FootL.index()).map_or(0.0, |x| x.t.y);
        ground_feet(&mut p, &s, [0.12, -0.05], [Vec3::Y, Vec3::Y]);
        let m = p.model(&s);
        let l = m.get(Bone::FootL.index()).map_or(0.0, |x| x.t.y);
        let r = m.get(Bone::FootR.index()).map_or(0.0, |x| x.t.y);
        assert!((l - (before + 0.12)).abs() < 0.02 && (r - (before - 0.05)).abs() < 0.02, "{l} {r} {before}");
    }
}
