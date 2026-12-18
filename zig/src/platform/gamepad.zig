const api = @import("../api.zig");
const w = @import("../win32.zig");

const XInputGamepad = extern struct {
    wButtons: u16,
    bLeftTrigger: u8,
    bRightTrigger: u8,
    sThumbLX: i16,
    sThumbLY: i16,
    sThumbRX: i16,
    sThumbRY: i16,
};

const XInputState = extern struct {
    dwPacketNumber: u32,
    gamepad: XInputGamepad,
};

const XInputVibration = extern struct {
    wLeftMotorSpeed: u16,
    wRightMotorSpeed: u16,
};

const GetStateFn = *const fn (u32, *XInputState) callconv(.winapi) u32;
const SetStateFn = *const fn (u32, *XInputVibration) callconv(.winapi) u32;

const ERROR_SUCCESS: u32 = 0;
const MAX_PADS: u32 = 4;
const RETRY_MS: u64 = 2000;

var lib: ?w.HMODULE = null;
var load_tried: bool = false;
var get_state: ?GetStateFn = null;
var set_state: ?SetStateFn = null;
var connected: [MAX_PADS]bool = @splat(false);
var next_probe: [MAX_PADS]u64 = @splat(0);

fn load() bool {
    if (get_state != null) return true;
    if (load_tried) return false;
    load_tried = true;
    const m = w.LoadLibraryW(w.utf16("xinput1_4.dll")) orelse w.LoadLibraryW(w.utf16("xinput9_1_0.dll")) orelse return false;
    const g = w.loadProc(GetStateFn, m, "XInputGetState") orelse {
        _ = w.FreeLibrary(m);
        return false;
    };
    lib = m;
    get_state = g;
    set_state = w.loadProc(SetStateFn, m, "XInputSetState");
    return true;
}

fn stick(v: i16) f32 {
    const f: f32 = @floatFromInt(v);
    return @max(f / 32767.0, -1.0);
}

pub fn state(index: u32, out: *api.Gamepad) i32 {
    out.* = .{ .connected = 0, .buttons = 0, .lt = 0, .rt = 0, .lx = 0, .ly = 0, .rx = 0, .ry = 0 };
    if (index >= MAX_PADS) return api.ERR_BAD_ARG;
    if (!load()) return api.ERR_UNSUPPORTED;
    const get = get_state orelse return api.ERR_UNSUPPORTED;
    if (!connected[index]) {
        const now = w.GetTickCount64();
        if (now < next_probe[index]) return api.OK;
        next_probe[index] = now + RETRY_MS;
    }
    var s: XInputState = undefined;
    if (get(index, &s) != ERROR_SUCCESS) {
        if (connected[index]) next_probe[index] = w.GetTickCount64() + RETRY_MS;
        connected[index] = false;
        return api.OK;
    }
    connected[index] = true;
    const g = s.gamepad;
    out.* = .{
        .connected = 1,
        .buttons = g.wButtons,
        .lt = @as(f32, @floatFromInt(g.bLeftTrigger)) / 255.0,
        .rt = @as(f32, @floatFromInt(g.bRightTrigger)) / 255.0,
        .lx = stick(g.sThumbLX),
        .ly = stick(g.sThumbLY),
        .rx = stick(g.sThumbRX),
        .ry = stick(g.sThumbRY),
    };
    return api.OK;
}

fn motor(v: f32) u16 {
    const c = if (v > 0) @min(v, 1.0) else 0.0;
    return @round(c * 65535.0);
}

pub fn rumble(index: u32, low: f32, high: f32) void {
    if (index >= MAX_PADS or !connected[index]) return;
    const set = set_state orelse return;
    var v: XInputVibration = .{ .wLeftMotorSpeed = motor(low), .wRightMotorSpeed = motor(high) };
    _ = set(index, &v);
}

pub fn shutdown() void {
    var i: u32 = 0;
    while (i < MAX_PADS) : (i += 1) {
        rumble(i, 0, 0);
        connected[i] = false;
        next_probe[i] = 0;
    }
    if (lib) |m| _ = w.FreeLibrary(m);
    lib = null;
    get_state = null;
    set_state = null;
    load_tried = false;
}
