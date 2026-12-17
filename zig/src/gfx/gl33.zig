const std = @import("std");
const api = @import("../api.zig");
const w = @import("../win.zig");
const gl = @import("gl33_gl.zig");

const gpa = std.heap.page_allocator;

const P_LIT = 0;
const P_SKINNED = 1;
const P_TERRAIN = 2;
const P_GLASS = 3;
const P_WATER = 4;
const P_FOLIAGE = 5;
const P_UNLIT = 6;
const P_UI = 7;
const P_SH_STATIC = 8;
const P_SH_SKINNED = 9;
const P_SH_FOLIAGE = 10;
const P_SKY = 11;
const P_BRIGHT = 12;
const P_BLUR = 13;
const P_TONEMAP = 14;
const P_TONEMAP_BLOOM = 15;
const P_FXAA = 16;
const P_SH_CUTOUT = 17;
const PROG_COUNT = 18;
const NO_PROG: u32 = 0xFFFF_FFFF;

const UNIT_SHADOW: u32 = 4;
const UNIT_UPLOAD: u32 = 7;
const UNIT_COUNT = 8;
const ATTR_INST: u32 = 7;
const INST_STRIDE: u32 = @sizeOf(api.Instance);

const STAGE_NONE = 0;
const STAGE_SCENE = 1;
const STAGE_SKY = 2;
const STAGE_POST = 3;

const PASS_NONE: u32 = 0xFFFF_FFFF;
const BLEND_UNKNOWN: u32 = 0xFFFF_FFFF;

const src_common = @embedFile("shaders/gl33/common.glsl");
const src_lighting = @embedFile("shaders/gl33/lighting.glsl");
const src_varyings = @embedFile("shaders/gl33/varyings.glsl");
const src_mesh_vs = @embedFile("shaders/gl33/mesh.vert");
const src_lit = @embedFile("shaders/gl33/lit.frag");
const src_terrain = @embedFile("shaders/gl33/terrain.frag");
const src_glass = @embedFile("shaders/gl33/glass.frag");
const src_water = @embedFile("shaders/gl33/water.frag");
const src_unlit = @embedFile("shaders/gl33/unlit.frag");
const src_shadow = @embedFile("shaders/gl33/shadow.frag");
const src_ui_vs = @embedFile("shaders/gl33/ui.vert");
const src_ui_fs = @embedFile("shaders/gl33/ui.frag");
const src_full_vs = @embedFile("shaders/gl33/fullscreen.vert");
const src_sky = @embedFile("shaders/gl33/sky.frag");
const src_post = @embedFile("shaders/gl33/post.frag");

const ProgDef = struct {
    defines: []const u8,
    vs: []const []const u8,
    fs: []const []const u8,
};

const mesh_vs = &[_][]const u8{ src_common, src_mesh_vs };
const full_vs = &[_][]const u8{ src_common, src_full_vs };
const post_fs = &[_][]const u8{ src_common, src_post };

const prog_defs = [PROG_COUNT]ProgDef{
    .{ .defines = "", .vs = mesh_vs, .fs = &.{ src_common, src_lighting, src_varyings, src_lit } },
    .{ .defines = "#define SKINNED\n", .vs = mesh_vs, .fs = &.{ src_common, src_lighting, src_varyings, src_lit } },
    .{ .defines = "", .vs = mesh_vs, .fs = &.{ src_common, src_lighting, src_varyings, src_terrain } },
    .{ .defines = "", .vs = mesh_vs, .fs = &.{ src_common, src_lighting, src_varyings, src_glass } },
    .{ .defines = "", .vs = mesh_vs, .fs = &.{ src_common, src_lighting, src_varyings, src_water } },
    .{ .defines = "#define FOLIAGE\n", .vs = mesh_vs, .fs = &.{ src_common, src_lighting, src_varyings, src_lit } },
    .{ .defines = "", .vs = mesh_vs, .fs = &.{ src_common, src_varyings, src_unlit } },
    .{ .defines = "", .vs = &.{ src_common, src_ui_vs }, .fs = &.{src_ui_fs} },
    .{ .defines = "#define SHADOW\n", .vs = mesh_vs, .fs = &.{src_shadow} },
    .{ .defines = "#define SHADOW\n#define SKINNED\n", .vs = mesh_vs, .fs = &.{src_shadow} },
    .{ .defines = "#define SHADOW\n#define FOLIAGE\n", .vs = mesh_vs, .fs = &.{src_shadow} },
    .{ .defines = "#define SKY\n", .vs = full_vs, .fs = &.{ src_common, src_sky } },
    .{ .defines = "#define BRIGHT\n", .vs = full_vs, .fs = post_fs },
    .{ .defines = "#define BLUR\n", .vs = full_vs, .fs = post_fs },
    .{ .defines = "#define TONEMAP\n", .vs = full_vs, .fs = post_fs },
    .{ .defines = "#define TONEMAP\n#define BLOOM\n", .vs = full_vs, .fs = post_fs },
    .{ .defines = "#define FXAA\n", .vs = full_vs, .fs = post_fs },
    .{ .defines = "#define SHADOW\n#define CUTOUT\n", .vs = mesh_vs, .fs = &.{src_shadow} },
};

const Program = struct {
    id: u32 = 0,
    params0: i32 = -1,
    params1: i32 = -1,
    flags: i32 = -1,
    bones: i32 = -1,
    cascade: i32 = -1,
    texel: i32 = -1,
};

const Mesh = struct {
    alive: bool = false,
    vao: u32 = 0,
    vbo: u32 = 0,
    ibo: u32 = 0,
    format: u32 = 0,
    vertex_count: u32 = 0,
    index_count: u32 = 0,
    index_type: u32 = 0,
    index_size: u32 = 0,
    vb_cap: usize = 0,
    ib_cap: usize = 0,
    inst_base: u32 = 0,
};

const Texture = struct {
    alive: bool = false,
    id: u32 = 0,
    width: u32 = 0,
    height: u32 = 0,
    format: u32 = 0,
    levels: u32 = 0,
    filter: u32 = 0,
    bytes: u64 = 0,
};

const Material = struct {
    alive: bool = false,
    d: api.MaterialDesc,
};

const Target = struct {
    fbo: u32 = 0,
    tex: u32 = 0,
    depth: u32 = 0,
    width: u32 = 0,
    height: u32 = 0,
    bytes: u64 = 0,
};

const FrameBlock = extern struct {
    fc: api.FrameConstants,
    shadow_info: [4]f32,
};

fn Pool(comptime T: type) type {
    return struct {
        const Self = @This();
        items: std.ArrayList(T) = .empty,
        free: std.ArrayList(u32) = .empty,
        live: u32 = 0,

        fn get(self: *Self, h: u32) ?*T {
            if (h == 0) return null;
            const i: usize = h - 1;
            if (i >= self.items.items.len) return null;
            const p = &self.items.items[i];
            return if (p.alive) p else null;
        }

        fn add(self: *Self, v: T) u32 {
            if (self.free.pop()) |i| {
                if (i < self.items.items.len) {
                    self.items.items[i] = v;
                    self.live += 1;
                    return i + 1;
                }
            }
            if (self.items.items.len >= 0x7FFF_FFFF) return 0;
            self.items.append(gpa, v) catch return 0;
            self.live += 1;
            return @intCast(self.items.items.len);
        }

        fn remove(self: *Self, h: u32) void {
            const p = self.get(h) orelse return;
            p.alive = false;
            self.live -|= 1;
            self.free.append(gpa, h - 1) catch {};
        }

        fn deinit(self: *Self) void {
            self.items.deinit(gpa);
            self.free.deinit(gpa);
            self.* = .{};
        }
    };
}

