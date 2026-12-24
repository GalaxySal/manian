const w = @import("win.zig");
const L = @import("std").unicode.utf8ToUtf16LeStringLiteral;

pub const Event = extern struct { kind: u32, a: i32, b: i32, c: i32 };
pub var hwnd: w.Ptr = null;
pub var width: u32 = 0;
pub var height: u32 = 0;
var queue: [512]Event = undefined;
var head: usize = 0;
var tail: usize = 0;
var captured = false;
var focused = true;

const windowed_style: u32 = 0x00CF0000;

fn push(kind: u32, a: i32, b: i32, c: i32) void {
    const next = (tail + 1) % queue.len;
    if (next == head) return;
    queue[tail] = .{ .kind = kind, .a = a, .b = b, .c = c };
    tail = next;
}

fn low(v: anytype) i32 {
    return @as(i16, @bitCast(@as(u16, @truncate(@as(usize, @bitCast(v))))));
}

fn button(index: i32, down: bool) isize {
    push(5, index, @intFromBool(down), 0);
    return 0;
}

fn proc(h: w.Ptr, msg: u32, wp: usize, lp: isize) callconv(.winapi) isize {
    const key: i32 = @bitCast(@as(u32, @truncate(wp & 0xffff)));
    const scan: i32 = @bitCast(@as(u32, @truncate((@as(usize, @bitCast(lp)) >> 16) & 0x1ff)));
    switch (msg) {
        0x0010 => push(1, 0, 0, 0),
        0x0005 => {
            const l: usize = @bitCast(lp);
            const nw: u32 = @truncate(l & 0xffff);
            const nh: u32 = @truncate((l >> 16) & 0xffff);
            if (nw > 0 and nh > 0) {
                width = nw;
                height = nh;
                push(2, @bitCast(nw), @bitCast(nh), 0);
            }
        },
        0x0100, 0x0104 => push(3, key, @truncate((lp >> 30) & 1), scan),
        0x0101, 0x0105 => push(4, key, 0, scan),
        0x0102 => push(8, key, 0, 0),
        0x0201 => return button(0, true),
        0x0202 => return button(0, false),
        0x0204 => return button(1, true),
        0x0205 => return button(1, false),
        0x0207 => return button(2, true),
        0x0208 => return button(2, false),
        0x020A => push(6, low(wp >> 16), 0, 0),
        0x0200 => push(9, low(lp), low(lp >> 16), 0),
        0x0007, 0x0008 => {
            focused = msg == 7;
            push(10, @intFromBool(focused), 0, 0);
            applyCursor();
        },
        0x0020 => return if (captured) 1 else w.DefWindowProcW(h, msg, wp, lp),
        0x00FF => {
            var raw: w.RawMouse = .{};
            var size: u32 = @sizeOf(w.RawMouse);
            const got = w.GetRawInputData(lp, 0x10000003, &raw, &size, 24);
            if (got != 0xffffffff and raw.kind == 0 and raw.flags & 1 == 0) push(7, raw.dx, raw.dy, 0);
            return w.DefWindowProcW(h, msg, wp, lp);
        },
        0x0112 => if (wp & 0xfff0 != 0xF100) return w.DefWindowProcW(h, msg, wp, lp),
        else => return w.DefWindowProcW(h, msg, wp, lp),
    }
    return 0;
}

var hidden = false;
fn applyCursor() void {
    const want = captured and focused;
    if (want) {
        var r: w.Rect = .{};
        var p: w.Point = .{};
        _ = w.GetClientRect(hwnd, &r);
        _ = w.ClientToScreen(hwnd, &p);
        const clip: w.Rect = .{ .left = p.x, .top = p.y, .right = p.x + r.right, .bottom = p.y + r.bottom };
        _ = w.ClipCursor(&clip);
    } else _ = w.ClipCursor(null);
    if (want != hidden) {
        hidden = want;
        _ = w.ShowCursor(@intFromBool(!want));
    }
}

pub fn setCaptured(on: bool) void {
    if (captured == on) return;
    captured = on;
    applyCursor();
}

pub fn open(cw: i32, ch: i32, fullscreen: bool) bool {
    _ = w.SetProcessDpiAwarenessContext(-4);
    const instance = w.GetModuleHandleW(null);
    const class: w.WndClass = .{ .proc = proc, .instance = instance, .name = L("ManianWindow"), .style = 0x23, .cursor = w.LoadCursorW(null, 32512), .icon = w.LoadIconW(instance, 1), .small_icon = w.LoadIconW(instance, 1) };
    if (w.RegisterClassExW(&class) == 0) return false;
    hwnd = w.CreateWindowExW(0, class.name, L("Manian"), windowed_style, 0, 0, cw, ch, null, null, instance, null);
    if (hwnd == null) return false;
    const devices = [1]w.RawDevice{.{ .page = 1, .usage = 2, .flags = 0, .target = hwnd }};
    _ = w.RegisterRawInputDevices(&devices, 1, @sizeOf(w.RawDevice));
    setMode(cw, ch, fullscreen);
    return true;
}

