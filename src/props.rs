//! Instanced scenery: vegetation and street furniture.
use crate::math::*;
use crate::mesh::*;
use crate::tex;

pub const PLANE: usize = 0;
pub const PINE: usize = 1;
pub const CYPRESS: usize = 2;
pub const OLIVE: usize = 3;
pub const PALM: usize = 4;
pub const FIR: usize = 5;
pub const BUSH: usize = 6;
pub const LAMP: usize = 7;
pub const BENCH: usize = 8;
pub const BIN: usize = 9;
pub const SIGNAL: usize = 10;
pub const POLE: usize = 11;
pub const BALE: usize = 12;
pub const BOULDER: usize = 13;
pub const STOP: usize = 14;
pub const PARASOL: usize = 15;
pub const CONTAINER: usize = 16;
pub const FENCE: usize = 17;
pub const CRANE: usize = 18;
pub const FOUNTAIN: usize = 19;
pub const TABLE: usize = 20;
pub const TUFT: usize = 21;
pub const WHEAT: usize = 22;
pub const SUNFLOWER: usize = 23;
/// Street cabinet of the fibre network; the front faces -z.
pub const CABINET: usize = 24;
/// Pull-up bar in the parks.
pub const RACK: usize = 25;
pub const KINDS: usize = 26;

/// Trunk or post radius used for collision, zero for walk-through scenery.
pub fn solid(kind: usize) -> f32 {
    match kind {
        PLANE | PINE | FIR => 0.32,
        CYPRESS | OLIVE | PALM => 0.24,
        LAMP | SIGNAL | POLE => 0.14,
        BENCH | BIN | TABLE => 0.5,
        CABINET => 0.42,
        BOULDER => 0.9,
        BALE => 0.8,
        FOUNTAIN => 3.2,
        _ => 0.0,
    }
}

fn leaves(m: &mut Mesh, c: V3, r: V3, n: u32, size: f32, rng: &mut Rng, col: [u8; 4]) {
    let lobes: Vec<(V3, f32)> = (0..if n > 20 { 7 } else { 3 })
        .map(|_| {
            let d = v3(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5).norm();
            (d.scale(r) * rng.range(0.3, 0.62), rng.range(0.42, 0.66))
        })
        .collect();
    for i in 0..n {
        let (o, k) = lobes.get(i as usize % lobes.len().max(1)).copied().unwrap_or_default();
        let d = v3(rng.f() - 0.5, rng.f() - 0.4, rng.f() - 0.5).norm();
        let p = c + o + d.scale(r) * (k * rng.range(0.7, 1.0));
        let q = v3(rng.f() - 0.5, rng.f() - 0.5, rng.f() - 0.5).norm();
        let t = (d + q * 0.9).norm().cross(v3(rng.f() - 0.5, 0.7, rng.f() - 0.5)).norm();
        let b = (d + q * 0.9).norm().cross(t).norm();
        let s = size * rng.range(0.8, 1.3);
        let out = ((p - c).norm() + UP * 0.4).norm();
        let height = ((p.y - c.y) / r.y.max(0.1) * 0.5 + 0.5).clamp(0.0, 1.0);
        let k = shade(col, (0.5 + 0.55 * height) * rng.range(0.85, 1.15));
        let base = m.verts.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.vert(p + (t * x + b * y) * s, out, [x * 0.5 + 0.5, y * 0.5 + 0.5], k, 0.8);
        }
        m.tri(tex::LEAF, [base, base + 1, base + 2]);
        m.tri(tex::LEAF, [base, base + 2, base + 3]);
    }
}
fn still(m: &mut Mesh) {
    for v in &mut m.verts {
        if v.nrm[3] == 255 {
            v.nrm[3] = 0;
        }
    }
}

