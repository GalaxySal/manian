const w = @import("win.zig");
const api = @import("api.zig");
const platform = @import("platform.zig");
const audio = @import("audio.zig");
const gl = @import("gl33.zig");
const d10 = @import("d3d10.zig");
const d9 = @import("d3d9.zig");
const hlsl = @import("hlsl.zig");

var backend: ?*const api.Backend = null;
var backend_id: u32 = 0;

export fn mn_open(cw: i32, ch: i32, full: u32) callconv(.c) u32 {
    return @intFromBool(platform.open(cw, ch, full != 0));
}
export fn mn_mode(cw: i32, ch: i32, full: u32) callconv(.c) void {
    platform.setMode(cw, ch, full != 0);
}
export fn mn_size(out: *[2]u32) callconv(.c) void {
    out.* = .{ platform.width, platform.height };
}
export fn mn_poll(out: [*]platform.Event, cap: u32) callconv(.c) u32 {
    return @truncate(platform.poll(out, cap));
}
export fn mn_capture(on: u32) callconv(.c) void {
    platform.setCaptured(on != 0);
}
export fn mn_gamepad(out: *platform.Pad) callconv(.c) u32 {
    return @intFromBool(platform.gamepad(out));
}
export fn mn_audio_open(cb: audio.Fill) callconv(.c) u32 {
    return @intFromBool(audio.open(cb));
}
export fn mn_audio_close() callconv(.c) void {
    audio.close();
}
export fn mn_font_add(bytes: [*]const u8, len: u32) callconv(.c) void {
    platform.fontAdd(bytes, len);
}
export fn mn_font_open(face: [*:0]const u16, px: i32, weight: i32, ascent: *i32, line: *i32) callconv(.c) u32 {
    return platform.fontOpen(face, px, weight, ascent, line);
}
export fn mn_font_glyph(font: u32, code: u32, out: *platform.Glyph, pixels: [*]u8, cap: u32) callconv(.c) u32 {
    return @intFromBool(platform.fontGlyph(font, code, out, pixels, cap));
}

