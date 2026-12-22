//! Two-wheelers: their shapes, how a rider sits on them and how they balance.
use crate::cars::{BIKE, CHROME, DARK, LENS, Model, RED, Spec, TYRE, WORN, smooth_normals};
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, rgb};
use crate::phys::{Car, Controls, G, Surface};
use crate::tex;

const X: V3 = v3(1.0, 0.0, 0.0);
const Z: V3 = v3(0.0, 0.0, 1.0);
/// Bottom bracket and crank length of the bicycle.
const HUB: V3 = v3(0.0, 0.29, 0.09);
const CRANK: f32 = 0.17;
const RATIO: f32 = 2.6;
const SEAT: [u8; 4] = [30, 28, 27, 70];
const ALLOY: [u8; 4] = [168, 170, 174, 220];

/// How somebody sits: torso angle and the places of hands and feet, all measured from the hips.
#[derive(Clone, Copy, Default)]
pub struct Saddle {
    pub bend: f32,
    pub hands: [V3; 2],
    pub feet: [V3; 2],
    pub toes: [f32; 2],
}

/// A point on the steering axis and the axis itself, leaning back towards the rider.
fn axis(kind: usize) -> (V3, V3) {
    if kind == BIKE { (v3(0.0, 0.34, -0.475), v3(0.0, 0.9397, 0.342)) } else { (v3(0.0, 0.31, -0.67), v3(0.0, 0.9063, 0.4226)) }
}
/// Turns whatever is fixed to the fork. A positive angle steers to the right.
pub fn fork(kind: usize, angle: f32) -> Xf {
    let (p, n) = axis(kind);
    let r = crate::people::about(n, -angle);
    Xf { t: p - r.dir(p), ..r }
}
/// Place of a pedal; `side` is 1 on the right.
fn pedal(crank: f32, side: f32) -> V3 {
    let (s, c) = (crank + if side > 0.0 { 0.0 } else { PI }).sin_cos();
    HUB + v3(side * 0.115, c * CRANK, -s * CRANK)
}

impl Car {
    /// Angle of the fork as seen: at speed the turn comes from leaning, so it barely moves.
    pub fn bars(&self, spec: &Spec) -> f32 {
        let v = self.speed().abs();
        lerp(self.steer, (spec.base * self.spin / v.max(1.0)).atan(), smooth(1.5, 5.0, v))
    }
    pub fn saddle(&self, spec: &Spec) -> Saddle {
        let f = fork(self.kind, self.bars(spec));
        let halt = 1.0 - smooth(0.3, 1.3, self.speed().abs());
        let ground = v3(-0.27, 0.12, spec.seat.z - 0.06);
        let mut s = if self.kind == BIKE {
            let hand = |x: f32| f.point(v3(x * 0.28, 1.045, -0.17));
            let foot = |x: f32| pedal(self.crank, x) + v3(0.0, 0.09, 0.115);
            let toe = |x: f32| -0.18 - 0.2 * (self.crank + if x > 0.0 { 0.0 } else { PI }).sin();
            Saddle { bend: 0.42, hands: [hand(-1.0), hand(1.0)], feet: [foot(-1.0), foot(1.0)], toes: [toe(-1.0), toe(1.0)] }
        } else {
            let hand = |x: f32| f.point(v3(x * 0.33, 1.055, -0.25));
            let foot = |x: f32| v3(x * 0.2, 0.44, 0.34);
            Saddle { bend: 0.36 + self.speed().max(0.0) * 0.005, hands: [hand(-1.0), hand(1.0)], feet: [foot(-1.0), foot(1.0)], toes: [-0.12; 2] }
        };
        s.feet[0] = s.feet[0].lerp(ground, halt);
        s.toes[0] = lerp(s.toes[0], -0.1, halt);
        for p in s.hands.iter_mut().chain(&mut s.feet) {
            *p -= spec.seat;
        }
        s
    }

