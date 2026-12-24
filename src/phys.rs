use crate::cars::{BIKE, MOTO, Model, Spec};
use crate::chunk::Streamer;
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::world::World;

pub const G: f32 = 9.81;
pub const SEA: f32 = 0.0;

/// Shortest way out of a convex footprint for a circle.
/// Whether nothing within `r` of a point can touch the shape.
fn clear_of(q: &[V2; 4], p: V2, r: f32) -> bool {
    let mid = (q[0] + q[1] + q[2] + q[3]) * 0.25;
    let reach = q.iter().fold(0.0f32, |m, v| m.max((*v - mid).len2())).sqrt() + r;
    (p - mid).len2() > reach * reach
}
pub fn push_out(q: &[V2; 4], p: V2, r: f32) -> Option<V2> {
    let [a, b, c, d] = *q;
    let mid = (a + b + c + d) * 0.25;
    let reach = [a, b, c, d].iter().fold(0.0f32, |m, v| m.max((*v - mid).len2())).sqrt() + r;
    if (p - mid).len2() > reach * reach {
        return None;
    }
    let mut best = (f32::MAX, V2::default());
    for (s, e) in [(a, b), (b, c), (c, d), (d, a)] {
        let mut n = (e - s).norm().perp();
        if (mid - s).dot(n) > 0.0 {
            n = -n;
        }
        let depth = r - (p - s).dot(n);
        if depth <= 0.0 {
            return None;
        }
        if depth < best.0 {
            best = (depth, n);
        }
    }
    Some(best.1 * best.0)
}
/// Height of the step or walkway under `p`, if there is one within a stride of it.
pub fn tread(s: &Streamer, p: V3) -> Option<f32> {
    s.around(p.xz(), 1).flat_map(|t| &t.solids).filter(|w| w.top && w.hi < p.y + 0.62 && push_out(&w.q, p.xz(), 0.0).is_some()).map(|w| w.hi).max_by(f32::total_cmp)
}
/// Moves a standing circle out of walls and posts.
pub fn slide(s: &Streamer, mut p: V3, r: f32, tall: f32) -> V3 {
    for t in s.around(p.xz(), 1) {
        for w in &t.solids {
            if w.lo < p.y + tall
                && w.hi > p.y + if w.top { 0.62 } else { 0.35 }
                && let Some(d) = push_out(&w.q, p.xz(), r)
            {
                p.x += d.x;
                p.z += d.y;
            }
        }
        for (c, cr) in &t.posts {
            let d = (p - *c).xz();
            let l = d.len();
            if l < r + cr && l > 1e-3 && (p.y - c.y).abs() < 4.0 {
                let k = d * ((r + cr - l) / l);
                p.x += k.x;
                p.z += k.y;
            }
        }
    }
    p
}

