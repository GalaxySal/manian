//! Streamed scenery tiles at four levels of detail, built on worker threads.
use crate::city::{self, Building, Use};
use crate::farm::Farm;
use crate::ffi::Instance;
use crate::lands;
use crate::math::*;
use crate::mesh::*;
use crate::props;
use crate::render::{Buffer, Scene, Trees, instances};
use crate::tex;
use crate::world::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, mpsc};

pub type Key = (u8, i32, i32);
pub const SPAN: [i32; 4] = [1, 2, 8, 32];
const GRID: [i32; 4] = [8, 12, 24, 32];
const SPLIT: [f32; 4] = [0.0, 36.0, 170.0, 1000.0];

#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub q: [V2; 4],
    pub lo: f32,
    pub hi: f32,
    /// Its top is a step or a walkway to stand on.
    pub top: bool,
}
#[derive(Default)]
pub struct Data {
    pub key: Key,
    pub terrain: Mesh,
    pub fixed: Mesh,
    pub caster: Mesh,
    pub water: Mesh,
    pub sets: Vec<(usize, Vec<Instance>)>,
    pub solids: Vec<Solid>,
    pub posts: Vec<(V3, f32)>,
    pub spots: Vec<(V3, f32)>,
    pub stops: Vec<(V3, f32)>,
    pub bars: Vec<(V3, f32)>,
    /// Bays for rigs behind a rest stop, by their middle.
    pub berths: Vec<(V3, f32)>,
    pub lamps: Vec<V3>,
    pub buildings: Vec<Building>,
}

struct Maker<'a> {
    w: &'a World,
    d: Data,
    o: V3,
    lift: f32,
}

pub fn origin(k: Key) -> V3 {
    let s = SPAN.at(k.0 as usize) as f32 * CELL;
    v3(k.1 as f32 * s - ORIGIN, 0.0, k.2 as f32 * s - ORIGIN)
}

pub fn build(w: &World, key: Key) -> Data {
    let o = origin(key);
    let level = key.0;
    let mut m = Maker { w, d: Data { key, ..Default::default() }, o, lift: [0.0, 0.02, 0.9, 4.0].at(level as usize) };
    let span = SPAN.at(level as usize);
    let (i0, j0) = (key.1 * span, key.2 * span);
    m.terrain(i0, j0, span, GRID.at(level as usize));
    if i0 < LO || j0 < LO || i0 >= HI || j0 >= HI {
        return m.d;
    }
    for j in j0..j0 + span {
        for i in i0..i0 + span {
            let z = w.zone.at(ci(i, j));
            if z.paved() {
                m.block((i, j), z);
            } else if z == Zone::Airfield && level < 3 {
                m.airfield((i, j));
            }
            for d in 0..4 {
                m.rural(i, j, d);
            }
            if level < 3 && matches!(z, Zone::Wild | Zone::Yard) {
                m.nature(i, j, z == Zone::Yard);
            }
        }
    }
    for p in &w.places {
        if (i0..i0 + span).contains(&p.node.0) && (j0..j0 + span).contains(&p.node.1) {
            if level < 3 {
                m.landmark(p);
            }
            m.site(p);
        }
        // A football ground covers many tiles; each keeps the steps and walls that stand on it.
        if level < 2 && p.kind == Kind::Stadium && (p.node.0 - i0).abs() < 9 && (p.node.1 - j0).abs() < 9 {
            let mine = |q: V2| {
                let (i, j) = World::cell_of(q);
                (i0..i0 + span).contains(&i) && (j0..j0 + span).contains(&j)
            };
            m.d.solids.extend(crate::arena::solids(w, p).into_iter().filter(|s| mine((s.q[0] + s.q[2]) * 0.5)));
            m.d.posts.extend(crate::arena::posts(w, p).into_iter().filter(|s| mine(s.0.xz())));
        }
    }
    if level < 3 {
        for f in &w.farms {
            let (i, j) = World::cell_of(f.barn());
            if (i0..i0 + span).contains(&i) && (j0..j0 + span).contains(&j) {
                m.farm(f);
            }
        }
    }
    m.d
}

