const api = @import("../api.zig");

pub fn open(sample_rate: u32, channels: u32) u32 {
    _ = sample_rate;
    _ = channels;
    return api.ERR_UNSUPPORTED;
}
pub fn write(samples: [*]const f32, frames: u32) u32 {
    _ = samples;
    _ = frames;
    return 0;
}
pub fn buffered() u32 {
    return 0;
}
pub fn close() void {}
