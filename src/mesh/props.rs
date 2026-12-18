//! Handheld props. Prop space: origin at the grip point, -Z forward (barrel), +Y up.
//! Attach with `hand_socket`: world = hand_bone_model * socket * prop_vertex.

use super::{Geo, StaticMesh, Surf, rgb};
use crate::anim::{Bone, Skeleton, Xform};
use crate::gfx::{Material, material};
use crate::math::{Quat, TAU, Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Prop {
    Pistol,
    Rifle,
    Phone,
    Cigarette,
    Bottle,
}

impl Prop {
    pub const ALL: [Prop; 5] = [Prop::Pistol, Prop::Rifle, Prop::Phone, Prop::Cigarette, Prop::Bottle];
}

#[derive(Clone, Debug)]
pub struct PropMesh {
    pub mesh: StaticMesh,
    /// Detachable magazine and its seated offset (for reload clips).
    pub magazine: Option<(StaticMesh, Vec3)>,
    pub muzzle: Option<Vec3>,
    pub eject: Option<Vec3>,
    /// Where the support hand goes (two-handed props).
    pub support: Option<Vec3>,
}

/// Prop placement relative to the hand bone: grip in the fist, prop -Z along the extended fingers.
pub fn hand_socket(skel: &Skeleton, left: bool) -> Xform {
    let (hand, fingers) = if left { (Bone::HandL, Bone::FingersL) } else { (Bone::HandR, Bone::FingersR) };
    let w = skel.joint(hand);
    let f = skel.joint(fingers);
    let d = (f - w).normalize_or(-Vec3::Y);
    let n = if left { vec3(-d.y, d.x, 0.0) } else { vec3(d.y, -d.x, 0.0) }.normalize_or(Vec3::X);
    let len = (f - w).length();
    let pos = w + d * (len * 0.75) + n * (len * 0.3);
    let x_axis = if left { n } else { -n };
    Xform { t: pos - w, r: basis_quat(x_axis, vec3(0.0, 0.0, -1.0), -d) }
}

fn basis_quat(x: Vec3, y: Vec3, z: Vec3) -> Quat {
    let (m00, m11, m22) = (x.x, y.y, z.z);
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        Quat { w: 0.25 * s, x: (y.z - z.y) / s, y: (z.x - x.z) / s, z: (x.y - y.x) / s }
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        Quat { w: (y.z - z.y) / s, x: 0.25 * s, y: (y.x + x.y) / s, z: (z.x + x.z) / s }
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        Quat { w: (z.x - x.z) / s, x: (y.x + x.y) / s, y: 0.25 * s, z: (z.y + y.z) / s }
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        Quat { w: (x.y - y.x) / s, x: (z.x + x.z) / s, y: (z.y + y.z) / s, z: 0.25 * s }
    };
    q.normalize()
}