impl Maker<'_> {
    fn level(&self) -> u8 {
        self.d.key.0
    }
    fn at(&self, p: V2, up: f32) -> V3 {
        p.at(self.w.height(p) + up) - self.o
    }

    fn terrain(&mut self, i0: i32, j0: i32, span: i32, n: i32) {
        let w = self.w;
        let level = self.level();
        let step = span as f32 * CELL / n as f32;
        let edges = if level < 3 { w.edges_in(i0 - 1, j0 - 1, i0 + span + 1, j0 + span + 1) } else { Vec::new() };
        let edges: Vec<Edge> = edges.into_iter().filter(|e| e.class >= COUNTRY || e.pts.len() > 2).collect();
        let mut grid = Vec::with_capacity(((n + 3) * (n + 3)) as usize);
        for y in -1..=n + 1 {
            for x in -1..=n + 1 {
                let p = v2(self.o.x + x as f32 * step, self.o.z + y as f32 * step);
                grid.push(w.bed(p));
            }
        }
        let g = |x: i32, y: i32| grid.at(((y + 1) * (n + 3) + x + 1) as usize);
        let any_built = (-1..=span).any(|b| (-1..=span).any(|a| w.zone.at(ci(i0 + a, j0 + b)) != Zone::Wild));
        let all_paved = level < 2 && (-1..=span).all(|b| (-1..=span).all(|a| w.zone.at(ci(i0 + a, j0 + b)).paved()));
        let sea = grid.iter().any(|h| *h < 0.4);
        // Bridges and tunnels: where the ground gives way to the road, and where it goes on above it.
        let mut dug = vec![0u8; ((n + 1) * (n + 1)) as usize];
        if !all_paved {
            for y in 0..=n {
                for x in 0..=n {
                    let p = v2(self.o.x + x as f32 * step, self.o.z + y as f32 * step);
                    let mut h = g(x, y);
                    let nrm = v3(g(x - 1, y) - g(x + 1, y), 2.0 * step, g(x, y - 1) - g(x, y + 1)).norm();
                    let steep = 1.0 - nrm.y;
                    let rock = (smooth(0.12, 0.34, steep) + smooth(480.0, 700.0, h) * 0.6).min(1.0);
                    let [dry, snow] = w.climate(p, h);
                    let snow = snow * (1.0 - rock * 0.8);
                    // Sand with the first number full is snow.
                    let sand = smooth(3.4, 2.2, h).max(snow);
                    let farm = farmland(w, p);
                    let field = if rock < 0.2 && h > 6.0 { farm } else { 0.0 };
                    if any_built && w.block_at(p).is_some() {
                        h -= [0.7, 0.7, 6.0, 9.0].at(level as usize);
                    } else if let Some((road, s)) = w
                        .spans
                        .near(World::cell_of(p))
                        .filter(|_| level < 3)
                        .map(|s| (s.at(p), s))
                        .filter(|((far, ..), s)| *far < s.half + 2.6)
                        .min_by(|a, b| a.0.0.total_cmp(&b.0.0))
                        .map(|((_, y, _), s)| (y, s))
                    {
                        let here = (y * (n + 1) + x) as usize;
                        if s.deep() || s.bore && h > road + crate::bridge::COVER {
                            put(&mut dug, here, 2);
                            h = h.max(road + crate::bridge::COVER);
                        } else {
                            put(&mut dug, here, 1);
                            h = h.min(road - 0.7);
                        }
                    } else if let Some(e) = edges.iter().find(|e| e.nearest(p).0 < HALF_W.at(e.class as usize) + 1.6) {
                        h -= if level < 2 { 0.5 } else { 1.2 } * f32::from(e.class.min(1));
                    } else if w.zone.at(ci(World::cell_of(p).0, World::cell_of(p).1)) == Zone::Airfield {
                        h -= 0.05;
                    }
                    let col = rgb(if snow > 0.0 { snow } else { dry * (1.0 - sand) }, rock, sand, field);
                    self.d.terrain.vert(v3(x as f32 * step, h, y as f32 * step), nrm, [p.x * 0.5, p.y * 0.5], col, 1.0);
                }
            }
            let id = |x: i32, y: i32| (y * (n + 1) + x) as u32;
            for y in 0..n {
                for x in 0..n {
                    let (a, b, c, d) = (id(x, y), id(x + 1, y), id(x + 1, y + 1), id(x, y + 1));
                    for t in if (x + y) % 2 == 0 { [[a, d, c], [a, c, b]] } else { [[a, d, b], [b, d, c]] } {
                        // The mouth of a tunnel stays open.
                        let kinds = t.map(|v| dug.at(v as usize));
                        if !(kinds.contains(&1) && kinds.contains(&2)) {
                            self.d.terrain.tri(0, t);
                        }
                    }
                }
            }
            let drop = [1.5, 3.0, 14.0, 60.0].at(level as usize);
            for k in 0..n {
                for (a, b) in [(id(k + 1, 0), id(k, 0)), (id(k, n), id(k + 1, n)), (id(0, k), id(0, k + 1)), (id(n, k + 1), id(n, k))] {
                    let Some((va, vb)) = self.d.terrain.verts.get(a as usize).copied().zip(self.d.terrain.verts.get(b as usize).copied()) else { continue };
                    let base = self.d.terrain.verts.len() as u32;
                    for mut v in [va, vb] {
                        v.pos[1] -= drop;
                        self.d.terrain.verts.push(v);
                    }
                    self.d.terrain.tri(0, [a, base, base + 1]);
                    self.d.terrain.tri(0, [a, base + 1, b]);
                }
            }
        }
        if sea {
            for y in 0..n {
                for x in 0..n {
                    let hs = [g(x, y), g(x, y + 1), g(x + 1, y + 1), g(x + 1, y)];
                    if hs.iter().any(|h| *h < 0.4) {
                        let base = self.d.water.verts.len() as u32;
                        for (k, (a, b)) in [(0, 0), (0, 1), (1, 1), (1, 0)].into_iter().enumerate() {
                            let depth = (-hs.at(k) / 16.0).clamp(0.0, 1.0);
                            self.d.water.vert(v3((x + a) as f32 * step, 0.0, (y + b) as f32 * step), UP, [0.0; 2], rgb(depth, 0.0, 0.0, 1.0), 1.0);
                        }
                        self.d.water.tri(0, [base, base + 1, base + 2]);
                        self.d.water.tri(0, [base, base + 2, base + 3]);
                    }
                }
            }
        }
    }

    /// Ground quad from corners given clockwise when seen from above, in uv metres.
    fn flat(&mut self, mat: usize, p: [V2; 4], up: f32, scale: f32, col: [u8; 4]) {
        let v = p.map(|q| self.at(q, up + self.lift));
        let uv = p.map(|q| [q.x / scale % 64.0, q.y / scale % 64.0]);
        let ok = uv.iter().all(|u| (u[0] - uv[0][0]).abs() < 32.0 && (u[1] - uv[0][1]).abs() < 32.0);
        let uv = if ok { uv } else { p.map(|q| [(q.x - p[0].x) / scale, (q.y - p[0].y) / scale]) };
        self.d.fixed.quad(mat, [v[3], v[2], v[1], v[0]], [uv[3], uv[2], uv[1], uv[0]], col);
    }

    fn prop(&mut self, kind: usize, p: V3, yaw: f32, scale: f32, tint: V3) {
        let r = props::solid(kind);
        if r > 0.0 && self.level() < 2 {
            self.d.posts.push((p, r * scale));
        }
        let xf = Xf::yaw(yaw, p - self.o).scaled(v3(scale, scale, scale));
        let inst = Instance { rows: xf.rows(), tint: tint.w(1.0) };
        match self.d.sets.iter_mut().find(|s| s.0 == kind) {
            Some(s) => s.1.push(inst),
            None => self.d.sets.push((kind, vec![inst])),
        }
    }

    fn solid(&mut self, q: [V2; 4], lo: f32, hi: f32) {
        if self.level() < 2 {
            self.d.solids.push(Solid { q, lo, hi, top: false });
        }
    }

    fn block(&mut self, c: (i32, i32), zone: Zone) {
        let w = self.w;
        let level = self.level();
        let corners = w.corners(c);
        let sides = w.sides(c);
        let road = inset(corners, sides.map(|k| HALF_W.at(k as usize)));
        let walk = inset(corners, sides.map(|k| HALF_W.at(k as usize) + WALK_W.at(k as usize)));
        let mut rng = Rng::new(hash2(c.0, c.1, SEED + 900));
        let seg = [4, 1, 1, 1].at(level as usize);
        let grass = matches!(zone, Zone::Park | Zone::Suburb | Zone::Village) || (zone == Zone::Housing && rng.chance(0.4));
        let (mat, scale, col) = if zone == Zone::Stop {
            (tex::ASPHALT, 5.0, rgb(0.74, 0.73, 0.72, 0.1))
        } else if grass {
            (tex::GRASS, 3.0, rgb(0.92, 0.95, 0.75, 0.05))
        } else if matches!(zone, Zone::Industry | Zone::Port) {
            (tex::CONCRETE, 6.0, rgb(0.72, 0.71, 0.68, 0.08))
        } else if zone == Zone::Square {
            (tex::PAVING, 4.0, rgb(1.0, 0.95, 0.86, 0.15))
        } else {
            (tex::CONCRETE, 5.0, rgb(0.66, 0.64, 0.6, 0.06))
        };
        let list = city::buildings(w, c);
        if level == 3 {
            self.flat(mat, corners, 0.0, scale * 4.0, col);
            if !list.is_empty() {
                let n = list.len() as f32;
                let h = list.iter().map(|b| b.top() - b.y).sum::<f32>() / n;
                let q = inset(corners, [12.0; 4]);
                let y = w.height(q[0].lerp(q[2], 0.5));
                let col = list.first().map_or(WHITE, |b| b.color);
                let roof = if list.first().is_some_and(|b| b.roof != city::Roof::Flat) { city::far_roof(w.owner.at(ci(c.0, c.1))) } else { rgb(0.62, 0.6, 0.57, 0.1) };
                let p = [q[1], q[0], q[3], q[2]].map(|a| a.at(y) - self.o);
                for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[3]), (p[3], p[0])] {
                    let l = (b - a).len() / 6.2;
                    let r = h / 6.1;
                    self.d.fixed.quad(tex::FACADE, [a - UP * 4.0, b - UP * 4.0, b + UP * h, a + UP * h], [[0.0, r], [l, r], [l, 0.0], [0.0, 0.0]], col);
                }
                let top = p.map(|a| a + UP * h);
                self.d.fixed.poly(tex::FLAT, &top, 4.0, roof);
            }
            return;
        }
        for k in 0..4usize {
            let k1 = (k + 1) % 4;
            let class = sides.at(k);
            if class == 0 {
                continue;
            }
            let (rm, rs, rc) = if class == ALLEY { (tex::COBBLE, 3.0, rgb(0.95, 0.92, 0.88, 0.25)) } else { (tex::ASPHALT, 5.0, rgb(0.8, 0.8, 0.82, 0.16)) };
            for s in 0..seg {
                let (t0, t1) = (s as f32 / seg as f32, (s + 1) as f32 / seg as f32);
                let l = |q: &[V2; 4], t: f32| q.at(k).lerp(q.at(k1), t);
                let (a0, a1, b0, b1, c0, c1) = (l(&corners, t0), l(&corners, t1), l(&road, t0), l(&road, t1), l(&walk, t0), l(&walk, t1));
                self.flat(rm, [a0, a1, b1, b0], 0.0, rs, rc);
                self.flat(tex::PAVING, [b0, b1, c1, c0], 0.14, 2.6, rgb(0.92, 0.9, 0.86, 0.14));
                if level < 2 {
                    let (p, q) = (self.at(b1, self.lift), self.at(b0, self.lift));
                    self.d.fixed.wall(tex::FLAT, p, q, 0.14, 1.0, rgb(0.62, 0.61, 0.58, 0.15));
                }
            }
        }
        let cell = |a: i32, b: i32| walk[0].lerp(walk[1], a as f32 / seg as f32).lerp(walk[3].lerp(walk[2], a as f32 / seg as f32), b as f32 / seg as f32);
        for b in 0..seg {
            for a in 0..seg {
                self.flat(mat, [cell(a, b), cell(a + 1, b), cell(a + 1, b + 1), cell(a, b + 1)], 0.15, scale, col);
            }
        }
        for b in &list {
            let mut m = Mesh::default();
            city::emit(&mut m, b, level.into());
            self.d.fixed.append(&m, Xf::at(-self.o), None);
            if level < 2 {
                let mut m = Mesh::default();
                city::emit(&mut m, b, 2);
                self.d.caster.append(&m, Xf::at(-self.o), None);
            }
            self.solid(b.q, b.y - 3.0, b.top() + if b.usage == Use::Mosque { 8.0 } else { 0.9 });
        }
        if level < 2 {
            self.streets(c, &sides, &road, &walk, zone, &mut rng);
            self.markings(c);
        }
        let mid = corners[0].lerp(corners[2], 0.5);
        if let Some(s) = w.schools.iter().find(|s| s.cell == c) {
            let yard = s.yard(w);
            let q = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(x, z)| yard.at(x, z));
            let paint = rgb(0.9, 0.88, 0.8, 0.15);
            for b in 0..seg {
                for a in 0..seg {
                    let p = |a: i32, b: i32| q[0].lerp(q[1], a as f32 / seg as f32).lerp(q[3].lerp(q[2], a as f32 / seg as f32), b as f32 / seg as f32);
                    self.flat(tex::ASPHALT, [p(a, b), p(a + 1, b), p(a + 1, b + 1), p(a, b + 1)], 0.17, 4.0, rgb(0.86, 0.8, 0.74, 0.08));
                }
            }
            if level < 2 {
                let mut line = |a: V2, b: V2| {
                    let n = (b - a).norm().perp() * 0.04;
                    self.flat(tex::FLAT, [a - n, b - n, b + n, a + n], 0.185, 1.0, paint);
                };
                let at = |x: f32, z: f32| yard.at(x, z);
                for (a, b) in [((-0.8, -0.5), (0.8, -0.5)), ((0.8, -0.5), (0.8, 0.6)), ((0.8, 0.6), (-0.8, 0.6)), ((-0.8, 0.6), (-0.8, -0.5)), ((0.0, -0.5), (0.0, 0.6))] {
                    line(at(a.0, a.1), at(b.0, b.1));
                }
                let r = yard.half.y * 0.2;
                let round = |i: usize| at(0.0, 0.05) + heading(i as f32 / 20.0 * TAU).xz() * r;
                for i in 0..20 {
                    line(round(i), round(i + 1));
                }
                self.d.fixed.append(&yard.furniture(w, self.o), Xf::ID, None);
                for (a, b) in yard.walls() {
                    let n = (b - a).norm().perp() * 0.14;
                    let h = w.height(a).min(w.height(b));
                    self.solid([a - n, b - n, b + n, a + n], h - 1.0, w.height(a).max(w.height(b)) + 2.0);
                }
                for x in [-0.95, 0.95] {
                    let p = at(x, -0.75);
                    self.prop(props::BENCH, p.at(w.height(p) + 0.17), yaw_of(yard.f.z) + if x > 0.0 { -PI * 0.5 } else { PI * 0.5 }, 1.0, UP);
                }
            }
            return;
        }
        match zone {
            Zone::Stop if level < 3 => self.rest_stop(&corners, &sides),
            Zone::Park => {
                for _ in 0..if level < 2 { 22 } else { 9 } {
                    let p = walk[0].lerp(walk[1], rng.range(0.08, 0.92)).lerp(walk[3].lerp(walk[2], rng.range(0.08, 0.92)), rng.range(0.05, 0.95));
                    if (p - mid).len() > 6.0 {
                        let kind = rng.pick(&[props::PLANE, props::PLANE, props::PINE, props::CYPRESS, props::BUSH]);
                        self.tree(kind, p, &mut rng);
                    }
                }
                self.prop(props::FOUNTAIN, mid.at(w.height(mid) + 0.15), 0.0, 1.0, UP);
                for k in 0..4 {
                    let yaw = k as f32 * PI * 0.5;
                    let p = mid - heading(yaw).xz() * 5.4;
                    self.prop(props::BENCH, p.at(w.height(p) + 0.15), yaw + PI, 1.0, UP);
                }
                let yaw = PI * 0.25;
                let p = mid + heading(yaw).xz() * 5.3;
                let at = p.at(w.height(p) + 0.15);
                self.prop(props::RACK, at, yaw, 1.0, UP);
                self.d.bars.push((at, yaw));
            }
            Zone::Square if list.is_empty() => {
                if level < 2 {
                    for k in 0..10 {
                        let p = mid + heading(k as f32 * 0.63).xz() * rng.range(7.0, 13.0);
                        let kind = rng.pick(&[props::TABLE, props::BENCH, props::PLANE]);
                        self.prop(kind, p.at(w.height(p) + 0.15), rng.f() * TAU, 1.0, UP);
                    }
                }
                self.clock_tower(mid);
            }
            Zone::Port if level < 3 => {
                let sea = v2(w.height(mid - v2(150.0, 0.0)) - w.height(mid + v2(150.0, 0.0)), w.height(mid - v2(0.0, 150.0)) - w.height(mid + v2(0.0, 150.0)));
                if rng.chance(0.4) {
                    self.prop(props::CRANE, mid.at(w.height(mid) + 0.1), yaw_of(sea.at(0.0)) + PI, 1.0, v3(0.75, 0.32, 0.12));
                } else {
                    for k in 0..6 {
                        let p = mid + v2((k % 3) as f32 * 7.0 - 7.0, (k / 3) as f32 * 4.0 - 2.0);
                        for y in 0..1 + rng.below(3) {
                            let c = rng.pick(&[v3(0.55, 0.16, 0.12), v3(0.14, 0.3, 0.45), v3(0.2, 0.4, 0.28), v3(0.7, 0.55, 0.2)]);
                            self.prop(props::CONTAINER, p.at(w.height(p) + 0.12 + y as f32 * 2.6), 0.0, 1.0, c);
                        }
                        let h = w.height(p);
                        self.solid([p + v2(-3.0, -1.2), p + v2(3.0, -1.2), p + v2(3.0, 1.2), p + v2(-3.0, 1.2)], h - 1.0, h + 2.6);
                    }
                }
            }
            Zone::Suburb | Zone::Village => {
                for _ in 0..if level < 2 { 7 } else { 3 } {
                    let p = walk[0].lerp(walk[1], rng.range(0.3, 0.7)).lerp(walk[3].lerp(walk[2], rng.range(0.3, 0.7)), rng.range(0.32, 0.68));
                    if !list.iter().any(|b| in_solid(&b.q, p, 1.5)) {
                        self.tree(rng.pick(&[props::OLIVE, props::CYPRESS, props::PLANE, props::PINE]), p, &mut rng);
                    }
                }
            }
            _ => {}
        }
    }

    fn tree(&mut self, kind: usize, p: V2, rng: &mut Rng) {
        let h = self.w.height(p);
        let v = rng.range(0.8, 1.12);
        self.prop(kind, p.at(h), rng.f() * TAU, rng.range(0.75, 1.25), v3(v, v, v));
        if let Some(i) = self.d.sets.iter_mut().find(|s| s.0 == kind).and_then(|s| s.1.last_mut()) {
            i.tint[3] = v;
        }
    }

    fn streets(&mut self, c: (i32, i32), sides: &[u8; 4], road: &[V2; 4], walk: &[V2; 4], zone: Zone, rng: &mut Rng) {
        let first = (0..4).find(|k| sides.at(*k) >= STREET).unwrap_or(4);
        for k in 0..4usize {
            let class = sides.at(k);
            if class < STREET {
                continue;
            }
            let (a, b) = (road.at(k), road.at((k + 1) % 4));
            let (wa, wb) = (walk.at(k), walk.at((k + 1) % 4));
            let l = (b - a).len();
            let t = (b - a).norm();
            let yaw = yaw_of(t.at(0.0));
            let green = class == AVENUE || (matches!(zone, Zone::Suburb | Zone::Housing) && hash2(c.0, c.1, k as u32).is_multiple_of(3));
            if k == first
                && let Some((p, yaw)) = crate::rollout::cabinet(self.w, c)
            {
                self.prop(props::CABINET, p.at(self.w.height(p) + 0.14), yaw, 1.0, UP);
            }
            let halt = crate::bus::stop(self.w, c, k);
            let mut x = 4.0;
            let mut n = 0;
            while x < l - 4.0 {
                let p = (a + t * x).lerp(wa.lerp(wb, x / l), 0.2);
                let h = self.w.height(p) + 0.14;
                match n % 4 {
                    _ if halt.is_some_and(|s| s.0 == n) => {
                        self.prop(props::STOP, p.at(h), yaw + PI * 0.5, 1.0, UP);
                        self.d.stops.push((p.at(h), yaw));
                        if self.w.coaches.iter().any(|c| (*c - p).len() < 1.0) {
                            let q = p + t * crate::ferry::ASIDE;
                            crate::ferry::machine(&mut self.d.fixed, Xf::yaw(yaw - PI * 0.5, q.at(h) - self.o));
                            self.d.posts.push((q.at(h), 0.36));
                        }
                    }
                    0 => {
                        self.prop(props::LAMP, p.at(h), yaw + PI * 0.5, 1.0, UP);
                        self.d.lamps.push((p - t.perp() * 1.6).at(h + 6.8));
                    }
                    2 if green => {
                        let kind = match self.w.owner.at(ci(c.0, c.1)) {
                            1 if class == AVENUE && self.w.height(p) < 6.0 => props::PALM,
                            5 => props::FIR,
                            6 => props::PALM,
                            7 if n % 8 == 2 => props::CYPRESS,
                            _ => props::PLANE,
                        };
                        self.tree(kind, p, rng);
                    }
                    1 if rng.chance(0.25) => self.prop(props::BIN, p.at(h), yaw - PI * 0.5, 1.0, UP),
                    3 if rng.chance(0.2) => self.prop(props::BENCH, p.at(h), yaw - PI * 0.5, 1.0, UP),
                    _ => {}
                }
                x += 6.6;
                n += 1;
            }
            if class == AVENUE {
                let p = a.lerp(wa, 0.3) + t * 0.6;
                self.prop(props::SIGNAL, p.at(self.w.height(p) + 0.14), yaw + PI, 1.0, UP);
            }
            let mut x = 9.0;
            while x < l - 9.0 {
                if rng.chance(if zone == Zone::Village { 0.12 } else { 0.42 }) {
                    let p = a + t * x - t.perp() * KERB;
                    self.d.spots.push((p.at(self.w.height(p)), yaw + if k % 2 == 0 { 0.0 } else { PI }));
                }
                x += 6.2;
            }
        }
    }

    fn markings(&mut self, (i, j): (i32, i32)) {
        let paint = rgb(0.86, 0.85, 0.8, 0.2);
        for d in 0..2 {
            let Some(e) = self.w.edge(ni(i, j), d) else { continue };
            let (Some(&a), Some(&b)) = (e.pts.first(), e.pts.last()) else { continue };
            if e.class < STREET || e.class > AVENUE || e.pts.len() != 2 {
                continue;
            }
            let t = (b - a).norm();
            let l = (b - a).len();
            let n = t.perp();
            let half = HALF_W.at(e.class as usize);
            let start = half + 4.6;
            let mut x = start;
            while x < l - start {
                let len: f32 = if e.class == AVENUE { 4.0 } else { 2.0 };
                let offs: &[f32] = if e.class == AVENUE { &[-0.12, 0.12] } else { &[0.0] };
                for o in offs {
                    let p = a + t * x + n * *o;
                    let q = p + t * len.min(l - start - x).max(0.1);
                    self.flat(tex::FLAT, [p - n * 0.06, q - n * 0.06, q + n * 0.06, p + n * 0.06], 0.02, 1.0, paint);
                }
                x += if e.class == AVENUE { 4.0 } else { 5.0 };
            }
            if self.level() == 0 && (!hash2(i, j, 5 + d as u32).is_multiple_of(3) || e.class == AVENUE) {
                for end in [half + 1.2, l - half - 3.8] {
                    let mut o = -half + 0.5;
                    while o < half - 0.4 {
                        let p = a + t * end + n * o;
                        self.flat(tex::FLAT, [p, p + t * 2.6, p + t * 2.6 + n * 0.45, p + n * 0.45], 0.02, 1.0, paint);
                        o += 0.95;
                    }
                }
            }
        }
    }

    fn rural(&mut self, i: i32, j: i32, d: usize) {
        let w = self.w;
        let level = self.level();
        let Some(e) = w.edge(ni(i, j), d) else { return };
        if let Some(s) = w.spans.of((i, j), ni(i, j), d) {
            if level < 3 || e.class == HIGHWAY {
                let work = crate::bridge::emit(w, s, ni(i, j), self.o, level, self.lift);
                self.d.fixed.append(&work.mesh, Xf::ID, None);
                self.d.caster.append(&work.mesh, Xf::ID, None);
                self.d.caster.append(&work.shade, Xf::ID, None);
                if level < 2 {
                    self.d.solids.extend(work.solids);
                    self.d.lamps.extend(work.lamps);
                }
            }
            return;
        }
        let other = [(i, j - 1), (i - 1, j)].get(d).copied();
        let both = other.is_some_and(|o| w.zone.at(ci(i, j)).paved() && w.zone.at(ci(o.0, o.1)).paved());
        if both || (level == 3 && e.class != HIGHWAY) {
            return;
        }
        let half = HALF_W.at(e.class as usize);
        let col = rgb(0.78, 0.77, 0.76, 0.14);
        let paint = rgb(0.86, 0.85, 0.78, 0.2);
        let side = |k: usize| {
            let p = e.pts.at(k);
            let a = if k == 0 { p } else { e.pts.at(k - 1) };
            let b = if k + 1 >= e.pts.len() { p } else { e.pts.at(k + 1) };
            (p, (b - a).norm().perp())
        };
        let mut run = 0.0;
        for k in 0..e.pts.len() - 1 {
            let ((p, n), (q, m)) = (side(k), side(k + 1));
            let l = (q - p).len();
            let sub = if level < 2 && l > 14.0 { (l / 10.0) as i32 } else { 1 };
            for s in 0..sub {
                let (t0, t1) = (s as f32 / sub as f32, (s + 1) as f32 / sub as f32);
                let (a, b, na, nb) = (p.lerp(q, t0), p.lerp(q, t1), n.lerp(m, t0), n.lerp(m, t1));
                self.flat(tex::ASPHALT, [a - na * half, b - nb * half, b + nb * half, a + na * half], 0.0, 5.0, col);
                if level < 2 {
                    let up = self.lift;
                    for (sg, x0, x1) in [(1.0, a, b), (-1.0, b, a)] {
                        let (n0, n1) = if sg > 0.0 { (na, nb) } else { (-nb, -na) };
                        let v = [self.at(x0 + n0 * half, up), self.at(x0 + n0 * (half + 1.7), up - 0.55), self.at(x1 + n1 * (half + 1.7), up - 0.55), self.at(x1 + n1 * half, up)];
                        self.d.fixed.quad(tex::SAND, v, [[0.0, 0.0], [0.0, 0.5], [2.0, 0.5], [2.0, 0.0]], rgb(0.62, 0.6, 0.54, 0.05));
                    }
                    for o in [-half + 0.3, half - 0.3] {
                        self.flat(tex::FLAT, [a + na * (o - 0.06), b + nb * (o - 0.06), b + nb * (o + 0.06), a + na * (o + 0.06)], 0.02, 1.0, paint);
                    }
                    let len = (b - a).len();
                    let mut x = (6.0 - run % 6.0) % 6.0;
                    while x < len - 2.4 {
                        let (g, h) = (a.lerp(b, x / len), a.lerp(b, (x + 2.4) / len));
                        self.flat(tex::FLAT, [g - na * 0.07, h - na * 0.07, h + na * 0.07, g + na * 0.07], 0.02, 1.0, paint);
                        x += 6.0;
                    }
                    run += len;
                }
            }
        }
        if level < 3 {
            for n in [ni(i, j), ni(i + DIRS.at(d).0, j + DIRS.at(d).1)] {
                let c = w.node(n);
                let ring: Vec<V3> = (0..10).map(|k| self.at(c + heading(-k as f32 * TAU / 10.0).xz() * half, self.lift + 0.004)).collect();
                self.d.fixed.poly(tex::ASPHALT, &ring, 5.0, col);
            }
        }
        if e.class == COUNTRY && level < 3 && d < 4 {
            for t in [1usize, 4] {
                let (p, n) = side(t);
                let q = p + n * (half + 3.4);
                if w.height(q) > 2.0 {
                    self.prop(props::POLE, q.at(w.height(q)), yaw_of(n.at(0.0)) - PI * 0.5, 1.0, UP);
                }
            }
        }
    }

    fn site(&mut self, p: &Place) {
        let s = crate::sites::emit(self.w, p, self.o, self.level());
        for m in [&mut self.d.fixed, &mut self.d.caster] {
            m.append(&s.mesh, Xf::ID, None);
        }
        for q in s.solids {
            if self.level() < 2 {
                self.d.solids.push(q);
            }
        }
        if self.level() < 2 {
            self.d.posts.extend(s.posts);
            self.d.lamps.extend(s.lamps);
        }
        for (kind, at, yaw, size, tint) in s.props {
            self.prop(kind, at.at(self.w.height(at)), yaw, size, tint);
        }
    }
    /// Shops, tables and parking beside a country road.
    fn rest_stop(&mut self, corners: &[V2; 4], sides: &[u8; 4]) {
        let Some(k) = (0..4usize).find(|k| sides.at(*k) > 0) else { return };
        let (a, b) = (corners.at(k), corners.at((k + 1) % 4));
        let t = (b - a).norm();
        let n = t.perp();
        let mid = a.lerp(b, 0.5);
        let place = |x: f32, z: f32| mid + t * x + n * z;
        let yaw = yaw_of(n.at(0.0));
        let paint = rgb(0.9, 0.89, 0.84, 0.2);
        for i in 0..7 {
            let x = i as f32 * 3.0 - 9.0;
            self.flat(tex::FLAT, [place(x - 0.06, 13.0), place(x + 0.06, 13.0), place(x + 0.06, 18.0), place(x - 0.06, 18.0)], 0.17, 1.0, paint);
            if i < 6 && i % 2 == 0 && self.level() < 2 {
                let p = place(x + 1.5, 15.6);
                self.d.spots.push((p.at(self.w.height(p)), yaw));
            }
        }
        // Drive-through bays for rigs behind the buildings.
        let Some(lot) = crate::longhaul::Lot::new(corners, sides) else { return };
        let bay = |x: f32, z: f32| lot.bay(x, z);
        let [first, _, last] = crate::longhaul::BAYS;
        for z in [first - 2.1, first + 2.1, last - 2.1, last + 2.1] {
            self.flat(tex::FLAT, [bay(-10.0, z - 0.07), bay(10.0, z - 0.07), bay(10.0, z + 0.07), bay(-10.0, z + 0.07)], 0.17, 1.0, paint);
        }
        if self.level() < 2 {
            for z in [first, last] {
                let p = bay(0.0, z);
                self.d.berths.push((p.at(self.w.height(p)), yaw_of(t.at(0.0))));
            }
            for x in [-13.0, 13.0] {
                let p = bay(x, 56.6);
                let h = self.w.height(p) + 0.14;
                self.prop(props::LAMP, p.at(h), yaw + PI, 1.0, UP);
                self.d.lamps.push((p - n * 1.6).at(h + 6.8));
            }
        }
        for (kind, x, z, turn) in [
            (props::TABLE, -14.5, 21.0, 0.0),
            (props::TABLE, -18.0, 23.5, 1.0),
            (props::TABLE, -14.0, 24.6, 2.2),
            (props::PARASOL, -16.0, 22.4, 0.0),
            (props::BENCH, 13.5, 24.5, PI),
            (props::BIN, 11.0, 24.8, 0.0),
            (props::PLANE, -28.0, 14.0, 0.0),
            (props::PLANE, 28.0, 15.0, 2.0),
        ] {
            let p = place(x, z);
            self.prop(kind, p.at(self.w.height(p) + 0.15), yaw + turn, 1.0, if kind == props::PARASOL { v3(0.76, 0.34, 0.22) } else { UP });
        }
        for x in [-17.0, 17.0] {
            let p = place(x, 11.0);
            let h = self.w.height(p) + 0.14;
            self.prop(props::LAMP, p.at(h), yaw + PI, 1.0, UP);
            self.d.lamps.push((p + n * 1.6).at(h + 6.8));
        }
        // The sign that is seen from down the road.
        let p = place(12.0, 8.0);
        let y = self.w.height(p);
        let f = Xf::yaw(yaw, p.at(y) - self.o);
        for s in [-1.0, 1.0] {
            let c = f.point(v3(0.0, 0.0, s * 1.3));
            self.d.fixed.tube(tex::FLAT, &[(c, 0.12), (c + UP * 7.6, 0.1)], 10, rgb(0.86, 0.87, 0.88, 0.3), true);
        }
        for (up, tall, col) in [(6.7, 0.85, rgb(0.7, 0.2, 0.13, 0.3)), (5.2, 0.5, rgb(0.93, 0.89, 0.78, 0.3)), (4.1, 0.5, rgb(0.16, 0.36, 0.34, 0.3))] {
            self.d.fixed.boxed(tex::FLAT, Xf { t: f.point(UP * up), ..f }, v3(0.12, tall, 1.55), 1.0, col);
        }
        self.d.posts.push((p.at(y), 0.5));
    }

    /// Trees, crops and grass of one cell; a `kept` one has grass alone.
    fn nature(&mut self, i: i32, j: i32, kept: bool) {
        let w = self.w;
        let level = self.level();
        let mut rng = Rng::new(hash2(i, j, SEED + 1000));
        let c = v2((i as f32 + 0.5) * CELL - ORIGIN, (j as f32 + 0.5) * CELL - ORIGIN);
        let h = w.height(c);
        if h < -8.0 {
            return;
        }
        let (wood, field) = if kept { (0.0, 0.0) } else { (forest(w, c), farmland(w, c)) };
        let site = if kept { w.places.iter().map(|p| ni(p.node.0, p.node.1)).map(|n| w.node(n) + w.away(n) * 34.0).find(|q| (*q - c).len() < 5.0 * CELL) } else { None };
        let edges = w.edges_near(c);
        let count = if field > 0.5 || kept { 0 } else { (wood * 15.0 + rng.f() * 2.0) as usize };
        let place = |rng: &mut Rng| c + v2(rng.f() - 0.5, rng.f() - 0.5) * CELL;
        let farms: Vec<_> = w.farms.iter().filter(|f| (f.mid - c).len() < 200.0).collect();
        let quay = w.piers.iter().find(|q| q.near(c, CELL));
        let clear = |p: V2, r: f32| {
            !quay.is_some_and(|q| q.near(p, r)) && !farms.iter().any(|f| f.owns(p, r)) && !edges.iter().any(|e| e.nearest(p).0 < HALF_W.at(e.class as usize) + r) && w.block_at(p).is_none()
        };
        for k in 0..count {
            let p = place(&mut rng);
            let y = w.height(p);
            let up = w.normal(p).y;
            let roll = rng.f();
            if (level == 2 && k % 3 != 0) || y < 3.2 || up < 0.78 || y > 640.0 || !clear(p, 2.6) {
                continue;
            }
            let land = w.land_of((i, j));
            let kind = if y > 300.0 || land == lands::NORTH && roll < 0.75 {
                props::FIR
            } else if land == lands::SOUTH && y < 60.0 && roll < 0.3 {
                props::PALM
            } else if land == lands::WEST && roll < 0.6 {
                if roll < 0.35 { props::CYPRESS } else { props::OLIVE }
            } else if y < 45.0 {
                if roll < 0.55 {
                    props::PINE
                } else if roll < 0.75 {
                    props::CYPRESS
                } else {
                    props::OLIVE
                }
            } else if roll < 0.45 {
                props::PLANE
            } else if roll < 0.7 {
                props::PINE
            } else if roll < 0.8 {
                props::CYPRESS
            } else {
                props::BUSH
            };
            self.tree(kind, p, &mut rng);
        }
        if field > 0.5 && h > 5.0 {
            let s = hash2(i / 3, j / 3, 77);
            if s.is_multiple_of(3) && w.land_of((i, j)) == lands::WEST {
                // Rows of vines.
                for k in 0..if level < 2 { 112 } else { 0 } {
                    let p = c + v2((k % 7) as f32 / 7.0 - 0.45, (k / 7) as f32 / 16.0 - 0.47) * CELL;
                    if clear(p, 3.0) && farmland(w, p) > 0.5 {
                        self.prop(props::BUSH, p.at(w.height(p) - 0.2), rng.f() * TAU, rng.range(0.55, 0.75), v3(0.9, 1.0, 0.7));
                    }
                }
            } else if s.is_multiple_of(3) && w.land_of((i, j)) != lands::EAST {
                let n = if level < 2 { 7 } else { 4 };
                for a in 0..n {
                    for b in 0..n {
                        let p = c + v2((a as f32 + 0.5) / n as f32 - 0.5, (b as f32 + 0.5) / n as f32 - 0.5) * CELL;
                        if clear(p, 3.0) && farmland(w, p) > 0.5 {
                            self.tree(props::OLIVE, p, &mut rng);
                        }
                    }
                }
            } else if s % 3 == 1 && level < 2 {
                for _ in 0..3 {
                    let p = place(&mut rng);
                    if clear(p, 4.0) {
                        self.prop(props::BALE, p.at(w.height(p)), rng.f() * TAU, 1.0, UP);
                    }
                }
            }
        }
        if level < 2 {
            for _ in 0..if level == 0 { 46 } else { 6 } {
                let p = place(&mut rng);
                let y = w.height(p);
                if y < 3.4 || !clear(p, 1.8) || site.is_some_and(|q| (q - p).len() < 36.0) {
                    continue;
                }
                let n = w.normal(p).y;
                if n < 0.74 && rng.chance(0.2) {
                    self.prop(props::BOULDER, p.at(y - 0.3), rng.f() * TAU, rng.range(0.5, 1.6), UP);
                } else if n > 0.8 {
                    let kind = if rng.chance(0.12) { props::BUSH } else { props::TUFT };
                    if level == 0 || kind == props::BUSH {
                        self.tree(kind, p, &mut rng);
                    }
                }
            }
        }
    }

    fn farm(&mut self, f: &Farm) {
        let y = crate::farm::yard(self.w, f, self.o);
        for q in y.earth {
            let q = if (q[1] - q[0]).cross(q[3] - q[0]) * v2(1.0, 0.0).cross(v2(1.0, 0.0).perp()) > 0.0 { q } else { [q[3], q[2], q[1], q[0]] };
            self.flat(tex::SAND, q, 0.05, 3.0, rgb(0.74, 0.66, 0.52, 0.04));
        }
        for m in [&mut self.d.fixed, &mut self.d.caster] {
            m.append(&y.mesh, Xf::ID, None);
        }
        for (q, lo, hi) in y.solids {
            self.solid(q, lo, hi);
        }
        if self.level() < 2 {
            self.d.posts.extend(y.posts);
        }
        for (kind, p, yaw, tint) in y.props {
            self.prop(kind, p.at(self.w.height(p)), yaw, 1.0, tint);
        }
    }

    fn airfield(&mut self, (i, j): (i32, i32)) {
        let w = self.w;
        let Some(p) = w.places.iter().find(|p| p.kind == Kind::Airfield) else { return };
        let mid = p.node.1 - 3;
        let q = w.corners((i, j));
        let (mat, col) = if j == mid {
            (tex::ASPHALT, rgb(0.62, 0.62, 0.63, 0.1))
        } else if j == mid + 1 {
            (tex::CONCRETE, rgb(0.8, 0.79, 0.76, 0.1))
        } else {
            return;
        };
        self.flat(mat, q, 0.03, 6.0, col);
        if j == mid && self.level() < 2 {
            let c = q[0].lerp(q[2], 0.5);
            for k in 0..3 {
                let a = c + v2(k as f32 * 19.0 - 26.0, -0.4);
                self.flat(tex::FLAT, [a, a + v2(11.0, 0.0), a + v2(11.0, 0.8), a + v2(0.0, 0.8)], 0.06, 1.0, rgb(0.9, 0.9, 0.88, 0.2));
            }
        }
    }

    fn mass(&mut self, mat: usize, c: V2, half: V3, base: f32, col: [u8; 4], scale: f32) {
        let y = self.w.height(c) + base;
        for m in [&mut self.d.fixed, &mut self.d.caster] {
            m.boxed(mat, Xf::at(c.at(y + half.y) - self.o), half, scale, col);
        }
        self.solid([c + v2(-half.x, -half.z), c + v2(half.x, -half.z), c + v2(half.x, half.z), c + v2(-half.x, half.z)], y, y + half.y * 2.0);
    }

    fn clock_tower(&mut self, c: V2) {
        let stone = rgb(0.95, 0.88, 0.76, 0.1);
        for (y, r, h) in [(-1.0, 2.6, 0.8), (0.4, 1.7, 5.2), (10.8, 2.0, 0.2), (11.2, 1.5, 2.2)] {
            self.mass(tex::STONE, c, v3(r, h, r), y, stone, 3.0);
        }
        let y = self.w.height(c);
        for k in 0..4 {
            let f = Xf::yaw(k as f32 * PI * 0.5, c.at(y + 13.6) - self.o);
            self.d.fixed.boxed(tex::FLAT, Xf { t: f.point(v3(0.0, 0.0, 1.52)), ..f }, v3(1.0, 1.0, 0.03), 1.0, rgb(0.96, 0.95, 0.9, 0.3));
            self.d.fixed.boxed(tex::FLAT, Xf { t: f.point(v3(0.0, 0.3, 1.56)), ..f }, v3(0.05, 0.42, 0.02), 1.0, rgb(0.1, 0.1, 0.1, 0.3));
            self.d.fixed.boxed(tex::FLAT, Xf { t: f.point(v3(0.25, 0.0, 1.56)), ..f }, v3(0.3, 0.05, 0.02), 1.0, rgb(0.1, 0.1, 0.1, 0.3));
        }
        let top = c.at(y + 15.6) - self.o;
        self.d.fixed.tube(tex::METAL, &[(top, 2.2), (top + UP * 3.2, 0.05)], 4, rgb(0.42, 0.5, 0.48, 0.4), false);
    }

    fn landmark(&mut self, p: &Place) {
        let w = self.w;
        let c = w.node(ni(p.node.0, p.node.1));
        let conc = rgb(0.78, 0.76, 0.72, 0.08);
        match p.kind {
            Kind::Prison => {
                let c = c - v2(0.0, CELL * 1.5);
                let r = CELL * 1.25;
                for (a, h) in [
                    (v2(0.0, -r), v3(r, 4.0, 0.4)),
                    (v2(-r, 0.0), v3(0.4, 4.0, r)),
                    (v2(r, 0.0), v3(0.4, 4.0, r)),
                    (v2(-r * 0.55, r), v3(r * 0.45, 4.0, 0.4)),
                    (v2(r * 0.55, r), v3(r * 0.45, 4.0, 0.4)),
                ] {
                    self.mass(tex::CONCRETE, c + a, h, -1.0, conc, 4.0);
                }
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let t = c + v2(x, z) * r;
                    self.mass(tex::CONCRETE, t, v3(2.2, 5.5, 2.2), -1.0, conc, 4.0);
                    self.mass(tex::GLASS, t, v3(2.0, 0.9, 2.0), 10.0, WHITE, 4.0);
                    self.mass(tex::METAL, t, v3(2.6, 0.15, 2.6), 11.8, conc, 4.0);
                }
                for k in 0..3 {
                    let b = c + v2(-38.0 + k as f32 * 38.0, -14.0);
                    self.mass(tex::FACADE_WORK, b, v3(12.0, 6.2, 30.0), -0.5, rgb(0.8, 0.78, 0.7, 0.1), 6.2);
                }
                self.mass(tex::CONCRETE, c + v2(0.0, 44.0), v3(16.0, 3.2, 8.0), -0.5, conc, 4.0);
            }
            Kind::Airfield => {
                for k in 0..4 {
                    let b = c + v2(-150.0 + k as f32 * 62.0, -CELL * 0.55);
                    self.mass(tex::METAL, b, v3(22.0, 5.5, 13.0), 0.0, rgb(0.72, 0.77, 0.8, 0.25), 5.0);
                    let y = w.height(b);
                    self.d.fixed.tube(tex::METAL, &[(b.at(y + 9.0) - v3(22.4, 0.0, 0.0) - self.o, 13.4), (b.at(y + 9.0) + v3(22.4, 0.0, 0.0) - self.o, 13.4)], 16, rgb(0.62, 0.68, 0.7, 0.3), false);
                }
                let t = c + v2(130.0, -CELL * 0.5);
                self.mass(tex::CONCRETE, t, v3(3.0, 9.0, 3.0), 0.0, conc, 4.0);
                self.mass(tex::GLASS, t, v3(4.4, 1.6, 4.4), 18.0, WHITE, 4.0);
                self.mass(tex::METAL, t, v3(5.0, 0.2, 5.0), 21.2, conc, 4.0);
                self.mass(tex::FACADE_WORK, t + v2(34.0, 4.0), v3(26.0, 4.5, 9.0), 0.0, conc, 6.0);
            }
            Kind::Lighthouse => {
                let y = w.height(c).max(1.0) - 1.0;
                let o = c.at(y) - self.o;
                let white = rgb(0.95, 0.94, 0.9, 0.2);
                self.d.fixed.tube(tex::PLASTER, &[(o, 3.4), (o + UP * 20.0, 2.1), (o + UP * 20.0, 3.0), (o + UP * 20.6, 3.0), (o + UP * 20.6, 1.7)], 16, white, false);
                self.d.fixed.tube(tex::PLASTER, &[(o + UP * 7.0, 2.99), (o + UP * 12.0, 2.65)], 16, rgb(0.66, 0.16, 0.13, 0.2), false);
                self.d.fixed.tube(tex::GLASS, &[(o + UP * 20.6, 1.6), (o + UP * 23.4, 1.6)], 12, WHITE, false);
                self.d.fixed.tube(tex::METAL, &[(o + UP * 23.4, 2.0), (o + UP * 25.6, 0.05)], 12, rgb(0.6, 0.18, 0.14, 0.3), false);
                self.solid([c + v2(-3.0, -3.0), c + v2(3.0, -3.0), c + v2(3.0, 3.0), c + v2(-3.0, 3.0)], y, y + 20.0);
                self.d.lamps.push(c.at(y + 22.0));
            }
            Kind::Beach => {
                for s in crate::shore::parasols(w, p) {
                    self.prop(props::PARASOL, s.at, s.yaw, 1.0, s.tint);
                }
                self.mass(tex::WOOD, c, v3(4.0, 1.5, 2.6), 0.0, rgb(0.8, 0.86, 0.88, 0.1), 2.5);
                self.mass(tex::METAL, c, v3(4.8, 0.1, 3.4), 3.0, rgb(0.7, 0.3, 0.2, 0.1), 2.5);
            }
            _ => {}
        }
    }
}

