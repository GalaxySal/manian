const w = @import("../win.zig");

pub fn open(path: [*:0]const u8) u64 {
    var buf: [1024]u16 = undefined;
    const wide = w.utf8ToWide(path[0..w.cstrLen(path)], &buf) orelse return 0;
    const m = w.LoadLibraryW(wide.ptr) orelse return 0;
    return @intFromPtr(m);
}
pub fn symbol(handle: u64, name: [*:0]const u8) ?*const anyopaque {
    if (handle == 0) return null;
    const m: w.HMODULE = @ptrFromInt(handle);
    const p = w.GetProcAddress(m, name) orelse return null;
    return @ptrCast(p);
}
pub fn close(handle: u64) void {
    if (handle == 0) return;
    const m: w.HMODULE = @ptrFromInt(handle);
    _ = w.FreeLibrary(m);
}
