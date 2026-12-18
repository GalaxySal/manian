const std = @import("std");
const api = @import("../api.zig");
const w = @import("../win32.zig");
const backend = @import("backend.zig");

const HGLRC = *anyopaque;

const PixelFormatDescriptor = extern struct {
    nSize: u16,
    nVersion: u16,
    dwFlags: u32,
    iPixelType: u8,
    cColorBits: u8,
    cRedBits: u8,
    cRedShift: u8,
    cGreenBits: u8,
    cGreenShift: u8,
    cBlueBits: u8,
    cBlueShift: u8,
    cAlphaBits: u8,
    cAlphaShift: u8,
    cAccumBits: u8,
    cAccumRedBits: u8,
    cAccumGreenBits: u8,
    cAccumBlueBits: u8,
    cAccumAlphaBits: u8,
    cDepthBits: u8,
    cStencilBits: u8,
    cAuxBuffers: u8,
    iLayerType: u8,
    bReserved: u8,
    dwLayerMask: u32,
    dwVisibleMask: u32,
    dwDamageMask: u32,
};

extern "gdi32" fn ChoosePixelFormat(dc: w.HDC, pfd: *const PixelFormatDescriptor) callconv(.winapi) i32;
extern "gdi32" fn SetPixelFormat(dc: w.HDC, format: i32, pfd: *const PixelFormatDescriptor) callconv(.winapi) w.BOOL;
extern "gdi32" fn DescribePixelFormat(dc: w.HDC, format: i32, size: u32, pfd: ?*PixelFormatDescriptor) callconv(.winapi) i32;
extern "gdi32" fn GetPixelFormat(dc: w.HDC) callconv(.winapi) i32;
extern "gdi32" fn SwapBuffers(dc: w.HDC) callconv(.winapi) w.BOOL;

extern "opengl32" fn wglCreateContext(dc: w.HDC) callconv(.winapi) ?HGLRC;
extern "opengl32" fn wglDeleteContext(ctx: HGLRC) callconv(.winapi) w.BOOL;
extern "opengl32" fn wglMakeCurrent(dc: ?w.HDC, ctx: ?HGLRC) callconv(.winapi) w.BOOL;
extern "opengl32" fn wglGetProcAddress(name: [*:0]const u8) callconv(.winapi) ?*const anyopaque;

extern "opengl32" fn glGetString(name: u32) callconv(.winapi) ?[*:0]const u8;
extern "opengl32" fn glGetIntegerv(name: u32, data: [*]i32) callconv(.winapi) void;
extern "opengl32" fn glGetError() callconv(.winapi) u32;
extern "opengl32" fn glEnable(cap: u32) callconv(.winapi) void;
extern "opengl32" fn glDisable(cap: u32) callconv(.winapi) void;
extern "opengl32" fn glBlendFunc(src: u32, dst: u32) callconv(.winapi) void;
extern "opengl32" fn glDepthFunc(func: u32) callconv(.winapi) void;
extern "opengl32" fn glDepthMask(flag: u8) callconv(.winapi) void;
extern "opengl32" fn glCullFace(mode: u32) callconv(.winapi) void;
extern "opengl32" fn glFrontFace(mode: u32) callconv(.winapi) void;
extern "opengl32" fn glViewport(x: i32, y: i32, wd: i32, ht: i32) callconv(.winapi) void;
extern "opengl32" fn glScissor(x: i32, y: i32, wd: i32, ht: i32) callconv(.winapi) void;
extern "opengl32" fn glClear(mask: u32) callconv(.winapi) void;
extern "opengl32" fn glClearColor(r: f32, g: f32, b: f32, a: f32) callconv(.winapi) void;
extern "opengl32" fn glClearDepth(d: f64) callconv(.winapi) void;
extern "opengl32" fn glPixelStorei(name: u32, v: i32) callconv(.winapi) void;
extern "opengl32" fn glReadBuffer(mode: u32) callconv(.winapi) void;
extern "opengl32" fn glReadPixels(x: i32, y: i32, wd: i32, ht: i32, format: u32, ty: u32, data: *anyopaque) callconv(.winapi) void;
extern "opengl32" fn glGenTextures(n: i32, out: [*]u32) callconv(.winapi) void;
extern "opengl32" fn glDeleteTextures(n: i32, names: [*]const u32) callconv(.winapi) void;
extern "opengl32" fn glBindTexture(target: u32, name: u32) callconv(.winapi) void;
extern "opengl32" fn glTexParameteri(target: u32, name: u32, v: i32) callconv(.winapi) void;
extern "opengl32" fn glTexImage2D(target: u32, level: i32, internal: i32, wd: i32, ht: i32, border: i32, format: u32, ty: u32, data: ?*const anyopaque) callconv(.winapi) void;
extern "opengl32" fn glTexSubImage2D(target: u32, level: i32, x: i32, y: i32, wd: i32, ht: i32, format: u32, ty: u32, data: *const anyopaque) callconv(.winapi) void;

const Gl = struct {
    glGenBuffers: *const fn (i32, [*]u32) callconv(.winapi) void,
    glDeleteBuffers: *const fn (i32, [*]const u32) callconv(.winapi) void,
    glBindBuffer: *const fn (u32, u32) callconv(.winapi) void,
    glBufferData: *const fn (u32, isize, ?*const anyopaque, u32) callconv(.winapi) void,
    glBufferSubData: *const fn (u32, isize, isize, *const anyopaque) callconv(.winapi) void,
    glMapBufferRange: *const fn (u32, isize, isize, u32) callconv(.winapi) ?*anyopaque,
    glUnmapBuffer: *const fn (u32) callconv(.winapi) u8,
    glGenVertexArrays: *const fn (i32, [*]u32) callconv(.winapi) void,
    glDeleteVertexArrays: *const fn (i32, [*]const u32) callconv(.winapi) void,
    glBindVertexArray: *const fn (u32) callconv(.winapi) void,
    glEnableVertexAttribArray: *const fn (u32) callconv(.winapi) void,
    glVertexAttribPointer: *const fn (u32, i32, u32, u8, i32, usize) callconv(.winapi) void,
    glVertexAttribDivisor: *const fn (u32, u32) callconv(.winapi) void,
    glCreateShader: *const fn (u32) callconv(.winapi) u32,
    glShaderSource: *const fn (u32, i32, *const [*]const u8, *const i32) callconv(.winapi) void,
    glCompileShader: *const fn (u32) callconv(.winapi) void,
    glGetShaderiv: *const fn (u32, u32, *i32) callconv(.winapi) void,
    glGetShaderInfoLog: *const fn (u32, i32, ?*i32, [*]u8) callconv(.winapi) void,
    glDeleteShader: *const fn (u32) callconv(.winapi) void,
    glCreateProgram: *const fn () callconv(.winapi) u32,
    glAttachShader: *const fn (u32, u32) callconv(.winapi) void,
    glDetachShader: *const fn (u32, u32) callconv(.winapi) void,
    glLinkProgram: *const fn (u32) callconv(.winapi) void,
    glGetProgramiv: *const fn (u32, u32, *i32) callconv(.winapi) void,
    glGetProgramInfoLog: *const fn (u32, i32, ?*i32, [*]u8) callconv(.winapi) void,
    glDeleteProgram: *const fn (u32) callconv(.winapi) void,
    glUseProgram: *const fn (u32) callconv(.winapi) void,
    glGetUniformLocation: *const fn (u32, [*:0]const u8) callconv(.winapi) i32,
    glUniform1i: *const fn (i32, i32) callconv(.winapi) void,
    glUniform1f: *const fn (i32, f32) callconv(.winapi) void,
    glUniform4fv: *const fn (i32, i32, [*]const f32) callconv(.winapi) void,
    glActiveTexture: *const fn (u32) callconv(.winapi) void,
    glGenSamplers: *const fn (i32, [*]u32) callconv(.winapi) void,
    glDeleteSamplers: *const fn (i32, [*]const u32) callconv(.winapi) void,
    glBindSampler: *const fn (u32, u32) callconv(.winapi) void,
    glSamplerParameteri: *const fn (u32, u32, i32) callconv(.winapi) void,
    glSamplerParameterf: *const fn (u32, u32, f32) callconv(.winapi) void,
    glGenFramebuffers: *const fn (i32, [*]u32) callconv(.winapi) void,
    glDeleteFramebuffers: *const fn (i32, [*]const u32) callconv(.winapi) void,
    glBindFramebuffer: *const fn (u32, u32) callconv(.winapi) void,
    glFramebufferTexture2D: *const fn (u32, u32, u32, u32, i32) callconv(.winapi) void,
    glFramebufferRenderbuffer: *const fn (u32, u32, u32, u32) callconv(.winapi) void,
    glCheckFramebufferStatus: *const fn (u32) callconv(.winapi) u32,
    glGenRenderbuffers: *const fn (i32, [*]u32) callconv(.winapi) void,
    glDeleteRenderbuffers: *const fn (i32, [*]const u32) callconv(.winapi) void,
    glBindRenderbuffer: *const fn (u32, u32) callconv(.winapi) void,
    glRenderbufferStorage: *const fn (u32, u32, i32, i32) callconv(.winapi) void,
    glDrawElementsBaseVertex: *const fn (u32, i32, u32, usize, i32) callconv(.winapi) void,
    glDrawElementsInstancedBaseVertex: *const fn (u32, i32, u32, usize, i32, i32) callconv(.winapi) void,
    glGetStringi: *const fn (u32, u32) callconv(.winapi) ?[*:0]const u8,
};

