//! Livestock: cows, sheep and hens in the yards of the farms, and the dog that watches them.
use crate::audio::{self, Snd};
use crate::cars::smooth_normals;
use crate::farm::Farm;
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, Shared, shade};
use crate::render::{Object, Scene};
use crate::tex;
use crate::ui::tr;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The pasture and the hens' ground: along the rows from the edge of the field, then towards the road.
pub const PASTURE: [f32; 4] = [-41.0, 12.0, -22.0, 29.0];
const RUN: [f32; 4] = [-39.5, -28.0, -25.5, -13.5];
pub const COOP: V2 = V2 { x: -38.0, y: -21.0 };
pub const TROUGH: V2 = V2 { x: -31.0, y: 13.4 };
/// Gap in the pasture's fence.
pub const GATE: [f32; 2] = [18.4, 20.8];
const KENNEL: V2 = V2 { x: -20.0, y: 4.0 };
const EGGS: i64 = 12;
const MILK: i64 = 26;
/// Seconds a milking takes.
const MILKING: f32 = 6.6;
const SEEN: f32 = 130.0;
const X: V3 = V3 { x: 1.0, y: 0.0, z: 0.0 };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Kind {
    Cow,
    Ox,
    Calf,
    Sheep,
    Hen,
    Cock,
    Dog,
    Stag,
    Hind,
    Fox,
}
const KINDS: [Kind; 10] = [Kind::Cow, Kind::Ox, Kind::Calf, Kind::Sheep, Kind::Hen, Kind::Cock, Kind::Dog, Kind::Stag, Kind::Hind, Kind::Fox];
impl Kind {
    fn cattle(self) -> bool {
        matches!(self, Self::Cow | Self::Ox | Self::Calf)
    }
    pub fn wild(self) -> bool {
        matches!(self, Self::Stag | Self::Hind | Self::Fox)
    }
    fn bird(self) -> bool {
        matches!(self, Self::Hen | Self::Cock)
    }
    /// Walking and running speed, and the length of one full stride.
    pub fn gait(self) -> (f32, f32, f32) {
        match self {
            Self::Cow | Self::Ox | Self::Calf => (0.75, 2.4, 1.3),
            Self::Sheep => (0.6, 3.6, 0.75),
            Self::Hen | Self::Cock => (0.45, 2.8, 0.2),
            Self::Dog => (1.25, 4.6, 0.85),
            Self::Stag | Self::Hind => (0.9, 9.5, 1.5),
            Self::Fox => (1.0, 7.0, 0.7),
        }
    }
    /// Where the neck hangs while bent by `a`; short necks sink from the shoulders.
    fn stoop(self, neck: V3, a: f32) -> V3 {
        let low = match self {
            Self::Sheep => 0.18,
            Self::Hen | Self::Cock => 0.09,
            Self::Stag | Self::Hind => 0.1,
            _ => 0.0,
        };
        neck - v3(0.0, low, low * 0.1) * (a / self.bow()).clamp(0.0, 1.0)
    }
    /// How far the head comes down to eat.
    pub fn bow(self) -> f32 {
        match self {
            Self::Cow | Self::Ox | Self::Calf => -1.12,
            Self::Sheep => -1.3,
            Self::Hen | Self::Cock => -1.55,
            Self::Stag | Self::Hind => -1.55,
            Self::Dog | Self::Fox => -0.5,
        }
    }
}

/// The parts of an animal, each hanging from its own joint.
struct Model {
    body: Shared,
    head: Shared,
    legs: [Shared; 2],
    tail: Shared,
    /// Standing whole, for seeing from afar.
    whole: Shared,
    neck: V3,
    rump: V3,
    /// Side, height and place of the front and the hind legs.
    hips: [V3; 2],
    two: bool,
}
struct Parts {
    body: Mesh,
    head: Mesh,
    legs: [Mesh; 2],
    tail: Mesh,
    neck: V3,
    rump: V3,
    hips: [V3; 2],
    two: bool,
}
impl Parts {
    fn joints(&self) -> Vec<(usize, V3)> {
        let [f, h] = self.hips;
        let feet = [(0, f), (0, v3(-f.x, f.y, f.z)), (1, h), (1, v3(-h.x, h.y, h.z))];
        feet.into_iter().take(if self.two { 2 } else { 4 }).collect()
    }
    fn whole(&self) -> Mesh {
        let mut m = Mesh::default();
        m.append(&self.body, Xf::ID, None);
        m.append(&self.head, Xf::at(self.neck), None);
        m.append(&self.tail, Xf::at(self.rump), None);
        for (k, p) in self.joints() {
            if let Some(l) = self.legs.get(k) {
                m.append(l, Xf::at(p), None);
            }
        }
        m
    }
}

/// A body drawn through ellipses along its middle plane: height, place, half width and half depth of each.
fn loft(m: &mut Mesh, x: f32, path: &[[f32; 4]], sides: u32, col: impl Fn(V3) -> [u8; 4]) {
    const STEPS: usize = 7;
    let at = |i: isize| path.get(i.clamp(0, path.len() as isize - 1) as usize).copied().unwrap_or_default();
    let point = |i: usize| {
        let (k, t) = ((i / STEPS) as isize, (i % STEPS) as f32 / STEPS as f32);
        let [a, b, c, d] = [at(k - 1), at(k), at(k + 1), at(k + 2)];
        let v: [f32; 4] = std::array::from_fn(|n| {
            let [a, b, c, d] = [a, b, c, d].map(|p| p.at(n));
            0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
        });
        v
    };
    let n = (path.len().saturating_sub(1)) * STEPS;
    let mut prev = None;
    for i in 0..=n {
        let [y, z, rx, ry] = point(i);
        let ([ya, za, ..], [yb, zb, ..]) = (point(i.saturating_sub(1)), point((i + 1).min(n)));
        let d = v3(0.0, yb - ya, zb - za).norm();
        let up = v3(0.0, -d.z, d.y);
        let base = m.verts.len() as u32;
        for s in 0..=sides {
            let (sn, cs) = (s as f32 / sides as f32 * TAU).sin_cos();
            let off = X * (cs * rx.max(0.001)) - up * (sn * ry.max(0.001));
            let p = v3(x, y, z) + off;
            m.vert(p, off.norm(), [s as f32 / sides as f32, i as f32 * 0.2], col(p), 1.0);
        }
        if let Some(q) = prev {
            let q: u32 = q;
            for s in 0..sides {
                m.tri(tex::FABRIC, [q + s, q + s + 1, base + s + 1]);
                m.tri(tex::FABRIC, [q + s, base + s + 1, base + s]);
            }
        }
        prev = Some(base);
    }
}
/// A small egg-shaped lump.
fn lump(m: &mut Mesh, c: V3, r: V3, col: [u8; 4]) {
    let path: Vec<[f32; 4]> = (0..=6).map(|k| (k as f32 / 6.0 * PI).sin_cos()).map(|(s, co)| [c.y, c.z + co * r.z, s * r.x, s * r.y]).collect();
    loft(m, c.x, &path, 10, |_| col);
}
fn eyes(m: &mut Mesh, at: V3, r: f32) {
    for s in [-1.0, 1.0] {
        lump(m, v3(at.x * s, at.y, at.z), v3(r * 0.6, r, r), [18, 13, 11, 235]);
    }
}
/// A leaf-shaped ear or feather from `a` to `b`, `w` across at its widest.
fn leaf(m: &mut Mesh, a: V3, b: V3, across: V3, w: f32, col: [u8; 4]) {
    let n = 5;
    let at = |k: i32, s: f32| {
        let t = k as f32 / n as f32;
        a.lerp(b, t) + across * (s * w * 0.5 * (t * PI * 0.86 + 0.35).sin()) + (b - a).cross(across).norm() * (w * 0.14 * (1.0 - s * s))
    };
    for k in 0..n {
        for (s, e) in [(-1.0, 0.0), (0.0, 1.0)] {
            let q = [at(k, s), at(k, e), at(k + 1, e), at(k + 1, s)];
            m.quad(tex::FABRIC, q, [[0.0; 2]; 4], col);
            m.quad(tex::FABRIC, [q[3], q[2], q[1], q[0]], [[0.0; 2]; 4], col);
        }
    }
}

