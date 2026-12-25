pub const Draw = extern struct {
    vertices: u32,
    indices: u32,
    first: u32,
    count: u32,
    base: u32,
    instances: u32,
    instance_first: u32,
    instance_count: u32,
};

pub const max_buffers = 24576;
pub const max_textures = 1024;
pub const max_targets = 256;
pub const max_programs = 32;
pub const low_regs = 24;
pub const high_regs = 220;
pub const pixel_regs = 52;
pub const fix_reg = 23;

pub const Backend = struct {
    init: *const fn (*anyopaque, u32, u32) bool,
    shutdown: *const fn () void,
    resize: *const fn (u32, u32) bool,
    bufferCreate: *const fn (u32, u32, ?[*]const u8, bool) u32,
    bufferUpdate: *const fn (u32, u32, [*]const u8, u32) void,
    bufferDestroy: *const fn (u32) void,
    textureCreate: *const fn (u32, u32, u32, u32, ?[*]const u8) u32,
    textureUpdate: *const fn (u32, u32, u32, u32, u32, [*]const u8) void,
    textureDestroy: *const fn (u32) void,
    targetCreate: *const fn (u32, u32, u32) u32,
    targetTexture: *const fn (u32) u32,
    targetDestroy: *const fn (u32) void,
    programCreate: *const fn (u32, [*]const u8, u32, [*]const u8, u32) u32,
    pass: *const fn (u32, u32, *const [4]f32) void,
    /// The rectangle, then the part of the depth range it draws into.
    viewport: *const fn (i32, i32, i32, i32, [2]f32) void,
    scissor: *const fn (i32, i32, i32, i32) void,
    constants: *const fn (u32, u32, u32, [*]const f32) void,
    bind: *const fn (u32, u32, u32) void,
    state: *const fn (u32, u32, u32) void,
    draw: *const fn (*const Draw) void,
    program: *const fn (u32) void,
    present: *const fn (bool) bool,
    readback: *const fn ([*]u8, u32) bool,
};

pub var err_text: [2048]u8 = @splat(0);
pub var err_len: usize = 0;

pub fn fail(text: []const u8) void {
    err_len = @min(text.len, err_text.len);
    @memcpy(err_text[0..err_len], text[0..err_len]);
}

pub const strides = [3]u32{ 28, 36, 28 };
pub const instance_stride = 64;
pub const Attr = struct { slot: u8, offset: u16, kind: enum { f2, f3, f4, u4 } };
const base = [4]Attr{
    .{ .slot = 0, .offset = 0, .kind = .f3 },
    .{ .slot = 0, .offset = 12, .kind = .u4 },
    .{ .slot = 0, .offset = 16, .kind = .f2 },
    .{ .slot = 0, .offset = 24, .kind = .u4 },
};
pub const layouts = [3][]const Attr{
    &base,
    &(base ++ [2]Attr{ .{ .slot = 0, .offset = 28, .kind = .u4 }, .{ .slot = 0, .offset = 32, .kind = .u4 } }),
    &(base ++ [4]Attr{
        .{ .slot = 1, .offset = 0, .kind = .f4 },
        .{ .slot = 1, .offset = 16, .kind = .f4 },
        .{ .slot = 1, .offset = 32, .kind = .f4 },
        .{ .slot = 1, .offset = 48, .kind = .f4 },
    }),
};

pub fn Pool(comptime T: type, comptime n: usize) type {
    return struct {
        items: [n]T = @splat(.{}),
        used: [n]bool = @splat(false),
        cursor: usize = 0,
        const Self = @This();
        pub fn add(self: *Self, item: T) u32 {
            for (0..n) |k| {
                const i = (self.cursor + k) % n;
                if (!self.used[i]) {
                    self.used[i] = true;
                    self.items[i] = item;
                    self.cursor = i + 1;
                    return @truncate(i + 1);
                }
            }
            fail("resource pool exhausted");
            return 0;
        }
        pub fn full(self: *const Self) bool {
            for (self.used) |u| if (!u) return false;
            return true;
        }
        pub fn get(self: *Self, h: u32) ?*T {
            if (h == 0 or h > n or !self.used[h - 1]) return null;
            return &self.items[h - 1];
        }
        pub fn drop(self: *Self, h: u32) void {
            if (h != 0 and h <= n) {
                self.used[h - 1] = false;
                self.items[h - 1] = .{};
            }
        }
    };
}

/// Bytes in one row of texels, or of 4x4 blocks when the format is compressed.
pub fn rowBytes(format: u32, width: u32) u32 {
    return if (format == 4) (width + 3) / 4 * 16 else width * texelSize(format);
}
pub fn rows(format: u32, height: u32) u32 {
    return if (format == 4) (height + 3) / 4 else height;
}
pub fn texelSize(format: u32) u32 {
    return switch (format) {
        1 => 1,
        3 => 8,
        else => 4,
    };
}
