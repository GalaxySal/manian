//! The football grounds: where they stand, their stands, seats and floodlights, and the crowd on match days.
use crate::chunk::Solid;
use crate::ffi::Instance;
use crate::league::{CLUBS, GROUNDS};
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, rgb, shade};
use crate::render::{Buffer, instances};
use crate::sites::face;
use crate::tex;
use crate::wear::sign;
use crate::world::{Kind, Place, World, ni};
use std::rc::Rc;

/// Half the length and half the width of the pitch, and of a goal.
pub const PITCH: V2 = v2(48.0, 31.0);
pub const POST: f32 = 3.66;
pub const BAR: f32 = 2.44;
/// Corner points the stands bend around; everything else is measured outwards from them.
const CORE: V2 = v2(43.5, 26.5);
pub const RAIL: f32 = 8.0;
const FIRST: f32 = 9.8;
const ROWS: usize = 13;
const DEEP: f32 = 0.8;
const RISE: f32 = 0.4;
pub const WALL: f32 = 20.6;
const PARAPET: f32 = 7.2;
/// Middle of the pitch, from the end of the road.
const REACH: f32 = 84.0;
/// The ways in on the side of the road, and half their width.
pub const GATE: f32 = 16.0;
const HALF_GATE: f32 = 2.0;
pub const BOOTH: V3 = v3(0.0, 0.0, -51.6);
pub const MASTS: [V2; 4] = [v2(-62.0, -52.0), v2(62.0, -52.0), v2(62.0, 52.0), v2(-62.0, 52.0)];
const MAST: f32 = 29.0;
/// Colours of the crowd come in groups of neighbouring sections, drawn one by one.
const BLOCKS: usize = 28;
const SPAN: f32 = 24.0;

/// Middle of the pitch, with x along it and z leading away from the road.
pub fn frame(w: &World, p: &Place) -> Xf {
    let n = ni(p.node.0, p.node.1);
    let a = w.away(n);
    let c = w.node(n) + a * REACH;
    Xf::yaw(yaw_of(-a.at(0.0)), c.at(w.height(c) + 0.03))
}
pub fn all(w: &World) -> impl Iterator<Item = &Place> {
    w.places.iter().filter(|p| p.kind == Kind::Stadium)
}
/// How far out a point lies, counted like `RAIL` and `WALL`.
pub fn out(p: V2) -> f32 {
    let q = v2(p.x.abs() - CORE.x, p.y.abs() - CORE.y);
    if q.x > 0.0 && q.y > 0.0 { q.len() } else { q.x.max(q.y) }
}

#[derive(Clone, Copy)]
struct Section {
    a: V2,
    b: V2,
    na: V2,
    nb: V2,
    gate: bool,
}
impl Section {
    /// A point of the section `off` out from the core, `t` along it.
    fn at(&self, t: f32, off: f32) -> V2 {
        (self.a + self.na * off).lerp(self.b + self.nb * off, t)
    }
    fn quad(&self, from: f32, to: f32) -> [V2; 4] {
        [self.at(0.0, from), self.at(1.0, from), self.at(1.0, to), self.at(0.0, to)]
    }
    fn normal(&self) -> V2 {
        (self.na + self.nb).norm()
    }
}
/// The ring of stands, starting at the corner on the left of the road.
fn ring() -> Vec<Section> {
    let mut out = Vec::new();
    let mut run = |from: V2, to: V2, n: V2, gates: &[f32]| {
        let long = (to - from).len();
        let mut cuts = vec![0.0];
        for g in gates {
            cuts.extend([long * 0.5 + g - HALF_GATE, long * 0.5 + g + HALF_GATE]);
        }
        cuts.push(long);
        for (k, (a, b)) in cuts.iter().zip(cuts.iter().skip(1)).enumerate() {
            let gate = k % 2 == 1;
            let parts = if gate { 1 } else { ((b - a) / 4.6).ceil().max(1.0) as usize };
            for i in 0..parts {
                let at = |i: usize| from.lerp(to, lerp(*a, *b, i as f32 / parts as f32) / long);
                out.push(Section { a: at(i), b: at(i + 1), na: n, nb: n, gate });
            }
        }
    };
    let c = CORE;
    run(v2(-c.x, -c.y), v2(c.x, -c.y), v2(0.0, -1.0), &[-GATE, GATE]);
    run(v2(c.x, -c.y), v2(c.x, c.y), v2(1.0, 0.0), &[0.0]);
    run(v2(c.x, c.y), v2(-c.x, c.y), v2(0.0, 1.0), &[]);
    run(v2(-c.x, c.y), v2(-c.x, -c.y), v2(-1.0, 0.0), &[0.0]);
    let straight = out;
    let mut all: Vec<Section> = Vec::new();
    for (i, s) in straight.iter().enumerate() {
        all.push(*s);
        let next = straight.at_or(i + 1);
        if next.na != s.nb {
            for k in 0..5 {
                let dir = |k: usize| {
                    let (sn, cs) = (k as f32 / 5.0 * PI * 0.5).sin_cos();
                    s.nb * cs + next.na * sn
                };
                all.push(Section { a: s.b, b: s.b, na: dir(k), nb: dir(k + 1), gate: false });
            }
        }
    }
    all
}
trait Wrap {
    fn at_or(&self, i: usize) -> Section;
}
impl Wrap for Vec<Section> {
    fn at_or(&self, i: usize) -> Section {
        self.get(i % self.len().max(1)).copied().unwrap_or(Section { a: V2::default(), b: V2::default(), na: V2::default(), nb: V2::default(), gate: false })
    }
}
fn level(row: usize) -> f32 {
    0.5 + row as f32 * RISE
}