const State = struct {
    ready: bool = false,
    hwnd: ?w.HWND = null,
    dc: ?w.HDC = null,
    ctx: ?w.HGLRC = null,
    swap_interval: ?gl.SwapIntervalEXT = null,
    draw_elements_base: ?gl.DrawElementsInstancedBaseInstance = null,
    draw_arrays_base: ?gl.DrawArraysInstancedBaseInstance = null,
    cfg: api.GfxConfig = .{ .width = 1, .height = 1, .vsync = 1, .msaa = 0, .shadow_size = 0, .quality = 1, .render_scale = 1, .flags = 0 },
    width: u32 = 1,
    height: u32 = 1,
    rw: u32 = 1,
    rh: u32 = 1,
    max_tex: u32 = 2048,
    aniso_max: f32 = 0,
    progs: [PROG_COUNT]Program = @splat(.{}),
    meshes: Pool(Mesh) = .{},
    textures: Pool(Texture) = .{},
    materials: Pool(Material) = .{},
    frame_ubo: u32 = 0,
    inst_vbo: u32 = 0,
    inst_cap: usize = 0,
    inst_count: u32 = 0,
    bones: std.ArrayList(api.Bone) = .empty,
    empty_vao: u32 = 0,
    white: u32 = 0,
    dummy_shadow: u32 = 0,
    hdr: Target = .{},
    ldr: Target = .{},
    bloom_a: Target = .{},
    bloom_b: Target = .{},
    shadow: Target = .{},
    block: FrameBlock = std.mem.zeroes(FrameBlock),
    in_frame: bool = false,
    stage: u32 = STAGE_NONE,
    pass: u32 = PASS_NONE,
    skip_pass: bool = false,
    shadow_cleared: bool = false,
    cur_prog: u32 = NO_PROG,
    cur_vao: u32 = 0,
    cur_fb: u32 = 0,
    cur_mat: u32 = 0,
    blend: u32 = BLEND_UNKNOWN,
    cull: u32 = BLEND_UNKNOWN,
    depth_write: u32 = BLEND_UNKNOWN,
    depth_test: u32 = BLEND_UNKNOWN,
    active_unit: u32 = 0xFFFF_FFFF,
    bound: [UNIT_COUNT]u32 = @splat(0),
    frame_draws: u32 = 0,
    frame_tris: u32 = 0,
    last_draws: u32 = 0,
    last_tris: u32 = 0,
    mem_bytes: u64 = 0,
    gl_error: bool = false,
};

var s: State = .{};
var f: gl.Api = undefined;

fn int(v: anytype) i32 {
    return @intCast(@min(v, 0x7FFF_FFFF));
}

fn size(v: u64) isize {
    return @intCast(@min(v, 0x7FFF_FFFF));
}

fn drainErrors() bool {
    var any = false;
    var i: u32 = 0;
    while (i < 32) : (i += 1) {
        if (f.glGetError() == gl.NO_ERROR) break;
        any = true;
    }
    if (any) s.gl_error = true;
    return any;
}

fn basePfd() gl.PIXELFORMATDESCRIPTOR {
    return .{
        .nSize = @sizeOf(gl.PIXELFORMATDESCRIPTOR),
        .nVersion = 1,
        .dwFlags = gl.PFD_DRAW_TO_WINDOW | gl.PFD_SUPPORT_OPENGL | gl.PFD_DOUBLEBUFFER,
        .iPixelType = gl.PFD_TYPE_RGBA,
        .cColorBits = 32,
        .cAlphaBits = 8,
        .cDepthBits = 24,
        .cStencilBits = 8,
    };
}

comptime {
    if (@sizeOf(gl.PIXELFORMATDESCRIPTOR) != 40) @compileError("PIXELFORMATDESCRIPTOR size");
    if (@sizeOf(FrameBlock) != 1120) @compileError("FrameBlock size");
}

const dummy_class = [_:0]u16{ 'M', 'a', 'n', 'i', 'a', 'n', 'G', 'L', 'D', 'u', 'm', 'm', 'y' };

fn createContext(dc: w.HDC) ?w.HGLRC {
    const inst: ?w.HINSTANCE = @ptrCast(w.GetModuleHandleW(null));
    const wc = w.WNDCLASSEXW{
        .cbSize = @sizeOf(w.WNDCLASSEXW),
        .style = w.CS_OWNDC,
        .lpfnWndProc = &w.DefWindowProcW,
        .cbClsExtra = 0,
        .cbWndExtra = 0,
        .hInstance = inst,
        .hIcon = null,
        .hCursor = null,
        .hbrBackground = null,
        .lpszMenuName = null,
        .lpszClassName = &dummy_class,
        .hIconSm = null,
    };
    _ = w.RegisterClassExW(&wc);
    defer _ = gl.UnregisterClassW(&dummy_class, inst);
    const dummy = w.CreateWindowExW(0, &dummy_class, &dummy_class, w.WS_OVERLAPPEDWINDOW, 0, 0, 32, 32, null, null, inst, null) orelse return null;
    defer _ = w.DestroyWindow(dummy);
    const ddc = w.GetDC(dummy) orelse return null;
    defer _ = w.ReleaseDC(dummy, ddc);
    const pfd = basePfd();
    const dfmt = gl.ChoosePixelFormat(ddc, &pfd);
    if (dfmt == 0 or gl.SetPixelFormat(ddc, dfmt, &pfd) == 0) return null;
    const tmp = gl.wglCreateContext(ddc) orelse return null;
    defer _ = gl.wglDeleteContext(tmp);
    if (gl.wglMakeCurrent(ddc, tmp) == 0) return null;
    defer _ = gl.wglMakeCurrent(null, null);

    const create_proc = gl.proc("wglCreateContextAttribsARB") orelse return null;
    const create: gl.CreateContextAttribsARB = @ptrCast(create_proc);
    if (gl.GetPixelFormat(dc) == 0) {
        var fmt: i32 = 0;
        if (gl.proc("wglChoosePixelFormatARB")) |p| {
            const choose: gl.ChoosePixelFormatARB = @ptrCast(p);
            const attribs = [_]i32{
                gl.WGL_DRAW_TO_WINDOW_ARB, 1,
                gl.WGL_SUPPORT_OPENGL_ARB, 1,
                gl.WGL_DOUBLE_BUFFER_ARB,  1,
                gl.WGL_ACCELERATION_ARB,   gl.WGL_FULL_ACCELERATION_ARB,
                gl.WGL_PIXEL_TYPE_ARB,     gl.WGL_TYPE_RGBA_ARB,
                gl.WGL_COLOR_BITS_ARB,     32,
                gl.WGL_ALPHA_BITS_ARB,     8,
                gl.WGL_DEPTH_BITS_ARB,     0,
                gl.WGL_STENCIL_BITS_ARB,   0,
                0,
            };
            var n: u32 = 0;
            if (choose(dc, &attribs, null, 1, &fmt, &n) == 0 or n == 0) fmt = 0;
        }
        if (fmt == 0) fmt = gl.ChoosePixelFormat(dc, &pfd);
        if (fmt == 0) return null;
        var desc = basePfd();
        if (gl.DescribePixelFormat(dc, fmt, @sizeOf(gl.PIXELFORMATDESCRIPTOR), &desc) == 0) return null;
        if (gl.SetPixelFormat(dc, fmt, &desc) == 0) return null;
    }
    const ctx_attribs = [_]i32{
        gl.WGL_CONTEXT_MAJOR_VERSION_ARB, 3,
        gl.WGL_CONTEXT_MINOR_VERSION_ARB, 3,
        gl.WGL_CONTEXT_PROFILE_MASK_ARB,  gl.WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
        gl.WGL_CONTEXT_FLAGS_ARB,         gl.WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB,
        0,
    };
    return create(dc, null, &ctx_attribs);
}

