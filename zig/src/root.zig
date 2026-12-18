const api = @import("api.zig");
const backend = @import("gfx/backend.zig");
const window = @import("platform/window.zig");
const audio = @import("platform/audio.zig");
const gamepad = @import("platform/gamepad.zig");
const font = @import("platform/font.zig");
const d3d9 = @import("gfx/d3d9.zig");
const d3d10 = @import("gfx/d3d10.zig");
const gl33 = @import("gfx/gl33.zig");

var gfx: ?backend.Backend = null;

export fn mn_platform_init(desc: *const api.WindowDesc) i32 {
    return window.init(desc);
}

export fn mn_platform_shutdown() void {
    if (gfx) |g| g.shutdown();
    gfx = null;
    audio.close();
    gamepad.shutdown();
    font.shutdown();
    window.shutdown();
}

export fn mn_poll_events(out: [*]api.Event, cap: u32) u32 {
    return window.poll(out, cap);
}

export fn mn_window_size(w: *u32, h: *u32) void {
    window.size(w, h);
}

export fn mn_set_cursor_mode(mode: u32) void {
    window.setCursorMode(mode);
}

export fn mn_set_window_mode(mode: u32) void {
    window.setMode(mode);
}

export fn mn_time_ns() u64 {
    return window.timeNs();
}

export fn mn_error_box(text: [*]const u16, len: u32) void {
    window.errorBox(text, len);
}

export fn mn_gamepad_state(index: u32, out: *api.Gamepad) i32 {
    return gamepad.state(index, out);
}

export fn mn_gamepad_rumble(index: u32, low: f32, high: f32) void {
    gamepad.rumble(index, low, high);
}

export fn mn_audio_open(cb: api.AudioCallback, user: ?*anyopaque, out: *api.AudioInfo) i32 {
    return audio.open(cb, user, out);
}

export fn mn_audio_close() void {
    audio.close();
}

export fn mn_font_open(face: [*]const u16, face_len: u32, px: i32, weight: u32, out: *api.FontMetrics) i32 {
    return font.open(face, face_len, px, weight, out);
}

export fn mn_font_glyph(f: i32, codepoint: u32, out: *api.Glyph, pixels: ?[*]u8, cap: u32) i32 {
    return font.glyph(f, codepoint, out, pixels, cap);
}

export fn mn_font_close(f: i32) void {
    font.close(f);
}

fn tryInit(id: u32, hwnd: @import("win32.zig").HWND, desc: *const api.GfxDesc) ?backend.Backend {
    return switch (id) {
        api.BACKEND_D3D10 => d3d10.init(hwnd, desc),
        api.BACKEND_GL33 => gl33.init(hwnd, desc),
        api.BACKEND_D3D9 => d3d9.init(hwnd, desc),
        else => null,
    };
}

export fn mn_gfx_init(pref: u32, desc: *const api.GfxDesc, caps: *api.Caps) i32 {
    if (gfx != null) return api.ERR_FAILED;
    const hwnd = window.hwnd() orelse return api.ERR_FAILED;
    const order = [_]u32{ api.BACKEND_D3D10, api.BACKEND_GL33, api.BACKEND_D3D9 };
    if (pref != api.BACKEND_AUTO) {
        if (tryInit(pref, hwnd, desc)) |b| {
            gfx = b;
            b.caps(caps);
            return @intCast(pref);
        }
    }
    for (order) |id| {
        if (id == pref) continue;
        if (tryInit(id, hwnd, desc)) |b| {
            gfx = b;
            b.caps(caps);
            return @intCast(id);
        }
    }
    return api.ERR_UNSUPPORTED;
}

export fn mn_gfx_shutdown() void {
    if (gfx) |g| g.shutdown();
    gfx = null;
}

export fn mn_gfx_error(buf: [*]u8, cap: u32) u32 {
    const t = backend.errorText();
    const n: u32 = @min(@as(u32, @intCast(t.len)), cap);
    @memcpy(buf[0..n], t[0..n]);
    return n;
}

export fn mn_gfx_resize(w: u32, h: u32) void {
    if (gfx) |g| g.resize(w, h);
}

export fn mn_frame_begin() i32 {
    const g = gfx orelse return api.ERR_FAILED;
    return g.frame_begin();
}

export fn mn_frame_end(vsync: u32) i32 {
    const g = gfx orelse return api.ERR_FAILED;
    return g.frame_end(vsync);
}

export fn mn_buffer_create(kind: u32, size: u32, data: ?[*]const u8, dynamic: u32) u32 {
    const g = gfx orelse return 0;
    return g.buffer_create(kind, size, data, dynamic);
}

export fn mn_buffer_update(h: u32, offset: u32, size: u32, data: [*]const u8) void {
    if (gfx) |g| g.buffer_update(h, offset, size, data);
}

export fn mn_buffer_destroy(h: u32) void {
    if (gfx) |g| g.buffer_destroy(h);
}

export fn mn_texture_create(w: u32, h: u32, format: u32, mips: u32, data: ?[*]const u8) u32 {
    const g = gfx orelse return 0;
    return g.texture_create(w, h, format, mips, data);
}

export fn mn_texture_update(t: u32, x: u32, y: u32, w: u32, h: u32, data: [*]const u8) void {
    if (gfx) |g| g.texture_update(t, x, y, w, h, data);
}

export fn mn_texture_destroy(t: u32) void {
    if (gfx) |g| g.texture_destroy(t);
}

export fn mn_target_create(w: u32, h: u32, format: u32, depth: u32) u32 {
    const g = gfx orelse return 0;
    return g.target_create(w, h, format, depth);
}

export fn mn_target_texture(t: u32) u32 {
    const g = gfx orelse return 0;
    return g.target_texture(t);
}

export fn mn_target_destroy(t: u32) void {
    if (gfx) |g| g.target_destroy(t);
}

export fn mn_program_create(layout: u32, vs: [*]const u8, vs_len: u32, ps: [*]const u8, ps_len: u32) u32 {
    const g = gfx orelse return 0;
    return g.program_create(layout, vs, vs_len, ps, ps_len);
}

export fn mn_program_destroy(h: u32) void {
    if (gfx) |g| g.program_destroy(h);
}

export fn mn_begin_pass(target: u32, clear: u32, rgba: *const [4]f32, depth: f32) void {
    if (gfx) |g| g.begin_pass(target, clear, rgba, depth);
}

export fn mn_viewport(x: i32, y: i32, w: u32, h: u32) void {
    if (gfx) |g| g.viewport(x, y, w, h);
}

export fn mn_scissor(x: i32, y: i32, w: u32, h: u32) void {
    if (gfx) |g| g.scissor(x, y, w, h);
}

export fn mn_bind_program(h: u32) void {
    if (gfx) |g| g.bind_program(h);
}

export fn mn_constants(stage: u32, first: u32, count: u32, data: [*]const f32) void {
    if (gfx) |g| g.constants(stage, first, count, data);
}

export fn mn_bind_texture(slot: u32, tex: u32, sampler: u32) void {
    if (gfx) |g| g.bind_texture(slot, tex, sampler);
}

export fn mn_render_state(blend: u32, depth: u32, cull: u32) void {
    if (gfx) |g| g.render_state(blend, depth, cull);
}

export fn mn_draw(d: *const api.Draw) void {
    if (gfx) |g| g.draw(d);
}

export fn mn_screenshot(out: ?[*]u8, cap: u32, w: *u32, h: *u32) i32 {
    const g = gfx orelse return api.ERR_FAILED;
    return g.screenshot(out, cap, w, h);
}
