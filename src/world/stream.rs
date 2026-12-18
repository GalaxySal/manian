use super::meshing::{ChunkMesh, LOD_FAR, MeshKey, build_mesh};
use super::{CHUNK, CHUNKS, TILE, TILES, World};
use crate::math::{Vec2, Vec3, vec2};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

#[derive(Clone, Copy, Debug)]
pub struct StreamConfig {
    pub workers: usize,
    /// Tiles closer than this get full detail (LOD 0).
    pub near: f32,
    /// Chunks closer than this are drawn as tiles (LOD 0/1), farther ones as one LOD 2 mesh.
    pub tiles: f32,
    /// Chunks beyond this are not loaded at all.
    pub far: f32,
    pub hysteresis: f32,
    pub max_bytes: usize,
}

impl Default for StreamConfig {
    fn default() -> Self {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        StreamConfig { workers: cores.saturating_sub(2).max(1), near: 420.0, tiles: 1600.0, far: 12_000.0, hysteresis: 80.0, max_bytes: 640 << 20 }
    }
}

pub enum StreamEvent {
    Ready(Box<ChunkMesh>),
    Evict(MeshKey),
}

#[derive(PartialEq)]
struct Job {
    pri: f32,
    key: MeshKey,
}

impl Eq for Job {}

impl PartialOrd for Job {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Job {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.pri.total_cmp(&self.pri).then_with(|| self.key.cmp(&o.key))
    }
}

struct Queue {
    heap: BinaryHeap<Job>,
    stop: bool,
}

struct Shared {
    q: Mutex<Queue>,
    cv: Condvar,
}

/// Background chunk mesher. All methods are non-blocking for the caller's thread.
pub struct Streamer {
    cfg: StreamConfig,
    shared: Arc<Shared>,
    rx: Receiver<ChunkMesh>,
    workers: Vec<JoinHandle<()>>,
    resident: HashMap<MeshKey, usize>,
    requested: HashSet<MeshKey>,
    wanted: HashMap<MeshKey, f32>,
    focus: Vec3,
    last_plan: Option<Vec3>,
    bytes: usize,
}

fn rect_dist(p: Vec2, min: Vec2, size: f32) -> f32 {
    let dx = (min.x - p.x).max(p.x - (min.x + size)).max(0.0);
    let dz = (min.y - p.y).max(p.y - (min.y + size)).max(0.0);
    dx.hypot(dz)
}