fn compileShader(kind: u32, header: []const u8, parts: []const []const u8) u32 {
    var ptrs: [8][*]const u8 = undefined;
    var lens: [8]i32 = undefined;
    if (parts.len + 1 > ptrs.len) return 0;
    ptrs[0] = header.ptr;
    lens[0] = int(header.len);
    for (parts, 1..) |p, i| {
        ptrs[i] = p.ptr;
        lens[i] = int(p.len);
    }
    const sh = f.glCreateShader(kind);
    if (sh == 0) return 0;
    f.glShaderSource(sh, int(parts.len + 1), &ptrs, &lens);
    f.glCompileShader(sh);
    var ok: i32 = 0;
    f.glGetShaderiv(sh, gl.COMPILE_STATUS, &ok);
    if (ok == 0) {
        var log: [4096]u8 = undefined;
        var n: i32 = 0;
        f.glGetShaderInfoLog(sh, log.len, &n, &log);
        const len: usize = @intCast(std.math.clamp(n, 0, @as(i32, log.len)));
        gl.logError(if (kind == gl.VERTEX_SHADER) "vertex shader" else "fragment shader", log[0..len]);
        gl.logError("defines", header);
        f.glDeleteShader(sh);
        return 0;
    }
    return sh;
}

fn buildProgram(def: *const ProgDef) ?Program {
    var header_buf: [256]u8 = undefined;
    const version = "#version 330 core\n";
    if (version.len + def.defines.len > header_buf.len) return null;
    @memcpy(header_buf[0..version.len], version);
    @memcpy(header_buf[version.len..][0..def.defines.len], def.defines);
    const header = header_buf[0 .. version.len + def.defines.len];
    const vs = compileShader(gl.VERTEX_SHADER, header, def.vs);
    if (vs == 0) return null;
    defer f.glDeleteShader(vs);
    const fs = compileShader(gl.FRAGMENT_SHADER, header, def.fs);
    if (fs == 0) return null;
    defer f.glDeleteShader(fs);
    const id = f.glCreateProgram();
    if (id == 0) return null;
    f.glAttachShader(id, vs);
    f.glAttachShader(id, fs);
    f.glLinkProgram(id);
    var ok: i32 = 0;
    f.glGetProgramiv(id, gl.LINK_STATUS, &ok);
    if (ok == 0) {
        var log: [4096]u8 = undefined;
        var n: i32 = 0;
        f.glGetProgramInfoLog(id, log.len, &n, &log);
        const len: usize = @intCast(std.math.clamp(n, 0, @as(i32, log.len)));
        gl.logError("link", log[0..len]);
        f.glDeleteProgram(id);
        return null;
    }
    const block = f.glGetUniformBlockIndex(id, "Frame");
    if (block != gl.INVALID_INDEX) f.glUniformBlockBinding(id, block, 0);
    f.glUseProgram(id);
    s.cur_prog = NO_PROG;
    const samplers = [_]struct { [*:0]const u8, i32 }{
        .{ "u_tex0", 0 },                       .{ "u_tex1", 1 }, .{ "u_tex2", 2 },  .{ "u_tex3", 3 },
        .{ "u_shadow", @intCast(UNIT_SHADOW) }, .{ "u_src", 0 },  .{ "u_bloom", 1 },
    };
    for (samplers) |sm| {
        const loc = f.glGetUniformLocation(id, sm[0]);
        if (loc >= 0) f.glUniform1i(loc, sm[1]);
    }
    return .{
        .id = id,
        .params0 = f.glGetUniformLocation(id, "u_params0"),
        .params1 = f.glGetUniformLocation(id, "u_params1"),
        .flags = f.glGetUniformLocation(id, "u_flags"),
        .bones = f.glGetUniformLocation(id, "u_bones"),
        .cascade = f.glGetUniformLocation(id, "u_cascade"),
        .texel = f.glGetUniformLocation(id, "u_texel"),
    };
}

fn useProgram(p: u32) void {
    if (s.cur_prog == p) return;
    if (p >= PROG_COUNT) return;
    f.glUseProgram(s.progs[p].id);
    s.cur_prog = p;
    s.cur_mat = 0;
}

fn bindVao(vao: u32) void {
    if (s.cur_vao == vao) return;
    f.glBindVertexArray(vao);
    s.cur_vao = vao;
}

fn bindFb(fb: u32) void {
    if (s.cur_fb == fb) return;
    f.glBindFramebuffer(gl.FRAMEBUFFER, fb);
    s.cur_fb = fb;
}

fn selectUnit(unit: u32) void {
    if (s.active_unit == unit) return;
    f.glActiveTexture(gl.TEXTURE0 + unit);
    s.active_unit = unit;
}

fn bindTex(unit: u32, id: u32) void {
    if (unit >= UNIT_COUNT) return;
    if (s.bound[unit] == id) return;
    selectUnit(unit);
    f.glBindTexture(gl.TEXTURE_2D, id);
    s.bound[unit] = id;
}

fn editTex(id: u32) void {
    selectUnit(UNIT_UPLOAD);
    if (s.bound[UNIT_UPLOAD] != id) {
        f.glBindTexture(gl.TEXTURE_2D, id);
        s.bound[UNIT_UPLOAD] = id;
    }
}

fn forgetTex(id: u32) void {
    for (&s.bound) |*b| {
        if (b.* == id) b.* = 0;
    }
}

fn deleteTex(id: *u32) void {
    if (id.* == 0) return;
    f.glDeleteTextures(1, id);
    forgetTex(id.*);
    id.* = 0;
}

fn setBlend(mode: u32) void {
    if (s.blend == mode) return;
    switch (mode) {
        api.BLEND_ALPHA => {
            f.glEnable(gl.BLEND);
            f.glBlendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        },
        api.BLEND_ADD => {
            f.glEnable(gl.BLEND);
            f.glBlendFuncSeparate(gl.SRC_ALPHA, gl.ONE, gl.ZERO, gl.ONE);
        },
        else => f.glDisable(gl.BLEND),
    }
    s.blend = mode;
}

fn setCull(on: bool) void {
    const v: u32 = @intFromBool(on);
    if (s.cull == v) return;
    if (on) f.glEnable(gl.CULL_FACE) else f.glDisable(gl.CULL_FACE);
    s.cull = v;
}

fn setDepthWrite(on: bool) void {
    const v: u32 = @intFromBool(on);
    if (s.depth_write == v) return;
    f.glDepthMask(if (on) gl.TRUE else gl.FALSE);
    s.depth_write = v;
}

fn setDepthTest(on: bool) void {
    const v: u32 = @intFromBool(on);
    if (s.depth_test == v) return;
    if (on) f.glEnable(gl.DEPTH_TEST) else f.glDisable(gl.DEPTH_TEST);
    s.depth_test = v;
}

fn anisoLevel() f32 {
    const levels = [_]f32{ 1, 4, 8, 16 };
    const q: usize = @min(s.cfg.quality, levels.len - 1);
    return @min(levels[q], @max(s.aniso_max, 1));
}

fn applySampling(t: *const Texture, wrap: u32) void {
    const mipped = t.levels > 1;
    const min: u32 = if (t.filter == 1)
        (if (mipped) gl.NEAREST_MIPMAP_NEAREST else gl.NEAREST)
    else
        (if (mipped) gl.LINEAR_MIPMAP_LINEAR else gl.LINEAR);
    const mag: u32 = if (t.filter == 1) gl.NEAREST else gl.LINEAR;
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, @intCast(min));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, @intCast(mag));
    const wm: i32 = @intCast(if (wrap == 1) gl.CLAMP_TO_EDGE else gl.REPEAT);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wm);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wm);
    applyAniso(t);
}

fn applyAniso(t: *const Texture) void {
    if (s.aniso_max < 1) return;
    const a: f32 = if (t.filter == 0 and t.levels > 1) anisoLevel() else 1;
    f.glTexParameterf(gl.TEXTURE_2D, gl.TEXTURE_MAX_ANISOTROPY, a);
}

fn fullChain(width: u32, height: u32) u32 {
    var n: u32 = 1;
    var m = @max(width, height);
    while (m > 1) : (m /= 2) n += 1;
    return n;
}

fn chainBytes(width: u32, height: u32, bpp: u32, levels: u32) u64 {
    var total: u64 = 0;
    var x = width;
    var y = height;
    var i: u32 = 0;
    while (i < levels) : (i += 1) {
        total += @as(u64, x) * y * bpp;
        x = @max(x / 2, 1);
        y = @max(y / 2, 1);
    }
    return total;
}