    /// One step of a two-wheeler: turning means leaning, and nobody on it means it stands or lies.
    pub fn balance(&mut self, spec: &Spec, h: f32, ground: f32, gp: f32, s: &Surface) {
        let (f, r) = (self.forward(), self.right());
        let pedals = self.kind == BIKE;
        let c = if self.ridden && !self.dead() && !self.fuel_out { self.ctrl } else { Controls::default() };
        let (mut vf, mut vr) = (self.vel.dot(f), self.vel.dot(r));
        let gap = self.pos.y - ground;
        self.grounded = gap < 0.14;
        let mut acc = 0.0;
        let mu = spec.grip * s.grip;
        if self.grounded {
            let mass = spec.mass;
            let drive = (spec.power * 1000.0 / vf.abs().max(if pedals { 2.2 } else { 7.0 })).min(mass * G * 0.6 * mu);
            let mut push = if c.throttle < 0.0 { if vf > -1.1 { -mass * 1.1 } else { 0.0 } } else { c.throttle * drive };
            let air = spec.power * 930.0 / spec.top.powi(3);
            push -= air * vf * vf.abs() + mass * vf.clamp(-1.0, 1.0) * (0.06 + s.drag * 0.8) + mass * G * gp.sin();
            let idle = if self.fallen {
                0.55
            } else if !self.ridden {
                0.2
            } else {
                0.0
            };
            let stop = (c.brake * 0.82 + f32::from(c.hand) * 0.4 + idle) * mu.min(1.0) * mass * G;
            push -= vf.signum() * stop.min(mass * vf.abs() / h);
            acc = push / mass;
            vf += acc * h;
            if vf.abs() < 0.12 && c.throttle.abs() < 0.05 {
                vf = 0.0;
            }
            let hold = if c.hand && vf.abs() > 4.0 { 2.2 } else { 11.0 };
            vr = lerp(vr, 0.0, (hold * mu * h).min(1.0));
            self.slip = damp(self.slip, f32::from(c.hand && vf.abs() > 4.0) * 0.8 + vr.abs() * 0.15 + f32::from(self.fallen) * vf.abs().min(6.0) * 0.12, 12.0, h);
        } else {
            self.slip = 0.0;
        }
        let limit = 0.62 / (1.0 + vf.abs() * 0.052);
        self.steer = approach(self.steer, c.steer * limit, h * 2.6);
        let speed = vf.abs().max(0.5);
        let most = (mu * 0.92).atan().min(if pedals { 0.56 } else { 0.86 }).tan() * G / speed;
        let want = (vf * self.steer.tan() / spec.base).clamp(-most, most);
        let lean = if self.fallen {
            1.32 * if self.tilt.y < 0.0 { -1.0 } else { 1.0 }
        } else if self.ridden {
            -(vf * want / G).atan() + 0.07 * (1.0 - smooth(0.2, 1.2, vf.abs()))
        } else {
            STAND
        };
        self.tilt.y = damp(
            self.tilt.y,
            lean,
            if self.fallen {
                7.0
            } else if pedals {
                6.0
            } else {
                4.6
            },
            h,
        );
        let held = -(self.tilt.y.clamp(-1.0, 1.0)).tan() * G / speed * vf.signum();
        let turn = if self.fallen || !self.ridden { 0.0 } else { lerp(want, held, smooth(3.0, 6.0, vf.abs())) };
        self.spin = damp(self.spin, turn, 14.0, h);
        // Full throttle in a low gear lifts the front wheel a little.
        let lift = if pedals { 0.0 } else { ((acc - 4.6) * 0.09).clamp(0.0, 0.2) };
        self.tilt.x = damp(self.tilt.x, if self.grounded { lift } else { self.tilt.x }, 4.0, h);
        self.tilt_v = V2::default();
        self.braking = c.brake > 0.05 && acc < 0.5;
        self.settle(h, ground, [vf, vr], [gp, 0.0]);
    }
}
/// Lean of a bike left on its stand.
pub const STAND: f32 = 0.15;

