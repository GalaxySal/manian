//! Bridges and tunnels: decks on piers, pylons with stays, tunnel mouths and the lit tubes behind them.
use crate::chunk::Solid;
use crate::game::Game;
use crate::lands::Span;
use crate::math::*;
use crate::mesh::{Gpu, Mesh};
use crate::render::{Object, Scene};
use crate::tex;
use crate::world::{HIGHWAY, World, node_ij};
use std::collections::HashMap;
use std::rc::Rc;

/// Clear height of a tunnel, and how much ground must lie above its road before it goes under.
const CROWN: f32 = 6.4;
pub const COVER: f32 = 7.6;
const STONE: [u8; 4] = [178, 174, 166, 24];
const DARK: [u8; 4] = [128, 126, 122, 20];
const RAIL: [u8; 4] = [196, 200, 202, 120];
const TAR: [u8; 4] = [198, 196, 194, 36];
const PAINT: [u8; 4] = [219, 217, 200, 51];

/// What one stretch adds to a tile, with its mesh relative to the tile's corner.
#[derive(Default)]
pub struct Work {
    pub mesh: Mesh,
    /// Throws the shade that keeps the sun out of a tunnel.
    pub shade: Mesh,
    pub solids: Vec<Solid>,
    pub lamps: Vec<V3>,
}

/// A cross-section of the road: its middle, the way to the right and the height.
#[derive(Clone, Copy, Default)]
struct Cut {
    p: V2,
    n: V2,
    y: f32,
    run: f32,
    /// How much ground lies above the road.
    over: f32,
}
impl Cut {
    fn at(&self, side: f32, up: f32) -> V3 {
        (self.p + self.n * side).at(self.y + up)
    }
}
fn cuts(w: &World, s: &Span, step: f32) -> Vec<Cut> {
    let mut out: Vec<Cut> = Vec::new();
    let mut run = 0.0;
    let dirs: Vec<V2> = s.pts.windows(2).map(|p| (p.at(1) - p.at(0)).norm()).collect();
    // At its ends the curve is carried on by half a step, so that it meets the next stretch without a gap.
    let turn = |k: usize| {
        let d = |k: usize| dirs.get(k).copied();
        let on = |a: Option<V2>, b: Option<V2>| a.map_or(V2::default(), |a| a + (a - b.unwrap_or(a)) * 0.5);
        match (d(k.wrapping_sub(1)), d(k)) {
            (Some(a), Some(b)) => a + b,
            (None, a) => on(a, d(k + 1)),
            (a, None) => on(a, d(k.wrapping_sub(2))),
        }
        .norm()
        .perp()
    };
    for (k, p) in s.pts.windows(2).enumerate() {
        let (a, b) = (p.at(0), p.at(1));
        let l = (b - a).len();
        let n = (l / step).ceil().max(1.0) as usize;
        for i in 0..=n {
            if i == 0 && k > 0 {
                continue;
            }
            let t = i as f32 / n as f32;
            let q = a.lerp(b, t);
            out.push(Cut { p: q, n: turn(k).lerp(turn(k + 1), t).norm(), run: run + l * t, ..Cut::default() });
        }
        run += l;
    }
    for c in &mut out {
        c.y = lerp(s.h[0], s.h[1], c.run / run.max(1e-3));
        c.over = (w.bed(c.p) - c.y).max(if s.deep() { COVER + 0.5 } else { f32::MIN });
    }
    out
}

fn slab(m: &mut Mesh, mat: usize, a: [V3; 2], b: [V3; 2], uv: [f32; 2], col: [u8; 4], o: V3) {
    m.quad(mat, [a[0], a[1], b[1], b[0]].map(|p| p - o), [[0.0, uv[0]], [(a[1] - a[0]).len() / 5.0, uv[0]], [(b[1] - b[0]).len() / 5.0, uv[1]], [0.0, uv[1]]], col);
}

