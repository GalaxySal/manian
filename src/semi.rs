//! The tractor unit's frame, the semi-trailers it pulls, and the joint between the two.
use crate::agents::Unit;
use crate::bikes::{guard, loft, pair, puck, rod};
use crate::cars::{self, CHROME, DARK, SPECS, Spec, WORN, smooth_normals};
use crate::lorry::{AMBER, RED, STEEL, ZINC, door, sheet, slab, tail_bar};
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, rgb, shade};
use crate::phys::{Car, G};
use crate::tex;
use std::rc::Rc;

const X: V3 = v3(1.0, 0.0, 0.0);
/// Middle of the fifth wheel on a tractor unit.
pub const FIFTH: V3 = v3(0.0, 1.2, 1.5);
/// The angle at which a trailer meets the cab.
const LOCK: f32 = 1.22;
/// Axles of a trailer about the middle one.
const AXLES: [f32; 3] = [-1.31, 0.0, 1.31];
/// How far the legs draw up, and where they stand behind the kingpin.
const LIFT: f32 = 0.42;
const LEGS: f32 = 2.55;
const WHITE: [u8; 4] = [228, 230, 228, 120];

pub fn is_trailer(kind: usize) -> bool {
    (cars::CURTAIN..=cars::LOWBED).contains(&kind)
}
/// The kingpin from the middle of a trailer.
fn pin(s: &Spec) -> f32 {
    s.over - s.l * 0.5
}
/// Height of the loading floor.
fn floor(kind: usize) -> f32 {
    if kind == cars::LOWBED { 0.9 } else { 1.27 }
}

/// What a trailer carries.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Freight {
    #[default]
    None,
    Pallets,
    Food,
    Milk,
    Water,
    Tractor,
    Digger,
}
const FREIGHT: [Freight; 7] = [Freight::None, Freight::Pallets, Freight::Food, Freight::Milk, Freight::Water, Freight::Tractor, Freight::Digger];
impl Freight {
    pub fn usual(kind: usize, seed: u32) -> Self {
        let odd = hash(seed ^ 0xF2E1).is_multiple_of(2);
        match kind {
            cars::CURTAIN => Self::Pallets,
            cars::REEFER => Self::Food,
            cars::TANKER if odd => Self::Milk,
            cars::TANKER => Self::Water,
            _ if odd => Self::Tractor,
            _ => Self::Digger,
        }
    }
    fn weight(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Pallets => 15000.0,
            Self::Food => 13500.0,
            Self::Milk | Self::Water => 17000.0,
            Self::Tractor => 2900.0,
            Self::Digger => 8200.0,
        }
    }
    pub fn name(self) -> [&'static str; 2] {
        match self {
            Self::None => ["Boş", "Empty"],
            Self::Pallets => ["Paletli yük", "Pallets"],
            Self::Food => ["Soğuk gıda", "Chilled food"],
            Self::Milk => ["Süt", "Milk"],
            Self::Water => ["İçme suyu", "Drinking water"],
            Self::Tractor => ["Traktör", "A tractor"],
            Self::Digger => ["Kepçe", "A digger"],
        }
    }
}

