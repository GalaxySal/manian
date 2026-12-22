//! The farm's machines: a tractor with a reaping header, and the wagon that takes the sheaves.
use crate::bikes::{guard, loft, pair, puck, rod};
use crate::cars::{CHROME, DARK, Model, Spec, TYRE, WORN, smooth_normals};
use crate::interior::soft;
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, rgb};
use crate::phys::Car;
use crate::tex;

const X: V3 = v3(1.0, 0.0, 0.0);
const FRONT: f32 = 0.46;
const CREAM: [u8; 4] = [222, 212, 184, 170];
const SEAT: [u8; 4] = [30, 28, 27, 70];
/// Middle of the cutting bar and half its width.
pub const HEAD: V3 = v3(0.0, 0.1, -2.62);
pub const REACH: f32 = 1.2;
const REEL: V3 = v3(0.0, 0.8, -2.62);

fn tyre(r: f32, half: f32, fine: bool) -> Mesh {
    let mut m = Mesh::default();
    let n = if fine { 28 } else { 12 };
    let ring = |x: f32, k: f32| (X * (x * half), r * k);
    m.tube(
        tex::FLAT,
        &[ring(-0.7, 0.58), ring(-0.95, 0.72), ring(-1.0, 0.86), ring(-0.88, 0.94), ring(-0.5, 0.965), ring(0.5, 0.965), ring(0.88, 0.94), ring(1.0, 0.86), ring(0.95, 0.72), ring(0.7, 0.58)],
        n,
        TYRE,
        false,
    );
    m.tube(tex::FLAT, &[ring(0.72, 0.6), ring(0.66, 0.56), ring(0.3, 0.5), ring(0.25, 0.2), ring(0.5, 0.17), ring(0.52, 0.0)], n, CREAM, false);
    m.tube(tex::FLAT, &[ring(-0.72, 0.6), ring(-0.2, 0.5), ring(-0.1, 0.0)], n, DARK, false);
    let mut m = smooth_normals(&m, 0.8);
    if fine {
        let bars = (r * 22.0) as i32;
        for i in 0..bars {
            for s in [-1.0f32, 1.0] {
                let a = (i as f32 + if s > 0.0 { 0.5 } else { 0.0 }) / bars as f32 * TAU;
                let f = Xf::axis(X, a);
                let at = f.point(v3(s * half * 0.5, r * 0.975, 0.0));
                m.boxed(tex::FLAT, Xf { t: at, ..f.then(Xf::axis(UP, s * 0.62)) }, v3(half * 0.56, r * 0.03, r * 0.032), 1.0, TYRE);
            }
        }
        for i in 0..8 {
            let (s, c) = (i as f32 / 8.0 * TAU).sin_cos();
            puck(&mut m, v3(half * 0.3, s * r * 0.3, c * r * 0.3), 0.014, 0.012, 6, CHROME);
        }
    }
    m
}
fn reel() -> Mesh {
    let mut m = Mesh::default();
    puck(&mut m, V3::default(), 0.045, REACH - 0.08, 10, WORN);
    for i in 0..5 {
        let (s, c) = (i as f32 / 5.0 * TAU).sin_cos();
        let p = v3(0.0, s * 0.42, c * 0.42);
        m.boxed(tex::WOOD, Xf { t: p, ..Xf::axis(X, -(i as f32) / 5.0 * TAU) }, v3(REACH - 0.06, 0.04, 0.009), 1.0, [206, 176, 122, 60]);
        for x in [-1.05, 0.0, 1.05] {
            rod(&mut m, &[v3(x, 0.0, 0.0), v3(x, p.y, p.z)], 0.011, 5, WORN);
        }
    }
    smooth_normals(&m, 0.72)
}