/// Closed body drawn through rounded cross-sections: centre, half width, half height, squareness.
pub fn loft(m: &mut Mesh, rings: &[(V3, f32, f32, f32)], n: u32, col: [u8; 4]) {
    let point = |r: &(V3, f32, f32, f32), k: u32| {
        let (s, c) = (k as f32 / n as f32 * TAU).sin_cos();
        let e = 2.0 / r.3;
        r.0 + v3(c.signum() * c.abs().powf(e) * r.1, s.signum() * s.abs().powf(e) * r.2, 0.0)
    };
    for w in rings.windows(2) {
        let (a, b) = (w.at(0), w.at(1));
        for k in 0..n {
            m.quad(tex::FLAT, [point(&a, k), point(&a, k + 1), point(&b, k + 1), point(&b, k)], [[0.0; 2]; 4], col);
        }
    }
    for (r, front) in [(rings.first(), true), (rings.last(), false)] {
        let Some(r) = r else { continue };
        for k in 0..n {
            let (a, b) = (point(r, k), point(r, k + 1));
            let q = if front { [r.0, r.0, b, a] } else { [r.0, r.0, a, b] };
            m.quad(tex::FLAT, q, [[0.0; 2]; 4], col);
        }
    }
}
pub fn rod(m: &mut Mesh, pts: &[V3], r: f32, sides: u32, col: [u8; 4]) {
    let path: Vec<_> = pts.iter().map(|p| (*p, r)).collect();
    m.tube(tex::FLAT, &path, sides, col, true);
}
/// Short cylinder across the machine.
pub fn puck(m: &mut Mesh, at: V3, r: f32, half: f32, sides: u32, col: [u8; 4]) {
    for (a, b) in [(at - X * half, at + X * half), (at + X * half, at - X * half)] {
        m.tube(tex::FLAT, &[(a, r), (b, r)], sides, col, true);
    }
}
/// Mirrors a list of points to both sides.
pub fn pair(mut f: impl FnMut(f32)) {
    f(-1.0);
    f(1.0);
}
/// Curved guard over a wheel, between two angles measured from straight up towards the back.
pub fn guard(m: &mut Mesh, at: V3, r: f32, half: f32, from: f32, to: f32, col: [u8; 4]) {
    let n = 12;
    let p = |i: u32, x: f32, lift: f32| {
        let (s, c) = lerp(from, to, i as f32 / n as f32).sin_cos();
        at + v3(x, c * (r + lift), s * (r + lift))
    };
    for i in 0..n {
        for (a, b, la, lb) in [(-half, -half * 0.5, -0.012, 0.0), (-half * 0.5, half * 0.5, 0.0, 0.0), (half * 0.5, half, 0.0, -0.012)] {
            let q = [p(i, b, lb), p(i, a, la), p(i + 1, a, la), p(i + 1, b, lb)];
            m.quad(tex::FLAT, q, [[0.0; 2]; 4], col);
            m.quad(tex::FLAT, [q[1], q[0], q[3], q[2]].map(|v| v), [[0.0; 2]; 4], DARK);
        }
    }
}
/// Rim, tyre and spokes around the origin, turning about x.
pub fn wheel(kind: usize, r: f32, fine: bool) -> Mesh {
    let mut m = Mesh::default();
    let bike = kind == BIKE;
    let (n, k) = if fine { (28u32, 8u32) } else { (12, 4) };
    let (fat, wide) = if bike { (0.019, 0.019) } else { (0.062, 0.062) };
    let ring = |m: &mut Mesh, big: f32, tall: f32, half: f32, col: [u8; 4]| {
        let p = |i: u32, j: u32| {
            let ((s, c), (u, v)) = ((i as f32 / n as f32 * TAU).sin_cos(), (j as f32 / k as f32 * TAU).sin_cos());
            let q = big + v * tall;
            v3(u * half, c * q, s * q)
        };
        for i in 0..n {
            for j in 0..k {
                m.quad(tex::FLAT, [p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j)], [[0.0; 2]; 4], col);
            }
        }
    };
    ring(&mut m, r - fat, fat, wide, TYRE);
    ring(&mut m, r - fat * 2.1, fat * 0.5, wide * 0.8, if bike { ALLOY } else { DARK });
    let hub = if bike { 0.018 } else { 0.05 };
    puck(&mut m, V3::default(), hub, wide * 1.5, 10, ALLOY);
    let count = if bike { if fine { 28 } else { 10 } } else { 5 };
    for i in 0..count {
        let a = i as f32 / count as f32 * TAU;
        let out = |b: f32, q: f32, x: f32| v3(x, b.cos() * q, b.sin() * q);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        if bike {
            m.tube(tex::FLAT, &[(out(a + side * 0.5, hub, side * 0.026), 0.0016), (out(a, r - fat * 2.4, side * 0.004), 0.0016)], 3, CHROME, false);
        } else {
            pair(|s| m.tube(tex::FLAT, &[(out(a + s * 0.12, hub * 0.8, 0.0), 0.021), (out(a + s * 0.17, r - fat * 2.2, 0.0), 0.012)], 6, DARK, false));
        }
    }
    if !bike && fine {
        // Brake discs with holes suggested by an inner carrier.
        pair(|s| {
            puck(&mut m, X * (s * 0.075), 0.145, 0.0025, 26, ALLOY);
            puck(&mut m, X * (s * 0.077), 0.082, 0.0035, 14, DARK);
        });
    }
    smooth_normals(&m, 0.7)
}

