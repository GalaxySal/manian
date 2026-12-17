use crate::core::math::{Vec3, Vec4};
use crate::ffi;
use std::ffi::c_void;

pub use ffi::{Bone, Draw, FrameConstants, Instance, Light, VertexSkinned, VertexStatic, VertexUi};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct MeshId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct TextureId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct MaterialId(pub u32);

impl MeshId {
    pub fn is_valid(self) -> bool {
        self.0 != 0
    }
}
impl TextureId {
    pub fn is_valid(self) -> bool {
        self.0 != 0
    }
}
impl MaterialId {
    pub fn is_valid(self) -> bool {
        self.0 != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Backend {
    #[default]
    Auto,
    D3D10,
    Gl33,
    D3D9,
}

impl Backend {
    pub fn code(self) -> u32 {
        match self {
            Backend::Auto => ffi::BACKEND_AUTO,
            Backend::D3D10 => ffi::BACKEND_D3D10,
            Backend::Gl33 => ffi::BACKEND_GL33,
            Backend::D3D9 => ffi::BACKEND_D3D9,
        }
    }
    pub fn from_code(c: u32) -> Backend {
        match c {
            ffi::BACKEND_D3D10 => Backend::D3D10,
            ffi::BACKEND_GL33 => Backend::Gl33,
            ffi::BACKEND_D3D9 => Backend::D3D9,
            _ => Backend::Auto,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Backend::Auto => "auto",
            Backend::D3D10 => "d3d10",
            Backend::Gl33 => "gl33",
            Backend::D3D9 => "d3d9",
        }
    }
    pub fn parse(s: &str) -> Option<Backend> {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Some(Backend::Auto),
            "d3d10" | "dx10" => Some(Backend::D3D10),
            "gl" | "gl33" | "opengl" => Some(Backend::Gl33),
            "d3d9" | "dx9" => Some(Backend::D3D9),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Shadow0,
    Shadow1,
    Opaque,
    Transparent,
    Ui,
}

impl Pass {
    fn code(self) -> u32 {
        match self {
            Pass::Shadow0 => ffi::PASS_SHADOW0,
            Pass::Shadow1 => ffi::PASS_SHADOW1,
            Pass::Opaque => ffi::PASS_OPAQUE,
            Pass::Transparent => ffi::PASS_TRANSPARENT,
            Pass::Ui => ffi::PASS_UI,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Program {
    Lit,
    Skinned,
    Terrain,
    Glass,
    Water,
    Foliage,
    Unlit,
    Ui,
}

impl Program {
    pub fn code(self) -> u32 {
        match self {
            Program::Lit => ffi::PROG_LIT,
            Program::Skinned => ffi::PROG_SKINNED,
            Program::Terrain => ffi::PROG_TERRAIN,
            Program::Glass => ffi::PROG_GLASS,
            Program::Water => ffi::PROG_WATER,
            Program::Foliage => ffi::PROG_FOLIAGE,
            Program::Unlit => ffi::PROG_UNLIT,
            Program::Ui => ffi::PROG_UI,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Blend {
    Opaque,
    Alpha,
    Add,
    Cutout,
}

impl Blend {
    pub fn code(self) -> u32 {
        match self {
            Blend::Opaque => ffi::BLEND_OPAQUE,
            Blend::Alpha => ffi::BLEND_ALPHA,
            Blend::Add => ffi::BLEND_ADD,
            Blend::Cutout => ffi::BLEND_CUTOUT,
        }
    }
    pub fn is_transparent(self) -> bool {
        matches!(self, Blend::Alpha | Blend::Add)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub program: Program,
    pub blend: Blend,
    pub double_sided: bool,
    pub depth_write: bool,
    pub textures: [TextureId; 4],
    pub params0: Vec4,
    pub params1: Vec4,
}

impl Material {
    pub fn new(program: Program) -> Material {
        Material {
            program,
            blend: Blend::Opaque,
            double_sided: false,
            depth_write: true,
            textures: [TextureId(0); 4],
            params0: Vec4 { x: 1.0, y: 1.0, z: 0.0, w: 0.0 },
            params1: Vec4::ZERO,
        }
    }
    pub fn with_texture(mut self, slot: usize, t: TextureId) -> Material {
        if let Some(s) = self.textures.get_mut(slot) {
            *s = t;
        }
        self
    }
    pub fn with_blend(mut self, b: Blend) -> Material {
        self.blend = b;
        if b.is_transparent() {
            self.depth_write = false;
        }
        self
    }
    fn desc(&self) -> ffi::MaterialDesc {
        ffi::MaterialDesc {
            program: self.program.code(),
            blend: self.blend.code(),
            cull: u32::from(self.double_sided),
            depth_write: u32::from(self.depth_write),
            textures: [self.textures[0].0, self.textures[1].0, self.textures[2].0, self.textures[3].0],
            params0: self.params0.to_array(),
            params1: self.params1.to_array(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureFormat {
    Rgba8,
    R8,
}

#[derive(Clone, Debug)]
pub struct TextureData {
    pub width: u32,
    pub height: u32,
    pub format: TextureFormat,
    pub mips: u32,
    pub clamp: bool,
    pub point_filter: bool,
    pub pixels: Vec<u8>,
}

impl TextureData {
    pub fn bytes_per_pixel(&self) -> usize {
        match self.format {
            TextureFormat::Rgba8 => 4,
            TextureFormat::R8 => 1,
        }
    }
    pub fn expected_len(&self) -> usize {
        let bpp = self.bytes_per_pixel();
        let (mut w, mut h, mut total) = (self.width.max(1) as usize, self.height.max(1) as usize, 0usize);
        for _ in 0..self.mips.max(1) {
            total += w * h * bpp;
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        total
    }
    pub fn rgba_with_mips(width: u32, height: u32, base: Vec<u8>, clamp: bool) -> TextureData {
        let mut pixels = base;
        let (mut w, mut h) = (width.max(1) as usize, height.max(1) as usize);
        let mut src_off = 0usize;
        let mut mips = 1u32;
        while w > 1 || h > 1 {
            let nw = (w / 2).max(1);
            let nh = (h / 2).max(1);
            let mut next = Vec::with_capacity(nw * nh * 4);
            for y in 0..nh {
                for x in 0..nw {
                    for c in 0..4 {
                        let mut sum = 0u32;
                        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                            let sx = (x * 2 + dx).min(w - 1);
                            let sy = (y * 2 + dy).min(h - 1);
                            sum += u32::from(pixels.get(src_off + (sy * w + sx) * 4 + c).copied().unwrap_or(0));
                        }
                        next.push((sum / 4) as u8);
                    }
                }
            }
            src_off += w * h * 4;
            pixels.extend_from_slice(&next);
            w = nw;
            h = nh;
            mips += 1;
        }
        TextureData { width, height, format: TextureFormat::Rgba8, mips, clamp, point_filter: false, pixels }
    }
}

pub enum Indices<'a> {
    U16(&'a [u16]),
    U32(&'a [u32]),
}

impl Indices<'_> {
    fn raw(&self) -> (*const u8, u32, u32) {
        match self {
            Indices::U16(s) => (s.as_ptr().cast(), s.len() as u32, 2),
            Indices::U32(s) => (s.as_ptr().cast(), s.len() as u32, 4),
        }
    }
}

pub trait Vertex: Copy {
    const FORMAT: u32;
}
impl Vertex for VertexStatic {
    const FORMAT: u32 = ffi::VF_STATIC;
}
impl Vertex for VertexSkinned {
    const FORMAT: u32 = ffi::VF_SKINNED;
}
impl Vertex for VertexUi {
    const FORMAT: u32 = ffi::VF_UI;
}

#[derive(Clone, Copy, Debug)]
pub struct GfxSettings {
    pub width: u32,
    pub height: u32,
    pub vsync: bool,
    pub msaa: u32,
    pub shadow_size: u32,
    pub quality: u32,
    pub render_scale: f32,
    pub bloom: bool,
    pub fxaa: bool,
    pub soft_shadows: bool,
}

impl GfxSettings {
    fn to_ffi(self) -> ffi::GfxConfig {
        let mut flags = 0;
        if self.bloom {
            flags |= ffi::GFX_FLAG_BLOOM;
        }
        if self.fxaa {
            flags |= ffi::GFX_FLAG_FXAA;
        }
        if self.soft_shadows {
            flags |= ffi::GFX_FLAG_SOFT_SHADOWS;
        }
        ffi::GfxConfig {
            width: self.width,
            height: self.height,
            vsync: u32::from(self.vsync),
            msaa: self.msaa,
            shadow_size: self.shadow_size,
            quality: self.quality,
            render_scale: self.render_scale.clamp(0.25, 2.0),
            flags,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub draw_calls: u32,
    pub triangles: u32,
    pub meshes: u32,
    pub textures: u32,
    pub gpu_memory_kb: u32,
}

pub struct Gfx {
    backend: Backend,
    adapter: String,
    max_texture_size: u32,
}

pub fn pack_normal(n: Vec3) -> [u8; 4] {
    let q = |v: f32| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0 + 0.5) as u8;
    [q(n.x), q(n.y), q(n.z), 0]
}

pub fn pack_unorm4(v: [f32; 4]) -> [u8; 4] {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    [q(v[0]), q(v[1]), q(v[2]), q(v[3])]
}

impl Gfx {
    pub fn init(hwnd: *mut c_void, backend: Backend, settings: GfxSettings) -> Result<Gfx, String> {
        let cfg = settings.to_ffi();
        let mut info = ffi::GfxInfo { backend: 0, max_texture_size: 0, adapter: [0; 128] };
        let r = unsafe { ffi::mn_gfx_init(hwnd, backend.code(), &cfg, &mut info) };
        if r != ffi::OK {
            return Err(format!("graphics init failed for {} ({r})", backend.name()));
        }
        let end = info.adapter.iter().position(|&b| b == 0).unwrap_or(info.adapter.len());
        let adapter = String::from_utf8_lossy(info.adapter.get(..end).unwrap_or(&[])).into_owned();
        Ok(Gfx { backend: Backend::from_code(info.backend), adapter, max_texture_size: info.max_texture_size })
    }
    pub fn backend(&self) -> Backend {
        self.backend
    }
    pub fn adapter(&self) -> &str {
        &self.adapter
    }
    pub fn max_texture_size(&self) -> u32 {
        self.max_texture_size
    }
    pub fn resize(&mut self, width: u32, height: u32) -> bool {
        unsafe { ffi::mn_gfx_resize(width, height) == ffi::OK }
    }
    pub fn apply_settings(&mut self, settings: GfxSettings) -> bool {
        let cfg = settings.to_ffi();
        unsafe { ffi::mn_gfx_set_config(&cfg) == ffi::OK }
    }
    pub fn create_mesh<V: Vertex>(&mut self, vertices: &[V], indices: Indices<'_>, dynamic: bool) -> MeshId {
        let (ip, ic, isz) = indices.raw();
        let desc = ffi::MeshDesc {
            format: V::FORMAT,
            vertex_count: vertices.len() as u32,
            index_count: ic,
            index_size: isz,
            dynamic: u32::from(dynamic),
            vertices: vertices.as_ptr().cast(),
            indices: ip,
        };
        MeshId(unsafe { ffi::mn_gfx_mesh_create(&desc) })
    }
    pub fn update_mesh<V: Vertex>(&mut self, id: MeshId, vertices: &[V], indices: Indices<'_>) -> bool {
        let (ip, ic, isz) = indices.raw();
        let desc = ffi::MeshDesc {
            format: V::FORMAT,
            vertex_count: vertices.len() as u32,
            index_count: ic,
            index_size: isz,
            dynamic: 1,
            vertices: vertices.as_ptr().cast(),
            indices: ip,
        };
        unsafe { ffi::mn_gfx_mesh_update(id.0, &desc) == ffi::OK }
    }
    pub fn destroy_mesh(&mut self, id: MeshId) {
        if id.is_valid() {
            unsafe { ffi::mn_gfx_mesh_destroy(id.0) }
        }
    }
    fn texture_desc(t: &TextureData) -> ffi::TextureDesc {
        let len = t.expected_len().min(t.pixels.len());
        ffi::TextureDesc {
            width: t.width,
            height: t.height,
            format: match t.format {
                TextureFormat::Rgba8 => ffi::TF_RGBA8,
                TextureFormat::R8 => ffi::TF_R8,
            },
            mip_count: if t.pixels.len() >= t.expected_len() { t.mips.max(1) } else { 1 },
            wrap: u32::from(t.clamp),
            filter: u32::from(t.point_filter),
            data: t.pixels.as_ptr(),
            data_len: len as u32,
        }
    }
    pub fn create_texture(&mut self, t: &TextureData) -> TextureId {
        let desc = Self::texture_desc(t);
        TextureId(unsafe { ffi::mn_gfx_texture_create(&desc) })
    }
    pub fn update_texture(&mut self, id: TextureId, t: &TextureData) -> bool {
        let desc = Self::texture_desc(t);
        unsafe { ffi::mn_gfx_texture_update(id.0, &desc) == ffi::OK }
    }
    pub fn destroy_texture(&mut self, id: TextureId) {
        if id.is_valid() {
            unsafe { ffi::mn_gfx_texture_destroy(id.0) }
        }
    }
    pub fn create_material(&mut self, m: &Material) -> MaterialId {
        let d = m.desc();
        MaterialId(unsafe { ffi::mn_gfx_material_create(&d) })
    }
    pub fn update_material(&mut self, id: MaterialId, m: &Material) -> bool {
        let d = m.desc();
        unsafe { ffi::mn_gfx_material_update(id.0, &d) == ffi::OK }
    }
    pub fn destroy_material(&mut self, id: MaterialId) {
        if id.is_valid() {
            unsafe { ffi::mn_gfx_material_destroy(id.0) }
        }
    }
    pub fn begin_frame(&mut self, fc: &FrameConstants) -> bool {
        unsafe { ffi::mn_gfx_begin_frame(fc) == ffi::OK }
    }
    pub fn set_instances(&mut self, data: &[Instance]) -> bool {
        unsafe { ffi::mn_gfx_set_instances(data.as_ptr(), data.len() as u32) == ffi::OK }
    }
    pub fn set_bones(&mut self, data: &[Bone]) -> bool {
        unsafe { ffi::mn_gfx_set_bones(data.as_ptr(), data.len() as u32) == ffi::OK }
    }
    pub fn begin_pass(&mut self, pass: Pass) -> bool {
        unsafe { ffi::mn_gfx_begin_pass(pass.code()) == ffi::OK }
    }
    pub fn draw(&mut self, draws: &[Draw]) -> bool {
        if draws.is_empty() {
            return true;
        }
        unsafe { ffi::mn_gfx_draw(draws.as_ptr(), draws.len() as u32) == ffi::OK }
    }
    pub fn capture(&mut self, width: u32, height: u32) -> Option<(u32, u32, Vec<u8>)> {
        let cap = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        let mut buf = vec![0u8; cap];
        let (mut w, mut h) = (0u32, 0u32);
        let r = unsafe { ffi::mn_gfx_capture(buf.as_mut_ptr(), cap as u32, &mut w, &mut h) };
        if r != ffi::OK || w == 0 || h == 0 {
            return None;
        }
        buf.truncate((w as usize) * (h as usize) * 4);
        Some((w, h, buf))
    }
    pub fn end_frame(&mut self) -> bool {
        unsafe { ffi::mn_gfx_end_frame() == ffi::OK }
    }
    pub fn stats(&self) -> Stats {
        let mut s = ffi::GfxStats::default();
        unsafe { ffi::mn_gfx_stats(&mut s) };
        Stats { draw_calls: s.draw_calls, triangles: s.triangles, meshes: s.meshes, textures: s.textures, gpu_memory_kb: s.gpu_memory_kb }
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        unsafe { ffi::mn_gfx_shutdown() }
    }
}