const ChoosePixelFormatARB = *const fn (w.HDC, [*]const i32, ?[*]const f32, u32, *i32, *u32) callconv(.winapi) w.BOOL;
const CreateContextAttribsARB = *const fn (w.HDC, ?HGLRC, [*]const i32) callconv(.winapi) ?HGLRC;
const SwapIntervalEXT = *const fn (i32) callconv(.winapi) w.BOOL;
const GetGPUIDsAMD = *const fn (u32, ?[*]u32) callconv(.winapi) u32;
const GetGPUInfoAMD = *const fn (u32, i32, u32, u32, *anyopaque) callconv(.winapi) i32;

const PFD_DOUBLEBUFFER: u32 = 0x1;
const PFD_DRAW_TO_WINDOW: u32 = 0x4;
const PFD_SUPPORT_OPENGL: u32 = 0x20;

const WGL_DRAW_TO_WINDOW_ARB: i32 = 0x2001;
const WGL_ACCELERATION_ARB: i32 = 0x2003;
const WGL_SUPPORT_OPENGL_ARB: i32 = 0x2010;
const WGL_DOUBLE_BUFFER_ARB: i32 = 0x2011;
const WGL_PIXEL_TYPE_ARB: i32 = 0x2013;
const WGL_RED_BITS_ARB: i32 = 0x2015;
const WGL_GREEN_BITS_ARB: i32 = 0x2017;
const WGL_BLUE_BITS_ARB: i32 = 0x2019;
const WGL_ALPHA_BITS_ARB: i32 = 0x201B;
const WGL_DEPTH_BITS_ARB: i32 = 0x2022;
const WGL_STENCIL_BITS_ARB: i32 = 0x2023;
const WGL_FULL_ACCELERATION_ARB: i32 = 0x2027;
const WGL_TYPE_RGBA_ARB: i32 = 0x202B;
const WGL_CONTEXT_MAJOR_VERSION_ARB: i32 = 0x2091;
const WGL_CONTEXT_MINOR_VERSION_ARB: i32 = 0x2092;
const WGL_CONTEXT_PROFILE_MASK_ARB: i32 = 0x9126;
const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: i32 = 0x1;
const WGL_GPU_RAM_AMD: i32 = 0x21A3;

const GL_NO_ERROR: u32 = 0;
const GL_OUT_OF_MEMORY: u32 = 0x0505;
const GL_DEPTH_BUFFER_BIT: u32 = 0x100;
const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
const GL_TRIANGLES: u32 = 0x4;
const GL_ONE: u32 = 1;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_LEQUAL: u32 = 0x0203;
const GL_FRONT: u32 = 0x0404;
const GL_BACK: u32 = 0x0405;
const GL_CW: u32 = 0x0900;
const GL_CCW: u32 = 0x0901;
const GL_CULL_FACE: u32 = 0x0B44;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_BLEND: u32 = 0x0BE2;
const GL_SCISSOR_TEST: u32 = 0x0C11;
const GL_UNPACK_ALIGNMENT: u32 = 0x0CF5;
const GL_PACK_ALIGNMENT: u32 = 0x0D05;
const GL_MAX_TEXTURE_SIZE: u32 = 0x0D33;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_UNSIGNED_SHORT: u32 = 0x1403;
const GL_UNSIGNED_INT: u32 = 0x1405;
const GL_FLOAT: u32 = 0x1406;
const GL_HALF_FLOAT: u32 = 0x140B;
const GL_RED: u32 = 0x1903;
const GL_RGBA: u32 = 0x1908;
const GL_RENDERER: u32 = 0x1F01;
const GL_EXTENSIONS: u32 = 0x1F03;
const GL_NEAREST: i32 = 0x2600;
const GL_LINEAR: i32 = 0x2601;
const GL_NEAREST_MIPMAP_NEAREST: i32 = 0x2700;
const GL_LINEAR_MIPMAP_LINEAR: i32 = 0x2703;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_WRAP_S: u32 = 0x2802;
const GL_TEXTURE_WRAP_T: u32 = 0x2803;
const GL_REPEAT: i32 = 0x2901;
const GL_RGBA8: i32 = 0x8058;
const GL_CLAMP_TO_EDGE: i32 = 0x812F;
const GL_TEXTURE_BASE_LEVEL: u32 = 0x813C;
const GL_TEXTURE_MAX_LEVEL: u32 = 0x813D;
const GL_DEPTH_COMPONENT24: u32 = 0x81A6;
const GL_MAJOR_VERSION: u32 = 0x821B;
const GL_MINOR_VERSION: u32 = 0x821C;
const GL_NUM_EXTENSIONS: u32 = 0x821D;
const GL_R8: i32 = 0x8229;
const GL_R32F: i32 = 0x822E;
const GL_TEXTURE0: u32 = 0x84C0;
const GL_TEXTURE_MAX_ANISOTROPY: u32 = 0x84FE;
const GL_MAX_TEXTURE_MAX_ANISOTROPY: u32 = 0x84FF;
const GL_TEXTURE_FREE_MEMORY_ATI: u32 = 0x87FC;
const GL_RGBA16F: i32 = 0x881A;
const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
const GL_STATIC_DRAW: u32 = 0x88E4;
const GL_DYNAMIC_DRAW: u32 = 0x88E8;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;
const GL_INFO_LOG_LENGTH: u32 = 0x8B84;
const GL_READ_FRAMEBUFFER: u32 = 0x8CA8;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_DEPTH_ATTACHMENT: u32 = 0x8D00;
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_RENDERBUFFER: u32 = 0x8D41;
const GL_COPY_WRITE_BUFFER: u32 = 0x8F37;
const GL_GPU_MEMORY_INFO_DEDICATED_VIDMEM_NVX: u32 = 0x9047;
const GL_MAP_WRITE_BIT: u32 = 0x2;
const GL_MAP_INVALIDATE_RANGE_BIT: u32 = 0x4;
const GL_MAP_UNSYNCHRONIZED_BIT: u32 = 0x20;

