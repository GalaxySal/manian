const api = @import("../api.zig");

pub fn open(cb: api.AudioCallback, user: ?*anyopaque, out: *api.AudioInfo) i32 {
    _ = cb;
    _ = user;
    out.* = .{ .sample_rate = 0, .channels = 0, .period_frames = 0 };
    return api.ERR_UNSUPPORTED;
}

pub fn close() void {}
