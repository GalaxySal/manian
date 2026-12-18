const api = @import("../api.zig");
const w = @import("../win32.zig");

const QUEUE_CAP: u32 = 512;

var queue: [QUEUE_CAP]api.Event = undefined;
var q_head: u32 = 0;
var q_len: u32 = 0;

var hwnd_g: ?w.HWND = null;
var instance: ?w.HINSTANCE = null;
var cursor_mode: u32 = api.CURSOR_NORMAL;
var focused: bool = true;
var raw_dx: i32 = 0;
var raw_dy: i32 = 0;
var high_surrogate: u16 = 0;
var client_w: u32 = 0;
var client_h: u32 = 0;
var arrow: ?w.HCURSOR = null;
var qpc_freq: i64 = 1;
var windowed_rect: w.RECT = .{ .left = 0, .top = 0, .right = 0, .bottom = 0 };
var window_mode: u32 = api.WINDOW_WINDOWED;

const class_name = w.utf16("ManianWindow");

pub fn hwnd() ?w.HWND {
    return hwnd_g;
}

fn push(kind: u32, a: i32, b: i32, c: i32) void {
    if (q_len >= QUEUE_CAP) return;
    const idx = (q_head + q_len) % QUEUE_CAP;
    queue[idx] = .{ .kind = kind, .a = a, .b = b, .c = c };
    q_len += 1;
}

fn loword(v: isize) u16 {
    const u: usize = @bitCast(v);
    return @truncate(u);
}

fn hiword(v: isize) u16 {
    const u: usize = @bitCast(v);
    return @truncate(u >> 16);
}

fn sloword(v: isize) i32 {
    const s: i16 = @bitCast(loword(v));
    return s;
}

fn shiword(v: isize) i32 {
    const s: i16 = @bitCast(hiword(v));
    return s;
}

fn applyClip() void {
    const h = hwnd_g orelse return;
    if (cursor_mode != api.CURSOR_CAPTURED or !focused) {
        _ = w.ClipCursor(null);
        return;
    }
    var r: w.RECT = undefined;
    if (w.GetClientRect(h, &r) == 0) return;
    var tl: w.POINT = .{ .x = r.left, .y = r.top };
    var br: w.POINT = .{ .x = r.right, .y = r.bottom };
    _ = w.ClientToScreen(h, &tl);
    _ = w.ClientToScreen(h, &br);
    const clip: w.RECT = .{ .left = tl.x, .top = tl.y, .right = br.x, .bottom = br.y };
    _ = w.ClipCursor(&clip);
}

fn readRaw(lp: w.LPARAM) void {
    var buf: [64]u8 align(8) = undefined;
    var len: u32 = buf.len;
    const handle: w.HANDLE = @ptrFromInt(@as(usize, @bitCast(lp)));
    const got = w.GetRawInputData(handle, w.RID_INPUT, &buf, &len, @sizeOf(w.RAWINPUTHEADER));
    if (got == 0 or got == 0xFFFFFFFF) return;
    if (got < @sizeOf(w.RAWINPUTHEADER) + @sizeOf(w.RAWMOUSE)) return;
    const header: *const w.RAWINPUTHEADER = @ptrCast(@alignCast(&buf));
    if (header.dwType != w.RIM_TYPEMOUSE) return;
    const mouse: *const w.RAWMOUSE = @ptrCast(@alignCast(&buf[@sizeOf(w.RAWINPUTHEADER)]));
    if ((mouse.usFlags & w.MOUSE_MOVE_ABSOLUTE) != 0) return;
    raw_dx +%= mouse.lLastX;
    raw_dy +%= mouse.lLastY;
}

