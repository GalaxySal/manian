const api = @import("../api.zig");

pub fn poll(out: *api.Gamepad) void {
    out.* = .{ .connected = 0, .buttons = 0, .pressed = 0, .pad = 0, .lx = 0, .ly = 0, .rx = 0, .ry = 0, .lt = 0, .rt = 0 };
}
pub fn rumble(low: f32, high: f32) void {
    _ = low;
    _ = high;
}