/// Height of the row under a point `off` out from the core, if there is one.
pub fn row(off: f32) -> Option<f32> {
    (FIRST..WALL).contains(&off).then(|| level((((off - FIRST) / DEEP) as usize).min(ROWS - 1)))
}
/// Steps, walls and rails to stand on and bump into.
pub fn solids(w: &World, p: &Place) -> Vec<Solid> {
    let f = frame(w, p);
    let mut out = Vec::new();
    let mut add = |q: [V2; 4], lo: f32, hi: f32, top: bool| out.push(Solid { q: q.map(|c| f.point(c.at(0.0)).xz()), lo: f.t.y + lo, hi: f.t.y + hi, top });
    // Straight neighbours count as one, in lengths that still belong to the ground they stand on.
    let mut runs: Vec<Section> = Vec::new();
    for s in ring() {
        match runs.last_mut() {
            Some(l) if !l.gate && !s.gate && l.nb == s.na && s.na == s.nb && l.na == l.nb && (s.b - l.a).len() < 24.0 => l.b = s.b,
            _ => runs.push(s),
        }
    }
    for s in runs {
        if s.gate {
            let q = [s.at(0.0, WALL), s.at(1.0, WALL), s.at(1.0, WALL + 0.4), s.at(0.0, WALL + 0.4)];
            add(q, 3.3, PARAPET, false);
            continue;
        }
        add(s.quad(RAIL - 0.1, RAIL + 0.1), -1.0, 1.0, false);
        for r in 0..ROWS {
            let off = FIRST + r as f32 * DEEP;
            add(s.quad(off, off + DEEP + if r + 1 == ROWS { 0.5 } else { 0.0 }), -1.0, level(r), true);
        }
        add(s.quad(WALL, WALL + 0.4), -1.0, PARAPET, false);
    }
    add([v2(-3.0, -50.6), v2(3.0, -50.6), v2(3.0, -47.4), v2(-3.0, -47.4)], -1.0, 3.2, false);
    out
}
pub fn posts(w: &World, p: &Place) -> Vec<(V3, f32)> {
    let f = frame(w, p);
    let goals = [-1.0, 1.0].into_iter().flat_map(|x| [-POST, POST].map(|z| (v3(x * PITCH.x, 0.0, z), 0.1)));
    let bollards = [-GATE, GATE].into_iter().flat_map(|x| [-1.0, 0.0, 1.0].map(|k| (v3(x + k * 1.35, 0.0, -CORE.y - WALL - 1.6), 0.12)));
    MASTS.iter().map(|m| (m.at(0.0), 0.8)).chain(goals).chain(bollards).map(|(c, r)| (f.point(c), r)).collect()
}

fn hue(c: u32, gloss: u8) -> [u8; 4] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, gloss]
}