fn uploadTexture(t: *Texture, desc: *const api.TextureDesc, wrap: u32) u32 {
    if (desc.width == 0 or desc.height == 0 or desc.width > s.max_tex or desc.height > s.max_tex) return api.ERR_ARG;
    const bpp: u32 = switch (desc.format) {
        api.TF_RGBA8 => 4,
        api.TF_R8 => 1,
        else => return api.ERR_ARG,
    };
    const data = desc.data orelse return api.ERR_ARG;
    const chain = fullChain(desc.width, desc.height);
    const given = @min(@max(desc.mip_count, 1), chain);
    if (chainBytes(desc.width, desc.height, bpp, given) > desc.data_len) return api.ERR_ARG;
    const generate = desc.format == api.TF_RGBA8 and given == 1 and desc.filter == 0;
    const levels = if (generate) chain else given;
    const internal: i32 = @intCast(if (desc.format == api.TF_RGBA8) gl.RGBA8 else gl.R8);
    const fmt: u32 = if (desc.format == api.TF_RGBA8) gl.RGBA else gl.RED;
    const same = t.width == desc.width and t.height == desc.height and t.format == desc.format and t.levels == levels;

    _ = drainErrors();
    editTex(t.id);
    var off: usize = 0;
    var x = desc.width;
    var y = desc.height;
    var level: u32 = 0;
    while (level < given) : (level += 1) {
        const ptr: *const anyopaque = @ptrCast(data + off);
        if (same) {
            f.glTexSubImage2D(gl.TEXTURE_2D, int(level), 0, 0, int(x), int(y), fmt, gl.UNSIGNED_BYTE, ptr);
        } else {
            f.glTexImage2D(gl.TEXTURE_2D, int(level), internal, int(x), int(y), 0, fmt, gl.UNSIGNED_BYTE, ptr);
        }
        off += @as(usize, x) * y * bpp;
        x = @max(x / 2, 1);
        y = @max(y / 2, 1);
    }
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_BASE_LEVEL, 0);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, int(levels - 1));
    if (generate) f.glGenerateMipmap(gl.TEXTURE_2D);
    if (desc.format == api.TF_R8) {
        f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_SWIZZLE_R, @intCast(gl.RED));
        f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_SWIZZLE_G, @intCast(gl.RED));
        f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_SWIZZLE_B, @intCast(gl.RED));
        f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_SWIZZLE_A, @intCast(gl.ONE));
    }
    s.mem_bytes -|= t.bytes;
    t.width = desc.width;
    t.height = desc.height;
    t.format = desc.format;
    t.levels = levels;
    t.filter = if (desc.filter == 1) 1 else 0;
    t.bytes = chainBytes(desc.width, desc.height, bpp, levels);
    s.mem_bytes += t.bytes;
    applySampling(t, wrap);
    if (drainErrors()) return api.ERR_OOM;
    return api.OK;
}

fn vertexStride(format: u32) u32 {
    return switch (format) {
        api.VF_STATIC => @sizeOf(api.VertexStatic),
        api.VF_SKINNED => @sizeOf(api.VertexSkinned),
        api.VF_UI => @sizeOf(api.VertexUi),
        else => 0,
    };
}

fn attrib(index: u32, n: i32, kind: u32, norm: bool, stride: u32, offset: usize) void {
    f.glEnableVertexAttribArray(index);
    f.glVertexAttribPointer(index, n, kind, if (norm) gl.TRUE else gl.FALSE, int(stride), offset);
}

fn pointInstances(first: u32) void {
    const base: usize = @as(usize, first) * INST_STRIDE;
    f.glVertexAttribPointer(ATTR_INST, 4, gl.FLOAT, gl.FALSE, INST_STRIDE, base);
    f.glVertexAttribPointer(ATTR_INST + 1, 4, gl.FLOAT, gl.FALSE, INST_STRIDE, base + 16);
    f.glVertexAttribPointer(ATTR_INST + 2, 4, gl.FLOAT, gl.FALSE, INST_STRIDE, base + 32);
    f.glVertexAttribPointer(ATTR_INST + 3, 4, gl.UNSIGNED_BYTE, gl.TRUE, INST_STRIDE, base + 48);
    f.glVertexAttribPointer(ATTR_INST + 4, 4, gl.UNSIGNED_BYTE, gl.TRUE, INST_STRIDE, base + 52);
}

fn setupAttribs(format: u32, vbo: u32) void {
    const st = vertexStride(format);
    f.glBindBuffer(gl.ARRAY_BUFFER, vbo);
    switch (format) {
        api.VF_STATIC, api.VF_SKINNED => {
            attrib(0, 3, gl.FLOAT, false, st, 0);
            attrib(1, 4, gl.UNSIGNED_BYTE, true, st, 12);
            attrib(2, 4, gl.UNSIGNED_BYTE, true, st, 16);
            attrib(3, 2, gl.FLOAT, false, st, 20);
            attrib(4, 4, gl.UNSIGNED_BYTE, true, st, 28);
            if (format == api.VF_SKINNED) {
                f.glEnableVertexAttribArray(5);
                f.glVertexAttribIPointer(5, 4, gl.UNSIGNED_BYTE, int(st), 32);
                attrib(6, 4, gl.UNSIGNED_BYTE, true, st, 36);
            } else {
                f.glBindBuffer(gl.ARRAY_BUFFER, s.inst_vbo);
                var i: u32 = 0;
                while (i < 5) : (i += 1) {
                    f.glEnableVertexAttribArray(ATTR_INST + i);
                    f.glVertexAttribDivisor(ATTR_INST + i, 1);
                }
                pointInstances(0);
            }
        },
        api.VF_UI => {
            attrib(0, 2, gl.FLOAT, false, st, 0);
            attrib(3, 2, gl.FLOAT, false, st, 8);
            attrib(2, 4, gl.UNSIGNED_BYTE, true, st, 16);
        },
        else => {},
    }
}

fn uploadBuffer(target: u32, cap: *usize, bytes: usize, data: *const anyopaque, dynamic: bool) void {
    if (!dynamic) {
        f.glBufferData(target, size(bytes), data, gl.STATIC_DRAW);
        s.mem_bytes -|= cap.*;
        cap.* = bytes;
        s.mem_bytes += bytes;
        return;
    }
    if (bytes > cap.*) {
        const grown = @max(bytes + bytes / 2, 1024);
        s.mem_bytes -|= cap.*;
        cap.* = grown;
        s.mem_bytes += grown;
    }
    f.glBufferData(target, size(cap.*), null, gl.DYNAMIC_DRAW);
    f.glBufferSubData(target, 0, size(bytes), data);
}

fn uploadMesh(m: *Mesh, desc: *const api.MeshDesc) u32 {
    const st = vertexStride(desc.format);
    if (st == 0 or desc.vertex_count == 0) return api.ERR_ARG;
    const vptr = desc.vertices orelse return api.ERR_ARG;
    const vbytes = @as(u64, desc.vertex_count) * st;
    if (vbytes > 0x7FFF_FFFF) return api.ERR_ARG;
    var ibytes: u64 = 0;
    var iptr: ?[*]const u8 = null;
    if (desc.index_count > 0) {
        if (desc.index_size != 2 and desc.index_size != 4) return api.ERR_ARG;
        iptr = desc.indices orelse return api.ERR_ARG;
        ibytes = @as(u64, desc.index_count) * desc.index_size;
        if (ibytes > 0x7FFF_FFFF) return api.ERR_ARG;
    }
    _ = drainErrors();
    if (m.vao != 0 and m.format != desc.format) {
        f.glDeleteVertexArrays(1, &m.vao);
        if (s.cur_vao == m.vao) s.cur_vao = 0;
        m.vao = 0;
    }
    const fresh = m.vao == 0;
    if (fresh) {
        f.glGenVertexArrays(1, &m.vao);
        if (m.vbo == 0) f.glGenBuffers(1, &m.vbo);
        if (m.vao == 0 or m.vbo == 0) return api.ERR_FAIL;
    }
    const dynamic = desc.dynamic != 0;
    bindVao(m.vao);
    f.glBindBuffer(gl.ARRAY_BUFFER, m.vbo);
    uploadBuffer(gl.ARRAY_BUFFER, &m.vb_cap, @intCast(vbytes), @ptrCast(vptr), dynamic);
    if (iptr) |ip| {
        if (m.ibo == 0) f.glGenBuffers(1, &m.ibo);
        if (m.ibo == 0) return api.ERR_FAIL;
        f.glBindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.ibo);
        uploadBuffer(gl.ELEMENT_ARRAY_BUFFER, &m.ib_cap, @intCast(ibytes), @ptrCast(ip), dynamic);
    }
    if (fresh) {
        setupAttribs(desc.format, m.vbo);
        m.inst_base = 0;
    }
    m.format = desc.format;
    m.vertex_count = desc.vertex_count;
    m.index_count = if (iptr != null) desc.index_count else 0;
    m.index_size = desc.index_size;
    m.index_type = if (desc.index_size == 2) gl.UNSIGNED_SHORT else gl.UNSIGNED_INT;
    if (drainErrors()) return api.ERR_OOM;
    return api.OK;
}