/// The road deck itself with its lines, on a bridge and in a tunnel alike.
fn deck(m: &mut Mesh, s: &Span, list: &[Cut], o: V3, lift: f32, lines: bool) {
    let h = s.half;
    for c in list.windows(2) {
        let (a, b) = (c.at(0), c.at(1));
        let across = |x0: f32, x1: f32, up: f32| ([a.at(x0, up), a.at(x1, up)], [b.at(x0, up), b.at(x1, up)]);
        let (p, q) = across(-h - 0.4, h + 0.4, lift);
        slab(m, tex::ASPHALT, p, q, [a.run / 5.0, b.run / 5.0], TAR, o);
        if !lines {
            continue;
        }
        for x in [-h + 0.3, h - 0.3] {
            let (p, q) = across(x - 0.06, x + 0.06, lift + 0.02);
            slab(m, tex::FLAT, p, q, [0.0, 1.0], PAINT, o);
        }
        let mut x = (a.run / 6.0).ceil() * 6.0;
        while x < b.run - 0.4 {
            let t = |r: f32| ((r - a.run) / (b.run - a.run)).clamp(0.0, 1.0);
            let (t0, t1) = (t(x), t(x + 2.4));
            let at = |t: f32, x: f32| a.at(x, lift + 0.02).lerp(b.at(x, lift + 0.02), t);
            slab(m, tex::FLAT, [at(t0, -0.07), at(t0, 0.07)], [at(t1, -0.07), at(t1, 0.07)], [0.0, 1.0], PAINT, o);
            x += 6.0;
        }
    }
}
fn bar(m: &mut Mesh, mat: usize, a: V3, b: V3, wide: f32, tall: f32, col: [u8; 4], o: V3) {
    let z = (b - a).norm();
    let x = UP.cross(z).norm();
    m.boxed(mat, Xf { x, y: z.cross(x), z, t: (a + b) * 0.5 - o }, v3(wide, tall, (b - a).len() * 0.5), 3.0, col);
}
fn fence(out: &mut Work, a: V3, b: V3, [lo, hi]: [f32; 2]) {
    let n = (b - a).xz().norm().perp() * 0.18;
    let (p, q) = (a.xz(), b.xz());
    let y = a.y.min(b.y);
    out.solids.push(Solid { q: [p - n, q - n, q + n, p + n], lo: y + lo, hi: y + hi, top: false });
}

