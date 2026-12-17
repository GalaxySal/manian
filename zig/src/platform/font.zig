const std = @import("std");
const api = @import("../api.zig");
const w = @import("../win.zig");
const sys = @import("sys.zig");

const TEXTMETRICW = extern struct {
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

const GLYPHMETRICS = extern struct {
    gmBlackBoxX: u32,
    gmBlackBoxY: u32,
    gmptGlyphOrigin: w.POINT,
    gmCellIncX: i16,
    gmCellIncY: i16,
};

const FIXED = extern struct { fract: u16, value: i16 };
const MAT2 = extern struct { eM11: FIXED, eM12: FIXED, eM21: FIXED, eM22: FIXED };

const GGO_GRAY8_BITMAP: u32 = 6;
const GDI_ERROR: u32 = 0xFFFF_FFFF;
const DEFAULT_CHARSET: u32 = 1;
const OUT_TT_PRECIS: u32 = 4;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const ANTIALIASED_QUALITY: u32 = 4;
const LF_FACESIZE = 32;
const MAX_PIXEL_HEIGHT: u32 = 512;
const MAX_ATLAS: u32 = 16384;

extern "gdi32" fn CreateCompatibleDC(dc: ?w.HDC) callconv(.winapi) ?w.HDC;
extern "gdi32" fn DeleteDC(dc: w.HDC) callconv(.winapi) w.BOOL;
extern "gdi32" fn CreateFontW(height: i32, width: i32, escapement: i32, orientation: i32, weight: i32, italic: u32, underline: u32, strikeout: u32, charset: u32, out_precision: u32, clip_precision: u32, quality: u32, pitch_family: u32, face: [*:0]const u16) callconv(.winapi) ?w.HFONT;
extern "gdi32" fn SelectObject(dc: w.HDC, obj: w.HGDIOBJ) callconv(.winapi) ?w.HGDIOBJ;
extern "gdi32" fn DeleteObject(obj: w.HGDIOBJ) callconv(.winapi) w.BOOL;
extern "gdi32" fn GetTextMetricsW(dc: w.HDC, tm: *TEXTMETRICW) callconv(.winapi) w.BOOL;
extern "gdi32" fn GetTextFaceW(dc: w.HDC, count: i32, name: [*]u16) callconv(.winapi) i32;
extern "gdi32" fn GetGlyphOutlineW(dc: w.HDC, ch: u32, fmt: u32, gm: *GLYPHMETRICS, size: u32, buf: ?*anyopaque, mat: *const MAT2) callconv(.winapi) u32;

const identity = MAT2{
    .eM11 = .{ .fract = 0, .value = 1 },
    .eM12 = .{ .fract = 0, .value = 0 },
    .eM21 = .{ .fract = 0, .value = 0 },
    .eM22 = .{ .fract = 0, .value = 1 },
};

const Packer = struct {
    aw: usize,
    ah: usize,
    x: usize = 1,
    y: usize = 1,
    row_h: usize = 0,

    fn place(p: *Packer, gw: usize, gh: usize) ?[2]usize {
        if (gw + 2 > p.aw) return null;
        if (p.x + gw + 1 > p.aw) {
            p.y += p.row_h + 1;
            p.x = 1;
            p.row_h = 0;
        }
        if (p.y + gh + 1 > p.ah) return null;
        const at = [2]usize{ p.x, p.y };
        p.x += gw + 1;
        p.row_h = @max(p.row_h, gh);
        return at;
    }
};

const Raster = struct {
    dc: w.HDC,
    ascent: i32,
    atlas: []u8,
    packer: Packer,
    scratch: []u8 = &.{},

    fn deinit(r: *Raster) void {
        if (r.scratch.len > 0) std.heap.page_allocator.free(r.scratch);
        r.scratch = &.{};
    }

    fn reserve(r: *Raster, size: usize) bool {
        if (size <= r.scratch.len) return true;
        r.deinit();
        r.scratch = std.heap.page_allocator.alloc(u8, @max(size, 64 * 1024)) catch return false;
        return true;
    }

    fn glyph(r: *Raster, cp: u32, g: *api.Glyph) u32 {
        g.* = .{ .codepoint = cp, .x = 0, .y = 0, .w = 0, .h = 0, .xoff = 0, .yoff = 0, .advance = 0 };
        if (cp > 0xFFFF) return api.OK;
        var gm: GLYPHMETRICS = undefined;
        const need = GetGlyphOutlineW(r.dc, cp, GGO_GRAY8_BITMAP, &gm, 0, null, &identity);
        if (need == GDI_ERROR) return api.OK;
        g.advance = @floatFromInt(gm.gmCellIncX);
        const bw: usize = gm.gmBlackBoxX;
        const bh: usize = gm.gmBlackBoxY;
        if (need == 0 or bw == 0 or bh == 0) return api.OK;
        const pitch = (bw + 3) & ~@as(usize, 3);
        const bytes = std.math.mul(usize, pitch, bh) catch return api.ERR_FAIL;
        if (bytes > need) return api.ERR_FAIL;
        if (!r.reserve(need)) return api.ERR_OOM;
        if (GetGlyphOutlineW(r.dc, cp, GGO_GRAY8_BITMAP, &gm, need, r.scratch.ptr, &identity) == GDI_ERROR) return api.ERR_FAIL;
        if (gm.gmBlackBoxX != bw or gm.gmBlackBoxY != bh) return api.ERR_FAIL;

        const at = r.packer.place(bw, bh) orelse return api.ERR_OOM;
        const aw = r.packer.aw;
        var row: usize = 0;
        while (row < bh) : (row += 1) {
            const src = r.scratch[row * pitch ..][0..bw];
            const dst = r.atlas[(at[1] + row) * aw + at[0] ..][0..bw];
            for (dst, src) |*d, v| d.* = @intCast((@as(u32, @min(v, 64)) * 255 + 32) / 64);
        }
        g.x = @intCast(at[0]);
        g.y = @intCast(at[1]);
        g.w = @intCast(bw);
        g.h = @intCast(bh);
        g.xoff = std.math.cast(i16, gm.gmptGlyphOrigin.x) orelse return api.ERR_FAIL;
        g.yoff = std.math.cast(i16, r.ascent - gm.gmptGlyphOrigin.y) orelse return api.ERR_FAIL;
        return api.OK;
    }
};

fn faceMatches(dc: w.HDC, want: [:0]const u16) bool {
    var got: [LF_FACESIZE]u16 = @splat(0);
    const n = GetTextFaceW(dc, got.len, &got);
    if (n <= 0 or n > got.len) return false;
    got[got.len - 1] = 0;
    return sys.CompareStringOrdinal(want.ptr, -1, &got, -1, 1) == sys.CSTR_EQUAL;
}

pub fn rasterize(desc: *api.FontDesc) u32 {
    const face = desc.face orelse return api.ERR_ARG;
    const atlas_ptr = desc.atlas orelse return api.ERR_ARG;
    if (desc.pixel_height == 0 or desc.pixel_height > MAX_PIXEL_HEIGHT) return api.ERR_ARG;
    if (desc.atlas_w < 4 or desc.atlas_h < 4 or desc.atlas_w > MAX_ATLAS or desc.atlas_h > MAX_ATLAS) return api.ERR_ARG;
    const count: usize = desc.count;
    const cps: []const u32 = if (count == 0) &.{} else (desc.codepoints orelse return api.ERR_ARG)[0..count];
    const glyphs: []api.Glyph = if (count == 0) &.{} else (desc.glyphs orelse return api.ERR_ARG)[0..count];

    var name: [LF_FACESIZE]u16 = undefined;
    const wface = w.utf8ToWide(face[0..w.cstrLen(face)], &name) orelse return api.ERR_ARG;
    if (wface.len == 0) return api.ERR_ARG;

    const dc = CreateCompatibleDC(null) orelse return api.ERR_FAIL;
    defer _ = DeleteDC(dc);
    const ph: i32 = @intCast(desc.pixel_height);
    const weight: i32 = @intCast(@min(desc.weight, 1000));
    const font = CreateFontW(-ph, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_TT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, wface.ptr) orelse return api.ERR_FAIL;
    defer _ = DeleteObject(font);
    const prev = SelectObject(dc, font) orelse return api.ERR_FAIL;
    defer _ = SelectObject(dc, prev);
    if (!faceMatches(dc, wface)) return api.ERR_UNSUPPORTED;

    var tm: TEXTMETRICW = undefined;
    if (GetTextMetricsW(dc, &tm) == 0) return api.ERR_FAIL;
    desc.ascent = @floatFromInt(tm.tmAscent);
    desc.line_height = @floatFromInt(tm.tmHeight + tm.tmExternalLeading);

    const aw: usize = desc.atlas_w;
    const ah: usize = desc.atlas_h;
    const atlas = atlas_ptr[0 .. aw * ah];
    @memset(atlas, 0);
    var r = Raster{ .dc = dc, .ascent = tm.tmAscent, .atlas = atlas, .packer = .{ .aw = aw, .ah = ah } };
    defer r.deinit();
    for (cps, glyphs) |cp, *g| {
        const status = r.glyph(cp, g);
        if (status != api.OK) return status;
    }
    return api.OK;
}
