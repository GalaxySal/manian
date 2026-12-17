const w = @import("../win.zig");

pub const FALSE: u8 = 0;
pub const TRUE: u8 = 1;
pub const NONE: u32 = 0;
pub const ZERO: u32 = 0;
pub const ONE: u32 = 1;
pub const TRIANGLES: u32 = 0x0004;
pub const UNSIGNED_BYTE: u32 = 0x1401;
pub const UNSIGNED_SHORT: u32 = 0x1403;
pub const UNSIGNED_INT: u32 = 0x1405;
pub const FLOAT: u32 = 0x1406;
pub const DEPTH_BUFFER_BIT: u32 = 0x00000100;
pub const DEPTH_TEST: u32 = 0x0B71;
pub const CULL_FACE: u32 = 0x0B44;
pub const BLEND: u32 = 0x0BE2;
pub const DITHER: u32 = 0x0BD0;
pub const POLYGON_OFFSET_FILL: u32 = 0x8037;
pub const BACK: u32 = 0x0405;
pub const CCW: u32 = 0x0901;
pub const LEQUAL: u32 = 0x0203;
pub const SRC_ALPHA: u32 = 0x0302;
pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const TEXTURE_2D: u32 = 0x0DE1;
pub const TEXTURE0: u32 = 0x84C0;
pub const TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const TEXTURE_WRAP_S: u32 = 0x2802;
pub const TEXTURE_WRAP_T: u32 = 0x2803;
pub const TEXTURE_BASE_LEVEL: u32 = 0x813C;
pub const TEXTURE_MAX_LEVEL: u32 = 0x813D;
pub const TEXTURE_SWIZZLE_R: u32 = 0x8E42;
pub const TEXTURE_SWIZZLE_G: u32 = 0x8E43;
pub const TEXTURE_SWIZZLE_B: u32 = 0x8E44;
pub const TEXTURE_SWIZZLE_A: u32 = 0x8E45;
pub const TEXTURE_COMPARE_MODE: u32 = 0x884C;
pub const TEXTURE_COMPARE_FUNC: u32 = 0x884D;
pub const COMPARE_REF_TO_TEXTURE: u32 = 0x884E;
pub const TEXTURE_MAX_ANISOTROPY: u32 = 0x84FE;
pub const MAX_TEXTURE_MAX_ANISOTROPY: u32 = 0x84FF;
pub const REPEAT: u32 = 0x2901;
pub const CLAMP_TO_EDGE: u32 = 0x812F;
pub const NEAREST: u32 = 0x2600;
pub const LINEAR: u32 = 0x2601;
pub const NEAREST_MIPMAP_NEAREST: u32 = 0x2700;
pub const LINEAR_MIPMAP_LINEAR: u32 = 0x2703;
pub const RED: u32 = 0x1903;
pub const RGBA: u32 = 0x1908;
pub const R8: u32 = 0x8229;
pub const RGBA8: u32 = 0x8058;
pub const RGBA16F: u32 = 0x881A;
pub const R11F_G11F_B10F: u32 = 0x8C3A;
pub const DEPTH_COMPONENT: u32 = 0x1902;
pub const DEPTH_COMPONENT24: u32 = 0x81A6;
pub const ARRAY_BUFFER: u32 = 0x8892;
pub const ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const UNIFORM_BUFFER: u32 = 0x8A11;
pub const STATIC_DRAW: u32 = 0x88E4;
pub const DYNAMIC_DRAW: u32 = 0x88E8;
pub const STREAM_DRAW: u32 = 0x88E0;
pub const FRAGMENT_SHADER: u32 = 0x8B30;
pub const VERTEX_SHADER: u32 = 0x8B31;
pub const COMPILE_STATUS: u32 = 0x8B81;
pub const LINK_STATUS: u32 = 0x8B82;
pub const FRAMEBUFFER: u32 = 0x8D40;
pub const RENDERBUFFER: u32 = 0x8D41;
pub const COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const DEPTH_ATTACHMENT: u32 = 0x8D00;
pub const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
pub const RENDERER: u32 = 0x1F01;
pub const EXTENSIONS: u32 = 0x1F03;
pub const NUM_EXTENSIONS: u32 = 0x821D;
pub const MAX_TEXTURE_SIZE: u32 = 0x0D33;
pub const UNPACK_ALIGNMENT: u32 = 0x0CF5;
pub const PACK_ALIGNMENT: u32 = 0x0D05;
pub const NO_ERROR: u32 = 0;
pub const INVALID_INDEX: u32 = 0xFFFF_FFFF;

