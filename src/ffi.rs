#![allow(dead_code)]

use std::ffi::{c_char, c_void};

pub const OK: u32 = 0;
pub const ERR_FAIL: u32 = 1;
pub const ERR_UNSUPPORTED: u32 = 2;
pub const ERR_ARG: u32 = 3;
pub const ERR_OOM: u32 = 4;

pub const BACKEND_AUTO: u32 = 0;
pub const BACKEND_D3D10: u32 = 1;
pub const BACKEND_GL33: u32 = 2;
pub const BACKEND_D3D9: u32 = 3;

pub const VF_STATIC: u32 = 1;
pub const VF_SKINNED: u32 = 2;
pub const VF_UI: u32 = 3;

pub const TF_RGBA8: u32 = 1;
pub const TF_R8: u32 = 2;

pub const PROG_LIT: u32 = 1;
pub const PROG_SKINNED: u32 = 2;
pub const PROG_TERRAIN: u32 = 3;
pub const PROG_GLASS: u32 = 4;
pub const PROG_WATER: u32 = 5;
pub const PROG_FOLIAGE: u32 = 6;
pub const PROG_UNLIT: u32 = 7;
pub const PROG_UI: u32 = 8;

pub const BLEND_OPAQUE: u32 = 0;
pub const BLEND_ALPHA: u32 = 1;
pub const BLEND_ADD: u32 = 2;
pub const BLEND_CUTOUT: u32 = 3;

pub const PASS_SHADOW0: u32 = 0;
pub const PASS_SHADOW1: u32 = 1;
pub const PASS_OPAQUE: u32 = 2;
pub const PASS_TRANSPARENT: u32 = 3;
pub const PASS_UI: u32 = 4;

pub const MAX_LIGHTS: usize = 16;
pub const MAX_BONES_PER_DRAW: usize = 64;

pub const GFX_FLAG_BLOOM: u32 = 1;
pub const GFX_FLAG_FXAA: u32 = 2;
pub const GFX_FLAG_SOFT_SHADOWS: u32 = 4;