fn bx(g: &mut Geo, lo: Vec3, hi: Vec3, col: [u8; 4], mat: [u8; 4], shear: f32) {
    let c = (lo + hi) * 0.5;
    let h = (hi - lo) * 0.5;
    for (n, u, v) in [(Vec3::X, Vec3::Z, Vec3::Y), (-Vec3::X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::Z), (-Vec3::Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (-Vec3::Z, Vec3::X, Vec3::Y)] {
        let o = c + n.mul_elem(h);
        let du = u.mul_elem(h);
        let dv = v.mul_elem(h);
        let sh = |p: Vec3| vec3(p.x, p.y, p.z + (p.y - c.y) * shear);
        let p = [sh(o - du - dv), sh(o + du - dv), sh(o + du + dv), sh(o - du + dv)];
        let e = (p[1] - p[0]).cross(p[3] - p[0]);
        if e.dot(n) >= 0.0 { g.flat_quad(p, col, mat) } else { g.flat_quad([p[0], p[3], p[2], p[1]], col, mat) }
    }
}

/// Surface of revolution about Z from (radius, z) samples, outward facing.
fn lathe(g: &mut Geo, prof: &[(f32, f32)], segs: usize, center: Vec3, col: &dyn Fn(usize) -> ([u8; 4], [u8; 4])) {
    let vstart = g.len();
    let istart = g.idx.len();
    g.grid(segs, prof.len(), true, false, |i, j| {
        let a = i as f32 / segs as f32 * TAU;
        let (r, z) = prof.get(j).copied().unwrap_or((0.0, 0.0));
        let (c, m) = col(j);
        Surf::new(center + vec3(a.cos() * r, a.sin() * r, z), c, m)
    });
    let cs: Vec<Vec3> = (vstart..g.len()).map(|k| g.pos.get(k).map_or(center, |p| vec3(center.x, center.y, p.z))).collect();
    g.orient_outward(vstart, istart, &cs);
}

pub fn build_prop(p: Prop) -> PropMesh {
    let mut g = Geo::new();
    let polymer = material(0.7, 0.0, 0.0, Material::Generic);
    let steel = material(0.35, 0.9, 0.0, Material::Metal);
    let black = rgb(28, 28, 30);
    match p {
        Prop::Pistol => {
            bx(&mut g, vec3(-0.0135, 0.022, -0.17), vec3(0.0135, 0.052, 0.02), rgb(46, 46, 50), steel, 0.0);
            bx(&mut g, vec3(-0.012, 0.004, -0.15), vec3(0.012, 0.024, 0.01), black, polymer, 0.0);
            bx(&mut g, vec3(-0.0145, -0.085, -0.012), vec3(0.0145, 0.006, 0.03), rgb(36, 34, 32), polymer, -0.32);
            bx(&mut g, vec3(-0.004, -0.02, -0.07), vec3(0.004, -0.014, -0.02), black, polymer, 0.0);
            bx(&mut g, vec3(-0.004, -0.02, -0.075), vec3(0.004, 0.004, -0.068), black, polymer, 0.0);
            bx(&mut g, vec3(-0.002, -0.012, -0.045), vec3(0.002, 0.004, -0.038), rgb(60, 60, 64), steel, 0.25);
            bx(&mut g, vec3(-0.003, 0.052, -0.165), vec3(0.003, 0.058, -0.158), black, steel, 0.0);
            bx(&mut g, vec3(-0.008, 0.052, 0.005), vec3(0.008, 0.058, 0.012), black, steel, 0.0);
            let mut m = Geo::new();
            bx(&mut m, vec3(-0.011, -0.09, -0.008), vec3(0.011, 0.0, 0.022), rgb(50, 50, 52), steel, -0.32);
            PropMesh { mesh: g.to_static(), magazine: Some((m.to_static(), Vec3::ZERO)), muzzle: Some(vec3(0.0, 0.037, -0.175)), eject: Some(vec3(0.016, 0.045, -0.06)), support: Some(vec3(-0.03, -0.04, 0.0)) }
        }
        Prop::Rifle => {
            let olive = rgb(70, 72, 58);
            bx(&mut g, vec3(-0.022, 0.0, -0.2), vec3(0.022, 0.07, 0.08), rgb(40, 42, 44), steel, 0.0);
            bx(&mut g, vec3(-0.005, 0.07, -0.18), vec3(0.005, 0.078, 0.06), black, steel, 0.0);
            lathe(&mut g, &[(0.0, -0.52), (0.009, -0.52), (0.009, -0.44), (0.011, -0.44), (0.011, -0.2), (0.0, -0.2)], 8, vec3(0.0, 0.045, 0.0), &|_| (rgb(30, 30, 32), steel));
            lathe(&mut g, &[(0.0, -0.44), (0.026, -0.43), (0.028, -0.21), (0.0, -0.2)], 8, vec3(0.0, 0.042, 0.0), &|_| (olive, polymer));
            bx(&mut g, vec3(-0.016, -0.1, -0.005), vec3(0.016, 0.0, 0.035), black, polymer, -0.35);
            bx(&mut g, vec3(-0.02, -0.03, 0.08), vec3(0.02, 0.062, 0.32), olive, polymer, 0.0);
            bx(&mut g, vec3(-0.024, -0.05, 0.28), vec3(0.024, 0.07, 0.33), black, material(0.9, 0.0, 0.0, Material::Rubber), 0.0);
            bx(&mut g, vec3(-0.004, -0.02, -0.04), vec3(0.004, 0.0, -0.034), rgb(60, 60, 64), steel, 0.2);
            bx(&mut g, vec3(-0.012, 0.078, -0.1), vec3(0.012, 0.11, 0.0), black, steel, 0.0);
            lathe(&mut g, &[(0.0, -0.12), (0.016, -0.12), (0.016, 0.02), (0.0, 0.02)], 8, vec3(0.0, 0.112, 0.0), &|j| (if j == 0 { rgb(60, 90, 120) } else { black }, steel));
            let mut m = Geo::new();
            for k in 0..3 {
                let z = -0.12 + k as f32 * 0.0;
                let y = -0.06 * k as f32;
                bx(&mut m, vec3(-0.012, y - 0.065, z - 0.02 + k as f32 * 0.012), vec3(0.012, y, z + 0.022 + k as f32 * 0.012), rgb(46, 46, 48), steel, 0.0);
            }
            PropMesh { mesh: g.to_static(), magazine: Some((m.to_static(), vec3(0.0, 0.0, -0.005))), muzzle: Some(vec3(0.0, 0.045, -0.53)), eject: Some(vec3(0.024, 0.05, -0.08)), support: Some(vec3(0.0, 0.0, -0.32)) }
        }
        Prop::Phone => {
            bx(&mut g, vec3(-0.0045, -0.036, -0.15), vec3(0.0045, 0.036, 0.0), rgb(24, 24, 26), material(0.3, 0.6, 0.0, Material::Metal), 0.0);
            let n = -Vec3::X;
            let c = vec3(-0.0047, 0.0, -0.075);
            let quad = [c + vec3(0.0, -0.032, 0.07), c + vec3(0.0, 0.032, 0.07), c + vec3(0.0, 0.032, -0.07), c + vec3(0.0, -0.032, -0.07)];
            let e = (quad[1] - quad[0]).cross(quad[3] - quad[0]);
            let m = material(0.05, 0.0, 0.35, Material::Screen);
            if e.dot(n) >= 0.0 { g.flat_quad(quad, rgb(30, 60, 90), m) } else { g.flat_quad([quad[0], quad[3], quad[2], quad[1]], rgb(30, 60, 90), m) }
            PropMesh { mesh: g.to_static(), magazine: None, muzzle: None, eject: None, support: None }
        }
        Prop::Cigarette => {
            let prof = [(0.0, -0.06), (0.0038, -0.06), (0.0038, -0.058), (0.0038, -0.032), (0.0038, 0.022), (0.0035, 0.025), (0.0, 0.025)];
            lathe(&mut g, &prof, 6, vec3(0.0, 0.0, 0.0), &|j| match j {
                0..=2 => (rgb(250, 110, 40), material(0.9, 0.0, 1.0, Material::Light)),
                3 => (rgb(236, 234, 228), material(0.9, 0.0, 0.0, Material::Fabric)),
                _ => (rgb(200, 140, 70), material(0.9, 0.0, 0.0, Material::Fabric)),
            });
            PropMesh { mesh: g.to_static(), magazine: None, muzzle: None, eject: None, support: None }
        }
        Prop::Bottle => {
            let glass = material(0.05, 0.0, 0.0, Material::Glass);
            let prof = [(0.0, -0.06), (0.032, -0.06), (0.034, -0.05), (0.034, 0.08), (0.03, 0.1), (0.014, 0.135), (0.013, 0.17), (0.015, 0.175), (0.0, 0.178)];
            let mut bottle = Geo::new();
            lathe(&mut bottle, &prof, 10, Vec3::ZERO, &|j| if (2..=3).contains(&j) { (rgb(200, 30, 36), material(0.6, 0.0, 0.0, Material::Generic)) } else { (rgb(40, 90, 50), glass) });
            bottle.transform(0, &crate::math::Mat4::from_quat(Quat::from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2)));
            g.append(&bottle);
            PropMesh { mesh: g.to_static(), magazine: None, muzzle: None, eject: None, support: None }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_are_small_and_valid() {
        for p in Prop::ALL {
            let m = build_prop(p);
            let s = m.mesh.bounds.max - m.mesh.bounds.min;
            assert!(m.mesh.triangle_count() > 10 && m.mesh.triangle_count() < 800, "{p:?}");
            assert!(s.length() < 1.0 && s.length() > 0.05, "{p:?}");
        }
    }

    #[test]
    fn socket_is_near_the_hand() {
        let s = crate::mesh::human::skeleton(&crate::mesh::human::HumanParams::protagonist());
        for left in [true, false] {
            let x = hand_socket(&s, left);
            assert!(x.t.length() < 0.15 && (x.r.dot(x.r) - 1.0).abs() < 1e-3);
        }
    }
}
