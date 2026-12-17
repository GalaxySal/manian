const api = @import("../api.zig");
const w = @import("../win.zig");

const State = struct {
    hwnd: ?w.HWND = null,
    inst: ?w.HINSTANCE = null,
    quit: bool = false,
    focused: bool = true,
    resized: bool = false,
    width: u32 = 0,
    height: u32 = 0,
    fullscreen: bool = false,
    windowed_rect: w.RECT = .{ .left = 0, .top = 0, .right = 0, .bottom = 0 },
    mouse_captured: bool = false,
    cursor_hidden: bool = false,
    keys_down: [256]u8 = @splat(0),
    keys_pressed: [256]u8 = @splat(0),
    mouse_dx: f32 = 0,
    mouse_dy: f32 = 0,
    wheel: f32 = 0,
    mouse_x: f32 = 0,
    mouse_y: f32 = 0,
    mouse_buttons: u32 = 0,
    mouse_pressed: u32 = 0,
    mouse_released: u32 = 0,
    text: [32]u32 = @splat(0),
    text_len: u32 = 0,
    high_surrogate: u16 = 0,
    qpc_freq: i64 = 1,
    qpc_start: i64 = 0,
};

var s: State = .{};

const class_name = [_:0]u16{ 'M', 'a', 'n', 'i', 'a', 'n', 'W', 'n', 'd' };

pub fn hwnd() ?w.HWND {
    return s.hwnd;
}

pub fn init(cfg: *const api.WindowConfig) u32 {
    if (s.hwnd != null) return api.OK;
    _ = w.SetProcessDpiAwarenessContext(-4);
    _ = w.timeBeginPeriod(1);
    _ = w.QueryPerformanceFrequency(&s.qpc_freq);
    if (s.qpc_freq <= 0) s.qpc_freq = 1;
    _ = w.QueryPerformanceCounter(&s.qpc_start);

    const inst: ?w.HINSTANCE = @ptrCast(w.GetModuleHandleW(null));
    s.inst = inst;
    const wc = w.WNDCLASSEXW{
        .cbSize = @sizeOf(w.WNDCLASSEXW),
        .style = w.CS_OWNDC | w.CS_HREDRAW | w.CS_VREDRAW,
        .lpfnWndProc = wndProc,
        .cbClsExtra = 0,
        .cbWndExtra = 0,
        .hInstance = inst,
        .hIcon = null,
        .hCursor = w.LoadCursorW(null, w.IDC_ARROW),
        .hbrBackground = null,
        .lpszMenuName = null,
        .lpszClassName = &class_name,
        .hIconSm = null,
    };
    if (w.RegisterClassExW(&wc) == 0) return api.ERR_FAIL;

    var title_buf: [256]u16 = undefined;
    const fallback = [_:0]u16{ 'M', 'a', 'n', 'i', 'a', 'n' };
    var title: [*:0]const u16 = &fallback;
    if (cfg.title) |t| {
        if (w.utf8ToWide(t[0..w.cstrLen(t)], &title_buf)) |wide| title = wide.ptr;
    }

    const cw: i32 = @intCast(@min(@max(cfg.width, 320), 16384));
    const ch: i32 = @intCast(@min(@max(cfg.height, 240), 16384));
    var rect = w.RECT{ .left = 0, .top = 0, .right = cw, .bottom = ch };
    _ = w.AdjustWindowRect(&rect, w.WS_OVERLAPPEDWINDOW, 0);
    const handle = w.CreateWindowExW(0, &class_name, title, w.WS_OVERLAPPEDWINDOW, w.CW_USEDEFAULT, w.CW_USEDEFAULT, rect.right - rect.left, rect.bottom - rect.top, null, null, inst, null) orelse return api.ERR_FAIL;
    s.hwnd = handle;

    const rid = [_]w.RAWINPUTDEVICE{.{ .usUsagePage = 0x01, .usUsage = 0x02, .dwFlags = 0, .hwndTarget = handle }};
    _ = w.RegisterRawInputDevices(&rid, 1, @sizeOf(w.RAWINPUTDEVICE));

    _ = w.ShowWindow(handle, w.SW_SHOW);
    updateClientSize();
    if (cfg.fullscreen != 0) _ = setFullscreen(true);
    return api.OK;
}

pub fn shutdown() void {
    setMouseCapture(false);
    if (s.hwnd) |h| _ = w.DestroyWindow(h);
    s.hwnd = null;
    _ = w.UnregisterClassW(&class_name, s.inst);
    _ = w.timeEndPeriod(1);
}

fn updateClientSize() void {
    const h = s.hwnd orelse return;
    var r: w.RECT = undefined;
    if (w.GetClientRect(h, &r) == 0) return;
    const nw: u32 = @intCast(@max(r.right - r.left, 0));
    const nh: u32 = @intCast(@max(r.bottom - r.top, 0));
    if (nw != s.width or nh != s.height) {
        s.width = nw;
        s.height = nh;
        s.resized = true;
    }
}