/// Distance along a ray to buildings, trunks or terrain, with the surface normal.
pub fn ray(s: &Streamer, o: V3, d: V3, max: f32) -> Option<(f32, V3)> {
    cast(s, o, d, max, true)
}
/// `thin` includes poles and trunks, which bullets hit but the camera looks past.
pub fn cast(s: &Streamer, o: V3, d: V3, max: f32, thin: bool) -> Option<(f32, V3)> {
    let mut best: Option<(f32, V3)> = None;
    let mut keep = |t: f32, n: V3| {
        if t > 0.0 && t < max && best.is_none_or(|b| t < b.0) {
            best = Some((t, n));
        }
    };
    let flat = d.xz().len().max(1e-4);
    let steps = ((max * flat / 100.0).ceil() as i32).clamp(1, 3);
    for k in 0..steps {
        let c = o.xz() + d.xz() * (max * (k as f32 + 0.5) / steps as f32);
        for t in s.around(c, 1) {
            for w in &t.solids {
                let mid = (w.q[0] + w.q[1] + w.q[2] + w.q[3]) * 0.25;
                let (mut t0, mut t1, mut n) = (0.0f32, max, V3::default());
                let mut hit = true;
                for (a, b) in [(w.q[0], w.q[1]), (w.q[1], w.q[2]), (w.q[2], w.q[3]), (w.q[3], w.q[0])] {
                    let mut m = (b - a).norm().perp();
                    if (mid - a).dot(m) > 0.0 {
                        m = -m;
                    }
                    let (dist, rate) = ((o.xz() - a).dot(m), d.xz().dot(m));
                    if rate.abs() < 1e-6 {
                        hit &= dist <= 0.0;
                    } else if rate < 0.0 {
                        let t = -dist / rate;
                        if t > t0 {
                            t0 = t;
                            n = m.at(0.0);
                        }
                    } else {
                        t1 = t1.min(-dist / rate);
                    }
                }
                if d.y.abs() > 1e-6 {
                    let (a, b) = ((w.lo - o.y) / d.y, (w.hi - o.y) / d.y);
                    if a.min(b) > t0 {
                        t0 = a.min(b);
                        n = UP * -d.y.signum();
                    }
                    t1 = t1.min(a.max(b));
                } else {
                    hit &= o.y > w.lo && o.y < w.hi;
                }
                if hit && t0 < t1 && t0 > 0.0 {
                    keep(t0, n);
                }
            }
            for (c, r) in t.posts.iter().filter(|_| thin) {
                let m = (o - *c).xz();
                let (a, b, e) = (d.xz().len2(), m.dot(d.xz()), m.len2() - r * r);
                let disc = b * b - a * e;
                if disc > 0.0 && a > 1e-6 {
                    let t = (-b - disc.sqrt()) / a;
                    let y = o.y + d.y * t;
                    if y > c.y && y < c.y + 5.0 {
                        keep(t, ((o + d * t) - *c).xz().norm().at(0.0));
                    }
                }
            }
        }
    }
    let mut t = 0.0;
    let limit = best.map_or(max, |b| b.0);
    while t < limit {
        let p = o + d * t;
        let gap = p.y - s.world.height(p.xz());
        if gap < 0.0 {
            best = Some((t, s.world.normal(p.xz())));
            break;
        }
        t += (gap * 0.7).clamp(0.25, 12.0);
    }
    best
}

#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub hand: bool,
}

#[derive(Default)]
pub struct Car {
    pub id: u32,
    pub kind: usize,
    /// How well the driver catches a slide, from nought to one.
    pub skill: f32,
    pub pos: V3,
    pub yaw: f32,
    pub vel: V3,
    pub spin: f32,
    pub pitch: f32,
    pub roll: f32,
    pub tilt: V2,
    pub tilt_v: V2,
    pub steer: f32,
    pub roll_angle: f32,
    pub rpm: f32,
    pub gear: u8,
    pub slip: f32,
    pub health: f32,
    pub tint: [f32; 4],
    /// Haulage firm painted on the sides, counted from one.
    pub livery: u8,
    /// Body and goods of a light lorry.
    pub bed: crate::lorry::Bed,
    /// Weight of the trailer behind, and how hard it holds back when it is not made ready.
    pub tow: [f32; 2],
    /// Number plate as [`crate::plates::text`] reads it, none for bicycles.
    pub plate: u32,
    /// Dust and mud on the body, 0..1.
    pub mud: f32,
    /// How far dents have moved the front and the rear plate.
    pub bent: [V3; 2],
    pub lights: bool,
    pub siren: bool,
    pub horn: f32,
    pub braking: bool,
    pub burning: f32,
    pub fuel_out: bool,
    pub damage: Option<(Mesh, Shared)>,
    pub ctrl: Controls,
    pub grounded: bool,
    /// For two-wheelers: somebody sits on it, it lies on its side, and the turn of the cranks.
    pub ridden: bool,
    pub fallen: bool,
    pub crank: f32,
}