fn wndProc(h: w.HWND, msg: u32, wp: w.WPARAM, lp: w.LPARAM) callconv(.winapi) w.LRESULT {
    switch (msg) {
        w.WM_CLOSE => {
            push(api.EV_CLOSE, 0, 0, 0);
            return 0;
        },
        w.WM_SIZE => {
            const cw: u32 = loword(lp);
            const ch: u32 = hiword(lp);
            if (cw > 0 and ch > 0 and (cw != client_w or ch != client_h)) {
                client_w = cw;
                client_h = ch;
                push(api.EV_RESIZE, @intCast(cw), @intCast(ch), 0);
            }
            applyClip();
            return 0;
        },
        w.WM_EXITSIZEMOVE => {
            applyClip();
            return 0;
        },
        w.WM_SETFOCUS => {
            focused = true;
            push(api.EV_FOCUS, 1, 0, 0);
            applyClip();
            return 0;
        },
        w.WM_KILLFOCUS => {
            focused = false;
            push(api.EV_FOCUS, 0, 0, 0);
            applyClip();
            return 0;
        },
        w.WM_ERASEBKGND => return 1,
        w.WM_SETCURSOR => {
            if (loword(lp) == w.HTCLIENT) {
                if (cursor_mode == api.CURSOR_CAPTURED and focused) {
                    _ = w.SetCursor(null);
                } else {
                    _ = w.SetCursor(arrow);
                }
                return 1;
            }
        },
        w.WM_SYSCOMMAND => {
            if ((wp & 0xFFF0) == w.SC_KEYMENU) return 0;
        },
        w.WM_INPUT => {
            readRaw(lp);
        },
        w.WM_KEYDOWN, w.WM_SYSKEYDOWN => {
            const lpu: usize = @bitCast(lp);
            if (msg == w.WM_SYSKEYDOWN and wp == w.VK_F4) return w.DefWindowProcW(h, msg, wp, lp);
            const repeat: i32 = if ((lpu & (1 << 30)) != 0) 1 else 0;
            const scan: i32 = @intCast((lpu >> 16) & 0x1FF);
            push(api.EV_KEY_DOWN, @intCast(wp & 0xFF), repeat, scan);
            return 0;
        },
        w.WM_KEYUP, w.WM_SYSKEYUP => {
            const lpu: usize = @bitCast(lp);
            const scan: i32 = @intCast((lpu >> 16) & 0x1FF);
            push(api.EV_KEY_UP, @intCast(wp & 0xFF), 0, scan);
            return 0;
        },
        w.WM_CHAR => {
            const unit: u16 = @truncate(wp);
            if (unit >= 0xD800 and unit < 0xDC00) {
                high_surrogate = unit;
            } else if (unit >= 0xDC00 and unit < 0xE000) {
                if (high_surrogate != 0) {
                    const cp: u32 = 0x10000 + ((@as(u32, high_surrogate) - 0xD800) << 10) + (@as(u32, unit) - 0xDC00);
                    push(api.EV_CHAR, @intCast(cp), 0, 0);
                }
                high_surrogate = 0;
            } else {
                high_surrogate = 0;
                push(api.EV_CHAR, unit, 0, 0);
            }
            return 0;
        },
        w.WM_SYSCHAR => return 0,
        w.WM_MOUSEMOVE => {
            push(api.EV_CURSOR, sloword(lp), shiword(lp), 0);
            return 0;
        },
        w.WM_LBUTTONDOWN, w.WM_RBUTTONDOWN, w.WM_MBUTTONDOWN, w.WM_XBUTTONDOWN => {
            _ = w.SetCapture(h);
            push(api.EV_MOUSE_BUTTON, buttonOf(msg, wp), 1, 0);
            return if (msg == w.WM_XBUTTONDOWN) 1 else 0;
        },
        w.WM_LBUTTONUP, w.WM_RBUTTONUP, w.WM_MBUTTONUP, w.WM_XBUTTONUP => {
            _ = w.ReleaseCapture();
            push(api.EV_MOUSE_BUTTON, buttonOf(msg, wp), 0, 0);
            return if (msg == w.WM_XBUTTONUP) 1 else 0;
        },
        w.WM_MOUSEWHEEL => {
            const wpi: isize = @bitCast(wp);
            push(api.EV_WHEEL, shiword(wpi), 0, 0);
            return 0;
        },
        else => {},
    }
    return w.DefWindowProcW(h, msg, wp, lp);
}