pub const WGL_DRAW_TO_WINDOW_ARB: i32 = 0x2001;
pub const WGL_ACCELERATION_ARB: i32 = 0x2003;
pub const WGL_SUPPORT_OPENGL_ARB: i32 = 0x2010;
pub const WGL_DOUBLE_BUFFER_ARB: i32 = 0x2011;
pub const WGL_PIXEL_TYPE_ARB: i32 = 0x2013;
pub const WGL_COLOR_BITS_ARB: i32 = 0x2014;
pub const WGL_ALPHA_BITS_ARB: i32 = 0x201B;
pub const WGL_DEPTH_BITS_ARB: i32 = 0x2022;
pub const WGL_STENCIL_BITS_ARB: i32 = 0x2023;
pub const WGL_FULL_ACCELERATION_ARB: i32 = 0x2027;
pub const WGL_TYPE_RGBA_ARB: i32 = 0x202B;
pub const WGL_CONTEXT_MAJOR_VERSION_ARB: i32 = 0x2091;
pub const WGL_CONTEXT_MINOR_VERSION_ARB: i32 = 0x2092;
pub const WGL_CONTEXT_FLAGS_ARB: i32 = 0x2094;
pub const WGL_CONTEXT_PROFILE_MASK_ARB: i32 = 0x9126;
pub const WGL_CONTEXT_CORE_PROFILE_BIT_ARB: i32 = 0x0001;
pub const WGL_CONTEXT_FORWARD_COMPATIBLE_BIT_ARB: i32 = 0x0002;

pub const PFD_DOUBLEBUFFER: u32 = 0x00000001;
pub const PFD_DRAW_TO_WINDOW: u32 = 0x00000004;
pub const PFD_SUPPORT_OPENGL: u32 = 0x00000020;
pub const PFD_TYPE_RGBA: u8 = 0;

pub const PIXELFORMATDESCRIPTOR = extern struct {
    nSize: u16,
    nVersion: u16,
    dwFlags: u32,
    iPixelType: u8,
    cColorBits: u8,
    cRedBits: u8 = 0,
    cRedShift: u8 = 0,
    cGreenBits: u8 = 0,
    cGreenShift: u8 = 0,
    cBlueBits: u8 = 0,
    cBlueShift: u8 = 0,
    cAlphaBits: u8 = 0,
    cAlphaShift: u8 = 0,
    cAccumBits: u8 = 0,
    cAccumRedBits: u8 = 0,
    cAccumGreenBits: u8 = 0,
    cAccumBlueBits: u8 = 0,
    cAccumAlphaBits: u8 = 0,
    cDepthBits: u8,
    cStencilBits: u8,
    cAuxBuffers: u8 = 0,
    iLayerType: u8 = 0,
    bReserved: u8 = 0,
    dwLayerMask: u32 = 0,
    dwVisibleMask: u32 = 0,
    dwDamageMask: u32 = 0,
};

