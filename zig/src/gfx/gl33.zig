const api = @import("../api.zig");
const w = @import("../win.zig");

pub fn init(hwnd: w.HWND, cfg: *const api.GfxConfig, info: *api.GfxInfo) u32 {
    _ = hwnd;
    _ = cfg;
    _ = info;
    return api.ERR_UNSUPPORTED;
}
pub fn shutdown() void {}
pub fn resize(width: u32, height: u32) u32 {
    _ = width;
    _ = height;
    return api.ERR_UNSUPPORTED;
}
pub fn setConfig(cfg: *const api.GfxConfig) u32 {
    _ = cfg;
    return api.ERR_UNSUPPORTED;
}
pub fn meshCreate(desc: *const api.MeshDesc) u32 {
    _ = desc;
    return 0;
}
pub fn meshUpdate(handle: u32, desc: *const api.MeshDesc) u32 {
    _ = handle;
    _ = desc;
    return api.ERR_UNSUPPORTED;
}
pub fn meshDestroy(handle: u32) void {
    _ = handle;
}
pub fn textureCreate(desc: *const api.TextureDesc) u32 {
    _ = desc;
    return 0;
}
pub fn textureUpdate(handle: u32, desc: *const api.TextureDesc) u32 {
    _ = handle;
    _ = desc;
    return api.ERR_UNSUPPORTED;
}
pub fn textureDestroy(handle: u32) void {
    _ = handle;
}
pub fn materialCreate(desc: *const api.MaterialDesc) u32 {
    _ = desc;
    return 0;
}
pub fn materialUpdate(handle: u32, desc: *const api.MaterialDesc) u32 {
    _ = handle;
    _ = desc;
    return api.ERR_UNSUPPORTED;
}
pub fn materialDestroy(handle: u32) void {
    _ = handle;
}
pub fn beginFrame(fc: *const api.FrameConstants) u32 {
    _ = fc;
    return api.ERR_UNSUPPORTED;
}
pub fn setInstances(data: [*]const api.Instance, count: u32) u32 {
    _ = data;
    _ = count;
    return api.ERR_UNSUPPORTED;
}
pub fn setBones(data: [*]const api.Bone, count: u32) u32 {
    _ = data;
    _ = count;
    return api.ERR_UNSUPPORTED;
}
pub fn beginPass(pass: u32) u32 {
    _ = pass;
    return api.ERR_UNSUPPORTED;
}
pub fn draw(draws: [*]const api.Draw, count: u32) u32 {
    _ = draws;
    _ = count;
    return api.ERR_UNSUPPORTED;
}
pub fn capture(out: [*]u8, cap: u32, width: *u32, height: *u32) u32 {
    _ = out;
    _ = cap;
    width.* = 0;
    height.* = 0;
    return api.ERR_UNSUPPORTED;
}
pub fn endFrame() u32 {
    return api.ERR_UNSUPPORTED;
}
pub fn stats(out: *api.GfxStats) void {
    out.* = .{ .draw_calls = 0, .triangles = 0, .meshes = 0, .textures = 0, .gpu_memory_kb = 0, .pad = @splat(0) };
}