/// Builds the stretch `s` that starts at node `from`.
pub fn emit(w: &World, s: &Span, from: usize, o: V3, level: u8, lift: f32) -> Work {
    let mut out = Work::default();
    let list = cuts(w, s, [10.0, 15.0, 30.0, 60.0].at(level as usize));
    if s.bore {
        mouth(w, s, &list, o, level, lift, &mut out);
        return out;
    }
    let h = s.half;
    deck(&mut out.mesh, s, &list, o, lift, level < 2);
    let deep = if s.class == HIGHWAY { 1.9 } else { 1.2 };
    for c in list.windows(2) {
        let (a, b) = (c.at(0), c.at(1));
        for x in [-1.0f32, 1.0] {
            let (i, e) = (x * (h + 0.4), x * (h + 1.25));
            let m = &mut out.mesh;
            let mut strip = |x0: f32, y0: f32, x1: f32, y1: f32, col: [u8; 4]| {
                let (p, q) = ([a.at(x0, y0), a.at(x1, y1)], [b.at(x0, y0), b.at(x1, y1)]);
                if x > 0.0 { slab(m, tex::CONCRETE, p, q, [a.run / 5.0, b.run / 5.0], col, o) } else { slab(m, tex::CONCRETE, [p[1], p[0]], [q[1], q[0]], [a.run / 5.0, b.run / 5.0], col, o) }
            };
            strip(i, lift, i, lift + 0.2, STONE);
            strip(i, lift + 0.2, e, lift + 0.2, STONE);
            strip(e, lift + 0.2, e, -0.7, STONE);
            strip(e, -0.7, x * h * 0.62, -deep, DARK);
            strip(x * h * 0.62, -deep, 0.0, -deep, DARK);
            if level < 3 {
                let rail = x * (h + 0.95);
                for up in [0.55, 0.95] {
                    bar(&mut out.mesh, tex::FLAT, a.at(rail, up), b.at(rail, up), 0.05, 0.045, RAIL, o);
                }
                if level < 2 {
                    bar(&mut out.mesh, tex::FLAT, a.at(rail, 0.15), a.at(rail, 1.0), 0.05, 0.05, RAIL, o);
                    fence(&mut out, a.at(rail, 0.0), b.at(rail, 0.0), [-1.6, 1.25]);
                }
            }
        }
    }
    if level > 2 {
        return out;
    }
    piers(w, s, &list, o, deep, &mut out);
    let (i, j) = node_ij(from);
    if s.class == HIGHWAY && (i * 2 + j * 3).rem_euclid(7) == 0 && !s.land[0] {
        let first = list.first().copied().unwrap_or_default();
        if first.over < -12.0 {
            pylon(w, s, from, first, o, &mut out);
        }
    }
    if level < 2 && s.class == HIGHWAY {
        for (k, c) in list.iter().enumerate().filter(|c| c.0 % 4 == 1) {
            let x = if k % 8 == 1 { 1.0 } else { -1.0 };
            let foot = c.at(x * (h + 1.1), 0.2);
            let arm = c.at(x * (h - 1.0), 8.4);
            out.mesh.tube(tex::FLAT, &[(foot - o, 0.1), (foot + UP * 7.4 - o, 0.07), (foot.lerp(arm, 0.35) + UP * 5.0 - o, 0.06), (arm - o, 0.05)], 8, RAIL, true);
            bar(&mut out.mesh, tex::FLAT, arm, arm - (foot - arm).xz().norm().at(0.0) * 0.7, 0.13, 0.05, DARK, o);
            out.lamps.push(arm - UP * 0.2);
        }
    }
    out
}
/// Columns under a deck wherever the ground is far enough below, one pair to each half of a stretch.
fn piers(w: &World, s: &Span, list: &[Cut], o: V3, deep: f32, out: &mut Work) {
    let long = list.last().map_or(0.0, |c| c.run);
    for t in [0.25, 0.75] {
        let Some(c) = list.iter().min_by(|a, b| (a.run - long * t).abs().total_cmp(&(b.run - long * t).abs())) else { continue };
        if c.over > -deep - 0.6 {
            continue;
        }
        let along = c.n.perp().at(0.0);
        for x in [-0.5, 0.5] {
            let p = c.p + c.n * (s.half * x);
            let (foot, head) = (w.bed(p).max(-24.0) - 1.5, c.y - deep - 0.7);
            let r = if s.half > 6.0 { 0.85 } else { 0.55 };
            out.mesh.tube(tex::CONCRETE, &[(p.at(foot) - o, r), (p.at(head) - o, r)], 12, STONE, false);
            let q = [v2(-r, -r), v2(r, -r), v2(r, r), v2(-r, r)].map(|d| p + d);
            out.solids.push(Solid { q, lo: foot, hi: head, top: false });
        }
        let cap = Xf { x: c.n.at(0.0), y: UP, z: along, t: c.at(0.0, -deep - 0.4) - o };
        out.mesh.boxed(tex::CONCRETE, cap, v3(s.half * 0.78, 0.45, 1.0), 4.0, STONE);
    }
}
/// The road on from a node, as points with heights every few metres.
fn onward(w: &World, from: usize, to: usize) -> Vec<V3> {
    let (mut a, mut b) = (from, to);
    let mut out = Vec::new();
    for _ in 0..3 {
        let Some((pts, _)) = crate::agents::road(w, a, b) else { break };
        for p in pts.windows(2) {
            let n = ((p.at(1) - p.at(0)).len() / 4.0).ceil().max(1.0) as usize;
            out.extend((1..=n).map(|k| p.at(0).lerp(p.at(1), k as f32 / n as f32)).map(|q| q.at(w.height(q))));
        }
        let Some(next) = w.neighbours(b).map(|e| e.0).find(|n| *n != a) else { break };
        (a, b) = (b, next);
    }
    out
}
/// Two legs with a beam between them, and stays down to the deck on both sides.
fn pylon(w: &World, s: &Span, from: usize, c: Cut, o: V3, out: &mut Work) {
    let wide = s.half + 2.1;
    let foot = w.bed(c.p).max(-26.0) - 2.0 - c.y;
    let tall = 38.0;
    let along = c.n.perp().at(0.0);
    for x in [-1.0, 1.0] {
        let leg = [(foot, wide + 1.6, 1.7), (-1.0, wide, 1.25), (tall * 0.6, wide * 0.8, 1.05), (tall, wide * 0.62, 0.85)];
        for l in leg.windows(2) {
            let (a, b) = (l.at(0), l.at(1));
            bar(&mut out.mesh, tex::CONCRETE, c.at(x * a.1, a.0), c.at(x * b.1, b.0), (a.2 + b.2) * 0.42, (a.2 + b.2) * 0.42, STONE, o);
        }
        let p = c.p + c.n * (x * wide);
        out.solids.push(Solid { q: [v2(-1.2, -1.2), v2(1.2, -1.2), v2(1.2, 1.2), v2(-1.2, 1.2)].map(|d| p + d), lo: c.y + foot, hi: c.y + tall, top: false });
    }
    for (up, x, half) in [(-2.9, wide, 0.9), (tall * 0.6, wide * 0.8, 0.8), (tall - 0.9, wide * 0.62, 0.8)] {
        out.mesh.boxed(tex::CONCRETE, Xf { x: c.n.at(0.0), y: UP, z: along, t: c.at(0.0, up) - o }, v3(x, half, half), 4.0, STONE);
    }
    for next in w.neighbours(from).map(|e| e.0).collect::<Vec<_>>() {
        let way = onward(w, from, next);
        for k in 1..9usize {
            let i = k * 5;
            let Some((p, q)) = way.get(i).copied().zip(way.get(i - 1).copied()) else { break };
            let n = (p - q).xz().norm().perp();
            for x in [-1.0, 1.0] {
                let side = if n.dot(c.n) < 0.0 { -x } else { x };
                let low = p + (n * (side * (s.half + 0.95))).at(0.2);
                let high = c.at(x * wide * (0.64 + 0.014 * (9 - k) as f32), tall - 1.0 - (9 - k) as f32 * 1.5);
                out.mesh.tube(tex::FLAT, &[(low - o, 0.09), (high - o, 0.09)], 5, RAIL, false);
            }
        }
    }
}