/// Everything about a trailer that a car does not have.
#[derive(Default)]
pub struct Tow {
    /// The tractor unit it hangs on, or nought.
    pub by: u32,
    pub hoses: bool,
    /// Whether the legs should be down, and how far down they are.
    pub down: bool,
    pub legs: f32,
    /// The driver is on the way to leaving it.
    pub parting: bool,
    pub goods: Freight,
    placed: V3,
    given: V3,
    /// Speed at which it last met the cab.
    pub knock: f32,
}
impl Tow {
    pub fn standing(goods: Freight) -> Box<Self> {
        Box::new(Self { down: true, legs: 1.0, goods, ..Self::default() })
    }
    pub fn behind(by: u32, goods: Freight) -> Box<Self> {
        Box::new(Self { by, hoses: true, goods, ..Self::default() })
    }
    /// Forgets where it stood, after being put somewhere else.
    #[cfg(feature = "probe")]
    pub fn moved(&mut self) {
        (self.placed, self.given) = (V3::default(), V3::default());
    }
    /// Coupled up, with the hoses on and the legs off the ground.
    pub fn ready(&self) -> bool {
        self.by != 0 && self.hoses && !self.down && self.legs < 0.3
    }
    pub fn words(&self) -> String {
        format!("{} {} {} {}", u8::from(self.by != 0), u8::from(self.hoses), u8::from(self.down), FREIGHT.iter().position(|f| *f == self.goods).unwrap_or(0))
    }
    pub fn read(v: &[f32], by: u32) -> Box<Self> {
        let on = |i: usize| v.at(i) > 0.5;
        Box::new(Self { by: if on(0) { by } else { 0 }, hoses: on(1), down: on(2), legs: v.at(2), goods: FREIGHT.at(v.at(3) as usize % FREIGHT.len()), ..Self::default() })
    }
    pub fn mass(&self, s: &Spec) -> f32 {
        s.mass + self.goods.weight()
    }
    /// What it does to the tractor unit: its weight, and how hard it holds back when it is not made ready.
    pub fn pull(&self, s: &Spec) -> [f32; 2] {
        // Without air the brakes stay on; legs on the ground scrape.
        [self.mass(s), if self.hoses { 0.0 } else { 3.4 } + if self.legs > 0.6 { 1.6 } else { 0.0 }]
    }
    /// Places the trailer behind the tractor unit after both have moved.
    pub fn trail(&mut self, t: &mut Car, ts: &Spec, c: &mut Car, cs: &Spec, w: &dyn Fn(V2) -> f32, grip: f32, dt: f32) {
        let (ahead, long) = (-pin(ts), ts.base);
        let (f, r) = (t.forward().xz(), t.right().xz());
        if self.given != V3::default() || self.placed != V3::default() {
            // Whatever pushed it since turns it about the pin, or is felt in the cab.
            let (push, hit) = ((t.pos - self.placed).xz(), (t.vel - self.given).xz());
            let share = self.mass(ts) / (self.mass(ts) + cs.mass);
            t.yaw -= push.dot(r) / ahead;
            t.spin -= hit.dot(r) / ahead;
            c.pos += (f * push.dot(f)).at(0.0);
            c.vel += (f * (hit.dot(f) * share)).at(0.0);
        }
        let hook = c.xf().point(FIFTH);
        let arm = (hook - c.pos).xz();
        let v = c.vel.xz() + v2(-arm.y, arm.x) * c.spin;
        // The wheels only roll forwards, so the nose turns after the hook; on a slippery road they lag.
        let cap = grip * G * 2.8 / long * dt;
        t.spin += (v.dot(r) / long - t.spin).clamp(-cap, cap);
        t.yaw = wrap_angle(t.yaw + t.spin * dt);
        let bend = wrap_angle(t.yaw - c.yaw);
        if bend.abs() > LOCK {
            t.yaw = wrap_angle(c.yaw + LOCK.copysign(bend));
            t.spin = c.spin;
            let back = c.speed();
            if back < 0.0 {
                self.knock = self.knock.max(-back);
                c.vel -= c.forward() * back;
                c.spin = 0.0;
            }
        }
        let (f, r) = (t.forward().xz(), t.right().xz());
        let axle = hook.xz() - f * long;
        let side = r * ts.track();
        let (a, b) = (w(axle - side), w(axle + side));
        let low = (a + b) * 0.5;
        let nose = hook.y - FIFTH.y;
        let mid = hook.xz() - f * ahead;
        t.pos = mid.at(lerp(nose, low, ahead / long));
        t.pitch = ((nose - low) / long).atan();
        t.roll = lerp(t.roll, ((b - a) * 0.5 / ts.track()).atan(), (dt * 14.0).min(1.0));
        t.tilt.y = lerp(t.tilt.y, (-t.spin * v.dot(f) * 0.009).clamp(-0.05, 0.05), (dt * 5.0).min(1.0));
        t.vel = (f * v.dot(f) - r * (t.spin * ahead)).at(c.vel.y);
        t.roll_angle = wrap_angle(t.roll_angle + v.dot(f) / ts.wheel * dt);
        (t.lights, t.braking) = (c.lights && self.hoses, c.braking && self.hoses);
        (self.placed, self.given) = (t.pos, t.vel);
        self.work(dt);
    }
    /// A trailer on its legs, which only moves when something runs into it.
    pub fn rest(&mut self, t: &mut Car, ts: &Spec, w: &dyn Fn(V2) -> f32, dt: f32) {
        self.work(dt);
        (self.placed, self.given) = (V3::default(), V3::default());
        let v = t.vel.xz();
        let speed = v.len();
        let left = approach(speed, 0.0, dt * 6.0);
        t.vel = if speed > 0.01 { (v * (left / speed)).at(0.0) } else { V3::default() };
        t.spin = approach(t.spin, 0.0, dt * 2.0);
        t.pos += t.vel * dt;
        t.yaw = wrap_angle(t.yaw + t.spin * dt);
        self.stand(t, ts, w);
    }
    /// Sets a trailer level with the ground under its pin and its wheels.
    pub fn stand(&self, t: &mut Car, ts: &Spec, w: &dyn Fn(V2) -> f32) {
        let (f, r) = (t.forward().xz(), t.right().xz());
        let (nose, axle) = (t.pos.xz() - f * pin(ts), t.pos.xz() - f * (pin(ts) + ts.base));
        let side = r * ts.track();
        let (a, b, n) = (w(axle - side), w(axle + side), w(nose - f * LEGS));
        let low = (a + b) * 0.5;
        let slope = (n - low) / (ts.base - LEGS);
        (t.pitch, t.roll) = (slope.atan(), ((b - a) * 0.5 / ts.track()).atan());
        t.pos.y = low + slope * (pin(ts) + ts.base);
        (t.lights, t.braking, t.tilt) = (false, false, V2::default());
    }
    fn work(&mut self, dt: f32) {
        self.legs = approach(self.legs, f32::from(self.down), dt / 2.6);
    }
}
/// Where the pin of a trailer stands seen from a tractor unit, and the angle between them.
pub fn offset(c: &Car, t: &Car, ts: &Spec) -> (V3, f32) {
    (c.xf().inv_point(t.xf().point(v3(0.0, FIFTH.y, pin(ts)))), wrap_angle(t.yaw - c.yaw))
}
/// Whether the frame of a tractor unit is on its way under the nose of a trailer.
pub fn slips_under(c: &Car, t: &Car, ts: &Spec) -> bool {
    let (k, bend) = offset(c, t, ts);
    bend.abs() < 0.7 && k.x.abs() < 0.95 && (0.2..9.0).contains(&k.z)
}
/// Whether two vehicles hang together, or are on the way to it, so that they never crash into each other.
pub fn joined(a: &Unit, b: &Unit) -> bool {
    let pair = |c: &Unit, t: &Unit| {
        let (Some(w), Some(s)) = (&t.tow, SPECS.get(t.car.kind)) else { return false };
        w.by != 0 && w.by == c.car.id || c.car.kind == cars::RIG && slips_under(&c.car, &t.car, s)
    };
    pair(a, b) || pair(b, a)
}
/// The middle of a trailer whose pin is over the fifth wheel of a unit standing here.
pub fn behind(pos: V2, yaw: f32, ts: &Spec) -> V2 {
    pos - heading(yaw).xz() * (FIFTH.z - pin(ts))
}
/// Frame, tanks, fifth wheel, guards and fairings of the tractor unit.
pub fn chassis(m: &mut Mesh, s: &Spec, fine: bool) {
    let (front, end) = (s.cab_end() - 0.6, s.l * 0.5);
    let axle = s.axles()[1];
    pair(|x| slab(m, tex::FLAT, v3(x * 0.42 - 0.045, 0.78, front), v3(x * 0.42 + 0.045, 1.04, end - 0.06), STEEL));
    tail_bar(m, s);
    // The fifth wheel: a greased plate with a slot open to the rear, tipped back a little.
    let tip = Xf { t: FIFTH - UP * 0.05, ..Xf::axis(X, -0.06) };
    let grease = [44, 42, 40, 200];
    let n = if fine { 14 } else { 6 };
    let ring = |k: i32, r: f32| {
        let (sn, cs) = lerp(PI * 0.6, TAU + PI * 0.4, k as f32 / n as f32).sin_cos();
        v3(cs * r, 0.05, sn * r)
    };
    for k in 0..n {
        let q = [ring(k, 0.09), ring(k + 1, 0.09), ring(k + 1, 0.47), ring(k, 0.47)];
        m.quad(tex::FLAT, [q[3], q[2], q[1], q[0]].map(|p| tip.point(p)), [[0.0; 2]; 4], grease);
        m.quad(tex::FLAT, q.map(|p| tip.point(p - UP * 0.07)), [[0.0; 2]; 4], grease);
        let d = UP * 0.07;
        m.quad(tex::FLAT, [q[3] - d, q[2] - d, q[2], q[3]].map(|p| tip.point(p)), [[0.0; 2]; 4], grease);
    }
    pair(|x| slab(m, tex::FLAT, v3(x * 0.36 - 0.07, 1.0, FIFTH.z - 0.2), v3(x * 0.36 + 0.07, 1.12, FIFTH.z + 0.2), STEEL));
    // Fuel tank on one side, air tanks and battery box on the other, behind skirts in the colour of the cab.
    let (a, b) = (s.axles()[0] + s.wheel + 0.18, axle - s.wheel - 0.2);
    let mid = (a + b) * 0.5;
    loft(m, &[(v3(-0.88, 0.74, a), 0.02, 0.02, 4.0), (v3(-0.88, 0.74, a + 0.01), 0.31, 0.29, 4.0), (v3(-0.88, 0.74, b - 0.01), 0.31, 0.29, 4.0), (v3(-0.88, 0.74, b), 0.02, 0.02, 4.0)], 20, ZINC);
    slab(m, tex::FLAT, v3(0.6, 0.48, a), v3(1.16, 1.0, mid - 0.05), DARK);
    pair(|x| slab(m, tex::FLAT, v3(x * 1.215 - 0.02, 0.4, a - 0.1), v3(x * 1.215 + 0.02, 0.84, b + 0.1), PAINT));
    for k in [0.8f32, 0.6] {
        loft(
            m,
            &[
                (v3(k * 1.15, 0.72, mid + 0.02), 0.01, 0.01, 2.0),
                (v3(k * 1.15, 0.72, mid + 0.04), 0.13, 0.13, 2.0),
                (v3(k * 1.15, 0.72, b - 0.06), 0.13, 0.13, 2.0),
                (v3(k * 1.15, 0.72, b - 0.04), 0.01, 0.01, 2.0),
            ],
            12,
            STEEL,
        );
    }
    // Catwalk behind the cab.
    slab(m, tex::METAL, v3(-0.52, 1.04, s.cab_end() + 0.1), v3(0.52, 1.07, s.cab_end() + 1.35), [118, 120, 122, 90]);
    // Fairings that carry the lines of the cab back towards the trailer.
    let roof = s.h + 0.02;
    pair(|x| {
        let (e, z) = (s.w * 0.5 * 0.955, s.cab_end() - 0.06);
        let q = [v3(x * e, 1.15, z), v3(x * (e + 0.01), 1.15, z + 0.42), v3(x * e, roof + 0.28, z + 0.42), v3(x * (e - 0.05), roof + 0.1, z)];
        sheet(m, tex::FLAT, if x > 0.0 { [q[1], q[0], q[3], q[2]] } else { q }, PAINT);
    });
    let (z0, z1) = (s.along_roof(0.12), s.cab_end() + 0.3);
    let wing = |k: f32| (lerp(z0, z1, k), roof - 0.03 + 0.42 * smooth(0.0, 1.0, k));
    let steps = if fine { 8 } else { 3 };
    for i in 0..steps {
        let ((za, ya), (zb, yb)) = (wing(i as f32 / steps as f32), wing((i + 1) as f32 / steps as f32));
        let x = s.w * 0.5 * 0.86;
        sheet(m, tex::FLAT, [v3(-x, ya, za), v3(x, ya, za), v3(x, yb, zb), v3(-x, yb, zb)], PAINT);
        pair(|e| {
            let q = [v3(e * x, roof - 0.08, za), v3(e * x, roof - 0.08, zb), v3(e * x, yb, zb), v3(e * x, ya, za)];
            sheet(m, tex::FLAT, if e > 0.0 { [q[1], q[0], q[3], q[2]] } else { q }, PAINT);
        });
    }
    // Guards over the driven wheels, in three pieces each.
    pair(|x| guard(m, v3(x * (s.track() - 0.12), s.wheel, axle), s.wheel + 0.09, 0.31, -1.5, 1.35, DARK));
    if !fine {
        return;
    }
    pair(|x| slab(m, tex::FLAT, v3(x * 0.9 - 0.28, 0.22, axle + s.wheel + 0.13), v3(x * 0.9 + 0.28, 0.7, axle + s.wheel + 0.145), DARK));
    m.tube(
        tex::FLAT,
        &[(v3(-s.track(), s.wheel, axle), 0.07), (v3(-0.18, s.wheel, axle), 0.09), (v3(0.0, s.wheel, axle), 0.24), (v3(0.18, s.wheel, axle), 0.09), (v3(s.track(), s.wheel, axle), 0.07)],
        10,
        STEEL,
        false,
    );
    m.tube(tex::FLAT, &[(v3(0.0, 0.76, front), 0.055), (v3(0.0, s.wheel + 0.04, axle - 0.2), 0.055)], 8, ZINC, false);
    pair(|x| {
        // Air bags instead of leaf springs.
        puck_up(m, v3(x * 0.42, 0.62, axle + 0.42), 0.13, 0.2, DARK);
        puck_up(m, v3(x * 0.42, 0.62, axle - 0.42), 0.13, 0.2, DARK);
        // Steps up to the cab, and a rail beside the door.
        for k in 0..3 {
            let y = 0.5 + k as f32 * 0.36;
            slab(m, tex::METAL, v3(x * (1.2 - k as f32 * 0.02) - 0.05, y, s.z(0.42)), v3(x * (1.2 - k as f32 * 0.02) + 0.05, y + 0.03, s.z(0.78)), CHROME);
        }
        rod(m, &[v3(x * 1.2, 1.3, s.cab_end() - 0.12), v3(x * 1.27, 1.35, s.cab_end() - 0.12), v3(x * 1.27, 2.3, s.cab_end() - 0.12), v3(x * 1.2, 2.35, s.cab_end() - 0.12)], 0.014, 7, CHROME);
        // Horns and working lamps on the roof.
        loft(
            m,
            &[
                (v3(x * 0.55, roof + 0.09, s.along_roof(0.1) - 0.2), 0.06, 0.06, 2.0),
                (v3(x * 0.55, roof + 0.09, s.along_roof(0.1)), 0.022, 0.022, 2.0),
                (v3(x * 0.55, roof + 0.09, s.along_roof(0.1) + 0.2), 0.02, 0.02, 2.0),
            ],
            12,
            CHROME,
        );
    });
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 0.45;
        slab(m, tex::FLAT, v3(x - 0.06, s.h - 0.02, s.along_roof(0.0) + 0.06), v3(x + 0.06, s.h + 0.035, s.along_roof(0.0) + 0.12), AMBER);
    }
    // The stand the hoses hang from, and their sockets.
    let z = s.cab_end() + 0.12;
    rod(m, &[v3(-0.35, 1.05, z), v3(-0.35, 2.25, z), v3(0.35, 2.25, z), v3(0.35, 1.05, z)], 0.022, 7, STEEL);
    for (x, col) in LINES {
        puck(m, v3(x, 1.5, z + 0.03), 0.035, 0.03, 10, col);
    }
}
fn puck_up(m: &mut Mesh, at: V3, r: f32, tall: f32, col: [u8; 4]) {
    m.tube(tex::FLAT, &[(at - UP * tall * 0.5, r * 0.8), (at - UP * tall * 0.2, r), (at + UP * tall * 0.2, r), (at + UP * tall * 0.5, r * 0.8)], 12, col, true);
}
/// Air for the brakes in red and yellow, and the cable of the lamps.
const LINES: [(f32, [u8; 4]); 3] = [(-0.16, [170, 26, 22, 120]), (0.0, [24, 24, 26, 90]), (0.16, [206, 160, 26, 120])];

