//! Physics against the static world: a per-chunk collider cache (prisms and cylinders from
//! `World::collision_chunk`) with a uniform grid broadphase, terrain/road ground, ray and sphere
//! casts, a kinematic character controller and raycast-suspension vehicles.
//!
//! Everything is in world space, Y up. `PhysicsWorld::update(focus)` keeps the 3x3 chunks around
//! the focus loaded (built on a background thread); queries only see loaded chunks.

pub mod character;
pub mod geom;
pub mod tyre;
pub mod vehicle;

pub use character::{CharacterController, MoveInput, MoveMode, StepEvents};
pub use geom::{Collider, Shape};
pub use vehicle::{Contact, Drivetrain, VehicleBody, VehicleControls, WheelState};

use crate::math::{Vec2, Vec3, vec2, vec3};
use crate::world::collision::ChunkCollision;
use crate::world::{CHUNK, CHUNKS, World};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

pub const GRAVITY: f32 = 9.81;
const CELL: f32 = 8.0;

/// The static environment physics runs against. `World` implements it; tests use simple planes.
pub trait Environment: Send + Sync {
    fn ground_at(&self, x: f32, z: f32) -> f32;
    fn normal_at(&self, x: f32, z: f32) -> Vec3;
    fn water_level(&self, x: f32, z: f32) -> Option<f32>;
    fn colliders(&self, cx: usize, cz: usize) -> ChunkCollision;
}

impl Environment for World {
    fn ground_at(&self, x: f32, z: f32) -> f32 {
        World::ground_at(self, x, z)
    }
    fn normal_at(&self, x: f32, z: f32) -> Vec3 {
        World::normal_at(self, x, z)
    }
    fn water_level(&self, x: f32, z: f32) -> Option<f32> {
        World::water_level(self, x, z)
    }
    fn colliders(&self, cx: usize, cz: usize) -> ChunkCollision {
        self.collision_chunk(cx, cz)
    }
}

pub fn colliders_from(c: &ChunkCollision) -> Vec<Collider> {
    let mut out = Vec::with_capacity(c.prisms.len() + c.cylinders.len());
    out.extend(c.prisms.iter().map(|p| Collider { shape: Shape::Quad(p.pts), y0: p.y0, y1: p.y1, building: p.building, vehicle: None }));
    out.extend(c.cylinders.iter().map(|k| Collider { shape: Shape::Circle { center: k.center, radius: k.radius }, y0: k.y0, y1: k.y1, building: None, vehicle: None }));
    out
}

struct Grid {
    colliders: Vec<Collider>,
    org: Vec2,
    nx: usize,
    nz: usize,
    off: Vec<u32>,
    idx: Vec<u32>,
}

impl Grid {
    fn build(colliders: Vec<Collider>) -> Grid {
        let mut lo = vec2(f32::MAX, f32::MAX);
        let mut hi = vec2(f32::MIN, f32::MIN);
        for c in &colliders {
            let (a, b) = c.bounds2();
            lo = vec2(lo.x.min(a.x), lo.y.min(a.y));
            hi = vec2(hi.x.max(b.x), hi.y.max(b.y));
        }
        if colliders.is_empty() {
            lo = Vec2::ZERO;
            hi = Vec2::ZERO;
        }
        let nx = (((hi.x - lo.x) / CELL).ceil() as usize).clamp(1, 512);
        let nz = (((hi.y - lo.y) / CELL).ceil() as usize).clamp(1, 512);
        let mut g = Grid { colliders, org: lo, nx, nz, off: Vec::new(), idx: Vec::new() };
        let mut counts = vec![0u32; nx * nz + 1];
        for pass in 0..2 {
            let mut cursor = if pass == 1 { g.off.clone() } else { Vec::new() };
            for (i, c) in g.colliders.iter().enumerate() {
                let (a, b) = c.bounds2();
                let (x0, z0, x1, z1) = g.cells(a, b);
                for z in z0..=z1 {
                    for x in x0..=x1 {
                        let cell = z * nx + x;
                        if pass == 0 {
                            if let Some(k) = counts.get_mut(cell) {
                                *k += 1;
                            }
                        } else if let Some(at) = cursor.get_mut(cell) {
                            if let Some(slot) = g.idx.get_mut(*at as usize) {
                                *slot = i as u32;
                            }
                            *at += 1;
                        }
                    }
                }
            }
            if pass == 0 {
                let mut acc = 0u32;
                g.off = counts
                    .iter()
                    .map(|c| {
                        let o = acc;
                        acc += c;
                        o
                    })
                    .collect();
                g.idx = vec![0; acc as usize];
            }
        }
        g
    }