/// Half the tunnel's outline from the foot of the wall to the crown, across and up.
fn arch(half: f32) -> [(f32, f32); 7] {
    let w = half + 1.3;
    [(w, 0.0), (w, 2.9), (w * 0.95, 4.0), (w * 0.8, 5.05), (w * 0.55, 5.85), (w * 0.28, 6.27), (0.0, CROWN)]
}
/// The open cutting and the face of a tunnel, as far as they are seen from outside.
fn mouth(w: &World, s: &Span, list: &[Cut], o: V3, level: u8, lift: f32, out: &mut Work) {
    for c in list.windows(2).filter(|c| c.iter().any(|c| c.over < COVER)) {
        deck(&mut out.mesh, s, c, o, lift, level < 2);
    }
    let side = s.half + 1.6;
    for c in list.windows(2) {
        let (a, b) = (c.at(0), c.at(1));
        if a.over > COVER && b.over > COVER {
            if level < 2 {
                for x in [-1.0, 1.0] {
                    fence(out, a.at(x * (side - 0.2), 0.0), b.at(x * (side - 0.2), 0.0), [-1.0, 7.0]);
                    let (p, q) = (a.at(x * side, -0.5) - o, b.at(x * side, -0.5) - o);
                    out.shade.quad(tex::FLAT, [p, q, q + UP * 8.0, p + UP * 8.0], [[0.0; 2]; 4], DARK);
                }
                let (p, q) = ([a.at(-side, 7.2), a.at(side, 7.2)], [b.at(-side, 7.2), b.at(side, 7.2)]);
                slab(&mut out.shade, tex::FLAT, p, q, [0.0; 2], DARK, o);
            }
            continue;
        }
        // Walls hold back the hill beside the cutting.
        for x in [-1.0, 1.0] {
            let top = |c: Cut| (w.bed(c.p + c.n * (x * (side + 1.4))) - c.y).clamp(-0.4, COVER + 1.4) + 0.5;
            let (ta, tb) = (top(a), top(b));
            // The crossroads at the end of the cutting stay clear.
            let end = list.last().map_or(0.0, |c| c.run);
            if ta.max(tb) < 0.7 || s.land[0] && a.run < 16.0 || s.land[1] && end - b.run < 16.0 {
                continue;
            }
            let (p, q, u, v) = (a.at(x * side, -0.6), b.at(x * side, -0.6), b.at(x * side, tb), a.at(x * side, ta));
            let out_by = |c: Cut, t: f32| c.at(x * (side + 0.5), t);
            let uv = [[0.0, 2.0], [(b.run - a.run) / 5.0, 2.0], [(b.run - a.run) / 5.0, 0.0], [0.0, 0.0]];
            let turn = |v: [V3; 4]| if x > 0.0 { [v[1], v[0], v[3], v[2]] } else { v }.map(|p| p - o);
            out.mesh.quad(tex::STONE, turn([q, p, v, u]), uv, STONE);
            out.mesh.quad(tex::CONCRETE, turn([u, v, out_by(a, ta), out_by(b, tb)]), uv, STONE);
            if level < 2 {
                fence(out, a.at(x * side, 0.0), b.at(x * side, 0.0), [-1.0, ta.max(tb)]);
            }
        }
    }
    for c in list.windows(2) {
        let (a, b) = (c.at(0), c.at(1));
        let (out_side, in_side) = if a.over <= COVER && b.over > COVER {
            (a, b)
        } else if b.over <= COVER && a.over > COVER {
            (b, a)
        } else {
            continue;
        };
        face(s, out_side.p.lerp(in_side.p, ((COVER - out_side.over) / (in_side.over - out_side.over)).clamp(0.0, 1.0)), out_side, in_side, o, level, out);
    }
}
/// The face stands across the road at `p`; a slab behind it bridges the ragged edge of the hill.
fn face(s: &Span, p: V2, near: Cut, far: Cut, o: V3, level: u8, out: &mut Work) {
    let inn = (far.p - near.p).norm();
    let right = inn.perp();
    let y = lerp(near.y, far.y, (p - near.p).len() / (far.p - near.p).len().max(1e-3));
    let f = Xf { x: right.at(0.0), y: UP, z: inn.at(0.0), t: p.at(y) - o };
    let (wide, tall) = (s.half + 7.5, COVER + 2.2);
    let ring = arch(s.half);
    let m = &mut out.mesh;
    for x in [-1.0f32, 1.0] {
        let turn = |v: [V3; 4]| if x > 0.0 { v } else { [v[1], v[0], v[3], v[2]] };
        let uv = |v: &[V3; 4]| v.map(|p| [p.x / 5.0, -p.y / 5.0]);
        let mut put = |v: [V3; 4], mat: usize, col: [u8; 4]| {
            let v = turn(v.map(|q| v3(q.x * x, q.y, q.z)));
            m.quad(mat, v.map(|q| f.point(q)), uv(&v), col);
        };
        put([v3(ring[0].0, -0.8, 0.0), v3(wide, -0.8, 0.0), v3(wide, tall, 0.0), v3(ring[0].0, tall, 0.0)], tex::STONE, STONE);
        for r in ring.windows(2) {
            let ((x0, y0), (x1, y1)) = (r.at(0), r.at(1));
            put([v3(x1, y1, 0.0), v3(x0, y0, 0.0), v3(x0, tall, 0.0), v3(x1, tall, 0.0)], tex::STONE, STONE);
            // A pale surround stands proud of the stone.
            let grow = 1.09;
            put([v3(x1, y1, -0.35), v3(x0, y0, -0.35), v3(x0 * grow, y0 * grow, -0.35), v3(x1 * grow, y1 * grow, -0.35)], tex::CONCRETE, [222, 216, 202, 30]);
            put([v3(x1 * grow, y1 * grow, -0.35), v3(x0 * grow, y0 * grow, -0.35), v3(x0 * grow, y0 * grow, 0.0), v3(x1 * grow, y1 * grow, 0.0)], tex::CONCRETE, [222, 216, 202, 30]);
            put([v3(x0, y0, -0.35), v3(x1, y1, -0.35), v3(x1, y1, 1.0), v3(x0, y0, 1.0)], tex::CONCRETE, DARK);
        }
        if level > 1 {
            put([v3(0.0, 0.1, 1.0), v3(ring[0].0, 0.1, 1.0), v3(ring[0].0, 5.2, 1.0), v3(0.0, CROWN, 1.0)], tex::FLAT, [14, 14, 16, 0]);
        }
    }
    m.boxed(tex::CONCRETE, Xf { t: f.point(v3(0.0, tall + 0.25, -0.1)), ..f }, v3(wide + 0.3, 0.3, 0.55), 4.0, STONE);
    m.boxed(tex::GRASS, Xf { t: f.point(v3(0.0, tall - 0.3, 7.5)), ..f }, v3(wide, 0.35, 7.4), 3.0, [214, 224, 178, 14]);
    if level < 2 {
        for x in [-1.0f32, 1.0] {
            let (a, b) = (p + right * (x * (ring[0].0 + 0.2)), p + right * (x * wide));
            let q = [a, b, b + inn * 0.8, a + inn * 0.8];
            out.solids.push(Solid { q, lo: y - 1.0, hi: y + tall, top: false });
        }
    }
}