pub extern "gdi32" fn ChoosePixelFormat(dc: w.HDC, pfd: *const PIXELFORMATDESCRIPTOR) callconv(.winapi) i32;
pub extern "gdi32" fn SetPixelFormat(dc: w.HDC, format: i32, pfd: *const PIXELFORMATDESCRIPTOR) callconv(.winapi) w.BOOL;
pub extern "gdi32" fn DescribePixelFormat(dc: w.HDC, format: i32, bytes: u32, pfd: ?*PIXELFORMATDESCRIPTOR) callconv(.winapi) i32;
pub extern "gdi32" fn GetPixelFormat(dc: w.HDC) callconv(.winapi) i32;
pub extern "gdi32" fn SwapBuffers(dc: w.HDC) callconv(.winapi) w.BOOL;
pub extern "opengl32" fn wglCreateContext(dc: w.HDC) callconv(.winapi) ?w.HGLRC;
pub extern "opengl32" fn wglDeleteContext(ctx: w.HGLRC) callconv(.winapi) w.BOOL;
pub extern "opengl32" fn wglMakeCurrent(dc: ?w.HDC, ctx: ?w.HGLRC) callconv(.winapi) w.BOOL;
pub extern "opengl32" fn wglGetProcAddress(name: [*:0]const u8) callconv(.winapi) ?w.FARPROC;
pub extern "user32" fn UnregisterClassW(name: [*:0]const u16, inst: ?w.HINSTANCE) callconv(.winapi) w.BOOL;
extern "kernel32" fn GetStdHandle(which: u32) callconv(.winapi) ?*anyopaque;
extern "kernel32" fn WriteFile(h: *anyopaque, buf: [*]const u8, len: u32, written: ?*u32, overlapped: ?*anyopaque) callconv(.winapi) w.BOOL;

pub const ChoosePixelFormatARB = *const fn (dc: w.HDC, iattribs: [*]const i32, fattribs: ?[*]const f32, max: u32, formats: *i32, count: *u32) callconv(.winapi) w.BOOL;
pub const CreateContextAttribsARB = *const fn (dc: w.HDC, share: ?w.HGLRC, attribs: [*]const i32) callconv(.winapi) ?w.HGLRC;
pub const SwapIntervalEXT = *const fn (interval: i32) callconv(.winapi) w.BOOL;
pub const DrawElementsInstancedBaseInstance = *const fn (mode: u32, count: i32, kind: u32, offset: usize, instances: i32, base: u32) callconv(.winapi) void;
pub const DrawArraysInstancedBaseInstance = *const fn (mode: u32, first: i32, count: i32, instances: i32, base: u32) callconv(.winapi) void;

