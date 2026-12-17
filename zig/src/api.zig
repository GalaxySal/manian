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

pub const MAX_LIGHTS = 16;
pub const MAX_BONES_PER_DRAW = 64;

pub const VertexStatic = extern struct {
    pos: [3]f32,
    normal: [4]u8,
    color: [4]u8,
    uv: [2]f32,
    extra: [4]u8,
};

pub const VertexSkinned = extern struct {
    pos: [3]f32,
    normal: [4]u8,
    color: [4]u8,
    uv: [2]f32,
    extra: [4]u8,
    bones: [4]u8,
    weights: [4]u8,
};

pub const VertexUi = extern struct {
    pos: [2]f32,
    uv: [2]f32,
    color: [4]u8,
};

pub const Instance = extern struct {
    rows: [3][4]f32,
    tint: [4]u8,
    params: [4]u8,
};

pub const Bone = extern struct {
    rows: [3][4]f32,
};

pub const GfxConfig = extern struct {
    width: u32,
    height: u32,
    vsync: u32,
    msaa: u32,
    shadow_size: u32,
    quality: u32,
    render_scale: f32,
    flags: u32,
};

pub const GFX_FLAG_BLOOM: u32 = 1;
pub const GFX_FLAG_FXAA: u32 = 2;
pub const GFX_FLAG_SOFT_SHADOWS: u32 = 4;

pub const GfxInfo = extern struct {
    backend: u32,
    max_texture_size: u32,
    adapter: [128]u8,
};

pub const MeshDesc = extern struct {
    format: u32,
    vertex_count: u32,
    index_count: u32,
    index_size: u32,
    dynamic: u32,
    vertices: ?[*]const u8,
    indices: ?[*]const u8,
};

pub const TextureDesc = extern struct {
    width: u32,
    height: u32,
    format: u32,
    mip_count: u32,
    wrap: u32,
    filter: u32,
    data: ?[*]const u8,
    data_len: u32,
};

pub const MaterialDesc = extern struct {
    program: u32,
    blend: u32,
    cull: u32,
    depth_write: u32,
    textures: [4]u32,
    params0: [4]f32,
    params1: [4]f32,
};

pub const Light = extern struct {
    pos_radius: [4]f32,
    color: [4]f32,
};

pub const FrameConstants = extern struct {
    view: [16]f32,
    proj: [16]f32,
    view_proj: [16]f32,
    inv_view_proj: [16]f32,
    shadow_view_proj: [2][16]f32,
    camera_pos: [4]f32,
    sun_dir: [4]f32,
    sun_color: [4]f32,
    sky_zenith: [4]f32,
    sky_horizon: [4]f32,
    ambient_ground: [4]f32,
    fog: [4]f32,
    fog_params: [4]f32,
    weather: [4]f32,
    shadow_params: [4]f32,
    screen: [4]f32,
    misc: [4]f32,
    light_count: u32,
    pad: [3]u32,
    lights: [MAX_LIGHTS]Light,
};

pub const Draw = extern struct {
    mesh: u32,
    material: u32,
    first_index: u32,
    index_count: u32,
    instance_first: u32,
    instance_count: u32,
    bone_first: u32,
    bone_count: u32,
};

pub const GfxStats = extern struct {
    draw_calls: u32,
    triangles: u32,
    meshes: u32,
    textures: u32,
    gpu_memory_kb: u32,
    pad: [3]u32,
};

pub const WindowConfig = extern struct {
    width: u32,
    height: u32,
    fullscreen: u32,
    pad: u32,
    title: ?[*:0]const u8,
};

pub const Gamepad = extern struct {
    connected: u32,
    buttons: u32,
    pressed: u32,
    pad: u32,
    lx: f32,
    ly: f32,
    rx: f32,
    ry: f32,
    lt: f32,
    rt: f32,
};

pub const MOUSE_LEFT: u32 = 1;
pub const MOUSE_RIGHT: u32 = 2;
pub const MOUSE_MIDDLE: u32 = 4;
pub const MOUSE_X1: u32 = 8;
pub const MOUSE_X2: u32 = 16;

pub const Input = extern struct {
    keys_down: [256]u8,
    keys_pressed: [256]u8,
    mouse_dx: f32,
    mouse_dy: f32,
    wheel: f32,
    mouse_x: f32,
    mouse_y: f32,
    mouse_buttons: u32,
    mouse_pressed: u32,
    mouse_released: u32,
    text: [32]u32,
    text_len: u32,
    width: u32,
    height: u32,
    focused: u32,
    resized: u32,
    pad: [3]u32,
    gamepad: Gamepad,
};

pub const Glyph = extern struct {
    codepoint: u32,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
    xoff: i16,
    yoff: i16,
    advance: f32,
};

pub const FontDesc = extern struct {
    face: ?[*:0]const u8,
    pixel_height: u32,
    weight: u32,
    codepoints: ?[*]const u32,
    count: u32,
    atlas_w: u32,
    atlas_h: u32,
    atlas: ?[*]u8,
    glyphs: ?[*]Glyph,
    line_height: f32,
    ascent: f32,
};

comptime {
    if (@sizeOf(VertexStatic) != 32) @compileError("VertexStatic size");
    if (@sizeOf(VertexSkinned) != 40) @compileError("VertexSkinned size");
    if (@sizeOf(VertexUi) != 20) @compileError("VertexUi size");
    if (@sizeOf(Instance) != 56) @compileError("Instance size");
    if (@sizeOf(Bone) != 48) @compileError("Bone size");
    if (@sizeOf(Draw) != 32) @compileError("Draw size");
    if (@sizeOf(Light) != 32) @compileError("Light size");
    if (@sizeOf(FrameConstants) != 64 * 6 + 16 * 12 + 16 + 32 * MAX_LIGHTS) @compileError("FrameConstants size");
}