fn worker(world: Arc<World>, shared: Arc<Shared>, tx: Sender<ChunkMesh>) {
    loop {
        let job = {
            let Ok(mut q) = shared.q.lock() else { return };
            loop {
                if q.stop {
                    return;
                }
                if let Some(j) = q.heap.pop() {
                    break j;
                }
                q = match shared.cv.wait(q) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
        };
        let mesh = build_mesh(&world, job.key);
        if tx.send(mesh).is_err() {
            return;
        }
    }
}

impl Streamer {
    pub fn new(world: Arc<World>, cfg: StreamConfig) -> Streamer {
        let shared = Arc::new(Shared { q: Mutex::new(Queue { heap: BinaryHeap::new(), stop: false }), cv: Condvar::new() });
        let (tx, rx) = channel();
        let workers = (0..cfg.workers.max(1))
            .filter_map(|i| {
                let (w, s, t) = (world.clone(), shared.clone(), tx.clone());
                std::thread::Builder::new().name(format!("mesh-{i}")).spawn(move || worker(w, s, t)).ok()
            })
            .collect();
        Streamer {
            cfg,
            shared,
            rx,
            workers,
            resident: HashMap::new(),
            requested: HashSet::new(),
            wanted: HashMap::new(),
            focus: Vec3::ZERO,
            last_plan: None,
            bytes: 0,
        }
    }

    fn tile_lod(&self, cx: usize, cz: usize, tx: usize, tz: usize, d: f32) -> u8 {
        let near0 = self.resident.contains_key(&MeshKey::tile(cx, cz, tx, tz, 0)) || self.wanted.contains_key(&MeshKey::tile(cx, cz, tx, tz, 0));
        let r = self.cfg.near + if near0 { self.cfg.hysteresis } else { 0.0 };
        u8::from(d >= r)
    }

    /// Moves the streaming focus (usually the camera). Cheap when the focus barely moved.
    pub fn update(&mut self, focus: Vec3) {
        self.focus = focus;
        if self.last_plan.is_some_and(|p| p.distance(focus) < 24.0) {
            return;
        }
        self.last_plan = Some(focus);
        let f = focus.xz();
        let mut wanted = HashMap::new();
        for cz in 0..CHUNKS {
            for cx in 0..CHUNKS {
                let org = vec2(cx as f32 * CHUNK, cz as f32 * CHUNK);
                let d = rect_dist(f, org, CHUNK);
                if d > self.cfg.far {
                    continue;
                }
                wanted.insert(MeshKey::chunk(cx, cz), d + 400.0);
                let tile_r = self.cfg.tiles + if self.chunk_in_tile_mode(cx, cz) { self.cfg.hysteresis } else { 0.0 };
                if d < tile_r {
                    for tz in 0..TILES {
                        for tx in 0..TILES {
                            let td = rect_dist(f, org + vec2(tx as f32 * TILE, tz as f32 * TILE), TILE);
                            let lod = self.tile_lod(cx, cz, tx, tz, td);
                            wanted.insert(MeshKey::tile(cx, cz, tx, tz, lod), if lod == 0 { td * 0.5 } else { td });
                        }
                    }
                }
            }
        }
        self.wanted = wanted;
        if let Ok(mut q) = self.shared.q.lock() {
            for j in q.heap.drain() {
                self.requested.remove(&j.key);
            }
            for (k, pri) in &self.wanted {
                if !self.resident.contains_key(k) && !self.requested.contains(k) {
                    q.heap.push(Job { pri: *pri, key: *k });
                    self.requested.insert(*k);
                }
            }
        }
        self.shared.cv.notify_all();
    }

    fn chunk_in_tile_mode(&self, cx: usize, cz: usize) -> bool {
        (0..TILES * TILES).any(|t| self.resident.contains_key(&MeshKey { cx: cx as u8, cz: cz as u8, tile: t as u8, lod: 0 }) || self.resident.contains_key(&MeshKey { cx: cx as u8, cz: cz as u8, tile: t as u8, lod: 1 }))
    }

    /// Collects finished meshes and evictions; never blocks.
    pub fn poll(&mut self, out: &mut Vec<StreamEvent>) {
        while let Ok(m) = self.rx.try_recv() {
            self.requested.remove(&m.key);
            if !self.wanted.contains_key(&m.key) || self.resident.contains_key(&m.key) {
                continue;
            }
            let b = m.bytes();
            self.bytes += b;
            self.resident.insert(m.key, b);
            out.push(StreamEvent::Ready(Box::new(m)));
        }
        let mut drop: Vec<MeshKey> = Vec::new();
        for k in self.resident.keys() {
            if self.wanted.contains_key(k) {
                continue;
            }
            if k.lod < LOD_FAR {
                let other = MeshKey { lod: 1 - k.lod, ..*k };
                if self.wanted.contains_key(&other) && !self.resident.contains_key(&other) {
                    continue;
                }
            }
            drop.push(*k);
        }
        if self.bytes > self.cfg.max_bytes {
            let f = self.focus.xz();
            let mut extra: Vec<(f32, MeshKey)> = self.resident.keys().filter(|k| k.lod == LOD_FAR && !drop.contains(k)).map(|k| (rect_dist(f, k.origin(), k.size()), *k)).collect();
            extra.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut bytes = self.bytes;
            for (_, k) in extra {
                if bytes <= self.cfg.max_bytes {
                    break;
                }
                bytes = bytes.saturating_sub(self.resident.get(&k).copied().unwrap_or(0));
                self.wanted.remove(&k);
                drop.push(k);
            }
        }
        for k in drop {
            if let Some(b) = self.resident.remove(&k) {
                self.bytes = self.bytes.saturating_sub(b);
                out.push(StreamEvent::Evict(k));
            }
        }
    }

    /// Resident meshes to draw this frame, without overlaps: each chunk either as its 16 tiles or as one far mesh.
    pub fn drawable(&self, out: &mut Vec<MeshKey>) {
        out.clear();
        let mut chunks: HashSet<(u8, u8)> = HashSet::new();
        for k in self.resident.keys() {
            chunks.insert((k.cx, k.cz));
        }
        for (cx, cz) in chunks {
            let mut tiles = Vec::with_capacity(TILES * TILES);
            for t in 0..(TILES * TILES) as u8 {
                let k0 = MeshKey { cx, cz, tile: t, lod: 0 };
                let k1 = MeshKey { lod: 1, ..k0 };
                let pick = match (self.resident.contains_key(&k0), self.resident.contains_key(&k1)) {
                    (true, true) => Some(if self.wanted.contains_key(&k0) { k0 } else { k1 }),
                    (true, false) => Some(k0),
                    (false, true) => Some(k1),
                    _ => None,
                };
                if let Some(p) = pick {
                    tiles.push(p);
                }
            }
            let far = MeshKey { cx, cz, tile: 0, lod: LOD_FAR };
            let tile_mode = (0..(TILES * TILES) as u8).any(|t| self.wanted.contains_key(&MeshKey { cx, cz, tile: t, lod: 0 }) || self.wanted.contains_key(&MeshKey { cx, cz, tile: t, lod: 1 }));
            if tiles.len() == TILES * TILES && (tile_mode || !self.resident.contains_key(&far)) {
                out.extend(tiles);
            } else if self.resident.contains_key(&far) {
                out.push(far);
            }
        }
        out.sort();
    }

    pub fn resident_bytes(&self) -> usize {
        self.bytes
    }

    pub fn pending(&self) -> usize {
        self.wanted.keys().filter(|k| !self.resident.contains_key(k)).count()
    }

    pub fn focus(&self) -> Vec3 {
        self.focus
    }
}

impl Drop for Streamer {
    fn drop(&mut self) {
        if let Ok(mut q) = self.shared.q.lock() {
            q.stop = true;
            q.heap.clear();
        }
        self.shared.cv.notify_all();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}
