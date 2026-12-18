const std = @import("std");
const api = @import("../api.zig");
const w = @import("../win32.zig");

const HFONT = *anyopaque;
const HGDIOBJ = *anyopaque;

const TextMetricW = extern struct {
    tmHeight: i32,
    tmAscent: i32,
    tmDescent: i32,
    tmInternalLeading: i32,
    tmExternalLeading: i32,
    tmAveCharWidth: i32,
    tmMaxCharWidth: i32,
    tmWeight: i32,
    tmOverhang: i32,
    tmDigitizedAspectX: i32,
    tmDigitizedAspectY: i32,
    tmFirstChar: u16,
    tmLastChar: u16,
    tmDefaultChar: u16,
    tmBreakChar: u16,
    tmItalic: u8,
    tmUnderlined: u8,
    tmStruckOut: u8,
    tmPitchAndFamily: u8,
    tmCharSet: u8,
};

const GlyphMetrics = extern struct {
    gmBlackBoxX: u32,
    gmBlackBoxY: u32,
    gmptGlyphOrigin: w.POINT,
    gmCellIncX: i16,
    gmCellIncY: i16,
};

const Fixed = extern struct {
    fract: u16,
    value: i16,
};

const Mat2 = extern struct {
    eM11: Fixed,
    eM12: Fixed,
    eM21: Fixed,
    eM22: Fixed,
};

extern "gdi32" fn CreateFontW(h: i32, wd: i32, esc: i32, orient: i32, weight: i32, italic: u32, underline: u32, strike: u32, charset: u32, out_prec: u32, clip_prec: u32, quality: u32, pitch: u32, face: [*:0]const u16) callconv(.winapi) ?HFONT;
extern "gdi32" fn CreateCompatibleDC(dc: ?w.HDC) callconv(.winapi) ?w.HDC;
extern "gdi32" fn DeleteDC(dc: w.HDC) callconv(.winapi) w.BOOL;
extern "gdi32" fn SelectObject(dc: w.HDC, obj: HGDIOBJ) callconv(.winapi) ?HGDIOBJ;
extern "gdi32" fn DeleteObject(obj: HGDIOBJ) callconv(.winapi) w.BOOL;
extern "gdi32" fn GetTextMetricsW(dc: w.HDC, tm: *TextMetricW) callconv(.winapi) w.BOOL;
extern "gdi32" fn GetTextFaceW(dc: w.HDC, n: i32, out: [*]u16) callconv(.winapi) i32;
extern "gdi32" fn GetGlyphIndicesW(dc: w.HDC, str: [*]const u16, n: i32, out: [*]u16, flags: u32) callconv(.winapi) u32;
extern "gdi32" fn GetGlyphOutlineW(dc: w.HDC, ch: u32, format: u32, gm: *GlyphMetrics, size: u32, buf: ?*anyopaque, mat: *const Mat2) callconv(.winapi) u32;

const DEFAULT_CHARSET: u32 = 1;
const OUT_OUTLINE_PRECIS: u32 = 8;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const ANTIALIASED_QUALITY: u32 = 4;
const DEFAULT_PITCH: u32 = 0;
const GGO_GRAY8_BITMAP: u32 = 6;
const GGO_GLYPH_INDEX: u32 = 0x80;
const GGI_MARK_NONEXISTING_GLYPHS: u32 = 1;
const GDI_ERROR: u32 = 0xFFFFFFFF;
const MISSING_GLYPH: u16 = 0xFFFF;
const MAX_FONTS: u32 = 16;
const FACE_MAX: u32 = 32;

const identity: Mat2 = .{
    .eM11 = .{ .fract = 0, .value = 1 },
    .eM12 = .{ .fract = 0, .value = 0 },
    .eM21 = .{ .fract = 0, .value = 0 },
    .eM22 = .{ .fract = 0, .value = 1 },
};

const Font = struct {
    dc: w.HDC,
    font: HFONT,
    old: ?HGDIOBJ,
};

var fonts: [MAX_FONTS]?Font = @splat(null);
var scratch: []u8 = &.{};

fn lowerAscii(c: u16) u16 {
    return if (c >= 'A' and c <= 'Z') c + 32 else c;
}

fn faceMatches(dc: w.HDC, want: []const u16) bool {
    var got: [FACE_MAX]u16 = @splat(0);
    const n = GetTextFaceW(dc, FACE_MAX, &got);
    if (n <= 0) return false;
    const len: usize = @intCast(@min(n, FACE_MAX));
    const name = std.mem.sliceTo(got[0..len], 0);
    if (name.len != want.len) return false;
    for (name, want) |a, b| if (lowerAscii(a) != lowerAscii(b)) return false;
    return true;
}

