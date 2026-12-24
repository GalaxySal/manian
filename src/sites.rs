//! What stands out in the country: wind farms, ruins, castles, masts, camp sites and glasshouses.
use crate::chunk::Solid;
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, rgb, shade};
use crate::props;
use crate::render::{Object, Scene};
use crate::tex;
use crate::world::{CELL, Kind, Place, World, ni};

/// How far beside the road the hut at a quay stands.
const HUT: f32 = 8.6;
const TOWER: f32 = 58.0;
const BLADE: f32 = 26.0;
const AHEAD: V3 = v3(0.0, 0.0, 1.0);

#[derive(Default)]
pub struct Site {
    pub mesh: Mesh,
    pub solids: Vec<Solid>,
    pub posts: Vec<(V3, f32)>,
    pub lamps: Vec<V3>,
    pub props: Vec<(usize, V2, f32, f32, V3)>,
}
struct Build<'a> {
    w: &'a World,
    o: V3,
    /// The end of the road, with +z leading on from it.
    f: Xf,
    /// Seen from afar, only the outline counts.
    far: bool,
    s: Site,
}

fn front(w: &World, p: &Place) -> Xf {
    let n = ni(p.node.0, p.node.1);
    let c = w.node(n);
    Xf::yaw(yaw_of(-w.away(n).at(0.0)), c.at(w.height(c)))
}
/// Feet of the turbines of a wind farm.
fn turbines(w: &World, p: &Place) -> [Xf; 4] {
    let f = front(w, p);
    [-1.5, -0.5, 0.5, 1.5].map(|k| {
        let q = f.point(v3(k * 92.0, 0.0, 34.0 + k * k * 9.0)).xz();
        Xf { t: q.at(w.height(q)), ..f }
    })
}
/// Three blades about the hub, which turns on its own z.
pub fn rotor() -> Mesh {
    let mut m = Mesh::default();
    let white = rgb(0.93, 0.94, 0.95, 0.3);
    m.tube(tex::FLAT, &[(AHEAD * -1.0, 1.5), (AHEAD * 0.6, 1.35), (AHEAD * 1.6, 0.7), (AHEAD * 2.0, 0.0)], 14, white, true);
    for k in 0..3 {
        let turn = Xf::axis(AHEAD, k as f32 * TAU / 3.0);
        let rings: Vec<[V3; 6]> = (0..=9)
            .map(|i| {
                let t = i as f32 / 9.0;
                let chord = if t < 0.16 { lerp(0.55, 1.45, t / 0.16) } else { lerp(1.45, 0.22, (t - 0.16) / 0.84) };
                let thick = lerp(0.5, 0.05, t.powf(0.6));
                let twist = lerp(0.42, 0.03, t);
                let (s, c) = twist.sin_cos();
                [(-0.32, 0.0), (0.05, 1.0), (0.5, 0.55), (1.0, 0.0), (0.5, -0.3), (0.05, -0.8)].map(|(a, b): (f32, f32)| {
                    let (x, z) = (a * chord, b * thick * 0.5);
                    turn.point(v3(x * c - z * s, 0.9 + t * BLADE, x * s + z * c))
                })
            })
            .collect();
        for (i, (a, b)) in rings.iter().zip(rings.iter().skip(1)).enumerate() {
            let col = if i == 8 { rgb(0.72, 0.16, 0.12, 0.3) } else { white };
            let mid = (a[0] + a[3]) * 0.5;
            for j in 0..6 {
                face(&mut m, tex::FLAT, [a.at(j), a.at((j + 1) % 6), b.at((j + 1) % 6), b.at(j)], a.at(j).lerp(a.at((j + 1) % 6), 0.5) - mid, 2.0, col);
            }
        }
    }
    m
}
/// A quad turned so that it is seen from the side `out` points to.
pub fn face(m: &mut Mesh, mat: usize, p: [V3; 4], out: V3, scale: f32, col: [u8; 4]) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]) + (p[2] - p[0]).cross(p[3] - p[0]);
    let p = if n.dot(out) < 0.0 { [p[3], p[2], p[1], p[0]] } else { p };
    let (w, h) = ((p[1] - p[0]).len() / scale, (p[2] - p[1]).len() / scale);
    m.quad(mat, p, [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]], col);
}

/// Everything fixed at a place in the country, relative to `o`.
pub fn emit(w: &World, p: &Place, o: V3, level: u8) -> Site {
    let mut b = Build { w, o, f: front(w, p), far: level > 1, s: Site::default() };
    let seed = hash2(p.node.0, p.node.1, 61);
    let mut r = Rng::new(seed);
    match p.kind {
        Kind::Wind => b.wind(p),
        Kind::Mast => b.mast(),
        Kind::Castle => b.castle(&mut r),
        Kind::Ruins if level < 3 => b.theatre(&mut r),
        Kind::Camp if level < 3 => b.camp(&mut r),
        Kind::Glasshouse if level < 3 => b.glasshouses(&mut r),
        Kind::Quay => b.quay(ni(p.node.0, p.node.1)),
        Kind::Stadium if level < 3 => {
            for s in [-1.0, 1.0] {
                for k in 0..4 {
                    b.prop(props::PLANE, s * 38.0, 8.0 + k as f32 * 8.5, r.f() * TAU, r.range(0.8, 1.05), UP);
                }
                for k in 0..2 {
                    let (x, z) = (s * (9.0 + k as f32 * 16.0), 21.0);
                    b.prop(props::LAMP, x, z, 0.0, 1.0, UP);
                    let p = b.flat(x, z);
                    b.s.lamps.push(p.at(w.height(p) + 6.6));
                }
                b.prop(props::BENCH, s * 7.0, 29.0, 0.0, 1.0, UP);
                b.prop(props::BIN, s * 9.0, 29.0, 0.0, 1.0, UP);
            }
        }
        _ => {}
    }
    b.s
}