/// The inside of a tunnel. Its light is painted on, for neither sun nor sky gets there.
fn tube(w: &World, s: &Span, o: V3) -> Option<Mesh> {
    let list: Vec<Cut> = cuts(w, s, 5.0);
    let mut m = Mesh::default();
    let mut deck_part = Mesh::default();
    let ring = arch(s.half);
    let mut any = false;
    for c in list.windows(2) {
        let (a, b) = (c.at(0), c.at(1));
        if a.over < COVER - 1.6 && b.over < COVER - 1.6 {
            continue;
        }
        any = true;
        deck(&mut deck_part, s, &[a, b], o, 0.03, true);
        for x in [-1.0f32, 1.0] {
            for (k, r) in ring.windows(2).enumerate() {
                let ((x0, y0), (x1, y1)) = (r.at(0), r.at(1));
                let v = [a.at(x * x0, y0), a.at(x * x1, y1), b.at(x * x1, y1), b.at(x * x0, y0)].map(|p| p - o);
                let v = if x > 0.0 { v } else { [v[1], v[0], v[3], v[2]] };
                let shade = [206, 172, 150, 132, 124, 120].at(k);
                let col = if k == 0 { [shade, shade - 6, shade - 22, 0] } else { [shade, shade - 8, shade - 30, 0] };
                m.quad(tex::CONCRETE, v, [[a.run / 4.0, y0 / 4.0], [a.run / 4.0, y1 / 4.0], [b.run / 4.0, y1 / 4.0], [b.run / 4.0, y0 / 4.0]], col);
            }
            let (e, i) = (x * ring[0].0, x * (s.half + 0.4));
            let (p, q) = ([a.at(e.min(i), 0.18), a.at(e.max(i), 0.18)], [b.at(e.min(i), 0.18), b.at(e.max(i), 0.18)]);
            slab(&mut m, tex::CONCRETE, p, q, [a.run / 5.0, b.run / 5.0], [138, 132, 118, 0], o);
            let (p, q) = ([a.at(i, 0.0), a.at(i, 0.18)], [b.at(i, 0.0), b.at(i, 0.18)]);
            let turn = |v: [V3; 2]| if x > 0.0 { v } else { [v[1], v[0]] };
            slab(&mut m, tex::CONCRETE, turn(p), turn(q), [a.run / 5.0, b.run / 5.0], [176, 168, 146, 0], o);
        }
    }
    for v in &mut deck_part.verts {
        v.col = if v.col == TAR { [92, 90, 86, 0] } else { [214, 204, 178, 0] };
    }
    m.append(&deck_part, Xf::ID, None);
    for v in &mut m.verts {
        v.nrm = crate::mesh::pack_n(-UP, 0.3);
    }
    any.then_some(m)
}
/// The lights along the crown, brighter than what they shine on.
fn strips(w: &World, s: &Span, o: V3) -> Mesh {
    let mut m = Mesh::default();
    for c in cuts(w, s, 10.0).iter().filter(|c| c.over > COVER) {
        for x in [-0.42, 0.42] {
            let t = c.at(x * s.half, 5.72 + 0.1);
            m.boxed(tex::FLAT, Xf { x: c.n.at(0.0), y: UP, z: c.n.perp().at(0.0), t: t - o }, v3(0.16, 0.05, 1.1), 1.0, [255, 226, 176, 0]);
        }
    }
    m
}