pub struct Surface {
    pub grip: f32,
    pub drag: f32,
}
pub fn surface(kind: u8, wet: f32) -> Surface {
    let (g, d) = [(0.66, 0.5), (1.0, 0.0), (0.96, 0.0), (0.5, 1.3)].at(kind as usize);
    Surface { grip: g * (1.0 - wet * 0.24), drag: d }
}

impl Car {
    pub fn forward(&self) -> V3 {
        heading(self.yaw)
    }
    pub fn right(&self) -> V3 {
        v3(self.yaw.cos(), 0.0, self.yaw.sin())
    }
    pub fn speed(&self) -> f32 {
        self.vel.dot(self.forward())
    }
    pub fn xf(&self) -> Xf {
        let mut x = Xf::yaw(self.yaw, V3::default()).then(Xf::axis(v3(1.0, 0.0, 0.0), self.pitch + self.tilt.x)).then(Xf::axis(v3(0.0, 0.0, 1.0), self.roll + self.tilt.y));
        x.t = self.pos;
        if self.kind == BIKE || self.kind == MOTO {
            // Rise onto the rear wheel, or onto the side when lying down.
            x.t.y += self.tilt.x.max(0.0) * 0.7 + smooth(0.8, 1.3, self.tilt.y.abs()) * 0.1;
        }
        x
    }
    pub fn dead(&self) -> bool {
        self.health <= 0.0
    }

    pub fn step(&mut self, spec: &Spec, w: &World, dt: f32, wet: f32, exact: bool) {
        let n = if exact { ((dt * 120.0).ceil() as u32).clamp(1, 8) } else { 1 };
        let h = dt / n as f32;
        let (f, r) = (self.forward(), self.right());
        let half = spec.base * 0.5;
        let at = |p: V3| w.height(p.xz());
        let (ground, gp, gr) = if exact {
            let t = if spec.two() { 0.1 } else { spec.track() };
            let y = [at(self.pos + f * half - r * t), at(self.pos + f * half + r * t), at(self.pos - f * half - r * t), at(self.pos - f * half + r * t)];
            ((y[0] + y[1] + y[2] + y[3]) * 0.25, ((y[0] + y[1] - y[2] - y[3]) * 0.5 / spec.base).atan(), ((y[1] + y[3] - y[0] - y[2]) * 0.25 / t).atan())
        } else {
            let (a, b) = (at(self.pos + f * half), at(self.pos - f * half));
            ((a + b) * 0.5, ((a - b) / spec.base).atan(), 0.0)
        };
        let kind = if exact { w.ground(self.pos.xz()).1 } else { 1 };
        let s = surface(kind, wet);
        for _ in 0..n {
            if spec.two() { self.balance(spec, h, ground, gp, &s) } else { self.sub(spec, h, ground, (gp, gr), &s) }
        }
        let v = self.speed();
        self.roll_angle = wrap_angle(self.roll_angle + v / spec.wheel * dt);
        if self.kind == BIKE {
            if self.ctrl.throttle > 0.05 && self.ridden {
                self.crank = wrap_angle(self.crank + crate::bikes::pedalled(v * dt, spec.wheel));
            }
            (self.gear, self.rpm) = (1, 0.0);
        }
        let ratios = [3.4, 2.1, 1.45, 1.08, 0.86];
        let per = |g: u8| v.abs() / spec.wheel * ratios.at(g.max(1) as usize - 1) * if self.kind == MOTO { 5.2 } else { 4.0 } * 9.55;
        let (shift, down, red) = if self.kind == MOTO { (8800.0, 5200.0, 10400.0) } else { (5200.0, 3600.0, 6600.0) };
        self.gear = self.gear.clamp(1, 5);
        if per(self.gear) > shift && self.gear < 5 {
            self.gear += 1;
        } else if self.gear > 1 && per(self.gear - 1) < down {
            self.gear -= 1;
        }
        let load = self.ctrl.throttle.abs() * 900.0;
        if self.kind != BIKE {
            self.rpm = damp(self.rpm, (per(self.gear) + load * 0.4).clamp(850.0 + load, red), 9.0, dt);
        }
        self.horn = (self.horn - dt).max(0.0);
        if ground + 0.35 < SEA - 0.9 {
            self.fuel_out = true;
            self.vel = self.vel * (1.0 - (dt * 3.0).min(1.0));
        }
    }