const VC_COUNT: u32 = api.MAX_VS_CONSTS;
const PC_COUNT: u32 = api.MAX_PS_CONSTS;
const SLOTS: u32 = api.MAX_TEXTURE_SLOTS;
const INSTANCE_STRIDE: u32 = 64;
const NONE: u32 = 0xFFFFFFFF;

const Buffer = struct {
    name: u32,
    kind: u32,
    size: u32,
    dynamic: bool,
};

const Texture = struct {
    name: u32,
    width: u32,
    height: u32,
    format: u32,
    owned_by_target: bool,
};

const Target = struct {
    fbo: u32,
    depth: u32,
    texture: u32,
    width: u32,
    height: u32,
};

const Program = struct {
    name: u32,
    layout: u32,
    flip_loc: i32,
    flip: f32,
    synced: u64,
    vc_loc: [VC_COUNT]i32,
    pc_loc: [PC_COUNT]i32,
    vc_active: u32,
    pc_active: u32,
    vs_lo: u32,
    vs_hi: u32,
    ps_lo: u32,
    ps_hi: u32,
};

const Vao = struct {
    name: u32 = 0,
    vb: u32 = 0,
    ib: u32 = 0,
    inst: u32 = 0,
    inst_offset: u32 = 0,
};

const Attr = struct {
    loc: u32,
    size: i32,
    ty: u32,
    norm: bool,
    offset: u32,
};

const static_attrs = [_]Attr{
    .{ .loc = 0, .size = 3, .ty = GL_FLOAT, .norm = false, .offset = 0 },
    .{ .loc = 1, .size = 4, .ty = GL_UNSIGNED_BYTE, .norm = true, .offset = 12 },
    .{ .loc = 2, .size = 2, .ty = GL_FLOAT, .norm = false, .offset = 16 },
    .{ .loc = 3, .size = 4, .ty = GL_UNSIGNED_BYTE, .norm = true, .offset = 24 },
    .{ .loc = 4, .size = 4, .ty = GL_UNSIGNED_BYTE, .norm = true, .offset = 28 },
};

const skin_attrs = static_attrs ++ [_]Attr{
    .{ .loc = 5, .size = 4, .ty = GL_UNSIGNED_BYTE, .norm = true, .offset = 32 },
    .{ .loc = 6, .size = 4, .ty = GL_UNSIGNED_BYTE, .norm = true, .offset = 36 },
};

const ui_attrs = [_]Attr{
    .{ .loc = 0, .size = 2, .ty = GL_FLOAT, .norm = false, .offset = 0 },
    .{ .loc = 2, .size = 2, .ty = GL_FLOAT, .norm = false, .offset = 8 },
    .{ .loc = 3, .size = 4, .ty = GL_UNSIGNED_BYTE, .norm = true, .offset = 16 },
};

const LayoutDesc = struct {
    attrs: []const Attr,
    stride: i32,
};

const layouts = [4]LayoutDesc{
    .{ .attrs = &static_attrs, .stride = 32 },
    .{ .attrs = &static_attrs, .stride = 32 },
    .{ .attrs = &skin_attrs, .stride = 40 },
    .{ .attrs = &ui_attrs, .stride = 20 },
};

const FormatDesc = struct {
    internal: i32,
    format: u32,
    ty: u32,
    bytes: u32,
};

fn formatDesc(f: u32) ?FormatDesc {
    return switch (f) {
        api.FMT_RGBA8 => .{ .internal = GL_RGBA8, .format = GL_RGBA, .ty = GL_UNSIGNED_BYTE, .bytes = 4 },
        api.FMT_R8 => .{ .internal = GL_R8, .format = GL_RED, .ty = GL_UNSIGNED_BYTE, .bytes = 1 },
        api.FMT_RGBA16F => .{ .internal = GL_RGBA16F, .format = GL_RGBA, .ty = GL_HALF_FLOAT, .bytes = 8 },
        api.FMT_R32F => .{ .internal = GL_R32F, .format = GL_RED, .ty = GL_FLOAT, .bytes = 4 },
        else => null,
    };
}

var gl: Gl = undefined;
var opengl32: ?w.HMODULE = null;
var hwnd_g: ?w.HWND = null;
var dc_g: ?w.HDC = null;
var ctx_g: ?HGLRC = null;
var swap_interval: ?SwapIntervalEXT = null;
var vsync_state: u32 = NONE;
var caps_g: api.Caps = std.mem.zeroes(api.Caps);
var max_texture: u32 = 0;

var buffers: backend.Pool(Buffer, 8192) = .{};
var textures: backend.Pool(Texture, 4096) = .{};
var targets: backend.Pool(Target, 64) = .{};
var programs: backend.Pool(Program, 256) = .{};

var samplers: [4]u32 = @splat(0);
var vaos: [4]Vao = @splat(.{});
var cur_layout: u32 = NONE;
var array_buffer: u32 = 0;

var bb_w: u32 = 1;
var bb_h: u32 = 1;
var cur_target: u32 = 0;
var cur_fbo: u32 = 0;
var pass_h: u32 = 1;
var flipped: bool = false;
var front_cw: bool = false;
var scissor_on: bool = false;
var cur_prog: u32 = 0;
var active_unit: u32 = 0;
var slot_tex: [SLOTS]u32 = @splat(0);
var slot_sampler: [SLOTS]u32 = @splat(0);
var blend_mode: u32 = NONE;
var depth_mode: u32 = NONE;
var cull_mode: u32 = NONE;
var depth_mask_on: bool = true;

var vc: [VC_COUNT][4]f32 = std.mem.zeroes([VC_COUNT][4]f32);
var pc: [PC_COUNT][4]f32 = std.mem.zeroes([PC_COUNT][4]f32);
var vc_stamp: [VC_COUNT]u64 = @splat(0);
var pc_stamp: [PC_COUNT]u64 = @splat(0);
var stamp: u64 = 0;

fn glProc(comptime T: type, name: [*:0]const u8) ?T {
    if (wglGetProcAddress(name)) |p| {
        const v = @intFromPtr(p);
        if (v > 3 and v != std.math.maxInt(usize)) return @ptrCast(p);
    }
    const m = opengl32 orelse return null;
    return w.loadProc(T, m, name);
}

fn loadGl() bool {
    const info = @typeInfo(Gl).@"struct";
    inline for (info.field_names, info.field_types) |name, T| {
        const p = glProc(T, name) orelse {
            backend.setError("OpenGL entry point missing: ");
            backend.appendError(name);
            return false;
        };
        @field(gl, name) = p;
    }
    return true;
}

fn bootstrap() ?struct { choose: ChoosePixelFormatARB, create: CreateContextAttribsARB, swap: ?SwapIntervalEXT } {
    const inst = w.GetModuleHandleW(null);
    const class = w.utf16("ManianGLBootstrap");
    const wc: w.WNDCLASSEXW = .{
        .cbSize = @sizeOf(w.WNDCLASSEXW),
        .style = w.CS_OWNDC,
        .lpfnWndProc = w.DefWindowProcW,
        .cbClsExtra = 0,
        .cbWndExtra = 0,
        .hInstance = inst,
        .hIcon = null,
        .hCursor = null,
        .hbrBackground = null,
        .lpszMenuName = null,
        .lpszClassName = class,
        .hIconSm = null,
    };
    if (w.RegisterClassExW(&wc) == 0) {
        backend.setError("GL bootstrap window class failed");
        return null;
    }
    defer _ = w.UnregisterClassW(class, inst);
    const win = w.CreateWindowExW(0, class, class, 0, 0, 0, 16, 16, null, null, inst, null) orelse {
        backend.setError("GL bootstrap window failed");
        return null;
    };
    defer _ = w.DestroyWindow(win);
    const dc = w.GetDC(win) orelse {
        backend.setError("GL bootstrap DC failed");
        return null;
    };
    defer _ = w.ReleaseDC(win, dc);
    var pfd = std.mem.zeroes(PixelFormatDescriptor);
    pfd.nSize = @sizeOf(PixelFormatDescriptor);
    pfd.nVersion = 1;
    pfd.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
    pfd.cColorBits = 32;
    pfd.cDepthBits = 24;
    pfd.cStencilBits = 8;
    const fmt = ChoosePixelFormat(dc, &pfd);
    if (fmt == 0 or SetPixelFormat(dc, fmt, &pfd) == 0) {
        backend.setError("GL bootstrap pixel format failed");
        return null;
    }
    const tmp = wglCreateContext(dc) orelse {
        backend.setError("OpenGL is not available");
        return null;
    };
    defer _ = wglDeleteContext(tmp);
    if (wglMakeCurrent(dc, tmp) == 0) {
        backend.setError("GL bootstrap context failed");
        return null;
    }
    defer _ = wglMakeCurrent(null, null);
    const choose = glProc(ChoosePixelFormatARB, "wglChoosePixelFormatARB");
    const create = glProc(CreateContextAttribsARB, "wglCreateContextAttribsARB");
    const swap = glProc(SwapIntervalEXT, "wglSwapIntervalEXT");
    if (choose == null or create == null) {
        backend.setError("WGL_ARB_pixel_format / WGL_ARB_create_context missing");
        return null;
    }
    return .{ .choose = choose orelse return null, .create = create orelse return null, .swap = swap };
}

