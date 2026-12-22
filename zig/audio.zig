const w = @import("win.zig");
pub const Fill = *const fn ([*]f32, u32) callconv(.c) void;

const enumerator_class = w.Guid{ .a = 0xBCDE0395, .b = 0xE52F, .c = 0x467C, .d = .{ 0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E } };
const enumerator_id = w.Guid{ .a = 0xA95664D2, .b = 0x9614, .c = 0x4F35, .d = .{ 0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6 } };
const client_id = w.Guid{ .a = 0x1CB9AD4C, .b = 0xDBFA, .c = 0x4c32, .d = .{ 0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2 } };
const render_id = w.Guid{ .a = 0xF294ACFC, .b = 0x3146, .c = 0x4483, .d = .{ 0xA7, 0xBF, 0xAD, 0xDC, 0xA7, 0xC2, 0x60, 0xE2 } };
const Format = extern struct { tag: u16, channels: u16, rate: u32, bytes: u32, block_bits: u32, extra: u16 };

pub const rate = 48000;
var callback: ?Fill = null;
var running = false;

pub fn open(cb: Fill) bool {
    if (running) return false;
    callback = cb;
    running = true;
    if (w.CreateThread(null, 0, threadMain, null, 0, null) == null) {
        running = false;
        return false;
    }
    return true;
}

pub fn close() void {
    @atomicStore(bool, &running, false, .release);
    w.Sleep(30);
}

fn threadMain(_: w.Ptr) callconv(.winapi) u32 {
    _ = w.CoInitializeEx(null, 0);
    _ = w.SetThreadPriority(w.GetCurrentThread(), 15);
    while (@atomicLoad(bool, &running, .acquire)) {
        session();
        w.Sleep(400);
    }
    return 0;
}

fn session() void {
    var enumerator: w.Ptr = null;
    var device: w.Ptr = null;
    var client: w.Ptr = null;
    var render: w.Ptr = null;
    defer {
        w.release(render);
        w.release(client);
        w.release(device);
        w.release(enumerator);
    }
    if (w.CoCreateInstance(&enumerator_class, null, 23, &enumerator_id, &enumerator) < 0) return;
    const e = enumerator orelse return;
    if (w.method(*const fn (w.Obj, u32, u32, *w.Ptr) callconv(.winapi) i32, e, 4)(e, 0, 0, &device) < 0) return;
    const d = device orelse return;
    if (w.method(*const fn (w.Obj, *const w.Guid, u32, w.Ptr, *w.Ptr) callconv(.winapi) i32, d, 3)(d, &client_id, 23, null, &client) < 0) return;
    const c = client orelse return;
    const format: Format = .{ .tag = 3, .channels = 2, .rate = rate, .bytes = rate * 8, .block_bits = 8 | (32 << 16), .extra = 0 };
    const flags: u32 = 0x00040000 | 0x80000000 | 0x08000000;
    if (w.method(*const fn (w.Obj, u32, u32, i64, i64, *const Format, w.Ptr) callconv(.winapi) i32, c, 3)(c, 0, flags, 400000, 0, &format, null) < 0) return;
    const event = w.CreateEventW(null, 0, 0, null);
    if (w.method(*const fn (w.Obj, w.Ptr) callconv(.winapi) i32, c, 13)(c, event) < 0) return;
    if (w.method(*const fn (w.Obj, *const w.Guid, *w.Ptr) callconv(.winapi) i32, c, 14)(c, &render_id, &render) < 0) return;
    const r = render orelse return;
    var frames: u32 = 0;
    if (w.method(*const fn (w.Obj, *u32) callconv(.winapi) i32, c, 4)(c, &frames) < 0) return;
    if (w.method(*const fn (w.Obj) callconv(.winapi) i32, c, 10)(c) < 0) return;
    while (@atomicLoad(bool, &running, .acquire)) {
        _ = w.WaitForSingleObject(event, 200);
        var padding: u32 = 0;
        if (w.method(*const fn (w.Obj, *u32) callconv(.winapi) i32, c, 6)(c, &padding) < 0) break;
        const n = frames -| padding;
        if (n == 0) continue;
        var data: ?[*]f32 = null;
        if (w.method(*const fn (w.Obj, u32, *?[*]f32) callconv(.winapi) i32, r, 3)(r, n, &data) < 0) break;
        if (data) |p| {
            if (callback) |cb| cb(p, n);
        }
        if (w.method(*const fn (w.Obj, u32, u32) callconv(.winapi) i32, r, 4)(r, n, 0) < 0) break;
    }
    _ = w.method(*const fn (w.Obj) callconv(.winapi) i32, c, 11)(c);
}