fn buttonOf(msg: u32, wp: w.WPARAM) i32 {
    return switch (msg) {
        w.WM_LBUTTONDOWN, w.WM_LBUTTONUP => 0,
        w.WM_RBUTTONDOWN, w.WM_RBUTTONUP => 1,
        w.WM_MBUTTONDOWN, w.WM_MBUTTONUP => 2,
        else => if (((wp >> 16) & 0xFFFF) == 1) 3 else 4,
    };
}

pub fn init(desc: *const api.WindowDesc) i32 {
    if (hwnd_g != null) return api.OK;
    _ = w.SetProcessDpiAwarenessContext(-4);
    _ = w.timeBeginPeriod(1);
    _ = w.QueryPerformanceFrequency(&qpc_freq);
    if (qpc_freq <= 0) qpc_freq = 1;
    instance = w.GetModuleHandleW(null);
    arrow = w.LoadCursorW(null, w.IDC_ARROW);

    const wc: w.WNDCLASSEXW = .{
        .cbSize = @sizeOf(w.WNDCLASSEXW),
        .style = w.CS_OWNDC | w.CS_HREDRAW | w.CS_VREDRAW,
        .lpfnWndProc = wndProc,
        .cbClsExtra = 0,
        .cbWndExtra = 0,
        .hInstance = instance,
        .hIcon = null,
        .hCursor = null,
        .hbrBackground = null,
        .lpszMenuName = null,
        .lpszClassName = class_name,
        .hIconSm = null,
    };
    if (w.RegisterClassExW(&wc) == 0) return api.ERR_FAILED;

    var title: [256:0]u16 = @splat(0);
    const tl: u32 = @min(desc.title_len, 255);
    var i: u32 = 0;
    while (i < tl) : (i += 1) title[i] = desc.title[i];

    const width: i32 = @intCast(@max(@min(desc.width, 16384), 320));
    const height: i32 = @intCast(@max(@min(desc.height, 16384), 240));
    var r: w.RECT = .{ .left = 0, .top = 0, .right = width, .bottom = height };
    _ = w.AdjustWindowRectEx(&r, w.WS_OVERLAPPEDWINDOW, 0, w.WS_EX_APPWINDOW);

    const created = w.CreateWindowExW(w.WS_EX_APPWINDOW, class_name, &title, w.WS_OVERLAPPEDWINDOW, w.CW_USEDEFAULT, w.CW_USEDEFAULT, r.right - r.left, r.bottom - r.top, null, null, instance, null) orelse {
        _ = w.UnregisterClassW(class_name, instance);
        return api.ERR_FAILED;
    };
    hwnd_g = created;

    const dev = [_]w.RAWINPUTDEVICE{.{ .usUsagePage = 0x01, .usUsage = 0x02, .dwFlags = 0, .hwndTarget = created }};
    _ = w.RegisterRawInputDevices(&dev, 1, @sizeOf(w.RAWINPUTDEVICE));

    if (desc.mode == api.WINDOW_BORDERLESS) setMode(api.WINDOW_BORDERLESS);
    _ = w.ShowWindow(created, w.SW_SHOW);
    var cr: w.RECT = undefined;
    if (w.GetClientRect(created, &cr) != 0) {
        client_w = @intCast(@max(cr.right - cr.left, 1));
        client_h = @intCast(@max(cr.bottom - cr.top, 1));
    }
    return api.OK;
}

pub fn shutdown() void {
    _ = w.ClipCursor(null);
    if (hwnd_g) |h| _ = w.DestroyWindow(h);
    hwnd_g = null;
    _ = w.UnregisterClassW(class_name, instance);
    _ = w.timeEndPeriod(1);
}