    fn sub(&mut self, spec: &Spec, h: f32, ground: f32, (gp, gr): (f32, f32), s: &Surface) {
        let (f, r) = (self.forward(), self.right());
        let c = if self.fuel_out || self.dead() { Controls { brake: 0.25, steer: self.ctrl.steer, ..Controls::default() } } else { self.ctrl };
        let (mut vf, mut vr) = (self.vel.dot(f), self.vel.dot(r));
        let limit = 0.62 / (1.0 + vf.abs() * 0.052);
        self.steer = approach(self.steer, c.steer * limit, h * (2.6 - (vf.abs() * 0.03).min(1.2)));
        let gap = self.pos.y - ground;
        self.grounded = gap < 0.14;
        let mut acc = 0.0;
        if self.grounded {
            let mu = spec.grip * s.grip * 1.02;
            let load = self.bed.weight();
            let own = spec.mass + load;
            let [tow, held] = self.tow;
            let mass = own + tow;
            // Part of the trailer's weight rests on the driven wheels.
            let grab = own + tow * 0.28;
            let drive = (spec.power * 1000.0 / vf.abs().max(5.0)).min(grab * G * 0.52 * mu);
            let mut push = c.throttle * drive;
            if c.throttle < 0.0 {
                push *= 0.6 * (1.0 - (-vf / 9.0).clamp(0.0, 1.0));
            }
            let air = spec.power * 930.0 / spec.top.powi(3);
            push -= air * vf * vf.abs() + mass * vf.clamp(-1.0, 1.0) * (0.13 + s.drag * (1.0 + vf.abs() * 0.05));
            push -= mass * G * gp.sin();
            // Brakes made for the empty lorry have more to hold back.
            let stop = (c.brake * mu * 0.95 / (1.0 + 0.5 * load / spec.mass) + if c.hand { 0.34 * mu } else { 0.0 }) * (own + tow * 0.8) * G + tow * held;
            let halt = mass * vf.abs() / h;
            push -= vf.signum() * stop.min(halt);
            acc = push / mass;
            let half = spec.base * 0.5;
            let v = vf.abs().max(2.5);
            let sat = |slip: f32, peak: f32| {
                let x = slip * 9.5;
                peak * (1.55 * (1.35 * x.atan()).sin()).clamp(-1.0, 1.0)
            };
            let used = (acc.abs() / (mu * G)).min(1.0);
            let side = (1.0 - used * used * 0.55).sqrt();
            let front = ((vr + self.spin * half) / v).atan() - self.steer * vf.signum();
            let rear = ((vr - self.spin * half) / v).atan();
            let ff = -sat(front, mu * own * G * 0.52 * side);
            let hold = if c.hand { 0.42 } else { 0.98 };
            let fr = -sat(rear, mu * own * G * 0.52 * hold * side * (1.0 + 0.03 * self.skill));
            let inertia = own * spec.base * spec.base * 0.34;
            let slow = 1.0 - smooth(1.5, 5.0, vf.abs());
            let kin = vf * self.steer.tan() / spec.base;
            self.spin += (ff * half * self.steer.cos() - fr * half) / inertia * h;
            self.spin = lerp(self.spin, kin, (slow * 14.0 * h).min(1.0));
            self.spin *= 1.0 - (0.5 * self.skill * self.slip.min(1.0) * h).min(0.5);
            let side_acc = (ff + fr) / own - G * gr.sin() * 0.25;
            vr += side_acc * h;
            vr = lerp(vr, 0.0, (slow * 12.0 * h).min(1.0));
            vf += acc * h;
            // Nobody lets a standing car roll away down a street.
            let hold = if c.brake > 0.1 || c.hand { 0.12 } else { 0.08 };
            if vf.abs() < hold && c.throttle.abs() < 0.05 {
                vf = 0.0;
            }
            self.slip = damp(
                self.slip,
                (rear.abs() * 3.0 * vf.abs().min(12.0) / 12.0 - 0.3).max(0.0)
                    + f32::from(c.brake > 0.8 && vf.abs() > 9.0) * 0.4
                    + (c.throttle.abs() * drive / (grab * G * mu * 0.52) - 0.98).max(0.0) * 9.0 * f32::from(vf.abs() < 7.0 && c.throttle > 0.95),
                12.0,
                h,
            );
            let lean = (side_acc * 0.0075).clamp(-0.075, 0.075);
            let squat = (acc * 0.0052).clamp(-0.05, 0.05);
            // The rear springs give under the load.
            let sag = (load / spec.mass * 0.03).min(0.032);
            self.bed.sway(acc, side_acc, vf, h);
            let a = v2(squat + sag - self.tilt.x, lean - self.tilt.y) * 130.0 - self.tilt_v * 9.0;
            self.tilt_v += a * h;
        } else {
            self.slip = 0.0;
            self.tilt_v = self.tilt_v * (1.0 - h * 2.0);
        }
        self.tilt += self.tilt_v * h;
        self.tilt = v2(self.tilt.x.clamp(-0.12, 0.12), self.tilt.y.clamp(-0.14, 0.14));
        self.braking = c.brake > 0.05 && acc < 0.5;
        self.settle(h, ground, [vf, vr], [gp, gr]);
    }
    /// Moves the body on, resting on its springs or falling, and follows the slope.
    pub fn settle(&mut self, h: f32, ground: f32, [vf, vr]: [f32; 2], [gp, gr]: [f32; 2]) {
        let (f, r) = (self.forward(), self.right());
        let gap = self.pos.y - ground;
        let vy = self.vel.y;
        let mut v = f * vf + r * vr;
        v.y = if gap < 0.14 { vy + ((0.0 - gap) * 190.0 - (vy - vf * gp.sin()) * 19.0) * h } else { vy - G * h };
        self.vel = v;
        self.pos += v * h;
        if self.pos.y < ground - 0.12 {
            self.pos.y = ground - 0.12;
            self.vel.y = self.vel.y.max(0.0);
        }
        self.yaw = wrap_angle(self.yaw + self.spin * h);
        if gap < 0.3 {
            self.pitch = damp(self.pitch, gp, 14.0, h);
            self.roll = damp(self.roll, gr, 14.0, h);
        }
    }