fn tractor(m: &mut Mesh, s: &Spec, fine: bool) {
    let n = if fine { 28 } else { 10 };
    let part = |m: &mut Mesh, c: V3, h: V3, r: f32, col: [u8; 4]| soft(m, tex::FLAT, Xf::at(c), h, r, col);
    let [front, back] = s.axles();
    let hub = s.wheel;
    loft(m, &[(v3(0.0, 1.1, -1.86), 0.24, 0.24, 4.0), (v3(0.0, 1.12, -1.8), 0.3, 0.3, 5.0), (v3(0.0, 1.14, -1.55), 0.32, 0.32, 5.0), (v3(0.0, 1.2, -0.28), 0.34, 0.35, 5.0)], n, PAINT);
    loft(m, &[(v3(0.0, 1.08, -1.868), 0.2, 0.2, 5.0), (v3(0.0, 1.08, -1.84), 0.21, 0.21, 5.0)], n, DARK);
    loft(m, &[(v3(0.0, 1.21, -0.3), 0.32, 0.34, 4.0), (v3(0.0, 1.2, -0.02), 0.27, 0.32, 4.0)], n, DARK);
    loft(
        m,
        &[
            (v3(0.0, 0.76, -1.62), 0.16, 0.16, 4.0),
            (v3(0.0, 0.78, -1.4), 0.2, 0.22, 4.0),
            (v3(0.0, 0.8, 0.0), 0.2, 0.22, 4.0),
            (v3(0.0, 0.8, 1.15), 0.26, 0.25, 4.0),
            (v3(0.0, 0.8, 1.3), 0.2, 0.2, 4.0),
        ],
        n,
        [52, 54, 56, 90],
    );
    part(m, v3(0.0, FRONT, front), v3(0.72, 0.05, 0.06), 0.02, [52, 54, 56, 90]);
    part(m, v3(0.0, 0.58, front), v3(0.09, 0.14, 0.09), 0.02, DARK);
    puck(m, v3(0.0, hub, back), 0.13, 0.72, 14, [52, 54, 56, 90]);
    pair(|x| guard(m, v3(x * 0.84, hub, back), hub + 0.08, 0.27, -1.15, 1.2, PAINT));
    pair(|x| part(m, v3(x * 0.59, 1.3, back - 0.02), v3(0.02, 0.3, 0.55), 0.018, PAINT));
    part(m, v3(0.0, 0.64, 0.32), v3(0.56, 0.02, 0.4), 0.01, DARK);
    // Seat, wheel and levers.
    let q = s.seat;
    part(m, q + v3(0.0, -0.11, 0.02), v3(0.23, 0.05, 0.22), 0.045, SEAT);
    let lean = Xf { t: q + v3(0.0, 0.17, 0.27), ..Xf::axis(X, -0.2) };
    soft(m, tex::FLAT, lean, v3(0.21, 0.2, 0.04), 0.038, SEAT);
    rod(m, &[q + v3(0.0, -0.16, 0.05), q + v3(0.0, -0.36, 0.05)], 0.05, 10, DARK);
    let w = Xf { t: q + v3(0.0, 0.33, -0.47), ..Xf::axis(X, 0.42) };
    let ring: Vec<_> = (0..=if fine { 28 } else { 10 }).map(|i| i as f32 / if fine { 28.0 } else { 10.0 } * TAU).map(|a| w.point(v3(a.cos() * 0.18, 0.0, a.sin() * 0.18))).collect();
    rod(m, &ring, 0.012, 7, SEAT);
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU + 0.5;
        rod(m, &[w.t, w.point(v3(a.cos() * 0.18, 0.0, a.sin() * 0.18))], 0.008, 5, WORN);
    }
    rod(m, &[w.t, v3(0.0, 1.22, -0.12)], 0.02, 8, DARK);
    for (x, z) in [(0.3, 0.3), (0.36, 0.38), (-0.3, 0.1)] {
        rod(m, &[v3(x, 0.66, z), v3(x, 1.02, z - 0.06)], 0.009, 6, WORN);
        loft(m, &[(v3(x, 1.03, z - 0.085), 0.018, 0.018, 2.0), (v3(x, 1.03, z - 0.04), 0.018, 0.018, 2.0)], 8, SEAT);
    }
    // Roof on four posts, exhaust, steps.
    pair(|x| {
        rod(m, &[v3(x * 0.56, 1.5, back + 0.32), v3(x * 0.54, 2.42, back + 0.26)], 0.03, 8, DARK);
        rod(m, &[v3(x * 0.42, 1.2, -0.12), v3(x * 0.52, 2.42, 0.0)], 0.024, 8, DARK);
        part(m, v3(x * 0.6, 0.42, 0.1), v3(0.1, 0.015, 0.14), 0.01, DARK);
        rod(m, &[v3(x * 0.6, 0.42, 0.1), v3(x * 0.54, 0.64, 0.1)], 0.015, 6, DARK);
    });
    soft(m, tex::FLAT, Xf::at(v3(0.0, 2.46, 0.6)), v3(0.66, 0.05, 0.78), 0.045, CREAM);
    rod(m, &[v3(0.25, 1.3, -1.0), v3(0.25, 1.56, -1.0)], 0.025, 8, DARK);
    rod(m, &[v3(0.25, 1.56, -1.0), v3(0.25, 1.92, -1.0)], 0.055, 12, WORN);
    rod(m, &[v3(0.25, 1.92, -1.0), v3(0.25, 2.2, -1.0), v3(0.25, 2.28, -0.94)], 0.024, 8, DARK);
    if fine {
        for i in 0..6 {
            let z = -1.45 + i as f32 * 0.085;
            pair(|x| m.boxed(tex::FLAT, Xf::at(v3(x * 0.327, 1.16, z)), v3(0.004, 0.09, 0.022), 1.0, DARK));
        }
        for i in 0..7 {
            m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.95 + i as f32 * 0.045, -1.871)), v3(0.17, 0.006, 0.004), 1.0, WORN);
        }
        puck(m, v3(0.0, 1.5, -0.62), 0.035, 0.03, 10, CHROME);
    }
    // Header: tray, back wall, side dividers, auger and knife.
    let zinc = [150, 152, 150, 170];
    pair(|x| rod(m, &[v3(x * 0.22, 0.7, -1.4), v3(x * 0.34, 0.42, -2.1), v3(x * 0.34, 0.34, -2.22)], 0.04, 8, PAINT));
    soft(m, tex::FLAT, Xf { t: v3(0.0, 0.16, -2.44), ..Xf::axis(X, 0.1) }, v3(REACH, 0.02, 0.24), 0.015, zinc);
    soft(m, tex::FLAT, Xf { t: v3(0.0, 0.42, -2.21), ..Xf::axis(X, 0.16) }, v3(REACH, 0.26, 0.018), 0.015, PAINT);
    puck(m, v3(0.0, 0.34, -2.38), 0.09, REACH - 0.03, 12, WORN);
    pair(|x| {
        loft(m, &[(v3(x * 1.23, 0.14, -3.05), 0.012, 0.02, 2.0), (v3(x * 1.23, 0.28, -2.7), 0.03, 0.18, 3.0), (v3(x * 1.23, 0.4, -2.2), 0.03, 0.3, 3.0)], if fine { 14 } else { 6 }, PAINT);
        rod(m, &[v3(x * 1.22, 0.66, -2.24), v3(x * 1.22, REEL.y, REEL.z)], 0.025, 7, PAINT);
    });
    let teeth = if fine { 23 } else { 0 };
    for i in 0..teeth {
        let x = lerp(-REACH, REACH, (i as f32 + 0.5) / teeth as f32);
        loft(m, &[(v3(x, 0.1, HEAD.z - 0.16), 0.004, 0.004, 2.0), (v3(x, 0.11, HEAD.z), 0.022, 0.012, 3.0)], 6, CHROME);
    }
}