fn releaseMesh(m: *Mesh) void {
    if (m.vao != 0) {
        f.glDeleteVertexArrays(1, &m.vao);
        if (s.cur_vao == m.vao) s.cur_vao = 0;
    }
    if (m.vbo != 0) f.glDeleteBuffers(1, &m.vbo);
    if (m.ibo != 0) f.glDeleteBuffers(1, &m.ibo);
    s.mem_bytes -|= m.vb_cap + m.ib_cap;
    m.* = .{};
}

fn destroyTarget(t: *Target) void {
    if (t.fbo != 0) {
        f.glDeleteFramebuffers(1, &t.fbo);
        if (s.cur_fb == t.fbo) s.cur_fb = 0;
    }
    deleteTex(&t.tex);
    if (t.depth != 0) f.glDeleteRenderbuffers(1, &t.depth);
    s.mem_bytes -|= t.bytes;
    t.* = .{};
}

fn finishTarget(t: *Target) bool {
    const ok = f.glCheckFramebufferStatus(gl.FRAMEBUFFER) == gl.FRAMEBUFFER_COMPLETE;
    if (!ok or drainErrors()) {
        destroyTarget(t);
        return false;
    }
    s.mem_bytes += t.bytes;
    return true;
}

fn makeColorTarget(t: *Target, width: u32, height: u32, internal: u32, bpp: u32, with_depth: bool) bool {
    destroyTarget(t);
    _ = drainErrors();
    t.width = @max(width, 1);
    t.height = @max(height, 1);
    f.glGenTextures(1, &t.tex);
    editTex(t.tex);
    f.glTexImage2D(gl.TEXTURE_2D, 0, @intCast(internal), int(t.width), int(t.height), 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, 0);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, @intCast(gl.LINEAR));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, @intCast(gl.LINEAR));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, @intCast(gl.CLAMP_TO_EDGE));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, @intCast(gl.CLAMP_TO_EDGE));
    f.glGenFramebuffers(1, &t.fbo);
    bindFb(t.fbo);
    f.glFramebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t.tex, 0);
    t.bytes = @as(u64, t.width) * t.height * bpp;
    if (with_depth) {
        f.glGenRenderbuffers(1, &t.depth);
        f.glBindRenderbuffer(gl.RENDERBUFFER, t.depth);
        f.glRenderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, int(t.width), int(t.height));
        f.glFramebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, t.depth);
        t.bytes += @as(u64, t.width) * t.height * 4;
    }
    return finishTarget(t);
}

fn makeDepthTexture(width: u32, height: u32) u32 {
    var tex: u32 = 0;
    f.glGenTextures(1, &tex);
    if (tex == 0) return 0;
    editTex(tex);
    f.glTexImage2D(gl.TEXTURE_2D, 0, @intCast(gl.DEPTH_COMPONENT24), int(width), int(height), 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, 0);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, @intCast(gl.LINEAR));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, @intCast(gl.LINEAR));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, @intCast(gl.CLAMP_TO_EDGE));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, @intCast(gl.CLAMP_TO_EDGE));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, @intCast(gl.COMPARE_REF_TO_TEXTURE));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, @intCast(gl.LEQUAL));
    return tex;
}

fn makeShadowTarget(sz: u32) bool {
    destroyTarget(&s.shadow);
    if (sz == 0) return true;
    const edge = @min(sz, s.max_tex / 2);
    if (edge < 16) return false;
    _ = drainErrors();
    const t = &s.shadow;
    t.width = edge * 2;
    t.height = edge;
    t.tex = makeDepthTexture(t.width, t.height);
    if (t.tex == 0) return false;
    f.glGenFramebuffers(1, &t.fbo);
    bindFb(t.fbo);
    f.glFramebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, t.tex, 0);
    f.glDrawBuffer(gl.NONE);
    f.glReadBuffer(gl.NONE);
    t.bytes = @as(u64, t.width) * t.height * 4;
    return finishTarget(t);
}

fn scaled(v: u32) u32 {
    const x = @as(f32, @floatFromInt(v)) * std.math.clamp(s.cfg.render_scale, 0.25, 2.0);
    const r: u32 = @round(@max(x, 1));
    return @min(r, s.max_tex);
}

fn rebuildTargets() u32 {
    s.rw = scaled(s.width);
    s.rh = scaled(s.height);
    const wide = s.cfg.quality >= 2;
    if (!makeColorTarget(&s.hdr, s.rw, s.rh, if (wide) gl.RGBA16F else gl.R11F_G11F_B10F, if (wide) 8 else 4, true)) return api.ERR_FAIL;
    destroyTarget(&s.ldr);
    if (s.cfg.flags & api.GFX_FLAG_FXAA != 0) {
        if (!makeColorTarget(&s.ldr, s.rw, s.rh, gl.RGBA8, 4, false)) return api.ERR_FAIL;
    }
    destroyTarget(&s.bloom_a);
    destroyTarget(&s.bloom_b);
    if (s.cfg.flags & api.GFX_FLAG_BLOOM != 0) {
        const bw = @max(s.rw / 4, 1);
        const bh = @max(s.rh / 4, 1);
        if (!makeColorTarget(&s.bloom_a, bw, bh, gl.R11F_G11F_B10F, 4, false) or !makeColorTarget(&s.bloom_b, bw, bh, gl.R11F_G11F_B10F, 4, false)) {
            destroyTarget(&s.bloom_a);
            destroyTarget(&s.bloom_b);
        }
    }
    bindFb(0);
    return api.OK;
}

fn hasExtension(name: []const u8) bool {
    var n: i32 = 0;
    f.glGetIntegerv(gl.NUM_EXTENSIONS, &n);
    var i: u32 = 0;
    while (i < @as(u32, @intCast(@max(n, 0)))) : (i += 1) {
        const e = f.glGetStringi(gl.EXTENSIONS, i) orelse continue;
        const len = w.cstrLen(e);
        if (std.mem.eql(u8, e[0..len], name)) return true;
    }
    return false;
}

fn applyVsync() void {
    if (s.swap_interval) |si| _ = si(if (s.cfg.vsync != 0) 1 else 0);
}