    fn bump(&mut self, spec: &Spec, at: V3, n: V3, bounce: f32) -> f32 {
        let arm = (at - self.pos).xz();
        let v = self.vel.xz() + v2(-arm.y, arm.x) * self.spin;
        let m = n.xz();
        let into = v.dot(m);
        if into >= 0.0 {
            return 0.0;
        }
        let k = arm.cross(m);
        let inertia = spec.base * spec.base * 0.34;
        let j = -(1.0 + bounce) * into / (1.0 + k * k / inertia);
        self.vel += (m * j).at(0.0);
        self.spin += k * j / inertia;
        let t = v - m * into;
        self.vel -= (t * 0.12).at(0.0);
        -into
    }

    /// Resolves walls and posts; returns the strongest hit as (speed, world point, normal).
    pub fn collide(&mut self, spec: &Spec, s: &Streamer) -> Option<(f32, V3, V3)> {
        let (hw, hl) = (spec.w * 0.5, spec.l * 0.5);
        let round = hw.hypot(hl) + 0.02;
        let mut worst: Option<(f32, V3, V3)> = None;
        let pts = [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (0.0, 1.0), (0.0, -1.0), (1.0, 0.35), (-1.0, 0.35), (1.0, -0.35), (-1.0, -0.35)];
        for t in s.around(self.pos.xz(), 1) {
            for w in &t.solids {
                if w.lo > self.pos.y + 1.2 || w.hi < self.pos.y + 0.4 || clear_of(&w.q, self.pos.xz(), round) {
                    continue;
                }
                for (a, b) in pts {
                    let p = self.pos + self.right() * (a * hw) + self.forward() * (b * hl);
                    if let Some(d) = push_out(&w.q, p.xz(), 0.02) {
                        self.pos += d.at(0.0);
                        let n = d.norm().at(0.0);
                        let hit = self.bump(spec, p, n, 0.18);
                        if worst.is_none_or(|x| hit > x.0) {
                            worst = Some((hit, p, n));
                        }
                    }
                }
            }
            for (c, r) in &t.posts {
                let d = *c - self.pos;
                let (x, z) = (d.dot(self.right()), d.dot(self.forward()));
                let q = v2(x.clamp(-hw, hw), z.clamp(-hl, hl));
                let gap = v2(x, z) - q;
                let inside = gap.len2() < 1e-6;
                let l = gap.len();
                if l < *r && d.y.abs() < 3.0 {
                    let (n, depth) = if inside {
                        if hw - x.abs() < hl - z.abs() { (self.right() * -x.signum(), hw - x.abs() + r) } else { (self.forward() * -z.signum(), hl - z.abs() + r) }
                    } else {
                        ((self.right() * gap.x + self.forward() * gap.y).norm() * -1.0, r - l)
                    };
                    self.pos += n * depth;
                    let p = self.pos + self.right() * q.x + self.forward() * q.y;
                    let hit = self.bump(spec, p, n, 0.1);
                    if worst.is_none_or(|x| hit > x.0) {
                        worst = Some((hit, p, n));
                    }
                }
            }
        }
        worst.filter(|w| w.0 > 0.6)
    }

