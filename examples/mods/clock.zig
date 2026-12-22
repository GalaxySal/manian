//! Native plugin sample: holding still for ten seconds tells the time.
//! Build: zig build-lib examples/mods/clock.zig -dynamic -target x86_64-windows-msvc -O ReleaseSafe -femit-bin=mods/clock.dll
const std = @import("std");

const Api = extern struct {
    version: u32,
    note: *const fn ([*]const u8, u32) callconv(.c) void,
    money: *const fn (i64) callconv(.c) void,
    hour: *const fn (f32) callconv(.c) void,
    rain: *const fn (f32) callconv(.c) void,
    vehicle: *const fn (u32) callconv(.c) void,
};
const Snapshot = extern struct { pos: [3]f32, yaw: f32, hour: f32, speed: f32, health: f32, wanted: u32, money: i64 };

var api: ?*const Api = null;
var still: f32 = 0;

fn update(s: *const Snapshot, dt: f32) callconv(.c) void {
    const a = api orelse return;
    const before = still;
    still = if (s.speed < 0.1) still + dt else 0;
    if (before < 10 and still >= 10) {
        var buf: [32]u8 = undefined;
        const minutes: u32 = @intFromFloat(s.hour * 60);
        const text = std.fmt.bufPrint(&buf, "{d:0>2}:{d:0>2}", .{ minutes / 60, minutes % 60 }) catch return;
        a.note(text.ptr, @intCast(text.len));
    }
}

export fn manian_plugin(table: *const Api) callconv(.c) ?*const fn (*const Snapshot, f32) callconv(.c) void {
    if (table.version != 1) return null;
    api = table;
    return &update;
}