fn setPixelFormat(dc: w.HDC, choose: ChoosePixelFormatARB) bool {
    if (GetPixelFormat(dc) != 0) return true;
    const attrs = [_]i32{
        WGL_DRAW_TO_WINDOW_ARB, 1,
        WGL_SUPPORT_OPENGL_ARB, 1,
        WGL_DOUBLE_BUFFER_ARB,  1,
        WGL_ACCELERATION_ARB,   WGL_FULL_ACCELERATION_ARB,
        WGL_PIXEL_TYPE_ARB,     WGL_TYPE_RGBA_ARB,
        WGL_RED_BITS_ARB,       8,
        WGL_GREEN_BITS_ARB,     8,
        WGL_BLUE_BITS_ARB,      8,
        WGL_ALPHA_BITS_ARB,     8,
        WGL_DEPTH_BITS_ARB,     24,
        WGL_STENCIL_BITS_ARB,   8,
        0,
    };
    var fmt: i32 = 0;
    var count: u32 = 0;
    if (choose(dc, &attrs, null, 1, &fmt, &count) == 0 or count == 0) return false;
    var pfd = std.mem.zeroes(PixelFormatDescriptor);
    if (DescribePixelFormat(dc, fmt, @sizeOf(PixelFormatDescriptor), &pfd) == 0) return false;
    return SetPixelFormat(dc, fmt, &pfd) != 0;
}

fn hasExtension(name: []const u8) bool {
    var n: i32 = 0;
    glGetIntegerv(GL_NUM_EXTENSIONS, @ptrCast(&n));
    var i: u32 = 0;
    while (i < @as(u32, @intCast(@max(n, 0)))) : (i += 1) {
        const s = gl.glGetStringi(GL_EXTENSIONS, i) orelse continue;
        if (std.mem.eql(u8, std.mem.span(s), name)) return true;
    }
    return false;
}

fn getInt(name: u32) i32 {
    var v: [4]i32 = @splat(0);
    glGetIntegerv(name, &v);
    return v[0];
}

fn amdVram() ?u32 {
    const ids_fn = glProc(GetGPUIDsAMD, "wglGetGPUIDsAMD") orelse return null;
    const info_fn = glProc(GetGPUInfoAMD, "wglGetGPUInfoAMD") orelse return null;
    var ids: [4]u32 = @splat(0);
    const n = @min(ids_fn(ids.len, &ids), ids.len);
    var best: u32 = 0;
    for (ids[0..n]) |id| {
        var mb: u32 = 0;
        if (info_fn(id, WGL_GPU_RAM_AMD, GL_UNSIGNED_INT, 1, &mb) > 0) best = @max(best, mb);
    }
    return if (best > 0) best else null;
}

fn fillCaps() void {
    caps_g = std.mem.zeroes(api.Caps);
    caps_g.backend = api.BACKEND_GL33;
    max_texture = @intCast(std.math.clamp(getInt(GL_MAX_TEXTURE_SIZE), 1, 32768));
    caps_g.max_texture = max_texture;
    caps_g.float_targets = 1;
    caps_g.instancing = 1;
    if (hasExtension("GL_NVX_gpu_memory_info")) {
        caps_g.vram_mb = @intCast(@max(getInt(GL_GPU_MEMORY_INFO_DEDICATED_VIDMEM_NVX), 0) >> 10);
    } else if (amdVram()) |mb| {
        caps_g.vram_mb = mb;
    } else if (hasExtension("GL_ATI_meminfo")) {
        caps_g.vram_mb = @intCast(@max(getInt(GL_TEXTURE_FREE_MEMORY_ATI), 0) >> 10);
    }
    if (glGetString(GL_RENDERER)) |r| {
        const s = std.mem.span(r);
        const n = @min(s.len, caps_g.adapter.len - 1);
        @memcpy(caps_g.adapter[0..n], s[0..n]);
    }
}

fn createSamplers() void {
    gl.glGenSamplers(4, &samplers);
    const aniso = hasExtension("GL_EXT_texture_filter_anisotropic") or hasExtension("GL_ARB_texture_filter_anisotropic");
    const modes = [4]struct { min: i32, mag: i32, wrap: i32 }{
        .{ .min = GL_LINEAR_MIPMAP_LINEAR, .mag = GL_LINEAR, .wrap = GL_REPEAT },
        .{ .min = GL_LINEAR_MIPMAP_LINEAR, .mag = GL_LINEAR, .wrap = GL_CLAMP_TO_EDGE },
        .{ .min = GL_NEAREST_MIPMAP_NEAREST, .mag = GL_NEAREST, .wrap = GL_CLAMP_TO_EDGE },
        .{ .min = GL_LINEAR_MIPMAP_LINEAR, .mag = GL_LINEAR, .wrap = GL_REPEAT },
    };
    for (samplers, modes) |s, m| {
        gl.glSamplerParameteri(s, GL_TEXTURE_MIN_FILTER, m.min);
        gl.glSamplerParameteri(s, GL_TEXTURE_MAG_FILTER, m.mag);
        gl.glSamplerParameteri(s, GL_TEXTURE_WRAP_S, m.wrap);
        gl.glSamplerParameteri(s, GL_TEXTURE_WRAP_T, m.wrap);
    }
    if (aniso) {
        const level = std.math.clamp(getInt(GL_MAX_TEXTURE_MAX_ANISOTROPY), 1, 8);
        gl.glSamplerParameterf(samplers[api.SAMPLER_ANISO_WRAP], GL_TEXTURE_MAX_ANISOTROPY, @floatFromInt(level));
    }
}

fn createVaos() void {
    var names: [4]u32 = @splat(0);
    gl.glGenVertexArrays(4, &names);
    for (&vaos, names, 0..) |*v, n, layout| {
        v.* = .{ .name = n };
        gl.glBindVertexArray(n);
        for (layouts[layout].attrs) |a| gl.glEnableVertexAttribArray(a.loc);
        if (layout == api.LAYOUT_STATIC_INST) {
            var l: u32 = 8;
            while (l < 12) : (l += 1) {
                gl.glEnableVertexAttribArray(l);
                gl.glVertexAttribDivisor(l, 1);
            }
        }
    }
    gl.glBindVertexArray(0);
    cur_layout = NONE;
}

