use crate::ffi::{self, Gfx};
use crate::gfx::{Instance, Pod, SkinVertex, Vertex, as_bytes};
use crate::math::{Aabb, Vec3};
use crate::mesh::vehicle::{PartKind, VehicleMesh, WheelMount};
use crate::mesh::vehicle_spec::LightSpec;
use crate::mesh::{SkinnedMesh, StaticMesh};
use std::marker::PhantomData;

/// How a group of triangles is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Blend {
    /// Solid geometry, depth written, front-to-back.
    Opaque,
    /// Cut-out foliage cards: alpha from vertex alpha, a procedural leaf mask on `uv` (0..1 across the card) and wind sway.
    AlphaTest,
    /// Water surface: waves from world position, vertex rgb = shallow tint, vertex alpha = depth (0 at the shore).
    Water,
    /// Geometry lying on other surfaces (road markings, stains): alpha blended and pulled toward the camera.
    Decal,
    /// Transparent geometry (glass), sorted back to front.
    Alpha,
}

#[derive(Clone, Copy, Debug)]
pub enum Indices<'a> {
    U16(&'a [u16]),
    U32(&'a [u32]),
}

impl Indices<'_> {
    fn len(&self) -> usize {
        match self {
            Indices::U16(i) => i.len(),
            Indices::U32(i) => i.len(),
        }
    }

    fn get(&self, i: usize) -> u32 {
        match self {
            Indices::U16(v) => v.get(i).map_or(0, |&x| u32::from(x)),
            Indices::U32(v) => v.get(i).copied().unwrap_or(0),
        }
    }
}

/// One CPU group handed to `Renderer::upload_mesh`, e.g. one material/blend kind of a world chunk.
#[derive(Clone, Copy, Debug)]
pub struct MeshPart<'a> {
    pub vertices: &'a [Vertex],
    pub indices: Indices<'a>,
    pub blend: Blend,
    pub bounds: Aabb,
}

pub struct Handle<T> {
    pub(crate) idx: u32,
    pub(crate) generation: u32,
    _t: PhantomData<fn() -> T>,
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Handle<T> {}
impl<T> PartialEq for Handle<T> {
    fn eq(&self, o: &Self) -> bool {
        self.idx == o.idx && self.generation == o.generation
    }
}
impl<T> Eq for Handle<T> {}
impl<T> std::fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Handle({}:{})", self.idx, self.generation)
    }
}

pub(crate) struct Slab<T> {
    items: Vec<(u32, Option<T>)>,
    free: Vec<u32>,
}

impl<T> Slab<T> {
    pub(crate) fn new() -> Slab<T> {
        Slab { items: Vec::new(), free: Vec::new() }
    }

    pub(crate) fn insert(&mut self, v: T) -> Handle<T> {
        if let Some(idx) = self.free.pop()
            && let Some(slot) = self.items.get_mut(idx as usize)
        {
            slot.0 = slot.0.wrapping_add(1);
            slot.1 = Some(v);
            return Handle { idx, generation: slot.0, _t: PhantomData };
        }
        let idx = u32::try_from(self.items.len()).unwrap_or(u32::MAX);
        self.items.push((1, Some(v)));
        Handle { idx, generation: 1, _t: PhantomData }
    }

    pub(crate) fn get(&self, h: Handle<T>) -> Option<&T> {
        self.items.get(h.idx as usize).filter(|s| s.0 == h.generation).and_then(|s| s.1.as_ref())
    }

    pub(crate) fn remove(&mut self, h: Handle<T>) -> Option<T> {
        let slot = self.items.get_mut(h.idx as usize).filter(|s| s.0 == h.generation)?;
        let v = slot.1.take();
        if v.is_some() {
            self.free.push(h.idx);
        }
        v
    }