/// The shell of a tunnel, its lights, and where both stand.
type Lining = (Rc<Gpu>, Rc<Gpu>, V3);
/// Tunnels near the eye, kept ready to draw.
#[derive(Default)]
pub struct Tunnels {
    ready: HashMap<usize, Option<Lining>>,
}
impl Game {
    pub fn draw_tunnels(&mut self, s: &mut Scene) {
        let eye = self.cam.t;
        let near: Vec<usize> = self.world.spans.bores().filter(|(_, b)| b.pts.first().is_some_and(|p| (*p - eye.xz()).len() < 700.0)).map(|b| b.0).collect();
        self.tunnels.ready.retain(|k, _| near.contains(k));
        for k in near {
            let Some(b) = self.world.spans.list.get(k) else { continue };
            let w = &self.world;
            let made = self.tunnels.ready.entry(k).or_insert_with(|| {
                let o = b.pts.first().map_or(V3::default(), |p| p.at(b.h[0]));
                tube(w, b, o).map(|m| (Rc::new(m.upload()), Rc::new(strips(w, b, o).upload()), o))
            });
            if let Some((shell, light, o)) = made {
                let one = |mesh: &Rc<Gpu>, emissive: f32| Object { mesh: mesh.clone(), xf: Xf::at(*o), tint: [1.0; 4], shadow: false, emissive };
                s.objects.push(one(shell, 0.42));
                s.objects.push(one(light, 4.0));
            }
        }
    }
}