fn resetState() void {
    buffers = .{};
    textures = .{};
    targets = .{};
    programs = .{};
    samplers = @splat(0);
    vaos = @splat(.{});
    cur_layout = NONE;
    array_buffer = 0;
    cur_target = 0;
    cur_fbo = 0;
    flipped = false;
    front_cw = false;
    scissor_on = false;
    cur_prog = 0;
    active_unit = 0;
    slot_tex = @splat(0);
    slot_sampler = @splat(0);
    blend_mode = NONE;
    depth_mode = NONE;
    cull_mode = NONE;
    depth_mask_on = true;
    vc = std.mem.zeroes([VC_COUNT][4]f32);
    pc = std.mem.zeroes([PC_COUNT][4]f32);
    vc_stamp = @splat(0);
    pc_stamp = @splat(0);
    stamp = 0;
    vsync_state = NONE;
}

pub fn init(hwnd: w.HWND, desc: *const api.GfxDesc) ?backend.Backend {
    if (ctx_g != null) {
        backend.setError("OpenGL backend already active");
        return null;
    }
    opengl32 = w.GetModuleHandleW(w.utf16("opengl32.dll"));
    const boot = bootstrap() orelse return null;
    const dc = w.GetDC(hwnd) orelse {
        backend.setError("GetDC failed");
        return null;
    };
    if (!setPixelFormat(dc, boot.choose)) {
        _ = w.ReleaseDC(hwnd, dc);
        backend.setError("no RGBA8/D24S8 double-buffered pixel format");
        return null;
    }
    const attrs = [_]i32{
        WGL_CONTEXT_MAJOR_VERSION_ARB, 3,
        WGL_CONTEXT_MINOR_VERSION_ARB, 3,
        WGL_CONTEXT_PROFILE_MASK_ARB,  WGL_CONTEXT_CORE_PROFILE_BIT_ARB,
        0,
    };
    const ctx = boot.create(dc, null, &attrs) orelse {
        _ = w.ReleaseDC(hwnd, dc);
        backend.setError("OpenGL 3.3 core context not supported");
        return null;
    };
    if (wglMakeCurrent(dc, ctx) == 0) {
        _ = wglDeleteContext(ctx);
        _ = w.ReleaseDC(hwnd, dc);
        backend.setError("wglMakeCurrent failed");
        return null;
    }
    const version = getInt(GL_MAJOR_VERSION) * 10 + getInt(GL_MINOR_VERSION);
    if (version < 33 or !loadGl()) {
        if (version < 33) backend.setError("OpenGL 3.3 required");
        _ = wglMakeCurrent(null, null);
        _ = wglDeleteContext(ctx);
        _ = w.ReleaseDC(hwnd, dc);
        return null;
    }
    hwnd_g = hwnd;
    dc_g = dc;
    ctx_g = ctx;
    swap_interval = boot.swap;
    resetState();

    var cr: w.RECT = undefined;
    const have_rect = w.GetClientRect(hwnd, &cr) != 0;
    bb_w = if (desc.width > 0) desc.width else if (have_rect) @intCast(@max(cr.right - cr.left, 1)) else 1;
    bb_h = if (desc.height > 0) desc.height else if (have_rect) @intCast(@max(cr.bottom - cr.top, 1)) else 1;
    pass_h = bb_h;

    fillCaps();
    createSamplers();
    createVaos();
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    glDepthFunc(GL_LEQUAL);
    glFrontFace(GL_CCW);
    glDisable(GL_SCISSOR_TEST);
    setVsync(desc.vsync);

    return .{
        .shutdown = shutdown,
        .resize = resize,
        .caps = caps,
        .frame_begin = frameBegin,
        .frame_end = frameEnd,
        .buffer_create = bufferCreate,
        .buffer_update = bufferUpdate,
        .buffer_destroy = bufferDestroy,
        .texture_create = textureCreate,
        .texture_update = textureUpdate,
        .texture_destroy = textureDestroy,
        .target_create = targetCreate,
        .target_texture = targetTexture,
        .target_destroy = targetDestroy,
        .program_create = programCreate,
        .program_destroy = programDestroy,
        .begin_pass = beginPass,
        .viewport = viewport,
        .scissor = scissor,
        .bind_program = bindProgram,
        .constants = constants,
        .bind_texture = bindTexture,
        .render_state = renderState,
        .draw = draw,
        .screenshot = screenshot,
    };
}

fn shutdown() void {
    if (ctx_g) |ctx| {
        _ = wglMakeCurrent(null, null);
        _ = wglDeleteContext(ctx);
    }
    if (hwnd_g) |h| {
        if (dc_g) |dc| _ = w.ReleaseDC(h, dc);
    }
    ctx_g = null;
    dc_g = null;
    hwnd_g = null;
    swap_interval = null;
    resetState();
}

fn resize(width: u32, height: u32) void {
    bb_w = @max(width, 1);
    bb_h = @max(height, 1);
    if (cur_target == 0) pass_h = bb_h;
}

fn caps(out: *api.Caps) void {
    out.* = caps_g;
}

fn setVsync(on: u32) void {
    const v: u32 = if (on != 0) 1 else 0;
    if (v == vsync_state) return;
    vsync_state = v;
    if (swap_interval) |f| _ = f(@intCast(v));
}

fn frameBegin() i32 {
    return if (ctx_g != null) api.OK else api.ERR_FAILED;
}

fn frameEnd(vsync: u32) i32 {
    const dc = dc_g orelse return api.ERR_FAILED;
    setVsync(vsync);
    return if (SwapBuffers(dc) != 0) api.OK else api.ERR_FAILED;
}

fn clampI32(v: u32) i32 {
    return @intCast(@min(v, std.math.maxInt(i32)));
}

fn bindCopyBuffer(name: u32) void {
    gl.glBindBuffer(GL_COPY_WRITE_BUFFER, name);
}

fn bufferCreate(kind: u32, size: u32, data: ?[*]const u8, dynamic: u32) u32 {
    if (kind > api.BUF_INDEX32 or size == 0 or size > std.math.maxInt(i32) or (dynamic == 0 and data == null)) {
        backend.setError("buffer_create: bad arguments");
        return 0;
    }
    var name: u32 = 0;
    gl.glGenBuffers(1, @ptrCast(&name));
    if (name == 0) {
        backend.setError("glGenBuffers failed");
        return 0;
    }
    bindCopyBuffer(name);
    gl.glBufferData(GL_COPY_WRITE_BUFFER, size, if (data) |d| d else null, if (dynamic != 0) GL_DYNAMIC_DRAW else GL_STATIC_DRAW);
    if (glGetError() == GL_OUT_OF_MEMORY) {
        gl.glDeleteBuffers(1, @ptrCast(&name));
        backend.setError("buffer_create: out of video memory");
        return 0;
    }
    const h = buffers.add(.{ .name = name, .kind = kind, .size = size, .dynamic = dynamic != 0 });
    if (h == 0) {
        gl.glDeleteBuffers(1, @ptrCast(&name));
        backend.setError("buffer_create: too many buffers");
    }
    return h;
}

fn bufferUpdate(h: u32, offset: u32, size: u32, data: [*]const u8) void {
    const b = buffers.get(h) orelse return;
    if (size == 0 or offset > b.size or size > b.size - offset) return;
    bindCopyBuffer(b.name);
    if (!b.dynamic) {
        gl.glBufferSubData(GL_COPY_WRITE_BUFFER, offset, size, data);
        return;
    }
    if (offset == 0) {
        gl.glBufferData(GL_COPY_WRITE_BUFFER, b.size, null, GL_DYNAMIC_DRAW);
        gl.glBufferSubData(GL_COPY_WRITE_BUFFER, 0, size, data);
        return;
    }
    const access = GL_MAP_WRITE_BIT | GL_MAP_INVALIDATE_RANGE_BIT | GL_MAP_UNSYNCHRONIZED_BIT;
    if (gl.glMapBufferRange(GL_COPY_WRITE_BUFFER, offset, size, access)) |p| {
        const dst: [*]u8 = @ptrCast(p);
        @memcpy(dst[0..size], data[0..size]);
        if (gl.glUnmapBuffer(GL_COPY_WRITE_BUFFER) != 0) return;
    }
    gl.glBufferSubData(GL_COPY_WRITE_BUFFER, offset, size, data);
}

