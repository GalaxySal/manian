const api = @import("../api.zig");
const win32 = @import("../win32.zig");
const backend = @import("backend.zig");

pub const Blob = extern struct { vt: *const BlobVtbl };

const BlobVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    GetBufferPointer: *const fn (*Blob) callconv(.winapi) ?*anyopaque,
    GetBufferSize: *const fn (*Blob) callconv(.winapi) usize,
};

const Macro = extern struct {
    name: ?[*:0]const u8,
    definition: ?[*:0]const u8,
};

const CompileFn = *const fn (
    src: *const anyopaque,
    len: usize,
    name: ?[*:0]const u8,
    defines: ?[*]const Macro,
    include: ?*anyopaque,
    entry: [*:0]const u8,
    target: [*:0]const u8,
    flags1: u32,
    flags2: u32,
    code: *?*Blob,
    errors: *?*Blob,
) callconv(.winapi) win32.HRESULT;

const OPTIMIZATION_LEVEL3: u32 = 1 << 15;

var compile_fn: ?CompileFn = null;

pub const Stage = enum { vs, ps };
pub const Model = enum { sm3, sm4 };

pub const Bytecode = struct {
    blob: *Blob,
    ptr: *const anyopaque,
    len: usize,

    pub fn release(self: Bytecode) void {
        win32.release(self.blob);
    }
};

pub fn load() bool {
    if (compile_fn != null) return true;
    const m = win32.LoadLibraryW(win32.utf16("D3DCompiler_47.dll")) orelse {
        backend.setError("D3DCompiler_47.dll could not be loaded");
        return false;
    };
    const f = win32.loadProc(CompileFn, m, "D3DCompile") orelse {
        _ = win32.FreeLibrary(m);
        backend.setError("D3DCompile missing from D3DCompiler_47.dll");
        return false;
    };
    compile_fn = f;
    return true;
}

fn blobBytes(b: *Blob) []const u8 {
    const p = b.vt.GetBufferPointer(b) orelse return &.{};
    const bytes: [*]const u8 = @ptrCast(p);
    return bytes[0..b.vt.GetBufferSize(b)];
}

pub fn compile(src: [*]const u8, len: u32, stage: Stage, model: Model) ?Bytecode {
    const f = compile_fn orelse {
        backend.setError("shader compiler not loaded");
        return null;
    };
    const defines = [_]Macro{
        .{ .name = if (model == .sm4) "MN_SM4" else "MN_SM3", .definition = "1" },
        .{ .name = null, .definition = null },
    };
    const target: [*:0]const u8 = switch (model) {
        .sm4 => if (stage == .vs) "vs_4_0" else "ps_4_0",
        .sm3 => if (stage == .vs) "vs_3_0" else "ps_3_0",
    };
    const entry: [*:0]const u8 = if (stage == .vs) "vs_main" else "ps_main";
    var code: ?*Blob = null;
    var errors: ?*Blob = null;
    const hr = f(src, len, if (stage == .vs) "vs" else "ps", &defines, null, entry, target, OPTIMIZATION_LEVEL3, 0, &code, &errors);
    defer if (errors) |e| win32.release(e);
    if (win32.succeeded(hr)) {
        if (code) |c| {
            const bytes = blobBytes(c);
            if (bytes.len > 0) return .{ .blob = c, .ptr = bytes.ptr, .len = bytes.len };
            win32.release(c);
        }
    } else if (code) |c| win32.release(c);
    backend.setError(if (stage == .vs) "vertex shader: " else "pixel shader: ");
    if (errors) |e| {
        var text = blobBytes(e);
        while (text.len > 0 and (text[text.len - 1] == 0 or text[text.len - 1] == '\n')) text = text[0 .. text.len - 1];
        backend.appendError(text);
    } else {
        appendHr(hr);
    }
    return null;
}

fn appendHr(hr: win32.HRESULT) void {
    const digits = "0123456789ABCDEF";
    const v: u32 = @bitCast(hr);
    var buf: [13]u8 = undefined;
    buf[0] = ' ';
    buf[1] = '(';
    buf[2] = '0';
    buf[3] = 'x';
    var i: u5 = 0;
    while (i < 8) : (i += 1) {
        const shift: u5 = 28 - i * 4;
        buf[4 + @as(usize, i)] = digits[(v >> shift) & 0xF];
    }
    buf[12] = ')';
    backend.appendError(&buf);
}

pub fn fail(what: []const u8, hr: win32.HRESULT) void {
    backend.setError(what);
    appendHr(hr);
}

pub fn hres(comptime v: u32) win32.HRESULT {
    return @bitCast(v);
}

pub fn utf16ToUtf8(dst: []u8, src: []const u16) void {
    if (dst.len == 0) return;
    const room = dst.len - 1;
    var o: usize = 0;
    var i: usize = 0;
    while (i < src.len) : (i += 1) {
        var cp: u32 = src[i];
        if (cp == 0) break;
        if (cp >= 0xD800 and cp < 0xDC00 and i + 1 < src.len) {
            const lo: u32 = src[i + 1];
            if (lo >= 0xDC00 and lo < 0xE000) {
                cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                i += 1;
            }
        }
        if (cp >= 0xD800 and cp < 0xE000) cp = 0xFFFD;
        var enc: [4]u8 = undefined;
        var n: usize = 0;
        if (cp < 0x80) {
            enc[0] = @truncate(cp);
            n = 1;
        } else if (cp < 0x800) {
            enc[0] = @truncate(0xC0 | (cp >> 6));
            enc[1] = @truncate(0x80 | (cp & 0x3F));
            n = 2;
        } else if (cp < 0x10000) {
            enc[0] = @truncate(0xE0 | (cp >> 12));
            enc[1] = @truncate(0x80 | ((cp >> 6) & 0x3F));
            enc[2] = @truncate(0x80 | (cp & 0x3F));
            n = 3;
        } else {
            enc[0] = @truncate(0xF0 | (cp >> 18));
            enc[1] = @truncate(0x80 | ((cp >> 12) & 0x3F));
            enc[2] = @truncate(0x80 | ((cp >> 6) & 0x3F));
            enc[3] = @truncate(0x80 | (cp & 0x3F));
            n = 4;
        }
        if (o + n > room) break;
        @memcpy(dst[o .. o + n], enc[0..n]);
        o += n;
    }
    @memset(dst[o..], 0);
}

pub fn mipLevelsFor(w: u32, h: u32) u32 {
    var m = @max(w, h);
    var n: u32 = 1;
    while (m > 1) : (m >>= 1) n += 1;
    return n;
}

pub fn bytesPerTexel(format: u32) u32 {
    return switch (format) {
        api.FMT_RGBA8 => 4,
        api.FMT_R8 => 1,
        api.FMT_RGBA16F => 8,
        api.FMT_R32F => 4,
        else => 0,
    };
}

pub fn clampU32(v: i64) u32 {
    if (v <= 0) return 0;
    if (v >= 0xFFFFFFFF) return 0xFFFFFFFF;
    return @intCast(v);
}

pub fn clampI32(v: i64) i32 {
    if (v <= -0x80000000) return -0x80000000;
    if (v >= 0x7FFFFFFF) return 0x7FFFFFFF;
    return @intCast(v);
}