pub fn forest(w: &World, p: V2) -> f32 {
    let more = match w.land_at(p) {
        lands::EAST => -0.12,
        lands::NORTH => 0.13,
        lands::WEST => -0.03,
        _ => 0.0,
    };
    smooth(0.46, 0.66, more + fbm(p.x * 0.0016, p.y * 0.0016, SEED + 20, 3, 0))
}
pub fn farmland(w: &World, p: V2) -> f32 {
    if w.farms.iter().any(|f| (f.mid - p).len2() < 14400.0 && f.tilled(p)) {
        return 1.0;
    }
    let (i, j) = World::cell_of(p);
    let plain = w.land_at(p) == lands::EAST;
    let near = plain || (-3..=3).step_by(3).any(|b| (-3..=3).step_by(3).any(|a| w.owner.at(ci(i + a * 3, j + b * 3)) >= 10));
    let plot = v2((p.x / 88.0 + noise(p.y * 0.004, 3.0, 9, 0) * 2.0).floor(), (p.y / 66.0 + noise(p.x * 0.004, 7.0, 9, 0) * 2.0).floor());
    let on = unit(hash2(plot.x as i32, plot.y as i32, SEED + 30));
    f32::from(near && on < if plain { 0.72 } else { 0.55 } && forest(w, p) < 0.35 && w.wild.at(ni(i, j)) < 0.75)
}