    fn cells(&self, a: Vec2, b: Vec2) -> (usize, usize, usize, usize) {
        let cx = |v: f32| (((v - self.org.x) / CELL).floor().max(0.0) as usize).min(self.nx - 1);
        let cz = |v: f32| (((v - self.org.y) / CELL).floor().max(0.0) as usize).min(self.nz - 1);
        (cx(a.x), cz(a.y), cx(b.x), cz(b.y))
    }

    fn overlaps(&self, a: Vec2, b: Vec2) -> bool {
        !self.colliders.is_empty() && b.x >= self.org.x && b.y >= self.org.y && a.x <= self.org.x + self.nx as f32 * CELL && a.y <= self.org.y + self.nz as f32 * CELL
    }

    fn query(&self, a: Vec2, b: Vec2, out: &mut Vec<u32>) {
        if !self.overlaps(a, b) {
            return;
        }
        let (x0, z0, x1, z1) = self.cells(a, b);
        for z in z0..=z1 {
            for x in x0..=x1 {
                let cell = z * self.nx + x;
                if let (Some(&s), Some(&e)) = (self.off.get(cell), self.off.get(cell + 1)) {
                    out.extend_from_slice(self.idx.get(s as usize..e as usize).unwrap_or(&[]));
                }
            }
        }
    }
}

/// A raycast or sweep result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub what: HitKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Terrain,
    Static { building: Option<u32> },
    Vehicle(u32),
}

/// Ground under a point: the higher of terrain/road and any collider top at or below the limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub height: f32,
    pub normal: Vec3,
    pub on_collider: bool,
}

pub struct PhysicsWorld {
    env: Arc<dyn Environment>,
    chunks: HashMap<(usize, usize), Grid>,
    loading: HashSet<(usize, usize)>,
    /// Moving bodies (vehicles) as colliders, refreshed by the game every step.
    pub dynamic: Vec<Collider>,
    tx: Sender<((usize, usize), Vec<Collider>)>,
    rx: Receiver<((usize, usize), Vec<Collider>)>,
}

fn chunk_of(p: Vec3) -> (usize, usize) {
    let c = |v: f32| ((v / CHUNK).floor().max(0.0) as usize).min(CHUNKS - 1);
    (c(p.x), c(p.z))
}

fn ring(c: (usize, usize), r: usize) -> impl Iterator<Item = (usize, usize)> {
    let (x0, x1) = (c.0.saturating_sub(r), (c.0 + r).min(CHUNKS - 1));
    let (z0, z1) = (c.1.saturating_sub(r), (c.1 + r).min(CHUNKS - 1));
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| (x, z)))
}

impl PhysicsWorld {
    pub fn new(env: Arc<dyn Environment>) -> PhysicsWorld {
        let (tx, rx) = channel();
        PhysicsWorld { env, chunks: HashMap::new(), loading: HashSet::new(), dynamic: Vec::new(), tx, rx }
    }

    pub fn env(&self) -> &dyn Environment {
        self.env.as_ref()
    }

    /// Replaces the colliders of one chunk (tests and runtime-placed geometry).
    pub fn set_chunk(&mut self, key: (usize, usize), colliders: Vec<Collider>) {
        self.loading.remove(&key);
        self.chunks.insert(key, Grid::build(colliders));
    }

    /// Loads the chunks around `focus` synchronously (used while a loading screen is up).
    pub fn load_now(&mut self, focus: Vec3) {
        for k in ring(chunk_of(focus), 1) {
            if !self.chunks.contains_key(&k) {
                let c = colliders_from(&self.env.colliders(k.0, k.1));
                self.set_chunk(k, c);
            }
        }
    }

    /// Requests the chunks around `focus` in the background and drops far ones. Never blocks.
    pub fn update(&mut self, focus: Vec3) {
        while let Ok((k, c)) = self.rx.try_recv() {
            if self.loading.contains(&k) {
                self.set_chunk(k, c);
            }
        }
        let center = chunk_of(focus);
        for k in ring(center, 1) {
            if self.chunks.contains_key(&k) || self.loading.contains(&k) {
                continue;
            }
            self.loading.insert(k);
            let env = self.env.clone();
            let tx = self.tx.clone();
            let spawned = std::thread::Builder::new().name("colliders".into()).spawn(move || {
                let _ = tx.send((k, colliders_from(&env.colliders(k.0, k.1))));
            });
            if spawned.is_err() {
                self.loading.remove(&k);
            }
        }
        let keep: HashSet<(usize, usize)> = ring(center, 2).collect();
        self.chunks.retain(|k, _| keep.contains(k));
    }

