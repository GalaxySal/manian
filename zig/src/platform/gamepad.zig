const api = @import("../api.zig");

pub fn state(index: u32, out: *api.Gamepad) i32 {
    _ = index;
    out.* = .{ .connected = 0, .buttons = 0, .lt = 0, .rt = 0, .lx = 0, .ly = 0, .rx = 0, .ry = 0 };
    return api.ERR_UNSUPPORTED;
}

pub fn rumble(index: u32, low: f32, high: f32) void {
    _ = index;
    _ = low;
    _ = high;
}