fn bufferDestroy(h: u32) void {
    const b = buffers.remove(h) orelse return;
    for (&vaos) |*v| {
        if (v.vb == b.name) v.vb = 0;
        if (v.ib == b.name) v.ib = 0;
        if (v.inst == b.name) v.inst = 0;
    }
    if (array_buffer == b.name) array_buffer = 0;
    gl.glDeleteBuffers(1, @ptrCast(&b.name));
}

fn bindTextureForUpload(name: u32) void {
    glBindTexture(GL_TEXTURE_2D, name);
}

fn restoreUploadUnit() void {
    if (active_unit < SLOTS) glBindTexture(GL_TEXTURE_2D, slot_tex[active_unit]);
}

fn maxMips(width: u32, height: u32) u32 {
    var m: u32 = 1;
    var s = @max(width, height);
    while (s > 1) : (s >>= 1) m += 1;
    return m;
}

fn newTexture(width: u32, height: u32, fd: FormatDesc, mips: u32, data: ?[*]const u8) u32 {
    var name: u32 = 0;
    glGenTextures(1, @ptrCast(&name));
    if (name == 0) return 0;
    bindTextureForUpload(name);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_BASE_LEVEL, 0);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, @intCast(mips - 1));
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, if (mips > 1) GL_LINEAR_MIPMAP_LINEAR else GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    var offset: usize = 0;
    var level: u32 = 0;
    while (level < mips) : (level += 1) {
        const lw = @max(width >> @intCast(level), 1);
        const lh = @max(height >> @intCast(level), 1);
        const ptr: ?*const anyopaque = if (data) |d| d + offset else null;
        glTexImage2D(GL_TEXTURE_2D, @intCast(level), fd.internal, @intCast(lw), @intCast(lh), 0, fd.format, fd.ty, ptr);
        offset += @as(usize, lw) * lh * fd.bytes;
    }
    restoreUploadUnit();
    if (glGetError() == GL_OUT_OF_MEMORY) {
        glDeleteTextures(1, @ptrCast(&name));
        return 0;
    }
    return name;
}

fn textureCreate(width: u32, height: u32, format: u32, mips: u32, data: ?[*]const u8) u32 {
    const fd = formatDesc(format) orelse {
        backend.setError("texture_create: unknown format");
        return 0;
    };
    if (width == 0 or height == 0 or width > max_texture or height > max_texture or mips == 0 or mips > maxMips(width, height)) {
        backend.setError("texture_create: bad size or mip count");
        return 0;
    }
    const name = newTexture(width, height, fd, mips, data);
    if (name == 0) {
        backend.setError("texture_create: allocation failed");
        return 0;
    }
    const h = textures.add(.{ .name = name, .width = width, .height = height, .format = format, .owned_by_target = false });
    if (h == 0) {
        glDeleteTextures(1, @ptrCast(&name));
        backend.setError("texture_create: too many textures");
    }
    return h;
}

fn textureUpdate(h: u32, x: u32, y: u32, width: u32, height: u32, data: [*]const u8) void {
    const t = textures.get(h) orelse return;
    const fd = formatDesc(t.format) orelse return;
    if (width == 0 or height == 0 or x > t.width or y > t.height or width > t.width - x or height > t.height - y) return;
    bindTextureForUpload(t.name);
    glTexSubImage2D(GL_TEXTURE_2D, 0, @intCast(x), @intCast(y), @intCast(width), @intCast(height), fd.format, fd.ty, data);
    restoreUploadUnit();
}

fn forgetTexture(name: u32) void {
    for (&slot_tex) |*s| {
        if (s.* == name) s.* = 0;
    }
}

fn textureDestroy(h: u32) void {
    const t = textures.get(h) orelse return;
    if (t.owned_by_target) return;
    const name = t.name;
    _ = textures.remove(h);
    forgetTexture(name);
    glDeleteTextures(1, @ptrCast(&name));
}

fn bindFbo(fbo: u32) void {
    if (fbo == cur_fbo) return;
    gl.glBindFramebuffer(GL_FRAMEBUFFER, fbo);
    cur_fbo = fbo;
}

fn targetCreate(width: u32, height: u32, format: u32, depth: u32) u32 {
    const fd = formatDesc(format) orelse {
        backend.setError("target_create: unknown format");
        return 0;
    };
    if (width == 0 or height == 0 or width > max_texture or height > max_texture) {
        backend.setError("target_create: bad size");
        return 0;
    }
    const tex = newTexture(width, height, fd, 1, null);
    if (tex == 0) {
        backend.setError("target_create: texture allocation failed");
        return 0;
    }
    var fbo: u32 = 0;
    var rb: u32 = 0;
    gl.glGenFramebuffers(1, @ptrCast(&fbo));
    const prev = cur_fbo;
    bindFbo(fbo);
    gl.glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
    if (depth != 0) {
        gl.glGenRenderbuffers(1, @ptrCast(&rb));
        gl.glBindRenderbuffer(GL_RENDERBUFFER, rb);
        gl.glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH_COMPONENT24, @intCast(width), @intCast(height));
        gl.glBindRenderbuffer(GL_RENDERBUFFER, 0);
        gl.glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, rb);
    }
    const complete = gl.glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    bindFbo(prev);
    var th: u32 = 0;
    var h: u32 = 0;
    if (complete) th = textures.add(.{ .name = tex, .width = width, .height = height, .format = format, .owned_by_target = true });
    if (th != 0) h = targets.add(.{ .fbo = fbo, .depth = rb, .texture = th, .width = width, .height = height });
    if (h == 0) {
        if (th != 0) _ = textures.remove(th);
        gl.glDeleteFramebuffers(1, @ptrCast(&fbo));
        if (rb != 0) gl.glDeleteRenderbuffers(1, @ptrCast(&rb));
        glDeleteTextures(1, @ptrCast(&tex));
        backend.setError(if (complete) "target_create: too many targets" else "target_create: framebuffer incomplete");
    }
    return h;
}

fn targetTexture(t: u32) u32 {
    const tg = targets.get(t) orelse return 0;
    return tg.texture;
}

fn targetDestroy(t: u32) void {
    const tg = targets.remove(t) orelse return;
    if (cur_fbo == tg.fbo) {
        bindFbo(0);
        cur_target = 0;
        pass_h = bb_h;
        setFlip(false);
    }
    gl.glDeleteFramebuffers(1, @ptrCast(&tg.fbo));
    if (tg.depth != 0) gl.glDeleteRenderbuffers(1, @ptrCast(&tg.depth));
    if (textures.remove(tg.texture)) |tex| {
        forgetTexture(tex.name);
        glDeleteTextures(1, @ptrCast(&tex.name));
    }
}

fn shaderLog(name: u32, program: bool) void {
    var log: [960]u8 = undefined;
    var len: i32 = 0;
    if (program) {
        gl.glGetProgramInfoLog(name, log.len, &len, &log);
    } else {
        gl.glGetShaderInfoLog(name, log.len, &len, &log);
    }
    const n: usize = @intCast(std.math.clamp(len, 0, log.len));
    backend.appendError(log[0..n]);
}

fn compile(kind: u32, src: [*]const u8, len: u32) u32 {
    if (len == 0 or len > std.math.maxInt(i32)) {
        backend.setError("program_create: empty shader source");
        return 0;
    }
    const s = gl.glCreateShader(kind);
    if (s == 0) {
        backend.setError("glCreateShader failed");
        return 0;
    }
    const l: i32 = @intCast(len);
    gl.glShaderSource(s, 1, &src, &l);
    gl.glCompileShader(s);
    var ok: i32 = 0;
    gl.glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
    if (ok == 0) {
        backend.setError(if (kind == GL_VERTEX_SHADER) "vertex shader: " else "pixel shader: ");
        shaderLog(s, false);
        gl.glDeleteShader(s);
        return 0;
    }
    return s;
}

