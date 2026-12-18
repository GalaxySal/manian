//! GPU side of world streaming: uploads `ChunkMesh`es from the `Streamer` within a per-frame time
//! budget, evicts them, and draws the resident set with prop instances and street lights.

use crate::ffi::Gfx;
use crate::math::{Mat4, Vec3, vec2, vec3};
use crate::render::{Blend, DrawOpts, Indices, InstanceHandle, Light, MeshHandle, MeshPart, Renderer};
use crate::world::meshing::{ChunkMesh, LOD_FAR, MeshKey};
use crate::world::mesh::Layer;
use crate::world::props::{PropKind, prop_mesh};
use crate::world::stream::{StreamConfig, StreamEvent, Streamer};
use crate::world::{CHUNK, CHUNKS, TILE, TILES, World};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Instant;

struct Resident {
    mesh: Option<MeshHandle>,
    props: Vec<(PropKind, MeshHandle, InstanceHandle)>,
    lamps: Vec<Vec3>,
}

pub struct ChunkCache {
    streamer: Streamer,
    resident: HashMap<MeshKey, Resident>,
    queue: VecDeque<Box<ChunkMesh>>,
    protos: HashMap<(PropKind, u8), Option<MeshHandle>>,
    events: Vec<StreamEvent>,
    keys: Vec<MeshKey>,
    lamps: Vec<(f32, Vec3)>,
    pub uploaded_bytes: usize,
}

fn blend_of(l: Layer) -> Blend {
    match l {
        Layer::Terrain | Layer::Opaque => Blend::Opaque,
        Layer::Glass => Blend::Alpha,
        Layer::Water => Blend::Water,
    }
}

fn lamp_head(rows: &[[f32; 4]; 3]) -> Vec3 {
    let p = vec3(0.0, 6.9, 1.4);
    let [a, b, c] = rows;
    let t = |r: &[f32; 4]| r[0] * p.x + r[1] * p.y + r[2] * p.z + r[3];
    vec3(t(a), t(b), t(c))
}

impl ChunkCache {
    pub fn new(world: Arc<World>, view_distance: f32) -> ChunkCache {
        let base = StreamConfig::default();
        let k = view_distance.clamp(0.25, 2.0);
        let cfg = StreamConfig { near: base.near * k.sqrt(), tiles: base.tiles * k, far: base.far * k, ..base };
        ChunkCache {
            streamer: Streamer::new(world, cfg),
            resident: HashMap::new(),
            queue: VecDeque::new(),
            protos: HashMap::new(),
            events: Vec::new(),
            keys: Vec::new(),
            lamps: Vec::new(),
            uploaded_bytes: 0,
        }
    }

    pub fn pending(&self) -> usize {
        self.streamer.pending() + self.queue.len()
    }

    pub fn resident_count(&self) -> usize {
        self.resident.len()
    }

