const api = @import("api.zig");
const w = @import("win.zig");
const window = @import("platform/window.zig");
const gamepad = @import("platform/gamepad.zig");
const audio = @import("platform/audio.zig");
const font = @import("platform/font.zig");
const dll = @import("platform/dll.zig");
const gfx = @import("gfx/gfx.zig");

export fn mn_platform_init(cfg: ?*const api.WindowConfig) callconv(.c) u32 {
    const c = cfg orelse return api.ERR_ARG;
    return window.init(c);
}

export fn mn_platform_shutdown() callconv(.c) void {
    gamepad.rumble(0, 0);
    audio.close();
    window.shutdown();
}

export fn mn_platform_window() callconv(.c) ?*anyopaque {
    return @ptrCast(window.hwnd());
}

export fn mn_platform_poll(out: ?*api.Input) callconv(.c) u32 {
    const o = out orelse return 0;
    const alive = window.poll(o);
    gamepad.poll(&o.gamepad);
    return @intFromBool(alive);
}

export fn mn_platform_time() callconv(.c) f64 {
    return window.time();
}

export fn mn_platform_sleep_ms(ms: u32) callconv(.c) void {
    w.Sleep(ms);
}

export fn mn_platform_set_mouse_capture(on: u32) callconv(.c) void {
    window.setMouseCapture(on != 0);
}

export fn mn_platform_set_fullscreen(on: u32) callconv(.c) u32 {
    return window.setFullscreen(on != 0);
}

export fn mn_platform_set_title(title: ?[*:0]const u8) callconv(.c) void {
    if (title) |t| window.setTitle(t);
}

export fn mn_platform_message(text: ?[*:0]const u8) callconv(.c) void {
    if (text) |t| window.messageBox(t);
}

export fn mn_gamepad_rumble(low: f32, high: f32) callconv(.c) void {
    gamepad.rumble(low, high);
}

export fn mn_audio_open(sample_rate: u32, channels: u32) callconv(.c) u32 {
    return audio.open(sample_rate, channels);
}

export fn mn_audio_write(samples: ?[*]const f32, frames: u32) callconv(.c) u32 {
    const p = samples orelse return 0;
    return audio.write(p, frames);
}

export fn mn_audio_buffered() callconv(.c) u32 {
    return audio.buffered();
}

export fn mn_audio_close() callconv(.c) void {
    audio.close();
}

export fn mn_font_rasterize(desc: ?*api.FontDesc) callconv(.c) u32 {
    const d = desc orelse return api.ERR_ARG;
    return font.rasterize(d);
}

export fn mn_dll_open(path: ?[*:0]const u8) callconv(.c) u64 {
    const p = path orelse return 0;
    return dll.open(p);
}

export fn mn_dll_symbol(handle: u64, name: ?[*:0]const u8) callconv(.c) ?*const anyopaque {
    const n = name orelse return null;
    return dll.symbol(handle, n);
}

export fn mn_dll_close(handle: u64) callconv(.c) void {
    dll.close(handle);
}

export fn mn_gfx_init(hwnd: ?*anyopaque, backend: u32, cfg: ?*const api.GfxConfig, info: ?*api.GfxInfo) callconv(.c) u32 {
    const h: w.HWND = @ptrCast(hwnd orelse return api.ERR_ARG);
    const c = cfg orelse return api.ERR_ARG;
    const i = info orelse return api.ERR_ARG;
    return gfx.init(h, backend, c, i);
}

export fn mn_gfx_shutdown() callconv(.c) void {
    gfx.shutdown();
}

export fn mn_gfx_backend() callconv(.c) u32 {
    return gfx.activeBackend();
}

export fn mn_gfx_resize(width: u32, height: u32) callconv(.c) u32 {
    return gfx.resize(width, height);
}

export fn mn_gfx_set_config(cfg: ?*const api.GfxConfig) callconv(.c) u32 {
    const c = cfg orelse return api.ERR_ARG;
    return gfx.setConfig(c);
}

export fn mn_gfx_mesh_create(desc: ?*const api.MeshDesc) callconv(.c) u32 {
    const d = desc orelse return 0;
    return gfx.meshCreate(d);
}

export fn mn_gfx_mesh_update(handle: u32, desc: ?*const api.MeshDesc) callconv(.c) u32 {
    const d = desc orelse return api.ERR_ARG;
    return gfx.meshUpdate(handle, d);
}

export fn mn_gfx_mesh_destroy(handle: u32) callconv(.c) void {
    gfx.meshDestroy(handle);
}

export fn mn_gfx_texture_create(desc: ?*const api.TextureDesc) callconv(.c) u32 {
    const d = desc orelse return 0;
    return gfx.textureCreate(d);
}

export fn mn_gfx_texture_update(handle: u32, desc: ?*const api.TextureDesc) callconv(.c) u32 {
    const d = desc orelse return api.ERR_ARG;
    return gfx.textureUpdate(handle, d);
}

export fn mn_gfx_texture_destroy(handle: u32) callconv(.c) void {
    gfx.textureDestroy(handle);
}

export fn mn_gfx_material_create(desc: ?*const api.MaterialDesc) callconv(.c) u32 {
    const d = desc orelse return 0;
    return gfx.materialCreate(d);
}

export fn mn_gfx_material_update(handle: u32, desc: ?*const api.MaterialDesc) callconv(.c) u32 {
    const d = desc orelse return api.ERR_ARG;
    return gfx.materialUpdate(handle, d);
}

export fn mn_gfx_material_destroy(handle: u32) callconv(.c) void {
    gfx.materialDestroy(handle);
}

export fn mn_gfx_begin_frame(fc: ?*const api.FrameConstants) callconv(.c) u32 {
    const f = fc orelse return api.ERR_ARG;
    return gfx.beginFrame(f);
}

export fn mn_gfx_set_instances(data: ?[*]const api.Instance, count: u32) callconv(.c) u32 {
    const d = data orelse return if (count == 0) api.OK else api.ERR_ARG;
    return gfx.setInstances(d, count);
}

export fn mn_gfx_set_bones(data: ?[*]const api.Bone, count: u32) callconv(.c) u32 {
    const d = data orelse return if (count == 0) api.OK else api.ERR_ARG;
    return gfx.setBones(d, count);
}

export fn mn_gfx_begin_pass(pass: u32) callconv(.c) u32 {
    return gfx.beginPass(pass);
}

export fn mn_gfx_draw(draws: ?[*]const api.Draw, count: u32) callconv(.c) u32 {
    const d = draws orelse return if (count == 0) api.OK else api.ERR_ARG;
    return gfx.draw(d, count);
}

export fn mn_gfx_capture(out: ?[*]u8, cap: u32, width: ?*u32, height: ?*u32) callconv(.c) u32 {
    const o = out orelse return api.ERR_ARG;
    const pw = width orelse return api.ERR_ARG;
    const ph = height orelse return api.ERR_ARG;
    return gfx.capture(o, cap, pw, ph);
}

export fn mn_gfx_end_frame() callconv(.c) u32 {
    return gfx.endFrame();
}

export fn mn_gfx_stats(out: ?*api.GfxStats) callconv(.c) void {
    if (out) |o| gfx.stats(o);
}