fn indexedName(buf: *[24]u8, prefix: []const u8, index: u32) [*:0]const u8 {
    var n: usize = 0;
    for (prefix) |c| {
        if (n >= 16) break;
        buf[n] = c;
        n += 1;
    }
    var digits: [4]u8 = undefined;
    var d: usize = 0;
    var v = index;
    while (d < digits.len) {
        digits[d] = '0' + @as(u8, @intCast(v % 10));
        d += 1;
        v /= 10;
        if (v == 0) break;
    }
    while (d > 0) {
        d -= 1;
        buf[n] = digits[d];
        n += 1;
    }
    buf[n] = ']';
    buf[n + 1] = 0;
    return @ptrCast(buf);
}

fn locations(prog: u32, prefix: []const u8, out: []i32) u32 {
    var buf: [24]u8 = undefined;
    var active: u32 = 0;
    for (out, 0..) |*loc, i| {
        loc.* = gl.glGetUniformLocation(prog, indexedName(&buf, prefix, @intCast(i)));
        if (loc.* >= 0 and active == i) active += 1;
    }
    return active;
}

fn useProgram(name: u32) void {
    gl.glUseProgram(name);
}

fn programCreate(layout: u32, vs: [*]const u8, vs_len: u32, ps: [*]const u8, ps_len: u32) u32 {
    if (layout >= layouts.len) {
        backend.setError("program_create: unknown layout");
        return 0;
    }
    const v = compile(GL_VERTEX_SHADER, vs, vs_len);
    if (v == 0) return 0;
    const f = compile(GL_FRAGMENT_SHADER, ps, ps_len);
    if (f == 0) {
        gl.glDeleteShader(v);
        return 0;
    }
    const prog = gl.glCreateProgram();
    gl.glAttachShader(prog, v);
    gl.glAttachShader(prog, f);
    gl.glLinkProgram(prog);
    gl.glDetachShader(prog, v);
    gl.glDetachShader(prog, f);
    gl.glDeleteShader(v);
    gl.glDeleteShader(f);
    var ok: i32 = 0;
    gl.glGetProgramiv(prog, GL_LINK_STATUS, &ok);
    if (ok == 0) {
        backend.setError("program link: ");
        shaderLog(prog, true);
        gl.glDeleteProgram(prog);
        return 0;
    }
    var p: Program = .{
        .name = prog,
        .layout = layout,
        .flip_loc = gl.glGetUniformLocation(prog, "mn_flip_y"),
        .flip = 0,
        .synced = 0,
        .vc_loc = undefined,
        .pc_loc = undefined,
        .vc_active = 0,
        .pc_active = 0,
        .vs_lo = VC_COUNT,
        .vs_hi = 0,
        .ps_lo = PC_COUNT,
        .ps_hi = 0,
    };
    p.vc_active = locations(prog, "vc[", &p.vc_loc);
    p.pc_active = locations(prog, "pc[", &p.pc_loc);
    useProgram(prog);
    var buf: [24]u8 = undefined;
    var unit: u32 = 0;
    while (unit < SLOTS) : (unit += 1) {
        const loc = gl.glGetUniformLocation(prog, indexedName(&buf, "mn_tex[", unit));
        if (loc >= 0) gl.glUniform1i(loc, @intCast(unit));
    }
    const cur = programs.get(cur_prog);
    useProgram(if (cur) |c| c.name else 0);
    const h = programs.add(p);
    if (h == 0) {
        gl.glDeleteProgram(prog);
        backend.setError("program_create: too many programs");
    }
    return h;
}

fn programDestroy(h: u32) void {
    const p = programs.remove(h) orelse return;
    if (cur_prog == h) {
        cur_prog = 0;
        useProgram(0);
    }
    gl.glDeleteProgram(p.name);
}

fn setFlip(on: bool) void {
    flipped = on;
    if (front_cw != on) {
        glFrontFace(if (on) GL_CW else GL_CCW);
        front_cw = on;
    }
}

fn glY(y: i32, height: u32) i32 {
    if (flipped) return y;
    return clampI32(pass_h) -| y -| clampI32(height);
}

fn beginPass(target: u32, clear: u32, rgba: *const [4]f32, depth: f32) void {
    var fbo: u32 = 0;
    var width = bb_w;
    var height = bb_h;
    if (target != 0) {
        const t = targets.get(target) orelse return;
        fbo = t.fbo;
        width = t.width;
        height = t.height;
    }
    bindFbo(fbo);
    cur_target = target;
    pass_h = height;
    setFlip(target != 0);
    glViewport(0, 0, clampI32(width), clampI32(height));
    if (scissor_on) {
        glDisable(GL_SCISSOR_TEST);
        scissor_on = false;
    }
    var bits: u32 = 0;
    if ((clear & api.CLEAR_COLOR) != 0) {
        glClearColor(rgba[0], rgba[1], rgba[2], rgba[3]);
        bits |= GL_COLOR_BUFFER_BIT;
    }
    if ((clear & api.CLEAR_DEPTH) != 0) {
        glClearDepth(depth);
        bits |= GL_DEPTH_BUFFER_BIT;
    }
    if (bits == 0) return;
    const restore_mask = (bits & GL_DEPTH_BUFFER_BIT) != 0 and !depth_mask_on;
    if (restore_mask) glDepthMask(1);
    glClear(bits);
    if (restore_mask) glDepthMask(0);
}

fn viewport(x: i32, y: i32, width: u32, height: u32) void {
    glViewport(x, glY(y, height), clampI32(width), clampI32(height));
}

fn scissor(x: i32, y: i32, width: u32, height: u32) void {
    if (width == 0 or height == 0) {
        if (scissor_on) glDisable(GL_SCISSOR_TEST);
        scissor_on = false;
        return;
    }
    if (!scissor_on) glEnable(GL_SCISSOR_TEST);
    scissor_on = true;
    glScissor(x, glY(y, height), clampI32(width), clampI32(height));
}

fn bindProgram(h: u32) void {
    if (h == cur_prog) return;
    if (h == 0) {
        cur_prog = 0;
        useProgram(0);
        return;
    }
    const p = programs.get(h) orelse return;
    cur_prog = h;
    useProgram(p.name);
}

fn constants(stage: u32, first: u32, count: u32, data: [*]const f32) void {
    const max = if (stage == api.STAGE_VS) VC_COUNT else if (stage == api.STAGE_PS) PC_COUNT else return;
    if (first >= max or count == 0) return;
    const n = @min(count, max - first);
    stamp += 1;
    const src = data[0 .. n * 4];
    if (stage == api.STAGE_VS) {
        @memcpy(std.mem.sliceAsBytes(vc[first .. first + n]), std.mem.sliceAsBytes(src));
        @memset(vc_stamp[first .. first + n], stamp);
    } else {
        @memcpy(std.mem.sliceAsBytes(pc[first .. first + n]), std.mem.sliceAsBytes(src));
        @memset(pc_stamp[first .. first + n], stamp);
    }
    const p = programs.get(cur_prog) orelse return;
    if (p.synced + 1 != stamp) return;
    p.synced = stamp;
    if (stage == api.STAGE_VS) {
        p.vs_lo = @min(p.vs_lo, first);
        p.vs_hi = @max(p.vs_hi, first + n);
    } else {
        p.ps_lo = @min(p.ps_lo, first);
        p.ps_hi = @max(p.ps_hi, first + n);
    }
}