type Shape = (Mesh, Mesh, [Mesh; 2], [Mesh; 2], [Mesh; 3]);
/// Near and far bodies, lamps, rear wheels, then the front wheel and the reel.
pub fn shape(s: &Spec) -> Shape {
    let (mut near, mut far) = (Mesh::default(), Mesh::default());
    tractor(&mut near, s, true);
    tractor(&mut far, s, false);
    let (near, mut far) = (smooth_normals(&near, 0.76), smooth_normals(&far, 0.76));
    let mut lamps = [Mesh::default(), Mesh::default()];
    let [front, back] = &mut lamps;
    pair(|x| {
        loft(front, &[(v3(x * 0.17, 1.24, -1.882), 0.05, 0.05, 2.0), (v3(x * 0.17, 1.24, -1.862), 0.055, 0.055, 2.0)], 14, rgb(1.0, 0.95, 0.85, 1.0));
        loft(back, &[(v3(x * 0.84, 1.42, 1.74), 0.06, 0.035, 4.0), (v3(x * 0.84, 1.42, 1.76), 0.055, 0.03, 4.0)], 10, rgb(1.0, 0.08, 0.05, 1.0));
    });
    let wheels = [true, false].map(|f| tyre(s.wheel, 0.21, f));
    let [front, back] = s.axles();
    let small = tyre(FRONT, 0.12, false);
    for x in [1.0f32, -1.0] {
        let turn = if x > 0.0 { 0.0 } else { PI };
        far.append(&wheels[1], Xf::yaw(turn, v3(x * s.track(), s.wheel, back)), None);
        far.append(&small, Xf::yaw(turn, v3(x * 0.72, FRONT, front)), None);
    }
    far.append(&reel(), Xf::at(REEL), None);
    (near, far, lamps, wheels, [tyre(FRONT, 0.12, true), reel(), Mesh::default()])
}
impl Model {
    pub fn stand_tractor(&self, c: &Car, xf: Xf, far: bool, add: &mut dyn FnMut(&Shared, Xf)) {
        let [near, distant] = &self.wheel;
        let [front, back] = self.spec.axles();
        for side in [1.0f32, -1.0] {
            let turn = if side > 0.0 { 0.0 } else { PI };
            let hub = xf.then(Xf::yaw(turn, v3(self.spec.track() * side, self.spec.wheel, back)));
            add(if far { distant } else { near }, hub.then(Xf::axis(X, -c.roll_angle * side)));
            let hub = xf.then(Xf::yaw(turn + c.steer, v3(0.72 * side, FRONT, front)));
            add(&self.fork, hub.then(Xf::axis(X, -c.roll_angle * side * (self.spec.wheel / FRONT))));
        }
        add(&self.crank[0], xf.then(Xf::at(REEL)).then(Xf::axis(X, c.crank)));
    }
}

