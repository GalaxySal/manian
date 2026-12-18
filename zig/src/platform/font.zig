const api = @import("../api.zig");

pub fn open(face: [*]const u16, face_len: u32, px: i32, weight: u32, out: *api.FontMetrics) i32 {
    _ = face;
    _ = face_len;
    _ = px;
    _ = weight;
    out.* = .{ .ascent = 0, .descent = 0, .line_gap = 0 };
    return api.ERR_UNSUPPORTED;
}

pub fn glyph(font: i32, codepoint: u32, out: *api.Glyph, pixels: ?[*]u8, cap: u32) i32 {
    _ = font;
    _ = codepoint;
    _ = pixels;
    _ = cap;
    out.* = .{ .width = 0, .height = 0, .bearing_x = 0, .bearing_y = 0, .advance = 0 };
    return api.ERR_UNSUPPORTED;
}

pub fn close(font: i32) void {
    _ = font;
}