/// Whether `p` lies in a convex footprint grown by `r`.
pub fn in_solid(q: &[V2; 4], p: V2, r: f32) -> bool {
    let c = (q[0] + q[1] + q[2] + q[3]) * 0.25;
    let [a, b, d, e] = *q;
    [(a, b), (b, d), (d, e), (e, a)].iter().all(|(s, t)| {
        let n = (*t - *s).norm().perp();
        let sign = if (c - *s).dot(n) >= 0.0 { 1.0 } else { -1.0 };
        (p - *s).dot(n) * sign >= -r
    })
}

pub struct Loaded {
    pub terrain: Option<Shared>,
    pub fixed: Option<Shared>,
    pub caster: Option<Shared>,
    pub water: Option<Shared>,
    pub sets: Vec<(usize, u32, u32)>,
    pub instances: Option<Rc<Buffer>>,
    pub solids: Vec<Solid>,
    pub posts: Vec<(V3, f32)>,
    pub berths: Vec<(V3, f32)>,
    pub spots: Vec<(V3, f32)>,
    /// Bus stops, and which way the traffic beside them runs.
    pub stops: Vec<(V3, f32)>,
    /// Pull-up bars.
    pub bars: Vec<(V3, f32)>,
    pub lamps: Vec<V3>,
    pub buildings: Vec<Building>,
    seen: u32,
}