pub fn poll(out: [*]api.Event, cap: u32) u32 {
    var msg: w.MSG = undefined;
    while (w.PeekMessageW(&msg, null, 0, 0, w.PM_REMOVE) != 0) {
        _ = w.TranslateMessage(&msg);
        _ = w.DispatchMessageW(&msg);
    }
    if (raw_dx != 0 or raw_dy != 0) {
        if (focused) push(api.EV_MOUSE_DELTA, raw_dx, raw_dy, 0);
        raw_dx = 0;
        raw_dy = 0;
    }
    var n: u32 = 0;
    while (n < cap and q_len > 0) : (n += 1) {
        out[n] = queue[q_head];
        q_head = (q_head + 1) % QUEUE_CAP;
        q_len -= 1;
    }
    return n;
}

pub fn size(out_w: *u32, out_h: *u32) void {
    out_w.* = client_w;
    out_h.* = client_h;
}

pub fn setCursorMode(mode: u32) void {
    cursor_mode = mode;
    if (mode == api.CURSOR_CAPTURED and focused) {
        _ = w.SetCursor(null);
    } else {
        _ = w.SetCursor(arrow);
    }
    applyClip();
}

pub fn setMode(mode: u32) void {
    const h = hwnd_g orelse return;
    if (mode == window_mode) return;
    if (mode == api.WINDOW_BORDERLESS) {
        var cur: w.RECT = undefined;
        if (w.GetClientRect(h, &cur) != 0) {
            var tl: w.POINT = .{ .x = 0, .y = 0 };
            _ = w.ClientToScreen(h, &tl);
            windowed_rect = .{ .left = tl.x, .top = tl.y, .right = tl.x + cur.right, .bottom = tl.y + cur.bottom };
        }
        const mon = w.MonitorFromWindow(h, w.MONITOR_DEFAULTTONEAREST) orelse return;
        var info: w.MONITORINFO = undefined;
        info.cbSize = @sizeOf(w.MONITORINFO);
        if (w.GetMonitorInfoW(mon, &info) == 0) return;
        _ = w.SetWindowLongPtrW(h, w.GWL_STYLE, @intCast(w.WS_POPUP | w.WS_VISIBLE));
        const m = info.rcMonitor;
        _ = w.SetWindowPos(h, null, m.left, m.top, m.right - m.left, m.bottom - m.top, w.SWP_FRAMECHANGED | w.SWP_NOZORDER | w.SWP_NOOWNERZORDER);
    } else {
        _ = w.SetWindowLongPtrW(h, w.GWL_STYLE, @intCast(w.WS_OVERLAPPEDWINDOW | w.WS_VISIBLE));
        var r = windowed_rect;
        if (r.right - r.left < 320) r = .{ .left = 100, .top = 100, .right = 1380, .bottom = 820 };
        _ = w.AdjustWindowRectEx(&r, w.WS_OVERLAPPEDWINDOW, 0, w.WS_EX_APPWINDOW);
        _ = w.SetWindowPos(h, null, r.left, r.top, r.right - r.left, r.bottom - r.top, w.SWP_FRAMECHANGED | w.SWP_NOZORDER | w.SWP_NOOWNERZORDER);
    }
    window_mode = mode;
    applyClip();
}

pub fn timeNs() u64 {
    var c: i64 = 0;
    _ = w.QueryPerformanceCounter(&c);
    const cu: u128 = @intCast(@max(c, 0));
    const fu: u128 = @intCast(qpc_freq);
    return @truncate(cu * 1_000_000_000 / fu);
}

pub fn errorBox(text: [*]const u16, len: u32) void {
    var buf: [1024:0]u16 = @splat(0);
    const n: u32 = @min(len, 1023);
    var i: u32 = 0;
    while (i < n) : (i += 1) buf[i] = text[i];
    _ = w.MessageBoxW(hwnd_g, &buf, class_name, w.MB_OK | w.MB_ICONERROR);
}
