//! Scene renderer: GPU resources, per-frame submission, sun shadows, HDR shading, sky, post and UI.
//!
//! Per frame: `begin`, then `draw_*` / `add_light` / `blob_shadow`, then `render` between
//! `Gfx::frame_begin` and `Gfx::frame_end`.
//!
//! Vertex conventions beyond `gfx::Vertex`: material class `Light` glows when its gate is on;
//! `uv.x` picks the gate (vehicle `LightKind`; static draws gate every index by street-light
//! state). `Glass` with emissive > 0 is a window that may light up at night. `Asphalt` reads
//! `uv.x` as metres across the road from its centre line for lane wear. `Blend::AlphaTest`
//! cards cut a leaf mask from `uv` in 0..1; `Blend::Water` uses vertex alpha as depth.

pub mod env;
pub mod gpu;
pub mod scene;
mod texgen;
pub mod ui;

pub use env::{Environment, Grade, Lighting};
pub use gpu::{Blend, Indices, InstanceHandle, MeshHandle, MeshPart, SkinHandle, VehicleHandle};
pub use scene::{Camera, DrawOpts, Light, Spot, VehicleDraw, VehicleLights};
pub use ui::{Align, Canvas, Face, FontKey};

use crate::ffi::{self, Draw, Gfx};
use crate::gfx::{Instance, UiVertex, Vertex, as_bytes, shader};
use crate::math::{Aabb, Frustum, Mat4, Quat, Vec3, vec3};
use crate::mesh::vehicle::{PartKind, VehicleMesh};
use crate::mesh::vehicle_spec::LightKind;
use crate::mesh::{Lod, SkinnedMesh, StaticMesh};
use crate::settings::{Quality, Settings};
use gpu::{GpuInstances, GpuMesh, GpuSkin, GpuVehicle, Group, Ring, Slab};
use scene::{HORIZON_FAR, affine, rows_offset};

const LIB: &str = include_str!("../../shaders/lib.inc");
const POST_LIB: &str = include_str!("../../shaders/post.inc");
const WORLD_HLSL: &str = include_str!("../../shaders/world.hlsl");
const WORLD_GLSL: &str = include_str!("../../shaders/world.glsl");
const SKY_HLSL: &str = include_str!("../../shaders/sky.hlsl");
const SKY_GLSL: &str = include_str!("../../shaders/sky.glsl");
const POST_HLSL: &str = include_str!("../../shaders/post.hlsl");
const POST_GLSL: &str = include_str!("../../shaders/post.glsl");
pub(crate) const UI_HLSL: &str = include_str!("../../shaders/ui.hlsl");
pub(crate) const UI_GLSL: &str = include_str!("../../shaders/ui.glsl");

const VC_MODEL: u32 = 4;
const VC_FRAME: u32 = 7;
const VC_SHADOW: u32 = 8;
const VC_PARAMS: u32 = 14;
const VC_GATES: u32 = 15;
const VC_TINT: u32 = 27;
const VC_SHADOW_OFS: u32 = 28;
const VC_BONES: u32 = 30;
const PC_LIGHTS: u32 = 12;
const PC_LIGHT_COUNT: u32 = 26;
const ORIGIN_SNAP: f32 = 4096.0;
const MAX_SPRITES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderConfig {
    pub quality: Quality,
    pub shadows: Quality,
    pub render_scale: f32,
    pub view_distance: f32,
}

impl RenderConfig {
    pub fn from_settings(s: &Settings) -> RenderConfig {
        RenderConfig { quality: s.quality, shadows: s.shadows, render_scale: s.render_scale.clamp(0.5, 2.0), view_distance: s.view_distance.clamp(0.25, 2.0) }
    }

    fn cascades(&self) -> u32 {
        match self.shadows {
            Quality::Low => 0,
            Quality::Medium => 1,
            Quality::High | Quality::Ultra => 2,
        }
    }

    fn shadow_size(&self) -> u32 {
        if self.shadows == Quality::Ultra { 2048 } else { 1024 }
    }

    fn cascade_splits(&self) -> [f32; 2] {
        match self.shadows {
            Quality::Low => [0.0, 0.0],
            Quality::Medium => [55.0, 0.0],
            Quality::High => [18.0, 90.0],
            Quality::Ultra => [24.0, 140.0],
        }
    }

    fn bloom(&self) -> bool {
        matches!(self.quality, Quality::High | Quality::Ultra)
    }

    fn fxaa(&self) -> bool {
        self.quality != Quality::Low
    }