pub fn init(hwnd: w.HWND, cfg: *const api.GfxConfig, info: *api.GfxInfo) u32 {
    if (s.ready) shutdown();
    s = .{};
    s.cfg = cfg.*;
    s.hwnd = hwnd;
    const dc = w.GetDC(hwnd) orelse return api.ERR_FAIL;
    s.dc = dc;
    const ctx = createContext(dc) orelse return api.ERR_UNSUPPORTED;
    s.ctx = ctx;
    if (gl.wglMakeCurrent(dc, ctx) == 0) return api.ERR_UNSUPPORTED;
    if (!gl.load(&f)) return api.ERR_UNSUPPORTED;
    if (gl.proc("wglSwapIntervalEXT")) |p| s.swap_interval = @ptrCast(p);
    if (hasExtension("GL_ARB_base_instance")) {
        if (gl.proc("glDrawElementsInstancedBaseInstance")) |pe| {
            if (gl.proc("glDrawArraysInstancedBaseInstance")) |pa| {
                s.draw_elements_base = @ptrCast(pe);
                s.draw_arrays_base = @ptrCast(pa);
            }
        }
    }

    var max_tex: i32 = 0;
    f.glGetIntegerv(gl.MAX_TEXTURE_SIZE, &max_tex);
    s.max_tex = @intCast(std.math.clamp(max_tex, 1024, 16384));
    if (hasExtension("GL_EXT_texture_filter_anisotropic") or hasExtension("GL_ARB_texture_filter_anisotropic")) {
        var a: f32 = 0;
        f.glGetFloatv(gl.MAX_TEXTURE_MAX_ANISOTROPY, &a);
        s.aniso_max = a;
    }

    info.max_texture_size = s.max_tex;
    @memset(&info.adapter, 0);
    if (f.glGetString(gl.RENDERER)) |r| {
        const len = @min(w.cstrLen(r), info.adapter.len - 1);
        @memcpy(info.adapter[0..len], r[0..len]);
    }

    f.glPixelStorei(gl.UNPACK_ALIGNMENT, 1);
    f.glPixelStorei(gl.PACK_ALIGNMENT, 1);
    f.glFrontFace(gl.CCW);
    f.glCullFace(gl.BACK);
    f.glDepthFunc(gl.LEQUAL);
    f.glDisable(gl.DITHER);
    f.glClearDepth(1.0);

    for (&s.progs, &prog_defs) |*p, *d| {
        p.* = buildProgram(d) orelse return api.ERR_UNSUPPORTED;
    }

    f.glGenBuffers(1, &s.frame_ubo);
    f.glGenBuffers(1, &s.inst_vbo);
    f.glGenVertexArrays(1, &s.empty_vao);
    if (s.frame_ubo == 0 or s.inst_vbo == 0 or s.empty_vao == 0) return api.ERR_FAIL;
    f.glBindBuffer(gl.UNIFORM_BUFFER, s.frame_ubo);
    f.glBufferData(gl.UNIFORM_BUFFER, @sizeOf(FrameBlock), null, gl.STREAM_DRAW);
    f.glBindBufferBase(gl.UNIFORM_BUFFER, 0, s.frame_ubo);
    s.inst_cap = 64 * 1024;
    f.glBindBuffer(gl.ARRAY_BUFFER, s.inst_vbo);
    f.glBufferData(gl.ARRAY_BUFFER, size(s.inst_cap), null, gl.STREAM_DRAW);
    s.mem_bytes += s.inst_cap;

    f.glGenTextures(1, &s.white);
    if (s.white == 0) return api.ERR_FAIL;
    editTex(s.white);
    const white_px = [4]u8{ 255, 255, 255, 255 };
    f.glTexImage2D(gl.TEXTURE_2D, 0, @intCast(gl.RGBA8), 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, &white_px);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, 0);
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, @intCast(gl.NEAREST));
    f.glTexParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, @intCast(gl.NEAREST));
    s.dummy_shadow = makeDepthTexture(1, 1);
    if (s.dummy_shadow == 0) return api.ERR_FAIL;

    s.width = @max(cfg.width, 1);
    s.height = @max(cfg.height, 1);
    const r = rebuildTargets();
    if (r != api.OK) return r;
    _ = makeShadowTarget(cfg.shadow_size);
    bindFb(0);
    applyVsync();
    if (drainErrors()) return api.ERR_FAIL;
    s.gl_error = false;
    s.ready = true;
    return api.OK;
}

pub fn shutdown() void {
    if (s.ctx) |ctx| {
        _ = gl.wglMakeCurrent(null, null);
        _ = gl.wglDeleteContext(ctx);
    }
    if (s.dc) |dc| {
        if (s.hwnd) |h| _ = w.ReleaseDC(h, dc);
    }
    s.meshes.deinit();
    s.textures.deinit();
    s.materials.deinit();
    s.bones.deinit(gpa);
    s = .{};
}

pub fn resize(width: u32, height: u32) u32 {
    if (!s.ready) return api.ERR_FAIL;
    if (width == 0 or height == 0) return api.OK;
    if (width == s.width and height == s.height) return api.OK;
    s.width = width;
    s.height = height;
    return rebuildTargets();
}

pub fn setConfig(cfg: *const api.GfxConfig) u32 {
    if (!s.ready) return api.ERR_FAIL;
    const old = s.cfg;
    s.cfg = cfg.*;
    if (old.vsync != cfg.vsync) applyVsync();
    if (old.quality != cfg.quality) {
        for (s.textures.items.items) |*t| {
            if (!t.alive) continue;
            editTex(t.id);
            applyAniso(t);
        }
    }
    if (cfg.width > 0 and cfg.height > 0) {
        s.width = cfg.width;
        s.height = cfg.height;
    }
    var r: u32 = api.OK;
    const wide_changed = (old.quality >= 2) != (cfg.quality >= 2);
    if (wide_changed or old.render_scale != cfg.render_scale or old.flags != cfg.flags or old.width != cfg.width or old.height != cfg.height) {
        r = rebuildTargets();
    }
    if (old.shadow_size != cfg.shadow_size) _ = makeShadowTarget(cfg.shadow_size);
    bindFb(0);
    return r;
}

pub fn meshCreate(desc: *const api.MeshDesc) u32 {
    if (!s.ready) return 0;
    var m: Mesh = .{ .alive = true };
    if (uploadMesh(&m, desc) != api.OK) {
        releaseMesh(&m);
        return 0;
    }
    const h = s.meshes.add(m);
    if (h == 0) releaseMesh(&m);
    return h;
}

pub fn meshUpdate(handle: u32, desc: *const api.MeshDesc) u32 {
    if (!s.ready) return api.ERR_FAIL;
    const m = s.meshes.get(handle) orelse return api.ERR_ARG;
    return uploadMesh(m, desc);
}

pub fn meshDestroy(handle: u32) void {
    if (!s.ready) return;
    const m = s.meshes.get(handle) orelse return;
    releaseMesh(m);
    s.meshes.remove(handle);
}

pub fn textureCreate(desc: *const api.TextureDesc) u32 {
    if (!s.ready) return 0;
    var t: Texture = .{ .alive = true };
    f.glGenTextures(1, &t.id);
    if (t.id == 0) return 0;
    if (uploadTexture(&t, desc, desc.wrap) != api.OK) {
        deleteTex(&t.id);
        s.mem_bytes -|= t.bytes;
        return 0;
    }
    const h = s.textures.add(t);
    if (h == 0) {
        deleteTex(&t.id);
        s.mem_bytes -|= t.bytes;
    }
    return h;
}

pub fn textureUpdate(handle: u32, desc: *const api.TextureDesc) u32 {
    if (!s.ready) return api.ERR_FAIL;
    const t = s.textures.get(handle) orelse return api.ERR_ARG;
    return uploadTexture(t, desc, desc.wrap);
}

pub fn textureDestroy(handle: u32) void {
    if (!s.ready) return;
    const t = s.textures.get(handle) orelse return;
    deleteTex(&t.id);
    s.mem_bytes -|= t.bytes;
    s.textures.remove(handle);
}

fn validMaterial(desc: *const api.MaterialDesc) bool {
    return desc.program >= api.PROG_LIT and desc.program <= api.PROG_UI and desc.blend <= api.BLEND_CUTOUT;
}

pub fn materialCreate(desc: *const api.MaterialDesc) u32 {
    if (!s.ready or !validMaterial(desc)) return 0;
    return s.materials.add(.{ .alive = true, .d = desc.* });
}

pub fn materialUpdate(handle: u32, desc: *const api.MaterialDesc) u32 {
    if (!s.ready) return api.ERR_FAIL;
    if (!validMaterial(desc)) return api.ERR_ARG;
    const m = s.materials.get(handle) orelse return api.ERR_ARG;
    m.d = desc.*;
    if (s.cur_mat == handle) s.cur_mat = 0;
    return api.OK;
}

