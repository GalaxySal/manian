const w = @import("../win.zig");

pub const HANDLE = w.HANDLE;
pub const HRESULT = w.HRESULT;
pub const BOOL = w.BOOL;
pub const GUID = w.GUID;

pub const THREAD_START = *const fn (?*anyopaque) callconv(.winapi) u32;

pub const WAIT_OBJECT_0: u32 = 0;
pub const WAIT_TIMEOUT: u32 = 0x102;
pub const WAIT_FAILED: u32 = 0xFFFF_FFFF;
pub const INFINITE: u32 = 0xFFFF_FFFF;
pub const THREAD_PRIORITY_TIME_CRITICAL: i32 = 15;
pub const CSTR_EQUAL: i32 = 2;

pub extern "kernel32" fn CreateThread(attrs: ?*anyopaque, stack: usize, start: THREAD_START, param: ?*anyopaque, flags: u32, id: ?*u32) callconv(.winapi) ?HANDLE;
pub extern "kernel32" fn GetCurrentThread() callconv(.winapi) HANDLE;
pub extern "kernel32" fn SetThreadPriority(thread: HANDLE, priority: i32) callconv(.winapi) BOOL;
pub extern "kernel32" fn CreateEventW(attrs: ?*anyopaque, manual_reset: BOOL, initial: BOOL, name: ?[*:0]const u16) callconv(.winapi) ?HANDLE;
pub extern "kernel32" fn SetEvent(event: HANDLE) callconv(.winapi) BOOL;
pub extern "kernel32" fn WaitForSingleObject(handle: HANDLE, ms: u32) callconv(.winapi) u32;
pub extern "kernel32" fn WaitForMultipleObjects(count: u32, handles: [*]const HANDLE, wait_all: BOOL, ms: u32) callconv(.winapi) u32;
pub extern "kernel32" fn CloseHandle(handle: HANDLE) callconv(.winapi) BOOL;
pub extern "kernel32" fn GetTickCount64() callconv(.winapi) u64;
pub extern "kernel32" fn CompareStringOrdinal(a: [*]const u16, a_len: i32, b: [*]const u16, b_len: i32, ignore_case: BOOL) callconv(.winapi) i32;

pub const COINIT_MULTITHREADED: u32 = 0x0;
pub const CLSCTX_ALL: u32 = 0x17;

pub extern "ole32" fn CoInitializeEx(reserved: ?*anyopaque, flags: u32) callconv(.winapi) HRESULT;
pub extern "ole32" fn CoUninitialize() callconv(.winapi) void;
pub extern "ole32" fn CoCreateInstance(clsid: *const GUID, outer: ?*anyopaque, ctx: u32, iid: *const GUID, out: *?*anyopaque) callconv(.winapi) HRESULT;

pub fn closeHandle(h: *?HANDLE) void {
    if (h.*) |v| _ = CloseHandle(v);
    h.* = null;
}

pub fn loadProc(comptime F: type, module: w.HMODULE, name: [*:0]const u8) ?F {
    const p = w.GetProcAddress(module, name) orelse return null;
    return @ptrCast(p);
}