pub fn build(kind: usize, low: bool) -> Mesh {
    let mut m = Mesh::default();
    let mut r = Rng::new(kind as u32 * 77 + 5);
    let n = |hi: u32, lo: u32| if low { lo } else { hi };
    let s = n(6, 3);
    let bark = rgb(0.75, 0.7, 0.62, 0.05);
    let iron = rgb(0.16, 0.18, 0.18, 0.5);
    let steel = rgb(0.6, 0.62, 0.63, 0.5);
    let o = V3::default();
    if low {
        let trunk = match kind {
            PLANE => Some((0.3, 6.0, tex::BARK, bark)),
            PINE => Some((0.28, 8.4, tex::BARK, bark)),
            FIR => Some((0.26, 8.0, tex::BARK, bark)),
            CYPRESS | OLIVE => Some((0.22, 2.4, tex::BARK, bark)),
            LAMP => Some((0.08, 7.0, tex::FLAT, iron)),
            POLE => Some((0.14, 8.2, tex::BARK, bark)),
            SIGNAL => Some((0.09, 3.4, tex::FLAT, steel)),
            _ => None,
        };
        if let Some((r0, h, mat, col)) = trunk {
            m.tube(mat, &[(-UP * 0.6, r0), (UP * h, r0 * 0.6)], 3, col, false);
            if matches!(kind, LAMP | POLE | SIGNAL) {
                let w = if kind == POLE { v3(1.1, 0.06, 0.06) } else { v3(0.1, 0.05, 0.8) };
                m.boxed(tex::FLAT, Xf::at(UP * (h - 0.6 * f32::from(kind == POLE)) + v3(0.0, 0.0, w.z)), w, 1.0, col);
            }
        }
    }
    match kind {
        LAMP | POLE | SIGNAL if low => {}
        PLANE => {
            if !low {
                m.tube(tex::BARK, &[(-UP, 0.36), (UP * 1.2, 0.25), (v3(0.1, 3.4, 0.0), 0.2), (v3(0.0, 6.4, 0.1), 0.08)], s, rgb(0.95, 0.92, 0.82, 0.05), false);
            }
            for k in 0..n(4, 0) {
                let (a, b) = (k as f32 * 1.7).sin_cos();
                m.tube(tex::BARK, &[(UP * (2.6 + k as f32 * 0.4), 0.12), (v3(a * 1.8, 5.0, b * 1.8), 0.04)], 4, bark, false);
            }
            leaves(&mut m, UP * 6.0, v3(3.1, 2.7, 3.1), n(58, 8), if low { 2.3 } else { 1.0 }, &mut r, rgb(0.62, 0.7, 0.4, 0.1));
        }
        PINE => {
            if !low {
                m.tube(tex::BARK, &[(-UP, 0.32), (v3(0.2, 4.0, 0.0), 0.24), (v3(0.0, 8.2, 0.3), 0.14)], s, rgb(0.82, 0.72, 0.64, 0.05), false);
            }
            leaves(&mut m, UP * 9.0, v3(3.7, 1.2, 3.7), n(46, 7), if low { 2.2 } else { 1.0 }, &mut r, rgb(0.46, 0.57, 0.36, 0.1));
        }
        CYPRESS => {
            if !low {
                m.tube(tex::BARK, &[(-UP, 0.2), (UP * 2.0, 0.14)], s, bark, false);
            }
            leaves(&mut m, UP * 5.4, v3(0.85, 5.2, 0.85), n(44, 7), if low { 1.4 } else { 0.62 }, &mut r, rgb(0.36, 0.46, 0.31, 0.1));
        }
        OLIVE => {
            if !low {
                m.tube(tex::BARK, &[(-UP, 0.34), (v3(0.15, 0.9, 0.0), 0.22), (v3(-0.1, 2.2, 0.2), 0.1)], s, bark, false);
            }
            leaves(&mut m, UP * 2.9, v3(1.9, 1.3, 1.9), n(40, 6), if low { 1.4 } else { 0.62 }, &mut r, rgb(0.66, 0.71, 0.56, 0.1));
        }
        PALM => {
            m.tube(tex::BARK, &[(-UP, 0.28), (v3(0.3, 4.0, 0.0), 0.2), (v3(0.1, 7.6, 0.1), 0.17)], s, bark, false);
            for k in 0..n(13, 7) {
                let (a, b) = (k as f32 * TAU / n(13, 7) as f32).sin_cos();
                let d = v3(a, 0.0, b);
                let side = v3(b, 0.0, -a) * 0.5;
                let c = v3(0.1, 7.6, 0.1);
                let path = [c, c + d * 1.4 + UP * 0.7, c + d * 2.7 + UP * 0.2, c + d * 3.3 - UP * 1.1];
                for (i, (p, q)) in path.iter().zip(path.iter().skip(1)).enumerate() {
                    let v = i as f32 / 3.0;
                    m.quad_ao(
                        tex::LEAF,
                        [*p - side, *q - side, *q + side, *p + side],
                        [[0.15, 0.2 + v * 0.5], [0.15, 0.4 + v * 0.5], [0.85, 0.4 + v * 0.5], [0.85, 0.2 + v * 0.5]],
                        rgb(0.34, 0.48, 0.2, 0.2),
                        [0.7; 4],
                    );
                }
            }
        }
        FIR => {
            if !low {
                m.tube(tex::BARK, &[(-UP, 0.28), (UP * 9.0, 0.04)], s, bark, false);
            }
            for k in 0..n(6, 3) {
                let t = k as f32 / n(6, 3) as f32;
                leaves(&mut m, UP * (2.2 + t * 7.4), v3(2.3 * (1.05 - t), 0.7, 2.3 * (1.05 - t)), n(11, 5), (if low { 1.7 } else { 1.0 }) * (1.15 - t * 0.7), &mut r, rgb(0.36, 0.48, 0.38, 0.1));
            }
        }
        BUSH => leaves(&mut m, UP * 0.5, v3(0.9, 0.6, 0.9), n(18, 4), if low { 0.8 } else { 0.45 }, &mut r, rgb(0.6, 0.66, 0.42, 0.1)),
        // One patch of standing corn: rows of stalks with a leaning top.
        WHEAT => {
            let rows = if low { 2 } else { 4 };
            for i in 0..rows {
                let z = (i as f32 + 0.5) / rows as f32 * 2.2 - 1.1;
                let bend = 0.07 * (i as f32 * 2.3).sin();
                let (a, b) = (v3(-1.12, 0.0, z), v3(1.12, 0.0, z + bend));
                let top = v3(0.05, 0.98, 0.12 + bend);
                m.quad_ao(tex::BLADES, [a, b, b + top, a + top], [[0.0, 1.0], [3.0, 1.0], [3.0, 0.0], [0.0, 0.0]], [255, 0, 255, 25], [0.35, 0.35, 1.0, 1.0]);
            }
            for i in 0..if low { 1 } else { 3 } {
                let x = i as f32 * 0.74 - 0.74 + f32::from(low) * 0.74;
                let (a, b) = (v3(x, 0.0, -1.12), v3(x + 0.1, 0.0, 1.12));
                m.quad_ao(tex::BLADES, [a, b, b + UP * 0.95, a + UP * 0.95], [[0.0, 1.0], [3.0, 1.0], [3.0, 0.0], [0.0, 0.0]], [255, 0, 255, 25], [0.35, 0.35, 1.0, 1.0]);
            }
            // Lit from above as one surface, or neighbouring patches would show as stripes.
            for v in &mut m.verts {
                v.nrm = pack_n(UP, 1.0);
            }
        }
        SUNFLOWER => {
            let (green, gold, seed) = ([92, 122, 48, 14], [236, 172, 28, 14], [74, 48, 28, 10]);
            for (k, (x, z)) in [(-0.75, -0.7), (0.1, -0.85), (0.8, -0.45), (-0.35, 0.1), (0.55, 0.3), (-0.8, 0.75), (0.15, 0.85)].into_iter().enumerate() {
                let tall = 1.45 + 0.22 * unit(hash2(k as i32, 5, 1));
                let (a, b) = (v3(x, 0.0, z), v3(x, tall, z - 0.08));
                if low {
                    m.quad_ao(
                        tex::BLADES,
                        [a - v3(0.4, 0.0, 0.0), a + v3(0.4, 0.0, 0.0), v3(x + 0.4, tall - 0.1, z), v3(x - 0.4, tall - 0.1, z)],
                        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                        green,
                        [0.35, 0.35, 1.0, 1.0],
                    );
                } else {
                    m.tube(tex::FLAT, &[(a, 0.017), (b, 0.013)], 4, green, false);
                    for i in 0..4 {
                        let (s, c) = (i as f32 * 2.4 + k as f32).sin_cos();
                        let (o, d) = (a.lerp(b, 0.28 + i as f32 * 0.13), v3(s, -0.18, c));
                        let side = v3(c, 0.0, -s) * 0.11;
                        let q = [o, o + d * 0.17 + side + UP * 0.05, o + d * 0.36, o + d * 0.17 - side + UP * 0.05];
                        m.quad(tex::FABRIC, q, [[0.0; 2]; 4], shade(green, 0.8 + 0.08 * i as f32));
                        m.quad(tex::FABRIC, [q[3], q[2], q[1], q[0]], [[0.0; 2]; 4], shade(green, 0.7));
                    }
                }
                // The head looks forwards and a little up.
                let f = Xf::axis(v3(1.0, 0.0, 0.0), 0.25);
                let c = b - f.z * 0.03;
                let n = if low { 5 } else { 11 };
                let at = |i: u32, r: f32, lift: f32| {
                    let (s, co) = (i as f32 / n as f32 * TAU).sin_cos();
                    c + (f.x * co + f.y * s) * r - f.z * lift
                };
                for i in 0..n {
                    let wide = if low || i % 2 == 0 { 0.2 } else { 0.165 };
                    let q = [at(i, 0.085, 0.02), at(i + 1, 0.085, 0.02), at(i + 1, wide, 0.0), at(i, wide, 0.0)];
                    m.quad(tex::FABRIC, q, [[0.0; 2]; 4], gold);
                    if !low {
                        m.quad(tex::FABRIC, [q[3], q[2], q[1], q[0]], [[0.0; 2]; 4], shade(gold, 0.72));
                        m.quad(tex::FABRIC, [c - f.z * 0.032, c - f.z * 0.032, at(i + 1, 0.09, 0.02), at(i, 0.09, 0.02)], [[0.0; 2]; 4], seed);
                    }
                }
            }
        }
        TUFT => {
            for k in 0..3 {
                let (a, b) = (k as f32 * PI / 3.0).sin_cos();
                let d = v3(a, 0.0, b) * 0.42;
                m.quad_ao(tex::BLADES, [-d, d, d + UP * 0.45, -d + UP * 0.45], [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], rgb(0.74, 0.74, 0.46, 0.1), [0.0, 0.0, 0.7, 0.7]);
            }
        }
        LAMP => {
            m.tube(tex::FLAT, &[(o, 0.12), (UP * 0.8, 0.1), (UP * 0.9, 0.06), (UP * 6.6, 0.045), (v3(0.0, 7.0, 0.5), 0.04), (v3(0.0, 7.1, 1.5), 0.04)], s, iron, false);
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 7.06, 1.75)), v3(0.13, 0.06, 0.32), 1.0, iron);
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 6.99, 1.75)), v3(0.1, 0.02, 0.27), 1.0, rgb(1.0, 0.9, 0.7, 0.9));
        }
        CABINET => {
            let (grey, dark) = (rgb(0.6, 0.63, 0.6, 0.3), rgb(0.3, 0.32, 0.32, 0.3));
            m.boxed(tex::CONCRETE, Xf::at(UP * 0.06), v3(0.42, 0.06, 0.22), 2.0, WHITE);
            m.boxed(tex::FLAT, Xf::at(UP * 0.7), v3(0.38, 0.58, 0.18), 1.0, grey);
            m.boxed(tex::FLAT, Xf::at(UP * 1.3), v3(0.42, 0.025, 0.22), 1.0, dark);
            if !low {
                m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.7, -0.183)), v3(0.004, 0.54, 0.003), 1.0, dark);
                m.boxed(tex::FLAT, Xf::at(v3(0.05, 0.72, -0.19)), v3(0.012, 0.06, 0.012), 1.0, dark);
                m.boxed(tex::FLAT, Xf::at(v3(-0.19, 1.05, -0.184)), v3(0.1, 0.045, 0.003), 1.0, rgb(0.1, 0.4, 0.42, 0.4));
                for k in 0..5 {
                    m.boxed(tex::FLAT, Xf::at(v3(0.19, 0.3 + k as f32 * 0.045, -0.184)), v3(0.11, 0.01, 0.003), 1.0, dark);
                }
            }
        }
        RACK => {
            let (steel, grip) = (rgb(0.16, 0.36, 0.44, 0.45), rgb(0.62, 0.64, 0.66, 0.7));
            for x in [-0.72, 0.72] {
                m.tube(tex::FLAT, &[(v3(x, 0.0, 0.0), 0.045), (v3(x, crate::skill::BAR + 0.14, 0.0), 0.045)], 10, steel, true);
                m.boxed(tex::CONCRETE, Xf::at(v3(x, 0.02, 0.0)), v3(0.16, 0.03, 0.16), 2.0, WHITE);
            }
            let y = crate::skill::BAR;
            m.tube(tex::METAL, &[(v3(-0.72, y, 0.0), 0.017), (v3(0.72, y, 0.0), 0.017)], 8, grip, false);
        }
        BENCH => {
            for k in 0..4 {
                m.boxed(tex::WOOD, Xf::at(v3(0.0, 0.45, -0.2 + k as f32 * 0.13)), v3(0.9, 0.02, 0.055), 1.5, WHITE);
            }
            for k in 0..2 {
                m.boxed(tex::WOOD, Xf::at(v3(0.0, 0.68 + k as f32 * 0.17, -0.3)), v3(0.9, 0.06, 0.02), 1.5, WHITE);
            }
            for x in [-0.75, 0.75] {
                m.boxed(tex::FLAT, Xf::at(v3(x, 0.22, 0.0)), v3(0.03, 0.22, 0.24), 1.0, iron);
                m.boxed(tex::FLAT, Xf::at(v3(x, 0.66, -0.27)), v3(0.03, 0.24, 0.02), 1.0, iron);
            }
        }
        BIN => {
            m.boxed(tex::METAL, Xf::at(UP * 0.68), v3(0.62, 0.52, 0.5), 1.4, rgb(0.22, 0.42, 0.28, 0.3));
            m.boxed(tex::FLAT, Xf::at(UP * 1.24), v3(0.66, 0.05, 0.54), 1.0, rgb(0.16, 0.3, 0.2, 0.3));
            for x in [-0.5, 0.5] {
                m.boxed(tex::FLAT, Xf::at(v3(x, 0.08, 0.35)), v3(0.05, 0.08, 0.08), 1.0, iron);
            }
        }
        SIGNAL => {
            m.tube(tex::FLAT, &[(o, 0.09), (UP * 3.4, 0.06)], s, steel, true);
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 2.95, 0.12)), v3(0.16, 0.45, 0.1), 1.0, rgb(0.06, 0.06, 0.06, 0.4));
            for (k, c) in [rgb(0.8, 0.1, 0.08, 0.9), rgb(0.75, 0.5, 0.08, 0.9), rgb(0.1, 0.62, 0.25, 0.9)].into_iter().enumerate() {
                m.boxed(tex::FLAT, Xf::at(v3(0.0, 3.22 - k as f32 * 0.27, 0.22)), v3(0.09, 0.09, 0.02), 1.0, c);
            }
        }
        POLE => {
            m.tube(tex::BARK, &[(-UP, 0.16), (UP * 8.2, 0.1)], s, bark, true);
            m.boxed(tex::WOOD, Xf::at(UP * 7.5), v3(1.1, 0.06, 0.06), 1.0, WHITE);
        }
        BALE => m.tube(tex::FIELD, &[(v3(-0.7, 0.75, 0.0), 0.02), (v3(-0.7, 0.75, 0.0), 0.78), (v3(0.7, 0.75, 0.0), 0.78)], n(12, 7), rgb(1.0, 0.92, 0.6, 0.05), true),
        BOULDER => {
            m.tube(tex::ROCK, &[(-UP * 0.5, 0.9), (v3(0.1, 0.3, 0.0), 1.15), (v3(0.2, 0.9, 0.1), 0.7), (v3(0.1, 1.15, 0.0), 0.1)], n(8, 5), WHITE, true);
        }
        STOP => {
            m.boxed(tex::FLAT, Xf::at(UP * 2.4), v3(1.9, 0.05, 0.8), 1.0, iron);
            // Panelled below, open above, so that one sees out from under the roof.
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.62, -0.72)), v3(1.8, 0.38, 0.02), 1.0, rgb(0.1, 0.38, 0.46, 0.35));
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 1.02, -0.72)), v3(1.8, 0.025, 0.035), 1.0, steel);
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 2.2, -0.72)), v3(1.8, 0.03, 0.03), 1.0, iron);
            for x in [-1.8, 1.8] {
                m.boxed(tex::FLAT, Xf::at(v3(x, 1.2, -0.72)), v3(0.04, 1.2, 0.04), 1.0, iron);
                m.boxed(tex::FLAT, Xf::at(v3(x, 1.2, 0.7)), v3(0.04, 1.2, 0.04), 1.0, iron);
            }
            m.boxed(tex::WOOD, Xf::at(v3(0.0, 0.48, -0.45)), v3(1.4, 0.03, 0.2), 1.0, WHITE);
            // Flag of the stop with the timetable under it.
            m.boxed(tex::FLAT, Xf::at(v3(2.35, 1.4, 0.55)), v3(0.03, 1.4, 0.03), 1.0, iron);
            m.boxed(tex::FLAT, Xf::at(v3(2.35, 2.55, 0.55)), v3(0.05, 0.24, 0.24), 1.0, rgb(0.1, 0.38, 0.46, 0.3));
            m.boxed(tex::FLAT, Xf::at(v3(2.35, 2.55, 0.55)), v3(0.055, 0.07, 0.15), 1.0, rgb(0.94, 0.92, 0.86, 0.2));
            m.boxed(tex::FLAT, Xf::at(v3(2.35, 1.5, 0.55)), v3(0.04, 0.28, 0.18), 1.0, rgb(0.92, 0.9, 0.84, 0.2));
        }
        PARASOL => {
            m.tube(tex::WOOD, &[(o, 0.03), (UP * 2.2, 0.03)], 4, WHITE, false);
            m.tube(tex::FABRIC, &[(UP * 1.85, 1.35), (UP * 2.35, 0.03)], n(10, 6), PAINT, false);
            m.boxed(tex::WOOD, Xf::at(v3(1.3, 0.28, 0.0)), v3(0.32, 0.04, 0.95), 1.0, WHITE);
            m.boxed(tex::FABRIC, Xf::axis(v3(1.0, 0.0, 0.0), -0.7).then(Xf::at(v3(1.3, 0.75, -0.55))), v3(0.32, 0.04, 0.35), 1.0, PAINT);
        }
        CONTAINER => {
            m.boxed(tex::METAL, Xf::at(UP * 1.3), v3(3.03, 1.3, 1.22), 2.4, PAINT);
        }
        FENCE => {
            m.quad(tex::RAIL, [v3(-2.0, 0.0, 0.0), v3(2.0, 0.0, 0.0), v3(2.0, 1.1, 0.0), v3(-2.0, 1.1, 0.0)], [[0.0, 1.0], [3.0, 1.0], [3.0, 0.0], [0.0, 0.0]], iron);
        }
        CRANE => {
            for (x, z) in [(-5.0, -4.0), (5.0, -4.0), (-5.0, 4.0), (5.0, 4.0)] {
                m.boxed(tex::METAL, Xf::at(v3(x, 11.0, z)), v3(0.45, 11.0, 0.45), 3.0, PAINT);
            }
            m.boxed(tex::METAL, Xf::at(UP * 22.0), v3(5.6, 0.7, 4.6), 3.0, PAINT);
            m.boxed(tex::METAL, Xf::at(v3(0.0, 24.0, 12.0)), v3(0.8, 0.8, 26.0), 3.0, PAINT);
            m.boxed(tex::METAL, Xf::at(v3(0.0, 28.0, 0.0)), v3(0.5, 5.0, 0.5), 3.0, PAINT);
            m.boxed(tex::GLASS, Xf::at(v3(1.8, 22.6, 6.0)), v3(1.1, 1.2, 1.2), 3.0, WHITE);
            m.tube(tex::FLAT, &[(v3(0.0, 23.0, 28.0), 0.05), (v3(0.0, 8.0, 28.0), 0.05)], 4, iron, false);
        }
        FOUNTAIN => {
            m.tube(tex::STONE, &[(o, 3.2), (UP * 0.65, 3.2), (UP * 0.65, 2.8), (UP * 0.42, 2.8)], n(20, 9), WHITE, false);
            m.tube(tex::GLASS, &[(UP * 0.4, 2.8), (UP * 0.46, 0.4)], n(20, 9), rgb(0.5, 0.8, 0.85, 0.95), false);
            m.tube(tex::STONE, &[(o, 0.45), (UP * 1.6, 0.3), (UP * 1.8, 1.1), (UP * 2.0, 1.15), (UP * 1.95, 0.2), (UP * 2.7, 0.12)], n(14, 6), WHITE, true);
        }
        TABLE => {
            m.tube(tex::FLAT, &[(o, 0.24), (UP * 0.03, 0.04), (UP * 0.72, 0.04)], 6, iron, false);
            m.tube(tex::WOOD, &[(UP * 0.72, 0.42), (UP * 0.76, 0.42)], n(12, 6), WHITE, true);
            for k in 0..3 {
                let (a, b) = (k as f32 * TAU / 3.0).sin_cos();
                let c = v3(a * 0.8, 0.0, b * 0.8);
                m.boxed(tex::WOOD, Xf::yaw(-k as f32 * TAU / 3.0, c + UP * 0.45), v3(0.2, 0.025, 0.2), 1.0, WHITE);
                m.boxed(tex::WOOD, Xf::at(c + v3(a * 0.19, 0.68, b * 0.19)), v3(0.18, 0.2, 0.18).scale(v3(b.abs().max(0.1), 1.0, a.abs().max(0.1))), 1.0, WHITE);
                m.boxed(tex::FLAT, Xf::at(c + UP * 0.22), v3(0.15, 0.22, 0.15), 1.0, iron);
            }
        }
        _ => {}
    }
    still(&mut m);
    m
}

