const api = @import("../api.zig");
const win32 = @import("../win32.zig");

pub const Backend = struct {
    shutdown: *const fn () void,
    resize: *const fn (w: u32, h: u32) void,
    caps: *const fn (out: *api.Caps) void,
    frame_begin: *const fn () i32,
    frame_end: *const fn (vsync: u32) i32,
    buffer_create: *const fn (kind: u32, size: u32, data: ?[*]const u8, dynamic: u32) u32,
    buffer_update: *const fn (h: u32, offset: u32, size: u32, data: [*]const u8) void,
    buffer_destroy: *const fn (h: u32) void,
    texture_create: *const fn (w: u32, h: u32, format: u32, mips: u32, data: ?[*]const u8) u32,
    texture_update: *const fn (h: u32, x: u32, y: u32, w: u32, hh: u32, data: [*]const u8) void,
    texture_destroy: *const fn (h: u32) void,
    target_create: *const fn (w: u32, h: u32, format: u32, depth: u32) u32,
    target_texture: *const fn (t: u32) u32,
    target_destroy: *const fn (t: u32) void,
    program_create: *const fn (layout: u32, vs: [*]const u8, vs_len: u32, ps: [*]const u8, ps_len: u32) u32,
    program_destroy: *const fn (h: u32) void,
    begin_pass: *const fn (target: u32, clear: u32, rgba: *const [4]f32, depth: f32) void,
    viewport: *const fn (x: i32, y: i32, w: u32, h: u32) void,
    scissor: *const fn (x: i32, y: i32, w: u32, h: u32) void,
    bind_program: *const fn (h: u32) void,
    constants: *const fn (stage: u32, first: u32, count: u32, data: [*]const f32) void,
    bind_texture: *const fn (slot: u32, tex: u32, sampler: u32) void,
    render_state: *const fn (blend: u32, depth: u32, cull: u32) void,
    draw: *const fn (d: *const api.Draw) void,
    screenshot: *const fn (out: ?[*]u8, cap: u32, w: *u32, h: *u32) i32,
};

pub const InitFn = *const fn (hwnd: win32.HWND, desc: *const api.GfxDesc) ?Backend;

var err_buf: [1024]u8 = @splat(0);
var err_len: u32 = 0;

pub fn setError(msg: []const u8) void {
    const n: u32 = @min(msg.len, err_buf.len);
    @memcpy(err_buf[0..n], msg[0..n]);
    err_len = n;
}

pub fn appendError(msg: []const u8) void {
    const room: u32 = @as(u32, err_buf.len) - err_len;
    const n: u32 = @min(msg.len, room);
    @memcpy(err_buf[err_len .. err_len + n], msg[0..n]);
    err_len += n;
}

pub fn errorText() []const u8 {
    return err_buf[0..err_len];
}

pub fn Pool(comptime T: type, comptime N: u32) type {
    return struct {
        items: [N]T = undefined,
        used: [N]bool = @splat(false),
        hint: u32 = 0,

        const Self = @This();

        pub fn add(self: *Self, v: T) u32 {
            var i: u32 = 0;
            while (i < N) : (i += 1) {
                const idx = (self.hint + i) % N;
                if (!self.used[idx]) {
                    self.used[idx] = true;
                    self.items[idx] = v;
                    self.hint = (idx + 1) % N;
                    return idx + 1;
                }
            }
            return 0;
        }

        pub fn get(self: *Self, h: u32) ?*T {
            if (h == 0 or h > N) return null;
            if (!self.used[h - 1]) return null;
            return &self.items[h - 1];
        }

        pub fn remove(self: *Self, h: u32) ?T {
            if (h == 0 or h > N) return null;
            if (!self.used[h - 1]) return null;
            self.used[h - 1] = false;
            return self.items[h - 1];
        }

        pub fn iterator(self: *Self) Iterator {
            return .{ .pool = self, .idx = 0 };
        }

        pub const Iterator = struct {
            pool: *Self,
            idx: u32,

            pub fn next(it: *Iterator) ?*T {
                while (it.idx < N) {
                    const i = it.idx;
                    it.idx += 1;
                    if (it.pool.used[i]) return &it.pool.items[i];
                }
                return null;
            }
        };
    };
}
