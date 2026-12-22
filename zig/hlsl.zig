const w = @import("win.zig");
const Compile = *const fn ([*]const u8, usize, w.Ptr, w.Ptr, w.Ptr, [*:0]const u8, [*:0]const u8, u32, u32, *w.Ptr, *w.Ptr) callconv(.winapi) i32;
var cached: ?Compile = null;

/// Finds the compiler; called once before any thread uses it.
pub fn load() void {
    if (cached == null) cached = w.symbol(Compile, "d3dcompiler_47.dll", "D3DCompile");
}
/// Writes the bytecode to `out` and returns its size, or minus the size of the error text written there.
pub fn compile(src: [*]const u8, len: u32, profile: [*:0]const u8, out: []u8) i32 {
    const f = cached orelse return 0;
    var code: w.Ptr = null;
    var errors: w.Ptr = null;
    const good = f(src, len, null, null, null, "main", profile, 1 << 15, 0, &code, &errors) >= 0;
    defer w.release(code);
    defer w.release(errors);
    const blob = if (good) code else errors;
    const from = data(blob) orelse return 0;
    const n = @min(size(blob), out.len);
    @memcpy(out[0..n], @as([*]const u8, @ptrCast(from))[0..n]);
    const signed: i32 = @intCast(n);
    return if (good) signed else -signed;
}
fn data(blob: w.Ptr) w.Ptr {
    const b = blob orelse return null;
    return w.method(*const fn (w.Obj) callconv(.winapi) w.Ptr, b, 3)(b);
}
fn size(blob: w.Ptr) usize {
    const b = blob orelse return 0;
    return w.method(*const fn (w.Obj) callconv(.winapi) usize, b, 4)(b);
}
