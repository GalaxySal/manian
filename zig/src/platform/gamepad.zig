const std = @import("std");
const api = @import("../api.zig");
const w = @import("../win.zig");
const sys = @import("sys.zig");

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
    Gamepad: XInputGamepad,
};

const XInputVibration = extern struct {
    wLeftMotorSpeed: u16,
    wRightMotorSpeed: u16,
};

const GetStateFn = *const fn (u32, *XInputState) callconv(.winapi) u32;
const SetStateFn = *const fn (u32, *XInputVibration) callconv(.winapi) u32;

const ERROR_SUCCESS: u32 = 0;
const MAX_PADS: u32 = 4;
const PROBE_INTERVAL_MS: u64 = 2000;

const State = struct {
    load_tried: bool = false,
    get_state: ?GetStateFn = null,
    set_state: ?SetStateFn = null,
    slot: ?u32 = null,
    next_probe: u64 = 0,
    prev_buttons: u32 = 0,
    rumble_low: u16 = 0,
    rumble_high: u16 = 0,
};

var s: State = .{};

fn load() void {
    s.load_tried = true;
    const names = [_][*:0]const u16{
        std.unicode.utf8ToUtf16LeStringLiteral("xinput1_4.dll"),
        std.unicode.utf8ToUtf16LeStringLiteral("xinput9_1_0.dll"),
    };
    for (names) |name| {
        const m = w.LoadLibraryW(name) orelse continue;
        const get = sys.loadProc(GetStateFn, m, "XInputGetState") orelse {
            _ = w.FreeLibrary(m);
            continue;
        };
        s.get_state = get;
        s.set_state = sys.loadProc(SetStateFn, m, "XInputSetState");
        return;
    }
}

fn axis(v: i16) f32 {
    const f: f32 = @floatFromInt(v);
    return @max(f / 32767.0, -1.0);
}

fn trigger(v: u8) f32 {
    const f: f32 = @floatFromInt(v);
    return f / 255.0;
}

fn findPad(get: GetStateFn, st: *XInputState) bool {
    if (s.slot) |slot| {
        if (get(slot, st) == ERROR_SUCCESS) return true;
        s.slot = null;
        s.prev_buttons = 0;
        s.rumble_low = 0;
        s.rumble_high = 0;
    }
    const now = sys.GetTickCount64();
    if (now < s.next_probe) return false;
    s.next_probe = now + PROBE_INTERVAL_MS;
    var i: u32 = 0;
    while (i < MAX_PADS) : (i += 1) {
        if (get(i, st) == ERROR_SUCCESS) {
            s.slot = i;
            return true;
        }
    }
    return false;
}

pub fn poll(out: *api.Gamepad) void {
    out.* = .{ .connected = 0, .buttons = 0, .pressed = 0, .pad = 0, .lx = 0, .ly = 0, .rx = 0, .ry = 0, .lt = 0, .rt = 0 };
    if (!s.load_tried) load();
    const get = s.get_state orelse return;
    var st: XInputState = undefined;
    if (!findPad(get, &st)) return;
    const g = st.Gamepad;
    const buttons: u32 = g.wButtons;
    out.connected = 1;
    out.buttons = buttons;
    out.pressed = buttons & ~s.prev_buttons;
    out.lx = axis(g.sThumbLX);
    out.ly = axis(g.sThumbLY);
    out.rx = axis(g.sThumbRX);
    out.ry = axis(g.sThumbRY);
    out.lt = trigger(g.bLeftTrigger);
    out.rt = trigger(g.bRightTrigger);
    s.prev_buttons = buttons;
}

fn motor(v: f32) u16 {
    if (!(v > 0)) return 0;
    if (v >= 1) return 65535;
    return @round(v * 65535.0);
}

pub fn rumble(low: f32, high: f32) void {
    const set = s.set_state orelse return;
    const slot = s.slot orelse return;
    const l = motor(low);
    const h = motor(high);
    if (l == s.rumble_low and h == s.rumble_high) return;
    var vib = XInputVibration{ .wLeftMotorSpeed = l, .wRightMotorSpeed = h };
    if (set(slot, &vib) == ERROR_SUCCESS) {
        s.rumble_low = l;
        s.rumble_high = h;
    }
}
