use crate::math::*;
use crate::mesh::Mesh;
use crate::tex;

#[derive(Clone, Copy)]
pub struct Weapon {
    pub name: [&'static str; 2],
    pub damage: f32,
    pub gap: f32,
    pub spread: f32,
    pub kick: f32,
    pub clip: u32,
    pub reload: f32,
    pub auto: bool,
    pub pellets: u32,
    pub long: bool,
    pub price: u32,
    pub sound: usize,
    pub muzzle: V3,
}
const GUN: Weapon =
    Weapon { name: ["", ""], damage: 24.0, gap: 0.16, spread: 0.012, kick: 0.6, clip: 15, reload: 1.5, auto: false, pellets: 1, long: false, price: 900, sound: 0, muzzle: v3(0.0, 0.05, -0.2) };
pub const ALL: [Weapon; 7] = [
    Weapon { name: ["Yumruk", "Fists"], damage: 16.0, gap: 0.45, clip: 0, price: 0, ..GUN },
    Weapon { name: ["Sakar 9", "Sakar 9"], ..GUN },
    Weapon { name: ["Kartal .45", "Kartal .45"], damage: 38.0, gap: 0.22, kick: 1.0, clip: 8, price: 1600, sound: 1, ..GUN },
    Weapon {
        name: ["Tarak M", "Tarak M"],
        damage: 19.0,
        gap: 0.085,
        spread: 0.024,
        kick: 0.45,
        clip: 32,
        reload: 1.9,
        auto: true,
        long: true,
        price: 2800,
        sound: 2,
        muzzle: v3(0.0, 0.03, -0.42),
        ..GUN
    },
    Weapon {
        name: ["Bozkır 7", "Bozkır 7"],
        damage: 34.0,
        gap: 0.1,
        spread: 0.016,
        kick: 0.8,
        clip: 30,
        reload: 2.2,
        auto: true,
        long: true,
        price: 5200,
        sound: 3,
        muzzle: v3(0.0, 0.03, -0.62),
        ..GUN
    },
    Weapon {
        name: ["Şahin K", "Şahin K"],
        damage: 29.0,
        gap: 0.078,
        spread: 0.01,
        kick: 0.6,
        clip: 30,
        reload: 2.0,
        auto: true,
        long: true,
        price: 7400,
        sound: 4,
        muzzle: v3(0.0, 0.03, -0.58),
        ..GUN
    },
    Weapon {
        name: ["Çifte Pompalı", "Ridge Pump"],
        damage: 17.0,
        gap: 0.85,
        spread: 0.055,
        kick: 1.9,
        clip: 6,
        reload: 2.8,
        pellets: 8,
        long: true,
        price: 3300,
        sound: 5,
        muzzle: v3(0.0, 0.03, -0.66),
        ..GUN
    },
];

pub const CARD: [usize; 2] = [256, 128];
/// Side-on silhouettes of every weapon, one card below the other, as white with coverage in alpha.
pub fn cards() -> Vec<u8> {
    let [w, h] = CARD;
    let mut out = vec![255u8; w * h * ALL.len() * 4];
    for (k, card) in out.chunks_mut(w * h * 4).enumerate() {
        let hit = if k == 0 { fist(w * 3, h * 3) } else { profile(&model(k), w * 3, h * 3) };
        for (i, px) in card.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % w * 3, i / w * 3);
            let n = (0..9).filter(|s| hit.at((y + s / 3) * w * 3 + x + s % 3)).count();
            px[3] = (n * 255 / 9) as u8;
        }
    }
    out
}
fn profile(m: &Mesh, w: usize, h: usize) -> Vec<bool> {
    let p: Vec<V2> = m.verts.iter().map(|v| v2(-v.pos[2], -v.pos[1])).collect();
    let (mut a, mut b) = (v2(f32::MAX, f32::MAX), v2(f32::MIN, f32::MIN));
    for q in &p {
        a = v2(a.x.min(q.x), a.y.min(q.y));
        b = v2(b.x.max(q.x), b.y.max(q.y));
    }
    // Small guns stay smaller than rifles, but not to scale.
    let long = (b.x - a.x).max(0.05);
    let fit = w as f32 * lerp(0.56, 0.94, smooth(0.2, 0.7, long));
    let k = (fit / long).min(h as f32 * 0.9 / (b.y - a.y).max(0.01));
    let mid = (a + b) * 0.5;
    let at = |i: u32| (p.at(i as usize) - mid) * k + v2(w as f32, h as f32) * 0.5;
    let mut out = vec![false; w * h];
    for t in m.tris.iter().flat_map(|t| t.1.as_chunks::<3>().0) {
        let [a, b, c] = t.map(at);
        let area = (b - a).cross(c - a);
        if area.abs() < 1e-3 {
            continue;
        }
        let lo = v2(a.x.min(b.x).min(c.x).max(0.0), a.y.min(b.y).min(c.y).max(0.0));
        let hi = v2(a.x.max(b.x).max(c.x).min(w as f32 - 1.0), a.y.max(b.y).max(c.y).min(h as f32 - 1.0));
        for y in lo.y as usize..=hi.y.max(0.0) as usize {
            for x in lo.x as usize..=hi.x.max(0.0) as usize {
                let q = v2(x as f32 + 0.5, y as f32 + 0.5);
                let e = [(b - a).cross(q - a), (c - b).cross(q - b), (a - c).cross(q - c)].map(|v| v * area.signum() >= 0.0);
                if e == [true; 3] {
                    put(&mut out, y * w + x, true);
                }
            }
        }
    }
    out
}
/// A clenched hand seen from the side, built from rounded strokes with gaps between the fingers.
fn fist(w: usize, h: usize) -> Vec<bool> {
    let limb = |p: V2, a: V2, b: V2, r: f32| {
        let d = b - a;
        let t = ((p - a).dot(d) / d.len2().max(1e-6)).clamp(0.0, 1.0);
        (p - a - d * t).len() - r
    };
    (0..w * h)
        .map(|i| {
            let p = (v2((i % w) as f32, (i / w) as f32) - v2(w as f32, h as f32) * 0.5) * (1.0 / h as f32);
            let mut d = limb(p, v2(-0.62, 0.05), v2(-0.2, 0.03), 0.135).min(limb(p, v2(-0.14, -0.1), v2(-0.1, 0.12), 0.2));
            let mut gap = f32::MAX;
            for k in 0..4 {
                let y = -0.215 + k as f32 * 0.135;
                let x = 0.22 - (k as f32 - 1.0).abs() * 0.018;
                let f = limb(p, v2(0.02, y), v2(x, y), 0.066);
                gap = gap.min((f + 0.002).abs());
                d = d.min(f);
            }
            let thumb = limb(p, v2(-0.12, -0.02), v2(0.1, 0.03), 0.062);
            (d < 0.0 && thumb > 0.016 && !(gap < 0.004 && p.x > 0.0)) || thumb < 0.0
        })
        .collect()
}