pub fn open(face: [*]const u16, face_len: u32, px: i32, weight: u32, out: *api.FontMetrics) i32 {
    out.* = .{ .ascent = 0, .descent = 0, .line_gap = 0 };
    if (face_len == 0 or face_len >= FACE_MAX or px <= 0 or px > 2048 or weight > 1000) return api.ERR_BAD_ARG;
    var slot: ?usize = null;
    for (fonts, 0..) |f, i| {
        if (f == null) {
            slot = i;
            break;
        }
    }
    const idx = slot orelse return api.ERR_FAILED;
    var name: [FACE_MAX:0]u16 = @splat(0);
    @memcpy(name[0..face_len], face[0..face_len]);
    const wt: i32 = if (weight == 0) 400 else @intCast(weight);
    const hf = CreateFontW(-px, 0, 0, 0, wt, 0, 0, 0, DEFAULT_CHARSET, OUT_OUTLINE_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, DEFAULT_PITCH, &name) orelse return api.ERR_FAILED;
    const dc = CreateCompatibleDC(null) orelse {
        _ = DeleteObject(hf);
        return api.ERR_FAILED;
    };
    const f: Font = .{ .dc = dc, .font = hf, .old = SelectObject(dc, hf) };
    var tm: TextMetricW = undefined;
    if (!faceMatches(dc, name[0..face_len]) or GetTextMetricsW(dc, &tm) == 0) {
        release(f);
        return api.ERR_UNSUPPORTED;
    }
    fonts[idx] = f;
    out.* = .{ .ascent = tm.tmAscent, .descent = tm.tmDescent, .line_gap = tm.tmExternalLeading };
    return @intCast(idx + 1);
}

fn release(f: Font) void {
    if (f.old) |o| _ = SelectObject(f.dc, o);
    _ = DeleteDC(f.dc);
    _ = DeleteObject(f.font);
}

fn get(id: i32) ?Font {
    if (id <= 0 or id > MAX_FONTS) return null;
    return fonts[@intCast(id - 1)];
}

fn ensureScratch(n: usize) bool {
    if (scratch.len >= n) return true;
    const size = std.mem.alignForward(usize, n, 64 * 1024);
    const mem = std.heap.page_allocator.alloc(u8, size) catch return false;
    if (scratch.len > 0) std.heap.page_allocator.free(scratch);
    scratch = mem;
    return true;
}

pub fn glyph(id: i32, codepoint: u32, out: *api.Glyph, pixels: ?[*]u8, cap: u32) i32 {
    out.* = .{ .width = 0, .height = 0, .bearing_x = 0, .bearing_y = 0, .advance = 0 };
    const f = get(id) orelse return api.ERR_BAD_ARG;
    if (codepoint > 0xFFFF or (codepoint >= 0xD800 and codepoint < 0xE000)) return api.ERR_UNSUPPORTED;
    const unit = [1]u16{@intCast(codepoint)};
    var index = [1]u16{MISSING_GLYPH};
    if (GetGlyphIndicesW(f.dc, &unit, 1, &index, GGI_MARK_NONEXISTING_GLYPHS) == GDI_ERROR or index[0] == MISSING_GLYPH) return api.ERR_FAILED;
    const format = GGO_GRAY8_BITMAP | GGO_GLYPH_INDEX;
    var gm: GlyphMetrics = undefined;
    const need = GetGlyphOutlineW(f.dc, index[0], format, &gm, 0, null, &identity);
    if (need == GDI_ERROR) return api.ERR_FAILED;
    out.advance = gm.gmCellIncX;
    if (need == 0) return api.OK;
    const bw = gm.gmBlackBoxX;
    const bh = gm.gmBlackBoxY;
    const pitch: usize = (@as(usize, bw) + 3) & ~@as(usize, 3);
    if (bw == 0 or bh == 0 or need < pitch * bh) return api.OK;
    out.width = bw;
    out.height = bh;
    out.bearing_x = gm.gmptGlyphOrigin.x;
    out.bearing_y = gm.gmptGlyphOrigin.y;
    const dst = pixels orelse return api.OK;
    const tight = @as(usize, bw) * bh;
    if (cap < tight) return api.OK;
    if (!ensureScratch(need)) return api.ERR_FAILED;
    const got = GetGlyphOutlineW(f.dc, index[0], format, &gm, need, scratch.ptr, &identity);
    if (got == GDI_ERROR or gm.gmBlackBoxX != bw or gm.gmBlackBoxY != bh) return api.ERR_FAILED;
    var y: usize = 0;
    while (y < bh) : (y += 1) {
        const src = scratch[y * pitch ..][0..bw];
        const row = dst[y * bw ..][0..bw];
        for (src, row) |s, *d| {
            const v: u32 = @min(s, 64);
            d.* = @intCast((v * 255 + 32) / 64);
        }
    }
    return api.OK;
}

pub fn close(id: i32) void {
    const f = get(id) orelse return;
    release(f);
    fonts[@intCast(id - 1)] = null;
}

pub fn shutdown() void {
    for (&fonts) |*slot| {
        if (slot.*) |f| release(f);
        slot.* = null;
    }
    if (scratch.len > 0) std.heap.page_allocator.free(scratch);
    scratch = &.{};
}