impl Build<'_> {
    fn flat(&self, x: f32, z: f32) -> V2 {
        self.f.point(v3(x, 0.0, z)).xz()
    }
    /// Ground under a local point, in the mesh's own space.
    fn at(&self, x: f32, z: f32) -> V3 {
        let p = self.flat(x, z);
        p.at(self.w.height(p)) - self.o
    }
    fn prop(&mut self, kind: usize, x: f32, z: f32, yaw: f32, size: f32, tint: V3) {
        let p = self.flat(x, z);
        let turn = yaw_of(-self.f.z) + yaw;
        self.s.props.push((kind, p, turn, size, tint));
    }
    fn solid(&mut self, q: [V2; 4], lo: f32, hi: f32) {
        self.s.solids.push(Solid { q, lo, hi, top: false });
    }
    /// Makes the last solid one to stand on.
    fn tread(&mut self) {
        if let Some(s) = self.s.solids.last_mut() {
            s.top = true;
        }
    }
    /// A block of masonry from `a` to `b` in plan, `wide` thick, between two heights of the world.
    fn wall(&mut self, a: V2, b: V2, wide: f32, lo: f32, hi: f32, mat: usize, col: [u8; 4]) {
        let d = b - a;
        let mid = a.lerp(b, 0.5);
        let xf = Xf::yaw(yaw_of(d.at(0.0)), mid.at((lo + hi) * 0.5) - self.o);
        self.s.mesh.boxed(mat, xf, v3(wide * 0.5, (hi - lo) * 0.5, d.len() * 0.5), 3.0, col);
        let n = d.norm().perp() * (wide * 0.5);
        self.solid([a - n, b - n, b + n, a + n], lo, hi);
    }
    fn wind(&mut self, p: &Place) {
        let white = rgb(0.92, 0.93, 0.94, 0.25);
        let sides = if self.far { 8 } else { 20 };
        for t in turbines(self.w, p) {
            let base = t.t - self.o;
            self.s.mesh.tube(tex::CONCRETE, &[(base - UP * 2.0, 4.2), (base + UP * 0.35, 4.0)], sides, rgb(0.7, 0.69, 0.66, 0.08), true);
            self.s.mesh.tube(tex::FLAT, &[(base, 2.05), (base + UP * (TOWER * 0.5), 1.6), (base + UP * TOWER, 1.1)], sides, white, false);
            let hub = Xf { t: base + UP * (TOWER + 1.2), ..t };
            let back = [(-2.6, 1.25), (-1.8, 1.55), (3.6, 1.6), (6.0, 1.2), (6.6, 0.7)].map(|(z, r)| (hub.point(v3(0.0, 0.0, z)), r));
            self.s.mesh.tube(tex::FLAT, &back, sides.min(14), white, true);
            self.s.posts.push((t.t, 2.2));
            if !self.far {
                let door = Xf { t: t.t - self.o + t.z * -2.02 + UP * 1.35, ..t };
                self.s.mesh.boxed(tex::FLAT, door, v3(0.5, 1.05, 0.06), 1.0, rgb(0.5, 0.54, 0.56, 0.3));
            }
        }
        let a = self.flat(-9.0, 14.0);
        self.hut(a, 3.0, 2.2);
    }
    /// The pier with its ship alongside, and the hut where the tickets are sold.
    fn quay(&mut self, n: usize) {
        let c = self.w.node(n);
        let Some(p) = self.w.piers.iter().find(|p| p.at(c).is_some()).copied() else { return };
        let (far, fall, deck) = (p.len, p.fall, p.deck);
        let base = Xf { t: self.f.t.xz().at(deck) - self.o, ..self.f };
        let (w, f) = (self.w, self.f);
        self.s.mesh.append(&crate::ferry::pier(&p, self.far, &|x, z| w.bed(f.point(v3(x, 0.0, z)).xz()) - deck), base, None);
        self.s.mesh.append(&crate::ferry::ship(self.far), Xf { t: (self.f.t + self.f.z * (far + 3.2)).xz().at(0.0) - self.o, ..self.f }, None);
        let plan = move |x0: f32, x1: f32, a: f32, b: f32| [v2(x0, a), v2(x1, a), v2(x1, b), v2(x0, b)].map(|p| f.point(v3(p.x, 0.0, p.y)).xz());
        let hull = plan(-7.0, 7.0, far + 3.4, far + 65.0);
        for x in [-4.4f32, 4.12] {
            self.solid(plan(x, x + 0.28, 9.0, far), deck - fall - 0.6, deck + 1.1);
        }
        self.solid(hull, -3.0, 9.0);
        // The ramp down from the bow.
        let ramp = |x: f32, y: f32, z: f32| base.point(v3(x, y, z));
        let steel = rgb(0.36, 0.37, 0.38, 0.4);
        let (lift, end) = (1.6 - deck, 0.04 - fall);
        face(&mut self.s.mesh, tex::METAL, [ramp(-2.9, end, far - 1.0), ramp(2.9, end, far - 1.0), ramp(2.9, lift, far + 3.5), ramp(-2.9, lift, far + 3.5)], UP, 2.0, steel);
        for x in [-HUT, HUT] {
            let p = self.flat(x, 6.0).at(deck + 6.6);
            self.s.lamps.push(p);
        }
        self.hut(self.flat(HUT, 7.0), 2.2, 1.6);
    }
    fn hut(&mut self, c: V2, long: f32, wide: f32) {
        let y = self.w.height(c);
        let ax = self.f.x.xz();
        self.wall(c - ax * long, c + ax * long, wide * 2.0, y - 1.5, y + 2.9, tex::PLASTER, rgb(0.86, 0.84, 0.78, 0.1));
        let top = Xf { t: c.at(y + 2.98) - self.o, ..self.f };
        self.s.mesh.boxed(tex::CONCRETE, top, v3(long + 0.3, 0.1, wide + 0.3), 2.0, rgb(0.62, 0.6, 0.57, 0.1));
        let door = top.then(Xf::at(v3(0.5, -1.95, -wide - 0.02)));
        self.s.mesh.boxed(tex::FLAT, door, v3(0.45, 1.0, 0.04), 1.0, rgb(0.24, 0.36, 0.4, 0.3));
    }
    fn mast(&mut self) {
        const TALL: f32 = 54.0;
        let foot = self.at(0.0, 26.0);
        let steps = 18;
        let ring = |k: usize| {
            let t = k as f32 / steps as f32;
            let r = lerp(3.0, 0.45, t);
            [0.0f32, 1.0, 2.0].map(|a| foot + heading(a * TAU / 3.0) * r + UP * (t * TALL))
        };
        for k in 0..steps {
            let (a, b) = (ring(k), ring(k + 1));
            // Aviation red and white in bands.
            let col = if k / 3 % 2 == 0 { rgb(0.74, 0.18, 0.13, 0.3) } else { rgb(0.92, 0.92, 0.9, 0.3) };
            for i in 0..3 {
                let j = (i + 1) % 3;
                self.s.mesh.tube(tex::FLAT, &[(a.at(i), 0.11), (b.at(i), 0.1)], 5, col, false);
                if !self.far {
                    self.s.mesh.tube(tex::FLAT, &[(a.at(i), 0.05), (b.at(j), 0.05)], 4, col, false);
                    self.s.mesh.tube(tex::FLAT, &[(b.at(i), 0.05), (b.at(j), 0.05)], 4, col, false);
                }
            }
        }
        let top = foot + UP * TALL;
        self.s.mesh.tube(tex::FLAT, &[(top, 0.16), (top + UP * 7.0, 0.05)], 6, rgb(0.9, 0.9, 0.9, 0.3), true);
        self.s.lamps.push(top + self.o + UP * 0.6);
        for (y, a, r) in [(31.0, 0.4, 1.3), (38.0, 2.6, 1.0), (43.0, 4.4, 0.8)] {
            let d = heading(a);
            let c = foot + UP * y + d * (lerp(3.0, 0.45, y / TALL) + 0.5);
            self.s.mesh.tube(tex::FLAT, &[(c, 0.2), (c + d * 0.25, r * 0.7), (c + d * 0.6, r), (c + d * 0.62, r), (c + d * 0.3, r * 0.66)], 16, rgb(0.9, 0.91, 0.92, 0.3), true);
        }
        let c = self.flat(0.0, 26.0);
        self.s.posts.push((foot + self.o, 2.6));
        self.hut(c + self.f.x.xz() * 9.0, 3.2, 2.0);
        if self.far {
            return;
        }
        for k in 0..28 {
            let (side, t) = (k / 7, (k % 7) as f32 * 3.0 - 9.0);
            let (x, z) = [(t, -10.5), (10.5, t), (-t, 10.5), (-10.5, -t)].at(side);
            // The gap in the fence is the gate.
            if side == 0 && (k % 7) == 3 {
                continue;
            }
            self.prop(props::FENCE, x + 3.5, z + 26.0, side as f32 * PI * 0.5, 1.0, UP);
        }
    }
    fn castle(&mut self, r: &mut Rng) {
        const RING: usize = 7;
        let stone = rgb(0.84, 0.78, 0.68, 0.06);
        let y0 = self.w.height(self.flat(0.0, 40.0));
        // The first and last corners stand either side of the gate.
        let corner: Vec<V2> = (0..RING)
            .map(|k| {
                let a = (k as f32 + 0.5) / RING as f32 * TAU;
                let d = 27.0 + r.range(-2.5, 3.5);
                self.flat(-a.sin() * d, 40.0 - a.cos() * d)
            })
            .collect();
        let low = |w: &World, p: V2| w.height(p) - 3.0;
        for k in 0..RING {
            let (a, b) = (corner.get(k).copied().unwrap_or_default(), corner.get((k + 1) % RING).copied().unwrap_or_default());
            let base = low(self.w, a).min(low(self.w, b)).min(low(self.w, a.lerp(b, 0.5)));
            let gate = k == RING - 1;
            let fallen = k == 2;
            let tint = shade(stone, r.range(0.9, 1.05));
            if gate {
                for (s, e) in [(0.0, 0.38), (0.62, 1.0)] {
                    self.wall(a.lerp(b, s), a.lerp(b, e), 2.4, base, y0 + 7.6, tex::STONE, tint);
                }
                self.wall(a.lerp(b, 0.36), a.lerp(b, 0.64), 2.4, y0 + 4.4, y0 + 8.2, tex::STONE, tint);
            } else if fallen {
                for (s, e, h) in [(0.0, 0.2, 5.4), (0.2, 0.34, 3.1), (0.34, 0.6, 0.9), (0.6, 0.8, 2.4), (0.8, 1.0, 5.0)] {
                    self.wall(a.lerp(b, s), a.lerp(b, e), 2.2, base, y0 + h, tex::STONE, tint);
                }
            } else {
                let top = y0 + 7.0 + r.range(-0.6, 0.5);
                self.wall(a, b, 2.3, base, top, tex::STONE, tint);
                self.tread();
                self.stair(a, b, base, top, tint);
            }
            if !fallen && !self.far {
                let n = ((b - a).len() / 2.3) as usize;
                for i in 0..n {
                    if r.chance(0.18) {
                        continue;
                    }
                    let c = a.lerp(b, (i as f32 + 0.5) / n as f32);
                    let xf = Xf::yaw(yaw_of((b - a).at(0.0)), c.at(y0 + if gate { 8.5 } else { 7.6 }) - self.o);
                    let out = (c - self.flat(0.0, 40.0)).norm().at(0.0) * 0.8;
                    self.s.mesh.boxed(tex::STONE, Xf { t: xf.t + out, ..xf }, v3(0.35, 0.65, 0.62), 3.0, tint);
                }
            }
        }
        for (k, c) in corner.iter().enumerate() {
            let top = if k == 3 { 5.2 } else { r.range(9.4, 11.4) };
            let base = low(self.w, *c);
            let o = c.at(0.0) - self.o;
            let sides = if self.far { 8 } else { 20 };
            let tint = shade(stone, r.range(0.92, 1.04));
            let line = [(base, 4.0), (y0 + 1.0, 3.6), (y0 + top, 3.3), (y0 + top, 3.7), (y0 + top + 0.9, 3.7), (y0 + top + 0.9, 3.1), (y0 + top + 0.1, 3.1), (y0 + top + 0.1, 0.02)];
            self.drum(o, &line, sides, tint);
            self.solid([(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| *c + v2(x, z) * 3.1), base, y0 + top + 0.9);
        }
        // The keep, open to the sky on one side.
        let (c, ax, az) = (self.flat(4.0, 48.0), self.f.x.xz(), self.f.z.xz());
        for (a, b, h) in [
            ((-1.0, -1.0), (-0.25, -1.0), 15.0),
            ((0.25, -1.0), (1.0, -1.0), 15.4),
            ((1.0, -1.0), (1.0, 1.0), 16.2),
            ((-1.0, 1.0), (-1.0, -1.0), 13.0),
            ((1.0, 1.0), (0.1, 1.0), 14.0),
            ((0.1, 1.0), (-1.0, 1.0), 8.5),
        ] {
            let p = |q: (f32, f32)| c + ax * (q.0 * 5.6) + az * (q.1 * 5.6);
            self.wall(p(a), p(b), 1.5, y0 - 3.0, y0 + h, tex::STONE, shade(stone, 0.95));
        }
        let door = |s: f32| c + ax * (s * 1.6) - az * 5.6;
        self.wall(door(-1.0), door(1.0), 1.5, y0 + 3.0, y0 + 15.2, tex::STONE, shade(stone, 0.95));
        for _ in 0..9 {
            let (x, z) = (r.range(-20.0, 20.0), r.range(24.0, 58.0));
            self.prop(props::BOULDER, x, z, r.f() * TAU, r.range(0.35, 0.8), v3(1.1, 1.02, 0.9));
        }
        self.s.lamps.push(self.flat(0.0, 17.0).at(y0 + 3.6));
    }
    /// Steps along the inner face of the wall from `a` to `b`, up to its walkway.
    fn stair(&mut self, a: V2, b: V2, base: f32, top: f32, col: [u8; 4]) {
        let along = (b - a).norm();
        let mid = self.flat(0.0, 40.0);
        let inward = along.perp() * (mid - a).dot(along.perp()).signum();
        let foot = a + along * 5.2 + inward * 1.8;
        let rise = top - self.w.height(foot);
        let n = (rise / 0.34).ceil().max(1.0);
        let run = (((b - a).len() - 10.4) / n).min(0.44);
        for i in 0..n as usize {
            let p = foot + along * (i as f32 * run);
            let y = top - rise * (1.0 - (i as f32 + 1.0) / n);
            self.wall(p, p + along * (run + 0.02), 1.4, base, y, tex::STONE, shade(col, 0.96 + 0.06 * unit(hash2(i as i32, 3, 8))));
            self.tread();
        }
    }
    /// Masonry turned about an upright axis, with stones as large as those of the walls.
    fn drum(&mut self, o: V3, line: &[(f32, f32)], sides: usize, col: [u8; 4]) {
        let dir = |i: usize| heading(i as f32 / sides as f32 * TAU);
        for ((y0, r0), (y1, r1)) in line.iter().zip(line.iter().skip(1)) {
            for i in 0..sides {
                let (a, b) = (dir(i), dir(i + 1));
                let p = [o + a * *r0 + UP * *y0, o + b * *r0 + UP * *y0, o + b * *r1 + UP * *y1, o + a * *r1 + UP * *y1];
                let turn = |k: V3| v3(k.x * (y1 - y0), r0 - r1, k.z * (y1 - y0)).norm();
                let (h, l) = (((y1 - y0).powi(2) + (r1 - r0).powi(2)).sqrt() / 3.0, r0.max(*r1) * TAU / 3.0 / sides as f32);
                let (u0, u1) = (i as f32 * l, (i + 1) as f32 * l);
                let first = self.s.mesh.verts.len() as u32;
                for (q, n, uv) in [(p[0], a, [u0, h]), (p[1], b, [u1, h]), (p[2], b, [u1, 0.0]), (p[3], a, [u0, 0.0])] {
                    self.s.mesh.vert(q, turn(n), uv, col, 1.0);
                }
                let out = (p[1] - p[0]).cross(p[3] - p[0]).dot(turn(a)) >= 0.0;
                let [b1, c1] = if out { [first + 1, first + 3] } else { [first + 3, first + 1] };
                self.s.mesh.tri(tex::STONE, [first, b1, first + 2]);
                self.s.mesh.tri(tex::STONE, [first, first + 2, c1]);
            }
        }
    }
    fn theatre(&mut self, r: &mut Rng) {
        let marble = rgb(0.93, 0.9, 0.83, 0.14);
        let mid = self.flat(0.0, 36.0);
        let y = self.w.height(mid);
        let c = mid.at(y) - self.o;
        let (rows, seg) = (11, if self.far { 10 } else { 26 });
        let dir = |i: usize| {
            let a = lerp(-1.75, 1.75, i as f32 / seg as f32);
            self.f.dir(v3(a.sin(), 0.0, a.cos()))
        };
        for k in 0..rows {
            let (r0, r1) = (10.0 + k as f32 * 1.35, 11.35 + k as f32 * 1.35);
            let (h0, h1) = (k as f32 * 0.5 - if k == 0 { 2.0 } else { 0.0 }, (k + 1) as f32 * 0.5);
            for i in 0..seg {
                // Stairs divide the seats, and some of the stone is gone.
                let worn = unit(hash2(i as i32, k, 9)) < 0.05;
                let sink = if worn { 0.22 } else { 0.0 };
                let (a, b) = (dir(i), dir(i + 1));
                let col = shade(marble, 0.86 + 0.16 * unit(hash2(k, i as i32, 4)));
                let mesh = &mut self.s.mesh;
                face(mesh, tex::STONE, [c + a * r0 + UP * h0, c + b * r0 + UP * h0, c + b * r0 + UP * (h1 - sink), c + a * r0 + UP * (h1 - sink)], -a, 2.4, col);
                face(mesh, tex::STONE, [c + a * r0 + UP * (h1 - sink), c + b * r0 + UP * (h1 - sink), c + b * r1 + UP * h1, c + a * r1 + UP * h1], UP, 2.4, col);
                if k + 1 == rows {
                    face(mesh, tex::STONE, [c + a * r1 + UP * h1, c + b * r1 + UP * h1, c + b * r1 - UP * 3.0, c + a * r1 - UP * 3.0], a, 3.0, shade(marble, 0.8));
                }
            }
            for i in [0, seg] {
                let d = dir(i);
                let out = if i == 0 { dir(0) - dir(1) } else { dir(seg) - dir(seg - 1) };
                face(&mut self.s.mesh, tex::STONE, [c + d * r0 - UP * 2.0, c + d * r1 - UP * 2.0, c + d * r1 + UP * h1, c + d * r0 + UP * h1], out, 3.0, shade(marble, 0.84));
            }
        }
        const PARTS: usize = 13;
        let edge = |i: usize, d: f32| {
            let a = lerp(-1.75, 1.75, i as f32 / PARTS as f32);
            mid + self.f.dir(v3(a.sin(), 0.0, a.cos())).xz() * d
        };
        let rings: Vec<([V2; 4], f32)> = (0..rows)
            .flat_map(|k| {
                let (r0, r1) = (10.0 + k as f32 * 1.35, 11.35 + k as f32 * 1.35);
                (0..PARTS).map(move |i| (i, r0, r1, (k + 1) as f32 * 0.5))
            })
            .map(|(i, r0, r1, h)| ([edge(i, r0), edge(i + 1, r0), edge(i + 1, r1), edge(i, r1)], h))
            .collect();
        for (q, h) in rings {
            self.solid(q, y - 2.0, y + h);
            self.tread();
        }
        // Stage and the colonnade behind it.
        for k in 0..9 {
            let x = k as f32 * 3.6 - 14.4;
            let p = self.at(x, 22.0);
            let tall = [7.2, 7.2, 3.1, 7.2, 7.2, 1.2, 5.0, 7.2, 2.2].at(k);
            self.column(p, tall, tall > 7.0, marble);
            self.s.posts.push((p + self.o, 0.75));
        }
        for x in [-12.6, -1.8, 12.6 - 25.2] {
            let (a, b) = (self.at(x - 1.8, 22.0), self.at(x + 1.8, 22.0));
            let top = a.y.max(b.y) + 7.75;
            let m = (a + b) * 0.5;
            self.s.mesh.boxed(tex::STONE, Xf { t: v3(m.x, top, m.z), ..self.f }, v3(2.3, 0.45, 0.6), 2.4, marble);
        }
        for _ in 0..if self.far { 0 } else { 8 } {
            // Drums where they fell.
            let p = self.at(r.range(-17.0, 17.0), r.range(12.0, 19.0));
            let d = heading(r.f() * TAU) * r.range(0.35, 0.7);
            self.s.mesh.tube(tex::STONE, &[(p + UP * 0.42 - d, 0.5), (p + UP * 0.42 + d, 0.48)], 14, shade(marble, r.range(0.8, 1.0)), true);
            self.s.posts.push((p + self.o, 0.6));
        }
        self.prop(props::CYPRESS, -23.0, 24.0, 0.4, 1.0, UP);
        self.prop(props::OLIVE, 24.0, 20.0, 1.4, 1.1, UP);
        self.prop(props::BENCH, 7.0, 9.0, 0.0, 1.0, UP);
    }
    fn column(&mut self, p: V3, tall: f32, whole: bool, col: [u8; 4]) {
        let m = &mut self.s.mesh;
        m.boxed(tex::STONE, Xf { t: p + UP * 0.1, ..self.f }, v3(0.72, 0.3, 0.72), 2.0, shade(col, 0.9));
        let sides = if self.far { 8 } else { 18 };
        let radius = |h: f32| lerp(0.56, 0.45, (h / 7.2).powi(2));
        let mut ring = vec![(p + UP * 0.4, 0.66), (p + UP * 0.6, 0.66), (p + UP * 0.7, radius(0.0))];
        ring.extend([0.33, 0.66, 1.0].map(|t| (p + UP * (0.7 + (tall - 0.7) * t), radius(tall * t))));
        if whole {
            ring.extend([(p + UP * (tall + 0.18), 0.62), (p + UP * (tall + 0.28), 0.62)]);
        }
        m.tube(tex::STONE, &ring, sides, col, true);
    }
    fn camp(&mut self, r: &mut Rng) {
        let fire = self.at(0.0, 26.0);
        let cloth = [[178, 74, 44, 20], [62, 104, 112, 20], [198, 152, 62, 20], [92, 116, 72, 20], [150, 60, 72, 20], [72, 84, 132, 20]];
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU + 0.5;
            let d = 11.5 + r.range(-1.0, 2.5);
            let p = self.at(a.sin() * d, 26.0 + a.cos() * d);
            let col = cloth.at(k);
            let look = (fire - p).xz().norm().at(0.0);
            if k % 2 == 0 {
                self.dome(p, look, col);
            } else {
                self.ridge(p, look, col);
            }
            self.s.posts.push((p + self.o, 1.5));
        }
        for k in 0..11 {
            let d = heading(k as f32 / 11.0 * TAU) * 0.72;
            self.s.mesh.tube(tex::ROCK, &[(fire + d - UP * 0.05, 0.17), (fire + d + UP * 0.12, 0.16), (fire + d + UP * 0.2, 0.06)], 6, rgb(0.6, 0.58, 0.55, 0.05), true);
        }
        for k in 0..5 {
            let d = heading(k as f32 / 5.0 * TAU + 0.3);
            self.s.mesh.tube(tex::BARK, &[(fire + d * 0.5 + UP * 0.06, 0.07), (fire + UP * 0.42, 0.05)], 6, rgb(0.5, 0.4, 0.32, 0.03), true);
        }
        self.s.posts.push((fire + self.o, 0.8));
        self.s.lamps.push(fire + self.o + UP * 0.9);
        for (a, kind) in [(0.0, props::BENCH), (2.1, props::BENCH), (4.2, props::BENCH)] {
            self.prop(kind, f32::sin(a) * 3.0, 26.0 + f32::cos(a) * 3.0, PI - a, 1.0, UP);
        }
        for (kind, x, z) in [(props::TABLE, 9.0, 12.0), (props::TABLE, 13.0, 14.5), (props::BIN, 5.5, 10.0)] {
            self.prop(kind, x, z, r.f() * TAU, 1.0, UP);
        }
        for k in 0..16 {
            let a = k as f32 / 16.0 * TAU + r.range(-0.12, 0.12);
            let d = r.range(23.0, 36.0);
            // No tree where the road comes in.
            if a.cos() > -0.8 {
                self.prop(if r.chance(0.6) { props::PINE } else { props::PLANE }, a.sin() * d, 26.0 + a.cos() * d, r.f() * TAU, r.range(0.8, 1.15), UP);
            }
        }
        let c = self.flat(-14.0, 11.0);
        self.hut(c, 2.4, 1.9);
    }
    fn dome(&mut self, p: V3, look: V3, col: [u8; 4]) {
        let m = &mut self.s.mesh;
        let rings: Vec<(V3, f32)> = (0..=7).map(|k| k as f32 / 7.0 * PI * 0.5).map(|a| (p + UP * (a.sin() * 1.35 - 0.04), a.cos() * 1.62)).collect();
        m.tube(tex::FABRIC, &rings, 18, col, false);
        // Door flap and the two crossing poles.
        let side = look.cross(UP);
        let flap = |x: f32, t: f32| p + look * ((t * 1.2).cos() * 1.68) + UP * ((t * 1.2).sin() * 1.38) + side * (x * (1.0 - t * 0.55));
        let dark = shade(col, 0.5);
        for k in 0..4 {
            let (a, b) = (k as f32 * 0.22 + 0.02, k as f32 * 0.22 + 0.24);
            face(m, tex::FABRIC, [flap(-0.5, a), flap(0.5, a), flap(0.5, b), flap(-0.5, b)], look, 1.0, dark);
        }
        for s in [-1.0, 1.0] {
            let d = (look + side * s).norm();
            let arc: Vec<(V3, f32)> = (0..=12).map(|k| k as f32 / 12.0 * PI).map(|a| (p + d * (a.cos() * 1.66) + UP * (a.sin() * 1.4), 0.018)).collect();
            m.tube(tex::FLAT, &arc, 5, [58, 60, 64, 180], false);
        }
    }
    fn ridge(&mut self, p: V3, look: V3, col: [u8; 4]) {
        let m = &mut self.s.mesh;
        let side = look.cross(UP);
        let at = |x: f32, y: f32, z: f32| p + side * x + UP * y + look * z;
        for s in [-1.0, 1.0] {
            // The cloth hangs a little between ridge and pegs.
            let run = |z: f32| [at(0.0, 1.62, z), at(s * 0.52, 0.86, z * 0.985), at(s * 1.2, 0.02, z)];
            let (a, b) = (run(-1.6), run(1.6));
            for k in 0..2 {
                let q = [a.at(k), b.at(k), b.at(k + 1), a.at(k + 1)];
                face(m, tex::FABRIC, q, side * s + UP, 1.0, col);
                face(m, tex::FABRIC, q, -(side * s + UP), 1.0, shade(col, 0.6));
            }
            for z in [-1.0, 1.0] {
                m.tube(tex::FLAT, &[(at(s * 1.2, 0.02, z * 1.6), 0.01), (at(s * 1.9, 0.0, z * 1.9), 0.01)], 4, [210, 206, 190, 40], false);
            }
        }
        face(m, tex::FABRIC, [at(-1.2, 0.02, -1.6), at(1.2, 0.02, -1.6), at(0.0, 1.62, -1.6), at(0.0, 1.62, -1.6)], -look, 1.0, shade(col, 0.85));
        face(m, tex::FABRIC, [at(-1.2, 0.02, 1.5), at(-0.12, 0.02, 1.5), at(0.0, 1.6, 1.5), at(0.0, 1.6, 1.5)], look, 1.0, shade(col, 0.85));
        for z in [-1.62, 1.62] {
            m.tube(tex::WOOD, &[(at(0.0, 0.0, z), 0.025), (at(0.0, 1.7, z), 0.022)], 6, [150, 122, 84, 30], true);
        }
    }
    fn glasshouses(&mut self, r: &mut Rng) {
        const LONG: f32 = 44.0;
        const WIDE: f32 = 4.4;
        const TALL: f32 = 3.5;
        let film = rgb(0.87, 0.91, 0.89, 0.34);
        for k in 0..5 {
            let x = k as f32 * 12.5 - 25.0;
            let base = [0.0, 0.5, 1.0].map(|t| self.w.height(self.flat(x, 14.0 + t * LONG))).into_iter().fold(f32::MAX, f32::min) - 0.1;
            let (f, o) = (self.f, self.o);
            let arch = move |t: f32, z: f32, grow: f32| {
                let a = t * PI;
                let p = f.point(v3(x - a.cos() * (WIDE + grow), 0.0, z)).xz();
                p.at(base + a.sin().max(0.0).powf(0.72) * (TALL + grow)) - o
            };
            let (bays, ribs) = if self.far { (1, 6) } else { (11, 12) };
            let step = LONG / bays as f32;
            for b in 0..bays {
                let (z0, z1) = (14.0 + b as f32 * step, 14.0 + (b + 1) as f32 * step);
                for i in 0..ribs {
                    let (t0, t1) = (i as f32 / ribs as f32, (i + 1) as f32 / ribs as f32);
                    let out = arch(t0, z0, 1.0) - arch(t0, z0, 0.0);
                    let tone = shade(film, 0.95 + 0.07 * unit(hash2(b, i, k)));
                    face(&mut self.s.mesh, tex::FLAT, [arch(t0, z0, 0.0), arch(t0, z1, 0.0), arch(t1, z1, 0.0), arch(t1, z0, 0.0)], out, 2.0, tone);
                }
                if !self.far {
                    let hoop: Vec<(V3, f32)> = (0..=10).map(|i| (arch(i as f32 / 10.0, z0, 0.03), 0.035)).collect();
                    self.s.mesh.tube(tex::FLAT, &hoop, 5, [150, 158, 160, 200], false);
                }
            }
            for (z, out) in [(14.0, -self.f.z), (14.0 + LONG, self.f.z)] {
                for i in 0..ribs / 2 {
                    let (t0, t1) = (i as f32 / ribs as f32, (i + 1) as f32 / ribs as f32);
                    face(&mut self.s.mesh, tex::FLAT, [arch(t0, z, 0.0), arch(1.0 - t0, z, 0.0), arch(1.0 - t1, z, 0.0), arch(t1, z, 0.0)], out, 2.0, shade(film, 0.9));
                }
            }
            let gate = Xf { t: self.flat(x, 13.96).at(base + 1.1) - self.o, ..self.f };
            self.s.mesh.boxed(tex::FLAT, gate, v3(0.95, 1.1, 0.03), 1.0, rgb(0.42, 0.5, 0.46, 0.3));
            let q = [(-WIDE, 14.0), (WIDE, 14.0), (WIDE, 14.0 + LONG), (-WIDE, 14.0 + LONG)].map(|(a, z)| self.flat(x + a, z));
            self.solid(q, base - 1.0, base + TALL);
        }
        let tank = self.at(34.0, 18.0);
        self.s.mesh.tube(tex::METAL, &[(tank - UP, 2.1), (tank + UP * 3.4, 2.1), (tank + UP * 4.0, 0.0)], 20, rgb(0.42, 0.52, 0.48, 0.3), false);
        self.s.posts.push((tank + self.o, 2.2));
        if !self.far {
            for k in 0..14 {
                let p = self.at(r.range(9.0, 15.0), r.range(6.0, 10.0));
                let xf = Xf { t: p + UP * 0.17, ..Xf::yaw(r.f() * TAU, V3::default()) };
                let tone = shade([172, 132, 84, 20], r.range(0.85, 1.1));
                for (o, h) in [
                    (v3(0.0, -0.14, 0.0), v3(0.3, 0.015, 0.2)),
                    (v3(0.29, 0.0, 0.0), v3(0.012, 0.15, 0.2)),
                    (v3(-0.29, 0.0, 0.0), v3(0.012, 0.15, 0.2)),
                    (v3(0.0, 0.0, 0.19), v3(0.3, 0.15, 0.012)),
                    (v3(0.0, 0.0, -0.19), v3(0.3, 0.15, 0.012)),
                ] {
                    self.s.mesh.boxed(tex::WOOD, xf.then(Xf::at(o)), h, 1.0, tone);
                }
                let ripe = if k % 3 == 0 { [196, 62, 38, 90] } else { [212, 128, 44, 90] };
                for i in 0..6 {
                    let c = xf.point(v3((i % 3) as f32 * 0.17 - 0.17, 0.02, (i / 3) as f32 * 0.17 - 0.08));
                    self.s.mesh.tube(tex::FLAT, &[(c - UP * 0.07, 0.04), (c, 0.08), (c + UP * 0.07, 0.03)], 7, ripe, true);
                }
            }
        }
        self.s.lamps.push(self.flat(0.0, 11.0).at(self.w.height(self.flat(0.0, 11.0)) + 4.0));
    }
}

