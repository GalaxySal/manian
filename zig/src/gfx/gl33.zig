const api = @import("../api.zig");
const win32 = @import("../win32.zig");
const backend = @import("backend.zig");

pub fn init(hwnd: win32.HWND, desc: *const api.GfxDesc) ?backend.Backend {
    _ = hwnd;
    _ = desc;
    backend.setError("backend not built yet");
    return null;
}