fn clipToClient() void {
    const h = s.hwnd orelse return;
    var r: w.RECT = undefined;
    if (w.GetClientRect(h, &r) == 0) return;
    var tl = w.POINT{ .x = r.left, .y = r.top };
    var br = w.POINT{ .x = r.right, .y = r.bottom };
    _ = w.ClientToScreen(h, &tl);
    _ = w.ClientToScreen(h, &br);
    const clip = w.RECT{ .left = tl.x, .top = tl.y, .right = br.x, .bottom = br.y };
    _ = w.ClipCursor(&clip);
    _ = w.SetCursorPos(@divTrunc(tl.x + br.x, 2), @divTrunc(tl.y + br.y, 2));
}

fn applyCursorState() void {
    const want_hidden = s.mouse_captured and s.focused;
    if (want_hidden != s.cursor_hidden) {
        _ = w.ShowCursor(if (want_hidden) 0 else 1);
        s.cursor_hidden = want_hidden;
    }
    if (want_hidden) clipToClient() else _ = w.ClipCursor(null);
}

pub fn setMouseCapture(on: bool) void {
    s.mouse_captured = on;
    applyCursorState();
}

pub fn setFullscreen(on: bool) u32 {
    const h = s.hwnd orelse return api.ERR_FAIL;
    if (on == s.fullscreen) return api.OK;
    if (on) {
        _ = w.GetWindowRect(h, &s.windowed_rect);
        const mon = w.MonitorFromWindow(h, w.MONITOR_DEFAULTTONEAREST) orelse return api.ERR_FAIL;
        var mi = w.MONITORINFO{ .cbSize = @sizeOf(w.MONITORINFO), .rcMonitor = undefined, .rcWork = undefined, .dwFlags = 0 };
        if (w.GetMonitorInfoW(mon, &mi) == 0) return api.ERR_FAIL;
        _ = w.SetWindowLongPtrW(h, w.GWL_STYLE, @intCast(w.WS_POPUP | w.WS_VISIBLE));
        const r = mi.rcMonitor;
        _ = w.SetWindowPos(h, null, r.left, r.top, r.right - r.left, r.bottom - r.top, w.SWP_NOZORDER | w.SWP_NOOWNERZORDER | w.SWP_FRAMECHANGED);
    } else {
        _ = w.SetWindowLongPtrW(h, w.GWL_STYLE, @intCast(w.WS_OVERLAPPEDWINDOW | w.WS_VISIBLE));
        const r = s.windowed_rect;
        _ = w.SetWindowPos(h, null, r.left, r.top, r.right - r.left, r.bottom - r.top, w.SWP_NOZORDER | w.SWP_NOOWNERZORDER | w.SWP_FRAMECHANGED);
    }
    s.fullscreen = on;
    updateClientSize();
    applyCursorState();
    return api.OK;
}

pub fn setTitle(title: [*:0]const u8) void {
    const h = s.hwnd orelse return;
    var buf: [256]u16 = undefined;
    if (w.utf8ToWide(title[0..w.cstrLen(title)], &buf)) |wide| _ = w.SetWindowTextW(h, wide.ptr);
}

pub fn time() f64 {
    var now: i64 = 0;
    _ = w.QueryPerformanceCounter(&now);
    const dt: f64 = @floatFromInt(now - s.qpc_start);
    const f: f64 = @floatFromInt(s.qpc_freq);
    return dt / f;
}

pub fn messageBox(text: [*:0]const u8) void {
    var buf: [2048]u16 = undefined;
    const cap = [_:0]u16{ 'M', 'a', 'n', 'i', 'a', 'n' };
    if (w.utf8ToWide(text[0..w.cstrLen(text)], &buf)) |wide| _ = w.MessageBoxW(s.hwnd, wide.ptr, &cap, w.MB_ICONERROR);
}

pub fn poll(out: *api.Input) bool {
    var msg: w.MSG = undefined;
    while (w.PeekMessageW(&msg, null, 0, 0, w.PM_REMOVE) != 0) {
        if (msg.message == w.WM_QUIT) s.quit = true;
        _ = w.TranslateMessage(&msg);
        _ = w.DispatchMessageW(&msg);
    }
    out.keys_down = s.keys_down;
    out.keys_pressed = s.keys_pressed;
    out.mouse_dx = s.mouse_dx;
    out.mouse_dy = s.mouse_dy;
    out.wheel = s.wheel;
    out.mouse_x = s.mouse_x;
    out.mouse_y = s.mouse_y;
    out.mouse_buttons = s.mouse_buttons;
    out.mouse_pressed = s.mouse_pressed;
    out.mouse_released = s.mouse_released;
    out.text = s.text;
    out.text_len = s.text_len;
    out.width = s.width;
    out.height = s.height;
    out.focused = @intFromBool(s.focused);
    out.resized = @intFromBool(s.resized);

    s.keys_pressed = @splat(0);
    s.mouse_dx = 0;
    s.mouse_dy = 0;
    s.wheel = 0;
    s.mouse_pressed = 0;
    s.mouse_released = 0;
    s.text_len = 0;
    s.resized = false;
    return !s.quit;
}

