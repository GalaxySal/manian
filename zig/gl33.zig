const std = @import("std");
const w = @import("win.zig");
const api = @import("api.zig");

const Gl = struct {
    genTextures: *const fn (i32, *u32) callconv(.winapi) void,
    deleteTextures: *const fn (i32, *const u32) callconv(.winapi) void,
    bindTexture: *const fn (u32, u32) callconv(.winapi) void,
    compressedTexImage2D: *const fn (u32, i32, u32, i32, i32, i32, i32, ?[*]const u8) callconv(.winapi) void,
    texImage2D: *const fn (u32, i32, i32, i32, i32, i32, u32, u32, ?[*]const u8) callconv(.winapi) void,
    texSubImage2D: *const fn (u32, i32, i32, i32, i32, i32, u32, u32, [*]const u8) callconv(.winapi) void,
    texParameteri: *const fn (u32, u32, i32) callconv(.winapi) void,
    pixelStorei: *const fn (u32, i32) callconv(.winapi) void,
    clear: *const fn (u32) callconv(.winapi) void,
    clearColor: *const fn (f32, f32, f32, f32) callconv(.winapi) void,
    enable: *const fn (u32) callconv(.winapi) void,
    disable: *const fn (u32) callconv(.winapi) void,
    depthFunc: *const fn (u32) callconv(.winapi) void,
    depthMask: *const fn (u8) callconv(.winapi) void,
    cullFace: *const fn (u32) callconv(.winapi) void,
    frontFace: *const fn (u32) callconv(.winapi) void,
    viewport: *const fn (i32, i32, i32, i32) callconv(.winapi) void,
    depthRange: *const fn (f64, f64) callconv(.winapi) void,
    scissor: *const fn (i32, i32, i32, i32) callconv(.winapi) void,
    readPixels: *const fn (i32, i32, i32, i32, u32, u32, [*]u8) callconv(.winapi) void,
    activeTexture: *const fn (u32) callconv(.winapi) void,
    genBuffers: *const fn (i32, *u32) callconv(.winapi) void,
    deleteBuffers: *const fn (i32, *const u32) callconv(.winapi) void,
    bindBuffer: *const fn (u32, u32) callconv(.winapi) void,
    bufferData: *const fn (u32, isize, ?[*]const u8, u32) callconv(.winapi) void,
    mapBufferRange: *const fn (u32, isize, isize, u32) callconv(.winapi) ?[*]u8,
    unmapBuffer: *const fn (u32) callconv(.winapi) u8,
    genVertexArrays: *const fn (i32, *u32) callconv(.winapi) void,
    bindVertexArray: *const fn (u32) callconv(.winapi) void,
    enableVertexAttribArray: *const fn (u32) callconv(.winapi) void,
    vertexAttribPointer: *const fn (u32, i32, u32, u8, i32, usize) callconv(.winapi) void,
    vertexAttribDivisor: *const fn (u32, u32) callconv(.winapi) void,
    createShader: *const fn (u32) callconv(.winapi) u32,
    shaderSource: *const fn (u32, i32, *const [*]const u8, *const i32) callconv(.winapi) void,
    compileShader: *const fn (u32) callconv(.winapi) void,
    getShaderiv: *const fn (u32, u32, *i32) callconv(.winapi) void,
    getShaderInfoLog: *const fn (u32, i32, *i32, [*]u8) callconv(.winapi) void,
    deleteShader: *const fn (u32) callconv(.winapi) void,
    createProgram: *const fn () callconv(.winapi) u32,
    deleteProgram: *const fn (u32) callconv(.winapi) void,
    attachShader: *const fn (u32, u32) callconv(.winapi) void,
    linkProgram: *const fn (u32) callconv(.winapi) void,
    getProgramiv: *const fn (u32, u32, *i32) callconv(.winapi) void,
    getProgramInfoLog: *const fn (u32, i32, *i32, [*]u8) callconv(.winapi) void,
    useProgram: *const fn (u32) callconv(.winapi) void,
    getUniformLocation: *const fn (u32, [*:0]const u8) callconv(.winapi) i32,
    uniform4fv: *const fn (i32, i32, [*]const f32) callconv(.winapi) void,
    uniform1i: *const fn (i32, i32) callconv(.winapi) void,
    genFramebuffers: *const fn (i32, *u32) callconv(.winapi) void,
    deleteFramebuffers: *const fn (i32, *const u32) callconv(.winapi) void,
    bindFramebuffer: *const fn (u32, u32) callconv(.winapi) void,
    framebufferTexture2D: *const fn (u32, u32, u32, u32, i32) callconv(.winapi) void,
    genRenderbuffers: *const fn (i32, *u32) callconv(.winapi) void,
    deleteRenderbuffers: *const fn (i32, *const u32) callconv(.winapi) void,
    bindRenderbuffer: *const fn (u32, u32) callconv(.winapi) void,
    renderbufferStorage: *const fn (u32, u32, i32, i32) callconv(.winapi) void,
    framebufferRenderbuffer: *const fn (u32, u32, u32, u32) callconv(.winapi) void,
    checkFramebufferStatus: *const fn (u32) callconv(.winapi) u32,
    genSamplers: *const fn (i32, *u32) callconv(.winapi) void,
    samplerParameteri: *const fn (u32, u32, i32) callconv(.winapi) void,
    bindSampler: *const fn (u32, u32) callconv(.winapi) void,
    blendFuncSeparate: *const fn (u32, u32, u32, u32) callconv(.winapi) void,
    drawElementsBaseVertex: *const fn (u32, i32, u32, usize, i32) callconv(.winapi) void,
    drawElementsInstancedBaseVertex: *const fn (u32, i32, u32, usize, i32, i32) callconv(.winapi) void,
};