/// One ground ready to be drawn.
pub struct Stage {
    pub place: usize,
    /// Steps, walls and grass, then the seats of each side; the last is all of it seen from afar.
    pub near: Shared,
    pub seats: Vec<(Shared, V3)>,
    pub far: Shared,
    /// The panels of the floodlights.
    pub glow: Shared,
}
impl Stage {
    pub fn new(place: usize) -> Self {
        let up = |m: Mesh| Rc::new(m.upload());
        let mut seats: Vec<(Mesh, V3, f32)> = (0..8).map(|_| (Mesh::default(), V3::default(), 0.0)).collect();
        let all = ring();
        for (i, s) in all.iter().enumerate().filter(|s| !s.1.gate) {
            let Some(part) = seats.get_mut(i * 8 / all.len()) else { continue };
            part.1 += s.at(0.5, 15.0).at(3.0);
            part.2 += 1.0;
            chairs(&mut part.0, s, place);
        }
        let mut glow = Mesh::default();
        for m in MASTS {
            let look = (-m).norm();
            let side = look.perp();
            for r in 0..3 {
                for c in 0..5 {
                    let p = (m + look * 0.55 + side * (c as f32 - 2.0) * 1.05).at(MAST + r as f32 * 1.0 - 0.6 - 0.2 * r as f32);
                    let (x, y) = (side.at(0.0) * 0.4, v3(-look.x * 0.12, 0.38, -look.y * 0.12));
                    face(&mut glow, tex::FLAT, [p - x - y, p + x - y, p + x + y, p - x + y], look.at(-0.5), 1.0, [255, 252, 240, 60]);
                }
            }
        }
        Self { place, near: up(build(place, false)), seats: seats.into_iter().map(|(m, c, n)| (up(m), c * (1.0 / f32::max(n, 1.0)))).collect(), far: up(build(place, true)), glow: up(glow) }
    }
}
/// Clubs that share a ground.
fn hosts(place: usize) -> [(u32, u32); 2] {
    [0, 1].map(|k| CLUBS.get(place * 2 + k).map_or((0, 0), |c| (c.shirt, c.trim)))
}
fn chairs(m: &mut Mesh, s: &Section, place: usize) {
    let [(a, _), (b, _)] = hosts(place);
    let n = s.normal();
    for r in 0..ROWS {
        let off = FIRST + r as f32 * DEEP + 0.42;
        let wide = (s.at(1.0, off) - s.at(0.0, off)).len();
        let count = (wide / 0.56).floor().max(1.0);
        for k in 0..count as usize {
            let t = (k as f32 + 0.5) / count;
            let c = s.at(t, off);
            let side = (s.at(1.0, off) - s.at(0.0, off)).norm() * 0.22;
            let y = level(r);
            // Both clubs share the seats: a band of the second one runs through the first one's colour.
            let col = if (4..8).contains(&r) { b } else { a };
            let col = shade(hue(col, 90), 0.88 + 0.2 * unit(hash2(k as i32 + r as i32 * 40, (s.a.x * 7.0 + s.a.y * 13.0) as i32, 5)));
            let p = |x: f32, h: f32, z: f32| (c + side * x + n * z).at(y + h);
            face(m, tex::FLAT, [p(-1.0, 0.42, -0.2), p(1.0, 0.42, -0.2), p(1.0, 0.4, 0.2), p(-1.0, 0.4, 0.2)], UP, 1.0, col);
            let back = [p(-1.0, 0.4, 0.2), p(1.0, 0.4, 0.2), p(0.9, 0.8, 0.27), p(-0.9, 0.8, 0.27)];
            face(m, tex::FLAT, back, -n.at(0.0), 1.0, col);
            face(m, tex::FLAT, back, n.at(0.0), 1.0, shade(col, 0.7));
            face(m, tex::FLAT, [p(-0.15, 0.0, 0.05), p(0.15, 0.0, 0.05), p(0.15, 0.4, 0.05), p(-0.15, 0.4, 0.05)], -n.at(0.0), 1.0, [70, 74, 78, 120]);
        }
    }
}
fn build(place: usize, far: bool) -> Mesh {
    let mut m = Mesh::default();
    let concrete = rgb(0.72, 0.71, 0.68, 0.06);
    let steel = rgb(0.66, 0.69, 0.71, 0.45);
    let [(a, at), (b, bt)] = hosts(place);
    let up = if far { 0.14 } else { 0.022 };
    let flat = |m: &mut Mesh, q: [V2; 4], y: f32, mat: usize, scale: f32, col: [u8; 4]| face(m, mat, q.map(|p| p.at(y)), UP, scale, col);
    // Grass in mown stripes, cut in tiles so that its texture keeps its size.
    let half = v2(CORE.x + RAIL, CORE.y + RAIL);
    let (nx, nz) = if far { (16, 2) } else { (16, 12) };
    for i in 0..nx {
        let col = if i % 2 == 0 { rgb(0.72, 0.9, 0.62, 0.05) } else { rgb(0.58, 0.77, 0.5, 0.05) };
        for j in 0..nz {
            let at = |i: i32, j: i32| v2(lerp(-half.x, half.x, i as f32 / nx as f32), lerp(-half.y, half.y, j as f32 / nz as f32));
            flat(&mut m, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], 0.0, tex::GRASS, 3.0, col);
        }
    }
    let mut line = |a: V2, b: V2| {
        let d = (b - a).norm() * 0.06;
        let n = d.perp();
        flat(&mut m, [a - d - n, b + d - n, b + d + n, a - d + n], up, tex::FLAT, 1.0, rgb(0.93, 0.94, 0.92, 0.04));
    };
    let mut frame = |x: f32, z: f32, x1: f32| {
        for s in [-1.0, 1.0] {
            line(v2(x * s, -z), v2(x1 * s, -z));
            line(v2(x1 * s, -z), v2(x1 * s, z));
            line(v2(x1 * s, z), v2(x * s, z));
        }
    };
    frame(PITCH.x, 17.5, PITCH.x - 14.5);
    frame(PITCH.x, 8.4, PITCH.x - 5.0);
    frame(0.0, PITCH.y, PITCH.x);
    line(v2(0.0, -PITCH.y), v2(0.0, PITCH.y));
    let turn = |c: V2, r: f32, from: f32, to: f32, line: &mut dyn FnMut(V2, V2)| {
        let n = if far { 10 } else { 28 };
        let p = |i: usize| c + v2((lerp(from, to, i as f32 / n as f32) * TAU).cos(), (lerp(from, to, i as f32 / n as f32) * TAU).sin()) * r;
        for i in 0..n {
            line(p(i), p(i + 1));
        }
    };
    turn(V2::default(), 8.6, 0.0, 1.0, &mut line);
    turn(v2(PITCH.x - 10.2, 0.0), 8.6, 0.335, 0.665, &mut line);
    turn(v2(10.2 - PITCH.x, 0.0), 8.6, -0.165, 0.165, &mut line);
    for x in [0.0, PITCH.x - 10.2, 10.2 - PITCH.x] {
        turn(v2(x, 0.0), 0.03, 0.0, 1.0, &mut line);
    }
    for s in [-1.0f32, 1.0] {
        let p = |z: f32, y: f32, d: f32| v3(s * (PITCH.x + d), y, z);
        let white = rgb(0.94, 0.95, 0.95, 0.5);
        let r = 0.06;
        m.tube(tex::FLAT, &[(p(-POST, 0.0, 0.0), r), (p(-POST, BAR, 0.0), r)], 8, white, false);
        m.tube(tex::FLAT, &[(p(POST, 0.0, 0.0), r), (p(POST, BAR, 0.0), r)], 8, white, false);
        m.tube(tex::FLAT, &[(p(-POST - r, BAR, 0.0), r), (p(POST + r, BAR, 0.0), r)], 8, white, true);
        if far {
            continue;
        }
        // The net hangs from the bar to a frame at the back.
        let cord = [214, 218, 220, 30];
        let mut string = |a: V3, b: V3| m.tube(tex::FLAT, &[(a, 0.007), (b, 0.007)], 3, cord, false);
        for i in 0..=24 {
            let z = lerp(-POST, POST, i as f32 / 24.0);
            string(p(z, BAR, 0.0), p(z, BAR - 0.1, 0.9));
            string(p(z, BAR - 0.1, 0.9), p(z, 0.0, 1.9));
        }
        for i in 0..=9 {
            let t = i as f32 / 9.0;
            string(p(-POST, lerp(0.0, BAR - 0.1, t), lerp(1.9, 0.9, t)), p(POST, lerp(0.0, BAR - 0.1, t), lerp(1.9, 0.9, t)));
            for z in [-POST, POST] {
                string(p(z, lerp(0.0, BAR, t), 0.0), p(z, lerp(0.0, BAR - 0.1, t), lerp(1.9, 0.9, t)));
                string(p(z, 0.0, 1.9 * t), p(z, BAR - 0.1 * t, 0.9 * t));
            }
        }
    }
    let boards = [hue(a, 60), [28, 66, 112, 60], hue(b, 60), [24, 92, 96, 60], [40, 42, 46, 60]];
    for (i, s) in ring().iter().enumerate() {
        let n = s.normal().at(0.0);
        flat(&mut m, s.quad(RAIL, FIRST), up, tex::CONCRETE, 3.0, concrete);
        let upright = |m: &mut Mesh, off: f32, lo: f32, hi: f32, look: V3, mat: usize, scale: f32, col: [u8; 4]| {
            let (p, q) = (s.at(0.0, off), s.at(1.0, off));
            face(m, mat, [p.at(lo), q.at(lo), q.at(hi), p.at(hi)], look, scale, col);
        };
        // Paving outside.
        flat(&mut m, s.quad(WALL, WALL + 7.0), up * 0.5, tex::PAVING, 2.6, rgb(0.9, 0.88, 0.84, 0.12));
        for (off, look) in [(WALL, -n), (WALL + 0.4, n)] {
            let lo = if s.gate { 3.3 } else { 0.0 };
            if look == n || !s.gate {
                upright(&mut m, off, lo, PARAPET, look, tex::PLASTER, 4.0, rgb(0.86, 0.84, 0.79, 0.08));
            } else {
                upright(&mut m, off, lo, PARAPET, look, tex::CONCRETE, 3.0, concrete);
            }
        }
        // A band of either club round the outside.
        for (k, c) in [(0.0, a), (0.5, b)] {
            upright(&mut m, WALL + 0.43, 5.5 + k, 5.94 + k, n, tex::FLAT, 1.0, hue(c, 50));
        }
        flat(&mut m, s.quad(WALL, WALL + 0.4), PARAPET, tex::CONCRETE, 3.0, concrete);
        if s.gate {
            flat(&mut m, s.quad(FIRST, WALL + 0.4), up, tex::PAVING, 2.6, rgb(0.86, 0.84, 0.8, 0.12));
            face(&mut m, tex::CONCRETE, s.quad(WALL, WALL + 0.4).map(|p| p.at(3.3)), -UP, 3.0, concrete);
            continue;
        }
        let board = shade(boards.at(i / 3 % boards.len()), 1.0);
        upright(&mut m, RAIL - 0.08, 0.0, 0.95, -n, tex::FLAT, 1.0, board);
        upright(&mut m, RAIL + 0.08, 0.0, 0.95, n, tex::FLAT, 1.0, [96, 100, 104, 60]);
        flat(&mut m, s.quad(RAIL - 0.08, RAIL + 0.08), 0.95, tex::FLAT, 1.0, [150, 154, 158, 90]);
        if far {
            let (y0, y1) = (level(0), level(ROWS - 1));
            upright(&mut m, FIRST, 0.0, y0, -n, tex::CONCRETE, 3.0, concrete);
            for (r0, r1, c) in [(0usize, 4usize, a), (4, 8, b), (8, ROWS, a)] {
                let y = |r: usize| lerp(y0, y1 + RISE, r as f32 / ROWS as f32) + 0.3;
                let (p, q) = (FIRST + r0 as f32 * DEEP, FIRST + r1 as f32 * DEEP);
                face(&mut m, tex::FLAT, [s.at(0.0, p).at(y(r0)), s.at(1.0, p).at(y(r0)), s.at(1.0, q).at(y(r1)), s.at(0.0, q).at(y(r1))], UP, 1.0, shade(hue(c, 60), 0.82));
            }
        } else {
            for r in 0..ROWS {
                let off = FIRST + r as f32 * DEEP;
                let y = level(r);
                upright(&mut m, off, if r == 0 { 0.0 } else { y - RISE }, y, -n, tex::CONCRETE, 2.4, shade(concrete, 0.8));
                let end = if r + 1 == ROWS { WALL } else { off + DEEP };
                flat(&mut m, s.quad(off, end), y, tex::CONCRETE, 2.4, concrete);
            }
        }
    }
    // The cut ends of the steps beside every way in.
    let all = ring();
    for (i, s) in all.iter().enumerate().filter(|s| s.1.gate) {
        for (t, look) in [(0.0, s.a - s.b), (1.0, s.b - s.a)] {
            for r in 0..ROWS {
                let off = FIRST + r as f32 * DEEP;
                let end = if r + 1 == ROWS { WALL } else { off + DEEP };
                let (p, q) = (s.at(t, off), s.at(t, end));
                face(&mut m, tex::CONCRETE, [p.at(0.0), q.at(0.0), q.at(level(r)), p.at(level(r))], -look.at(0.0), 2.4, shade(concrete, 0.86));
            }
            if !far {
                let rail = |off: f32| s.at(t, off).at(level(((off - FIRST) / DEEP) as usize) + 0.95);
                m.tube(tex::FLAT, &[(rail(FIRST + 0.1), 0.03), (rail(WALL - 0.3), 0.03)], 6, steel, false);
                for r in (0..ROWS).step_by(3) {
                    let p = s.at(t, FIRST + r as f32 * DEEP + 0.1);
                    m.tube(tex::FLAT, &[(p.at(level(r)), 0.025), (p.at(level(r) + 0.95), 0.025)], 6, steel, false);
                }
            }
        }
        let n = s.normal();
        if n.y < -0.5 && !far {
            let word = if i < 10 { "MİSAFİR" } else { "EV SAHİBİ" };
            let xf = Xf { t: s.at(0.5, WALL + 0.46).at(4.0), ..Xf::yaw(0.0, V3::default()) };
            m.append(&sign(word, 0.62, [52, 54, 58, 40]), Xf { x: -xf.x, z: -xf.z, ..xf }, None);
        }
    }
    roof(&mut m, far, steel, [hue(a, 60), hue(b, 60)]);
    for t in MASTS {
        let look = (-t).norm();
        m.tube(tex::FLAT, &[(t.at(-0.5), 0.62), (t.at(MAST * 0.5), 0.42), (t.at(MAST), 0.28)], if far { 6 } else { 14 }, steel, false);
        let yaw = yaw_of(look.at(0.0));
        m.boxed(tex::FLAT, Xf::yaw(yaw, t.at(MAST + 0.4)).then(Xf::axis(v3(1.0, 0.0, 0.0), -0.2)), v3(2.8, 1.7, 0.18), 1.0, [70, 74, 78, 120]);
    }
    // The scoreboard stands behind the end away from the main gate.
    let x = CORE.x + WALL + 1.2;
    for z in [-4.4, 4.4] {
        m.tube(tex::FLAT, &[(v3(x, -0.5, z), 0.24), (v3(x, 9.0, z), 0.24)], 8, steel, false);
    }
    m.boxed(tex::FLAT, Xf::at(v3(x, 11.2, 0.0)), v3(0.35, 2.7, 6.4), 1.0, [24, 27, 30, 90]);
    m.boxed(tex::FLAT, Xf::at(v3(x, 14.0, 0.0)), v3(0.42, 0.14, 6.6), 1.0, hue(at, 70));
    // Ticket booth between the two gates, and the forecourt.
    let front = Xf { x: v3(-1.0, 0.0, 0.0), z: v3(0.0, 0.0, -1.0), y: UP, t: V3::default() };
    booth(&mut m, far, [hue(a, 40), hue(b, 40)]);
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 3.2, -49.4)), v3(3.4, 0.12, 2.2), 1.0, hue(a, 60));
    if !far {
        for (word, h, y, z) in [("GİŞE", 0.4, 2.7, -50.63), (GROUNDS.at(place), 0.95, 6.45, -47.6)] {
            m.append(&sign(&word.replace('i', "İ").replace('ı', "I").to_uppercase(), h, [46, 48, 52, 40]), Xf { t: v3(0.0, y - h * 0.5, z), ..front }, None);
        }
        for x in [-GATE, GATE] {
            for k in [-1.0, 0.0, 1.0] {
                let p = v3(x + k * 1.35, 0.0, -CORE.y - WALL - 1.6);
                m.tube(tex::FLAT, &[(p, 0.09), (p + UP * 0.9, 0.09), (p + UP * 0.96, 0.05)], 8, hue(bt, 90), true);
            }
        }
    }
    let (n, k) = if far { (2, 1) } else { (9, 5) };
    for i in 0..n {
        for j in 0..k {
            let at = |i: i32, j: i32| v2(lerp(-34.0, 34.0, i as f32 / n as f32), lerp(-REACH + 6.0, -53.4, j as f32 / k as f32));

            flat(&mut m, [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], up * 0.4, tex::ASPHALT, 5.0, rgb(0.78, 0.78, 0.8, 0.12));
        }
    }
    flat(&mut m, [v2(-5.0, -REACH + 1.0), v2(5.0, -REACH + 1.0), v2(5.0, -REACH + 6.0), v2(-5.0, -REACH + 6.0)], up * 0.4, tex::ASPHALT, 5.0, rgb(0.78, 0.78, 0.8, 0.12));
    if !far {
        for side in [-1.0, 1.0] {
            for i in 0..9 {
                let x = side * (9.0 + i as f32 * 2.9);
                flat(&mut m, [v2(x - 0.05, -62.0), v2(x + 0.05, -62.0), v2(x + 0.05, -57.2), v2(x - 0.05, -57.2)], 0.03, tex::FLAT, 1.0, rgb(0.9, 0.9, 0.87, 0.1));
            }
        }
    }
    m
}
/// The ticket booth: four walls with an opening over the counter, and the room behind it.
fn booth(m: &mut Mesh, far: bool, colours: [[u8; 4]; 2]) {
    let wall = rgb(0.86, 0.84, 0.79, 0.08);
    if far {
        m.boxed(tex::PLASTER, Xf::at(v3(0.0, 1.55, -49.0)), v3(3.0, 1.55, 1.6), 3.0, wall);
        return;
    }
    let mut slab = |c: V3, h: V3, col: [u8; 4], t: usize| m.boxed(t, Xf::at(c), h, 3.0, col);
    let front = -50.55;
    for x in [-2.25, 2.25] {
        slab(v3(x, 1.55, front), v3(0.75, 1.55, 0.05), wall, tex::PLASTER);
    }
    slab(v3(0.0, 0.5, front), v3(1.5, 0.5, 0.05), wall, tex::PLASTER);
    slab(v3(0.0, 2.65, front), v3(1.5, 0.45, 0.05), wall, tex::PLASTER);
    let inner = rgb(0.72, 0.7, 0.63, 0.08);
    for x in [-2.95, 2.95] {
        slab(v3(x, 1.55, -49.0), v3(0.05, 1.55, 1.5), inner, tex::PLASTER);
    }
    slab(v3(0.0, 1.55, -47.45), v3(3.0, 1.55, 0.05), inner, tex::PLASTER);
    slab(v3(0.0, 0.02, -49.0), v3(2.9, 0.02, 1.5), rgb(0.45, 0.42, 0.38, 0.2), tex::FLAT);
    slab(v3(0.0, 3.06, -49.0), v3(2.9, 0.03, 1.5), inner, tex::PLASTER);
    let wood = rgb(0.6, 0.46, 0.32, 0.2);
    // Counter through the opening, its frame, and shelves with shirts in both colours along the back.
    slab(v3(0.0, 1.03, -50.55), v3(1.62, 0.03, 0.36), wood, tex::WOOD);
    for x in [-1.53, 1.53] {
        slab(v3(x, 1.63, -50.6), v3(0.04, 0.6, 0.06), rgb(0.3, 0.31, 0.33, 0.5), tex::FLAT);
    }
    slab(v3(0.0, 2.24, -50.6), v3(1.57, 0.04, 0.06), rgb(0.3, 0.31, 0.33, 0.5), tex::FLAT);
    for y in [1.15, 1.75, 2.35] {
        slab(v3(0.0, y, -47.7), v3(2.3, 0.02, 0.18), wood, tex::WOOD);
        for i in 0..9 {
            let [p, q] = colours;
            slab(v3(-1.96 + i as f32 * 0.49, y + 0.09, -47.7), v3(0.17, 0.06, 0.13), if i % 2 == 0 { p } else { q }, tex::FABRIC);
        }
    }
    // Ticket printer, screen and a tray for coins.
    slab(v3(-0.95, 1.16, -50.35), v3(0.13, 0.1, 0.11), rgb(0.2, 0.21, 0.23, 0.4), tex::FLAT);
    slab(v3(-0.95, 1.275, -50.42), v3(0.05, 0.02, 0.006), [240, 238, 230, 20], tex::FLAT);
    slab(v3(0.95, 1.12, -50.3), v3(0.02, 0.06, 0.02), rgb(0.2, 0.21, 0.23, 0.4), tex::FLAT);
    slab(v3(0.95, 1.31, -50.3), v3(0.24, 0.15, 0.015), rgb(0.12, 0.13, 0.15, 0.6), tex::FLAT);
    slab(v3(0.3, 1.07, -50.72), v3(0.14, 0.012, 0.09), rgb(0.5, 0.5, 0.52, 0.8), tex::FLAT);
}
/// Slats that close the opening after hours.
pub fn shutter() -> Mesh {
    let mut m = Mesh::default();
    for i in 0..11 {
        m.boxed(tex::METAL, Xf::at(v3(0.0, 1.11 + i as f32 * 0.104, -50.58)).then(Xf::axis(v3(1.0, 0.0, 0.0), 0.12)), v3(1.5, 0.05, 0.012), 2.0, [150, 154, 156, 120]);
    }
    m
}
/// A roof over both long sides, held from behind.
fn roof(m: &mut Mesh, far: bool, steel: [u8; 4], edge: [[u8; 4]; 2]) {
    let sheet = rgb(0.8, 0.82, 0.82, 0.3);
    for (s, c) in [(-1.0f32, edge[0]), (1.0, edge[1])] {
        let at = |x: f32, off: f32, y: f32| v3(x, y, s * (CORE.y + off));
        let bays = if far { 1 } else { 6 };
        for i in 0..bays {
            let [x0, x1] = [i, i + 1].map(|i| lerp(-CORE.x, CORE.x, i as f32 / bays as f32));
            let q = [at(x0, 9.6, 11.4), at(x1, 9.6, 11.4), at(x1, 22.4, 12.8), at(x0, 22.4, 12.8)];
            face(m, tex::METAL, q, UP, 3.0, sheet);
            face(m, tex::METAL, q.map(|p| p - UP * 0.22), -UP, 3.0, shade(sheet, 0.7));
            face(m, tex::FLAT, [at(x0, 9.6, 11.0), at(x1, 9.6, 11.0), at(x1, 9.6, 11.6), at(x0, 9.6, 11.6)], v3(0.0, 0.0, -s), 1.0, c);
            face(m, tex::FLAT, [at(x0, 9.62, 11.0), at(x1, 9.62, 11.0), at(x1, 9.62, 11.6), at(x0, 9.62, 11.6)], v3(0.0, 0.0, s), 1.0, shade(c, 0.6));
            face(m, tex::FLAT, [at(x0, 22.4, 12.4), at(x1, 22.4, 12.4), at(x1, 22.4, 12.9), at(x0, 22.4, 12.9)], v3(0.0, 0.0, s), 1.0, c);
        }
        for i in 0..=6 {
            let x = lerp(-CORE.x + 0.3, CORE.x - 0.3, i as f32 / 6.0);
            // Columns grow out of the wall behind the last row, so nobody's view is blocked.
            m.tube(tex::FLAT, &[(at(x, WALL + 0.2, 0.0), 0.2), (at(x, WALL + 0.2, 12.4), 0.16)], if far { 4 } else { 10 }, steel, false);
            if !far {
                m.tube(tex::FLAT, &[(at(x, WALL + 0.2, 8.6), 0.08), (at(x, 14.0, 11.6), 0.08)], 6, steel, false);
                m.tube(tex::FLAT, &[(at(x, WALL + 0.2, 12.4), 0.1), (at(x, 9.8, 11.15), 0.07)], 6, steel, false);
            }
        }
    }
}