    pub fn loaded_chunks(&self) -> usize {
        self.chunks.len()
    }

    /// Static and dynamic colliders whose footprint bounds touch the rectangle and whose height
    /// range touches [y0, y1].
    pub fn query(&self, a: Vec2, b: Vec2, y0: f32, y1: f32, out: &mut Vec<Collider>) {
        self.query_static(a, b, y0, y1, out);
        for c in &self.dynamic {
            let (lo, hi) = c.bounds2();
            if c.y1 >= y0 && c.y0 <= y1 && hi.x >= a.x && hi.y >= a.y && lo.x <= b.x && lo.y <= b.y {
                out.push(*c);
            }
        }
    }

    pub fn query_static(&self, a: Vec2, b: Vec2, y0: f32, y1: f32, out: &mut Vec<Collider>) {
        out.clear();
        let mut ids = Vec::new();
        for g in self.chunks.values() {
            ids.clear();
            g.query(a, b, &mut ids);
            ids.sort_unstable();
            ids.dedup();
            for &i in &ids {
                let Some(c) = g.colliders.get(i as usize) else { continue };
                if c.y1 < y0 || c.y0 > y1 {
                    continue;
                }
                let (lo, hi) = c.bounds2();
                if hi.x < a.x || hi.y < a.y || lo.x > b.x || lo.y > b.y {
                    continue;
                }
                out.push(*c);
            }
        }
    }

    pub fn ground(&self, x: f32, z: f32, max_y: f32, radius: f32) -> Ground {
        let t = self.env.ground_at(x, z);
        let mut g = Ground { height: t, normal: self.env.normal_at(x, z), on_collider: false };
        let mut cs = Vec::new();
        let p = vec2(x, z);
        let r = vec2(radius, radius);
        self.query(p - r, p + r, f32::MIN, max_y, &mut cs);
        for c in &cs {
            if c.y1 > max_y || c.y1 <= g.height {
                continue;
            }
            if c.dist2(p).0 < radius * 0.5 {
                g = Ground { height: c.y1, normal: Vec3::Y, on_collider: true };
            }
        }
        g
    }

    pub fn water_level(&self, x: f32, z: f32) -> Option<f32> {
        self.env.water_level(x, z)
    }