const Buffer = struct { id: u32 = 0, kind: u32 = 0, size: u32 = 0 };
const Texture = struct { id: u32 = 0, format: u32 = 0 };
const Target = struct { texture: u32 = 0, fbo: u32 = 0, depth: u32 = 0, width: u32 = 0, height: u32 = 0 };
const Program = struct { id: u32 = 0, layout: u32 = 0, loc: [3]i32 = @splat(-1), seen: [3]u32 = @splat(0) };

var gl: Gl = undefined;
var ready = false;
var dc: w.Ptr = null;
var ctx: w.Ptr = null;
var swap_interval: ?*const fn (i32) callconv(.winapi) i32 = null;
var vsync_on: i32 = -1;
var back_w: i32 = 0;
var back_h: i32 = 0;
var flipped = false;
var target_h: i32 = 0;
var vao: u32 = 0;
var enabled: u32 = 0;
var samplers: [5]u32 = @splat(0);
var current: u32 = 0;
var shadow: [3][api.high_regs * 4]f32 = @splat(@splat(0));
var version: [3]u32 = @splat(1);
var used_regs: [3]u32 = @splat(0);
// How far constants changed since the last upload, and which version that upload carried.
var dirty: [3]u32 = @splat(0);
var sent: [3]u32 = @splat(0);
// What the driver already knows, so that it is not told again.
const Fed = struct { layout: u32 = ~@as(u32, 0), vertices: u32 = 0, instances: u32 = 0, first: u32 = 0, indices: u32 = 0 };
const Slot = struct { texture: u32 = 0, sampler: u32 = 0 };
var fed: Fed = .{};
var slots: [8]Slot = @splat(.{});
var buffers: api.Pool(Buffer, api.max_buffers) = .{};
var textures: api.Pool(Texture, api.max_textures) = .{};
var targets: api.Pool(Target, api.max_targets) = .{};
var programs: api.Pool(Program, api.max_programs) = .{};