fn bicycle(m: &mut Mesh, fine: bool) {
    let k = if fine { 9 } else { 5 };
    let (seat, head, low, rear) = (v3(0.0, 0.76, 0.234), v3(0.0, 0.84, -0.293), v3(0.0, 0.73, -0.333), v3(0.0, 0.34, 0.525));
    rod(m, &[HUB, seat], 0.0165, k, PAINT);
    rod(m, &[HUB, low], 0.0205, k, PAINT);
    rod(m, &[seat - UP * 0.01, head], 0.016, k, PAINT);
    rod(m, &[low - v3(0.0, 0.03, 0.011), head + v3(0.0, 0.03, 0.011)], 0.021, k, PAINT);
    rod(m, &[seat, v3(0.0, 0.87, 0.268)], 0.0125, k, ALLOY);
    pair(|s| {
        rod(m, &[HUB + v3(s * 0.03, 0.0, 0.03), v3(s * 0.05, 0.31, 0.3), rear + X * (s * 0.055)], 0.0095, k, PAINT);
        rod(m, &[seat + v3(s * 0.012, -0.02, 0.0), v3(s * 0.04, 0.62, 0.34), rear + X * (s * 0.055)], 0.008, k, PAINT);
    });
    puck(m, HUB, 0.024, 0.036, 10, DARK);
    loft(
        m,
        &[
            (v3(0.0, 0.887, 0.115), 0.012, 0.01, 2.0),
            (v3(0.0, 0.892, 0.14), 0.022, 0.017, 2.2),
            (v3(0.0, 0.889, 0.23), 0.034, 0.02, 2.4),
            (v3(0.0, 0.896, 0.31), 0.066, 0.024, 2.4),
            (v3(0.0, 0.902, 0.365), 0.074, 0.025, 2.3),
            (v3(0.0, 0.9, 0.393), 0.052, 0.014, 2.0),
        ],
        if fine { 14 } else { 6 },
        SEAT,
    );
    guard(m, rear, 0.362, 0.026, -0.6, 1.9, PAINT);
    // Carrier over the back wheel.
    pair(|s| {
        rod(m, &[v3(s * 0.055, 0.74, 0.3), v3(s * 0.06, 0.745, 0.73)], 0.005, 5, DARK);
        rod(m, &[v3(s * 0.06, 0.74, 0.6), rear + X * (s * 0.065)], 0.0045, 5, DARK);
    });
    for z in [0.3, 0.44, 0.58, 0.73] {
        rod(m, &[v3(-0.058, 0.745, z), v3(0.058, 0.745, z)], 0.0045, 5, DARK);
    }
    loft(m, &[(v3(0.0, 0.71, 0.745), 0.03, 0.02, 3.0), (v3(0.0, 0.71, 0.765), 0.026, 0.016, 3.0)], 10, RED);
    // Chain, and the cage that guides it at the back.
    for (y, end) in [(0.093, 0.032), (-0.093, -0.032)] {
        rod(m, &[HUB + v3(0.045, y, 0.0), rear + v3(0.045, end, 0.0)], 0.0042, 4, WORN);
    }
    puck(m, rear + X * 0.042, 0.04, 0.012, 14, WORN);
    rod(m, &[rear + v3(0.05, -0.02, 0.0), rear + v3(0.05, -0.11, 0.035)], 0.007, 5, DARK);
    // Stand on the left.
    rod(m, &[v3(-0.03, 0.29, 0.2), v3(-0.13, 0.02, 0.28)], 0.007, 5, ALLOY);
}
fn bicycle_fork(m: &mut Mesh, fine: bool) {
    let k = if fine { 9 } else { 5 };
    let axle = v3(0.0, 0.34, -0.525);
    rod(m, &[v3(0.0, 0.7, -0.344), v3(0.0, 0.985, -0.24)], 0.0135, k, ALLOY);
    pair(|s| {
        rod(m, &[v3(s * 0.012, 0.712, -0.34), v3(s * 0.045, 0.68, -0.36), v3(s * 0.05, 0.5, -0.43), axle + X * (s * 0.052)], 0.0105, k, PAINT);
        rod(m, &[v3(0.0, 0.985, -0.255), v3(s * 0.1, 1.0, -0.262), v3(s * 0.2, 1.035, -0.225), v3(s * 0.33, 1.035, -0.15)], 0.0105, k, ALLOY);
        rod(m, &[v3(s * 0.22, 1.036, -0.213), v3(s * 0.335, 1.035, -0.147)], 0.0155, k, SEAT);
        rod(m, &[v3(s * 0.19, 1.02, -0.236), v3(s * 0.21, 1.005, -0.27), v3(s * 0.29, 0.99, -0.235)], 0.005, 5, DARK);
    });
    rod(m, &[v3(0.0, 0.985, -0.24), v3(0.0, 0.985, -0.262)], 0.018, k, DARK);
    guard(m, axle, 0.362, 0.026, -0.75, 1.55, PAINT);
    loft(m, &[(v3(0.0, 0.79, -0.4), 0.03, 0.03, 2.0), (v3(0.0, 0.79, -0.37), 0.026, 0.026, 2.0), (v3(0.0, 0.79, -0.33), 0.008, 0.008, 2.0)], 12, CHROME);
    // Bell.
    loft(m, &[(v3(-0.12, 1.03, -0.27), 0.02, 0.01, 2.0), (v3(-0.12, 1.03, -0.235), 0.02, 0.013, 2.0)], 10, CHROME);
}
/// Cranks and chainring around the bottom bracket, right arm up.
fn cranks() -> Mesh {
    let mut m = Mesh::default();
    puck(&mut m, X * 0.045, 0.093, 0.0025, 26, DARK);
    pair(|s| {
        let end = v3(s * 0.066, s * CRANK, 0.0);
        rod(&mut m, &[v3(s * 0.055, 0.0, 0.0), end], 0.0095, 6, ALLOY);
        rod(&mut m, &[end, end + X * (s * 0.02)], 0.007, 5, ALLOY);
    });
    smooth_normals(&m, 0.7)
}
fn tread() -> Mesh {
    let mut m = Mesh::default();
    m.boxed(tex::FLAT, Xf::ID, v3(0.045, 0.011, 0.034), 1.0, DARK);
    m
}