fn syncProgram(p: *Program) void {
    const want: f32 = if (flipped) -1.0 else 1.0;
    if (p.flip != want) {
        if (p.flip_loc >= 0) gl.glUniform1f(p.flip_loc, want);
        p.flip = want;
    }
    if (p.synced != stamp) {
        for (vc_stamp, 0..) |s, i| {
            if (s > p.synced) {
                p.vs_lo = @min(p.vs_lo, @as(u32, @intCast(i)));
                p.vs_hi = @max(p.vs_hi, @as(u32, @intCast(i + 1)));
            }
        }
        for (pc_stamp, 0..) |s, i| {
            if (s > p.synced) {
                p.ps_lo = @min(p.ps_lo, @as(u32, @intCast(i)));
                p.ps_hi = @max(p.ps_hi, @as(u32, @intCast(i + 1)));
            }
        }
        p.synced = stamp;
    }
    const vhi = @min(p.vs_hi, p.vc_active);
    if (vhi > p.vs_lo) gl.glUniform4fv(p.vc_loc[p.vs_lo], @intCast(vhi - p.vs_lo), @ptrCast(&vc[p.vs_lo]));
    const phi = @min(p.ps_hi, p.pc_active);
    if (phi > p.ps_lo) gl.glUniform4fv(p.pc_loc[p.ps_lo], @intCast(phi - p.ps_lo), @ptrCast(&pc[p.ps_lo]));
    p.vs_lo = VC_COUNT;
    p.vs_hi = 0;
    p.ps_lo = PC_COUNT;
    p.ps_hi = 0;
}

fn bindTexture(slot: u32, tex: u32, sampler: u32) void {
    if (slot >= SLOTS or sampler >= samplers.len) return;
    var name: u32 = 0;
    if (tex != 0) {
        const t = textures.get(tex) orelse return;
        name = t.name;
    }
    const s = samplers[sampler];
    if (slot_tex[slot] != name) {
        if (active_unit != slot) {
            gl.glActiveTexture(GL_TEXTURE0 + slot);
            active_unit = slot;
        }
        glBindTexture(GL_TEXTURE_2D, name);
        slot_tex[slot] = name;
    }
    if (slot_sampler[slot] != s) {
        gl.glBindSampler(slot, s);
        slot_sampler[slot] = s;
    }
}

fn renderState(blend: u32, depth: u32, cull: u32) void {
    if (blend != blend_mode and blend <= api.BLEND_PREMUL) {
        if (blend == api.BLEND_OPAQUE) {
            glDisable(GL_BLEND);
        } else {
            if (blend_mode == api.BLEND_OPAQUE or blend_mode == NONE) glEnable(GL_BLEND);
            switch (blend) {
                api.BLEND_ALPHA => glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA),
                api.BLEND_ADD => glBlendFunc(GL_ONE, GL_ONE),
                else => glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA),
            }
        }
        blend_mode = blend;
    }
    if (depth != depth_mode and depth <= api.DEPTH_OFF) {
        if (depth == api.DEPTH_OFF) glDisable(GL_DEPTH_TEST) else glEnable(GL_DEPTH_TEST);
        const mask = depth == api.DEPTH_WRITE;
        if (mask != depth_mask_on) {
            glDepthMask(if (mask) 1 else 0);
            depth_mask_on = mask;
        }
        depth_mode = depth;
    }
    if (cull != cull_mode and cull <= api.CULL_FRONT) {
        if (cull == api.CULL_NONE) {
            glDisable(GL_CULL_FACE);
        } else {
            if (cull_mode == api.CULL_NONE or cull_mode == NONE) glEnable(GL_CULL_FACE);
            glCullFace(if (cull == api.CULL_BACK) GL_BACK else GL_FRONT);
        }
        cull_mode = cull;
    }
}

fn bindArrayBuffer(name: u32) void {
    if (array_buffer == name) return;
    gl.glBindBuffer(GL_ARRAY_BUFFER, name);
    array_buffer = name;
}

fn prepareVao(layout: u32, vb: u32, ib: u32, inst: u32, inst_offset: u32) void {
    const v = &vaos[layout];
    if (cur_layout != layout) {
        gl.glBindVertexArray(v.name);
        cur_layout = layout;
    }
    const desc = layouts[layout];
    if (v.vb != vb) {
        bindArrayBuffer(vb);
        for (desc.attrs) |a| gl.glVertexAttribPointer(a.loc, a.size, a.ty, @intFromBool(a.norm), desc.stride, a.offset);
        v.vb = vb;
    }
    if (layout == api.LAYOUT_STATIC_INST and (v.inst != inst or v.inst_offset != inst_offset)) {
        bindArrayBuffer(inst);
        var i: u32 = 0;
        while (i < 4) : (i += 1) gl.glVertexAttribPointer(8 + i, 4, GL_FLOAT, 0, INSTANCE_STRIDE, @as(usize, inst_offset) + i * 16);
        v.inst = inst;
        v.inst_offset = inst_offset;
    }
    if (v.ib != ib) {
        gl.glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, ib);
        v.ib = ib;
    }
}

fn draw(d: *const api.Draw) void {
    if (d.index_count == 0) return;
    const p = programs.get(cur_prog) orelse return;
    const vb = buffers.get(d.vertex_buffer) orelse return;
    const ib = buffers.get(d.index_buffer) orelse return;
    if (vb.kind != api.BUF_VERTEX or ib.kind == api.BUF_VERTEX) return;
    const isz: u64 = if (ib.kind == api.BUF_INDEX16) 2 else 4;
    const end = (@as(u64, d.first_index) + d.index_count) * isz;
    if (end > ib.size) return;
    var inst_name: u32 = 0;
    const instanced = p.layout == api.LAYOUT_STATIC_INST;
    if (instanced) {
        const ibuf = buffers.get(d.instance_buffer) orelse return;
        if (ibuf.kind != api.BUF_VERTEX or d.instance_count == 0) return;
        if (@as(u64, d.instance_offset) + @as(u64, d.instance_count) * INSTANCE_STRIDE > ibuf.size) return;
        inst_name = ibuf.name;
    }
    prepareVao(p.layout, vb.name, ib.name, inst_name, d.instance_offset);
    syncProgram(p);
    const ty = if (isz == 2) GL_UNSIGNED_SHORT else GL_UNSIGNED_INT;
    const offset: usize = @intCast(@as(u64, d.first_index) * isz);
    const count: i32 = @intCast(d.index_count);
    if (instanced) {
        gl.glDrawElementsInstancedBaseVertex(GL_TRIANGLES, count, ty, offset, @intCast(d.instance_count), d.base_vertex);
    } else {
        gl.glDrawElementsBaseVertex(GL_TRIANGLES, count, ty, offset, d.base_vertex);
    }
}

fn screenshot(out: ?[*]u8, cap: u32, wo: *u32, ho: *u32) i32 {
    wo.* = bb_w;
    ho.* = bb_h;
    const row: usize = @as(usize, bb_w) * 4;
    const need = row * bb_h;
    const dst = out orelse return api.ERR_BAD_ARG;
    if (cap < need) return api.ERR_BAD_ARG;
    gl.glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    glReadBuffer(GL_BACK);
    glReadPixels(0, 0, clampI32(bb_w), clampI32(bb_h), GL_RGBA, GL_UNSIGNED_BYTE, dst);
    gl.glBindFramebuffer(GL_READ_FRAMEBUFFER, cur_fbo);
    const px = dst[0..need];
    var top: usize = 0;
    var bottom: usize = bb_h;
    while (top < bottom) {
        bottom -= 1;
        const a = px[top * row ..][0..row];
        if (top == bottom) {
            var i: usize = 3;
            while (i < row) : (i += 4) a[i] = 255;
            break;
        }
        const b = px[bottom * row ..][0..row];
        for (a, b, 0..) |*x, *y, i| {
            const t = x.*;
            x.* = if (i & 3 == 3) 255 else y.*;
            y.* = if (i & 3 == 3) 255 else t;
        }
        top += 1;
    }
    return api.OK;
}