    pub(crate) fn drain(&mut self) -> Vec<T> {
        self.free.clear();
        self.items.drain(..).filter_map(|s| s.1).collect()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Group {
    pub first_index: u32,
    pub index_count: u32,
    pub blend: Blend,
    pub bounds: Aabb,
}

pub struct GpuMesh {
    pub(crate) id: u32,
    pub(crate) vb: u32,
    pub(crate) ib: u32,
    pub(crate) groups: Vec<Group>,
    pub(crate) bounds: Aabb,
}

pub struct GpuSkin {
    pub(crate) id: u32,
    pub(crate) vb: u32,
    pub(crate) ib: u32,
    pub(crate) index_count: u32,
    pub(crate) bounds: Aabb,
}

pub struct GpuInstances {
    pub(crate) vb: u32,
    pub(crate) count: u32,
    pub(crate) bounds: Aabb,
}

pub(crate) struct VehiclePart {
    pub kind: PartKind,
    pub pivot: Vec3,
    pub axis: Vec3,
    pub mesh: GpuMesh,
}

pub struct GpuVehicle {
    pub(crate) parts: Vec<VehiclePart>,
    pub(crate) wheel: Option<GpuMesh>,
    pub(crate) wheels: Vec<WheelMount>,
    pub(crate) lights: Vec<LightSpec>,
    pub(crate) bounds: Aabb,
}

pub type MeshHandle = Handle<GpuMesh>;
pub type SkinHandle = Handle<GpuSkin>;
pub type InstanceHandle = Handle<GpuInstances>;
pub type VehicleHandle = Handle<GpuVehicle>;

fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

pub(crate) fn build_mesh(gfx: &Gfx, id: u32, parts: &[MeshPart]) -> Option<GpuMesh> {
    let total_v: usize = parts.iter().map(|p| p.vertices.len()).sum();
    let total_i: usize = parts.iter().map(|p| p.indices.len()).sum();
    if total_v == 0 || total_i == 0 {
        return None;
    }
    let wide = total_v > 65535;
    let mut verts: Vec<Vertex> = Vec::with_capacity(total_v);
    let mut idx32: Vec<u32> = Vec::with_capacity(if wide { total_i } else { 0 });
    let mut idx16: Vec<u16> = Vec::with_capacity(if wide { 0 } else { total_i });
    let mut groups = Vec::with_capacity(parts.len());
    let mut bounds = Aabb::EMPTY;
    for p in parts {
        let base = len32(verts.len());
        let first = len32(if wide { idx32.len() } else { idx16.len() });
        let nv = len32(p.vertices.len());
        for i in 0..p.indices.len() {
            let v = p.indices.get(i).min(nv.saturating_sub(1)) + base;
            if wide {
                idx32.push(v);
            } else {
                idx16.push(u16::try_from(v).unwrap_or(0));
            }
        }
        verts.extend_from_slice(p.vertices);
        let gb = if p.bounds.is_valid() { p.bounds } else { bounds_of(p.vertices.iter().map(|v| v.pos)) };
        bounds = bounds.union(&gb);
        groups.push(Group { first_index: first, index_count: len32(p.indices.len()), blend: p.blend, bounds: gb });
    }
    groups.sort_by_key(|g| g.blend);
    let vb = gfx.buffer_create(ffi::BUF_VERTEX, as_bytes(&verts), false);
    let ib = if wide { gfx.buffer_create(ffi::BUF_INDEX32, as_bytes(&idx32), false) } else { gfx.buffer_create(ffi::BUF_INDEX16, as_bytes(&idx16), false) };
    if vb == 0 || ib == 0 {
        gfx.buffer_destroy(vb);
        gfx.buffer_destroy(ib);
        return None;
    }
    Some(GpuMesh { id, vb, ib, groups, bounds })
}

pub(crate) fn bounds_of(points: impl Iterator<Item = [f32; 3]>) -> Aabb {
    let mut b = Aabb::EMPTY;
    for p in points {
        b.grow(Vec3 { x: p[0], y: p[1], z: p[2] });
    }
    b
}

pub(crate) fn destroy_mesh(gfx: &Gfx, m: &GpuMesh) {
    gfx.buffer_destroy(m.vb);
    gfx.buffer_destroy(m.ib);
}

pub(crate) fn static_part(m: &StaticMesh, blend: Blend) -> MeshPart<'_> {
    MeshPart { vertices: &m.vertices, indices: Indices::U16(&m.indices), blend, bounds: m.bounds }
}

pub(crate) fn build_skin(gfx: &Gfx, id: u32, m: &SkinnedMesh) -> Option<GpuSkin> {
    if m.vertices.is_empty() || m.indices.is_empty() {
        return None;
    }
    let vb = gfx.buffer_create(ffi::BUF_VERTEX, as_bytes::<SkinVertex>(&m.vertices), false);
    let ib = gfx.buffer_create(ffi::BUF_INDEX16, as_bytes(&m.indices), false);
    if vb == 0 || ib == 0 {
        gfx.buffer_destroy(vb);
        gfx.buffer_destroy(ib);
        return None;
    }
    let bounds = if m.bounds.is_valid() { m.bounds } else { bounds_of(m.vertices.iter().map(|v| v.pos)) };
    Some(GpuSkin { id, vb, ib, index_count: len32(m.indices.len()), bounds })
}

pub(crate) fn build_instances(gfx: &Gfx, mesh_bounds: &Aabb, inst: &[Instance]) -> Option<GpuInstances> {
    if inst.is_empty() {
        return None;
    }
    let vb = gfx.buffer_create(ffi::BUF_VERTEX, as_bytes(inst), false);
    if vb == 0 {
        return None;
    }
    Some(GpuInstances { vb, count: len32(inst.len()), bounds: instance_bounds(mesh_bounds, inst) })
}

pub(crate) fn instance_bounds(mesh_bounds: &Aabb, inst: &[Instance]) -> Aabb {
    let mut b = Aabb::EMPTY;
    for i in inst {
        b = b.union(&mesh_bounds.transformed(&super::scene::affine(&i.rows)));
    }
    b
}

pub(crate) fn build_vehicle(gfx: &Gfx, next_id: &mut u32, v: &VehicleMesh) -> Option<GpuVehicle> {
    let mut parts = Vec::with_capacity(v.parts.len());
    for p in &v.parts {
        let mut list = Vec::with_capacity(2);
        if !p.opaque.is_empty() {
            list.push(static_part(&p.opaque, Blend::Opaque));
        }
        if !p.glass.is_empty() && !p.glass_broken {
            list.push(static_part(&p.glass, Blend::Alpha));
        }
        *next_id += 1;
        if let Some(mesh) = build_mesh(gfx, *next_id, &list) {
            parts.push(VehiclePart { kind: p.kind, pivot: p.pivot, axis: p.axis, mesh });
        }
    }
    if parts.is_empty() {
        return None;
    }
    *next_id += 1;
    let wheel = if v.wheel.is_empty() { None } else { build_mesh(gfx, *next_id, &[static_part(&v.wheel, Blend::Opaque)]) };
    Some(GpuVehicle { parts, wheel, wheels: v.wheels.clone(), lights: v.model.spec().lights, bounds: v.bounds })
}

pub(crate) fn destroy_vehicle(gfx: &Gfx, v: &GpuVehicle) {
    for p in &v.parts {
        destroy_mesh(gfx, &p.mesh);
    }
    if let Some(w) = &v.wheel {
        destroy_mesh(gfx, w);
    }
}

/// A dynamic buffer written front to back each frame; wrapping restarts at offset 0, which discards.
pub(crate) struct Ring {
    pub buf: u32,
    size: u32,
    at: u32,
}

impl Ring {
    pub(crate) fn new(gfx: &Gfx, kind: u32, size: u32) -> Ring {
        Ring { buf: gfx.buffer_create_empty(kind, size), size, at: 0 }
    }

    /// Writes `data` and returns its byte offset, aligned to the element size.
    pub(crate) fn push<T: Pod>(&mut self, gfx: &Gfx, data: &[T]) -> Option<u32> {
        let stride = len32(std::mem::size_of::<T>()).max(1);
        let bytes = as_bytes(data);
        let len = len32(bytes.len());
        if len == 0 || len > self.size || self.buf == 0 {
            return None;
        }
        let mut off = self.at.div_ceil(stride).saturating_mul(stride);
        if off.saturating_add(len) > self.size {
            off = 0;
        }
        gfx.buffer_update(self.buf, off, bytes);
        self.at = off + len;
        Some(off)
    }

    pub(crate) fn destroy(&self, gfx: &Gfx) {
        gfx.buffer_destroy(self.buf);
    }
}