/// People in one part of the stands.
pub struct Block {
    pub buffer: Rc<Buffer>,
    pub count: u32,
    pub mid: V3,
    /// Follows the visitors.
    pub away: bool,
}
pub struct Crowd {
    pub blocks: Vec<Block>,
    pub span: f32,
}
/// Fills part of the seats of a ground, seen in its frame `f`.
pub fn crowd(f: Xf, seed: u32, (home, away): (usize, usize), share: f32) -> Crowd {
    let all = ring();
    let mut r = Rng::new(seed);
    let plain = [0x5a6470, 0x8d8a80, 0x3a4048, 0xb7ab94, 0x6a4a3c, 0x4c5a48, 0xd2ccbe];
    let mut lists: Vec<(Vec<Instance>, bool)> = Vec::new();
    lists.resize_with(BLOCKS, Default::default);
    for (i, s) in all.iter().enumerate().filter(|s| !s.1.gate) {
        let k = i * BLOCKS / all.len();
        // The visitors sit together at the end beyond the left-hand gate.
        let guest = k + 2 >= BLOCKS;
        let club = CLUBS.get(if guest { away } else { home });
        let Some((list, theirs)) = lists.get_mut(k) else { continue };
        *theirs = guest;
        // Room is left beside the ways in.
        let share = if (i.saturating_sub(2)..i + 3).any(|k| all.get(k).is_some_and(|s| s.gate)) { share * 0.25 } else { share };
        for row in 0..ROWS {
            let off = FIRST + row as f32 * DEEP + 0.42;
            let count = ((s.at(1.0, off) - s.at(0.0, off)).len() / 0.56).floor().max(1.0);
            for q in 0..count as usize {
                // Fuller towards the middle of each side and low down.
                if r.f() > share * (1.25 - row as f32 * 0.03) {
                    continue;
                }
                let p = s.at((q as f32 + 0.5) / count, off).at(level(row) + 0.42);
                let size = r.range(0.94, 1.06);
                let look = yaw_of(f.dir(-s.normal().at(0.0))) + r.range(-0.25, 0.25);
                let col = match (r.f(), club) {
                    (x, Some(c)) if x < 0.4 => c.shirt,
                    (x, Some(c)) if x < 0.52 => c.trim,
                    _ => r.pick(&plain),
                };
                let tone = |s: u32| (col >> s & 255) as f32 / 255.0;
                list.push(Instance { rows: Xf::yaw(look, f.point(p)).scaled(v3(size, size, size)).rows(), tint: [tone(16), tone(8), tone(0), r.range(0.72, 1.1)] });
            }
        }
    }
    let blocks = lists
        .into_iter()
        .filter(|l| !l.0.is_empty())
        .map(|(mut list, away)| {
            let n = list.len() as f32;
            let mid = list.iter().fold(V3::default(), |s, i| s + v3(i.rows[0][3], i.rows[1][3], i.rows[2][3])) * (1.0 / n);
            for i in &mut list {
                for (row, m) in i.rows.iter_mut().zip((mid - v3(SPAN * 0.5, 0.0, SPAN * 0.5)).arr()) {
                    row[3] -= m;
                }
            }
            Block { buffer: instances(&list), count: list.len() as u32, mid, away }
        })
        .collect();
    Crowd { blocks, span: SPAN }
}
/// Somebody sitting, measured from the seat; plain enough to be drawn a thousand times.
pub fn fan(far: bool) -> Mesh {
    let mut m = Mesh::default();
    let cloth = [PAINT[0], PAINT[1], PAINT[2], 30];
    let skin = [196, 150, 122, 40];
    let hair = [48, 38, 32, 20];
    if far {
        let ring = |y: f32, x: f32, z: f32| [v3(-x, y, z), v3(x, y, z), v3(x, y, -z), v3(-x, y, -z)];
        for (a, b, col) in [(ring(-0.05, 0.19, 0.13), ring(0.56, 0.21, 0.1), cloth), (ring(0.58, 0.075, 0.09), ring(0.84, 0.085, 0.1), skin)] {
            for k in 0..4 {
                let j = (k + 1) % 4;
                face(&mut m, tex::FLAT, [a.at(k), a.at(j), b.at(j), b.at(k)], (a.at(k) + a.at(j)) * 0.5 - UP * a.at(k).y, 1.0, col);
            }
        }
        face(&mut m, tex::FLAT, ring(0.84, 0.085, 0.1), UP, 1.0, hair);
    } else {
        m.tube(tex::FLAT, &[(v3(0.0, -0.06, 0.02), 0.16), (v3(0.0, 0.2, 0.03), 0.15), (v3(0.0, 0.44, 0.0), 0.19), (v3(0.0, 0.54, 0.0), 0.12), (v3(0.0, 0.58, 0.0), 0.05)], 8, cloth, false);
        m.tube(tex::FLAT, &[(v3(0.0, 0.54, 0.0), 0.05), (v3(0.0, 0.62, -0.015), 0.055), (v3(0.0, 0.7, -0.02), 0.09), (v3(0.0, 0.79, -0.01), 0.098)], 8, skin, false);
        m.tube(tex::FLAT, &[(v3(0.0, 0.76, 0.012), 0.104), (v3(0.0, 0.83, 0.01), 0.088), (v3(0.0, 0.87, 0.01), 0.03)], 8, hair, true);
        m.tube(tex::FLAT, &[(v3(0.0, 0.72, -0.108), 0.008), (v3(0.0, 0.69, -0.122), 0.014), (v3(0.0, 0.682, -0.105), 0.008)], 5, skin, true);
        m.tube(tex::FLAT, &[(v3(-0.026, 0.655, -0.092), 0.006), (v3(0.026, 0.655, -0.092), 0.006)], 5, [150, 88, 78, 60], true);
        for s in [-1.0, 1.0] {
            m.tube(tex::FLAT, &[(v3(s * 0.024, 0.727, -0.106), 0.007), (v3(s * 0.05, 0.727, -0.094), 0.007)], 5, [44, 36, 32, 120], true);
            m.tube(tex::FLAT, &[(v3(s * 0.02, 0.748, -0.107), 0.004), (v3(s * 0.056, 0.75, -0.092), 0.004)], 4, hair, true);
            m.tube(tex::FLAT, &[(v3(s * 0.088, 0.735, -0.01), 0.014), (v3(s * 0.1, 0.715, 0.0), 0.016), (v3(s * 0.088, 0.695, -0.008), 0.01)], 5, skin, true);
            m.tube(tex::FLAT, &[(v3(s * 0.12, 0.1, -0.24), 0.03), (v3(s * 0.1, 0.09, -0.31), 0.034), (v3(s * 0.09, 0.08, -0.36), 0.016)], 5, skin, true);
            m.tube(tex::FLAT, &[(v3(s * 0.12, -0.36, -0.42), 0.042), (v3(s * 0.125, -0.385, -0.52), 0.046), (v3(s * 0.13, -0.395, -0.62), 0.03)], 5, [40, 38, 38, 70], true);
            m.tube(tex::FLAT, &[(v3(s * 0.19, 0.47, 0.0), 0.055), (v3(s * 0.24, 0.23, 0.0), 0.045), (v3(s * 0.12, 0.1, -0.24), 0.035)], 5, cloth, true);
            m.tube(tex::FLAT, &[(v3(s * 0.1, 0.04, 0.0), 0.085), (v3(s * 0.12, 0.05, -0.42), 0.065), (v3(s * 0.12, -0.38, -0.44), 0.045)], 5, [54, 58, 68, 24], true);
        }
        smooth(&mut m);
    }
    // Leaves sway in the wind; these do not.
    for v in &mut m.verts {
        v.nrm[3] = 0;
    }
    m
}
fn smooth(m: &mut Mesh) {
    *m = crate::cars::smooth_normals(m, 0.5);
}
/// A referee's card, tinted when it is shown.
pub fn card() -> Mesh {
    let mut m = Mesh::default();
    m.boxed(tex::FLAT, Xf::at(v3(0.0, 0.11, 0.0)), v3(0.042, 0.06, 0.0015), 1.0, [255, 0, 255, 90]);
    m
}
/// The flag of a linesman, on its stick.
pub fn flag() -> Mesh {
    let mut m = Mesh::default();
    m.tube(tex::FLAT, &[(v3(0.0, -0.06, 0.0), 0.011), (v3(0.0, 0.5, 0.0), 0.009)], 6, [40, 42, 46, 80], true);
    for i in 0..6 {
        let at = |i: i32, y: f32| v3(0.01 + i as f32 * 0.055, y + 0.006 * (i as f32 * 1.4).sin(), 0.014 * (i as f32 * 1.1).sin());
        let q = [at(i, 0.22), at(i + 1, 0.22), at(i + 1, 0.49), at(i, 0.49)];
        let col = if i % 2 == 0 { [238, 118, 34, 60] } else { [240, 206, 52, 60] };
        face(&mut m, tex::FLAT, q, v3(0.0, 0.0, 1.0), 1.0, col);
        face(&mut m, tex::FLAT, q, v3(0.0, 0.0, -1.0), 1.0, col);
    }
    m
}
/// The ball: white panels with dark ones at the corners of an icosahedron.
pub fn ball() -> Mesh {
    let mut m = Mesh::default();
    let g = 0.5 * (1.0 + 5.0f32.sqrt());
    let mut spots = Vec::new();
    for a in [-1.0, 1.0] {
        for b in [-g, g] {
            spots.extend([v3(0.0, a, b), v3(a, b, 0.0), v3(b, 0.0, a)].map(V3::norm));
        }
    }
    let (rows, cols) = (22, 44);
    let p = |i: usize, j: usize| {
        let ((sa, ca), (sb, cb)) = ((i as f32 / rows as f32 * PI).sin_cos(), (j as f32 / cols as f32 * TAU).sin_cos());
        v3(sa * cb, ca, sa * sb)
    };
    for i in 0..rows {
        for j in 0..cols {
            let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            let c = (q[0] + q[1] + q[2] + q[3]).norm();
            let dark = spots.iter().any(|s| s.dot(c) > 0.935);
            let col = if dark { [40, 44, 52, 120] } else { [238, 238, 234, 120] };
            let base = m.verts.len() as u32;
            for v in q {
                m.vert(v * 0.11, v, [0.0; 2], col, 1.0);
            }
            m.tri(tex::FLAT, [base, base + 2, base + 1]);
            m.tri(tex::FLAT, [base, base + 3, base + 2]);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::in_solid;
    #[test]
    fn every_city_has_a_level_ground_with_a_road_and_open_gates() {
        let w = World::generate();
        let list: Vec<&Place> = all(&w).collect();
        assert_eq!(list.len(), GROUNDS.len());
        for p in list {
            let f = frame(&w, p);
            for x in -7..=7 {
                for z in -6..=5 {
                    let q = f.point(v3(x as f32 * 10.0, 0.0, z as f32 * 9.6)).xz();
                    assert!((w.height(q) + 0.03 - f.t.y).abs() < 0.02, "{} is not level at {x} {z}: {}", p.name, w.height(q) + 0.03 - f.t.y);
                    assert!(w.block_at(q).is_none(), "{}", p.name);
                    assert!(w.edges_near(q).iter().all(|e| e.nearest(q).0 > 8.0) || z < -5, "{} has a road at {x} {z}", p.name);
                }
            }
            let s = solids(&w, p);
            let hit = |l: V3| s.iter().filter(|s| in_solid(&s.q, f.point(l).xz(), 0.0)).map(|s| s.hi - f.t.y).fold(0.0, f32::max);
            for x in [-GATE, GATE] {
                for z in 0..18 {
                    assert!(s.iter().filter(|s| s.lo < f.t.y + 1.8).all(|s| !in_solid(&s.q, f.point(v3(x, 0.0, -50.0 + z as f32)).xz(), 0.3)), "gate blocked");
                }
            }
            // Row by row, never more than a stride up, and a wall behind the last.
            let mut last = 0.0;
            for k in 0..104 {
                let y = hit(v3(30.0, 0.0, CORE.y + FIRST + 0.05 + k as f32 * 0.1));
                assert!(y - last < 0.62, "{y} after {last}");
                last = y;
            }
            assert!(hit(v3(30.0, 0.0, CORE.y + WALL + 0.2)) > 7.0);
        }
    }
    #[test]
    fn grounds_leave_the_rest_of_the_country_as_it_was() {
        let (a, b) = (World::raised(false), World::raised(true));
        let homes = |w: &World| crate::world::cells().filter(|c| w.land_of(*c) == 0).flat_map(|c| crate::city::buildings(w, c)).map(|b| (b.id, b.q[0])).collect::<Vec<_>>();
        let (was, now) = (homes(&a), homes(&b));
        assert_eq!(was.len(), now.len());
        assert!(was.iter().zip(&now).all(|(a, b)| a.0 == b.0 && (a.1 - b.1).len() < 0.1));
        let here = |w: &World, k: Kind| w.places.iter().filter(|p| p.kind == k && w.land_of(p.node) == 0).count();
        for k in [Kind::City, Kind::Town, Kind::Village, Kind::Prison, Kind::Airfield, Kind::Lighthouse, Kind::Beach] {
            assert_eq!(here(&a, k), here(&b, k), "{k:?}");
        }
        assert_eq!((here(&a, Kind::Stadium), here(&b, Kind::Stadium)), (0, 3));
        assert_eq!(a.schools.len(), b.schools.iter().filter(|s| b.land_of(s.cell) == 0).count());
        assert_eq!(a.flags.len(), b.flags.iter().filter(|f| b.land_at(f.xz()) == 0).count());
    }
}