fn motorcycle(m: &mut Mesh, fine: bool) {
    let k = if fine { 10 } else { 5 };
    let n = if fine { 18 } else { 8 };
    let rear = v3(0.0, 0.31, 0.71);
    // Tank with knee hollows, then seat and tail in one flowing line.
    loft(
        m,
        &[
            (v3(0.0, 0.8, -0.4), 0.07, 0.05, 2.2),
            (v3(0.0, 0.83, -0.35), 0.135, 0.09, 2.5),
            (v3(0.0, 0.855, -0.24), 0.168, 0.115, 2.6),
            (v3(0.0, 0.85, -0.1), 0.165, 0.115, 2.6),
            (v3(0.0, 0.825, 0.04), 0.128, 0.1, 2.4),
            (v3(0.0, 0.79, 0.14), 0.095, 0.07, 2.2),
        ],
        n,
        PAINT,
    );

    loft(m, &[(v3(0.0, 0.968, -0.265), 0.02, 0.008, 2.0), (v3(0.0, 0.97, -0.24), 0.036, 0.01, 2.0), (v3(0.0, 0.964, -0.205), 0.02, 0.008, 2.0)], 12, CHROME);
    loft(
        m,
        &[
            (v3(0.0, 0.79, 0.09), 0.08, 0.03, 2.6),
            (v3(0.0, 0.785, 0.16), 0.118, 0.045, 2.8),
            (v3(0.0, 0.785, 0.34), 0.142, 0.045, 2.8),
            (v3(0.0, 0.815, 0.44), 0.128, 0.045, 2.8),
            (v3(0.0, 0.845, 0.66), 0.1, 0.04, 2.6),
            (v3(0.0, 0.865, 0.76), 0.06, 0.02, 2.2),
        ],
        n,
        SEAT,
    );
    loft(
        m,
        &[
            (v3(0.0, 0.71, 0.2), 0.105, 0.05, 2.8),
            (v3(0.0, 0.74, 0.45), 0.122, 0.055, 2.8),
            (v3(0.0, 0.8, 0.68), 0.098, 0.05, 2.6),
            (v3(0.0, 0.85, 0.87), 0.05, 0.022, 2.3),
            (v3(0.0, 0.862, 0.92), 0.028, 0.01, 2.0),
        ],
        n,
        PAINT,
    );
    // Ladder frame down to the swinging arm.
    pair(|s| {
        let a = [v3(s * 0.04, 0.8, -0.42), v3(s * 0.13, 0.7, -0.15), v3(s * 0.135, 0.56, 0.14), v3(s * 0.12, 0.4, 0.22)];
        let b = [v3(s * 0.04, 0.72, -0.46), v3(s * 0.125, 0.56, -0.24), v3(s * 0.13, 0.5, -0.02), a[3]];
        rod(m, &a, 0.0155, k, PAINT);
        rod(m, &b, 0.0145, k, PAINT);
        for (p, q) in [(a[1], b[1]), (a[1], b[2]), (a[2], b[2])] {
            rod(m, &[p, q], 0.01, 6, PAINT);
        }
        rod(m, &[a[1], v3(s * 0.1, 0.7, 0.5), v3(s * 0.05, 0.8, 0.8)], 0.011, 6, DARK);
        rod(m, &[v3(s * 0.12, 0.4, 0.2), v3(s * 0.125, 0.37, 0.45), rear + X * (s * 0.115)], 0.024, k, DARK);
        rod(m, &[v3(s * 0.12, 0.36, 0.28), v3(s * 0.215, 0.36, 0.28)], 0.012, 6, ALLOY);
        rod(m, &[v3(s * 0.12, 0.47, 0.52), v3(s * 0.2, 0.46, 0.55)], 0.01, 6, DARK);
        // Indicators at the tail.
        rod(m, &[v3(s * 0.03, 0.79, 0.86), v3(s * 0.13, 0.78, 0.88)], 0.006, 5, DARK);
        loft(m, &[(v3(s * 0.14, 0.78, 0.865), 0.022, 0.012, 2.4), (v3(s * 0.14, 0.78, 0.9), 0.02, 0.01, 2.4)], 8, rgb(0.85, 0.42, 0.06, 0.9));
    });
    // Crankcase, side covers, two forward-leaning cylinders with cooling fins, radiator.
    loft(
        m,
        &[
            (v3(0.0, 0.35, -0.26), 0.13, 0.07, 3.0),
            (v3(0.0, 0.36, -0.2), 0.17, 0.115, 3.4),
            (v3(0.0, 0.38, 0.0), 0.175, 0.14, 3.6),
            (v3(0.0, 0.4, 0.15), 0.155, 0.125, 3.2),
            (v3(0.0, 0.41, 0.2), 0.1, 0.07, 2.6),
        ],
        n,
        [70, 72, 76, 170],
    );
    puck(m, v3(0.17, 0.37, 0.05), 0.092, 0.03, 20, WORN);
    puck(m, v3(-0.17, 0.36, -0.1), 0.085, 0.028, 20, WORN);
    let lean = Xf { t: v3(0.0, 0.46, -0.12), ..Xf::axis(X, -0.36) };
    let fins = if fine { 7 } else { 1 };
    for i in 0..fins {
        let y = 0.02 + i as f32 * 0.028;
        m.boxed(tex::FLAT, lean.then(Xf::at(UP * y)), v3(0.165, if fine { 0.0085 } else { 0.1 }, 0.1), 1.0, [58, 60, 64, 160]);
    }
    m.boxed(tex::FLAT, lean.then(Xf::at(UP * 0.1)), v3(0.15, 0.1, 0.086), 1.0, [36, 37, 40, 120]);
    m.boxed(tex::FLAT, lean.then(Xf::at(UP * 0.225)), v3(0.168, 0.028, 0.1), 1.0, WORN);
    m.boxed(tex::FLAT, Xf { t: v3(0.0, 0.6, -0.37), ..Xf::axis(X, 0.2) }, v3(0.15, 0.125, 0.016), 1.0, DARK);
    // Exhaust: two headers joining under the engine into a silencer on the right.
    pair(|s| rod(m, &[v3(s * 0.07, 0.6, -0.29), v3(s * 0.07, 0.52, -0.37), v3(s * 0.06, 0.36, -0.35), v3(0.03 + s * 0.03, 0.22, -0.2), v3(0.08, 0.2, 0.0), v3(0.14, 0.24, 0.2)], 0.02, k, CHROME));
    m.tube(
        tex::FLAT,
        &[(v3(0.14, 0.24, 0.18), 0.022), (v3(0.17, 0.3, 0.32), 0.03), (v3(0.185, 0.35, 0.42), 0.052), (v3(0.195, 0.47, 0.72), 0.05), (v3(0.195, 0.485, 0.76), 0.03)],
        if fine { 16 } else { 6 },
        ALLOY,
        true,
    );
    // Drive chain, shock absorber, rear guard with the number plate, stand.
    for y in [0.07, -0.06] {
        rod(m, &[v3(-0.105, 0.4 + y * 0.45, 0.2), rear + v3(-0.095, y, 0.0)], 0.007, 4, WORN);
    }
    puck(m, rear - X * 0.095, 0.085, 0.006, 20, WORN);
    if fine {
        for i in 0..7 {
            let p = v3(0.0, 0.68, 0.24).lerp(v3(0.0, 0.42, 0.36), i as f32 / 6.0);
            m.tube(tex::FLAT, &[(p, 0.036), (p + v3(0.0, -0.014, 0.0065), 0.036)], 10, [190, 60, 34, 200], true);
        }
    }
    rod(m, &[v3(0.0, 0.7, 0.24), v3(0.0, 0.4, 0.37)], 0.016, 8, DARK);
    rod(m, &[v3(0.0, 0.8, 0.82), v3(0.0, 0.66, 0.96), v3(0.0, 0.56, 1.0)], 0.02, 6, DARK);
    m.boxed(tex::FLAT, Xf { t: v3(0.0, 0.6, 1.005), ..Xf::axis(X, 0.3) }, v3(0.1, 0.065, 0.004), 1.0, [226, 226, 220, 120]);
    loft(m, &[(v3(0.0, 0.822, 0.9), 0.052, 0.016, 3.0), (v3(0.0, 0.825, 0.93), 0.046, 0.013, 3.0)], 12, RED);
    rod(m, &[v3(-0.13, 0.28, 0.1), v3(-0.24, 0.03, 0.17)], 0.011, 6, DARK);
}
fn motorcycle_fork(m: &mut Mesh, fine: bool) {
    let k = if fine { 12 } else { 5 };
    let axle = v3(0.0, 0.31, -0.71);
    let up = axis(0).1.norm();
    pair(|s| {
        let foot = axle + X * (s * 0.1);
        rod(m, &[foot - up * 0.03, foot + up * 0.27], 0.029, k, DARK);
        rod(m, &[foot + up * 0.27, foot + up * 0.66], 0.0215, k, [196, 160, 84, 230]);
        // Callipers.
        m.boxed(tex::FLAT, Xf { t: foot + v3(s * -0.012, 0.06, 0.13), ..Xf::axis(X, 0.5) }, v3(0.022, 0.055, 0.03), 1.0, DARK);
        rod(m, &[v3(0.0, 0.985, -0.41), v3(s * 0.1, 0.99, -0.41), v3(s * 0.2, 1.04, -0.345), v3(s * 0.38, 1.045, -0.24)], 0.0125, k, DARK);
        rod(m, &[v3(s * 0.25, 1.043, -0.315), v3(s * 0.385, 1.045, -0.237)], 0.0185, k, SEAT);
        rod(m, &[v3(s * 0.22, 1.035, -0.345), v3(s * 0.26, 1.03, -0.375), v3(s * 0.37, 1.02, -0.3)], 0.006, 5, ALLOY);
        rod(m, &[v3(s * 0.22, 1.05, -0.34), v3(s * 0.29, 1.17, -0.36)], 0.006, 5, DARK);
        loft(m, &[(v3(s * 0.31, 1.185, -0.385), 0.03, 0.018, 2.4), (v3(s * 0.31, 1.185, -0.365), 0.056, 0.034, 2.6), (v3(s * 0.31, 1.185, -0.35), 0.054, 0.032, 2.6)], 12, DARK);
        m.boxed(tex::FLAT, Xf::at(v3(s * 0.31, 1.185, -0.348)), v3(0.045, 0.024, 0.002), 1.0, LENS);
        rod(m, &[v3(s * 0.08, 0.8, -0.52), v3(s * 0.17, 0.8, -0.53)], 0.006, 5, DARK);
        loft(m, &[(v3(s * 0.185, 0.8, -0.55), 0.02, 0.011, 2.4), (v3(s * 0.185, 0.8, -0.515), 0.022, 0.012, 2.4)], 8, rgb(0.85, 0.42, 0.06, 0.9));
    });
    let mid = axle + up * 0.55 + v3(0.0, 0.0, 0.045);
    for h in [0.0, 0.17] {
        m.boxed(tex::FLAT, Xf { t: mid + up * h - v3(0.0, 0.05, 0.03), ..Xf::axis(X, 0.43) }, v3(0.135, 0.016, 0.04), 1.0, DARK);
    }
    rod(m, &[mid - up * 0.08, mid + up * 0.16], 0.027, k, DARK);
    guard(m, axle, 0.335, 0.068, -0.95, 0.95, PAINT);
    // Headlamp shell and the round instrument above it.
    loft(
        m,
        &[(v3(0.0, 0.86, -0.665), 0.088, 0.088, 2.0), (v3(0.0, 0.86, -0.6), 0.092, 0.092, 2.0), (v3(0.0, 0.86, -0.53), 0.06, 0.06, 2.0), (v3(0.0, 0.86, -0.5), 0.02, 0.02, 2.0)],
        if fine { 22 } else { 10 },
        PAINT,
    );
    loft(m, &[(v3(0.0, 0.86, -0.672), 0.08, 0.08, 2.0), (v3(0.0, 0.86, -0.66), 0.088, 0.088, 2.0)], if fine { 22 } else { 10 }, LENS);
    let dial = Xf { t: v3(0.0, 1.035, -0.47), ..Xf::axis(X, 0.75) };
    m.tube(tex::FLAT, &[(dial.point(UP * -0.04), 0.03), (dial.t, 0.052), (dial.point(UP * 0.012), 0.052)], 18, DARK, true);
    m.tube(tex::FLAT, &[(dial.point(UP * 0.012), 0.044), (dial.point(UP * 0.0135), 0.044)], 18, [206, 210, 206, 200], true);
}