    /// Share (0..1) of full-detail tiles near `focus` that are on the GPU.
    pub fn near_progress(&self, focus: Vec3, radius: f32) -> f32 {
        let (mut have, mut want) = (0usize, 0usize);
        let c = |v: f32| (v / CHUNK).floor().clamp(0.0, (CHUNKS - 1) as f32) as usize;
        let (x0, x1, z0, z1) = (c(focus.x - radius), c(focus.x + radius), c(focus.z - radius), c(focus.z + radius));
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                for tz in 0..TILES {
                    for tx in 0..TILES {
                        let min = vec2(cx as f32 * CHUNK + tx as f32 * TILE, cz as f32 * CHUNK + tz as f32 * TILE);
                        let dx = (min.x - focus.x).max(focus.x - (min.x + TILE)).max(0.0);
                        let dz = (min.y - focus.z).max(focus.z - (min.y + TILE)).max(0.0);
                        if dx.hypot(dz) > radius {
                            continue;
                        }
                        want += 1;
                        if self.resident.contains_key(&MeshKey::tile(cx, cz, tx, tz, 0)) || self.resident.contains_key(&MeshKey::tile(cx, cz, tx, tz, 1)) {
                            have += 1;
                        }
                    }
                }
            }
        }
        if want == 0 { 1.0 } else { have as f32 / want as f32 }
    }

    /// Moves the focus, applies evictions and uploads ready meshes for up to `budget_ms`.
    pub fn update(&mut self, focus: Vec3, r: &mut Renderer, gfx: &Gfx, budget_ms: f32) {
        self.streamer.update(focus);
        self.events.clear();
        self.streamer.poll(&mut self.events);
        for e in self.events.drain(..) {
            match e {
                StreamEvent::Ready(m) => self.queue.push_back(m),
                StreamEvent::Evict(k) => {
                    self.queue.retain(|m| m.key != k);
                    if let Some(res) = self.resident.remove(&k) {
                        if let Some(h) = res.mesh {
                            r.destroy_mesh(gfx, h);
                        }
                        for (_, _, i) in res.props {
                            r.destroy_instances(gfx, i);
                        }
                    }
                }
            }
        }
        let f = focus.xz();
        self.queue.make_contiguous().sort_by(|a, b| {
            let d = |m: &ChunkMesh| m.key.lod.min(1) as f32 * 1e5 + m.bounds.center().xz().distance(f);
            d(a).total_cmp(&d(b))
        });
        let start = Instant::now();
        while let Some(m) = self.queue.pop_front() {
            self.upload(&m, r, gfx);
            if start.elapsed().as_secs_f32() * 1000.0 > budget_ms {
                break;
            }
        }
    }

    fn proto(&mut self, kind: PropKind, lod: u8, r: &mut Renderer, gfx: &Gfx) -> Option<MeshHandle> {
        *self.protos.entry((kind, lod)).or_insert_with(|| {
            let parts = prop_mesh(kind, lod);
            let rp: Vec<MeshPart> = parts.iter().filter(|p| !p.indices.is_empty()).map(|p| MeshPart { vertices: &p.vertices, indices: Indices::U32(&p.indices), blend: blend_of(p.layer), bounds: p.bounds }).collect();
            r.upload_mesh(gfx, &rp)
        })
    }

    fn upload(&mut self, m: &ChunkMesh, r: &mut Renderer, gfx: &Gfx) {
        if let Some(old) = self.resident.remove(&m.key) {
            if let Some(h) = old.mesh {
                r.destroy_mesh(gfx, h);
            }
            for (_, _, i) in old.props {
                r.destroy_instances(gfx, i);
            }
        }
        let parts: Vec<MeshPart> = m.parts.iter().filter(|p| !p.indices.is_empty()).map(|p| MeshPart { vertices: &p.vertices, indices: Indices::U32(&p.indices), blend: blend_of(p.layer), bounds: p.bounds }).collect();
        let mesh = if parts.is_empty() { None } else { r.upload_mesh(gfx, &parts) };
        let lod = m.key.lod.min(1);
        let mut props = Vec::new();
        let mut lamps = Vec::new();
        for b in &m.props {
            if b.instances.is_empty() {
                continue;
            }
            let Some(proto) = self.proto(b.prop, lod, r, gfx) else { continue };
            if let Some(i) = r.upload_instances(gfx, proto, &b.instances) {
                props.push((b.prop, proto, i));
            }
            if b.prop == PropKind::StreetLamp && m.key.lod == 0 {
                lamps.extend(b.instances.iter().map(|i| lamp_head(&i.rows)));
            }
        }
        self.uploaded_bytes += m.bytes();
        self.resident.insert(m.key, Resident { mesh, props, lamps });
    }

    pub fn draw(&mut self, r: &mut Renderer, cam: Vec3, street_lights: f32, wind: f32) {
        self.streamer.drawable(&mut self.keys);
        let opaque = DrawOpts::default();
        self.lamps.clear();
        for k in &self.keys {
            let key = if self.resident.contains_key(k) {
                *k
            } else if k.lod < LOD_FAR && self.resident.contains_key(&MeshKey { lod: 1 - k.lod, ..*k }) {
                MeshKey { lod: 1 - k.lod, ..*k }
            } else {
                continue;
            };
            let Some(res) = self.resident.get(&key) else { continue };
            if let Some(h) = res.mesh {
                r.draw_mesh(h, &Mat4::IDENTITY, &opaque);
            }
            for (kind, proto, inst) in &res.props {
                let tree = matches!(kind, PropKind::Tree(_));
                let opts = DrawOpts { max_distance: if tree { 1500.0 } else { 380.0 }, wind: if tree { 0.4 + wind } else { 0.0 }, ..opaque };
                r.draw_instances(*proto, *inst, &opts);
            }
            if street_lights > 0.01 {
                for p in &res.lamps {
                    let d = p.distance(cam);
                    if d < 160.0 {
                        self.lamps.push((d, *p));
                    }
                }
            }
        }
        if street_lights > 0.01 {
            self.lamps.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, p) in self.lamps.iter().take(40) {
                r.add_light(Light::street_lamp(*p, street_lights));
            }
        }
    }

    pub fn release(&mut self, r: &mut Renderer, gfx: &Gfx) {
        for (_, res) in self.resident.drain() {
            if let Some(h) = res.mesh {
                r.destroy_mesh(gfx, h);
            }
            for (_, _, i) in res.props {
                r.destroy_instances(gfx, i);
            }
        }
        for (_, h) in self.protos.drain() {
            if let Some(h) = h {
                r.destroy_mesh(gfx, h);
            }
        }
        self.queue.clear();
    }
}