fn cow(patch: [u8; 4], base: [u8; 4], seed: u32, calf: bool) -> Parts {
    let coat = move |p: V3| if noise(p.z * 2.6 + p.x * 1.7 + 9.0, p.y * 2.8 + if p.x > 0.0 { 3.7 } else { 0.0 }, seed, 0) > 0.5 { patch } else { base };
    let pink = [206, 148, 132, 60];
    let mut body = Mesh::default();
    loft(
        &mut body,
        0.0,
        &[
            [1.18, 0.86, 0.03, 0.03],
            [1.14, 0.8, 0.17, 0.2],
            [1.08, 0.62, 0.27, 0.31],
            [1.03, 0.3, 0.34, 0.37],
            [1.0, -0.05, 0.37, 0.4],
            [1.03, -0.4, 0.31, 0.37],
            [1.08, -0.64, 0.22, 0.31],
            [1.12, -0.8, 0.13, 0.2],
            [1.13, -0.86, 0.04, 0.06],
        ],
        44,
        coat,
    );
    // Hip bones and spine show under the hide.
    for s in [-1.0, 1.0] {
        lump(&mut body, v3(s * 0.15, 1.3, 0.5), v3(0.075, 0.06, 0.13), coat(v3(s * 0.2, 1.3, 0.5)));
        lump(&mut body, v3(s * 0.115, 1.04, -0.5), v3(0.1, 0.32, 0.24), coat(v3(s * 0.2, 1.1, -0.5)));
        lump(&mut body, v3(s * 0.155, 1.0, 0.56), v3(0.115, 0.3, 0.24), coat(v3(s * 0.2, 1.0, 0.56)));
    }
    if !calf {
        lump(&mut body, v3(0.0, 0.68, 0.4), v3(0.15, 0.13, 0.19), pink);
        for (x, z) in [(-0.06, 0.32), (0.06, 0.32), (-0.06, 0.46), (0.06, 0.46)] {
            body.tube(tex::FABRIC, &[(v3(x, 0.59, z), 0.017), (v3(x, 0.52, z), 0.012), (v3(x, 0.505, z), 0.004)], 7, pink, true);
        }
    }
    let mut head = Mesh::default();
    let face = move |p: V3| {
        if p.z < -0.93 {
            pink
        } else if p.z < -0.55 && p.x.abs() < 0.04 {
            base
        } else {
            coat(p + v3(0.0, 1.0, -0.7))
        }
    };
    loft(
        &mut head,
        0.0,
        &[
            [-0.08, 0.18, 0.12, 0.2],
            [0.03, -0.1, 0.13, 0.23],
            [0.15, -0.34, 0.1, 0.17],
            [0.24, -0.5, 0.1, 0.13],
            [0.24, -0.62, 0.115, 0.13],
            [0.14, -0.78, 0.085, 0.105],
            [0.05, -0.92, 0.07, 0.08],
            [0.0, -1.0, 0.072, 0.068],
            [-0.035, -1.045, 0.05, 0.045],
            [-0.045, -1.06, 0.01, 0.01],
        ],
        30,
        face,
    );
    // Dewlap under the throat.
    loft(&mut head, 0.0, &[[-0.3, 0.02, 0.01, 0.02], [-0.24, -0.1, 0.035, 0.1], [-0.05, -0.3, 0.03, 0.08], [0.06, -0.44, 0.01, 0.03]], 10, coat);
    eyes(&mut head, v3(0.098, 0.25, -0.66), 0.024);
    for s in [-1.0, 1.0] {
        leaf(&mut head, v3(s * 0.09, 0.3, -0.53), v3(s * 0.27, 0.27, -0.48), v3(0.0, 0.86, -0.5), 0.12, patch);
        if !calf {
            head.tube(
                tex::FLAT,
                &[(v3(s * 0.06, 0.34, -0.53), 0.024), (v3(s * 0.13, 0.4, -0.55), 0.019), (v3(s * 0.16, 0.47, -0.6), 0.011), (v3(s * 0.155, 0.51, -0.64), 0.003)],
                9,
                [214, 202, 176, 110],
                true,
            );
        }
        lump(&mut head, v3(s * 0.036, 0.005, -1.035), v3(0.014, 0.011, 0.012), [70, 40, 38, 80]);
    }
    let hoof = [48, 42, 38, 90];
    let sock = move |p: V3| {
        if p.y < -0.87 {
            hoof
        } else if p.y < -0.38 {
            base
        } else {
            coat(p + v3(0.2, 1.0, -0.5))
        }
    };
    let mut front = Mesh::default();
    loft(
        &mut front,
        0.0,
        &[
            [0.06, 0.0, 0.08, 0.13],
            [-0.16, 0.0, 0.082, 0.1],
            [-0.38, -0.01, 0.058, 0.068],
            [-0.48, -0.015, 0.055, 0.062],
            [-0.6, 0.0, 0.037, 0.043],
            [-0.8, 0.0, 0.037, 0.041],
            [-0.87, -0.012, 0.047, 0.052],
            [-0.93, -0.03, 0.054, 0.066],
            [-0.96, -0.033, 0.054, 0.068],
        ],
        12,
        sock,
    );
    let mut hind = Mesh::default();
    loft(
        &mut hind,
        0.0,
        &[
            [0.08, 0.0, 0.1, 0.2],
            [-0.16, -0.01, 0.1, 0.17],
            [-0.34, 0.03, 0.068, 0.1],
            [-0.47, 0.085, 0.048, 0.062],
            [-0.6, 0.075, 0.039, 0.047],
            [-0.8, 0.04, 0.038, 0.042],
            [-0.87, 0.025, 0.047, 0.052],
            [-0.93, 0.0, 0.054, 0.066],
            [-0.96, -0.004, 0.054, 0.068],
        ],
        12,
        sock,
    );
    let mut tail = Mesh::default();
    tail.tube(
        tex::FABRIC,
        &[
            (v3(0.0, 0.0, -0.03), 0.03),
            (v3(0.0, -0.05, 0.04), 0.024),
            (v3(0.0, -0.3, 0.06), 0.016),
            (v3(0.0, -0.58, 0.05), 0.013),
            (v3(0.0, -0.66, 0.05), 0.03),
            (v3(0.0, -0.78, 0.05), 0.034),
            (v3(0.0, -0.9, 0.05), 0.004),
        ],
        9,
        patch,
        true,
    );
    Parts { body, head, legs: [front, hind], tail, neck: v3(0.0, 1.1, -0.72), rump: v3(0.0, 1.22, 0.82), hips: [v3(0.17, 0.96, -0.52), v3(0.18, 0.96, 0.56)], two: false }
}
fn sheep() -> Parts {
    let (wool, skin) = ([176, 166, 144, 8], [62, 52, 46, 30]);
    let mut body = Mesh::default();
    loft(
        &mut body,
        0.0,
        &[[0.72, 0.5, 0.04, 0.04], [0.7, 0.45, 0.17, 0.19], [0.68, 0.24, 0.25, 0.26], [0.66, -0.02, 0.265, 0.27], [0.69, -0.26, 0.23, 0.25], [0.74, -0.42, 0.15, 0.19], [0.76, -0.49, 0.04, 0.05]],
        26,
        |_| wool,
    );
    // Locks of wool.
    for v in &mut body.verts {
        let p = v3(v.pos.at(0), v.pos.at(1), v.pos.at(2));
        let k = noise(p.z * 15.0 + p.x * 4.0, p.y * 15.0 + p.x * 9.0, 91, 0);
        let q = p + (p - v3(0.0, 0.68, p.z)).norm() * (k * 0.045 - 0.015);
        v.pos = q.arr();
        v.col = [0, 1, 2, 3].map(|i| if i == 3 { 8 } else { (f32::from(wool.at(i)) * (0.76 + 0.3 * k)).min(255.0) as u8 });
    }
    let mut head = Mesh::default();
    loft(&mut head, 0.0, &[[-0.06, 0.1, 0.13, 0.17], [0.05, -0.06, 0.11, 0.14], [0.14, -0.16, 0.09, 0.1]], 16, |p| {
        if noise(p.y * 24.0, p.z * 24.0 + p.x * 20.0, 5, 0) > 0.4 { wool } else { [152, 142, 122, 8] }
    });
    loft(
        &mut head,
        0.0,
        &[[0.18, -0.12, 0.05, 0.05], [0.2, -0.18, 0.066, 0.075], [0.15, -0.28, 0.054, 0.062], [0.09, -0.37, 0.04, 0.045], [0.06, -0.41, 0.026, 0.026], [0.055, -0.42, 0.005, 0.005]],
        14,
        |_| skin,
    );
    lump(&mut head, v3(0.0, 0.25, -0.16), v3(0.062, 0.04, 0.07), wool);
    eyes(&mut head, v3(0.056, 0.2, -0.23), 0.014);
    for s in [-1.0, 1.0] {
        leaf(&mut head, v3(s * 0.05, 0.22, -0.16), v3(s * 0.16, 0.18, -0.14), v3(0.0, 0.8, -0.6), 0.062, skin);
    }
    let leg = |z: f32| {
        let mut m = Mesh::default();
        loft(
            &mut m,
            0.0,
            &[[0.06, 0.0, 0.07, 0.1], [-0.12, z * 0.2, 0.055, 0.075], [-0.22, z, 0.028, 0.034], [-0.36, z * 0.7, 0.02, 0.023], [-0.46, 0.0, 0.024, 0.027], [-0.51, -0.012, 0.028, 0.035]],
            10,
            |p| if p.y > -0.17 { wool } else { skin },
        );
        m
    };
    let mut tail = Mesh::default();
    lump(&mut tail, v3(0.0, -0.06, 0.02), v3(0.045, 0.1, 0.035), wool);
    Parts { body, head, legs: [leg(0.0), leg(0.035)], tail, neck: v3(0.0, 0.76, -0.4), rump: v3(0.0, 0.78, 0.48), hips: [v3(0.12, 0.52, -0.28), v3(0.12, 0.52, 0.3)], two: false }
}
fn hen(cock: bool) -> Parts {
    let (coat, neck, end): ([u8; 4], [u8; 4], [u8; 4]) = if cock { ([112, 44, 24, 60], [206, 128, 40, 90], [20, 54, 48, 150]) } else { ([150, 88, 48, 30], [170, 104, 58, 30], [74, 44, 30, 40]) };
    let (red, horn) = ([196, 34, 30, 60], [214, 164, 70, 60]);
    let tall = if cock { 1.16 } else { 1.0 };
    let mut body = Mesh::default();
    loft(
        &mut body,
        0.0,
        &[[0.33, 0.17, 0.008, 0.01], [0.3, 0.12, 0.045, 0.05], [0.255, 0.04, 0.082, 0.088], [0.24, -0.05, 0.085, 0.092], [0.265, -0.11, 0.06, 0.07], [0.29, -0.145, 0.02, 0.025]],
        16,
        |p| {
            if noise(p.z * 46.0, p.y * 40.0, 17, 0) > 0.62 { end } else { coat }
        },
    );
    for s in [-1.0, 1.0] {
        loft(&mut body, s * 0.074, &[[0.29, -0.09, 0.006, 0.01], [0.275, -0.05, 0.02, 0.05], [0.265, 0.02, 0.02, 0.055], [0.28, 0.1, 0.012, 0.03], [0.295, 0.15, 0.003, 0.005]], 10, |p| {
            if p.z > 0.05 { end } else { coat }
        });
    }
    let mut head = Mesh::default();
    loft(
        &mut head,
        0.0,
        &[[-0.03, 0.03, 0.055, 0.07], [0.04, 0.0, 0.042, 0.05], [0.1, -0.022, 0.026, 0.03], [0.135, -0.035, 0.026, 0.029], [0.15, -0.058, 0.021, 0.021], [0.148, -0.076, 0.006, 0.007]],
        12,
        |_| neck,
    );
    loft(&mut head, 0.0, &[[0.146, -0.068, 0.011, 0.011], [0.142, -0.085, 0.007, 0.007], [0.136, -0.1, 0.001, 0.001]], 8, |_| horn);
    let comb = if cock { 1.7 } else { 1.0 };
    for k in 0..4 {
        lump(&mut head, v3(0.0, 0.162 + 0.006 * comb, -0.062 + k as f32 * 0.014), v3(0.004, (0.013 + 0.004 * (k as f32 * 1.4).sin()) * comb, 0.009), red);
    }
    for s in [-1.0, 1.0] {
        lump(&mut head, v3(s * 0.009, 0.118, -0.068), v3(0.006, 0.015 * comb, 0.007), red);
        lump(&mut head, v3(s * 0.019, 0.143, -0.05), v3(0.008, 0.011, 0.012), red);
    }
    eyes(&mut head, v3(0.021, 0.153, -0.056), 0.005);
    let mut leg = Mesh::default();
    loft(&mut leg, 0.0, &[[0.02, 0.0, 0.03, 0.045], [-0.05, 0.008, 0.02, 0.026], [-0.075, 0.012, 0.007, 0.008]], 8, |_| coat);
    leg.tube(tex::FLAT, &[(v3(0.0, -0.07, 0.012), 0.006), (v3(0.0, -0.165, 0.0), 0.0055)], 6, horn, true);
    for (x, z) in [(-0.022, -0.036), (0.0, -0.046), (0.022, -0.036), (0.0, 0.026)] {
        leg.tube(tex::FLAT, &[(v3(0.0, -0.163, 0.0), 0.0055), (v3(x, -0.17, z), 0.003)], 5, horn, true);
    }
    let mut tail = Mesh::default();
    let n = if cock { 7 } else { 5 };
    for k in 0..n {
        let t = k as f32 / (n - 1) as f32;
        let a = lerp(0.25, 1.45, t);
        let long = if cock { 0.2 + 0.05 * (t * PI).sin() } else { 0.11 };
        let tip = v3(0.018 * (k as f32 * 2.1).sin(), a.sin() * long, a.cos() * long + if cock { 0.05 * t } else { 0.0 });
        leaf(&mut tail, v3(0.0, 0.0, -0.02), tip, X, 0.04, end);
        leaf(&mut tail, v3(0.0, 0.0, -0.02), tip, v3(0.4, -a.cos(), a.sin()).norm(), 0.045, end);
    }
    let up = |p: V3| v3(p.x, p.y * tall, p.z);
    for m in [&mut body, &mut head, &mut leg, &mut tail] {
        for v in &mut m.verts {
            let p = up(v3(v.pos.at(0), v.pos.at(1), v.pos.at(2)));
            v.pos = p.arr();
        }
    }
    let other = Mesh { verts: leg.verts.clone(), tris: leg.tris.clone() };
    Parts { body, head, legs: [leg, other], tail, neck: up(v3(0.0, 0.29, -0.09)), rump: up(v3(0.0, 0.32, 0.12)), hips: [up(v3(0.04, 0.172, 0.0)); 2], two: true }
}
/// A big fawn shepherd's dog with a black mask and a curled tail.
fn dog() -> Parts {
    let (fawn, mask, pale) = ([196, 158, 108, 14], [42, 34, 30, 30], [224, 204, 170, 12]);
    let coat = move |p: V3| if p.y < 0.44 { pale } else { fawn };
    let mut body = Mesh::default();
    loft(
        &mut body,
        0.0,
        &[[0.6, 0.47, 0.03, 0.04], [0.58, 0.42, 0.1, 0.13], [0.57, 0.24, 0.115, 0.14], [0.54, 0.0, 0.13, 0.17], [0.54, -0.2, 0.145, 0.2], [0.58, -0.36, 0.11, 0.16], [0.6, -0.44, 0.03, 0.05]],
        18,
        coat,
    );
    let mut head = Mesh::default();
    let face = move |p: V3| if p.z < -0.31 { mask } else { fawn };
    loft(
        &mut head,
        0.0,
        &[
            [-0.05, 0.1, 0.12, 0.17],
            [0.06, -0.03, 0.105, 0.13],
            [0.17, -0.12, 0.088, 0.1],
            [0.22, -0.2, 0.094, 0.092],
            [0.2, -0.28, 0.08, 0.08],
            [0.17, -0.34, 0.048, 0.055],
            [0.155, -0.42, 0.043, 0.048],
            [0.15, -0.45, 0.02, 0.022],
        ],
        16,
        face,
    );
    lump(&mut head, v3(0.0, 0.178, -0.45), v3(0.02, 0.016, 0.014), [14, 13, 14, 190]);
    eyes(&mut head, v3(0.05, 0.235, -0.3), 0.012);
    for s in [-1.0, 1.0] {
        leaf(&mut head, v3(s * 0.07, 0.29, -0.19), v3(s * 0.112, 0.16, -0.215), v3(0.0, 0.25, 1.0).norm(), 0.085, mask);
    }
    // A broad collar.
    let ring: Vec<(V3, f32)> = (0..=20).map(|k| (k as f32 / 20.0 * TAU).sin_cos()).map(|(s, c)| (v3(s * 0.108, 0.075 + c * 0.098, -0.05 + c * 0.075), 0.013)).collect();
    head.tube(tex::FLAT, &ring, 6, [120, 32, 28, 70], false);
    let paw = move |p: V3| if p.y < -0.34 { pale } else { fawn };
    let mut front = Mesh::default();
    loft(
        &mut front,
        0.0,
        &[[0.06, 0.0, 0.055, 0.09], [-0.1, 0.0, 0.05, 0.065], [-0.24, 0.005, 0.035, 0.04], [-0.42, 0.0, 0.028, 0.031], [-0.475, -0.015, 0.037, 0.048], [-0.5, -0.02, 0.037, 0.052]],
        10,
        paw,
    );
    let mut hind = Mesh::default();
    loft(
        &mut hind,
        0.0,
        &[
            [0.06, 0.0, 0.06, 0.12],
            [-0.1, -0.01, 0.056, 0.095],
            [-0.22, 0.03, 0.035, 0.05],
            [-0.31, 0.075, 0.026, 0.032],
            [-0.42, 0.045, 0.026, 0.028],
            [-0.475, 0.015, 0.036, 0.047],
            [-0.5, 0.01, 0.036, 0.05],
        ],
        10,
        paw,
    );
    let mut tail = Mesh::default();
    tail.tube(
        tex::FABRIC,
        &[(v3(0.0, -0.02, -0.03), 0.04), (v3(0.0, 0.08, 0.07), 0.04), (v3(0.0, 0.2, 0.09), 0.043), (v3(0.0, 0.28, 0.02), 0.04), (v3(0.0, 0.26, -0.06), 0.03), (v3(0.0, 0.2, -0.08), 0.012)],
        10,
        fawn,
        true,
    );
    Parts { body, head, legs: [front, hind], tail, neck: v3(0.0, 0.64, -0.36), rump: v3(0.0, 0.64, 0.44), hips: [v3(0.09, 0.5, -0.27), v3(0.085, 0.5, 0.34)], two: false }
}
fn deer(stag: bool) -> Parts {
    let (coat, pale, dark) = ([142, 92, 56, 16], [206, 184, 150, 12], [58, 42, 32, 30]);
    let hide = move |p: V3| if p.y < 0.76 || p.z > 0.55 && p.x.abs() < 0.12 { pale } else { shade(coat, 0.88 + 0.22 * noise(p.z * 6.0, p.y * 7.0 + p.x * 3.0, 17, 0)) };
    let mut body = Mesh::default();
    loft(
        &mut body,
        0.0,
        &[[0.99, 0.63, 0.03, 0.04], [0.97, 0.57, 0.12, 0.15], [0.94, 0.38, 0.17, 0.2], [0.91, 0.08, 0.18, 0.2], [0.9, -0.2, 0.185, 0.225], [0.95, -0.42, 0.15, 0.21], [1.0, -0.54, 0.05, 0.09]],
        26,
        hide,
    );
    for s in [-1.0, 1.0] {
        lump(&mut body, v3(s * 0.085, 0.92, -0.33), v3(0.075, 0.2, 0.14), coat);
        lump(&mut body, v3(s * 0.095, 0.9, 0.42), v3(0.085, 0.21, 0.17), coat);
    }
    let mut head = Mesh::default();
    let thick = if stag { 1.25 } else { 1.0 };
    let face = move |p: V3| {
        if p.z < -0.75 {
            dark
        } else if p.y < 0.36 && p.z < -0.6 {
            pale
        } else {
            coat
        }
    };
    loft(
        &mut head,
        0.0,
        &[
            [-0.12, 0.1, 0.1 * thick, 0.17 * thick],
            [0.06, -0.1, 0.082 * thick, 0.125 * thick],
            [0.22, -0.28, 0.064 * thick, 0.088 * thick],
            [0.36, -0.42, 0.058, 0.074],
            [0.43, -0.52, 0.066, 0.074],
            [0.41, -0.62, 0.052, 0.057],
            [0.375, -0.71, 0.037, 0.041],
            [0.36, -0.77, 0.03, 0.031],
            [0.357, -0.79, 0.006, 0.006],
        ],
        20,
        face,
    );
    eyes(&mut head, v3(0.054, 0.44, -0.59), 0.016);
    for s in [-1.0, 1.0] {
        leaf(&mut head, v3(s * 0.05, 0.48, -0.48), v3(s * 0.2, 0.57, -0.43), v3(0.0, 0.6, -0.8), 0.085, coat);
        if !stag {
            continue;
        }
        // Beam and tines of one antler.
        let horn = [150, 122, 88, 60];
        let beam = [v3(0.035, 0.49, -0.5), v3(0.1, 0.62, -0.42), v3(0.21, 0.76, -0.36), v3(0.26, 0.9, -0.38), v3(0.25, 1.03, -0.46)].map(|p| v3(p.x * s, p.y, p.z));
        head.tube(tex::BARK, &[(beam[0], 0.02), (beam[1], 0.017), (beam[2], 0.015), (beam[3], 0.012), (beam[4], 0.003)], 8, horn, true);
        for (k, tip) in [(0usize, v3(0.08, 0.58, -0.7)), (1, v3(0.13, 0.7, -0.6)), (2, v3(0.25, 0.86, -0.54)), (3, v3(0.32, 1.02, -0.33))] {
            let from = beam.at(k);
            let tip = v3(tip.x * s, tip.y, tip.z);
            head.tube(tex::BARK, &[(from, 0.012), (from.lerp(tip, 0.6) - UP * 0.015, 0.009), (tip, 0.002)], 6, horn, true);
        }
    }
    let shin = move |p: V3| if p.y < -0.82 { dark } else { coat };
    let leg = |path: &[[f32; 4]]| {
        let mut m = Mesh::default();
        loft(&mut m, 0.0, path, 10, shin);
        m
    };
    let front = leg(&[
        [0.1, 0.0, 0.07, 0.13],
        [-0.1, 0.0, 0.056, 0.085],
        [-0.3, 0.0, 0.032, 0.044],
        [-0.42, -0.005, 0.028, 0.034],
        [-0.6, 0.0, 0.018, 0.022],
        [-0.78, 0.0, 0.019, 0.022],
        [-0.83, -0.012, 0.025, 0.031],
        [-0.86, -0.02, 0.025, 0.034],
    ]);
    let hind = leg(&[
        [0.1, 0.0, 0.075, 0.17],
        [-0.12, -0.01, 0.066, 0.125],
        [-0.3, 0.05, 0.036, 0.055],
        [-0.42, 0.1, 0.025, 0.034],
        [-0.6, 0.075, 0.019, 0.023],
        [-0.78, 0.035, 0.019, 0.022],
        [-0.83, 0.02, 0.025, 0.031],
        [-0.86, 0.01, 0.025, 0.034],
    ]);
    let mut tail = Mesh::default();
    lump(&mut tail, v3(0.0, -0.07, 0.01), v3(0.035, 0.09, 0.025), pale);
    Parts { body, head, legs: [front, hind], tail, neck: v3(0.0, 1.02, -0.46), rump: v3(0.0, 1.0, 0.62), hips: [v3(0.1, 0.86, -0.34), v3(0.1, 0.86, 0.42)], two: false }
}
fn fox() -> Parts {
    let (red, white, sock) = ([186, 92, 38, 14], [222, 210, 194, 12], [38, 30, 28, 24]);
    let mut body = Mesh::default();
    loft(
        &mut body,
        0.0,
        &[
            [0.41, 0.33, 0.02, 0.025],
            [0.4, 0.29, 0.065, 0.08],
            [0.39, 0.14, 0.072, 0.085],
            [0.38, -0.04, 0.078, 0.095],
            [0.39, -0.2, 0.072, 0.1],
            [0.41, -0.29, 0.05, 0.075],
            [0.42, -0.33, 0.015, 0.02],
        ],
        18,
        move |p| if p.y < 0.32 { white } else { red },
    );
    let mut head = Mesh::default();
    loft(
        &mut head,
        0.0,
        &[
            [-0.05, 0.08, 0.07, 0.095],
            [0.04, -0.03, 0.06, 0.078],
            [0.1, -0.09, 0.06, 0.062],
            [0.11, -0.15, 0.062, 0.054],
            [0.092, -0.2, 0.038, 0.037],
            [0.078, -0.26, 0.02, 0.022],
            [0.073, -0.295, 0.012, 0.013],
            [0.072, -0.305, 0.003, 0.003],
        ],
        16,
        move |p| if p.y < 0.075 && p.z < -0.08 { white } else { red },
    );
    lump(&mut head, v3(0.0, 0.083, -0.298), v3(0.012, 0.01, 0.01), [16, 14, 14, 190]);
    eyes(&mut head, v3(0.036, 0.122, -0.19), 0.009);
    for s in [-1.0, 1.0] {
        leaf(&mut head, v3(s * 0.036, 0.145, -0.115), v3(s * 0.058, 0.245, -0.105), v3(1.0, 0.0, 0.25).norm(), 0.062, sock);
    }
    let leg = |hock: f32| {
        let mut m = Mesh::default();
        loft(
            &mut m,
            0.0,
            &[
                [0.05, 0.0, 0.04, 0.07 + hock * 0.4],
                [-0.08, 0.0, 0.034, 0.045 + hock * 0.4],
                [-0.18, hock, 0.02, 0.026],
                [-0.29, hock * 0.5, 0.016, 0.018],
                [-0.335, -0.008, 0.021, 0.028],
                [-0.35, -0.012, 0.021, 0.03],
            ],
            9,
            move |p| if p.y < -0.1 { sock } else { red },
        );
        m
    };
    let mut tail = Mesh::default();
    loft(
        &mut tail,
        0.0,
        &[[0.0, -0.03, 0.022, 0.022], [-0.05, 0.08, 0.045, 0.045], [-0.1, 0.2, 0.062, 0.06], [-0.12, 0.32, 0.052, 0.05], [-0.115, 0.42, 0.024, 0.024], [-0.11, 0.46, 0.003, 0.003]],
        12,
        move |p| if p.z > 0.34 { white } else { red },
    );
    Parts { body, head, legs: [leg(0.0), leg(0.045)], tail, neck: v3(0.0, 0.45, -0.27), rump: v3(0.0, 0.42, 0.31), hips: [v3(0.05, 0.35, -0.2), v3(0.052, 0.35, 0.22)], two: false }
}
fn parts(k: Kind) -> Parts {
    match k {
        Kind::Cow => cow([32, 28, 28, 36], [198, 190, 176, 30], 5, false),
        Kind::Ox => cow([128, 72, 40, 34], [198, 184, 162, 30], 23, false),
        Kind::Calf => cow([128, 72, 40, 34], [198, 184, 162, 30], 41, true),
        Kind::Sheep => sheep(),
        Kind::Hen => hen(false),
        Kind::Cock => hen(true),
        Kind::Dog => dog(),
        Kind::Stag => deer(true),
        Kind::Hind => deer(false),
        Kind::Fox => fox(),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Standing about; true with the head down to feed.
    Stand(f32, bool),
    Walk,
    Flee,
}
pub struct Beast {
    pub kind: Kind,
    /// Place in the farm's own directions.
    pub pos: V2,
    pub goal: V2,
    /// Facing in the same directions.
    pub yaw: f32,
    pub mode: Mode,
    pub pace: f32,
    pub stride: f32,
    pub size: f32,
    pub head: f32,
    pub turn: f32,
    pub call: f32,
}
pub struct Stock {
    models: Vec<Model>,
    list: Vec<Beast>,
    farm: Option<usize>,
    /// Day each cow was last milked and the eggs last gathered, by farm.
    kept: BTreeMap<usize, [u32; 3]>,
    /// The cow being milked and the seconds left.
    milking: Option<(usize, f32)>,
    /// How long the dog still follows the player.
    friend: f32,
    /// Seconds left down on one knee.
    pub kneel: f32,
}
impl Stock {
    pub fn new() -> Self {
        let model = |k: Kind| {
            let p = parts(k);
            let up = |m: &Mesh| Rc::new(smooth_normals(m, 0.6).upload());
            Model { body: up(&p.body), head: up(&p.head), legs: [up(&p.legs[0]), up(&p.legs[1])], tail: up(&p.tail), whole: up(&p.whole()), neck: p.neck, rump: p.rump, hips: p.hips, two: p.two }
        };
        Self { models: KINDS.into_iter().map(model).collect(), list: Vec::new(), farm: None, kept: BTreeMap::new(), milking: None, friend: 0.0, kneel: 0.0 }
    }
    pub fn busy(&self) -> bool {
        self.milking.is_some()
    }
}
/// Animals of the farm film, in order.
pub const SHOWN: [(Kind, Snd); 6] = [(Kind::Cow, Snd::Moo), (Kind::Calf, Snd::Moo), (Kind::Sheep, Snd::Bleat), (Kind::Hen, Snd::Cluck), (Kind::Cock, Snd::Cluck), (Kind::Dog, Snd::Bark)];
impl Kind {
    pub fn tall(self) -> f32 {
        match self {
            Self::Cow | Self::Ox => 1.5,
            Self::Calf => 0.95,
            Self::Sheep => 0.9,
            Self::Hen => 0.42,
            Self::Cock => 0.55,
            Self::Dog => 0.72,
            Self::Stag => 1.9,
            Self::Hind => 1.5,
            Self::Fox => 0.5,
        }
    }
}
impl Stock {
    /// Pieces of one animal standing and grazing, `t` seconds into its scene.
    pub fn pose(&self, kind: Kind, at: Xf, age: f32, t: f32) -> Vec<(Shared, Xf)> {
        let Some(m) = self.models.get(kind as usize) else { return Vec::new() };
        let size = if kind == Kind::Calf { 0.58 } else { 1.0 };
        let xf = at.scaled(v3(size, size, size));
        let down = if kind == Kind::Dog { 0.0 } else { smooth(3.0, 4.2, t) * (1.0 - smooth(6.2, 7.4, t)) };
        let head = kind.bow() * down + 0.03 * (age * 1.3).sin();
        let mut out = vec![(m.body.clone(), xf)];
        out.push((m.head.clone(), xf.then(Xf { t: kind.stoop(m.neck, head), ..Xf::yaw(0.35 * (t * 0.8).sin(), V3::default()).then(Xf::axis(X, head)) })));
        let wag = if kind == Kind::Dog { 0.45 * (age * 11.0).sin() } else { 0.3 * (age * 1.7).sin() };
        out.push((m.tail.clone(), xf.then(Xf { t: m.rump, ..Xf::axis(v3(0.0, 0.0, 1.0), wag) })));
        for k in 0..if m.two { 2 } else { 4 } {
            let hip = m.hips.at(k / 2);
            if let Some(l) = m.legs.get(k / 2) {
                out.push((l.clone(), xf.then(Xf::at(v3(if k % 2 == 0 { hip.x } else { -hip.x }, hip.y, hip.z)))));
            }
        }
        out
    }
}
fn pen(k: Kind) -> [f32; 4] {
    match k {
        k if k.cattle() => PASTURE,
        Kind::Sheep => PASTURE,
        Kind::Dog => [-40.0, -27.0, -2.0, 27.0],
        _ => RUN,
    }
}
fn inside(p: V2, [x0, y0, x1, y1]: [f32; 4], by: f32) -> V2 {
    v2(p.x.clamp(x0 + by, x1 - by), p.y.clamp(y0 + by, y1 - by))
}

impl Game {
    fn stock_farm(&self) -> Option<Farm> {
        self.world.farms.get(self.stock.farm?).copied()
    }
    fn beast_at(&self, f: &Farm, b: &Beast) -> (V3, f32) {
        let p = f.beside(b.pos);
        let d = heading(b.yaw).xz();
        (p.at(self.world.height(p)), yaw_of((f.ax * d.x + f.road * d.y).at(0.0)))
    }
    fn bring_stock(&mut self) {
        let mut r = Rng::new(self.stock.farm.unwrap_or(0) as u32 * 977 + 5);
        let set = [
            (Kind::Cow, 1.0),
            (Kind::Ox, 0.97),
            (Kind::Calf, 0.58),
            (Kind::Sheep, 1.0),
            (Kind::Sheep, 0.94),
            (Kind::Sheep, 1.04),
            (Kind::Sheep, 0.7),
            (Kind::Sheep, 0.98),
            (Kind::Hen, 1.0),
            (Kind::Hen, 0.95),
            (Kind::Hen, 1.05),
            (Kind::Hen, 1.0),
            (Kind::Hen, 0.92),
            (Kind::Hen, 1.02),
            (Kind::Cock, 1.12),
            (Kind::Dog, 1.05),
        ];
        self.stock.list = set
            .into_iter()
            .map(|(kind, size)| {
                let [x0, y0, x1, y1] = pen(kind);
                let pos = if kind == Kind::Dog { KENNEL } else { v2(r.range(x0 + 2.0, x1 - 2.0), r.range(y0 + 2.0, y1 - 2.0)) };
                Beast {
                    kind,
                    pos,
                    goal: pos,
                    yaw: r.range(-PI, PI),
                    mode: Mode::Stand(r.range(0.0, 6.0), r.chance(0.6)),
                    pace: 0.0,
                    stride: r.f(),
                    size,
                    head: 0.0,
                    turn: 0.0,
                    call: r.range(3.0, 30.0),
                }
            })
            .collect();
    }
    pub fn run_stock(&mut self, near: Option<usize>, dt: f32) {
        if self.stock.kneel > 0.0 {
            self.stock.kneel -= dt;
            // Just under half lets the legs straighten again.
            self.me.anim.crouch = if self.stock.kneel > 0.0 { self.me.anim.crouch.max(0.51) } else { 0.49 };
        }
        if self.stock.farm != near {
            self.stock.farm = near;
            (self.stock.milking, self.stock.friend) = (None, 0.0);
            self.stock.list.clear();
            if near.is_some() {
                self.bring_stock();
            }
        }
        let Some(f) = self.stock_farm() else { return };
        let me = f.local(self.me.pos.xz());
        if (me - v2(-88.0, 0.0)).len() > SEEN + 40.0 || self.room.is_some() {
            return;
        }
        self.milk(&f, dt);
        self.stock.friend = (self.stock.friend - dt).max(0.0);
        let speed = self.me.vel.len();
        let loud = self.scare != V3::default() && (f.local(self.scare.xz()) - me).len() < 80.0 && self.shake > 0.05;
        let day = (6.5..20.0).contains(&self.hour);
        let friend = self.stock.friend > 0.0;
        let held = self.stock.milking.map(|m| m.0);
        let mut list = std::mem::take(&mut self.stock.list);
        let spots: Vec<(V2, f32)> = list
            .iter()
            .map(|b| {
                (
                    b.pos,
                    if b.kind.cattle() {
                        1.0
                    } else if b.kind.bird() {
                        0.16
                    } else {
                        0.42
                    },
                )
            })
            .collect();
        for (i, b) in list.iter_mut().enumerate() {
            let (walk, run, long) = b.kind.gait();
            let away = b.pos - (me - f.edge());
            let gap = away.len();
            let shy = match b.kind {
                Kind::Sheep => 1.2 + speed * 0.55,
                k if k.bird() => 0.8 + speed * 0.45,
                _ => 0.0,
            };
            let ground = pen(b.kind);
            if b.mode != Mode::Flee && (loud && b.kind != Kind::Dog || gap < shy && speed > 0.8) {
                let turn = Xf::yaw(self.rng.range(-0.7, 0.7), V3::default()).dir(away.norm().at(0.0)).xz();
                b.goal = inside(b.pos + turn * self.rng.range(4.0, 8.0), ground, 0.8);
                b.mode = Mode::Flee;
                b.call = b.call.min(0.2);
            }
            let to = b.goal - b.pos;
            match b.mode {
                _ if held == Some(i) => (b.pace, b.mode) = (0.0, Mode::Stand(2.0, true)),
                Mode::Stand(t, down) => {
                    b.pace = damp(b.pace, 0.0, 8.0, dt);
                    b.mode = Mode::Stand(t - dt, down);
                    let follow = b.kind == Kind::Dog && friend && gap > 2.6;
                    if follow {
                        b.goal = inside(me - f.edge(), ground, 0.5);
                        b.mode = Mode::Walk;
                    } else if t <= 0.0 {
                        // By night most of them stay where they are.
                        if self.rng.chance(if day { 0.55 } else { 0.08 }) {
                            let far = if b.kind.bird() { 3.0 } else { 7.0 };
                            b.goal = inside(b.pos + v2(self.rng.range(-far, far), self.rng.range(-far, far)), ground, 1.2);
                            b.mode = Mode::Walk;
                        } else {
                            let fed = b.kind != Kind::Dog && day && self.rng.chance(0.72);
                            b.mode = Mode::Stand(self.rng.range(2.0, if b.kind.bird() { 4.0 } else { 14.0 }), fed);
                        }
                    }
                }
                Mode::Walk | Mode::Flee => {
                    if b.kind == Kind::Dog && friend {
                        b.goal = inside(me - f.edge(), ground, 0.5);
                    }
                    let near = if b.kind == Kind::Dog && friend { 1.7 } else { 0.35 };
                    let fast = b.mode == Mode::Flee || b.kind == Kind::Dog && friend && to.len() > 5.0;
                    if to.len() < near {
                        b.mode = Mode::Stand(self.rng.range(1.0, 5.0), b.mode == Mode::Walk && b.kind != Kind::Dog);
                    } else {
                        b.pace = damp(b.pace, if fast { run } else { walk }, 4.0, dt);
                        let want = yaw_of(to.at(0.0));
                        let most = if fast { 7.0 } else { 2.2 } * dt;
                        b.yaw = wrap_angle(b.yaw + wrap_angle(want - b.yaw).clamp(-most, most));
                    }
                }
            }
            let mut p = b.pos + heading(b.yaw).xz() * (b.pace * dt);
            for (k, (q, r)) in spots.iter().enumerate() {
                let (d, room) = (p - *q, r + spots.get(i).map_or(0.4, |s| s.1));
                if k != i && d.len() < room && d.len() > 0.01 {
                    p += d.norm() * ((room - d.len()).min(1.2 * dt));
                }
            }
            if b.kind == Kind::Dog {
                let w = f.beside(p);
                let s = crate::phys::slide(&self.streamer, w.at(self.world.height(w)), 0.35, 0.8).xz();
                if (s - w).len() > 0.01 && b.mode == Mode::Walk && !friend {
                    b.mode = Mode::Stand(1.0, false);
                }
                p = f.local(s) - f.edge();
            }
            b.pos = inside(p, ground, 0.5);
            b.stride = (b.stride + b.pace * dt / (long * b.size)).fract();
            let bow = match b.mode {
                Mode::Stand(_, true) if held != Some(i) => b.kind.bow(),
                _ => 0.0,
            };
            // Hens strike at the ground; the others graze steadily.
            let peck = if b.kind.bird() && bow < 0.0 { smooth(-0.1, 0.5, (self.age * 3.1 + i as f32 * 1.7).sin()) } else { 1.0 };
            b.head = damp(b.head, bow * peck, if b.kind.bird() { 16.0 } else { 2.6 }, dt);
            // Heads turn after whoever is close by.
            let side = wrap_angle(yaw_of((-away).at(0.0)) - b.yaw);
            let look = if gap < 7.0 && !b.kind.bird() && bow == 0.0 && side.abs() < 2.2 { side.clamp(-0.85, 0.85) } else { 0.0 };
            b.turn = damp(b.turn, look, 3.0, dt);
            b.call -= dt;
            if b.call <= 0.0 && gap < 70.0 {
                let (snd, gain, wait) = match b.kind {
                    k if k.cattle() => (Snd::Moo, 1.0, 26.0),
                    Kind::Sheep => (Snd::Bleat, 0.6, 22.0),
                    Kind::Dog => (Snd::Bark, 0.9, 24.0),
                    _ => (Snd::Cluck, 0.42, 9.0),
                };
                b.call = self.rng.range(0.6, 1.7) * wait * if day { 1.0 } else { 3.0 };
                if day || !b.kind.bird() {
                    let w = f.beside(b.pos);
                    let pitch = self.rng.range(0.94, 1.07) / b.size.powf(0.6) * if b.kind == Kind::Cock { 0.8 } else { 1.0 };
                    audio::vary(snd, w.at(self.world.height(w) + b.size * 0.8), gain, pitch);
                }
            }
        }
        self.stock.list = list;
    }
    /// Carries on with a milking until the pail is full or the player walks off.
    fn milk(&mut self, f: &Farm, dt: f32) {
        let Some((i, left)) = self.stock.milking else { return };
        let Some(b) = self.stock.list.get(i) else { return };
        let p = self.beast_at(f, b).0;
        if (p - self.me.pos).len() > 2.6 || self.riding.is_some() {
            self.stock.milking = None;
            return;
        }
        self.stock.kneel = 0.3;
        if (left / 1.65).floor() > ((left - dt) / 1.65).floor() {
            audio::play(Snd::Milk, p + UP * 0.5, 0.7);
        }
        self.stock.milking = Some((i, left - dt));
        if left <= dt {
            self.stock.milking = None;
            let day = self.day;
            if let Some(d) = self.stock.farm.and_then(|k| self.stock.kept.entry(k).or_default().get_mut(i)) {
                *d = day;
            }
            self.cell.why = Some([crate::farm::COOP[0].into(), crate::farm::COOP[1].into()]);
            self.earn(MILK);
            self.note(tr("Süt güğümü birliğe gitti.", "The milk went to the union."));
        }
    }
    /// What the use key does beside an animal or the hen house.
    pub fn at_stock(&mut self, hit: bool, key: &str) -> bool {
        let Some(f) = self.stock_farm() else { return false };
        if self.stock.busy() {
            return true;
        }
        let me = self.me.pos;
        let front = me + heading(self.me.yaw) * 0.7;
        let kept = self.stock.farm.and_then(|k| self.stock.kept.get(&k)).copied().unwrap_or_default();
        let coop = f.beside(COOP);
        if (coop - me.xz()).len() < 2.6 {
            let some = kept.at(2) < self.day;
            self.prompt =
                Some(if some { format!("{key}  {}", tr("Yumurtaları topla", "Gather the eggs")) } else { tr("Folluklar boş, yarın yine bak.", "The nests are empty, look again tomorrow.").into() });
            if hit && some {
                let day = self.day;
                if let Some(k) = self.stock.farm {
                    put(self.stock.kept.entry(k).or_default(), 2, day);
                }
                audio::play(Snd::Cluck, coop.at(me.y + 0.6), 0.6);
                self.cell.why = Some([crate::farm::COOP[0].into(), crate::farm::COOP[1].into()]);
                self.earn(EGGS);
                self.note(tr("Altı yumurta topladın, birliğe gitti.", "You gathered six eggs for the union."));
            }
            return true;
        }
        let near = self.stock.list.iter().enumerate().map(|(i, b)| (i, b.kind, self.beast_at(&f, b).0)).filter(|x| !x.1.bird());
        let reach = |k: Kind| if k.cattle() { 1.75 } else { 1.15 };
        let Some((i, kind, at)) = near.filter(|x| (x.2 - front).len() < reach(x.1)).min_by(|a, b| (a.2 - front).len().total_cmp(&(b.2 - front).len())) else { return false };
        let grown = kind.cattle() && kind != Kind::Calf;
        if grown && kept.at(i) >= self.day {
            self.prompt = Some(tr("Bu inek bugün sağıldı.", "This cow has been milked today.").into());
            return true;
        }
        let what = match kind {
            _ if grown => tr("İneği sağ", "Milk the cow"),
            Kind::Dog => tr("Köpeği sev", "Pet the dog"),
            Kind::Sheep => tr("Koyunu sev", "Pet the sheep"),
            _ => tr("Buzağıyı sev", "Pet the calf"),
        };
        self.prompt = Some(format!("{key}  {what}"));
        if !hit {
            return true;
        }
        if grown {
            self.stock.milking = Some((i, MILKING));
            self.me.yaw = yaw_of((at - me).xz().at(0.0));
            return true;
        }
        let snd = match kind {
            Kind::Dog => Snd::Bark,
            Kind::Sheep => Snd::Bleat,
            _ => Snd::Moo,
        };
        audio::vary(snd, at + UP * 0.6, 0.6, 1.12);
        if kind == Kind::Dog {
            self.stock.friend = 70.0;
        }
        if let Some(b) = self.stock.list.get_mut(i) {
            b.mode = Mode::Stand(4.0, false);
            b.call = 14.0;
        }
        self.stock.kneel = 1.6;
        self.me.hp = (self.me.hp + 2.0).min(100.0);
        true
    }
    pub fn draw_stock(&self, s: &mut Scene) {
        let Some(f) = self.stock_farm() else { return };
        // Hens roost in their house by night.
        let out = (6.2..20.2).contains(&self.hour);
        for (i, b) in self.stock.list.iter().enumerate().filter(|(_, b)| out || !b.kind.bird()) {
            let (p, yaw) = self.beast_at(&f, b);
            self.show_beast(s, b, i, p, yaw);
        }
    }
    /// One animal at `p`, whole from afar and in moving parts near by.
    pub fn show_beast(&self, s: &mut Scene, b: &Beast, i: usize, p: V3, yaw: f32) {
        let Some(m) = self.stock.models.get(b.kind as usize) else { return };
        let d = (p - self.cam.t).len();
        if d > if b.kind.bird() {
            60.0
        } else if b.kind.wild() {
            230.0
        } else {
            SEEN
        } {
            return;
        }
        let moving = smooth(0.05, 0.4, b.pace);
        let bob = (b.stride * TAU * 2.0).sin().abs() * moving * if b.kind.bird() { 0.008 } else { 0.02 };
        let gallop = b.pace > b.kind.gait().0 * 1.8 && b.kind.wild();
        let leap = if gallop { (b.stride * TAU).sin() } else { 0.0 };
        let xf = Xf::yaw(yaw, p + UP * ((bob + leap.max(0.0) * 0.16 * b.kind.tall() / 1.5) * b.size))
            .then(Xf::axis(X, (b.stride * TAU + 0.9).sin() * if gallop { 0.09 } else { 0.0 }))
            .scaled(v3(b.size, b.size, b.size));
        let mut push = |mesh: &Shared, at: Xf| s.objects.push(Object { mesh: mesh.clone(), xf: xf.then(at), tint: [1.0; 4], shadow: d < 45.0, emissive: 0.0 });
        if d > if b.kind.bird() { 22.0 } else { 55.0 } {
            push(&m.whole, Xf::ID);
            return;
        }
        push(&m.body, Xf::ID);
        let nod = if b.kind.bird() { v3(0.0, 0.0, (b.stride * TAU * 2.0).sin() * 0.018 * moving) } else { V3::default() };
        let chew = if b.kind.bird() { 0.0 } else { 0.03 * (self.age * 1.3 + i as f32).sin() };
        push(&m.head, Xf { t: b.kind.stoop(m.neck, b.head) + nod, ..Xf::yaw(b.turn, V3::default()).then(Xf::axis(X, b.head + chew)) });
        let wag = match b.kind {
            Kind::Dog => 0.45 * (self.age * if self.stock.friend > 0.0 { 15.0 } else { 5.0 }).sin(),
            Kind::Cow | Kind::Ox | Kind::Calf => 0.35 * (self.age * 1.7 + i as f32 * 2.0).sin() * smooth(0.2, 0.9, (self.age * 0.4 + i as f32).sin()),
            _ => 0.05 * (self.age * 3.0 + i as f32).sin(),
        };
        push(&m.tail, Xf { t: m.rump, ..Xf::axis(v3(0.0, 0.0, 1.0), wag) });
        let [front, hind] = m.hips;
        let run = b.pace > b.kind.gait().0 * 1.8;
        for k in 0..if m.two { 2 } else { 4 } {
            let (side, back) = (if k % 2 == 0 { 1.0 } else { -1.0 }, k / 2);
            let hip = if back == 0 { front } else { hind };
            let ph = b.stride
                + if m.two {
                    k as f32 * 0.5
                } else if run {
                    back as f32 * 0.45 + (k % 2) as f32 * 0.08
                } else {
                    [0.0, 0.5, 0.75, 0.25].at(k)
                };
            let a = (ph * TAU).sin() * moving * if run { 0.62 } else { 0.36 };
            if let Some(l) = m.legs.get(back) {
                push(l, Xf { t: v3(side * hip.x, hip.y, hip.z), ..Xf::axis(X, a) });
            }
        }
    }
    pub fn save_stock(&self, m: &mut BTreeMap<String, String>) {
        for (k, [a, b, e]) in &self.stock.kept {
            m.insert(format!("stock_{k}"), format!("{a} {b} {e}"));
        }
    }
    pub fn load_stock(&mut self, m: &BTreeMap<String, String>) {
        (self.stock.farm, self.stock.milking) = (None, None);
        self.stock.list.clear();
        self.stock.kept = (0..self.world.farms.len()).filter_map(|k| Some((k, crate::config::list(m, &format!("stock_{k}")).get(..3)?.first_chunk::<3>()?.map(|v| v as u32)))).collect();
    }
    #[cfg(feature = "probe")]
    pub fn probe_stock(&mut self, i: usize) {
        let Some(f) = self.stock_farm() else { return println!("  no farm") };
        let Some(b) = self.stock.list.get_mut(i) else { return };
        b.mode = Mode::Stand(30.0, false);
        let (p, yaw) = { self.stock.list.get(i).map(|b| self.beast_at(&f, b)).unwrap_or_default() };
        let far = if i < 3 {
            1.9
        } else if i < 8 {
            1.8
        } else {
            1.2
        };
        self.me.pos = p + heading(yaw + 0.9) * far;
        self.me.look = v2(yaw_of((p - self.me.pos).xz().at(0.0)), if i < 3 { -0.15 } else { -0.4 });
        self.me.yaw = self.me.look.x;
    }
}

/// Hen house on short legs with a ramp, and a stone trough; both face along the rows.
pub fn coop() -> Mesh {
    let mut m = Mesh::default();
    let (wood, dark, roof) = ([150, 116, 80, 24], [96, 72, 50, 24], [140, 70, 48, 30]);
    let mut plank = |c: V3, h: V3, tilt: f32, col: [u8; 4]| m.boxed(tex::WOOD, Xf { t: c, ..Xf::axis(v3(0.0, 0.0, 1.0), tilt) }, h, 0.8, col);
    for (x, z) in [(-0.62, -0.8), (0.62, -0.8), (-0.62, 0.8), (0.62, 0.8)] {
        plank(v3(x, 0.55, z), v3(0.045, 0.7, 0.045), 0.0, dark);
    }
    plank(v3(0.0, 0.46, 0.0), v3(0.7, 0.03, 0.88), 0.0, dark);
    for k in 0..5 {
        let y = 0.58 + k as f32 * 0.17;
        for s in [-1.0, 1.0] {
            plank(v3(s * 0.66, y, 0.0), v3(0.014, 0.08, 0.84), s * 0.05, wood);
            plank(v3(s * 0.43, y, -0.84), v3(0.23, 0.08, 0.014), 0.0, wood);
        }
        plank(v3(0.0, y, 0.84), v3(0.66, 0.08, 0.014), 0.0, wood);
    }
    plank(v3(0.0, 1.34, -0.84), v3(0.5, 0.09, 0.014), 0.0, wood);
    plank(v3(0.0, 1.34, 0.84), v3(0.5, 0.09, 0.014), 0.0, wood);
    for s in [-1.0, 1.0] {
        for k in 0..4 {
            let (x, y) = (0.12 + k as f32 * 0.21, 1.6 - k as f32 * 0.115);
            plank(v3(s * x, y, 0.0), v3(0.125, 0.014, 1.02), s * -0.5, roof);
        }
    }
    plank(v3(0.0, 1.66, 0.0), v3(0.05, 0.02, 1.03), 0.0, dark);
    // The dark inside behind the door, then the ramp.
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.86, -0.6)), v3(0.6, 0.38, 0.01), 1.0, [22, 17, 14, 10]);
    let ramp = Xf { t: v3(0.0, 0.24, -1.25), ..Xf::axis(X, 0.55) };
    m.boxed(tex::WOOD, ramp, v3(0.17, 0.015, 0.48), 0.8, wood);
    for k in 0..6 {
        m.boxed(tex::WOOD, ramp.then(Xf::at(v3(0.0, 0.024, -0.38 + k as f32 * 0.15))), v3(0.16, 0.012, 0.014), 0.8, dark);
    }
    m
}
pub fn trough() -> Mesh {
    let mut m = Mesh::default();
    let stone = [158, 152, 142, 40];
    let soft = crate::interior::soft;
    for s in [-1.0, 1.0] {
        soft(&mut m, tex::CONCRETE, Xf::at(v3(0.0, 0.3, s * 0.3)), v3(1.25, 0.3, 0.07), 0.03, stone);
        soft(&mut m, tex::CONCRETE, Xf::at(v3(s * 1.2, 0.3, 0.0)), v3(0.07, 0.3, 0.33), 0.03, stone);
    }
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.47, 0.0)), v3(1.15, 0.01, 0.26), 1.0, [44, 66, 70, 250]);
    m.tube(tex::METAL, &[(v3(0.0, -0.1, 0.44), 0.035), (v3(0.0, 0.95, 0.44), 0.035), (v3(0.0, 1.0, 0.36), 0.03), (v3(0.0, 0.94, 0.26), 0.026)], 10, [116, 122, 120, 150], true);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animals_stand_on_the_ground() {
        for (k, tall) in KINDS.into_iter().zip([1.75, 1.75, 1.6, 1.15, 0.6, 0.75, 1.05, 2.3, 1.8, 0.78]) {
            let m = parts(k).whole();
            let low = m.verts.iter().map(|v| v.pos.at(1)).fold(f32::MAX, f32::min);
            let top = m.verts.iter().map(|v| v.pos.at(1)).fold(f32::MIN, f32::max);
            assert!(low.abs() < 0.05 && top < tall && top > tall * 0.6, "{k:?} {low} {top}");
        }
    }
    #[test]
    fn a_full_bow_reaches_the_grass() {
        for k in KINDS.into_iter().filter(|k| !matches!(k, Kind::Dog | Kind::Fox)) {
            let p = parts(k);
            let turn = Xf { t: k.stoop(p.neck, k.bow()), ..Xf::axis(X, k.bow()) };
            let low = p.head.verts.iter().map(|v| turn.point(v3(v.pos.at(0), v.pos.at(1), v.pos.at(2))).y).fold(f32::MAX, f32::min);
            assert!((-0.06..0.22).contains(&low), "{k:?} {low}");
        }
    }
}