const Wgl = struct {
    create: *const fn (w.Ptr) callconv(.winapi) w.Ptr,
    current: *const fn (w.Ptr, w.Ptr) callconv(.winapi) i32,
    delete: *const fn (w.Ptr) callconv(.winapi) i32,
    proc: *const fn ([*:0]const u8) callconv(.winapi) w.Ptr,
};

fn loadWgl() ?Wgl {
    return .{
        .create = w.symbol(@FieldType(Wgl, "create"), "opengl32.dll", "wglCreateContext") orelse return null,
        .current = w.symbol(@FieldType(Wgl, "current"), "opengl32.dll", "wglMakeCurrent") orelse return null,
        .delete = w.symbol(@FieldType(Wgl, "delete"), "opengl32.dll", "wglDeleteContext") orelse return null,
        .proc = w.symbol(@FieldType(Wgl, "proc"), "opengl32.dll", "wglGetProcAddress") orelse return null,
    };
}

fn glName(comptime name: []const u8) [:0]const u8 {
    return "gl" ++ [1]u8{name[0] - 32} ++ name[1..];
}

fn init(hwnd: *anyopaque, width: u32, height: u32) bool {
    const wgl = loadWgl() orelse return false;
    dc = w.GetDC(hwnd);
    const pf: w.PixelFormat = .{};
    const format = w.ChoosePixelFormat(dc, &pf);
    if (w.SetPixelFormat(dc, format, &pf) == 0) {
        api.fail("OpenGL pixel format rejected");
        return false;
    }
    const temp = wgl.create(dc);
    _ = wgl.current(dc, temp);
    const Attribs = *const fn (w.Ptr, w.Ptr, [*]const i32) callconv(.winapi) w.Ptr;
    const make: Attribs = @ptrCast(@alignCast(wgl.proc("wglCreateContextAttribsARB") orelse {
        api.fail("OpenGL 3.3 is not supported by this driver");
        return false;
    }));
    const attribs = [_]i32{ 0x2091, 3, 0x2092, 3, 0x9126, 1, 0 };
    ctx = make(dc, null, &attribs);
    if (ctx == null) {
        api.fail("OpenGL 3.3 context creation failed");
        return false;
    }
    _ = wgl.current(dc, ctx);
    _ = wgl.delete(temp);
    inline for (@typeInfo(Gl).@"struct".field_names) |f| {
        const name = comptime glName(f);
        const p = wgl.proc(name.ptr) orelse w.GetProcAddress(w.LoadLibraryA("opengl32.dll"), name.ptr) orelse {
            api.fail(name);
            return false;
        };
        @field(gl, f) = @ptrCast(@alignCast(p));
    }
    if (wgl.proc("wglSwapIntervalEXT")) |p| swap_interval = @ptrCast(@alignCast(p));
    ready = true;
    fed = .{};
    slots = @splat(.{});
    back_w = @bitCast(width);
    back_h = @bitCast(height);
    gl.genVertexArrays(1, &vao);
    gl.bindVertexArray(vao);
    gl.pixelStorei(0x0CF5, 1);
    gl.depthFunc(0x0203);
    const wraps = [5]i32{ 0x2901, 0x812F, 0x812F, 0x2901, 0x2901 };
    for (0..5) |i| {
        gl.genSamplers(1, &samplers[i]);
        const s = samplers[i];
        gl.samplerParameteri(s, 0x2802, wraps[i]);
        gl.samplerParameteri(s, 0x2803, wraps[i]);
        gl.samplerParameteri(s, 0x2801, if (i == 2) 0x2600 else 0x2703);
        gl.samplerParameteri(s, 0x2800, if (i == 2) 0x2600 else 0x2601);
        if (i >= 3) gl.samplerParameteri(s, 0x84FE, if (i == 4) 8 else 2);
    }
    return true;
}
fn shutdown() void {
    if (ready) {
        for (1..api.max_targets + 1) |h| targetDestroy(@truncate(h));
        for (1..api.max_textures + 1) |h| textureDestroy(@truncate(h));
        for (1..api.max_buffers + 1) |h| bufferDestroy(@truncate(h));
        for (1..api.max_programs + 1) |h| if (programs.get(@truncate(h))) |p| {
            gl.deleteProgram(p.id);
            programs.drop(@truncate(h));
        };
    }
    ready = false;
    if (loadWgl()) |wgl| {
        _ = wgl.current(null, null);
        if (ctx != null) _ = wgl.delete(ctx);
    }
    ctx = null;
}
fn resize(width: u32, height: u32) bool {
    back_w = @bitCast(width);
    back_h = @bitCast(height);
    return true;
}
fn bufferCreate(kind: u32, size: u32, data: ?[*]const u8, dynamic: bool) u32 {
    var id: u32 = 0;
    gl.genBuffers(1, &id);
    gl.bindBuffer(0x8F36, id);
    gl.bufferData(0x8F36, size, data, if (dynamic) 0x88E0 else 0x88E4);
    return buffers.add(.{ .id = id, .kind = kind, .size = size });
}
fn bufferUpdate(h: u32, off: u32, data: [*]const u8, size: u32) void {
    const b = buffers.get(h) orelse return;
    if (off > b.size or size > b.size - off) return;
    gl.bindBuffer(0x8F36, b.id);
    const flags: u32 = if (off == 0) 0x000A else 0x0022;
    if (gl.mapBufferRange(0x8F36, off, size, flags)) |p| {
        @memcpy(p[0..size], data[0..size]);
        _ = gl.unmapBuffer(0x8F36);
    }
}
fn bufferDestroy(h: u32) void {
    const b = buffers.get(h) orelse return;
    gl.deleteBuffers(1, &b.id);
    fed = .{};
    buffers.drop(h);
}
const Format = struct { internal: i32, external: u32, kind: u32 };
fn native(format: u32) Format {
    return switch (format) {
        1 => .{ .internal = 0x8229, .external = 0x1903, .kind = 0x1401 },
        2 => .{ .internal = 0x822E, .external = 0x1903, .kind = 0x1406 },
        3 => .{ .internal = 0x881A, .external = 0x1908, .kind = 0x140B },
        else => .{ .internal = 0x8058, .external = 0x1908, .kind = 0x1401 },
    };
}
fn textureCreate(tw: u32, th: u32, format: u32, mips: u32, data: ?[*]const u8) u32 {
    var id: u32 = 0;
    const f = native(format);
    gl.genTextures(1, &id);
    slots[7] = .{};
    gl.activeTexture(0x84C0 + 7);
    gl.bindTexture(0x0DE1, id);
    var off: usize = 0;
    for (0..mips) |i| {
        const mw = @max(tw >> @truncate(i), 1);
        const mh = @max(th >> @truncate(i), 1);
        const bytes = api.rowBytes(format, mw) * api.rows(format, mh);
        if (format == 4) gl.compressedTexImage2D(0x0DE1, @intCast(i), 0x83F3, @bitCast(mw), @bitCast(mh), 0, @bitCast(bytes), if (data) |p| p + off else null) else gl.texImage2D(0x0DE1, @intCast(i), f.internal, @bitCast(mw), @bitCast(mh), 0, f.external, f.kind, if (data) |p| p + off else null);
        off += bytes;
    }
    gl.texParameteri(0x0DE1, 0x813D, @as(i32, @bitCast(mips)) - 1);
    return textures.add(.{ .id = id, .format = format });
}
fn textureUpdate(h: u32, x: u32, y: u32, tw: u32, th: u32, data: [*]const u8) void {
    const t = textures.get(h) orelse return;
    const f = native(t.format);
    slots[7] = .{};
    gl.activeTexture(0x84C0 + 7);
    gl.bindTexture(0x0DE1, t.id);
    gl.texSubImage2D(0x0DE1, 0, @bitCast(x), @bitCast(y), @bitCast(tw), @bitCast(th), f.external, f.kind, data);
}
fn textureDestroy(h: u32) void {
    const t = textures.get(h) orelse return;
    gl.deleteTextures(1, &t.id);
    slots = @splat(.{});
    textures.drop(h);
}
fn targetCreate(tw: u32, th: u32, format: u32) u32 {
    if (targets.full() or textures.full()) {
        api.fail("too many render targets");
        return 0;
    }
    var t: Target = .{ .width = tw, .height = th };
    t.texture = textureCreate(tw, th, format, 1, null);
    const tex = textures.get(t.texture) orelse return 0;
    gl.genFramebuffers(1, &t.fbo);
    gl.bindFramebuffer(0x8D40, t.fbo);
    gl.framebufferTexture2D(0x8D40, 0x8CE0, 0x0DE1, tex.id, 0);
    gl.genRenderbuffers(1, &t.depth);
    gl.bindRenderbuffer(0x8D41, t.depth);
    gl.renderbufferStorage(0x8D41, 0x81A6, @bitCast(tw), @bitCast(th));
    gl.framebufferRenderbuffer(0x8D40, 0x8D00, 0x8D41, t.depth);
    const ok = gl.checkFramebufferStatus(0x8D40) == 0x8CD5;
    gl.bindFramebuffer(0x8D40, 0);
    if (!ok) {
        api.fail("OpenGL framebuffer incomplete");
        return 0;
    }
    return targets.add(t);
}
fn targetTexture(h: u32) u32 {
    return if (targets.get(h)) |t| t.texture else 0;
}
fn targetDestroy(h: u32) void {
    const t = targets.get(h) orelse return;
    gl.deleteFramebuffers(1, &t.fbo);
    gl.deleteRenderbuffers(1, &t.depth);
    textureDestroy(t.texture);
    targets.drop(h);
}
fn stageCompile(kind: u32, src: [*]const u8, len: u32) u32 {
    const s = gl.createShader(kind);
    const n: i32 = @bitCast(len);
    gl.shaderSource(s, 1, &src, &n);
    gl.compileShader(s);
    var ok: i32 = 0;
    gl.getShaderiv(s, 0x8B81, &ok);
    if (ok == 0) {
        var got: i32 = 0;
        gl.getShaderInfoLog(s, api.err_text.len, &got, &api.err_text);
        api.err_len = @intCast(@max(got, 0));
        gl.deleteShader(s);
        return 0;
    }
    return s;
}
fn programCreate(layout: u32, vs: [*]const u8, vn: u32, ps: [*]const u8, pn: u32) u32 {
    const v = stageCompile(0x8B31, vs, vn);
    if (v == 0) return 0;
    const f = stageCompile(0x8B30, ps, pn);
    if (f == 0) return 0;
    const id = gl.createProgram();
    gl.attachShader(id, v);
    gl.attachShader(id, f);
    gl.linkProgram(id);
    gl.deleteShader(v);
    gl.deleteShader(f);
    var ok: i32 = 0;
    gl.getProgramiv(id, 0x8B82, &ok);
    if (ok == 0) {
        var got: i32 = 0;
        gl.getProgramInfoLog(id, api.err_text.len, &got, &api.err_text);
        api.err_len = @intCast(@max(got, 0));
        return 0;
    }
    gl.useProgram(id);
    const names = [8][*:0]const u8{ "tex0", "tex1", "tex2", "tex3", "tex4", "tex5", "tex6", "tex7" };
    for (names, 0..) |n, i| {
        const l = gl.getUniformLocation(id, n);
        if (l >= 0) gl.uniform1i(l, @intCast(i));
    }
    current = 0;
    return programs.add(.{ .id = id, .layout = layout, .loc = .{ gl.getUniformLocation(id, "vc"), gl.getUniformLocation(id, "vb"), gl.getUniformLocation(id, "pc") } });
}
fn pass(target: u32, clear: u32, color: *const [4]f32) void {
    var tw = back_w;
    var fbo: u32 = 0;
    target_h = back_h;
    flipped = false;
    if (targets.get(target)) |t| {
        fbo = t.fbo;
        tw = @bitCast(t.width);
        target_h = @bitCast(t.height);
        flipped = true;
    }
    gl.bindFramebuffer(0x8D40, fbo);
    gl.frontFace(if (flipped) 0x0900 else 0x0901);
    scissor(0, 0, 0, 0);
    viewport(0, 0, tw, target_h, .{ 0, 1 });
    if (clear != 0) {
        gl.depthMask(1);
        gl.clearColor(color[0], color[1], color[2], color[3]);
        gl.clear((if (clear & 1 != 0) @as(u32, 0x4000) else 0) | (if (clear & 2 != 0) @as(u32, 0x100) else 0));
    }
}
fn viewport(x: i32, y: i32, vw: i32, vh: i32, depth: [2]f32) void {
    gl.depthRange(depth[0], depth[1]);
    gl.viewport(x, if (flipped) y else target_h - y - vh, vw, vh);
    const fix = [4]f32{ 0, 0, if (flipped) -1 else 1, 0 };
    constants(0, api.fix_reg, 1, &fix);
}
fn scissor(x: i32, y: i32, sw: i32, sh: i32) void {
    if (sw > 0 and sh > 0) {
        gl.enable(0x0C11);
        gl.scissor(x, if (flipped) y else target_h - y - sh, sw, sh);
    } else gl.disable(0x0C11);
}
fn constants(stage: u32, first: u32, count: u32, data: [*]const f32) void {
    const old = shadow[stage][first * 4 .. (first + count) * 4];
    if (std.mem.eql(f32, old, data[0 .. count * 4])) return;
    @memcpy(old, data[0 .. count * 4]);
    used_regs[stage] = @max(used_regs[stage], first + count);
    dirty[stage] = @max(dirty[stage], first + count);
    version[stage] +%= 1;
}
fn bind(slot: u32, texture: u32, sampler: u32) void {
    const id = if (textures.get(texture)) |t| t.id else 0;
    const s = samplers[sampler];
    if (id == 0 or slots[slot].texture != id) {
        gl.activeTexture(0x84C0 + slot);
        gl.bindTexture(0x0DE1, id);
    }
    if (slots[slot].sampler != s) gl.bindSampler(slot, s);
    slots[slot] = .{ .texture = id, .sampler = s };
}
fn state(blend: u32, depth: u32, cull: u32) void {
    if (blend == 0) gl.disable(0x0BE2) else {
        gl.enable(0x0BE2);
        gl.blendFuncSeparate(if (blend == 1) 0x0302 else 1, if (blend == 2) 1 else 0x0303, 0, 1);
    }
    if (depth < 2) gl.enable(0x0B71) else gl.disable(0x0B71);
    gl.depthMask(@intFromBool(depth == 0));
    if (cull == 1) gl.disable(0x0B44) else {
        gl.enable(0x0B44);
        gl.cullFace(if (cull == 0) 0x0405 else 0x0404);
    }
}
fn program(h: u32) void {
    const p = programs.get(h) orelse return;
    current = h;
    gl.useProgram(p.id);
}
fn draw(a: *const api.Draw) void {
    const p = programs.get(current) orelse return;
    const vb = buffers.get(a.vertices) orelse return;
    const ib = buffers.get(a.indices) orelse return;
    for (0..3) |i| if (p.seen[i] != version[i]) {
        // A program that took part in the last upload only lacks what changed since.
        const count = if (p.seen[i] == sent[i] and sent[i] != 0) dirty[i] else used_regs[i];
        p.seen[i] = version[i];
        sent[i] = version[i];
        dirty[i] = 0;
        if (p.loc[i] >= 0 and count > 0) gl.uniform4fv(p.loc[i], @bitCast(count), &shadow[i]);
    };
    const attrs = api.layouts[p.layout];
    var bound: u8 = 255;
    const inst = if (buffers.get(a.instances)) |b| b.id else 0;
    const fresh = [2]bool{ fed.layout != p.layout or fed.vertices != vb.id, fed.layout != p.layout or fed.instances != inst or fed.first != a.instance_first };
    for (attrs, 0..) |at, i| {
        const loc: u32 = @truncate(i);
        if (at.slot != 0 and inst == 0) {
            fed = .{};
            return;
        }
        if (!fresh[@min(at.slot, 1)]) continue;
        if (at.slot != bound) {
            bound = at.slot;
            gl.bindBuffer(0x8892, if (at.slot == 0) vb.id else inst);
        }
        const bit = @as(u32, 1) << @truncate(i);
        if (enabled & bit == 0) {
            gl.enableVertexAttribArray(loc);
            enabled |= bit;
        }
        const comps: i32 = switch (at.kind) {
            .f2 => 2,
            .f3 => 3,
            else => 4,
        };
        const byte = at.kind == .u4;
        const step: u32 = if (at.slot == 0) api.strides[p.layout] else api.instance_stride;
        const start: usize = if (at.slot == 0) 0 else @as(usize, a.instance_first) * api.instance_stride;
        gl.vertexAttribPointer(loc, comps, if (byte) 0x1401 else 0x1406, @intFromBool(byte), @bitCast(step), start + at.offset);
        if (fed.layout != p.layout) gl.vertexAttribDivisor(loc, at.slot);
    }
    if (fed.indices != ib.id) gl.bindBuffer(0x8893, ib.id);
    fed = .{ .layout = p.layout, .vertices = vb.id, .instances = inst, .first = a.instance_first, .indices = ib.id };
    const kind: u32 = if (ib.kind == 2) 0x1405 else 0x1403;
    const offset: usize = @as(usize, a.first) * (if (ib.kind == 2) @as(usize, 4) else 2);
    const n: i32 = @bitCast(a.count);
    const base: i32 = @bitCast(a.base);
    if (a.instance_count > 0) gl.drawElementsInstancedBaseVertex(4, n, kind, offset, @bitCast(a.instance_count), base) else gl.drawElementsBaseVertex(4, n, kind, offset, base);
}
fn present(vsync: bool) bool {
    const want: i32 = @intFromBool(vsync);
    if (want != vsync_on) {
        vsync_on = want;
        if (swap_interval) |f| _ = f(want);
    }
    return w.SwapBuffers(dc) != 0;
}
fn readback(out: [*]u8, cap: u32) bool {
    const uw: u32 = @bitCast(back_w);
    const uh: u32 = @bitCast(back_h);
    if (cap < uw * uh * 4) return false;
    gl.bindFramebuffer(0x8D40, 0);
    gl.readPixels(0, 0, back_w, back_h, 0x1908, 0x1401, out);
    const row = uw * 4;
    for (0..uh / 2) |y| for (0..row) |x| {
        const t = out[y * row + x];
        out[y * row + x] = out[(uh - 1 - y) * row + x];
        out[(uh - 1 - y) * row + x] = t;
    };
    return true;
}

pub const backend: api.Backend = .{ .init = init, .shutdown = shutdown, .resize = resize, .bufferCreate = bufferCreate, .bufferUpdate = bufferUpdate, .bufferDestroy = bufferDestroy, .textureCreate = textureCreate, .textureUpdate = textureUpdate, .textureDestroy = textureDestroy, .targetCreate = targetCreate, .targetTexture = targetTexture, .targetDestroy = targetDestroy, .programCreate = programCreate, .pass = pass, .viewport = viewport, .scissor = scissor, .constants = constants, .bind = bind, .state = state, .draw = draw, .program = program, .present = present, .readback = readback };