/// Everything besides wheels: body, fork, and front and rear lamps.
pub fn shape(kind: usize, fine: bool) -> (Mesh, Mesh, [Mesh; 2]) {
    let (mut body, mut nose) = (Mesh::default(), Mesh::default());
    let mut lamps = [Mesh::default(), Mesh::default()];
    let (white, red) = (rgb(1.0, 0.95, 0.85, 1.0), rgb(1.0, 0.08, 0.05, 1.0));
    let [front, back] = &mut lamps;
    if kind == BIKE {
        bicycle(&mut body, fine);
        bicycle_fork(&mut nose, fine);
        loft(front, &[(v3(0.0, 0.79, -0.406), 0.024, 0.024, 2.0), (v3(0.0, 0.79, -0.401), 0.026, 0.026, 2.0)], 14, white);
        loft(back, &[(v3(0.0, 0.71, 0.764), 0.024, 0.014, 3.0), (v3(0.0, 0.71, 0.77), 0.022, 0.012, 3.0)], 10, red);
    } else {
        motorcycle(&mut body, fine);
        motorcycle_fork(&mut nose, fine);
        loft(front, &[(v3(0.0, 0.86, -0.68), 0.07, 0.07, 2.0), (v3(0.0, 0.86, -0.673), 0.078, 0.078, 2.0)], 20, white);
        loft(back, &[(v3(0.0, 0.822, 0.93), 0.044, 0.012, 3.0), (v3(0.0, 0.825, 0.936), 0.042, 0.011, 3.0)], 12, red);
    }
    (smooth_normals(&body, 0.72), smooth_normals(&nose, 0.72), lamps)
}
pub fn extras() -> [Mesh; 2] {
    [cranks(), tread()]
}