const STEEL: [u8; 4] = [50, 51, 54, 190];
const WORN: [u8; 4] = [84, 85, 88, 215];
const WOOD: [u8; 4] = [132, 82, 48, 130];
const POLY: [u8; 4] = [34, 35, 36, 90];

/// Barrel along -z, grip at the origin.
pub fn model(kind: usize) -> Mesh {
    let mut m = Mesh::default();
    let side = |m: &mut Mesh, pts: &[(f32, f32)], half: f32, col: [u8; 4], mat: usize| {
        let c = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / pts.len() as f32, a.1 + p.1 / pts.len() as f32));
        let edge = 0.95;
        let at = |p: (f32, f32), x: f32, k: f32| v3(x, c.1 + (p.1 - c.1) * k, -(c.0 + (p.0 - c.0) * k));
        let n = pts.len();
        for s in [1.0f32, -1.0] {
            let mut face: Vec<V3> = pts.iter().map(|p| at(*p, half * s, edge)).collect();
            if s > 0.0 {
                face.reverse();
            }
            m.poly(mat, &face, 0.3, col);
        }
        for i in 0..n {
            let (a, b) = (pts.at(i), pts.at((i + 1) % n));
            for (x0, k0, x1, k1) in [(half, edge, half * 0.8, 1.0), (half * 0.8, 1.0, -half * 0.8, 1.0), (-half * 0.8, 1.0, -half, edge)] {
                m.quad(mat, [at(b, x0, k0), at(a, x0, k0), at(a, x1, k1), at(b, x1, k1)], [[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]], col);
            }
        }
    };
    let barrel = |m: &mut Mesh, y: f32, a: f32, b: f32, r: f32, col: [u8; 4]| {
        m.tube(tex::FLAT, &[(v3(0.0, y, -a), r), (v3(0.0, y, -b), r), (v3(0.0, y, -b), r * 0.55), (v3(0.0, y, -b + 0.02), r * 0.5)], 10, col, false)
    };
    match kind {
        1 | 2 => {
            let big = kind == 2;
            let l = if big { 0.17 } else { 0.15 };
            let body = if big { WORN } else { STEEL };
            side(&mut m, &[(-0.045, 0.03), (l, 0.03), (l, 0.066), (l - 0.008, 0.072), (-0.04, 0.072), (-0.048, 0.06)], 0.0125, body, tex::FLAT);
            side(&mut m, &[(-0.035, 0.005), (0.1, 0.012), (l - 0.012, 0.018), (l - 0.012, 0.031), (-0.04, 0.031)], 0.011, POLY, tex::FLAT);
            side(&mut m, &[(-0.062, -0.085), (-0.012, -0.09), (0.012, 0.012), (-0.035, 0.02), (-0.045, 0.0)], 0.0135, if big { WOOD } else { POLY }, if big { tex::WOOD } else { tex::FLAT });
            m.tube(tex::FLAT, &[(v3(0.0, 0.01, -0.02), 0.003), (v3(0.0, -0.018, -0.025), 0.003), (v3(0.0, -0.022, -0.05), 0.003), (v3(0.0, 0.01, -0.062), 0.003)], 5, POLY, false);
            m.tube(tex::FLAT, &[(v3(0.0, 0.008, -0.034), 0.003), (v3(0.0, -0.012, -0.038), 0.0025)], 4, STEEL, true);
            barrel(&mut m, 0.056, l - 0.01, l + 0.004, 0.007, WORN);
            for i in 0..5 {
                let z = 0.03 - i as f32 * 0.006;
                m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.052, z)), v3(0.0132, 0.014, 0.001), 1.0, POLY);
            }
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.075, -l + 0.012)), v3(0.0015, 0.004, 0.004), 1.0, WORN);
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.075, 0.034)), v3(0.007, 0.004, 0.003), 1.0, POLY);
        }
        3 => {
            m.tube(tex::FLAT, &[(v3(0.0, 0.03, 0.12), 0.018), (v3(0.0, 0.03, 0.11), 0.021), (v3(0.0, 0.03, -0.2), 0.021), (v3(0.0, 0.03, -0.21), 0.014)], 12, STEEL, false);
            m.tube(tex::FLAT, &[(v3(0.0, 0.03, -0.2), 0.016), (v3(0.0, 0.03, -0.33), 0.016), (v3(0.0, 0.03, -0.335), 0.008), (v3(0.0, 0.03, -0.42), 0.008)], 10, WORN, true);
            side(&mut m, &[(0.13, -0.17), (0.165, -0.17), (0.165, 0.01), (0.13, 0.01)], 0.011, WORN, tex::FLAT);
            side(&mut m, &[(-0.05, -0.09), (-0.015, -0.09), (0.015, 0.012), (-0.03, 0.012)], 0.013, WOOD, tex::WOOD);
            for y in [0.03, -0.055] {
                m.tube(tex::FLAT, &[(v3(0.0, y, 0.11), 0.005), (v3(0.0, y, 0.32), 0.005)], 5, WORN, false);
            }
            m.tube(tex::FLAT, &[(v3(0.0, 0.04, 0.32), 0.006), (v3(0.0, -0.09, 0.325), 0.006)], 6, WORN, true);
            m.tube(tex::FLAT, &[(v3(0.02, 0.035, -0.05), 0.005), (v3(0.045, 0.035, -0.05), 0.006)], 6, WORN, true);
        }
        4 | 5 => {
            let old = kind == 4;
            let (grip, stock) = if old { (WOOD, WOOD) } else { (POLY, POLY) };
            let mat = if old { tex::WOOD } else { tex::FLAT };
            side(&mut m, &[(-0.1, -0.005), (0.18, -0.005), (0.18, 0.045), (0.12, 0.062), (-0.08, 0.062), (-0.1, 0.045)], 0.018, STEEL, tex::FLAT);
            side(&mut m, &[(0.18, 0.0), (0.36, 0.006), (0.36, 0.045), (0.18, 0.05)], 0.02, grip, mat);
            side(&mut m, &[(-0.34, -0.09), (-0.33, 0.03), (-0.1, 0.04), (-0.1, 0.0), (-0.2, -0.02)], 0.017, stock, mat);
            side(&mut m, &[(-0.055, -0.1), (-0.02, -0.1), (0.01, 0.0), (-0.035, 0.0)], 0.013, grip, mat);
            if old {
                side(&mut m, &[(0.1, 0.0), (0.15, 0.0), (0.175, -0.09), (0.215, -0.165), (0.17, -0.185), (0.125, -0.1)], 0.012, WORN, tex::FLAT);
                m.tube(tex::FLAT, &[(v3(0.0, 0.066, -0.17), 0.009), (v3(0.0, 0.06, -0.42), 0.009)], 8, STEEL, true);
            } else {
                side(&mut m, &[(0.09, 0.0), (0.145, 0.0), (0.16, -0.16), (0.105, -0.165)], 0.012, POLY, tex::FLAT);
                m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.068, -0.08)), v3(0.009, 0.005, 0.15), 1.0, POLY);
                for (x, y, hx, hy) in [(0.0, 0.076, 0.016, 0.003), (0.0, 0.112, 0.016, 0.002), (-0.015, 0.094, 0.002, 0.018), (0.015, 0.094, 0.002, 0.018)] {
                    m.boxed(tex::FLAT, Xf::at(v3(x, y, -0.02)), v3(hx, hy, 0.014), 1.0, POLY);
                }
            }
            m.tube(tex::FLAT, &[(v3(0.0, 0.03, -0.35), 0.0085), (v3(0.0, 0.03, -0.55), 0.008), (v3(0.0, 0.03, -0.552), 0.012), (v3(0.0, 0.03, -0.61), 0.012)], 10, WORN, true);
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.055, -0.5)), v3(0.003, 0.025, 0.006), 1.0, STEEL);
            m.tube(tex::FLAT, &[(v3(0.0, 0.0, -0.02), 0.003), (v3(0.0, -0.028, -0.03), 0.003), (v3(0.0, -0.028, -0.07), 0.003), (v3(0.0, 0.0, -0.085), 0.003)], 5, STEEL, false);
        }
        6 => {
            side(&mut m, &[(-0.1, -0.005), (0.14, -0.005), (0.14, 0.05), (-0.07, 0.055), (-0.1, 0.035)], 0.019, STEEL, tex::FLAT);
            side(&mut m, &[(-0.36, -0.1), (-0.35, 0.02), (-0.16, 0.03), (-0.1, 0.035), (-0.09, -0.005), (-0.16, -0.035)], 0.019, WOOD, tex::WOOD);
            m.tube(tex::FLAT, &[(v3(0.0, 0.036, -0.13), 0.0125), (v3(0.0, 0.036, -0.66), 0.012)], 12, STEEL, true);
            m.tube(tex::FLAT, &[(v3(0.0, 0.009, -0.13), 0.0115), (v3(0.0, 0.009, -0.56), 0.0115)], 10, STEEL, true);
            m.tube(tex::WOOD, &[(v3(0.0, 0.008, -0.28), 0.018), (v3(0.0, 0.008, -0.29), 0.023), (v3(0.0, 0.008, -0.44), 0.023), (v3(0.0, 0.008, -0.45), 0.018)], 12, WOOD, true);
            m.tube(tex::FLAT, &[(v3(0.0, 0.0, 0.03), 0.003), (v3(0.0, -0.03, 0.02), 0.003), (v3(0.0, -0.03, -0.03), 0.003), (v3(0.0, 0.0, -0.045), 0.003)], 5, STEEL, false);
        }
        _ => {}
    }
    crate::cars::smooth_normals(&m, 0.8)
}