#[cfg(feature = "probe")]
impl Game {
    /// Sits Selim in a car right where he stands, `side` metres to the right, rolling the way he faces.
    pub fn probe_wheels(&mut self, kind: usize, side: f32) {
        let yaw = self.me.yaw;
        let p = self.me.pos.xz() + heading(yaw).xz().perp() * side;
        let i = self.add_car(kind, p.at(0.0), yaw, crate::agents::Role::Loose, 77);
        let y = self.me.pos.y + 0.4;
        if let Some(u) = self.cars.get_mut(i) {
            (u.touched, u.car.pos.y, u.car.vel) = (true, y, heading(yaw) * 22.0);
            let id = u.car.id;
            self.board(id);
        }
    }
    /// Puts Selim on the k-th bridge or at a tunnel, at one of its points; gives the way the road runs there.
    pub fn probe_span(&mut self, what: &str, k: usize, at: usize) -> f32 {
        let w = self.world.clone();
        let fits = |s: &&Span| match what {
            "mouth" => s.bore && s.land.iter().any(|l| *l) && s.class == HIGHWAY,
            "bore" => s.bore && !s.land.iter().any(|l| *l),
            "lane" => s.class != HIGHWAY && !s.bore,
            _ => s.class == HIGHWAY && !s.bore && s.h[0] > 13.0,
        };
        let Some(s) = w.spans.list.iter().filter(fits).nth(k) else { return 0.0 };
        let (a, b) = (s.pts.at(at), s.pts.get(at + 1).copied().unwrap_or_default());
        println!("  span {:?} land {:?} h {:?} over {:.1} {:.1}", s.from, s.land, s.h, w.bed(a) - s.h[0], w.bed(b) - s.h[1]);
        (self.me.pos, self.riding, self.room, self.age) = (a.at(s.at(a).1), None, None, 0.0);
        self.me.yaw = yaw_of((b - a).at(0.0));
        self.me.look = v2(self.me.yaw, 0.0);
        self.me.yaw
    }
}