type Queue = Arc<(Mutex<Vec<(f32, Key)>>, Condvar)>;

pub struct Streamer {
    pub world: Arc<World>,
    pub loaded: HashMap<Key, Loaded>,
    pending: HashSet<Key>,
    queue: Queue,
    ready: mpsc::Receiver<Data>,
    backlog: Vec<Data>,
    props: Vec<(Shared, Shared)>,
    tick: u32,
    pub draw_scale: f32,
}

impl Streamer {
    pub fn new(world: Arc<World>) -> Self {
        let (tx, ready) = mpsc::channel();
        let queue: Queue = Arc::new((Mutex::new(Vec::new()), Condvar::new()));
        let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4));
        for _ in 0..threads {
            let (q, tx, w) = (queue.clone(), tx.clone(), world.clone());
            std::thread::spawn(move || {
                loop {
                    let key = {
                        let Ok(mut l) = q.0.lock() else { return };
                        loop {
                            let best = l.iter().enumerate().min_by(|a, b| a.1.0.total_cmp(&b.1.0)).map(|(i, _)| i);
                            if let Some(i) = best {
                                break l.swap_remove(i).1;
                            }
                            match q.1.wait(l) {
                                Ok(g) => l = g,
                                Err(_) => return,
                            }
                        }
                    };
                    let mut d = build(&w, key);
                    if key.0 < 2 {
                        let s = SPAN.at(key.0 as usize);
                        for j in 0..s {
                            for i in 0..s {
                                d.buildings.extend(city::buildings(&w, (key.1 * s + i, key.2 * s + j)));
                            }
                        }
                    }
                    if tx.send(d).is_err() {
                        return;
                    }
                }
            });
        }
        let props = (0..props::KINDS).map(|k| (Rc::new(props::build(k, false).upload()), Rc::new(props::build(k, true).upload()))).collect();
        Self { world, loaded: HashMap::new(), pending: HashSet::new(), queue, ready, backlog: Vec::new(), props, tick: 0, draw_scale: 1.0 }
    }

    fn finish(&mut self, d: Data) {
        let up = |m: &Mesh| (!m.is_empty()).then(|| Rc::new(m.upload()));
        let mut all = Vec::new();
        let mut sets = Vec::new();
        for (k, l) in &d.sets {
            sets.push((*k, all.len() as u32, l.len() as u32));
            all.extend_from_slice(l);
        }
        let instances = (!all.is_empty()).then(|| instances(&all));
        self.pending.remove(&d.key);
        self.loaded.insert(
            d.key,
            Loaded {
                terrain: up(&d.terrain),
                fixed: up(&d.fixed),
                caster: up(&d.caster),
                water: up(&d.water),
                sets,
                instances,
                solids: d.solids,
                posts: d.posts,
                spots: d.spots,
                berths: d.berths,
                stops: d.stops,
                bars: d.bars,
                lamps: d.lamps,
                buildings: d.buildings,
                seen: self.tick,
            },
        );
    }

    /// Chooses visible tiles, requests missing ones and appends them to the scene. Returns tiles still missing.
    pub fn update(&mut self, eye: V3, scene: &mut Scene, budget: usize) -> usize {
        // Height counts from the ground below, or mountains would be drawn as if from the air.
        let eye = v3(eye.x, eye.y - self.world.height(eye.xz()).max(0.0), eye.z);
        self.tick += 1;
        self.backlog.extend(self.ready.try_iter());
        let mut done = 0;
        while done < budget {
            let Some(i) = self.backlog.iter().enumerate().min_by_key(|(_, d)| d.key.0).map(|(i, _)| i) else { break };
            let d = self.backlog.swap_remove(i);
            done += 1;
            self.finish(d);
        }
        let mut wanted: Vec<(f32, Key)> = Vec::new();
        let mut draw: Vec<(f32, Key)> = Vec::new();
        let s = SPAN[3] as f32 * CELL;
        let (cx, cz) = (((eye.x + ORIGIN) / s).floor() as i32, ((eye.z + ORIGIN) / s).floor() as i32);
        let reach = (6.0 * self.draw_scale).ceil() as i32;
        for z in cz - reach..=cz + reach {
            for x in cx - reach..=cx + reach {
                let k = (3, x, z);
                if self.distance(k, eye) < 11000.0 * self.draw_scale {
                    self.visit(k, eye, &mut wanted, &mut draw);
                }
            }
        }
        draw.sort_by(|a, b| a.0.total_cmp(&b.0));
        #[cfg(feature = "probe")]
        for n in 0..25 {
            let (i, j) = World::cell_of(eye.xz());
            let (i, j) = (i + n % 5 - 2, j + n / 5 - 2);
            let hits = draw.iter().filter(|(_, k)| k.1 == i.div_euclid(SPAN.at(k.0 as usize)) && k.2 == j.div_euclid(SPAN.at(k.0 as usize))).count();
            if hits != 1 && self.tick > 200 {
                println!("  tile {} of 25 drawn {hits} times at tick {}", n, self.tick);
            }
        }
        for (dist, k) in &draw {
            let Some(l) = self.loaded.get(k) else { continue };
            let o = origin(*k);
            let near = k.0 < 2 && *dist < 160.0;
            scene.statics.extend(l.fixed.iter().map(|m| (m.clone(), o)));
            if near {
                scene.casters.extend(l.caster.iter().map(|m| (m.clone(), o)));
            }
            scene.terrain.extend(l.terrain.iter().map(|m| (m.clone(), o)));
            scene.water.extend(l.water.iter().map(|m| (m.clone(), o)));
            let Some(buffer) = &l.instances else { continue };
            for (kind, first, count) in &l.sets {
                if k.0 > 0 && matches!(*kind, props::TUFT | props::BENCH | props::BIN | props::TABLE | props::FENCE) {
                    continue;
                }
                if let Some(p) = self.props.get(*kind) {
                    let mesh = if k.0 == 0 { p.0.clone() } else { p.1.clone() };
                    let span = SPAN.at(k.0 as usize) as f32 * CELL;
                    scene.trees.push((Trees { mesh, low: p.1.clone(), buffer: buffer.clone(), first: *first, count: *count, span }, o, near && *kind != props::TUFT));
                }
            }
        }
        for (_, k) in &draw {
            if let Some(l) = self.loaded.get_mut(k) {
                l.seen = self.tick;
            }
        }
        let tick = self.tick;
        self.loaded.retain(|k, l| tick.wrapping_sub(l.seen) < if k.0 == 3 { 4000 } else { 240 });
        let missing = wanted.len();
        if let Ok(mut q) = self.queue.0.lock() {
            for (_, k) in q.drain(..) {
                self.pending.remove(&k);
            }
            for (d, k) in wanted {
                if self.pending.insert(k) {
                    q.push((d * [1.0, 0.8, 0.5, 0.2].at(k.0 as usize), k));
                }
            }
        }
        self.queue.1.notify_all();
        missing
    }

    fn distance(&self, k: Key, eye: V3) -> f32 {
        let o = origin(k);
        let s = SPAN.at(k.0 as usize) as f32 * CELL;
        let dx = (o.x - eye.x).max(eye.x - o.x - s).max(0.0);
        let dz = (o.z - eye.z).max(eye.z - o.z - s).max(0.0);
        let dy = (eye.y - 250.0).max(0.0);
        v3(dx, dy, dz).len()
    }

    fn visit(&mut self, k: Key, eye: V3, wanted: &mut Vec<(f32, Key)>, draw: &mut Vec<(f32, Key)>) {
        // A split tile is not drawn itself, but its parent still needs it to count as complete.
        if let Some(l) = self.loaded.get_mut(&k) {
            l.seen = self.tick;
        }
        let d = self.distance(k, eye);
        if k.0 > 0 && d < SPLIT.at(k.0 as usize) * if k.0 == 1 { 1.0 } else { self.draw_scale } {
            let below = k.0 - 1;
            let n = SPAN.at(k.0 as usize) / SPAN.at(below as usize);
            let kids: Vec<Key> = (0..n * n).map(|i| (below, k.1 * n + i % n, k.2 * n + i / n)).collect();
            let mut ready = true;
            for c in &kids {
                if !self.loaded.contains_key(c) {
                    ready = false;
                    wanted.push((self.distance(*c, eye), *c));
                }
            }
            if ready || !self.loaded.contains_key(&k) {
                for c in kids {
                    self.visit(c, eye, wanted, draw);
                }
                if ready {
                    return;
                }
            }
            for c in (0..n * n).map(|i| (below, k.1 * n + i % n, k.2 * n + i / n)) {
                if let Some(l) = self.loaded.get_mut(&c) {
                    l.seen = self.tick;
                }
            }
            if !self.loaded.contains_key(&k) {
                wanted.push((d, k));
                return;
            }
        } else if !self.loaded.contains_key(&k) {
            wanted.push((d, k));
            return;
        }
        draw.push((d, k));
    }

    /// Best detailed tile covering a point.
    pub fn tile(&self, p: V2) -> Option<&Loaded> {
        let (i, j) = World::cell_of(p);
        let k = |l: u8| (l, i.div_euclid(SPAN.at(l as usize)), j.div_euclid(SPAN.at(l as usize)));
        self.loaded.get(&k(0)).or_else(|| self.loaded.get(&k(1)))
    }
    pub fn around(&self, p: V2, rings: i32) -> impl Iterator<Item = &Loaded> {
        let s = SPAN[0] as f32 * CELL;
        (-rings..=rings).flat_map(move |b| (-rings..=rings).filter_map(move |a| self.tile(p + v2(a as f32, b as f32) * s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_still_keeps_every_tile() {
        let w = Arc::new(World::generate());
        let eye = w.node(crate::world::ni(24, 336)).at(8.0);
        let mut s = Streamer::new(w);
        let started = std::time::Instant::now();
        while s.update(eye, &mut Scene::default(), 64) > 0 && started.elapsed().as_secs() < 60 {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        for tick in 0..900 {
            assert_eq!(s.update(eye, &mut Scene::default(), 64), 0, "tiles went missing {tick} frames after loading");
        }
    }
}