pub fn materialDestroy(handle: u32) void {
    if (!s.ready) return;
    s.materials.remove(handle);
    if (s.cur_mat == handle) s.cur_mat = 0;
}

pub fn beginFrame(fc: *const api.FrameConstants) u32 {
    if (!s.ready) return api.ERR_FAIL;
    s.block.fc = fc.*;
    if (s.shadow.fbo == 0) s.block.fc.shadow_params[2] = 0;
    const edge: f32 = @floatFromInt(@max(s.shadow.height, 1));
    const soft: f32 = if (s.cfg.flags & api.GFX_FLAG_SOFT_SHADOWS != 0) 1 else 0;
    s.block.shadow_info = .{ 0.5 / edge, 1.0 / edge, soft, edge };
    f.glBindBuffer(gl.UNIFORM_BUFFER, s.frame_ubo);
    f.glBufferData(gl.UNIFORM_BUFFER, @sizeOf(FrameBlock), &s.block, gl.STREAM_DRAW);
    s.inst_count = 0;
    s.bones.clearRetainingCapacity();
    s.frame_draws = 0;
    s.frame_tris = 0;
    s.stage = STAGE_NONE;
    s.pass = PASS_NONE;
    s.skip_pass = false;
    s.shadow_cleared = false;
    s.in_frame = true;
    return api.OK;
}

pub fn setInstances(data: [*]const api.Instance, count: u32) u32 {
    if (!s.ready or !s.in_frame) return api.ERR_FAIL;
    s.inst_count = 0;
    if (count == 0) return api.OK;
    const bytes = @as(u64, count) * INST_STRIDE;
    if (bytes > 0x7FFF_FFFF) return api.ERR_ARG;
    const n: usize = @intCast(bytes);
    if (n > s.inst_cap) {
        var cap = @max(s.inst_cap, 1024);
        while (cap < n) cap *= 2;
        s.mem_bytes -|= s.inst_cap;
        s.inst_cap = cap;
        s.mem_bytes += cap;
    }
    f.glBindBuffer(gl.ARRAY_BUFFER, s.inst_vbo);
    f.glBufferData(gl.ARRAY_BUFFER, size(s.inst_cap), null, gl.STREAM_DRAW);
    f.glBufferSubData(gl.ARRAY_BUFFER, 0, size(n), @ptrCast(data));
    s.inst_count = count;
    return api.OK;
}

pub fn setBones(data: [*]const api.Bone, count: u32) u32 {
    if (!s.ready or !s.in_frame) return api.ERR_FAIL;
    s.bones.clearRetainingCapacity();
    s.bones.appendSlice(gpa, data[0..count]) catch return api.ERR_OOM;
    return api.OK;
}

fn beginScene() void {
    f.glDisable(gl.POLYGON_OFFSET_FILL);
    bindFb(s.hdr.fbo);
    f.glViewport(0, 0, int(s.rw), int(s.rh));
    setDepthWrite(true);
    f.glClear(gl.DEPTH_BUFFER_BIT);
    setDepthTest(true);
    bindTex(UNIT_SHADOW, if (s.shadow.tex != 0) s.shadow.tex else s.dummy_shadow);
    s.stage = STAGE_SCENE;
}

fn drawFullscreen() void {
    bindVao(s.empty_vao);
    f.glDrawArrays(gl.TRIANGLES, 0, 3);
}

fn drawSky() void {
    if (s.stage < STAGE_SCENE) beginScene();
    useProgram(P_SKY);
    setBlend(api.BLEND_OPAQUE);
    setCull(false);
    setDepthWrite(false);
    setDepthTest(true);
    drawFullscreen();
    s.stage = STAGE_SKY;
}

fn postPass(prog: u32, fb: u32, width: u32, height: u32, src: u32, tx: [4]f32) void {
    bindFb(fb);
    f.glViewport(0, 0, int(width), int(height));
    useProgram(prog);
    bindTex(0, src);
    const p = &s.progs[prog];
    if (p.texel >= 0) f.glUniform4f(p.texel, tx[0], tx[1], tx[2], tx[3]);
    drawFullscreen();
}

fn post() void {
    if (s.stage < STAGE_SKY) drawSky();
    setBlend(api.BLEND_OPAQUE);
    setCull(false);
    setDepthTest(false);
    setDepthWrite(false);
    const bloom = s.bloom_a.fbo != 0 and s.bloom_b.fbo != 0;
    if (bloom) {
        const a = &s.bloom_a;
        const bx = 1.0 / @as(f32, @floatFromInt(a.width));
        const by = 1.0 / @as(f32, @floatFromInt(a.height));
        postPass(P_BRIGHT, a.fbo, a.width, a.height, s.hdr.tex, .{ 1.0 / @as(f32, @floatFromInt(s.rw)), 1.0 / @as(f32, @floatFromInt(s.rh)), 0, 0 });
        postPass(P_BLUR, s.bloom_b.fbo, a.width, a.height, a.tex, .{ bx, by, 1, 0 });
        postPass(P_BLUR, a.fbo, a.width, a.height, s.bloom_b.tex, .{ bx, by, 0, 1 });
        bindTex(1, a.tex);
    }
    const tone: u32 = if (bloom) P_TONEMAP_BLOOM else P_TONEMAP;
    const rx = 1.0 / @as(f32, @floatFromInt(s.rw));
    const ry = 1.0 / @as(f32, @floatFromInt(s.rh));
    if (s.ldr.fbo != 0) {
        postPass(tone, s.ldr.fbo, s.rw, s.rh, s.hdr.tex, .{ rx, ry, 0, 0 });
        postPass(P_FXAA, 0, s.width, s.height, s.ldr.tex, .{ rx, ry, 0, 0 });
    } else {
        postPass(tone, 0, s.width, s.height, s.hdr.tex, .{ rx, ry, 0, 0 });
    }
    s.stage = STAGE_POST;
}

pub fn beginPass(pass: u32) u32 {
    if (!s.ready or !s.in_frame) return api.ERR_FAIL;
    s.skip_pass = false;
    switch (pass) {
        api.PASS_SHADOW0, api.PASS_SHADOW1 => {
            if (s.stage != STAGE_NONE) return api.ERR_ARG;
            s.pass = pass;
            if (s.shadow.fbo == 0) {
                s.skip_pass = true;
                return api.OK;
            }
            const edge = s.shadow.height;
            const cascade = pass - api.PASS_SHADOW0;
            bindFb(s.shadow.fbo);
            setDepthWrite(true);
            setDepthTest(true);
            if (!s.shadow_cleared) {
                f.glViewport(0, 0, int(s.shadow.width), int(edge));
                f.glClear(gl.DEPTH_BUFFER_BIT);
                s.shadow_cleared = true;
            }
            f.glViewport(int(cascade * edge), 0, int(edge), int(edge));
            f.glEnable(gl.POLYGON_OFFSET_FILL);
            f.glPolygonOffset(1.5, 2.0);
            for ([_]u32{ P_SH_STATIC, P_SH_SKINNED, P_SH_FOLIAGE, P_SH_CUTOUT }) |p| {
                useProgram(p);
                f.glUniform1i(s.progs[p].cascade, int(cascade));
            }
        },
        api.PASS_OPAQUE => {
            if (s.stage >= STAGE_SCENE) return api.ERR_ARG;
            beginScene();
            s.pass = pass;
        },
        api.PASS_TRANSPARENT => {
            if (s.stage >= STAGE_SKY) return api.ERR_ARG;
            drawSky();
            s.pass = pass;
        },
        api.PASS_UI => {
            if (s.stage >= STAGE_POST) return api.ERR_ARG;
            post();
            bindFb(0);
            f.glViewport(0, 0, int(s.width), int(s.height));
            setDepthTest(false);
            setDepthWrite(false);
            s.cur_mat = 0;
            s.pass = pass;
        },
        else => return api.ERR_ARG,
    }
    return api.OK;
}