/// A curved wall of boards or cloth between two heights along one side.
fn flank(m: &mut Mesh, mat: usize, x: f32, [y0, y1]: [f32; 2], [z0, z1]: [f32; 2], (n, swell): (i32, f32), col: [u8; 4]) {
    let side = x.signum();
    for i in 0..n {
        let p = |i: i32, y: f32| {
            let k = i as f32 / n as f32;
            v3(x + side * ((k * n as f32 * 0.5 * PI).sin().abs() * swell), y, lerp(z0, z1, k))
        };
        let q = [p(i + 1, y0), p(i, y0), p(i, y1), p(i + 1, y1)];
        let q = if side > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
        let (w, h) = ((z1 - z0) / n as f32, y1 - y0);
        m.quad(mat, q, [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]], col);
    }
}
/// Beams, axles, guards and lamps that every trailer has.
fn under(m: &mut Mesh, kind: usize, s: &Spec, fine: bool) {
    let (nose, end, w) = (-s.l * 0.5, s.l * 0.5, s.w * 0.5);
    let bogie = pin(s) + s.base;
    let top = floor(kind) - 0.1;
    let low = kind == cars::LOWBED;
    if !low {
        pair(|x| {
            slab(m, tex::FLAT, v3(x * 0.5 - 0.05, top - 0.14, nose + 0.2), v3(x * 0.5 + 0.05, top, nose + 3.0), STEEL);
            slab(m, tex::FLAT, v3(x * 0.5 - 0.05, top - 0.36, nose + 3.0), v3(x * 0.5 + 0.05, top, end - 0.15), STEEL);
        });
        slab(m, tex::FLAT, v3(-w * 0.9, top - 0.02, nose + 0.05), v3(w * 0.9, top, nose + 2.6), STEEL);
    }
    tail_bar(m, s);
    let r = s.wheel;
    for d in AXLES {
        let z = bogie + d;
        m.tube(tex::FLAT, &[(v3(-s.track(), r, z), 0.065), (v3(s.track(), r, z), 0.065)], if fine { 10 } else { 5 }, STEEL, false);
        if !fine {
            continue;
        }
        pair(|x| {
            slab(m, tex::FLAT, v3(x * 0.5 - 0.05, r + 0.02, z - 0.42), v3(x * 0.5 + 0.05, r + 0.1, z + 0.12), STEEL);
            puck_up(m, v3(x * 0.5, r + 0.2, z + 0.16), 0.12, 0.2, DARK);
            guard(m, v3(x * (s.track() - 0.02), r, z), r + 0.07, 0.19, -0.75, 0.75, DARK);
        });
    }
    if low {
        return;
    }
    // Rails that keep cyclists out from between the legs and the wheels.
    let (a, b) = (pin(s) + LEGS + 0.5, bogie + AXLES[0] - r - 0.2);
    pair(|x| {
        for y in [0.56, 0.84] {
            slab(m, tex::FLAT, v3(x * (w - 0.05) - 0.018, y, a), v3(x * (w - 0.05) + 0.018, y + 0.1, b), ZINC);
        }
        for k in 0..4 {
            let z = lerp(a + 0.1, b - 0.1, k as f32 / 3.0);
            slab(m, tex::FLAT, v3(x * (w - 0.09) - 0.02, 0.54, z - 0.03), v3(x * (w - 0.09) + 0.02, top, z + 0.03), STEEL);
        }
        slab(m, tex::FLAT, v3(x * 0.9 - 0.3, 0.2, bogie + AXLES[2] + r + 0.1), v3(x * 0.9 + 0.3, 0.75, bogie + AXLES[2] + r + 0.115), DARK);
    });
    // A spare wheel's cradle and a box for the straps.
    slab(m, tex::FLAT, v3(-0.95, 0.5, a + 0.3), v3(-0.45, 0.86, a + 1.3), DARK);
}
/// Strips that light up in a headlamp along the lower edge.
fn tape(m: &mut Mesh, s: &Spec, y: f32) {
    let w = s.w * 0.5 + 0.004;
    let n = (s.l / 1.5) as i32;
    pair(|x| {
        for i in 0..n {
            let z = lerp(-s.l * 0.5 + 0.4, s.l * 0.5 - 0.4, (i as f32 + 0.5) / n as f32);
            slab(m, tex::FLAT, v3(x * w - 0.004, y, z - 0.3), v3(x * w + 0.004, y + 0.05, z + 0.3), [226, 206, 90, 200]);
        }
    });
}
fn curtain(m: &mut Mesh, s: &Spec, fine: bool) {
    let (a, b, w) = (-s.l * 0.5, s.l * 0.5, s.w * 0.5);
    let (lo, hi) = (floor(cars::CURTAIN), s.h);
    slab(m, tex::WOOD, v3(-w + 0.02, lo - 0.05, a), v3(w - 0.02, lo, b), [150, 122, 88, 40]);
    pair(|x| slab(m, tex::FLAT, v3(x * (w - 0.03) - 0.03, lo - 0.16, a), v3(x * (w - 0.03) + 0.03, lo + 0.02, b), STEEL));
    slab(m, tex::FLAT, v3(-w, lo - 0.1, a), v3(w, hi, a + 0.06), WHITE);
    slab(m, tex::FABRIC, v3(-w + 0.02, hi - 0.05, a), v3(w - 0.02, hi, b), [214, 214, 208, 60]);
    pair(|x| {
        // Rail, corner posts, and the curtain bellying a little between the stakes.
        slab(m, tex::FLAT, v3(x * (w - 0.03) - 0.03, hi - 0.14, a), v3(x * (w - 0.03) + 0.035, hi + 0.01, b), ZINC);
        for z in [a + 0.05, b - 0.05] {
            slab(m, tex::FLAT, v3(x * (w - 0.03) - 0.05, lo - 0.1, z - 0.05), v3(x * (w - 0.03) + 0.033, hi, z + 0.05), ZINC);
        }
        flank(m, tex::FABRIC, x * (w + 0.002), [lo + 0.02, hi - 0.13], [a + 0.1, b - 0.1], if fine { (34, 0.012) } else { (4, 0.0) }, PAINT);
        if fine {
            for i in 0..18 {
                let z = lerp(a + 0.5, b - 0.5, i as f32 / 17.0);
                slab(m, tex::FLAT, v3(x * (w + 0.018) - 0.004, lo - 0.12, z - 0.022), v3(x * (w + 0.018) + 0.004, lo + 0.34, z + 0.022), [34, 34, 38, 50]);
                slab(m, tex::FLAT, v3(x * (w + 0.018) - 0.014, lo + 0.05, z - 0.03), v3(x * (w + 0.018) + 0.014, lo + 0.16, z + 0.03), CHROME);
            }
        }
    });
    doors(m, s, lo - 0.02, hi - 0.06, WHITE, fine);
    tape(m, s, lo - 0.09);
}
fn doors(m: &mut Mesh, s: &Spec, lo: f32, hi: f32, col: [u8; 4], fine: bool) {
    let (w, b) = (s.w * 0.5, s.l * 0.5);
    pair(|x| m.append(&door(w - 0.03, hi - lo, -x, col, 0.04, fine), Xf::at(v3(x * (w - 0.03), lo, b - 0.012)), None));
    slab(m, tex::FLAT, v3(-w, hi, b - 0.06), v3(w, hi + 0.07, b), ZINC);
    pair(|x| slab(m, tex::FLAT, v3(x * (w - 0.12) - 0.07, hi + 0.01, b - 0.002), v3(x * (w - 0.12) + 0.07, hi + 0.055, b + 0.012), RED));
}
fn reefer(m: &mut Mesh, s: &Spec, fine: bool) {
    let (a, b, w) = (-s.l * 0.5, s.l * 0.5, s.w * 0.5);
    let (lo, hi) = (floor(cars::REEFER) - 0.1, s.h);
    slab(m, tex::FLAT, v3(-w, lo, a), v3(w, hi, b - 0.03), WHITE);
    pair(|x| {
        for y in [lo - 0.02, hi - 0.08] {
            slab(m, tex::FLAT, v3(x * w - 0.01, y, a - 0.005), v3(x * w + 0.014, y + 0.1, b), ZINC);
        }
        slab(m, tex::FLAT, v3(x * w - 0.01, lo + 0.14, a + 0.1), v3(x * w + 0.007, lo + 0.34, b - 0.1), PAINT);
        for z in [a, b - 0.05] {
            slab(m, tex::FLAT, v3(x * w - 0.02, lo, z - 0.006), v3(x * w + 0.014, hi, z + 0.05), ZINC);
        }
        if fine {
            for i in 1..11 {
                let z = lerp(a, b, i as f32 / 11.0);
                slab(m, tex::FLAT, v3(x * w - 0.01, lo + 0.36, z - 0.006), v3(x * w + 0.004, hi - 0.08, z + 0.006), [196, 199, 198, 120]);
            }
        }
    });
    // The cooling unit on the front wall.
    slab(m, tex::FLAT, v3(-0.98, hi - 1.62, a - 0.4), v3(0.98, hi - 0.12, a), [238, 239, 236, 140]);
    slab(m, tex::FLAT, v3(-0.86, hi - 0.86, a - 0.412), v3(0.86, hi - 0.26, a - 0.398), DARK);
    if fine {
        for i in 0..9 {
            slab(m, tex::FLAT, v3(-0.85, hi - 0.83 + i as f32 * 0.062, a - 0.425), v3(0.85, hi - 0.815 + i as f32 * 0.062, a - 0.408), ZINC);
        }
        slab(m, tex::FLAT, v3(-0.98, hi - 1.06, a - 0.408), v3(0.98, hi - 0.96, a - 0.398), PAINT);
        slab(m, tex::FLAT, v3(0.3, hi - 1.5, a - 0.408), v3(0.84, hi - 1.16, a - 0.398), [40, 44, 48, 180]);
        slab(m, tex::FLAT, v3(0.38, hi - 1.36, a - 0.412), v3(0.62, hi - 1.24, a - 0.4), rgb(0.35, 0.8, 0.42, 1.0));
    }
    // Its own fuel tank under the floor.
    let z = pin(s) + LEGS + 1.1;
    loft(
        m,
        &[(v3(0.62, 0.72, z - 0.5), 0.02, 0.02, 3.0), (v3(0.62, 0.72, z - 0.49), 0.22, 0.2, 3.0), (v3(0.62, 0.72, z + 0.49), 0.22, 0.2, 3.0), (v3(0.62, 0.72, z + 0.5), 0.02, 0.02, 3.0)],
        14,
        ZINC,
    );
    doors(m, s, lo + 0.02, hi - 0.07, WHITE, fine);
    tape(m, s, lo + 0.02);
}
fn tanker(m: &mut Mesh, s: &Spec, fine: bool) {
    let (a, b) = (-s.l * 0.5 + 0.1, s.l * 0.5 - 0.35);
    let (rx, ry) = (1.17, 0.98);
    let y = s.h - 0.24 - ry;
    let shine = [206, 210, 214, 246];
    let ring = |z: f32, k: f32| (v3(0.0, y - (z - a) * 0.008, z), rx * k, ry * k, 2.35);
    let n = if fine { 40 } else { 16 };
    loft(
        m,
        &[
            ring(a, 0.02),
            ring(a + 0.02, 0.42),
            ring(a + 0.09, 0.72),
            ring(a + 0.2, 0.92),
            ring(a + 0.34, 0.985),
            ring(a + 0.46, 1.0),
            ring(b - 0.46, 1.0),
            ring(b - 0.34, 0.985),
            ring(b - 0.2, 0.92),
            ring(b - 0.09, 0.72),
            ring(b - 0.02, 0.42),
            ring(b, 0.02),
        ],
        n,
        shine,
    );
    // Hoops, with the colour of the firm on two of them.
    for i in 0..=8 {
        let z = lerp(a + 0.5, b - 0.5, i as f32 / 8.0);
        let wide = if i % 7 == 1 { 0.12 } else { 0.025 };
        let col = if i % 7 == 1 { PAINT } else { shade(shine, 0.82) };
        loft(m, &[ring(z - wide, 1.0), ring(z - wide, 1.012), ring(z + wide, 1.012), ring(z + wide, 1.0)], n, col);
    }
    // Saddles down to the beams.
    for z in [a + 1.2, a + 4.4, b - 5.2, b - 2.6, b - 0.8] {
        pair(|x| slab(m, tex::FLAT, v3(x * 0.55 - 0.05, 1.1, z - 0.1), v3(x * 0.55 + 0.05, y - ry * 0.78, z + 0.1), STEEL));
    }
    let top = s.h - 0.23;
    slab(m, tex::METAL, v3(-0.42, top, a + 1.0), v3(0.02, top + 0.03, b - 0.7), [150, 152, 154, 110]);
    if fine {
        for i in 0..4 {
            let z = lerp(a + 1.9, b - 1.9, i as f32 / 3.0);
            puck_up(m, v3(0.32, top + 0.07, z), 0.25, 0.16, ZINC);
            puck_up(m, v3(0.32, top + 0.17, z), 0.2, 0.06, WORN);
        }
        // Rail beside the walkway and the ladder up to it.
        let rail = |h: f32| [v3(-0.46, top + h, a + 1.0), v3(-0.46, top + h, b - 0.7)];
        rod(m, &rail(0.2), 0.014, 6, CHROME);
        for i in 0..7 {
            let z = lerp(a + 1.0, b - 0.7, i as f32 / 6.0);
            rod(m, &[v3(-0.46, top - 0.02, z), v3(-0.46, top + 0.2, z)], 0.012, 6, CHROME);
        }
        for x in [-0.5, -0.12] {
            rod(m, &[v3(x, 0.75, b + 0.1), v3(x, y, b + 0.16), v3(x, top + 0.12, b - 0.1), v3(x, top + 0.12, b - 0.6)], 0.016, 7, CHROME);
        }
        for i in 0..8 {
            let h = 0.9 + i as f32 * 0.31;
            let z = b + if h < y { lerp(0.1, 0.16, (h - 0.75) / (y - 0.75)) } else { lerp(0.16, -0.1, (h - y) / (top + 0.12 - y)) };
            rod(m, &[v3(-0.5, h, z), v3(-0.12, h, z)], 0.012, 6, CHROME);
        }
        // Valves in their cabinet, and tubes for the hoses along both sides.
        slab(m, tex::FLAT, v3(0.3, 0.75, b - 0.1), v3(1.0, 1.35, b + 0.25), ZINC);
        for x in [0.48, 0.8] {
            m.tube(tex::FLAT, &[(v3(x, 0.98, b + 0.25), 0.07), (v3(x, 0.98, b + 0.3), 0.07), (v3(x, 0.98, b + 0.3), 0.09), (v3(x, 0.98, b + 0.33), 0.09)], 12, CHROME, true);
        }
    }
    pair(|x| loft(m, &[(v3(x * 1.0, 1.02, a + 4.0), 0.1, 0.1, 2.0), (v3(x * 1.0, 1.02, b - 4.6), 0.1, 0.1, 2.0)], 10, ZINC));
    tape(m, s, 1.0);
}
fn lowbed(m: &mut Mesh, s: &Spec, fine: bool) {
    let (a, b, w) = (-s.l * 0.5, s.l * 0.5, s.w * 0.5);
    let y = floor(cars::LOWBED);
    let neck = a + 3.5;
    // The neck rises over the frame of the tractor unit, then drops to a deck near the ground.
    let line = [(a, 1.3, 0.16), (a + 2.75, 1.3, 0.26), (neck, y, 0.3), (b - 0.9, y, 0.34)];
    for p in line.windows(2) {
        let ((z0, y0, d0), (z1, y1, d1)) = (p.at(0), p.at(1));
        for x in [-0.95f32, -0.4, 0.4, 0.95] {
            let c = |side: f32, up: bool, end: bool| {
                let (z, top, deep) = if end { (z1, y1, d1) } else { (z0, y0, d0) };
                v3(x + side * 0.06, if up { top } else { top - deep }, z)
            };
            for side in [-1.0f32, 1.0] {
                let q = [c(side, false, true), c(side, false, false), c(side, true, false), c(side, true, true)];
                m.quad(tex::FLAT, if side > 0.0 { q } else { [q[1], q[0], q[3], q[2]] }, [[0.0; 2]; 4], PAINT);
            }
            m.quad(tex::FLAT, [c(-1.0, false, false), c(1.0, false, false), c(1.0, false, true), c(-1.0, false, true)], [[0.0; 2]; 4], PAINT);
        }
        let q = [v3(-w + 0.02, y1, z1), v3(w - 0.02, y1, z1), v3(w - 0.02, y0, z0), v3(-w + 0.02, y0, z0)];
        let long = z1 - z0;
        let mat = if z0 >= neck { tex::WOOD } else { tex::METAL };
        m.quad(mat, q, [[0.0, long], [w * 2.0, long], [w * 2.0, 0.0], [0.0, 0.0]], if z0 >= neck { [138, 108, 74, 30] } else { [122, 124, 126, 90] });
        m.quad(tex::FLAT, [q[3], q[2], q[1], q[0]].map(|p| p - UP * 0.05), [[0.0; 2]; 4], STEEL);
        pair(|x| {
            let e = |p: V3| v3(x * w, p.y, p.z);
            let q = [e(q[1]) - UP * 0.12, e(q[2]) - UP * 0.12, e(q[2]) + UP * 0.02, e(q[1]) + UP * 0.02];
            sheet(m, tex::FLAT, if x > 0.0 { q } else { [q[1], q[0], q[3], q[2]] }, PAINT);
        });
    }
    slab(m, tex::FLAT, v3(-w, 1.02, a), v3(w, 1.32, a + 0.08), PAINT);
    // Slope over the last wheel, and the ramps folded up behind it.
    let q = [v3(-w + 0.02, 0.62, b - 0.06), v3(w - 0.02, 0.62, b - 0.06), v3(w - 0.02, y, b - 0.9), v3(-w + 0.02, y, b - 0.9)];
    m.quad(tex::METAL, q, [[0.0, 1.0], [2.4, 1.0], [2.4, 0.0], [0.0, 0.0]], [122, 124, 126, 90]);
    pair(|x| {
        let lean = Xf { t: v3(x * 0.78, 0.82, b - 0.1), ..Xf::axis(X, 0.13) };
        for k in [-0.3, 0.3] {
            m.boxed(tex::FLAT, lean.then(Xf::at(v3(k, 0.82, 0.0))), v3(0.03, 0.82, 0.05), 1.0, PAINT);
        }
        for i in 0..if fine { 11 } else { 4 } {
            let k = i as f32 / if fine { 10.0 } else { 3.0 };
            m.boxed(tex::FLAT, lean.then(Xf::at(v3(0.0, 0.04 + k * 1.56, 0.0))), v3(0.3, 0.018, 0.035), 1.0, STEEL);
        }
    });
    if fine {
        // Rings to chain a machine to.
        for i in 0..6 {
            let z = lerp(neck + 0.3, b - 1.6, i as f32 / 5.0);
            pair(|x| {
                rod(
                    m,
                    &[v3(x * (w + 0.005), y - 0.02, z - 0.07), v3(x * (w + 0.06), y - 0.09, z - 0.05), v3(x * (w + 0.06), y - 0.09, z + 0.05), v3(x * (w + 0.005), y - 0.02, z + 0.07)],
                    0.013,
                    6,
                    ZINC,
                )
            });
        }
    }
    pair(|x| slab(m, tex::FLAT, v3(x * (w - 0.12) - 0.1, 0.96, b - 0.2), v3(x * (w - 0.12) + 0.1, 1.2, b - 0.18), [222, 120, 24, 200]));
    tape(m, s, y - 0.11);
}
/// One wheel of a trailer: a wide single tyre on a steel disc.
fn wheel(r: f32, fine: bool) -> Mesh {
    let mut m = Mesh::default();
    let n = if fine { 26 } else { 10 };
    let h = 0.19;
    let ring = |x: f32, k: f32| (X * (x * h), r * k);
    m.tube(
        tex::FLAT,
        &[ring(-0.8, 0.56), ring(-1.0, 0.72), ring(-0.98, 0.9), ring(-0.8, 0.985), ring(-0.4, 1.0), ring(0.4, 1.0), ring(0.8, 0.985), ring(0.98, 0.9), ring(1.0, 0.72), ring(0.8, 0.56)],
        n,
        cars::TYRE,
        false,
    );
    m.tube(tex::FLAT, &[ring(0.82, 0.58), ring(0.7, 0.54), ring(0.3, 0.5), ring(-0.1, 0.42), ring(-0.05, 0.24), ring(0.55, 0.22), ring(0.62, 0.17), ring(0.64, 0.0)], n, [186, 189, 192, 190], false);
    if fine {
        for i in 0..10 {
            let (sn, cs) = (i as f32 / 10.0 * TAU).sin_cos();
            puck(&mut m, v3(0.0, sn * r * 0.32, cs * r * 0.32), 0.017, 0.03, 6, DARK);
        }
    }
    smooth_normals(&m, 0.75)
}