pub fn setMode(cw: i32, ch: i32, fullscreen: bool) void {
    const sw = w.GetSystemMetrics(0);
    const sh = w.GetSystemMetrics(1);
    if (fullscreen) {
        _ = w.SetWindowLongPtrW(hwnd, -16, 0x90000000);
        _ = w.SetWindowPos(hwnd, null, 0, 0, sw, sh, 0x60);
    } else {
        var r: w.Rect = .{ .right = cw, .bottom = ch };
        _ = w.AdjustWindowRect(&r, windowed_style, 0);
        _ = w.SetWindowLongPtrW(hwnd, -16, windowed_style | 0x10000000);
        const ww = r.right - r.left;
        const wh = r.bottom - r.top;
        _ = w.SetWindowPos(hwnd, null, @divTrunc(@max(sw - ww, 0), 2), @divTrunc(@max(sh - wh, 0), 2), ww, wh, 0x60);
    }
    var c: w.Rect = .{};
    _ = w.GetClientRect(hwnd, &c);
    width = @max(c.right, 1);
    height = @max(c.bottom, 1);
    applyCursor();
}

pub fn poll(out: [*]Event, cap: usize) usize {
    var msg: w.Msg = .{};
    while (w.PeekMessageW(&msg, null, 0, 0, 1) != 0) {
        _ = w.TranslateMessage(&msg);
        _ = w.DispatchMessageW(&msg);
    }
    var n: usize = 0;
    while (n < cap and head != tail) : (n += 1) {
        out[n] = queue[head];
        head = (head + 1) % queue.len;
    }
    return n;
}

pub const Pad = extern struct { packet: u32 = 0, buttons: u16 = 0, lt: u8 = 0, rt: u8 = 0, lx: i16 = 0, ly: i16 = 0, rx: i16 = 0, ry: i16 = 0 };
const PadFn = *const fn (u32, *Pad) callconv(.winapi) u32;
var pad_fn: ?PadFn = null;
var pad_loaded = false;
pub fn gamepad(out: *Pad) bool {
    if (!pad_loaded) {
        pad_loaded = true;
        pad_fn = w.symbol(PadFn, "xinput1_4.dll", "XInputGetState") orelse w.symbol(PadFn, "xinput9_1_0.dll", "XInputGetState");
    }
    const f = pad_fn orelse return false;
    return f(0, out) == 0;
}

var font_dc: w.Ptr = null;
var fonts: [32]w.Ptr = @splat(null);
var font_count: usize = 0;
pub const Glyph = extern struct { w: u32, h: u32, x: i32, y: i32, advance: f32 };

pub fn fontAdd(bytes: [*]const u8, len: u32) void {
    var count: u32 = 0;
    _ = w.AddFontMemResourceEx(bytes, len, null, &count);
}
pub fn fontOpen(face: [*:0]const u16, px: i32, weight: i32, ascent: *i32, line: *i32) u32 {
    if (font_dc == null) font_dc = w.CreateCompatibleDC(null);
    const f = w.CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, 1, 7, 0, 5, 0, face) orelse return 0;
    // Slots are reused in turn: a font is only read right after it is opened.
    const slot = font_count % fonts.len;
    _ = w.SelectObject(font_dc, f);
    if (fonts[slot] != null) _ = w.DeleteObject(fonts[slot]);
    fonts[slot] = f;
    font_count += 1;
    var tm: w.TextMetric = .{};
    _ = w.GetTextMetricsW(font_dc, &tm);
    ascent.* = tm.ascent;
    line.* = tm.height;
    return @truncate(slot + 1);
}

pub fn fontGlyph(font: u32, letter: u32, out: *Glyph, pixels: [*]u8, cap: u32) bool {
    if (font == 0 or font > @min(font_count, fonts.len)) return false;
    _ = w.SelectObject(font_dc, fonts[font - 1]);
    // The top bit asks for a glyph by its number in the font, not by its letter.
    const code = letter & 0x7fffffff;
    const how: u32 = if (letter >> 31 == 1) 0x86 else 6;
    var gm: w.GlyphMetrics = .{};
    const mat: w.Mat2 = .{};
    const need = w.GetGlyphOutlineW(font_dc, code, how, &gm, 0, null, &mat);
    if (need == 0xffffffff) return false;
    out.* = .{ .w = 0, .h = 0, .x = gm.x, .y = gm.y, .advance = @floatFromInt(gm.inc_x) };
    if (need == 0) return true;
    if (need > cap) return false;
    if (w.GetGlyphOutlineW(font_dc, code, how, &gm, need, pixels, &mat) == 0xffffffff) return false;
    const pitch = (gm.w + 3) & ~@as(u32, 3);
    for (0..gm.h) |y| for (0..gm.w) |x| {
        pixels[y * gm.w + x] = @truncate(@min(@as(u32, pixels[y * pitch + x]) * 255 / 64, 255));
    };
    out.w = gm.w;
    out.h = gm.h;
    return true;
}