fn pushChar(cp: u32) void {
    if (s.text_len < s.text.len) {
        s.text[s.text_len] = cp;
        s.text_len += 1;
    }
}

fn mouseButton(bit: u32, down: bool) void {
    if (down) {
        s.mouse_buttons |= bit;
        s.mouse_pressed |= bit;
    } else {
        s.mouse_buttons &= ~bit;
        s.mouse_released |= bit;
    }
}

fn releaseAll() void {
    s.keys_down = @splat(0);
    s.mouse_buttons = 0;
}

fn wndProc(h: w.HWND, msg: u32, wp: w.WPARAM, lp: w.LPARAM) callconv(.winapi) w.LRESULT {
    switch (msg) {
        w.WM_CLOSE => {
            s.quit = true;
            return 0;
        },
        w.WM_DESTROY => return 0,
        w.WM_ERASEBKGND => return 1,
        w.WM_SIZE => {
            updateClientSize();
            if (s.mouse_captured and s.focused) clipToClient();
            return 0;
        },
        w.WM_SETFOCUS => {
            s.focused = true;
            applyCursorState();
            return 0;
        },
        w.WM_KILLFOCUS => {
            s.focused = false;
            releaseAll();
            applyCursorState();
            return 0;
        },
        w.WM_SYSCOMMAND => {
            if ((wp & 0xFFF0) == w.SC_KEYMENU) return 0;
        },
        w.WM_KEYDOWN, w.WM_SYSKEYDOWN => {
            const vk = wp & 0xFF;
            const repeat = (lp & (1 << 30)) != 0;
            s.keys_down[vk] = 1;
            if (!repeat and s.keys_pressed[vk] < 255) s.keys_pressed[vk] += 1;
            if (msg == w.WM_SYSKEYDOWN and vk != 0x73) return 0;
        },
        w.WM_KEYUP, w.WM_SYSKEYUP => {
            s.keys_down[wp & 0xFF] = 0;
            if (msg == w.WM_SYSKEYUP) return 0;
        },
        w.WM_CHAR => {
            const u: u16 = @truncate(wp);
            if (u >= 0xD800 and u < 0xDC00) {
                s.high_surrogate = u;
            } else if (u >= 0xDC00 and u < 0xE000) {
                if (s.high_surrogate != 0) {
                    const hi: u32 = s.high_surrogate - 0xD800;
                    const lo: u32 = u - 0xDC00;
                    pushChar(0x10000 + (hi << 10) + lo);
                }
                s.high_surrogate = 0;
            } else {
                s.high_surrogate = 0;
                pushChar(u);
            }
            return 0;
        },
        w.WM_INPUT => {
            var raw: w.RAWINPUT_MOUSE = undefined;
            var size: u32 = @sizeOf(w.RAWINPUT_MOUSE);
            const got = w.GetRawInputData(lp, w.RID_INPUT, &raw, &size, @sizeOf(w.RAWINPUTHEADER));
            if (got != 0xFFFF_FFFF and got >= @sizeOf(w.RAWINPUTHEADER) and raw.header.dwType == w.RIM_TYPEMOUSE) {
                if ((raw.mouse.usFlags & w.MOUSE_MOVE_ABSOLUTE) == 0 and s.focused) {
                    s.mouse_dx += @floatFromInt(raw.mouse.lLastX);
                    s.mouse_dy += @floatFromInt(raw.mouse.lLastY);
                }
            }
        },
        w.WM_MOUSEMOVE => {
            const xu: u16 = @truncate(@as(usize, @bitCast(lp)) & 0xFFFF);
            const yu: u16 = @truncate((@as(usize, @bitCast(lp)) >> 16) & 0xFFFF);
            const x: i16 = @bitCast(xu);
            const y: i16 = @bitCast(yu);
            s.mouse_x = @floatFromInt(x);
            s.mouse_y = @floatFromInt(y);
            return 0;
        },
        w.WM_LBUTTONDOWN => mouseButton(api.MOUSE_LEFT, true),
        w.WM_LBUTTONUP => mouseButton(api.MOUSE_LEFT, false),
        w.WM_RBUTTONDOWN => mouseButton(api.MOUSE_RIGHT, true),
        w.WM_RBUTTONUP => mouseButton(api.MOUSE_RIGHT, false),
        w.WM_MBUTTONDOWN => mouseButton(api.MOUSE_MIDDLE, true),
        w.WM_MBUTTONUP => mouseButton(api.MOUSE_MIDDLE, false),
        w.WM_XBUTTONDOWN, w.WM_XBUTTONUP => {
            const which: u16 = @truncate((wp >> 16) & 0xFFFF);
            mouseButton(if (which == 1) api.MOUSE_X1 else api.MOUSE_X2, msg == w.WM_XBUTTONDOWN);
            return 1;
        },
        w.WM_MOUSEWHEEL => {
            const du: u16 = @truncate((wp >> 16) & 0xFFFF);
            const d: i16 = @bitCast(du);
            const df: f32 = @floatFromInt(d);
            s.wheel += df / 120.0;
            return 0;
        },
        else => {},
    }
    return w.DefWindowProcW(h, msg, wp, lp);
}