/// How far a phone leans back in the palm, so that its glass meets the eyes.
const LEAN: f32 = -0.9;
const REST: V3 = V3 { x: 0.0, y: 0.045, z: -0.035 };
/// The frame of a phone's middle in its mesh: up its length, out of its glass.
pub fn held() -> Xf {
    Xf::axis(v3(1.0, 0.0, 0.0), LEAN).then(Xf::at(REST))
}
/// The way a phone lies in its mesh, undone.
pub fn unheld() -> Xf {
    Xf::at(REST * -1.0).then(Xf::axis(v3(1.0, 0.0, 0.0), -LEAN))
}
/// A phone lying in the palm: glass towards the face, camera bump on the back.
pub fn handset(shell: [u8; 4], best: bool) -> Mesh {
    let mut m = Mesh::default();
    let body = held();
    let at = |x: f32, y: f32, z: f32| Xf { t: body.point(v3(x, y, z)), ..body };
    let soft = crate::interior::soft;
    let glass = rgb(0.5, 0.62, 0.68, 0.95);
    if best {
        flagship(&mut m, body, shell);
        soft(&mut m, tex::FLAT, at(0.0, 0.0, 0.0036), v3(0.0349, 0.0758, 0.0006), 0.0005, glass);
        return m;
    }
    soft(&mut m, tex::FLAT, at(0.0, 0.0, 0.0), v3(0.036, 0.077, 0.0034), 0.003, shell);
    soft(&mut m, tex::FLAT, at(0.0, 0.0, 0.0033), v3(0.0335, 0.0745, 0.0006), 0.0005, glass);
    soft(&mut m, tex::FLAT, at(-0.017, 0.055, -0.0045), v3(0.013, 0.016, 0.0016), 0.0014, rgb(0.05, 0.06, 0.07, 0.95));
    // The socket the lead goes into.
    m.boxed(tex::FLAT, at(0.0, -0.0771, 0.0), v3(0.0045, 0.0003, 0.0014), 1.0, rgb(0.02, 0.02, 0.02, 0.3));
    m
}
/// The best phone of the house: a metal frame, a long eye across its shoulders and the ring that finds the disc.
pub fn flagship(m: &mut Mesh, body: Xf, shell: [u8; 4]) {
    let at = |x: f32, y: f32, z: f32| Xf { t: body.point(v3(x, y, z)), ..body };
    let soft = crate::interior::soft;
    let (metal, dark) = (rgb(0.62, 0.6, 0.57, 0.95), rgb(0.03, 0.035, 0.045, 0.97));
    soft(m, tex::FLAT, at(0.0, 0.0, 0.0), v3(0.0364, 0.0776, 0.0031), 0.0029, metal);
    soft(m, tex::FLAT, at(0.0, 0.0, -0.0008), v3(0.0352, 0.0764, 0.003), 0.0026, shell);
    soft(m, tex::FLAT, at(0.0, 0.0555, -0.0042), v3(0.0315, 0.0088, 0.0015), 0.0014, dark);
    for (k, r) in [0.0066, 0.0066, 0.0048, 0.0022].into_iter().enumerate() {
        let c = at([-0.0215, -0.0035, 0.0125, 0.0245].at(k), 0.0555, -0.0057);
        let o = |z: f32| c.point(v3(0.0, 0.0, -z));
        m.tube(tex::FLAT, &[(o(0.0), r), (o(0.0011), r), (o(0.0011), r * 0.78)], 20, metal, false);
        m.tube(tex::FLAT, &[(o(0.0009), r * 0.78), (o(0.0006), 0.0)], 20, if k == 3 { rgb(0.95, 0.9, 0.74, 0.5) } else { dark }, false);
    }
    let ring: Vec<(V3, f32)> = (0..=40).map(|k| k as f32 / 40.0 * TAU).map(|a| (body.point(v3(a.cos() * 0.0235, a.sin() * 0.0235 - 0.008, -0.0037)), 0.0006)).collect();
    m.tube(tex::FLAT, &ring, 5, metal, false);
    m.boxed(tex::FLAT, at(0.0, -0.0777, 0.0), v3(0.0045, 0.0003, 0.0014), 1.0, rgb(0.02, 0.02, 0.02, 0.3));
}
/// The small rounded phone Selim had before prison: a home key under the screen and a shell like a pebble.
pub fn old_handset() -> Mesh {
    let mut m = Mesh::default();
    let body = Xf { t: REST - UP * 0.01, ..held() };
    let at = |x: f32, y: f32, z: f32| Xf { t: body.point(v3(x, y, z)), ..body };
    let (shell, rim, dark) = (rgb(0.86, 0.88, 0.9, 0.85), rgb(0.62, 0.65, 0.69, 0.95), rgb(0.03, 0.04, 0.05, 0.95));
    let soft = crate::interior::soft;
    soft(&mut m, tex::FLAT, at(0.0, 0.0, 0.0), v3(0.0315, 0.0605, 0.0046), 0.0045, rim);
    soft(&mut m, tex::FLAT, at(0.0, 0.0, -0.0006), v3(0.0305, 0.0595, 0.0049), 0.0048, shell);
    soft(&mut m, tex::FLAT, at(0.0, 0.0, 0.0016), v3(0.0303, 0.0593, 0.0034), 0.0033, shell);
    m.boxed(tex::FLAT, at(0.0, 0.0035, 0.0052), v3(0.0262, 0.0436, 0.0002), 1.0, rgb(0.16, 0.34, 0.52, 0.95));
    soft(&mut m, tex::FLAT, at(0.0, -0.0512, 0.005), v3(0.0078, 0.0033, 0.0008), 0.0008, rim);
    m.boxed(tex::FLAT, at(0.0, 0.0535, 0.0051), v3(0.0062, 0.0008, 0.0002), 1.0, dark);
    m.boxed(tex::FLAT, at(0.0165, 0.0535, 0.0051), v3(0.0013, 0.0013, 0.0002), 1.0, dark);
    soft(&mut m, tex::FLAT, at(0.0, 0.0445, -0.0057), v3(0.0052, 0.0052, 0.001), 0.001, dark);
    m.boxed(tex::FLAT, at(0.0135, 0.0445, -0.0055), v3(0.0022, 0.0012, 0.0004), 1.0, rgb(0.95, 0.93, 0.82, 0.9));
    m
}
/// A taped cardboard box with an address label.
pub fn parcel() -> Mesh {
    let mut m = Mesh::default();
    let (w, h, d) = (0.19, 0.13, 0.15);
    m.boxed(tex::PLASTER, Xf::ID, v3(w, h, d), 1.0, rgb(0.66, 0.5, 0.33, 0.1));
    m.boxed(tex::FLAT, Xf::ID, v3(0.028, h + 0.0012, d + 0.0012), 1.0, rgb(0.76, 0.66, 0.46, 0.55));
    m.boxed(tex::FLAT, Xf::at(v3(0.1, h + 0.001, 0.05)), v3(0.055, 0.0012, 0.038), 1.0, rgb(0.92, 0.91, 0.88, 0.3));
    for k in 0..6 {
        m.boxed(tex::FLAT, Xf::at(v3(0.063 + k as f32 * 0.014, h + 0.0026, 0.062)), v3(0.002 + (k % 3) as f32 * 0.0013, 0.0006, 0.014), 1.0, rgb(0.1, 0.1, 0.1, 0.3));
    }
    m
}
