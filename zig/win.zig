pub const Ptr = ?*anyopaque;
pub const Obj = *anyopaque;
pub const HRESULT = i32;
pub const Rect = extern struct { left: i32 = 0, top: i32 = 0, right: i32 = 0, bottom: i32 = 0 };
pub const Point = extern struct { x: i32 = 0, y: i32 = 0 };
pub const Guid = extern struct { a: u32, b: u16, c: u16, d: [8]u8 };
pub const Msg = extern struct { hwnd: Ptr = null, message: u32 = 0, wparam: usize = 0, lparam: isize = 0, time: u32 = 0, pt: Point = .{}, private: u32 = 0 };
pub const WndProc = *const fn (Ptr, u32, usize, isize) callconv(.winapi) isize;
pub const WndClass = extern struct {
    size: u32 = @sizeOf(WndClass),
    style: u32 = 0,
    proc: WndProc,
    cls_extra: i32 = 0,
    wnd_extra: i32 = 0,
    instance: Ptr = null,
    icon: Ptr = null,
    cursor: Ptr = null,
    background: Ptr = null,
    menu: ?[*:0]const u16 = null,
    name: [*:0]const u16,
    small_icon: Ptr = null,
};
pub const RawDevice = extern struct { page: u16, usage: u16, flags: u32, target: Ptr };
pub const RawMouse = extern struct {
    kind: u32 = 0,
    size: u32 = 0,
    device: Ptr = null,
    wparam: usize = 0,
    flags: u16 = 0,
    pad: u16 = 0,
    buttons: u32 = 0,
    raw_buttons: u32 = 0,
    dx: i32 = 0,
    dy: i32 = 0,
    extra: u32 = 0,
};
pub const PixelFormat = extern struct {
    size: u16 = 40,
    version: u16 = 1,
    flags: u32 = 0x25,
    pixel_type: u8 = 0,
    color_bits: u8 = 32,
    skip_a: [6]u8 = @splat(0),
    alpha_bits: u8 = 8,
    skip_b: [6]u8 = @splat(0),
    depth_bits: u8 = 24,
    stencil_bits: u8 = 8,
    skip_c: [3]u8 = @splat(0),
    masks: [3]u32 = @splat(0),
};
pub const GlyphMetrics = extern struct { w: u32 = 0, h: u32 = 0, x: i32 = 0, y: i32 = 0, inc_x: i16 = 0, inc_y: i16 = 0 };
pub const Mat2 = extern struct { a: u32 = 0x10000, b: u32 = 0, c: u32 = 0, d: u32 = 0x10000 };
pub const TextMetric = extern struct { height: i32 = 0, ascent: i32 = 0, descent: i32 = 0, rest: [48]u8 = @splat(0) };