    fn lod_bias(&self) -> f32 {
        match self.quality {
            Quality::Low => 1.7,
            Quality::Medium => 1.25,
            Quality::High => 1.0,
            Quality::Ultra => 0.75,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub draws: u32,
    pub triangles: u32,
    pub shadow_draws: u32,
    pub items: u32,
    pub lights: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Variant {
    Static,
    Inst,
    Skin,
}

impl Variant {
    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Layer {
    Opaque = 0,
    AlphaTest = 1,
    Water = 2,
    Decal = 3,
    Alpha = 4,
}

impl Layer {
    fn of(b: Blend) -> Layer {
        match b {
            Blend::Opaque => Layer::Opaque,
            Blend::AlphaTest => Layer::AlphaTest,
            Blend::Water => Layer::Water,
            Blend::Decal => Layer::Decal,
            Blend::Alpha => Layer::Alpha,
        }
    }
}

#[derive(Default)]
struct Programs {
    world: [[u32; 2]; 3],
    shadow: [[u32; 2]; 3],
    water: u32,
    sprite: u32,
    sky: u32,
    bright: u32,
    down: u32,
    up: u32,
    finish: u32,
    finish_bloom: u32,
    fxaa: u32,
    ui: u32,
    ui_rgba: u32,
}

impl Programs {
    fn all(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.world.iter().chain(self.shadow.iter()).flatten().copied().collect();
        v.extend_from_slice(&[self.water, self.sprite, self.sky, self.bright, self.down, self.up, self.finish, self.finish_bloom, self.fxaa, self.ui, self.ui_rgba]);
        v
    }

    fn build(gfx: &Gfx, cfg: &RenderConfig) -> Result<Programs, String> {
        let mut base: Vec<&str> = Vec::new();
        let c = cfg.cascades();
        if c >= 1 {
            base.push("S_CASCADES");
        }
        if c >= 2 {
            base.push("S_CASCADE2");
        }
        let world = |layout: u32, extra: &[&str]| -> Result<u32, String> {
            let mut d = base.clone();
            d.extend_from_slice(extra);
            shader::create_with(gfx, layout, LIB, WORLD_HLSL, WORLD_GLSL, &d).map_err(|e| format!("world {extra:?}: {e}"))
        };
        let post_lib = format!("{LIB}\n{POST_LIB}");
        let post = |d: &[&str]| shader::create_with(gfx, ffi::LAYOUT_UI, &post_lib, POST_HLSL, POST_GLSL, d).map_err(|e| format!("post {d:?}: {e}"));
        let layouts = [(ffi::LAYOUT_STATIC, "V_STATIC"), (ffi::LAYOUT_STATIC_INST, "V_INST"), (ffi::LAYOUT_SKIN, "V_SKIN")];
        let mut p = Programs::default();
        for (slot, (layout, v)) in p.world.iter_mut().zip(layouts) {
            slot[0] = world(layout, &[v])?;
            slot[1] = if v == "V_SKIN" { 0 } else { world(layout, &[v, "W_ALPHATEST"])? };
        }
        for (slot, (layout, v)) in p.shadow.iter_mut().zip(layouts) {
            slot[0] = world(layout, &[v, "W_SHADOW"])?;
            slot[1] = if v == "V_SKIN" { 0 } else { world(layout, &[v, "W_SHADOW", "W_ALPHATEST"])? };
        }
        p.water = world(ffi::LAYOUT_STATIC, &["V_STATIC", "W_WATER"])?;
        p.sprite = world(ffi::LAYOUT_STATIC, &["V_STATIC", "W_SPRITE"])?;
        p.sky = shader::create_with(gfx, ffi::LAYOUT_UI, LIB, SKY_HLSL, SKY_GLSL, &[]).map_err(|e| format!("sky: {e}"))?;
        p.bright = post(&["P_BRIGHT"])?;
        p.down = post(&["P_DOWN"])?;
        p.up = post(&["P_UP"])?;
        p.finish = post(&[])?;
        p.finish_bloom = post(&["P_BLOOM"])?;
        p.fxaa = post(&["P_FXAA"])?;
        p.ui = shader::create(gfx, ffi::LAYOUT_UI, UI_HLSL, UI_GLSL, &[]).map_err(|e| format!("ui: {e}"))?;
        p.ui_rgba = shader::create(gfx, ffi::LAYOUT_UI, UI_HLSL, UI_GLSL, &["U_RGBA"]).map_err(|e| format!("ui rgba: {e}"))?;
        Ok(p)
    }

    fn destroy(&self, gfx: &Gfx) {
        for h in self.all() {
            if h != 0 {
                gfx.program_destroy(h);
            }
        }
    }
}

#[derive(Default)]
struct Targets {
    w: u32,
    h: u32,
    sw: u32,
    sh: u32,
    scene: u32,
    ldr: u32,
    bloom: Vec<(u32, u32, u32)>,
    shadow: u32,
    shadow_w: u32,
    shadow_h: u32,
    float: bool,
}

impl Targets {
    fn destroy(&mut self, gfx: &Gfx) {
        for t in [self.scene, self.ldr, self.shadow] {
            if t != 0 {
                gfx.target_destroy(t);
            }
        }
        for &(t, _, _) in &self.bloom {
            gfx.target_destroy(t);
        }
        let float = self.float;
        *self = Targets { float, ..Targets::default() };
    }
}

#[derive(Clone, Copy)]
enum Geo {
    Mesh { vb: u32, ib: u32, first: u32, count: u32 },
    Inst { vb: u32, ib: u32, first: u32, count: u32, inst_vb: u32, inst_off: u32, inst_count: u32 },
    Skin { vb: u32, ib: u32, count: u32, bones: u32 },
}

#[derive(Clone, Copy)]
struct Item {
    key: u64,
    geo: Geo,
    variant: Variant,
    layer: Layer,
    model: [[f32; 4]; 3],
    gates: u16,
    tint: [f32; 4],
    ground: f32,
    wind: f32,
    center: Vec3,
    radius: f32,
    near: bool,
    far: bool,
    vis: bool,
    caster: bool,
    lights: [u16; 4],
}

struct Cascade {
    vp: Mat4,
    sample: [[f32; 4]; 3],
    center: Vec3,
    radius: f32,
    normal_offset: f32,
}

pub struct Renderer {
    backend: u32,
    cfg: RenderConfig,
    progs: Programs,
    noise: u32,
    quad_vb: u32,
    quad_ib: u32,
    sprite_ib: u32,
    ring_inst: Ring,
    ring_sprite: Ring,
    pub(crate) ring_ui_v: Ring,
    pub(crate) ring_ui_i: Ring,
    meshes: Slab<GpuMesh>,
    skins: Slab<GpuSkin>,
    insts: Slab<GpuInstances>,
    vehicles: Slab<GpuVehicle>,
    next_id: u32,
    t: Targets,
    cam: Camera,
    light: Lighting,
    time: f32,
    origin: Vec3,
    frustum: Frustum,
    tan_half: f32,
    items: Vec<Item>,
    bones: Vec<[[f32; 4]; 3]>,
    gates: Vec<[f32; 12]>,
    lights: Vec<Light>,
    sprites: Vec<Vertex>,
    stats: FrameStats,
}

fn pixel_fix(backend: u32, w: u32, h: u32) -> Mat4 {
    if backend == ffi::BACKEND_D3D9 { Mat4::translation(vec3(-1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32, 0.0)) } else { Mat4::IDENTITY }
}

fn v4(v: Vec3, w: f32) -> [f32; 4] {
    [v.x, v.y, v.z, w]
}

fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Renderer {
    pub fn new(gfx: &Gfx, cfg: RenderConfig) -> Result<Renderer, String> {
        let progs = Programs::build(gfx, &cfg)?;
        let (noise_px, levels) = texgen::detail_noise();
        let noise = gfx.texture_create(texgen::NOISE_SIZE, texgen::NOISE_SIZE, ffi::FMT_RGBA8, levels, Some(&noise_px));
        let quad = [
            UiVertex { pos: [-1.0, 1.0], uv: [0.0, 0.0], color: [255; 4] },
            UiVertex { pos: [1.0, 1.0], uv: [1.0, 0.0], color: [255; 4] },
            UiVertex { pos: [1.0, -1.0], uv: [1.0, 1.0], color: [255; 4] },
            UiVertex { pos: [-1.0, -1.0], uv: [0.0, 1.0], color: [255; 4] },
        ];
        let quad_vb = gfx.buffer_create(ffi::BUF_VERTEX, as_bytes(&quad), false);
        let quad_ib = gfx.buffer_create(ffi::BUF_INDEX16, as_bytes(&[0u16, 1, 2, 0, 2, 3]), false);
        let mut sidx: Vec<u16> = Vec::with_capacity(MAX_SPRITES * 6);
        for q in 0..MAX_SPRITES {
            let b = u16::try_from(q * 4).unwrap_or(0);
            sidx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
        let sprite_ib = gfx.buffer_create(ffi::BUF_INDEX16, as_bytes(&sidx), false);
        let r = Renderer {
            backend: gfx.backend,
            cfg,
            progs,
            noise,
            quad_vb,
            quad_ib,
            sprite_ib,
            ring_inst: Ring::new(gfx, ffi::BUF_VERTEX, 4 << 20),
            ring_sprite: Ring::new(gfx, ffi::BUF_VERTEX, 1 << 20),
            ring_ui_v: Ring::new(gfx, ffi::BUF_VERTEX, 2 << 20),
            ring_ui_i: Ring::new(gfx, ffi::BUF_INDEX32, 1 << 20),
            meshes: Slab::new(),
            skins: Slab::new(),
            insts: Slab::new(),
            vehicles: Slab::new(),
            next_id: 0,
            t: Targets { float: gfx.caps.float_targets != 0, ..Targets::default() },
            cam: Camera::yaw_pitch(Vec3::ZERO, 0.0, 0.0, 60.0),
            light: Environment::default().lighting(),
            time: 0.0,
            origin: Vec3::ZERO,
            frustum: Frustum::from_view_proj(&Mat4::IDENTITY),
            tan_half: 0.5,
            items: Vec::new(),
            bones: Vec::new(),
            gates: Vec::new(),
            lights: Vec::new(),
            sprites: Vec::new(),
            stats: FrameStats::default(),
        };
        let bufs = [noise, quad_vb, quad_ib, sprite_ib, r.ring_inst.buf, r.ring_sprite.buf, r.ring_ui_v.buf, r.ring_ui_i.buf];
        if bufs.contains(&0) {
            let e = ffi::gfx_error();
            r.destroy(gfx);
            return Err(format!("renderer resources: {e}"));
        }
        Ok(r)
    }

    pub fn config(&self) -> RenderConfig {
        self.cfg
    }

    pub fn set_config(&mut self, gfx: &Gfx, cfg: RenderConfig) -> Result<(), String> {
        if cfg.shadows != self.cfg.shadows || cfg.quality != self.cfg.quality {
            let p = Programs::build(gfx, &cfg)?;
            self.progs.destroy(gfx);
            self.progs = p;
        }
        self.cfg = cfg;
        self.t.destroy(gfx);
        Ok(())
    }

    /// Frees every GPU object the renderer owns, including uploaded meshes.
    pub fn destroy(mut self, gfx: &Gfx) {
        self.progs.destroy(gfx);
        self.t.destroy(gfx);
        for b in [self.quad_vb, self.quad_ib, self.sprite_ib] {
            gfx.buffer_destroy(b);
        }
        for r in [&self.ring_inst, &self.ring_sprite, &self.ring_ui_v, &self.ring_ui_i] {
            r.destroy(gfx);
        }
        gfx.texture_destroy(self.noise);
        for m in self.meshes.drain() {
            gpu::destroy_mesh(gfx, &m);
        }
        for s in self.skins.drain() {
            gfx.buffer_destroy(s.vb);
            gfx.buffer_destroy(s.ib);
        }
        for i in self.insts.drain() {
            gfx.buffer_destroy(i.vb);
        }
        for v in self.vehicles.drain() {
            gpu::destroy_vehicle(gfx, &v);
        }
    }

    // ---- resources ----

    /// Uploads CPU groups (e.g. one world chunk) as one mesh with per-group blend and bounds.
    pub fn upload_mesh(&mut self, gfx: &Gfx, parts: &[MeshPart]) -> Option<MeshHandle> {
        self.next_id += 1;
        gpu::build_mesh(gfx, self.next_id, parts).map(|m| self.meshes.insert(m))
    }

    pub fn upload_static(&mut self, gfx: &Gfx, m: &StaticMesh, blend: Blend) -> Option<MeshHandle> {
        self.upload_mesh(gfx, &[gpu::static_part(m, blend)])
    }

    pub fn upload_skinned(&mut self, gfx: &Gfx, m: &SkinnedMesh) -> Option<SkinHandle> {
        self.next_id += 1;
        gpu::build_skin(gfx, self.next_id, m).map(|s| self.skins.insert(s))
    }

    pub fn upload_vehicle(&mut self, gfx: &Gfx, v: &VehicleMesh) -> Option<VehicleHandle> {
        gpu::build_vehicle(gfx, &mut self.next_id, v).map(|v| self.vehicles.insert(v))
    }

    /// Static instance list (e.g. a chunk's props) for `mesh`; bounds are computed from the mesh.
    pub fn upload_instances(&mut self, gfx: &Gfx, mesh: MeshHandle, inst: &[Instance]) -> Option<InstanceHandle> {
        let b = self.meshes.get(mesh)?.bounds;
        gpu::build_instances(gfx, &b, inst).map(|i| self.insts.insert(i))
    }

    pub fn destroy_mesh(&mut self, gfx: &Gfx, h: MeshHandle) {
        if let Some(m) = self.meshes.remove(h) {
            gpu::destroy_mesh(gfx, &m);
        }
    }

    pub fn destroy_skinned(&mut self, gfx: &Gfx, h: SkinHandle) {
        if let Some(s) = self.skins.remove(h) {
            gfx.buffer_destroy(s.vb);
            gfx.buffer_destroy(s.ib);
        }
    }

    pub fn destroy_vehicle(&mut self, gfx: &Gfx, h: VehicleHandle) {
        if let Some(v) = self.vehicles.remove(h) {
            gpu::destroy_vehicle(gfx, &v);
        }
    }

    pub fn destroy_instances(&mut self, gfx: &Gfx, h: InstanceHandle) {
        if let Some(i) = self.insts.remove(h) {
            gfx.buffer_destroy(i.vb);
        }
    }

    pub fn mesh_bounds(&self, h: MeshHandle) -> Option<Aabb> {
        self.meshes.get(h).map(|m| m.bounds)
    }

    // ---- frame submission ----

    pub fn begin(&mut self, cam: &Camera, light: &Lighting, time_seconds: f32) {
        self.cam = *cam;
        self.light = *light;
        self.time = time_seconds;
        self.origin = vec3((cam.pos.x / ORIGIN_SNAP).round() * ORIGIN_SNAP, 0.0, (cam.pos.z / ORIGIN_SNAP).round() * ORIGIN_SNAP);
        self.tan_half = (cam.fov_y * 0.5).tan().max(1e-3);
        let aspect = if self.t.sh > 0 { self.t.sw as f32 / self.t.sh as f32 } else { 16.0 / 9.0 };
        let vp = Mat4::perspective(cam.fov_y, aspect, cam.near, cam.horizon_far) * cam.view();
        self.frustum = Frustum::from_view_proj(&vp);
        self.items.clear();
        self.bones.clear();
        self.gates.clear();
        self.gates.push([light.street_lights; 12]);
        self.lights.clear();
        self.sprites.clear();
        self.stats = FrameStats::default();
    }

    /// Picks a level of detail from projected size; `radius` is the bounding radius in metres.
    pub fn lod(&self, center: Vec3, radius: f32) -> Lod {
        let d = center.distance(self.cam.pos).max(0.01);
        let s = radius / (d * self.tan_half) / self.cfg.lod_bias();
        if s > 0.12 {
            Lod::L0
        } else if s > 0.035 {
            Lod::L1
        } else {
            Lod::L2
        }
    }

    pub fn visible(&self, b: &Aabb) -> bool {
        self.frustum.aabb(b)
    }

    fn classify(&self, b: &Aabb, opts: &DrawOpts) -> Option<(Vec3, f32, bool, bool, bool, bool)> {
        if !b.is_valid() {
            return None;
        }
        let c = b.center();
        let r = b.half().length();
        let d = c.distance(self.cam.pos);
        let near_d = (d - r).max(0.0);
        if near_d > opts.max_distance * self.cfg.view_distance || near_d > self.cam.horizon_far {
            return None;
        }
        let vis = self.frustum.sphere(c, r) && self.frustum.aabb(b);
        let range = self.cfg.cascade_splits().iter().copied().fold(0.0, f32::max);
        let caster = opts.cast_shadow && self.cfg.cascades() > 0 && near_d < range + 60.0;
        if !vis && !caster {
            return None;
        }
        Some((c, r, near_d < self.cam.far, d + r > self.cam.far * 0.8, vis, caster))
    }

    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, geo: Geo, variant: Variant, layer: Layer, id: u32, model: [[f32; 4]; 3], gates: u16, b: &Aabb, opts: &DrawOpts) {
        let Some((center, radius, near, far, vis, caster)) = self.classify(b, opts) else { return };
        let caster = caster && matches!(layer, Layer::Opaque | Layer::AlphaTest);
        if !vis && !caster {
            return;
        }
        let depth = ((center.distance(self.cam.pos) / HORIZON_FAR).clamp(0.0, 1.0) * 65535.0) as u64;
        let prog = (variant.index() as u64) * 2 + u64::from(layer == Layer::AlphaTest);
        let key = if layer == Layer::Alpha {
            ((layer as u64) << 56) | ((0xFFFF - depth) << 32) | (prog << 24) | u64::from(id & 0xFF_FFFF)
        } else {
            ((layer as u64) << 56) | (prog << 48) | (u64::from(id & 0x0FFF_FFFF) << 16) | depth
        };
        let ground = opts.ground_y.unwrap_or(b.min.y);
        self.items.push(Item { key, geo, variant, layer, model, gates, tint: opts.tint, ground, wind: opts.wind, center, radius, near, far, vis, caster, lights: [u16::MAX; 4] });
    }

    pub fn draw_mesh(&mut self, h: MeshHandle, world: &Mat4, opts: &DrawOpts) {
        let Some(m) = self.meshes.get(h) else { return };
        let (groups, vb, ib, id) = (m.groups.clone(), m.vb, m.ib, m.id);
        let model = rows_offset(world, self.origin);
        for g in groups {
            let b = g.bounds.transformed(world);
            self.push(Geo::Mesh { vb, ib, first: g.first_index, count: g.index_count }, Variant::Static, Layer::of(g.blend), id, model, 0, &b, opts);
        }
    }

    fn push_instances(&mut self, h: MeshHandle, inst_vb: u32, inst_off: u32, inst_count: u32, bounds: &Aabb, opts: &DrawOpts) {
        let Some(m) = self.meshes.get(h) else { return };
        let groups: Vec<Group> = m.groups.clone();
        let (vb, ib, id) = (m.vb, m.ib, m.id);
        for g in groups {
            let geo = Geo::Inst { vb, ib, first: g.first_index, count: g.index_count, inst_vb, inst_off, inst_count };
            self.push(geo, Variant::Inst, Layer::of(g.blend), id, [[0.0; 4]; 3], 0, bounds, opts);
        }
    }

    /// Draws `mesh` once per instance of a list made with `upload_instances`.
    pub fn draw_instances(&mut self, mesh: MeshHandle, inst: InstanceHandle, opts: &DrawOpts) {
        let Some(i) = self.insts.get(inst) else { return };
        let (vb, count, b) = (i.vb, i.count, i.bounds);
        self.push_instances(mesh, vb, 0, count, &b, opts);
    }

    /// Draws `mesh` for per-frame instances (written to a ring buffer this frame).
    pub fn draw_instances_dynamic(&mut self, gfx: &Gfx, mesh: MeshHandle, inst: &[Instance], opts: &DrawOpts) {
        let Some(mb) = self.mesh_bounds(mesh) else { return };
        let b = gpu::instance_bounds(&mb, inst);
        if !b.is_valid() || self.classify(&b, opts).is_none() {
            return;
        }
        let Some(off) = self.ring_inst.push(gfx, inst) else { return };
        let vb = self.ring_inst.buf;
        self.push_instances(mesh, vb, off, len32(inst.len()), &b, opts);
    }

    /// Draws a skinned character; `skin_rows` are model-space bone rows from `Pose::skin_rows`.
    pub fn draw_character(&mut self, h: SkinHandle, world: &Mat4, skin_rows: &[[[f32; 4]; 3]], opts: &DrawOpts) {
        let Some(s) = self.skins.get(h) else { return };
        let (vb, ib, count, id) = (s.vb, s.ib, s.index_count, s.id);
        let b = s.bounds.transformed(world);
        if self.cfg.cascades() == 0 && opts.cast_shadow {
            let c = b.center();
            self.blob_shadow(vec3(c.x, b.min.y, c.z), (b.half().x.max(b.half().z) * 1.3).clamp(0.3, 0.8), 0.55);
        }
        let start = len32(self.bones.len());
        let local = Mat4::translation(-self.origin) * *world;
        for r in skin_rows.iter().take(crate::anim::BONE_COUNT) {
            self.bones.push((local * affine(r)).rows3());
        }
        self.push(Geo::Skin { vb, ib, count, bones: start }, Variant::Skin, Layer::Opaque, id, [[0.0; 4]; 3], 0, &b, opts);
    }

    pub fn draw_vehicle(&mut self, h: VehicleHandle, d: &VehicleDraw, opts: &DrawOpts) {
        let Some(v) = self.vehicles.get(h) else { return };
        let wb = v.bounds.transformed(&d.world);
        if self.classify(&wb, opts).is_none() {
            return;
        }
        let gi = u16::try_from(self.gates.len()).unwrap_or(0);
        self.gates.push(d.lights.gates());
        let mut work: Vec<(Vec<Group>, u32, u32, u32, Mat4)> = Vec::with_capacity(v.parts.len() + v.wheels.len());
        let pack = |m: &GpuMesh, t: Mat4| (m.groups.clone(), m.vb, m.ib, m.id, t);
        for (i, p) in v.parts.iter().enumerate() {
            let a = d.part_angles.get(i).copied().unwrap_or(0.0);
            let m = d.world * Mat4::translation(p.pivot) * Mat4::from_quat(Quat::from_axis_angle(p.axis, a));
            let m = if p.kind == PartKind::SteeringWheel { m * Mat4::from_quat(Quat::from_axis_angle(p.axis, d.steer * 8.0)) } else { m };
            work.push(pack(&p.mesh, m));
        }
        if let Some(wheel) = &v.wheel {
            for (i, w) in v.wheels.iter().enumerate() {
                let drop = d.wheel_drop.get(i).copied().unwrap_or(0.0);
                let steer = if w.steer { Quat::from_yaw(-d.steer) } else { Quat::IDENTITY };
                let spin = Quat::from_axis_angle(Vec3::X, -d.wheel_spin);
                let flip = if w.left { Quat::IDENTITY } else { Quat::from_yaw(crate::math::PI) };
                let m = d.world * Mat4::translation(w.pos + vec3(0.0, drop, 0.0)) * Mat4::from_quat(steer * spin * flip);
                work.push(pack(wheel, m));
            }
        }
        let lights: Vec<_> = if d.cast_lights { v.lights.clone() } else { Vec::new() };
        let size = v.bounds.half();
        for (groups, vb, ib, id, m) in work {
            let model = rows_offset(&m, self.origin);
            for g in groups {
                let b = g.bounds.transformed(&m);
                self.push(Geo::Mesh { vb, ib, first: g.first_index, count: g.index_count }, Variant::Static, Layer::of(g.blend), id, model, gi, &b, opts);
            }
        }
        if self.cfg.cascades() == 0 && opts.cast_shadow {
            let c = d.world.transform_point(Vec3::ZERO);
            self.blob_shadow(c, size.x.max(size.z) * 0.9, 0.6);
        }
        let on = d.lights;
        for l in lights {
            let p = d.world.transform_point(l.pos);
            let dir = d.world.transform_vector(l.dir).normalize_or(Vec3::Z);
            match l.kind {
                LightKind::Head if on.head => {
                    let mut s = Light::spot(p + dir * 0.2, dir, vec3(1.0, 0.92, 0.8) * 14.0, 38.0, 0.93, 0.78);
                    s.flare = 0.35;
                    self.add_light(s);
                }
                LightKind::Tail | LightKind::Brake if on.brake => {
                    let mut s = Light::point(p + dir * 0.3, vec3(1.0, 0.05, 0.03) * 1.5, 4.0);
                    s.flare = 0.25;
                    self.add_light(s);
                }
                LightKind::BeaconBlue if on.beacon_blue => self.add_light(Light { pos: p, color: vec3(0.1, 0.25, 1.0) * 6.0, radius: 14.0, spot: None, flare: 0.5 }),
                LightKind::BeaconRed if on.beacon_red => self.add_light(Light { pos: p, color: vec3(1.0, 0.08, 0.05) * 6.0, radius: 14.0, spot: None, flare: 0.5 }),
                _ => {}
            }
        }
    }

    pub fn add_light(&mut self, l: Light) {
        if l.color.length_sq() <= 1e-8 || !self.frustum.sphere(l.pos, l.radius) {
            return;
        }
        if l.flare > 0.0 {
            let c = l.color;
            let m = c.x.max(c.y).max(c.z).max(1e-4);
            let col = [(c.x / m * 255.0) as u8, (c.y / m * 255.0) as u8, (c.z / m * 255.0) as u8, 0];
            let to_cam = (self.cam.pos - l.pos).normalize_or(Vec3::Y);
            let right = self.cam.rot.right() * l.flare;
            let up = self.cam.rot.up() * l.flare;
            let ctr = l.pos + to_cam * 0.3 - self.origin;
            self.sprite_quad([ctr - right + up, ctr + right + up, ctr + right - up, ctr - right - up], col, (m / 16.0).min(1.0));
        }
        self.lights.push(l);
    }

    /// Soft dark disc on the ground (used automatically for characters and vehicles when shadow maps are off).
    pub fn blob_shadow(&mut self, center: Vec3, radius: f32, strength: f32) {
        if center.distance(self.cam.pos) > 120.0 {
            return;
        }
        let c = center + vec3(0.0, 0.04, 0.0) - self.origin;
        let (x, z) = (vec3(radius, 0.0, 0.0), vec3(0.0, 0.0, radius));
        let a = (strength.clamp(0.0, 1.0) * 255.0) as u8;
        self.sprite_quad([c - x - z, c + x - z, c + x + z, c - x + z], [0, 0, 0, a], 0.0);
    }

    fn sprite_quad(&mut self, p: [Vec3; 4], color: [u8; 4], intensity: f32) {
        if self.sprites.len() + 4 > MAX_SPRITES * 4 {
            return;
        }
        let mat = crate::gfx::material(1.0, 0.0, intensity, crate::gfx::Material::Light);
        for (q, uv) in p.into_iter().zip([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]) {
            self.sprites.push(Vertex { pos: q.to_array(), normal: [128, 255, 128, 255], uv, color, material: mat });
        }
    }

    // ---- rendering ----

    fn ensure_targets(&mut self, gfx: &Gfx, w: u32, h: u32) {
        let sw = ((w as f32 * self.cfg.render_scale).round() as u32).max(16);
        let sh = ((h as f32 * self.cfg.render_scale).round() as u32).max(16);
        let cascades = self.cfg.cascades();
        let ss = self.cfg.shadow_size();
        let want_shadow = (ss * cascades.max(1), ss);
        if self.t.w == w && self.t.h == h && self.t.sw == sw && self.t.sh == sh && (cascades == 0 || (self.t.shadow_w, self.t.shadow_h) == want_shadow) && self.t.scene != 0 {
            return;
        }
        self.t.destroy(gfx);
        let fmt = if self.t.float { ffi::FMT_RGBA16F } else { ffi::FMT_RGBA8 };
        self.t.w = w;
        self.t.h = h;
        self.t.sw = sw;
        self.t.sh = sh;
        self.t.scene = gfx.target_create(sw, sh, fmt, true);
        if self.cfg.fxaa() {
            self.t.ldr = gfx.target_create(sw, sh, ffi::FMT_RGBA8, false);
        }
        if self.cfg.bloom() {
            let (mut bw, mut bh) = (sw, sh);
            for _ in 0..4 {
                bw = (bw / 2).max(1);
                bh = (bh / 2).max(1);
                let t = gfx.target_create(bw, bh, fmt, false);
                if t != 0 {
                    self.t.bloom.push((t, bw, bh));
                }
            }
        }
        if cascades > 0 && self.t.float {
            self.t.shadow = gfx.target_create(want_shadow.0, want_shadow.1, ffi::FMT_R32F, true);
            self.t.shadow_w = want_shadow.0;
            self.t.shadow_h = want_shadow.1;
        }
    }

    fn cascades(&self, view: &Mat4) -> Vec<Cascade> {
        let n = if self.t.shadow != 0 { self.cfg.cascades() } else { 0 };
        let size = self.cfg.shadow_size() as f32;
        let l = self.light.light_dir.normalize_or(Vec3::Y);
        let up = if l.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        let aspect = self.t.sw as f32 / self.t.sh.max(1) as f32;
        let inv = view.inverse_affine();
        let mut out = Vec::new();
        let mut start = self.cam.near;
        for (i, &split) in self.cfg.cascade_splits().iter().enumerate().take(n as usize) {
            let mut corners = Vec::with_capacity(8);
            for z in [start, split] {
                let hy = z * self.tan_half;
                let hx = hy * aspect;
                for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    corners.push(inv.transform_point(vec3(hx * sx, hy * sy, -z)) - self.origin);
                }
            }
            let c = corners.iter().fold(Vec3::ZERO, |a, &p| a + p) * (1.0 / 8.0);
            let r = corners.iter().map(|p| p.distance(c)).fold(0.0, f32::max).ceil().max(1.0);
            let back = r + 150.0;
            let v = Mat4::look_at(c + l * back, c, up);
            let p = Mat4::orthographic(-r, r, -r, r, 0.5, back + r + 50.0);
            let mut vp = p * v;
            let o = vp.project_point(Vec3::ZERO);
            let half = size * 0.5;
            let (fx, fy) = (o.x * half, o.y * half);
            vp = Mat4::translation(vec3((fx.round() - fx) / half, (fy.round() - fy) / half, 0.0)) * vp;
            let depth_range = back + r + 50.0;
            let bias = 0.06 / depth_range;
            let w = if n > 1 { 0.25 } else { 0.5 };
            let x0 = i as f32 * 0.5;
            let sample = Mat4::translation(vec3(x0 + w, 0.5, -bias)) * Mat4::scale(vec3(w, -0.5, 1.0)) * vp;
            out.push(Cascade { vp, sample: sample.rows3(), center: c, radius: r, normal_offset: 1.5 * 2.0 * r / size });
            start = split;
        }
        out
    }

    fn pick_lights(&mut self) {
        if self.lights.is_empty() {
            return;
        }
        let lights = &self.lights;
        let cam = self.cam.pos;
        for it in self.items.iter_mut().filter(|i| i.vis) {
            let mut best: [(f32, u16); 4] = [(0.0, u16::MAX); 4];
            let to_cam = cam - it.center;
            let focus = it.center + to_cam.normalize_or(Vec3::Y) * to_cam.length().min(it.radius * 0.8);
            for (li, l) in lights.iter().enumerate() {
                let d = l.pos.distance(it.center);
                if d > l.radius + it.radius {
                    continue;
                }
                let k = (l.pos.distance(focus) / (l.radius + it.radius * 0.25)).min(1.0);
                let score = (l.color.x + l.color.y + l.color.z) * (1.0 - k * k) * (1.0 - k * k) + 1e-6 / (1.0 + d);
                if let Some(slot) = best.iter_mut().min_by(|a, b| a.0.total_cmp(&b.0))
                    && score > slot.0
                {
                    *slot = (score, u16::try_from(li).unwrap_or(u16::MAX));
                }
            }
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            it.lights = best.map(|b| b.1);
        }
    }

    fn light_consts(&self, ids: [u16; 4]) -> [[f32; 4]; 12] {
        let mut out = [[0.0, -1.0e5, 0.0, 1.0], [0.0, 0.0, 0.0, -2.0], [0.0, 1.0, 0.0, 1.0]].repeat(4);
        for (i, id) in ids.iter().enumerate() {
            let Some(l) = self.lights.get(usize::from(*id)) else { continue };
            let p = l.pos - self.origin;
            let (dir, co, k) = match l.spot {
                Some(s) => (s.dir, s.cos_outer, 1.0 / (s.cos_inner - s.cos_outer).max(1e-3)),
                None => (Vec3::Y, -2.0, 1.0),
            };
            let base = i * 3;
            if let Some(slot) = out.get_mut(base) {
                *slot = v4(p, 1.0 / (l.radius * l.radius).max(1e-3));
            }
            if let Some(slot) = out.get_mut(base + 1) {
                *slot = v4(l.color, co);
            }
            if let Some(slot) = out.get_mut(base + 2) {
                *slot = v4(dir, k);
            }
        }
        let mut arr = [[0.0; 4]; 12];
        for (a, b) in arr.iter_mut().zip(out) {
            *a = b;
        }
        arr
    }

    fn frame_ps(&self) -> [[f32; 4]; 12] {
        let l = &self.light;
        let out_scale = if self.t.float { 1.0 } else { 0.25 };
        let texel = if self.t.shadow_w > 0 { [1.0 / self.t.shadow_w as f32, 1.0 / self.t.shadow_h.max(1) as f32] } else { [0.0, 0.0] };
        let drift = self.time * (2.0 + l.wind.y * 14.0);
        [
            v4(l.light_dir, l.shadow_strength),
            v4(l.light_color, self.time),
            v4(l.ambient_sky, l.wet),
            v4(l.ambient_ground, l.overcast),
            v4(l.fog_color, l.fog_density),
            v4(l.fog_sun, l.fog_falloff),
            v4(self.cam.pos - self.origin, out_scale),
            v4(l.zenith, l.window_lights),
            v4(l.horizon, l.cloud_cover),
            [texel[0], texel[1], self.cfg.cascades() as f32, l.fog_base],
            [l.wind.x * drift + self.origin.x, l.wind.z * drift + self.origin.z, 0.0, l.sun_disk_cos],
            v4(l.moon_dir, l.stars),
        ]
    }

    /// Renders the submitted scene and the canvas to the back buffer of size `w` x `h`.
    pub fn render(&mut self, gfx: &Gfx, w: u32, h: u32, ui: Option<&mut Canvas>) -> FrameStats {
        self.ensure_targets(gfx, w, h);
        if self.t.scene == 0 {
            return self.stats;
        }
        self.items.sort_unstable_by_key(|i| i.key);
        self.pick_lights();
        self.stats.items = len32(self.items.len());
        self.stats.lights = len32(self.lights.len());
        let view = self.cam.view();
        let view_local = view * Mat4::translation(self.origin);
        let aspect = self.t.sw as f32 / self.t.sh.max(1) as f32;
        let fix = pixel_fix(self.backend, self.t.sw, self.t.sh);
        let vp_near = fix * Mat4::perspective(self.cam.fov_y, aspect, self.cam.near, self.cam.far) * view_local;
        let vp_far = fix * Mat4::perspective(self.cam.fov_y, aspect, self.cam.far * 0.8, self.cam.horizon_far) * view_local;
        let cascades = self.cascades(&view);

        let mut shadow_rows = [[0.0f32; 4]; 6];
        let mut offsets = [0.0f32; 4];
        for (i, c) in cascades.iter().enumerate() {
            for (j, r) in c.sample.iter().enumerate() {
                if let Some(s) = shadow_rows.get_mut(i * 3 + j) {
                    *s = *r;
                }
            }
            if let Some(o) = offsets.get_mut(i) {
                *o = c.normal_offset;
            }
        }
        if cascades.is_empty() {
            shadow_rows = [[0.0, 0.0, 0.0, -1.0], [0.0, 0.0, 0.0, -1.0], [0.0, 0.0, 0.0, 2.0], [0.0, 0.0, 0.0, -1.0], [0.0, 0.0, 0.0, -1.0], [0.0, 0.0, 0.0, 2.0]];
        }
        gfx.constants(ffi::STAGE_VS, VC_FRAME, &[v4(self.origin, self.time)]);
        gfx.constants(ffi::STAGE_VS, VC_SHADOW, &shadow_rows);
        gfx.constants(ffi::STAGE_VS, VC_SHADOW_OFS, &[offsets]);

        if !cascades.is_empty() {
            self.shadow_pass(gfx, &cascades);
        }

        let fps = self.frame_ps();
        gfx.begin_pass(self.t.scene, ffi::CLEAR_COLOR | ffi::CLEAR_DEPTH, [0.0, 0.0, 0.0, 1.0], 1.0);
        gfx.constants(ffi::STAGE_PS, 0, &fps);
        let water = [v4(vec3(0.1, 0.3, 0.28) * (0.4 + self.light.ambient_sky.y), 0.0), v4(vec3(0.015, 0.05, 0.075) * (0.5 + self.light.ambient_sky.y), 0.0)];
        gfx.constants(ffi::STAGE_PS, 24, &water);
        self.sky_pass(gfx, &view);
        let noise_sampler = if self.cfg.quality == Quality::Ultra { ffi::SAMPLER_ANISO_WRAP } else { ffi::SAMPLER_LINEAR_WRAP };
        gfx.bind_texture(0, self.noise, noise_sampler);
        gfx.bind_texture(1, if self.t.shadow != 0 { gfx.target_texture(self.t.shadow) } else { 0 }, ffi::SAMPLER_POINT_CLAMP);
        if self.items.iter().any(|i| i.far && i.vis) {
            self.color_pass(gfx, &vp_far, true);
            gfx.begin_pass(self.t.scene, ffi::CLEAR_DEPTH, [0.0; 4], 1.0);
            gfx.constants(ffi::STAGE_PS, 0, &fps);
            gfx.constants(ffi::STAGE_PS, 24, &water);
        }
        self.color_pass(gfx, &vp_near, false);
        self.sprite_pass(gfx, &vp_near);
        gfx.bind_texture(1, 0, ffi::SAMPLER_POINT_CLAMP);
        self.post(gfx);
        if let Some(c) = ui {
            let p = (self.progs.ui, self.progs.ui_rgba);
            c.flush(gfx, self, p, w, h);
        }
        self.stats
    }

    fn shadow_pass(&mut self, gfx: &Gfx, cascades: &[Cascade]) {
        gfx.begin_pass(self.t.shadow, ffi::CLEAR_COLOR | ffi::CLEAR_DEPTH, [1.0, 1.0, 1.0, 1.0], 1.0);
        gfx.render_state(ffi::BLEND_OPAQUE, ffi::DEPTH_WRITE, ffi::CULL_NONE);
        gfx.bind_texture(0, self.noise, ffi::SAMPLER_LINEAR_WRAP);
        gfx.constants(ffi::STAGE_VS, VC_PARAMS, &[[0.0, 0.0, 0.0, 0.0]]);
        let size = self.cfg.shadow_size();
        let fix = pixel_fix(self.backend, size, size);
        let mut prog = 0;
        let items = std::mem::take(&mut self.items);
        for (ci, c) in cascades.iter().enumerate() {
            gfx.viewport(i32::try_from(ci as u32 * size).unwrap_or(0), 0, size, size);
            gfx.constants(ffi::STAGE_VS, 0, &(fix * c.vp).rows());
            let l = self.light.light_dir;
            for it in items.iter().filter(|i| i.caster && i.near) {
                let rel = it.center - self.origin - c.center;
                let along = rel.dot(l);
                let lateral = (rel - l * along).length();
                if lateral > c.radius + it.radius {
                    continue;
                }
                let p = self.progs.shadow.get(it.variant.index()).and_then(|s| s.get(usize::from(it.layer == Layer::AlphaTest))).copied().unwrap_or(0);
                if p == 0 {
                    continue;
                }
                if p != prog {
                    gfx.bind_program(p);
                    prog = p;
                }
                self.submit(gfx, it, false);
                self.stats.shadow_draws += 1;
            }
        }
        self.items = items;
    }

    fn sky_pass(&self, gfx: &Gfx, view: &Mat4) {
        let inv = view.inverse_affine();
        let ty = self.tan_half;
        let tx = ty * self.t.sw as f32 / self.t.sh.max(1) as f32;
        let ray = |sx: f32, sy: f32| inv.transform_vector(vec3(tx * sx, ty * sy, -1.0));
        let fix = if self.backend == ffi::BACKEND_D3D9 { [-1.0 / self.t.sw as f32, 1.0 / self.t.sh as f32, 0.0, 0.0] } else { [0.0; 4] };
        let vc = [fix, v4(ray(-1.0, 1.0), 0.0), v4(ray(1.0, 1.0), 0.0), v4(ray(-1.0, -1.0), 0.0), v4(ray(1.0, -1.0), 0.0)];
        gfx.render_state(ffi::BLEND_OPAQUE, ffi::DEPTH_OFF, ffi::CULL_NONE);
        gfx.bind_program(self.progs.sky);
        gfx.constants(ffi::STAGE_VS, 0, &vc);
        gfx.bind_texture(0, self.noise, ffi::SAMPLER_LINEAR_WRAP);
        gfx.draw(&Draw { vertex_buffer: self.quad_vb, index_buffer: self.quad_ib, index_count: 6, ..Draw::default() });
    }

    fn color_pass(&mut self, gfx: &Gfx, vp: &Mat4, far: bool) {
        gfx.constants(ffi::STAGE_VS, 0, &vp.rows());
        let mut prog = 0;
        let mut state = (u32::MAX, u32::MAX, u32::MAX);
        let mut lights = [u16::MAX - 1; 4];
        let mut gates = u16::MAX;
        let items = std::mem::take(&mut self.items);
        for it in items.iter().filter(|i| i.vis && if far { i.far && i.layer != Layer::Alpha } else { i.near }) {
            let p = match it.layer {
                Layer::Water => self.progs.water,
                l => self.progs.world.get(it.variant.index()).and_then(|s| s.get(usize::from(l == Layer::AlphaTest))).copied().unwrap_or(0),
            };
            if p == 0 {
                continue;
            }
            if p != prog {
                gfx.bind_program(p);
                prog = p;
            }
            let st = match it.layer {
                Layer::Opaque => (ffi::BLEND_OPAQUE, ffi::DEPTH_WRITE, ffi::CULL_BACK),
                Layer::AlphaTest => (ffi::BLEND_OPAQUE, ffi::DEPTH_WRITE, ffi::CULL_NONE),
                Layer::Water | Layer::Decal => (ffi::BLEND_ALPHA, ffi::DEPTH_TEST, ffi::CULL_BACK),
                Layer::Alpha => (ffi::BLEND_ALPHA, ffi::DEPTH_TEST, ffi::CULL_NONE),
            };
            if st != state {
                gfx.render_state(st.0, st.1, st.2);
                state = st;
            }
            if it.lights != lights {
                gfx.constants(ffi::STAGE_PS, PC_LIGHTS, &self.light_consts(it.lights));
                let cap = if self.cfg.quality == Quality::Low { 2 } else { 4 };
                let n = it.lights.iter().filter(|&&l| usize::from(l) < self.lights.len()).count().min(cap);
                gfx.constants(ffi::STAGE_PS, PC_LIGHT_COUNT, &[[n as f32, 0.0, 0.0, 0.0]]);
                lights = it.lights;
            }
            if it.gates != gates {
                let g = self.gates.get(usize::from(it.gates)).copied().unwrap_or([0.0; 12]);
                let regs: Vec<[f32; 4]> = g.iter().map(|&x| [x, 0.0, 0.0, 0.0]).collect();
                gfx.constants(ffi::STAGE_VS, VC_GATES, &regs);
                gates = it.gates;
            }
            self.submit(gfx, it, true);
        }
        self.items = items;
    }

    fn submit(&mut self, gfx: &Gfx, it: &Item, color: bool) {
        let bias = if it.layer == Layer::Decal { 0.00002 } else { 0.0 };
        gfx.constants(ffi::STAGE_VS, VC_PARAMS, &[[if color { bias } else { 0.0 }, it.wind, it.ground, 0.0]]);
        gfx.constants(ffi::STAGE_VS, VC_TINT, &[it.tint]);
        let d = match it.geo {
            Geo::Mesh { vb, ib, first, count } => {
                gfx.constants(ffi::STAGE_VS, VC_MODEL, &it.model);
                self.stats.triangles += count / 3;
                Draw { vertex_buffer: vb, index_buffer: ib, first_index: first, index_count: count, ..Draw::default() }
            }
            Geo::Inst { vb, ib, first, count, inst_vb, inst_off, inst_count } => {
                self.stats.triangles += count / 3 * inst_count;
                Draw { vertex_buffer: vb, index_buffer: ib, first_index: first, index_count: count, instance_buffer: inst_vb, instance_count: inst_count, instance_offset: inst_off, ..Draw::default() }
            }
            Geo::Skin { vb, ib, count, bones } => {
                let b = bones as usize;
                if let Some(rows) = self.bones.get(b..b + crate::anim::BONE_COUNT) {
                    let flat: Vec<[f32; 4]> = rows.iter().flatten().copied().collect();
                    gfx.constants(ffi::STAGE_VS, VC_BONES, &flat);
                }
                self.stats.triangles += count / 3;
                Draw { vertex_buffer: vb, index_buffer: ib, index_count: count, ..Draw::default() }
            }
        };
        gfx.draw(&d);
        self.stats.draws += 1;
    }

    fn sprite_pass(&mut self, gfx: &Gfx, vp: &Mat4) {
        if self.sprites.is_empty() {
            return;
        }
        let sprites = std::mem::take(&mut self.sprites);
        if let Some(off) = self.ring_sprite.push(gfx, &sprites) {
            gfx.render_state(ffi::BLEND_PREMUL, ffi::DEPTH_TEST, ffi::CULL_NONE);
            gfx.bind_program(self.progs.sprite);
            gfx.constants(ffi::STAGE_VS, 0, &vp.rows());
            gfx.constants(ffi::STAGE_VS, VC_MODEL, &Mat4::IDENTITY.rows3());
            gfx.constants(ffi::STAGE_VS, VC_PARAMS, &[[0.0, 0.0, 0.0, 0.0]]);
            gfx.constants(ffi::STAGE_VS, VC_TINT, &[[1.0; 4]]);
            gfx.constants(ffi::STAGE_VS, VC_GATES, &[[1.0, 0.0, 0.0, 0.0]]);
            let quads = len32(sprites.len() / 4);
            let base = i32::try_from(off / len32(std::mem::size_of::<Vertex>())).unwrap_or(0);
            gfx.draw(&Draw { vertex_buffer: self.ring_sprite.buf, index_buffer: self.sprite_ib, index_count: quads * 6, base_vertex: base, ..Draw::default() });
            self.stats.draws += 1;
        }
        self.sprites = sprites;
    }

    fn fullscreen(&self, gfx: &Gfx, prog: u32, w: u32, h: u32, ps: &[[f32; 4]]) {
        gfx.viewport(0, 0, w, h);
        gfx.bind_program(prog);
        let fix = if self.backend == ffi::BACKEND_D3D9 { [-1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32, 0.0, 0.0] } else { [0.0; 4] };
        gfx.constants(ffi::STAGE_VS, 0, &[fix]);
        gfx.constants(ffi::STAGE_PS, 0, ps);
        gfx.draw(&Draw { vertex_buffer: self.quad_vb, index_buffer: self.quad_ib, index_count: 6, ..Draw::default() });
    }

    fn post(&mut self, gfx: &Gfx) {
        let inv_scale = if self.t.float { 1.0 } else { 4.0 };
        let g = self.light.grade;
        let exposure = self.light.exposure;
        let scene_tex = gfx.target_texture(self.t.scene);
        let mut bloom_tex = 0;
        if self.cfg.bloom() && self.t.bloom.len() == 4 {
            gfx.render_state(ffi::BLEND_OPAQUE, ffi::DEPTH_OFF, ffi::CULL_NONE);
            let mut src = (scene_tex, self.t.sw, self.t.sh);
            for (i, &(t, bw, bh)) in self.t.bloom.iter().enumerate() {
                gfx.begin_pass(t, 0, [0.0; 4], 1.0);
                gfx.bind_texture(0, src.0, ffi::SAMPLER_LINEAR_CLAMP);
                let texel = [0.5 / src.1 as f32, 0.5 / src.2 as f32];
                if i == 0 {
                    self.fullscreen(gfx, self.progs.bright, bw, bh, &[[texel[0], texel[1], 1.6, inv_scale], [exposure, 0.0, 0.0, 0.0]]);
                } else {
                    self.fullscreen(gfx, self.progs.down, bw, bh, &[[texel[0], texel[1], 0.0, 0.0]]);
                }
                src = (gfx.target_texture(t), bw, bh);
            }
            gfx.render_state(ffi::BLEND_ADD, ffi::DEPTH_OFF, ffi::CULL_NONE);
            for pair in [(3usize, 2usize), (2, 1)] {
                let (Some(&(lo, lw, lh)), Some(&(hi, hw, hh))) = (self.t.bloom.get(pair.0), self.t.bloom.get(pair.1)) else { continue };
                gfx.begin_pass(hi, 0, [0.0; 4], 1.0);
                gfx.bind_texture(0, gfx.target_texture(lo), ffi::SAMPLER_LINEAR_CLAMP);
                self.fullscreen(gfx, self.progs.up, hw, hh, &[[0.5 / lw as f32, 0.5 / lh as f32, 0.8, 0.0]]);
            }
            bloom_tex = self.t.bloom.get(1).map_or(0, |b| gfx.target_texture(b.0));
        }
        gfx.render_state(ffi::BLEND_OPAQUE, ffi::DEPTH_OFF, ffi::CULL_NONE);
        let fxaa = self.t.ldr != 0;
        if fxaa {
            gfx.begin_pass(self.t.ldr, 0, [0.0; 4], 1.0);
        } else {
            gfx.begin_pass(0, ffi::CLEAR_COLOR, [0.0, 0.0, 0.0, 1.0], 1.0);
        }
        gfx.bind_texture(0, scene_tex, ffi::SAMPLER_LINEAR_CLAMP);
        gfx.bind_texture(1, bloom_tex, ffi::SAMPLER_LINEAR_CLAMP);
        let ps = [[0.0, 0.0, 0.06, inv_scale], [exposure, g.contrast, g.saturation, g.vignette], v4(g.lift, 0.0), v4(g.gain, 0.0)];
        let (ow, oh) = if fxaa { (self.t.sw, self.t.sh) } else { (self.t.w, self.t.h) };
        self.fullscreen(gfx, if bloom_tex != 0 { self.progs.finish_bloom } else { self.progs.finish }, ow, oh, &ps);
        gfx.bind_texture(1, 0, ffi::SAMPLER_LINEAR_CLAMP);
        if fxaa {
            gfx.begin_pass(0, ffi::CLEAR_COLOR, [0.0, 0.0, 0.0, 1.0], 1.0);
            gfx.bind_texture(0, gfx.target_texture(self.t.ldr), ffi::SAMPLER_LINEAR_CLAMP);
            self.fullscreen(gfx, self.progs.fxaa, self.t.w, self.t.h, &[[1.0 / self.t.sw as f32, 1.0 / self.t.sh as f32, 0.0, 0.0]]);
        }
        self.stats.draws += 2;
    }

    pub(crate) fn backend(&self) -> u32 {
        self.backend
    }
}