    pub fn contains(&self, spec: &Spec, p: V3, r: f32) -> Option<V3> {
        let d = p - self.pos;
        let (x, z) = (d.dot(self.right()), d.dot(self.forward()));
        let (hw, hl) = (spec.w * 0.5 + r, spec.l * 0.5 + r);
        if x.abs() < hw && z.abs() < hl && d.y > -1.6 && d.y < spec.h {
            Some(if hw - x.abs() < hl - z.abs() { self.right() * ((hw - x.abs()) * x.signum()) } else { self.forward() * ((hl - z.abs()) * z.signum()) })
        } else {
            None
        }
    }

    pub fn ray(&self, spec: &Spec, o: V3, d: V3) -> Option<f32> {
        let x = self.xf();
        let c = x.point(UP * (spec.h * 0.5 + 0.05));
        let half = v3(spec.w * 0.5, spec.h * 0.5 - 0.05, spec.l * 0.5);
        let (lo, ld) = (x.inv_dir(o - c), x.inv_dir(d));
        let (mut t0, mut t1) = (0.0f32, f32::MAX);
        for (p, v, h) in [(lo.x, ld.x, half.x), (lo.y, ld.y, half.y), (lo.z, ld.z, half.z)] {
            if v.abs() < 1e-6 {
                if p.abs() > h {
                    return None;
                }
            } else {
                let (a, b) = ((-h - p) / v, (h - p) / v);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
        }
        (t0 < t1).then_some(t0)
    }

    pub fn crumple(&mut self, m: &Model, at: V3, dir: V3, speed: f32) {
        let x = self.xf();
        let mut mesh = self.damage.take().map_or_else(|| m.cpu.clone(), |d| d.0);
        crate::cars::dent(&mut mesh, x.inv_point(at + UP * 0.5), x.inv_dir(dir), (speed * 0.022).min(0.36));
        for (seat, by) in m.mounts.iter().zip(&mut self.bent) {
            let Some(p) = seat.map(|f| f.t) else { continue };
            let at = |v: &crate::ffi::Vertex| v3(v.pos[0], v.pos[1], v.pos[2]);
            let near = m.cpu.verts.iter().zip(&mesh.verts).min_by(|a, b| (at(a.0) - p).len2().total_cmp(&(at(b.0) - p).len2()));
            *by = near.map_or(V3::default(), |(old, new)| at(new) - at(old));
        }
        let gpu = std::rc::Rc::new(mesh.upload());
        self.damage = Some((mesh, gpu));
    }
}

/// Separates two cars and exchanges momentum; returns impact speed and contact.
pub fn crash(a: &mut Car, sa: &Spec, b: &mut Car, sb: &Spec) -> Option<(f32, V3, V3)> {
    let d = (b.pos - a.pos).xz();
    if d.len2() > ((sa.l + sb.l) * 0.55).powi(2) || (a.pos.y - b.pos.y).abs() > 1.6 {
        return None;
    }
    let half = |c: &Car, s: &Spec, n: V2| (c.right().xz().dot(n) * s.w * 0.5).abs() + (c.forward().xz().dot(n) * s.l * 0.5).abs();
    let mut best = (f32::MAX, V2::default());
    for n in [a.right(), a.forward(), b.right(), b.forward()].map(V3::xz) {
        let gap = half(a, sa, n) + half(b, sb, n) - d.dot(n).abs();
        if gap <= 0.0 {
            return None;
        }
        if gap < best.0 {
            best = (gap, if d.dot(n) < 0.0 { -n } else { n });
        }
    }
    let (depth, n) = best;
    let total = sa.mass + sb.mass;
    let (ka, kb) = (sb.mass / total, sa.mass / total);
    a.pos -= (n * (depth * ka)).at(0.0);
    b.pos += (n * (depth * kb)).at(0.0);
    let corner = |c: &Car, s: &Spec, sign: f32| {
        let (r, f) = (c.right().xz(), c.forward().xz());
        let soft = |x: f32| (x * 4.0).clamp(-1.0, 1.0);
        c.pos.xz() + r * (soft(r.dot(n) * sign) * s.w * 0.5) + f * (soft(f.dot(n) * sign) * s.l * 0.5)
    };
    let at = (corner(a, sa, 1.0) + corner(b, sb, -1.0)) * 0.5;
    let vel = |c: &Car| {
        let arm = at - c.pos.xz();
        c.vel.xz() + v2(-arm.y, arm.x) * c.spin
    };
    let into = (vel(a) - vel(b)).dot(n);
    let point = at.at(a.pos.y.max(b.pos.y));
    if into <= 0.0 {
        return None;
    }
    let inv = |c: &Car, s: &Spec| {
        let k = (at - c.pos.xz()).cross(n);
        (1.0 / s.mass, k / (s.mass * s.base * s.base * 0.34), k)
    };
    let ((ma, ia, ra), (mb, ib, rb)) = (inv(a, sa), inv(b, sb));
    let j = 1.25 * into / (ma + mb + ia * ra + ib * rb);
    a.vel -= (n * (j * ma)).at(0.0);
    b.vel += (n * (j * mb)).at(0.0);
    a.spin -= ia * j;
    b.spin += ib * j;
    Some((into, point, n.at(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far a car turns out of its way when its tail is thrown sideways at 90 km/h.
    fn swing(skill: f32) -> f32 {
        let Some(spec) = crate::cars::SPECS.first() else { return 0.0 };
        let mut c = Car { skill, vel: v3(4.0, 0.0, -25.0), spin: 1.5, health: 100.0, ..Car::default() };
        let road = surface(1, 0.0);
        let mut most = 0.0f32;
        for _ in 0..480 {
            c.sub(spec, 1.0 / 120.0, 0.0, (0.0, 0.0), &road);
            most = most.max(c.yaw.abs());
        }
        assert!(c.spin.abs() < 0.3, "still turning at {}", c.spin);
        most
    }
    #[test]
    fn a_practised_driver_catches_a_slide_sooner() {
        let (novice, expert) = (swing(0.0), swing(1.0));
        assert!((0.65..0.9).contains(&(expert / novice)), "{novice} against {expert}");
    }
}