impl Game {
    /// Puts the player before the seats of the theatre or the lowest step of the castle's stair.
    #[cfg(feature = "probe")]
    pub fn probe_climb(&mut self, name: &str) {
        let Some(p) = self.world.places.iter().find(|p| p.name.starts_with(name)) else { return };
        let f = front(&self.world, p);
        let mut at = (f.point(v3(0.0, 0.0, 42.0)).xz(), f.z);
        let mut steps: Vec<(f32, V2)> = self.streamer.around(at.0, 1).flat_map(|t| &t.solids).filter(|s| s.top && (s.q[0] - s.q[2]).len() < 2.0).map(|s| (s.hi, (s.q[0] + s.q[2]) * 0.5)).collect();
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let [a, b, ..] = steps[..] {
            let d = (b.1 - a.1).norm();
            at = (a.1 - d * 0.75, d.at(0.0));
        }
        println!("  {} tops", self.streamer.around(at.0, 1).flat_map(|t| &t.solids).filter(|s| s.top).count());
        println!("  {} at {:.1}, {} steps, now {:?}", p.name, self.world.height(at.0), steps.len(), self.me.pos);
        self.me.pos = at.0.at(self.world.ground(at.0).0);
        self.me.look = v2(yaw_of(at.1), 0.0);
        (self.riding, self.room) = (None, None);
    }
    /// Blades that turn on every wind farm in sight.
    pub fn draw_sites(&self, s: &mut Scene) {
        let eye = self.cam.t;
        for p in self.world.places.iter().filter(|p| p.kind == Kind::Wind) {
            let c = self.world.node(ni(p.node.0, p.node.1));
            if (c - eye.xz()).len() > 90.0 * CELL {
                continue;
            }
            for (k, t) in turbines(&self.world, p).into_iter().enumerate() {
                let hub = Xf { t: t.t + UP * (TOWER + 1.2) - t.z * 3.6, x: -t.x, z: -t.z, ..t };
                let turn = Xf::axis(AHEAD, self.age * (0.95 + k as f32 * 0.04) + k as f32 * 1.7);
                s.objects.push(Object { mesh: self.rotor.clone(), xf: hub.then(turn), tint: [1.0; 4], shadow: true, emissive: 0.0 });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_site_has_a_shape_and_a_road() {
        let w = World::generate();
        for kind in [Kind::Wind, Kind::Mast, Kind::Castle, Kind::Ruins, Kind::Camp, Kind::Glasshouse] {
            let list: Vec<_> = w.places.iter().filter(|p| p.kind == kind).collect();
            assert!(!list.is_empty(), "no {kind:?}");
            for p in list {
                let s = emit(&w, p, V3::default(), 0);
                assert!(!s.mesh.is_empty() && w.neighbours(ni(p.node.0, p.node.1)).next().is_some(), "{}", p.name);
                let low = s.mesh.verts.iter().all(|v| v.pos.iter().all(|x| x.is_finite()));
                assert!(low, "{}", p.name);
            }
        }
    }
}