/// Closed helmet for the motorcycle and a vented one for the bicycle, sized to the crown of the head.
pub fn helmets() -> [Mesh; 2] {
    let shell = |m: &mut Mesh, open: bool| {
        let (rows, cols) = (18i32, 32i32);
        let at = |i: i32, j: i32, k: f32| {
            let (a, b) = (lerp(-0.95, PI * 0.5, i as f32 / rows as f32), j as f32 / cols as f32 * TAU);
            // Zero is straight ahead; the chin is pulled forward.
            let chin = (-a.sin()).max(0.0) * b.cos().max(0.0) * 0.035;
            v3(0.0, -0.112, 0.004) + v3(b.sin() * a.cos() * 0.128, a.sin() * 0.148, -b.cos() * (a.cos() * 0.152 + chin)) * k
        };
        for i in 0..rows {
            let a = lerp(-0.95, PI * 0.5, (i as f32 + 0.5) / rows as f32);
            for j in 0..cols {
                let b = wrap_angle((j as f32 + 0.5) / cols as f32 * TAU);
                let pane = b.abs() < 1.25 && (-0.3..0.42).contains(&a);
                let vent = open && a < 1.2 && (j / 2) % 3 == 1 && a > 0.45;
                if open && a < if b.abs() < 1.1 { 0.36 } else { 0.05 } {
                    continue;
                }
                let k = if vent || (!open && pane) { 0.975 } else { 1.0 };
                let col = if vent {
                    DARK
                } else if !open && pane {
                    [16, 18, 22, 250]
                } else if !open && (j == 0 || j == cols - 1 || j == 1 || j == cols - 2) && a > 0.42 {
                    [230, 230, 226, 220]
                } else {
                    PAINT
                };
                let q = [at(i, j, k), at(i + 1, j, k), at(i + 1, j + 1, k), at(i, j + 1, k)];
                m.quad(tex::FLAT, q, [[0.0; 2]; 4], col);
                if open {
                    m.quad(tex::FLAT, [q[3], q[2], q[1], q[0]].map(|v| v * 0.99), [[0.0; 2]; 4], SEAT);
                }
            }
        }
    };
    [false, true].map(|open| {
        let mut m = Mesh::default();
        shell(&mut m, open);
        smooth_normals(&m, 0.6)
    })
}