pub extern "user32" fn RegisterClassExW(*const WndClass) callconv(.winapi) u16;
pub extern "user32" fn CreateWindowExW(u32, [*:0]const u16, [*:0]const u16, u32, i32, i32, i32, i32, Ptr, Ptr, Ptr, Ptr) callconv(.winapi) Ptr;
pub extern "user32" fn DestroyWindow(Ptr) callconv(.winapi) i32;
pub extern "user32" fn DefWindowProcW(Ptr, u32, usize, isize) callconv(.winapi) isize;
pub extern "user32" fn PeekMessageW(*Msg, Ptr, u32, u32, u32) callconv(.winapi) i32;
pub extern "user32" fn TranslateMessage(*const Msg) callconv(.winapi) i32;
pub extern "user32" fn DispatchMessageW(*const Msg) callconv(.winapi) isize;
pub extern "user32" fn GetClientRect(Ptr, *Rect) callconv(.winapi) i32;
pub extern "user32" fn AdjustWindowRect(*Rect, u32, i32) callconv(.winapi) i32;
pub extern "user32" fn GetSystemMetrics(i32) callconv(.winapi) i32;
pub extern "user32" fn SetProcessDpiAwarenessContext(isize) callconv(.winapi) i32;
pub extern "user32" fn RegisterRawInputDevices([*]const RawDevice, u32, u32) callconv(.winapi) i32;
pub extern "user32" fn GetRawInputData(isize, u32, *RawMouse, *u32, u32) callconv(.winapi) u32;
pub extern "user32" fn ShowCursor(i32) callconv(.winapi) i32;
pub extern "user32" fn ClipCursor(?*const Rect) callconv(.winapi) i32;
pub extern "user32" fn ClientToScreen(Ptr, *Point) callconv(.winapi) i32;
pub extern "user32" fn LoadCursorW(Ptr, usize) callconv(.winapi) Ptr;
pub extern "user32" fn LoadIconW(Ptr, usize) callconv(.winapi) Ptr;
pub extern "user32" fn GetDC(Ptr) callconv(.winapi) Ptr;
pub extern "user32" fn SetWindowLongPtrW(Ptr, i32, isize) callconv(.winapi) isize;
pub extern "user32" fn SetWindowPos(Ptr, Ptr, i32, i32, i32, i32, u32) callconv(.winapi) i32;
pub extern "kernel32" fn GetModuleHandleW(?[*:0]const u16) callconv(.winapi) Ptr;
pub extern "kernel32" fn LoadLibraryA([*:0]const u8) callconv(.winapi) Ptr;
pub extern "kernel32" fn GetProcAddress(Ptr, [*:0]const u8) callconv(.winapi) Ptr;
pub extern "kernel32" fn CreateThread(Ptr, usize, *const fn (Ptr) callconv(.winapi) u32, Ptr, u32, ?*u32) callconv(.winapi) Ptr;
pub extern "kernel32" fn CreateEventW(Ptr, i32, i32, ?[*:0]const u16) callconv(.winapi) Ptr;
pub extern "kernel32" fn WaitForSingleObject(Ptr, u32) callconv(.winapi) u32;
pub extern "kernel32" fn SetThreadPriority(Ptr, i32) callconv(.winapi) i32;
pub extern "kernel32" fn GetCurrentThread() callconv(.winapi) Ptr;
pub extern "kernel32" fn Sleep(u32) callconv(.winapi) void;
pub extern "gdi32" fn ChoosePixelFormat(Ptr, *const PixelFormat) callconv(.winapi) i32;
pub extern "gdi32" fn SetPixelFormat(Ptr, i32, *const PixelFormat) callconv(.winapi) i32;
pub extern "gdi32" fn SwapBuffers(Ptr) callconv(.winapi) i32;
pub extern "gdi32" fn CreateCompatibleDC(Ptr) callconv(.winapi) Ptr;
pub extern "gdi32" fn AddFontMemResourceEx([*]const u8, u32, Ptr, *u32) callconv(.winapi) Ptr;
pub extern "gdi32" fn CreateFontW(i32, i32, i32, i32, i32, u32, u32, u32, u32, u32, u32, u32, u32, [*:0]const u16) callconv(.winapi) Ptr;
pub extern "gdi32" fn SelectObject(Ptr, Ptr) callconv(.winapi) Ptr;
pub extern "gdi32" fn DeleteObject(o: Ptr) callconv(.winapi) i32;
pub extern "gdi32" fn GetGlyphOutlineW(Ptr, u32, u32, *GlyphMetrics, u32, ?[*]u8, *const Mat2) callconv(.winapi) u32;
pub extern "gdi32" fn GetTextMetricsW(Ptr, *TextMetric) callconv(.winapi) i32;
pub extern "ole32" fn CoInitializeEx(Ptr, u32) callconv(.winapi) HRESULT;
pub extern "ole32" fn CoCreateInstance(*const Guid, Ptr, u32, *const Guid, *Ptr) callconv(.winapi) HRESULT;
pub extern "ole32" fn CoTaskMemFree(Ptr) callconv(.winapi) void;

pub fn method(comptime F: type, obj: Obj, index: usize) F {
    const table: *const [*]const *const anyopaque = @ptrCast(@alignCast(obj));
    return @ptrCast(@alignCast(table.*[index]));
}

pub fn release(obj: Ptr) void {
    if (obj) |o| _ = method(*const fn (Obj) callconv(.winapi) u32, o, 2)(o);
}

pub fn symbol(comptime F: type, dll: [*:0]const u8, name: [*:0]const u8) ?F {
    const lib = LoadLibraryA(dll) orelse return null;
    const p = GetProcAddress(lib, name) orelse return null;
    return @ptrCast(@alignCast(p));
}