    fn terrain_ray(&self, o: Vec3, d: Vec3, max_t: f32, r: f32) -> Option<Hit> {
        let above = |t: f32| {
            let p = o + d * t;
            p.y - r - self.env.ground_at(p.x, p.z)
        };
        let mut prev_t = 0.0;
        let mut prev = above(0.0);
        if prev <= 0.0 {
            return Some(Hit { t: 0.0, point: o, normal: Vec3::Y, what: HitKind::Terrain });
        }
        let mut t = 0.0;
        while t < max_t {
            let step = (prev * 0.6).clamp(0.4, 6.0);
            t = (t + step).min(max_t);
            let v = above(t);
            if v <= 0.0 {
                let (mut lo, mut hi) = (prev_t, t);
                for _ in 0..12 {
                    let m = (lo + hi) * 0.5;
                    if above(m) > 0.0 {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                let p = o + d * lo;
                return Some(Hit { t: lo, point: p, normal: self.env.normal_at(p.x, p.z), what: HitKind::Terrain });
            }
            prev_t = t;
            prev = v;
        }
        None
    }

    /// Sweeps a sphere of radius `r` from `o` along unit `d` (r = 0 is a raycast).
    pub fn sphere_cast(&self, o: Vec3, d: Vec3, max_t: f32, r: f32) -> Option<Hit> {
        self.sphere_cast_ex(o, d, max_t, r, None)
    }

    /// `sphere_cast` that ignores one vehicle (the one the caster sits in).
    pub fn sphere_cast_ex(&self, o: Vec3, d: Vec3, max_t: f32, r: f32, ignore_vehicle: Option<u32>) -> Option<Hit> {
        let d = d.normalize_or(Vec3::Y);
        let mut best = self.terrain_ray(o, d, max_t, r);
        let e = o + d * max_t;
        let lo = vec2(o.x.min(e.x) - r, o.z.min(e.z) - r);
        let hi = vec2(o.x.max(e.x) + r, o.z.max(e.z) + r);
        let mut cs = Vec::new();
        self.query(lo, hi, o.y.min(e.y) - r, o.y.max(e.y) + r, &mut cs);
        for c in cs.iter().filter(|c| c.vehicle.is_none() || c.vehicle != ignore_vehicle) {
            let lim = best.map_or(max_t, |b| b.t);
            if let Some((t, n)) = c.ray(o, d, lim, r)
                && best.is_none_or(|b| t < b.t)
            {
                let what = c.vehicle.map_or(HitKind::Static { building: c.building }, HitKind::Vehicle);
                best = Some(Hit { t, point: o + d * t - n * r, normal: n, what });
            }
        }
        best
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max_t: f32) -> Option<Hit> {
        self.sphere_cast(o, d, max_t, 0.0)
    }

    /// Vertical capsule sweep (feet point `o`, radius `r`, `height` total) along `d`.
    pub fn capsule_cast(&self, o: Vec3, height: f32, r: f32, d: Vec3, max_t: f32) -> Option<Hit> {
        let n = ((height - 2.0 * r) / r).ceil().max(0.0) as usize + 1;
        let mut best: Option<Hit> = None;
        for i in 0..n {
            let y = r + (height - 2.0 * r).max(0.0) * i as f32 / (n.max(2) - 1) as f32;
            if let Some(h) = self.sphere_cast(o + vec3(0.0, y, 0.0), d, best.map_or(max_t, |b| b.t), r)
                && best.is_none_or(|b| h.t < b.t)
            {
                best = Some(h);
            }
        }
        best
    }

    /// True when the sphere overlaps any loaded static collider.
    pub fn overlaps_sphere(&self, c: Vec3, r: f32) -> bool {
        let mut cs = Vec::new();
        self.query(c.xz() - vec2(r, r), c.xz() + vec2(r, r), c.y - r, c.y + r, &mut cs);
        cs.iter().any(|k| k.sdf(c).0 < r)
    }
}

#[cfg(test)]
pub(crate) mod testenv {
    use super::*;

    /// A plane rising along +X with the given slope (rise over run), dry, no colliders.
    pub struct Slope(pub f32);

    impl Environment for Slope {
        fn ground_at(&self, x: f32, _z: f32) -> f32 {
            x * self.0
        }
        fn normal_at(&self, _x: f32, _z: f32) -> Vec3 {
            vec3(-self.0, 1.0, 0.0).normalize_or(Vec3::Y)
        }
        fn water_level(&self, _x: f32, _z: f32) -> Option<f32> {
            None
        }
        fn colliders(&self, _cx: usize, _cz: usize) -> ChunkCollision {
            ChunkCollision::default()
        }
    }

    pub fn flat_with(colliders: Vec<Collider>) -> PhysicsWorld {
        let mut p = PhysicsWorld::new(Arc::new(Slope(0.0)));
        p.set_chunk((0, 0), colliders);
        p
    }

    #[test]
    fn casts_hit_walls_and_ground() {
        let wall = Collider { shape: Shape::Quad([vec2(10.0, -5.0), vec2(11.0, -5.0), vec2(11.0, 5.0), vec2(10.0, 5.0)]), y0: -1.0, y1: 4.0, building: Some(3), vehicle: None };
        let p = flat_with(vec![wall]);
        let h = p.sphere_cast(vec3(0.0, 1.0, 0.0), Vec3::X, 50.0, 0.25);
        assert!(h.is_some_and(|h| (h.t - 9.75).abs() < 1e-3 && h.what == HitKind::Static { building: Some(3) }));
        let g = p.raycast(vec3(0.0, 5.0, 0.0), vec3(0.0, -1.0, 0.0), 20.0);
        assert!(g.is_some_and(|h| (h.t - 5.0).abs() < 0.01 && h.what == HitKind::Terrain));
        assert!(p.raycast(vec3(0.0, 5.0, 0.0), Vec3::Y, 20.0).is_none());
        assert!((p.ground(10.5, 0.0, 10.0, 0.3).height - 4.0).abs() < 1e-4);
        assert!(p.ground(10.5, 0.0, 3.0, 0.3).height.abs() < 1e-4);
    }
}