pub const Api = struct {
    glGetString: *const fn (name: u32) callconv(.winapi) ?[*:0]const u8,
    glGetStringi: *const fn (name: u32, index: u32) callconv(.winapi) ?[*:0]const u8,
    glGetIntegerv: *const fn (name: u32, out: *i32) callconv(.winapi) void,
    glGetFloatv: *const fn (name: u32, out: *f32) callconv(.winapi) void,
    glGetError: *const fn () callconv(.winapi) u32,
    glEnable: *const fn (cap: u32) callconv(.winapi) void,
    glDisable: *const fn (cap: u32) callconv(.winapi) void,
    glViewport: *const fn (x: i32, y: i32, width: i32, height: i32) callconv(.winapi) void,
    glClear: *const fn (mask: u32) callconv(.winapi) void,
    glClearDepth: *const fn (d: f64) callconv(.winapi) void,
    glDepthFunc: *const fn (func: u32) callconv(.winapi) void,
    glDepthMask: *const fn (flag: u8) callconv(.winapi) void,
    glCullFace: *const fn (mode: u32) callconv(.winapi) void,
    glFrontFace: *const fn (mode: u32) callconv(.winapi) void,
    glBlendFuncSeparate: *const fn (src_rgb: u32, dst_rgb: u32, src_a: u32, dst_a: u32) callconv(.winapi) void,
    glPolygonOffset: *const fn (factor: f32, units: f32) callconv(.winapi) void,
    glPixelStorei: *const fn (name: u32, value: i32) callconv(.winapi) void,
    glReadPixels: *const fn (x: i32, y: i32, width: i32, height: i32, format: u32, kind: u32, data: *anyopaque) callconv(.winapi) void,
    glReadBuffer: *const fn (mode: u32) callconv(.winapi) void,
    glDrawBuffer: *const fn (mode: u32) callconv(.winapi) void,
    glGenTextures: *const fn (n: i32, out: *u32) callconv(.winapi) void,
    glDeleteTextures: *const fn (n: i32, names: *const u32) callconv(.winapi) void,
    glBindTexture: *const fn (target: u32, tex: u32) callconv(.winapi) void,
    glActiveTexture: *const fn (unit: u32) callconv(.winapi) void,
    glTexImage2D: *const fn (target: u32, level: i32, internal: i32, width: i32, height: i32, border: i32, format: u32, kind: u32, data: ?*const anyopaque) callconv(.winapi) void,
    glTexSubImage2D: *const fn (target: u32, level: i32, x: i32, y: i32, width: i32, height: i32, format: u32, kind: u32, data: ?*const anyopaque) callconv(.winapi) void,
    glTexParameteri: *const fn (target: u32, name: u32, value: i32) callconv(.winapi) void,
    glTexParameterf: *const fn (target: u32, name: u32, value: f32) callconv(.winapi) void,
    glGenerateMipmap: *const fn (target: u32) callconv(.winapi) void,
    glGenBuffers: *const fn (n: i32, out: *u32) callconv(.winapi) void,
    glDeleteBuffers: *const fn (n: i32, names: *const u32) callconv(.winapi) void,
    glBindBuffer: *const fn (target: u32, buf: u32) callconv(.winapi) void,
    glBufferData: *const fn (target: u32, size: isize, data: ?*const anyopaque, usage: u32) callconv(.winapi) void,
    glBufferSubData: *const fn (target: u32, offset: isize, size: isize, data: *const anyopaque) callconv(.winapi) void,
    glBindBufferBase: *const fn (target: u32, index: u32, buf: u32) callconv(.winapi) void,
    glGenVertexArrays: *const fn (n: i32, out: *u32) callconv(.winapi) void,
    glDeleteVertexArrays: *const fn (n: i32, names: *const u32) callconv(.winapi) void,
    glBindVertexArray: *const fn (vao: u32) callconv(.winapi) void,
    glEnableVertexAttribArray: *const fn (index: u32) callconv(.winapi) void,
    glVertexAttribPointer: *const fn (index: u32, size: i32, kind: u32, normalized: u8, stride: i32, offset: usize) callconv(.winapi) void,
    glVertexAttribIPointer: *const fn (index: u32, size: i32, kind: u32, stride: i32, offset: usize) callconv(.winapi) void,
    glVertexAttribDivisor: *const fn (index: u32, divisor: u32) callconv(.winapi) void,
    glDrawArrays: *const fn (mode: u32, first: i32, count: i32) callconv(.winapi) void,
    glDrawArraysInstanced: *const fn (mode: u32, first: i32, count: i32, instances: i32) callconv(.winapi) void,
    glDrawElementsInstanced: *const fn (mode: u32, count: i32, kind: u32, offset: usize, instances: i32) callconv(.winapi) void,
    glCreateShader: *const fn (kind: u32) callconv(.winapi) u32,
    glDeleteShader: *const fn (shader: u32) callconv(.winapi) void,
    glShaderSource: *const fn (shader: u32, count: i32, strings: [*]const [*]const u8, lengths: [*]const i32) callconv(.winapi) void,
    glCompileShader: *const fn (shader: u32) callconv(.winapi) void,
    glGetShaderiv: *const fn (shader: u32, name: u32, out: *i32) callconv(.winapi) void,
    glGetShaderInfoLog: *const fn (shader: u32, cap: i32, len: ?*i32, buf: [*]u8) callconv(.winapi) void,
    glCreateProgram: *const fn () callconv(.winapi) u32,
    glDeleteProgram: *const fn (prog: u32) callconv(.winapi) void,
    glAttachShader: *const fn (prog: u32, shader: u32) callconv(.winapi) void,
    glLinkProgram: *const fn (prog: u32) callconv(.winapi) void,
    glGetProgramiv: *const fn (prog: u32, name: u32, out: *i32) callconv(.winapi) void,
    glGetProgramInfoLog: *const fn (prog: u32, cap: i32, len: ?*i32, buf: [*]u8) callconv(.winapi) void,
    glUseProgram: *const fn (prog: u32) callconv(.winapi) void,
    glGetUniformLocation: *const fn (prog: u32, name: [*:0]const u8) callconv(.winapi) i32,
    glGetUniformBlockIndex: *const fn (prog: u32, name: [*:0]const u8) callconv(.winapi) u32,
    glUniformBlockBinding: *const fn (prog: u32, block: u32, binding: u32) callconv(.winapi) void,
    glUniform1i: *const fn (loc: i32, v: i32) callconv(.winapi) void,
    glUniform4f: *const fn (loc: i32, x: f32, y: f32, z: f32, v: f32) callconv(.winapi) void,
    glUniform4fv: *const fn (loc: i32, count: i32, v: [*]const f32) callconv(.winapi) void,
    glGenFramebuffers: *const fn (n: i32, out: *u32) callconv(.winapi) void,
    glDeleteFramebuffers: *const fn (n: i32, names: *const u32) callconv(.winapi) void,
    glBindFramebuffer: *const fn (target: u32, fb: u32) callconv(.winapi) void,
    glFramebufferTexture2D: *const fn (target: u32, attachment: u32, textarget: u32, tex: u32, level: i32) callconv(.winapi) void,
    glFramebufferRenderbuffer: *const fn (target: u32, attachment: u32, rbtarget: u32, rb: u32) callconv(.winapi) void,
    glCheckFramebufferStatus: *const fn (target: u32) callconv(.winapi) u32,
    glGenRenderbuffers: *const fn (n: i32, out: *u32) callconv(.winapi) void,
    glDeleteRenderbuffers: *const fn (n: i32, names: *const u32) callconv(.winapi) void,
    glBindRenderbuffer: *const fn (target: u32, rb: u32) callconv(.winapi) void,
    glRenderbufferStorage: *const fn (target: u32, format: u32, width: i32, height: i32) callconv(.winapi) void,
};