impl Model {
    /// Fork, wheels, cranks and pedals of a two-wheeler.
    pub fn stand_two(&self, kind: usize, xf: Xf, (steer, roll, crank): (f32, f32, f32), far: bool, add: &mut dyn FnMut(&Shared, Xf)) {
        let nose = xf.then(fork(kind, steer));
        add(&self.fork, nose);
        let [near, distant] = &self.wheel;
        let wheel = if far { distant } else { near };
        let spin = Xf::axis(X, -roll);
        let [a, b] = self.spec.axles();
        add(wheel, nose.then(Xf::at(v3(0.0, self.spec.wheel, a))).then(spin));
        // The driven wheel of the motorcycle is wider.
        let wide = if kind == BIKE { 1.0 } else { 1.35 };
        add(wheel, xf.then(Xf::at(v3(0.0, self.spec.wheel, b))).then(spin).scaled(v3(wide, 1.0, 1.0)));
        if kind == BIKE {
            add(&self.crank[0], xf.then(Xf::at(HUB)).then(Xf::axis(X, -crank)));
            if !far {
                pair(|s| add(&self.crank[1], xf.then(Xf::at(pedal(crank, s) + X * (s * 0.02))).then(Xf::axis(X, -0.15))));
            }
        }
    }
}
/// How far the cranks turn while the machine rolls a distance.
pub fn pedalled(dist: f32, wheel: f32) -> f32 {
    dist / wheel / RATIO
}
pub fn upright(tilt: f32) -> Xf {
    Xf::axis(Z, tilt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars::{MOTO, SPECS};

    fn spec(kind: usize) -> Spec {
        if kind == BIKE { SPECS[BIKE] } else { SPECS[MOTO] }
    }
    fn run(kind: usize, steer: f32, throttle: f32, secs: f32) -> Car {
        let spec = spec(kind);
        let mut c = Car { kind, health: 100.0, ridden: true, ctrl: Controls { throttle, steer, ..Controls::default() }, ..Car::default() };
        let s = crate::phys::surface(1, 0.0);
        for _ in 0..(secs * 120.0) as u32 {
            c.balance(&spec, 1.0 / 120.0, 0.0, 0.0, &s);
        }
        c
    }
    #[test]
    fn two_wheelers_reach_their_pace_and_lean_into_turns() {
        for (kind, low, high) in [(BIKE, 6.0, 10.5), (MOTO, 40.0, 62.0)] {
            let v = run(kind, 0.0, 1.0, 40.0).speed();
            assert!((low..high).contains(&v), "{kind}: {v}");
        }
        let right = run(MOTO, 1.0, 0.4, 5.0);
        assert!(right.spin > 0.1 && right.tilt.y < -0.3, "{} {}", right.spin, right.tilt.y);
        assert!(run(MOTO, 0.0, 0.4, 5.0).spin.abs() < 1e-3);
    }
    #[test]
    fn an_empty_bike_stops_and_leans_on_its_stand() {
        let mut c = run(BIKE, 0.0, 1.0, 5.0);
        c.ridden = false;
        let s = crate::phys::surface(1, 0.0);
        for _ in 0..1200 {
            c.balance(&spec(BIKE), 1.0 / 120.0, 0.0, 0.0, &s);
        }
        assert!(c.vel.len() < 0.05 && (c.tilt.y - STAND).abs() < 0.02);
    }
}