pub const MOUSE_LEFT: u32 = 1;
pub const MOUSE_RIGHT: u32 = 2;
pub const MOUSE_MIDDLE: u32 = 4;
pub const MOUSE_X1: u32 = 8;
pub const MOUSE_X2: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VertexStatic {
    pub pos: [f32; 3],
    pub normal: [u8; 4],
    pub color: [u8; 4],
    pub uv: [f32; 2],
    pub extra: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VertexSkinned {
    pub pos: [f32; 3],
    pub normal: [u8; 4],
    pub color: [u8; 4],
    pub uv: [f32; 2],
    pub extra: [u8; 4],
    pub bones: [u8; 4],
    pub weights: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VertexUi {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Instance {
    pub rows: [[f32; 4]; 3],
    pub tint: [u8; 4],
    pub params: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bone {
    pub rows: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GfxConfig {
    pub width: u32,
    pub height: u32,
    pub vsync: u32,
    pub msaa: u32,
    pub shadow_size: u32,
    pub quality: u32,
    pub render_scale: f32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GfxInfo {
    pub backend: u32,
    pub max_texture_size: u32,
    pub adapter: [u8; 128],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MeshDesc {
    pub format: u32,
    pub vertex_count: u32,
    pub index_count: u32,
    pub index_size: u32,
    pub dynamic: u32,
    pub vertices: *const u8,
    pub indices: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TextureDesc {
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub mip_count: u32,
    pub wrap: u32,
    pub filter: u32,
    pub data: *const u8,
    pub data_len: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MaterialDesc {
    pub program: u32,
    pub blend: u32,
    pub cull: u32,
    pub depth_write: u32,
    pub textures: [u32; 4],
    pub params0: [f32; 4],
    pub params1: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Light {
    pub pos_radius: [f32; 4],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameConstants {
    pub view: [f32; 16],
    pub proj: [f32; 16],
    pub view_proj: [f32; 16],
    pub inv_view_proj: [f32; 16],
    pub shadow_view_proj: [[f32; 16]; 2],
    pub camera_pos: [f32; 4],
    pub sun_dir: [f32; 4],
    pub sun_color: [f32; 4],
    pub sky_zenith: [f32; 4],
    pub sky_horizon: [f32; 4],
    pub ambient_ground: [f32; 4],
    pub fog: [f32; 4],
    pub fog_params: [f32; 4],
    pub weather: [f32; 4],
    pub shadow_params: [f32; 4],
    pub screen: [f32; 4],
    pub misc: [f32; 4],
    pub light_count: u32,
    pub pad: [u32; 3],
    pub lights: [Light; MAX_LIGHTS],
}

impl Default for FrameConstants {
    fn default() -> Self {
        FrameConstants {
            view: [0.0; 16],
            proj: [0.0; 16],
            view_proj: [0.0; 16],
            inv_view_proj: [0.0; 16],
            shadow_view_proj: [[0.0; 16]; 2],
            camera_pos: [0.0; 4],
            sun_dir: [0.0; 4],
            sun_color: [0.0; 4],
            sky_zenith: [0.0; 4],
            sky_horizon: [0.0; 4],
            ambient_ground: [0.0; 4],
            fog: [0.0; 4],
            fog_params: [0.0; 4],
            weather: [0.0; 4],
            shadow_params: [0.0; 4],
            screen: [0.0; 4],
            misc: [0.0; 4],
            light_count: 0,
            pad: [0; 3],
            lights: [Light::default(); MAX_LIGHTS],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Draw {
    pub mesh: u32,
    pub material: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub instance_first: u32,
    pub instance_count: u32,
    pub bone_first: u32,
    pub bone_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GfxStats {
    pub draw_calls: u32,
    pub triangles: u32,
    pub meshes: u32,
    pub textures: u32,
    pub gpu_memory_kb: u32,
    pub pad: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WindowConfig {
    pub width: u32,
    pub height: u32,
    pub fullscreen: u32,
    pub pad: u32,
    pub title: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Gamepad {
    pub connected: u32,
    pub buttons: u32,
    pub pressed: u32,
    pub pad: u32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub lt: f32,
    pub rt: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Input {
    pub keys_down: [u8; 256],
    pub keys_pressed: [u8; 256],
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub wheel: f32,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub mouse_buttons: u32,
    pub mouse_pressed: u32,
    pub mouse_released: u32,
    pub text: [u32; 32],
    pub text_len: u32,
    pub width: u32,
    pub height: u32,
    pub focused: u32,
    pub resized: u32,
    pub pad: [u32; 3],
    pub gamepad: Gamepad,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            keys_down: [0; 256],
            keys_pressed: [0; 256],
            mouse_dx: 0.0,
            mouse_dy: 0.0,
            wheel: 0.0,
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_buttons: 0,
            mouse_pressed: 0,
            mouse_released: 0,
            text: [0; 32],
            text_len: 0,
            width: 0,
            height: 0,
            focused: 0,
            resized: 0,
            pad: [0; 3],
            gamepad: Gamepad::default(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Glyph {
    pub codepoint: u32,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub xoff: i16,
    pub yoff: i16,
    pub advance: f32,
}

#[repr(C)]
pub struct FontDesc {
    pub face: *const c_char,
    pub pixel_height: u32,
    pub weight: u32,
    pub codepoints: *const u32,
    pub count: u32,
    pub atlas_w: u32,
    pub atlas_h: u32,
    pub atlas: *mut u8,
    pub glyphs: *mut Glyph,
    pub line_height: f32,
    pub ascent: f32,
}

unsafe extern "C" {
    pub fn mn_platform_init(cfg: *const WindowConfig) -> u32;
    pub fn mn_platform_shutdown();
    pub fn mn_platform_window() -> *mut c_void;
    pub fn mn_platform_poll(out: *mut Input) -> u32;
    pub fn mn_platform_time() -> f64;
    pub fn mn_platform_sleep_ms(ms: u32);
    pub fn mn_platform_set_mouse_capture(on: u32);
    pub fn mn_platform_set_fullscreen(on: u32) -> u32;
    pub fn mn_platform_set_title(title: *const c_char);
    pub fn mn_platform_message(text: *const c_char);
    pub fn mn_gamepad_rumble(low: f32, high: f32);

    pub fn mn_audio_open(sample_rate: u32, channels: u32) -> u32;
    pub fn mn_audio_write(samples: *const f32, frames: u32) -> u32;
    pub fn mn_audio_buffered() -> u32;
    pub fn mn_audio_close();

    pub fn mn_font_rasterize(desc: *mut FontDesc) -> u32;

    pub fn mn_dll_open(path: *const c_char) -> u64;
    pub fn mn_dll_symbol(handle: u64, name: *const c_char) -> *const c_void;
    pub fn mn_dll_close(handle: u64);

    pub fn mn_gfx_init(hwnd: *mut c_void, backend: u32, cfg: *const GfxConfig, info: *mut GfxInfo) -> u32;
    pub fn mn_gfx_shutdown();
    pub fn mn_gfx_backend() -> u32;
    pub fn mn_gfx_resize(width: u32, height: u32) -> u32;
    pub fn mn_gfx_set_config(cfg: *const GfxConfig) -> u32;
    pub fn mn_gfx_mesh_create(desc: *const MeshDesc) -> u32;
    pub fn mn_gfx_mesh_update(handle: u32, desc: *const MeshDesc) -> u32;
    pub fn mn_gfx_mesh_destroy(handle: u32);
    pub fn mn_gfx_texture_create(desc: *const TextureDesc) -> u32;
    pub fn mn_gfx_texture_update(handle: u32, desc: *const TextureDesc) -> u32;
    pub fn mn_gfx_texture_destroy(handle: u32);
    pub fn mn_gfx_material_create(desc: *const MaterialDesc) -> u32;
    pub fn mn_gfx_material_update(handle: u32, desc: *const MaterialDesc) -> u32;
    pub fn mn_gfx_material_destroy(handle: u32);
    pub fn mn_gfx_begin_frame(fc: *const FrameConstants) -> u32;
    pub fn mn_gfx_set_instances(data: *const Instance, count: u32) -> u32;
    pub fn mn_gfx_set_bones(data: *const Bone, count: u32) -> u32;
    pub fn mn_gfx_begin_pass(pass: u32) -> u32;
    pub fn mn_gfx_draw(draws: *const Draw, count: u32) -> u32;
    pub fn mn_gfx_capture(out: *mut u8, cap: u32, width: *mut u32, height: *mut u32) -> u32;
    pub fn mn_gfx_end_frame() -> u32;
    pub fn mn_gfx_stats(out: *mut GfxStats);
}

const _: () = {
    assert!(std::mem::size_of::<VertexStatic>() == 32);
    assert!(std::mem::size_of::<VertexSkinned>() == 40);
    assert!(std::mem::size_of::<VertexUi>() == 20);
    assert!(std::mem::size_of::<Instance>() == 56);
    assert!(std::mem::size_of::<Bone>() == 48);
    assert!(std::mem::size_of::<Draw>() == 32);
    assert!(std::mem::size_of::<Light>() == 32);
    assert!(std::mem::size_of::<FrameConstants>() == 4 * 16 * 6 + 16 * 12 + 16 + 32 * MAX_LIGHTS);
};