fn validProc(p: ?w.FARPROC) ?w.FARPROC {
    const f = p orelse return null;
    const v = @intFromPtr(f);
    if (v <= 3 or v == ~@as(usize, 0)) return null;
    return f;
}

pub fn proc(name: [*:0]const u8) ?w.FARPROC {
    if (validProc(wglGetProcAddress(name))) |p| return p;
    const lib = [_:0]u16{ 'o', 'p', 'e', 'n', 'g', 'l', '3', '2', '.', 'd', 'l', 'l' };
    const m = w.GetModuleHandleW(&lib) orelse return null;
    return w.GetProcAddress(m, name);
}

pub fn load(out: *Api) bool {
    const info = @typeInfo(Api).@"struct";
    inline for (info.field_names, info.field_types) |name, T| {
        const p = proc(name.ptr) orelse return false;
        @field(out, name) = @as(T, @ptrCast(p));
    }
    return true;
}

pub fn logError(prefix: []const u8, msg: []const u8) void {
    const h = GetStdHandle(0xFFFF_FFF4) orelse return;
    if (@intFromPtr(h) == ~@as(usize, 0)) return;
    const parts = [_][]const u8{ "[gl33] ", prefix, ": ", msg, "\n" };
    for (parts) |p| {
        if (p.len == 0) continue;
        const n: u32 = @intCast(@min(p.len, 0xFFFF));
        _ = WriteFile(h, p.ptr, n, null, null);
    }
}