export fn mn_gfx_init(pref: u32) callconv(.c) u32 {
    const h = platform.hwnd orelse return 0;
    hlsl.load();
    const all = [3]*const api.Backend{ &d10.backend, &gl.backend, &d9.backend };
    if (pref >= 1 and pref <= 3) return start(all[pref - 1], pref, h);
    for (all, 1..) |b, i| {
        const got = start(b, @truncate(i), h);
        if (got != 0) return got;
    }
    return 0;
}
fn start(b: *const api.Backend, id: u32, h: *anyopaque) u32 {
    if (!b.init(h, platform.width, platform.height)) {
        b.shutdown();
        return 0;
    }
    backend = b;
    backend_id = id;
    return id;
}
export fn mn_gfx_shutdown() callconv(.c) void {
    if (backend) |b| b.shutdown();
    backend = null;
    _ = w.DestroyWindow(platform.hwnd);
}
export fn mn_error(out: [*]u8, cap: u32) callconv(.c) u32 {
    const n = @min(api.err_len, cap);
    @memcpy(out[0..n], api.err_text[0..n]);
    return @truncate(n);
}
export fn mn_resize(rw: u32, rh: u32) callconv(.c) u32 {
    const b = backend orelse return 0;
    return @intFromBool(b.resize(rw, rh));
}
export fn mn_buffer(kind: u32, size: u32, data: ?[*]const u8, dynamic: u32) callconv(.c) u32 {
    const b = backend orelse return 0;
    return if (size == 0) 0 else b.bufferCreate(kind, size, data, dynamic != 0);
}
export fn mn_buffer_update(h: u32, off: u32, data: [*]const u8, size: u32) callconv(.c) void {
    if (backend) |b| if (size > 0) b.bufferUpdate(h, off, data, size);
}
export fn mn_buffer_free(h: u32) callconv(.c) void {
    if (backend) |b| b.bufferDestroy(h);
}
export fn mn_texture(tw: u32, th: u32, format: u32, mips: u32, data: ?[*]const u8) callconv(.c) u32 {
    const b = backend orelse return 0;
    return b.textureCreate(tw, th, format, mips, data);
}
export fn mn_texture_update(h: u32, x: u32, y: u32, tw: u32, th: u32, data: [*]const u8) callconv(.c) void {
    if (backend) |b| if (tw > 0 and th > 0) b.textureUpdate(h, x, y, tw, th, data);
}
export fn mn_texture_free(h: u32) callconv(.c) void {
    if (backend) |b| b.textureDestroy(h);
}
export fn mn_target(tw: u32, th: u32, format: u32) callconv(.c) u32 {
    const b = backend orelse return 0;
    return b.targetCreate(tw, th, format);
}
export fn mn_target_texture(h: u32) callconv(.c) u32 {
    const b = backend orelse return 0;
    return b.targetTexture(h);
}
export fn mn_target_free(h: u32) callconv(.c) void {
    if (backend) |b| b.targetDestroy(h);
}
/// Compiles HLSL for Direct3D; safe to call from several threads once `mn_gfx_init` has run.
export fn mn_compile(sm4: u32, pixel: u32, src: [*]const u8, len: u32, out: [*]u8, cap: u32) callconv(.c) i32 {
    const profile: [*:0]const u8 = if (sm4 != 0) (if (pixel != 0) "ps_4_0" else "vs_4_0") else if (pixel != 0) "ps_3_0" else "vs_3_0";
    return hlsl.compile(src, len, profile, out[0..cap]);
}
export fn mn_program(layout: u32, vs: [*]const u8, vn: u32, ps: [*]const u8, pn: u32) callconv(.c) u32 {
    const b = backend orelse return 0;
    return if (layout > 2) 0 else b.programCreate(layout, vs, vn, ps, pn);
}
export fn mn_pass(target: u32, clear: u32, color: *const [4]f32) callconv(.c) void {
    if (backend) |b| b.pass(target, clear, color);
}
export fn mn_viewport(x: i32, y: i32, vw: i32, vh: i32, near: f32, far: f32) callconv(.c) void {
    if (backend) |b| b.viewport(x, y, vw, vh, .{ near, far });
}
export fn mn_scissor(x: i32, y: i32, sw: i32, sh: i32) callconv(.c) void {
    if (backend) |b| b.scissor(x, y, sw, sh);
}
export fn mn_constants(stage: u32, first: u32, count: u32, data: [*]const f32) callconv(.c) void {
    const limit: u32 = switch (stage) {
        0 => api.low_regs,
        1 => api.high_regs,
        2 => api.pixel_regs,
        else => 0,
    };
    if (count == 0 or first >= limit or count > limit - first) return;
    if (backend) |b| b.constants(stage, first, count, data);
}
export fn mn_bind(slot: u32, texture: u32, sampler: u32) callconv(.c) void {
    if (backend) |b| if (slot < 8 and sampler < 5) b.bind(slot, texture, sampler);
}
export fn mn_state(blend: u32, depth: u32, cull: u32) callconv(.c) void {
    if (backend) |b| if (blend < 4 and depth < 3 and cull < 3) b.state(blend, depth, cull);
}
export fn mn_use(program: u32) callconv(.c) void {
    if (backend) |b| b.program(program);
}
export fn mn_draw(args: *const api.Draw) callconv(.c) void {
    if (backend) |b| if (args.count >= 3) b.draw(args);
}
export fn mn_present(vsync: u32) callconv(.c) u32 {
    const b = backend orelse return 0;
    return @intFromBool(b.present(vsync != 0));
}
export fn mn_readback(out: [*]u8, cap: u32) callconv(.c) u32 {
    const b = backend orelse return 0;
    return @intFromBool(b.readback(out, cap));
}