type Shape = (Spec, (Mesh, Mesh), (Mesh, Mesh), [Mesh; 2], [Mesh; 2], [Mesh; 2], [Mesh; 3]);
pub fn shape(kind: usize, s: &Spec) -> Shape {
    let body = |fine: bool| {
        let mut m = Mesh::default();
        under(&mut m, kind, s, fine);
        match kind {
            cars::CURTAIN => curtain(&mut m, s, fine),
            cars::REEFER => reefer(&mut m, s, fine),
            cars::TANKER => tanker(&mut m, s, fine),
            _ => lowbed(&mut m, s, fine),
        }
        smooth_normals(&m, 0.8)
    };
    let (near, mut far) = (body(true), body(false));
    let wheels = [true, false].map(|f| wheel(s.wheel, f));
    for d in AXLES {
        pair(|x| far.append(&wheels[1], Xf::yaw(if x > 0.0 { 0.0 } else { PI }, v3(x * s.track(), s.wheel, pin(s) + s.base + d)), None));
    }
    let mut back = Mesh::default();
    crate::lorry::tail_lamps(&mut back, s);
    (*s, (near, Mesh::default()), (far, Mesh::default()), [Mesh::default(), back], Default::default(), wheels, Default::default())
}
/// Hands over the six wheels of a trailer in place.
pub fn wheels(s: &Spec, c: &Car, xf: Xf, wheel: &Shared, add: &mut dyn FnMut(&Shared, Xf)) {
    for d in AXLES {
        pair(|x| {
            let at = Xf::yaw(if x > 0.0 { 0.0 } else { PI }, v3(x * s.track(), s.wheel, pin(s) + s.base + d));
            add(wheel, xf.then(at).then(Xf::axis(X, -c.roll_angle * x)));
        });
    }
}
/// Both legs with their feet on the ground.
fn legs(s: &Spec, kind: usize) -> Mesh {
    let mut m = Mesh::default();
    let (z, top) = (pin(s) + LEGS, floor(kind).max(1.2) - 0.15);
    pair(|x| {
        slab(&mut m, tex::FLAT, v3(x * 0.72 - 0.05, 0.06, z - 0.05), v3(x * 0.72 + 0.05, top - 0.12, z + 0.05), WORN);
        slab(&mut m, tex::FLAT, v3(x * 0.72 - 0.14, 0.0, z - 0.14), v3(x * 0.72 + 0.14, 0.05, z + 0.14), STEEL);
        slab(&mut m, tex::FLAT, v3(x * 0.72 - 0.03, 0.05, z - 0.1), v3(x * 0.72 + 0.03, 0.14, z + 0.1), STEEL);
    });
    m
}
/// What the legs slide in, with the crank that winds them.
fn sleeves(s: &Spec, kind: usize) -> Mesh {
    let mut m = Mesh::default();
    let (z, top) = (pin(s) + LEGS, floor(kind).max(1.2) - 0.1);
    pair(|x| slab(&mut m, tex::FLAT, v3(x * 0.72 - 0.075, 0.56, z - 0.075), v3(x * 0.72 + 0.075, top, z + 0.075), STEEL));
    rod(&mut m, &[v3(-0.95, 0.95, z), v3(0.72, 0.95, z)], 0.02, 7, STEEL);
    rod(&mut m, &[v3(-0.95, 0.95, z), v3(-1.0, 0.95, z), v3(-1.0, 0.72, z), v3(-1.12, 0.72, z)], 0.014, 7, ZINC);
    m
}
/// A tracked digger with its arm folded for the road, standing at the origin.
fn digger() -> Mesh {
    let mut m = Mesh::default();
    let yellow = [222, 158, 30, 170];
    pair(|x| {
        let c = x * 0.95;
        let n = 22;
        // Tracks round two sprockets.
        let belt = |k: i32| {
            let t = k as f32 / n as f32 * 4.0;
            let (sn, cs) = (t.fract() * PI).sin_cos();
            match t as i32 % 4 {
                0 => v3(c, 0.36 + cs * 0.36, 1.35 + sn * 0.36),
                1 => v3(c, 0.0, lerp(1.35, -1.35, t.fract())),
                2 => v3(c, 0.36 - cs * 0.36, -1.35 - sn * 0.36),
                _ => v3(c, 0.72, lerp(-1.35, 1.35, t.fract())),
            }
        };
        for k in 0..n {
            let (a, b) = (belt(k), belt(k + 1));
            sheet(&mut m, tex::FLAT, [a - X * 0.25, a + X * 0.25, b + X * 0.25, b - X * 0.25], [38, 37, 36, 60]);
        }
        slab(&mut m, tex::FLAT, v3(c - 0.2, 0.14, -1.3), v3(c + 0.2, 0.6, 1.3), [70, 68, 64, 80]);
        for k in 0..5 {
            puck(&mut m, v3(c, 0.2, lerp(-1.1, 1.1, k as f32 / 4.0)), 0.16, 0.23, 14, STEEL);
        }
    });
    slab(&mut m, tex::FLAT, v3(-0.75, 0.35, -0.7), v3(0.75, 0.72, 0.7), DARK);
    puck_up(&mut m, v3(0.0, 0.8, 0.0), 0.62, 0.2, STEEL);
    // House, counterweight and cab.
    loft(&mut m, &[(v3(0.0, 1.35, -0.95), 1.05, 0.38, 7.0), (v3(0.0, 1.38, -0.9), 1.12, 0.46, 7.0), (v3(0.0, 1.42, 1.3), 1.12, 0.52, 7.0)], 28, yellow);
    loft(&mut m, &[(v3(0.0, 1.4, 1.3), 1.12, 0.54, 5.0), (v3(0.0, 1.4, 1.62), 1.08, 0.54, 4.0), (v3(0.0, 1.4, 1.72), 0.9, 0.44, 4.0), (v3(0.0, 1.4, 1.74), 0.02, 0.02, 4.0)], 28, [58, 57, 54, 130]);
    for i in 0..5 {
        slab(&mut m, tex::FLAT, v3(1.115, 1.2 + i as f32 * 0.09, 0.3), v3(1.13, 1.24 + i as f32 * 0.09, 1.05), DARK);
    }
    let (lo, hi) = (1.85, 2.72);
    slab(&mut m, tex::FLAT, v3(-1.08, 1.0, -1.35), v3(-0.2, lo, 0.2), yellow);
    slab(&mut m, tex::FLAT, v3(-1.04, lo, -1.3), v3(-0.24, hi - 0.06, 0.12), [30, 40, 44, 250]);
    slab(&mut m, tex::FLAT, v3(-1.1, hi - 0.08, -1.38), v3(-0.18, hi, 0.22), yellow);
    for (x, z) in [(-1.06, -1.33), (-0.22, -1.33), (-1.06, 0.15), (-0.22, 0.15), (-1.06, -0.45)] {
        slab(&mut m, tex::FLAT, v3(x - 0.035, lo - 0.02, z - 0.035), v3(x + 0.035, hi, z + 0.035), DARK);
    }
    // Boom forwards and down, arm tucked back under it, bucket on the deck.
    let mut beam = |p: &[(V3, f32)]| {
        for w in p.windows(2) {
            let ((a, ha), (b, hb)) = (w.at(0), w.at(1));
            let d = (b - a).norm();
            let up = X.cross(d).norm();
            let up = if up.y < 0.0 { up * -1.0 } else { up };
            for side in [-1.0f32, 1.0] {
                let e = X * (0.13 * side);
                let q = [a - up * ha + e, b - up * hb + e, b + up * hb + e, a + up * ha + e];
                sheet(&mut m, tex::FLAT, q, yellow);
            }
            sheet(&mut m, tex::FLAT, [a + up * ha - X * 0.13, a + up * ha + X * 0.13, b + up * hb + X * 0.13, b + up * hb - X * 0.13], yellow);
            sheet(&mut m, tex::FLAT, [a - up * ha - X * 0.13, a - up * ha + X * 0.13, b - up * hb + X * 0.13, b - up * hb - X * 0.13], yellow);
        }
    };
    let (root, knee, elbow, wrist) = (v3(0.25, 1.35, -0.9), v3(0.25, 2.6, -2.1), v3(0.25, 1.75, -3.7), v3(0.25, 0.55, -2.3));
    let arm = |p: V3, r: f32| (p, r);
    beam(&[arm(root, 0.16), arm(knee, 0.27), arm(elbow, 0.15)]);
    beam(&[arm(elbow + v3(0.0, 0.25, -0.12), 0.1), arm(elbow, 0.2), arm(wrist, 0.1)]);
    for (a, b) in [(v3(0.0, 1.2, -1.2), knee - v3(0.25, 0.35, 0.1)), (v3(0.5, 1.2, -1.2), knee + v3(0.25, -0.35, 0.1)), (knee + v3(0.0, 0.32, -0.1), elbow + v3(0.0, 0.28, -0.1))] {
        m.tube(tex::FLAT, &[(a, 0.07), (a.lerp(b, 0.55), 0.07), (a.lerp(b, 0.55), 0.035), (b, 0.035)], 10, CHROME, true);
    }
    let bowl: Vec<V3> = (0..=8)
        .map(|k| {
            let (sn, cs) = lerp(-0.4, PI + 0.3, k as f32 / 8.0).sin_cos();
            v3(0.0, 0.5 - sn * 0.42, -2.2 + cs * 0.45)
        })
        .collect();
    for w in bowl.windows(2) {
        let (a, b) = (w.at(0), w.at(1));
        sheet(&mut m, tex::FLAT, [a - X * 0.25, a + X * 0.75, b + X * 0.75, b - X * 0.25], STEEL);
        for x in [-0.25, 0.75] {
            sheet(&mut m, tex::FLAT, [a + X * x, b + X * x, v3(x, 0.5, -2.2), v3(x, 0.5, -2.2)], STEEL);
        }
    }
    smooth_normals(&m, 0.8)
}
/// A firm's name along both sides of a trailer.
fn lettering(kind: usize, s: &Spec, firm: usize) -> Mesh {
    let (board, [[_, low], _, [_, high], _]) = crate::cargo::strip(firm);
    let mut m = Mesh::default();
    let (wide, y) = if kind == cars::TANKER { (4.4, 2.02) } else { (7.6, 1.75) };
    let mid = if kind == cars::TANKER { 0.4 } else { 0.0 };
    let n = 6;
    for i in 0..n {
        for j in 0..4 {
            pair(|side| {
                let p = |i: i32, j: i32| {
                    let (k, v) = (i as f32 / n as f32, j as f32 / 4.0);
                    let h = y + v * wide * 0.25;
                    let x = if kind == cars::TANKER {
                        let ry: f32 = 0.98;
                        let e = ((h - (s.h - 0.24 - ry)) / ry).clamp(-0.98, 0.98);
                        1.17 * (1.0 - e.abs().powf(2.35)).powf(1.0 / 2.35) + 0.018
                    } else {
                        s.w * 0.5 + 0.02
                    };
                    v3(side * x, h, mid + (0.5 - k) * wide)
                };
                let u = |i: i32| if side > 0.0 { i as f32 / n as f32 } else { 1.0 - i as f32 / n as f32 };
                let v = |j: i32| lerp(low, high, j as f32 / 4.0);
                let (a, b) = if side > 0.0 { (i, i + 1) } else { (i + 1, i) };
                m.quad(board, [p(a, j), p(b, j), p(b, j + 1), p(a, j + 1)], [[u(a), v(j)], [u(b), v(j)], [u(b), v(j + 1)], [u(a), v(j + 1)]], [255, 255, 255, 120]);
            });
        }
    }
    m
}