fn programFor(program: u32, blend: u32, pass: u32) ?u32 {
    return switch (pass) {
        api.PASS_SHADOW0, api.PASS_SHADOW1 => switch (program) {
            api.PROG_LIT, api.PROG_UNLIT => if (blend == api.BLEND_CUTOUT) P_SH_CUTOUT else P_SH_STATIC,
            api.PROG_TERRAIN => P_SH_STATIC,
            api.PROG_SKINNED => P_SH_SKINNED,
            api.PROG_FOLIAGE => P_SH_FOLIAGE,
            else => null,
        },
        api.PASS_OPAQUE, api.PASS_TRANSPARENT => switch (program) {
            api.PROG_LIT => P_LIT,
            api.PROG_SKINNED => P_SKINNED,
            api.PROG_TERRAIN => P_TERRAIN,
            api.PROG_GLASS => P_GLASS,
            api.PROG_WATER => P_WATER,
            api.PROG_FOLIAGE => P_FOLIAGE,
            api.PROG_UNLIT => P_UNLIT,
            else => null,
        },
        api.PASS_UI => if (program == api.PROG_UI) P_UI else null,
        else => null,
    };
}

fn textureId(handle: u32) u32 {
    const t = s.textures.get(handle) orelse return s.white;
    return t.id;
}

fn applyMaterial(handle: u32, prog: u32, m: *const api.MaterialDesc) void {
    const shadow = s.pass == api.PASS_SHADOW0 or s.pass == api.PASS_SHADOW1;
    setCull(m.cull == 0 and s.pass != api.PASS_UI);
    if (shadow) {
        setBlend(api.BLEND_OPAQUE);
        setDepthWrite(true);
    } else {
        setBlend(m.blend);
        if (s.pass != api.PASS_UI) setDepthWrite(m.depth_write != 0);
    }
    if (s.cur_mat == handle) return;
    const p = &s.progs[prog];
    if (p.params0 >= 0) f.glUniform4fv(p.params0, 1, &m.params0);
    if (p.params1 >= 0) f.glUniform4fv(p.params1, 1, &m.params1);
    if (p.flags >= 0) {
        f.glUniform4f(p.flags, if (m.blend == api.BLEND_CUTOUT) 1 else 0, if (m.blend == api.BLEND_ADD) 1 else 0, 0, 0);
    }
    const slots: u32 = if (prog == P_TERRAIN) 4 else 1;
    var i: u32 = 0;
    while (i < slots) : (i += 1) bindTex(i, textureId(m.textures[i]));
    s.cur_mat = handle;
}

fn drawOne(d: *const api.Draw) bool {
    const m = s.meshes.get(d.mesh) orelse return false;
    const mat = s.materials.get(d.material) orelse return false;
    const prog = programFor(mat.d.program, mat.d.blend, s.pass) orelse return true;
    const want: u32 = switch (mat.d.program) {
        api.PROG_SKINNED => api.VF_SKINNED,
        api.PROG_UI => api.VF_UI,
        else => api.VF_STATIC,
    };
    if (m.format != want) return false;

    var instances: u32 = 1;
    if (want == api.VF_STATIC) {
        if (d.instance_count == 0) return true;
        if (@as(u64, d.instance_first) + d.instance_count > s.inst_count) return false;
        instances = d.instance_count;
    } else if (want == api.VF_SKINNED) {
        const bc = @min(d.bone_count, api.MAX_BONES_PER_DRAW);
        if (bc == 0 or @as(u64, d.bone_first) + bc > s.bones.items.len) return false;
    }
    const total = if (m.index_count > 0) m.index_count else m.vertex_count;
    if (d.first_index > total) return false;
    const count = if (d.index_count == 0) total - d.first_index else d.index_count;
    if (@as(u64, d.first_index) + count > total) return false;
    if (count == 0) return true;

    useProgram(prog);
    applyMaterial(d.material, prog, &mat.d);
    bindVao(m.vao);
    var base: u32 = 0;
    if (want == api.VF_STATIC) {
        if (s.draw_elements_base != null) {
            base = d.instance_first;
        } else if (m.inst_base != d.instance_first) {
            pointInstances(d.instance_first);
            m.inst_base = d.instance_first;
        }
    } else if (want == api.VF_SKINNED) {
        const bc = @min(d.bone_count, api.MAX_BONES_PER_DRAW);
        const bones = s.bones.items[d.bone_first..][0..bc];
        f.glUniform4fv(s.progs[prog].bones, int(bc * 3), @ptrCast(bones.ptr));
    }
    const offset = @as(usize, d.first_index) * m.index_size;
    if (base != 0) {
        if (m.index_count > 0) {
            if (s.draw_elements_base) |dr| dr(gl.TRIANGLES, int(count), m.index_type, offset, int(instances), base);
        } else {
            if (s.draw_arrays_base) |dr| dr(gl.TRIANGLES, int(d.first_index), int(count), int(instances), base);
        }
    } else if (m.index_count > 0) {
        f.glDrawElementsInstanced(gl.TRIANGLES, int(count), m.index_type, offset, int(instances));
    } else {
        f.glDrawArraysInstanced(gl.TRIANGLES, int(d.first_index), int(count), int(instances));
    }
    s.frame_draws +%= 1;
    s.frame_tris +%= (count / 3) *% instances;
    return true;
}

pub fn draw(draws: [*]const api.Draw, count: u32) u32 {
    if (!s.ready or !s.in_frame or s.pass == PASS_NONE) return api.ERR_FAIL;
    if (s.skip_pass or count == 0) return api.OK;
    f.glBindBuffer(gl.ARRAY_BUFFER, s.inst_vbo);
    var ok = true;
    for (draws[0..count]) |*d| {
        if (!drawOne(d)) ok = false;
    }
    return if (ok) api.OK else api.ERR_ARG;
}

pub fn capture(out: [*]u8, cap: u32, width: *u32, height: *u32) u32 {
    width.* = 0;
    height.* = 0;
    if (!s.ready) return api.ERR_FAIL;
    const row: usize = @as(usize, s.width) * 4;
    const bytes = row * s.height;
    if (bytes > cap) return api.ERR_ARG;
    _ = drainErrors();
    bindFb(0);
    f.glReadBuffer(gl.BACK);
    f.glReadPixels(0, 0, int(s.width), int(s.height), gl.RGBA, gl.UNSIGNED_BYTE, @ptrCast(out));
    if (drainErrors()) return api.ERR_FAIL;
    const buf = out[0..bytes];
    var top: usize = 0;
    var bottom: usize = s.height;
    while (top + 1 < bottom) {
        bottom -= 1;
        const a = buf[top * row ..][0..row];
        const b = buf[bottom * row ..][0..row];
        for (a, b) |*x, *y| {
            const t = x.*;
            x.* = y.*;
            y.* = t;
        }
        top += 1;
    }
    var i: usize = 3;
    while (i < bytes) : (i += 4) buf[i] = 255;
    width.* = s.width;
    height.* = s.height;
    return api.OK;
}

pub fn endFrame() u32 {
    if (!s.ready) return api.ERR_FAIL;
    if (s.in_frame and s.stage < STAGE_POST) post();
    s.in_frame = false;
    s.last_draws = s.frame_draws;
    s.last_tris = s.frame_tris;
    const dc = s.dc orelse return api.ERR_FAIL;
    const swapped = gl.SwapBuffers(dc) != 0;
    const failed = drainErrors() or s.gl_error;
    s.gl_error = false;
    if (!swapped or failed) return api.ERR_FAIL;
    return api.OK;
}

pub fn stats(out: *api.GfxStats) void {
    out.* = .{
        .draw_calls = s.last_draws,
        .triangles = s.last_tris,
        .meshes = s.meshes.live,
        .textures = s.textures.live,
        .gpu_memory_kb = @intCast(@min(s.mem_bytes / 1024, 0xFFFF_FFFF)),
        .pad = @splat(0),
    };
}
