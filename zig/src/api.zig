pub const OK: i32 = 0;
pub const ERR_FAILED: i32 = -1;
pub const ERR_UNSUPPORTED: i32 = -2;
pub const ERR_BAD_ARG: i32 = -3;
pub const ERR_DEVICE_LOST: i32 = -4;

pub const WINDOW_WINDOWED: u32 = 0;
pub const WINDOW_BORDERLESS: u32 = 1;

pub const WindowDesc = extern struct {
    width: u32,
    height: u32,
    mode: u32,
    title: [*]const u16,
    title_len: u32,
};

pub const EV_CLOSE: u32 = 1;
pub const EV_RESIZE: u32 = 2;
pub const EV_KEY_DOWN: u32 = 3;
pub const EV_KEY_UP: u32 = 4;
pub const EV_CHAR: u32 = 5;
pub const EV_MOUSE_DELTA: u32 = 6;
pub const EV_MOUSE_BUTTON: u32 = 7;
pub const EV_WHEEL: u32 = 8;
pub const EV_FOCUS: u32 = 9;
pub const EV_CURSOR: u32 = 10;

pub const Event = extern struct {
    kind: u32,
    a: i32,
    b: i32,
    c: i32,
};

pub const CURSOR_NORMAL: u32 = 0;
pub const CURSOR_CAPTURED: u32 = 1;

pub const Gamepad = extern struct {
    connected: u32,
    buttons: u32,
    lt: f32,
    rt: f32,
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
};

pub const AudioInfo = extern struct {
    sample_rate: u32,
    channels: u32,
    period_frames: u32,
};

pub const AudioCallback = *const fn (user: ?*anyopaque, out: [*]f32, frames: u32, channels: u32) callconv(.c) void;

pub const FontMetrics = extern struct {
    ascent: i32,
    descent: i32,
    line_gap: i32,
};

pub const Glyph = extern struct {
    width: u32,
    height: u32,
    bearing_x: i32,
    bearing_y: i32,
    advance: i32,
};

pub const BACKEND_AUTO: u32 = 0;
pub const BACKEND_D3D10: u32 = 1;
pub const BACKEND_GL33: u32 = 2;
pub const BACKEND_D3D9: u32 = 3;

pub const GfxDesc = extern struct {
    width: u32,
    height: u32,
    vsync: u32,
};

pub const Caps = extern struct {
    backend: u32,
    max_texture: u32,
    float_targets: u32,
    instancing: u32,
    vram_mb: u32,
    adapter: [128]u8,
};

pub const BUF_VERTEX: u32 = 0;
pub const BUF_INDEX16: u32 = 1;
pub const BUF_INDEX32: u32 = 2;

pub const FMT_RGBA8: u32 = 0;
pub const FMT_R8: u32 = 1;
pub const FMT_RGBA16F: u32 = 2;
pub const FMT_R32F: u32 = 3;

pub const LAYOUT_STATIC: u32 = 0;
pub const LAYOUT_STATIC_INST: u32 = 1;
pub const LAYOUT_SKIN: u32 = 2;
pub const LAYOUT_UI: u32 = 3;

pub const SAMPLER_LINEAR_WRAP: u32 = 0;
pub const SAMPLER_LINEAR_CLAMP: u32 = 1;
pub const SAMPLER_POINT_CLAMP: u32 = 2;
pub const SAMPLER_ANISO_WRAP: u32 = 3;

pub const BLEND_OPAQUE: u32 = 0;
pub const BLEND_ALPHA: u32 = 1;
pub const BLEND_ADD: u32 = 2;
pub const BLEND_PREMUL: u32 = 3;

pub const DEPTH_WRITE: u32 = 0;
pub const DEPTH_TEST: u32 = 1;
pub const DEPTH_OFF: u32 = 2;

pub const CULL_BACK: u32 = 0;
pub const CULL_NONE: u32 = 1;
pub const CULL_FRONT: u32 = 2;

pub const STAGE_VS: u32 = 0;
pub const STAGE_PS: u32 = 1;

pub const CLEAR_COLOR: u32 = 1;
pub const CLEAR_DEPTH: u32 = 2;

pub const MAX_VS_CONSTS: u32 = 224;
pub const MAX_PS_CONSTS: u32 = 64;
pub const MAX_TEXTURE_SLOTS: u32 = 8;

pub const Draw = extern struct {
    vertex_buffer: u32,
    index_buffer: u32,
    instance_buffer: u32,
    first_index: u32,
    index_count: u32,
    base_vertex: i32,
    instance_count: u32,
    instance_offset: u32,
};