/// Takes a piece, where it goes, and its colour where that is not the vehicle's own.
type Placer<'a> = dyn FnMut(&Shared, Xf, Option<[f32; 4]>) + 'a;
/// Parts of the trailers that move or change.
pub struct Kit {
    legs: Vec<[Shared; 2]>,
    letters: Vec<Vec<Shared>>,
    digger: Shared,
    /// One metre of hose in each colour.
    hoses: [Shared; 3],
}
impl Kit {
    pub fn new() -> Self {
        let up = |m: &Mesh| Rc::new(m.upload());
        let each = || (cars::CURTAIN..=cars::LOWBED).filter_map(|k| SPECS.get(k).map(|s| (k, s)));
        Self {
            legs: each().map(|(k, s)| [up(&legs(s, k)), up(&sleeves(s, k))]).collect(),
            letters: each().map(|(k, s)| (0..if k == cars::LOWBED { 0 } else { crate::cargo::FIRMS.len() }).map(|f| up(&lettering(k, s, f))).collect()).collect(),
            digger: up(&digger()),
            hoses: LINES.map(|(_, col)| {
                let mut m = Mesh::default();
                m.tube(tex::FLAT, &[(V3::default(), 0.02), (v3(0.0, 0.0, 1.0), 0.02)], 7, col, false);
                up(&m)
            }),
        }
    }
    /// Legs, lettering, a machine on the deck and the hoses to the unit in front.
    pub fn draw(&self, c: &Car, t: &Tow, near: bool, tractor: Option<&Car>, models: &[cars::Model], add: &mut Placer) {
        let (xf, i) = (c.xf(), c.kind.saturating_sub(cars::CURTAIN));
        if let Some(l) = self.letters.get(i).and_then(|l| l.get(usize::from(c.livery).checked_sub(1)?)) {
            add(l, xf, None);
        }
        if let Some([leg, sleeve]) = self.legs.get(i) {
            add(leg, xf.then(Xf::at(UP * (LIFT * (1.0 - t.legs)))), None);
            if near {
                add(sleeve, xf, None);
            }
        }
        let deck = v3(0.0, floor(cars::LOWBED), 0.3);
        match t.goods {
            Freight::Digger => add(&self.digger, xf.then(Xf::at(deck + v3(0.0, 0.0, 0.7))), None),
            Freight::Tractor => {
                if let Some(m) = models.get(cars::TRACTOR) {
                    let (at, tint) = (xf.then(Xf::at(deck)), Some(cars::paint(cars::TRACTOR, c.plate)));
                    if near {
                        add(&m.body[0], at, tint);
                        m.wheels(&Car { kind: cars::TRACTOR, ..Car::default() }, at, false, &mut |w, xf| add(w, xf, tint));
                    } else {
                        add(&m.body[1], at, tint);
                    }
                }
            }
            _ => {}
        }
        let Some(u) = tractor.filter(|_| near && t.hoses) else { return };
        let (Some(s), Some(ts)) = (SPECS.get(u.kind), SPECS.get(c.kind)) else { return };
        for ((x, _), m) in LINES.iter().zip(&self.hoses) {
            let a = u.xf().point(v3(*x, 1.5, s.cab_end() + 0.15));
            let b = xf.point(v3(*x * 2.2, 1.45, -ts.l * 0.5 - 0.01));
            let droop = (2.1 - (b - a).len()).clamp(0.05, 0.6);
            let n = 7;
            let p = |k: i32| {
                let k = k as f32 / n as f32;
                a.lerp(b, k) - UP * (droop * 4.0 * k * (1.0 - k))
            };
            for k in 0..n {
                let (p, q) = (p(k), p(k + 1));
                let z = (q - p).norm();
                let x = UP.cross(z).norm();
                add(m, Xf { x, y: z.cross(x), z, t: p }.scaled(v3(1.0, 1.0, (q - p).len() * 1.03)), None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Road {
        c: Car,
        t: Car,
        tow: Tow,
    }
    impl Road {
        fn new(kind: usize) -> Self {
            let c = Car { id: 1, kind: cars::RIG, health: 100.0, ..Car::default() };
            let at = SPECS.get(kind).map_or(V2::default(), |s| behind(V2::default(), 0.0, s));
            Self { c, t: Car { id: 2, kind, pos: at.at(0.0), health: 100.0, ..Car::default() }, tow: *Tow::behind(1, Freight::Pallets) }
        }
        /// Rolls the unit along at a speed on a lock, for so many seconds; gives the bend in the joint.
        fn roll(&mut self, v: f32, steer: f32, time: f32) -> f32 {
            let (Some(cs), Some(ts)) = (SPECS.get(self.c.kind), SPECS.get(self.t.kind)) else { return 0.0 };
            for _ in 0..(time * 60.0) as i32 {
                let dt = 1.0 / 60.0;
                self.c.spin = v * steer.tan() / cs.base;
                self.c.yaw += self.c.spin * dt;
                self.c.vel = self.c.forward() * v;
                self.c.pos += self.c.vel * dt;
                self.tow.trail(&mut self.t, ts, &mut self.c, cs, &|_| 0.0, 0.8, dt);
            }
            wrap_angle(self.t.yaw - self.c.yaw)
        }
        /// How far the pin is from the fifth wheel.
        fn gap(&self) -> f32 {
            SPECS.get(self.t.kind).map_or(9.0, |s| (offset(&self.c, &self.t, s).0 - FIFTH).len())
        }
    }
    #[test]
    fn a_trailer_follows_and_cuts_the_corner() {
        for kind in cars::CURTAIN..=cars::LOWBED {
            let mut r = Road::new(kind);
            assert!(r.roll(12.0, 0.0, 4.0).abs() < 1e-3);
            // Round to the right the trailer points further left than the cab, and its wheels run inside.
            let bend = r.roll(4.0, 0.3, 14.0);
            assert!((-1.2..-0.3).contains(&bend), "{kind} {bend}");
            let mid = r.c.pos.xz() - r.c.forward().xz() * 1.8 + r.c.right().xz() * (3.6 / 0.3f32.tan());
            let own = (r.c.pos.xz() - mid).len();
            let axle = SPECS.get(kind).map_or(V2::default(), |s| r.t.pos.xz() - r.t.forward().xz() * (pin(s) + s.base));
            assert!((axle - mid).len() < own - 1.0, "{kind} {} {own}", (axle - mid).len());
            assert!(r.gap() < 0.05, "{kind} {}", r.gap());
            // Straight ahead it comes back into line.
            assert!(r.roll(6.0, 0.0, 9.0).abs() < 0.05);
        }
    }
    #[test]
    fn in_reverse_it_folds_until_it_meets_the_cab() {
        let mut r = Road::new(cars::CURTAIN);
        // Steering right in reverse swings the cab left of the trailer and the bend only grows.
        let soon = r.roll(-2.0, 0.12, 3.0);
        let later = r.roll(-2.0, 0.0, 5.0);
        assert!(soon.abs() > 0.04 && later.abs() > soon.abs() * 1.8 && later.signum() == soon.signum(), "{soon} {later}");
        assert!(r.roll(-2.0, 0.3, 30.0).abs() < LOCK + 0.01);
        assert!(r.tow.knock > 1.0);
        assert!(r.gap() < 0.05);
    }
    #[test]
    fn a_knock_on_the_side_turns_it_about_the_pin() {
        let mut r = Road::new(cars::REEFER);
        r.roll(0.0, 0.0, 0.1);
        r.t.pos += v3(0.3, 0.0, 0.0);
        let bend = r.roll(0.0, 0.0, 0.05);
        assert!(bend < -0.03, "{bend}");
        assert!(r.gap() < 0.02 && r.c.pos.len() < 0.01);
    }
}