/// Open wagon standing on its own wheels, its drawbar towards −z; returns it with a heap for its load.
pub fn wagon() -> (Mesh, Mesh) {
    let mut m = Mesh::default();
    let plank = [146, 104, 66, 40];
    let wheel = tyre(0.42, 0.1, true);
    for (z, x) in [(-1.1, 0.86f32), (1.1, 0.86), (-1.1, -0.86), (1.1, -0.86)] {
        m.append(&wheel, Xf::yaw(if x > 0.0 { 0.0 } else { PI }, v3(x, 0.42, z)), None);
    }
    for z in [-1.1, 1.1] {
        puck(&mut m, v3(0.0, 0.42, z), 0.045, 0.82, 8, DARK);
        soft(&mut m, tex::FLAT, Xf::at(v3(0.0, 0.56, z)), v3(0.3, 0.12, 0.07), 0.02, DARK);
    }
    for i in 0..7 {
        soft(&mut m, tex::WOOD, Xf::at(v3((i as f32 - 3.0) * 0.27, 0.74, 0.0)), v3(0.13, 0.022, 1.9), 0.006, plank);
    }
    for (k, y) in [0.86, 1.08, 1.3].into_iter().enumerate() {
        let c = [plank, [158, 114, 74, 40], [138, 98, 62, 40]].at(k);
        for x in [-0.94, 0.94] {
            soft(&mut m, tex::WOOD, Xf::at(v3(x, y, 0.0)), v3(0.015, 0.085, 1.9), 0.006, c);
        }
        for z in [-1.89, 1.89] {
            soft(&mut m, tex::WOOD, Xf::at(v3(0.0, y, z)), v3(0.94, 0.085, 0.015), 0.006, c);
        }
    }
    for x in [-0.965, 0.965] {
        for z in [-1.8, -0.6, 0.6, 1.8] {
            soft(&mut m, tex::WOOD, Xf::at(v3(x, 1.04, z)), v3(0.02, 0.36, 0.035), 0.008, [104, 74, 48, 40]);
        }
    }
    pair(|x| rod(&mut m, &[v3(x * 0.3, 0.6, -1.9), v3(0.0, 0.42, -3.2)], 0.035, 8, DARK));
    let mut heap = Mesh::default();
    let mut r = Rng::new(17);
    for i in 0..46 {
        let (x, z) = (r.range(-0.62, 0.62), -1.6 + i as f32 / 45.0 * 3.2);
        heap.append(&sheaf(), Xf { t: v3(x, r.range(-0.1, 0.3) - x.abs() * 0.25, z), ..Xf::axis(UP, PI * 0.5 + r.range(-0.5, 0.5)) }, None);
    }
    (m, heap)
}
/// Stalks tied in the middle, lying along z.
pub fn sheaf() -> Mesh {
    let mut m = Mesh::default();
    let mut r = Rng::new(5);
    let straw = [214, 178, 96, 20];
    for i in 0..22 {
        let a = i as f32 * 2.4;
        let k = (i as f32 / 22.0).sqrt() * 0.11;
        let (s, c) = a.sin_cos();
        let w = r.range(1.4, 2.1);
        m.tube(tex::FLAT, &[(v3(c * k * w, s * k * w, -0.45), 0.018), (v3(c * k, s * k, 0.0), 0.014), (v3(c * k * w, s * k * w, r.range(0.3, 0.42)), 0.013)], 4, straw, false);
    }
    for i in 0..12 {
        let (s, c) = (i as f32 * 2.4).sin_cos();
        let k = 0.06 + (i % 3) as f32 * 0.05;
        m.tube(tex::FLAT, &[(v3(c * k, s * k, -0.42), 0.02), (v3(c * k * 1.2, s * k * 1.2, -0.5), 0.028), (v3(c * k * 1.3, s * k * 1.3, -0.62), 0.004)], 5, [226, 190, 104, 20], false);
    }
    m.tube(tex::FLAT, &[(v3(0.0, 0.0, -0.02), 0.125), (v3(0.0, 0.0, 0.02), 0.125)], 12, [150, 112, 58, 20], true);
    m
}
/// Curved blade on a short handle, held like a pistol grip.
pub fn sickle() -> Mesh {
    let mut m = Mesh::default();
    m.tube(tex::WOOD, &[(v3(0.0, -0.055, 0.0), 0.014), (v3(0.0, 0.0, 0.0), 0.017), (v3(0.0, 0.07, 0.0), 0.013)], 8, [150, 104, 62, 60], true);
    let arc = |i: i32, r: f32| {
        let a = i as f32 / 14.0 * 2.7;
        v3(0.0, 0.08 + a.sin() * r * 0.9 + 0.02 * a, -(1.0 - a.cos()) * r)
    };
    for i in 0..14 {
        let wide = |i: i32| 0.022 * (1.0 - (i as f32 / 14.0).powi(3));
        let q = [arc(i, 0.13), arc(i + 1, 0.13), arc(i + 1, 0.13 + wide(i + 1)), arc(i, 0.13 + wide(i))];
        m.quad(tex::FLAT, q, [[0.0; 2]; 4], CHROME);
        m.quad(tex::FLAT, [q[3], q[2], q[1], q[0]], [[0.0; 2]; 4], WORN);
    }
    m
}
