const w = @import("win.zig");
const api = @import("api.zig");
const std = @import("std");
const M = w.method;
const Hr = i32;

const Params = extern struct { width: u32, height: u32, format: u32 = 21, count: u32 = 1, ms: u32 = 0, msq: u32 = 0, effect: u32 = 1, window: w.Ptr, windowed: i32 = 1, auto_depth: i32 = 0, depth_format: u32 = 0, flags: u32 = 0, refresh: u32 = 0, interval: u32 };
const Element = extern struct { stream: u16, offset: u16, kind: u8, method: u8 = 0, usage: u8, index: u8 };
const Locked = extern struct { pitch: i32 = 0, bits: ?[*]u8 = null };
const View = extern struct { x: u32, y: u32, w: u32, h: u32, near: f32 = 0, far: f32 = 1 };
const Buffer = struct { obj: w.Ptr = null, kind: u32 = 0, dynamic: bool = false, size: u32 = 0 };
const Texture = struct { obj: w.Ptr = null, format: u32 = 0 };
const Target = struct { texture: u32 = 0, surface: w.Ptr = null, depth: w.Ptr = null, width: u32 = 0, height: u32 = 0 };
const Program = struct { vs: w.Ptr = null, ps: w.Ptr = null, decl: w.Ptr = null, stride: u32 = 0 };

var root: w.Ptr = null;
var dev: w.Ptr = null;
var window: w.Ptr = null;
var back: w.Ptr = null;
var back_depth: w.Ptr = null;
var back_w: u32 = 0;
var back_h: u32 = 0;
var vsync_on = false;
var in_scene = false;
var stride: u32 = 28;
var instanced = false;
var target_size: [2]i32 = .{ 1, 1 };
var buffers: api.Pool(Buffer, api.max_buffers) = .{};
var textures: api.Pool(Texture, api.max_textures) = .{};
var targets: api.Pool(Target, api.max_targets) = .{};
var programs: api.Pool(Program, api.max_programs) = .{};

const SetObj = *const fn (w.Obj, w.Ptr) callconv(.winapi) Hr;
const SetPair = *const fn (w.Obj, u32, u32) callconv(.winapi) Hr;
const SurfaceMake = *const fn (w.Obj, u32, u32, u32, u32, u32, i32, *w.Ptr, w.Ptr) callconv(.winapi) Hr;

/// What the device was last told, so that repeats cost nothing.
var known_rs: [256]?u32 = @splat(null);
var known_tex: [8]?w.Ptr = @splat(null);
var known_sampler: [8]?u32 = @splat(null);
var known_vb: w.Ptr = null;
var known_ib: w.Ptr = null;
var known_stride: u32 = 0;
var known_vc: [256 * 4]f32 = @splat(0);
var known_pc: [64 * 4]f32 = @splat(0);
fn forget() void {
    known_rs = @splat(null);
    known_tex = @splat(null);
    known_sampler = @splat(null);
    known_vb = null;
    known_ib = null;
    // A pattern no caller sends, so the first upload always goes through.
    known_vc = @splat(std.math.floatMax(f32));
    known_pc = @splat(std.math.floatMax(f32));
}

fn params() Params {
    return .{ .width = back_w, .height = back_h, .window = window, .interval = if (vsync_on) 1 else 0x80000000 };
}
fn rs(d: w.Obj, key: u32, value: u32) void {
    if (known_rs[key]) |v| if (v == value) return;
    known_rs[key] = value;
    _ = M(SetPair, d, 57)(d, key, value);
}

fn init(hwnd: *anyopaque, width: u32, height: u32) bool {
    const Create = *const fn (u32, *w.Ptr) callconv(.winapi) Hr;
    const create = w.symbol(Create, "d3d9.dll", "Direct3DCreate9Ex") orelse {
        api.fail("d3d9.dll missing");
        return false;
    };
    if (create(32, &root) < 0) return false;
    const r = root orelse return false;
    window = hwnd;
    back_w = width;
    back_h = height;
    var pp = params();
    const Make = *const fn (w.Obj, u32, u32, w.Ptr, u32, *Params, w.Ptr, *w.Ptr) callconv(.winapi) Hr;
    if (M(Make, r, 20)(r, 0, 1, hwnd, 0x42, &pp, null, &dev) < 0) {
        api.fail("D3D9Ex device creation failed");
        return false;
    }
    return attach();
}
fn attach() bool {
    const d = dev orelse return false;
    forget();
    _ = M(*const fn (w.Obj, u32, u32, u32, *w.Ptr) callconv(.winapi) Hr, d, 18)(d, 0, 0, 0, &back);
    _ = M(SurfaceMake, d, 29)(d, back_w, back_h, 77, 0, 0, 1, &back_depth, null);
    rs(d, 137, 0);
    rs(d, 206, 1);
    rs(d, 207, 1);
    rs(d, 208, 2);
    _ = M(*const fn (w.Obj, u32) callconv(.winapi) Hr, d, 126)(d, 2);
    return back != null and back_depth != null;
}
fn resize(width: u32, height: u32) bool {
    const d = dev orelse return false;
    endScene(d);
    w.release(back);
    w.release(back_depth);
    back = null;
    back_depth = null;
    back_w = width;
    back_h = height;
    var pp = params();
    if (M(*const fn (w.Obj, *Params, w.Ptr) callconv(.winapi) Hr, d, 132)(d, &pp, null) < 0) return false;
    return attach();
}
fn shutdown() void {
    if (dev) |d| endScene(d);
    for (1..api.max_targets + 1) |h| targetDestroy(@truncate(h));
    for (1..api.max_textures + 1) |h| textureDestroy(@truncate(h));
    for (1..api.max_buffers + 1) |h| bufferDestroy(@truncate(h));
    for (1..api.max_programs + 1) |h| if (programs.get(@truncate(h))) |p| {
        w.release(p.vs);
        w.release(p.ps);
        w.release(p.decl);
        programs.drop(@truncate(h));
    };
    w.release(back);
    w.release(back_depth);
    w.release(dev);
    w.release(root);
    back = null;
    back_depth = null;
    dev = null;
    root = null;
}
fn endScene(d: w.Obj) void {
    if (in_scene) _ = M(*const fn (w.Obj) callconv(.winapi) Hr, d, 42)(d);
    in_scene = false;
}

fn bufferCreate(kind: u32, size: u32, data: ?[*]const u8, dynamic: bool) u32 {
    const d = dev orelse return 0;
    var obj: w.Ptr = null;
    const usage: u32 = if (dynamic) 0x208 else 8;
    const format: u32 = if (kind == 0) 0 else if (kind == 2) 102 else 101;
    const Make = *const fn (w.Obj, u32, u32, u32, u32, *w.Ptr, w.Ptr) callconv(.winapi) Hr;
    if (M(Make, d, if (kind == 0) 26 else 27)(d, size, usage, format, 0, &obj, null) < 0) {
        api.fail("D3D9 buffer allocation failed");
        return 0;
    }
    const h = buffers.add(.{ .obj = obj, .kind = kind, .dynamic = dynamic, .size = size });
    if (h == 0) w.release(obj) else if (data) |p| bufferUpdate(h, 0, p, size);
    return h;
}
fn bufferUpdate(h: u32, off: u32, data: [*]const u8, size: u32) void {
    const b = buffers.get(h) orelse return;
    const o = b.obj orelse return;
    if (off > b.size or size > b.size - off) return;
    const flags: u32 = if (!b.dynamic) 0 else if (off == 0) 0x2000 else 0x1000;
    var p: ?[*]u8 = null;
    if (M(*const fn (w.Obj, u32, u32, *?[*]u8, u32) callconv(.winapi) Hr, o, 11)(o, off, size, &p, flags) < 0) return;
    if (p) |q| @memcpy(q[0..size], data[0..size]);
    _ = M(*const fn (w.Obj) callconv(.winapi) Hr, o, 12)(o);
}
fn bufferDestroy(h: u32) void {
    const b = buffers.get(h) orelse return;
    w.release(b.obj);
    buffers.drop(h);
}

fn nativeFormat(format: u32) u32 {
    return switch (format) {
        1 => 50,
        2 => 114,
        3 => 113,
        4 => 0x35545844,
        else => 21,
    };
}
fn makeTexture(d: w.Obj, tw: u32, th: u32, mips: u32, usage: u32, format: u32, pool: u32) w.Ptr {
    var obj: w.Ptr = null;
    _ = M(*const fn (w.Obj, u32, u32, u32, u32, u32, u32, *w.Ptr, w.Ptr) callconv(.winapi) Hr, d, 23)(d, tw, th, mips, usage, nativeFormat(format), pool, &obj, null);
    return obj;
}
fn writeRect(obj: w.Obj, level: u32, rect: ?*const w.Rect, tw: u32, th: u32, format: u32, data: [*]const u8) void {
    var l: Locked = .{};
    if (M(*const fn (w.Obj, u32, *Locked, ?*const w.Rect, u32) callconv(.winapi) Hr, obj, 19)(obj, level, &l, rect, 0) < 0) return;
    if (l.bits) |bits| {
        const pitch: usize = @intCast(@max(l.pitch, 0));
        const row = api.rowBytes(format, tw);
        for (0..api.rows(format, th)) |y| {
            const dst = bits[y * pitch ..][0..row];
            @memcpy(dst, data[y * row ..][0..row]);
            if (format == 0) for (0..tw) |x| {
                const t = dst[x * 4];
                dst[x * 4] = dst[x * 4 + 2];
                dst[x * 4 + 2] = t;
            };
        }
    }
    _ = M(*const fn (w.Obj, u32) callconv(.winapi) Hr, obj, 20)(obj, level);
}
fn textureCreate(tw: u32, th: u32, format: u32, mips: u32, data: ?[*]const u8) u32 {
    const d = dev orelse return 0;
    const obj = makeTexture(d, tw, th, mips, if (data == null) 0x200 else 0, format, 0) orelse {
        api.fail("D3D9 texture allocation failed");
        return 0;
    };
    if (data) |base| {
        const staging = makeTexture(d, tw, th, mips, 0, format, 2);
        if (staging) |s| {
            var off: usize = 0;
            for (0..mips) |i| {
                const mw = @max(tw >> @truncate(i), 1);
                const mh = @max(th >> @truncate(i), 1);
                writeRect(s, @truncate(i), null, mw, mh, format, base + off);
                off += @as(usize, api.rowBytes(format, mw)) * api.rows(format, mh);
            }
            _ = M(*const fn (w.Obj, w.Ptr, w.Ptr) callconv(.winapi) Hr, d, 31)(d, s, obj);
        }
        w.release(staging);
    }
    return textures.add(.{ .obj = obj, .format = format });
}
fn textureUpdate(h: u32, x: u32, y: u32, tw: u32, th: u32, data: [*]const u8) void {
    const d = dev orelse return;
    const t = textures.get(h) orelse return;
    const o = t.obj orelse return;
    const s = makeTexture(d, tw, th, 1, 0, t.format, 2) orelse return;
    defer w.release(s);
    writeRect(s, 0, null, tw, th, t.format, data);
    const Level = *const fn (w.Obj, u32, *w.Ptr) callconv(.winapi) Hr;
    var from: w.Ptr = null;
    var to: w.Ptr = null;
    defer w.release(from);
    defer w.release(to);
    if (M(Level, s, 18)(s, 0, &from) < 0 or M(Level, o, 18)(o, 0, &to) < 0) return;
    const at = [2]i32{ @bitCast(x), @bitCast(y) };
    _ = M(*const fn (w.Obj, w.Ptr, ?*const w.Rect, w.Ptr, *const [2]i32) callconv(.winapi) Hr, d, 30)(d, from, null, to, &at);
}
fn textureDestroy(h: u32) void {
    const t = textures.get(h) orelse return;
    w.release(t.obj);
    textures.drop(h);
}
fn targetCreate(tw: u32, th: u32, format: u32) u32 {
    if (targets.full() or textures.full()) {
        api.fail("too many render targets");
        return 0;
    }
    const d = dev orelse return 0;
    const obj = makeTexture(d, tw, th, 1, 1, format, 0) orelse {
        api.fail("D3D9 target allocation failed");
        return 0;
    };
    var t: Target = .{ .width = tw, .height = th };
    _ = M(*const fn (w.Obj, u32, *w.Ptr) callconv(.winapi) Hr, obj, 18)(obj, 0, &t.surface);
    _ = M(SurfaceMake, d, 29)(d, tw, th, 77, 0, 0, 1, &t.depth, null);
    t.texture = textures.add(.{ .obj = obj, .format = format });
    return targets.add(t);
}
fn targetTexture(h: u32) u32 {
    return if (targets.get(h)) |t| t.texture else 0;
}
fn targetDestroy(h: u32) void {
    const t = targets.get(h) orelse return;
    w.release(t.surface);
    w.release(t.depth);
    textureDestroy(t.texture);
    targets.drop(h);
}

fn programCreate(layout: u32, vs: [*]const u8, vn: u32, ps: [*]const u8, pn: u32) u32 {
    const d = dev orelse return 0;
    if (vn < 8 or pn < 8) return 0;
    var p: Program = .{ .stride = api.strides[layout] };
    const Make = *const fn (w.Obj, [*]const u8, *w.Ptr) callconv(.winapi) Hr;
    if (M(Make, d, 91)(d, vs, &p.vs) < 0 or M(Make, d, 106)(d, ps, &p.ps) < 0) {
        api.fail("D3D9 shader rejected by driver");
        return 0;
    }
    var elements: [13]Element = undefined;
    const attrs = api.layouts[layout];
    for (attrs, 0..) |a, i| elements[i] = .{ .stream = a.slot, .offset = a.offset, .kind = switch (a.kind) {
        .f2 => 1,
        .f3 => 2,
        .f4 => 3,
        .u4 => 8,
    }, .usage = 5, .index = @truncate(i) };
    elements[attrs.len] = .{ .stream = 0xff, .offset = 0, .kind = 17, .usage = 0, .index = 0 };
    if (M(*const fn (w.Obj, [*]const Element, *w.Ptr) callconv(.winapi) Hr, d, 86)(d, &elements, &p.decl) < 0) return 0;
    return programs.add(p);
}

fn setTexture(d: w.Obj, slot: u32, obj: w.Ptr) void {
    if (known_tex[slot]) |t| if (t == obj) return;
    known_tex[slot] = obj;
    _ = M(*const fn (w.Obj, u32, w.Ptr) callconv(.winapi) Hr, d, 65)(d, slot, obj);
}
fn pass(target: u32, clear: u32, color: *const [4]f32) void {
    const d = dev orelse return;
    if (!in_scene) in_scene = M(*const fn (w.Obj) callconv(.winapi) Hr, d, 41)(d) >= 0;
    for (0..8) |i| setTexture(d, @truncate(i), null);
    var surface = back;
    var depth = back_depth;
    var tw = back_w;
    var th = back_h;
    if (targets.get(target)) |t| {
        surface = t.surface;
        depth = t.depth;
        tw = t.width;
        th = t.height;
    }
    _ = M(SetObj, d, 39)(d, null);
    _ = M(*const fn (w.Obj, u32, w.Ptr) callconv(.winapi) Hr, d, 37)(d, 0, surface);
    _ = M(SetObj, d, 39)(d, depth);
    target_size = .{ @bitCast(tw), @bitCast(th) };
    viewport(0, 0, target_size[0], target_size[1], .{ 0, 1 });
    scissor(0, 0, 0, 0);
    if (clear != 0) {
        var argb: u32 = 0;
        const order = [4]u5{ 16, 8, 0, 24 };
        for (order, 0..) |s, i| argb |= @as(u32, @trunc(@min(@max(color[i], 0), 1) * 255)) << s;
        const flags: u32 = (clear & 1) | (if (clear & 2 != 0) @as(u32, 2) else 0);
        _ = M(*const fn (w.Obj, u32, w.Ptr, u32, u32, f32, u32) callconv(.winapi) Hr, d, 43)(d, 0, null, flags, argb, 1, 0);
    }
}
fn viewport(x: i32, y: i32, vw: i32, vh: i32, depth: [2]f32) void {
    const d = dev orelse return;
    const cw = @max(vw, 1);
    const ch = @max(vh, 1);
    const v: View = .{ .x = @max(x, 0), .y = @max(y, 0), .w = cw, .h = ch, .near = depth[0], .far = depth[1] };
    _ = M(*const fn (w.Obj, *const View) callconv(.winapi) Hr, d, 47)(d, &v);
    const fix = [4]f32{ -1.0 / @as(f32, @floatFromInt(cw)), 1.0 / @as(f32, @floatFromInt(ch)), 1, 0 };
    constants(0, api.fix_reg, 1, &fix);
}
fn scissor(x: i32, y: i32, sw: i32, sh: i32) void {
    const d = dev orelse return;
    const on = sw > 0 and sh > 0;
    rs(d, 174, @intFromBool(on));
    if (on) {
        const r: w.Rect = .{ .left = @max(x, 0), .top = @max(y, 0), .right = @min(x + sw, target_size[0]), .bottom = @min(y + sh, target_size[1]) };
        _ = M(*const fn (w.Obj, *const w.Rect) callconv(.winapi) Hr, d, 75)(d, &r);
    }
}
fn constants(stage: u32, first: u32, count: u32, data: [*]const f32) void {
    const d = dev orelse return;
    const reg = if (stage == 1) first + api.low_regs else first;
    const all: []f32 = if (stage == 2) &known_pc else &known_vc;
    if ((reg + count) * 4 > all.len) return;
    const old = all[reg * 4 .. (reg + count) * 4];
    if (std.mem.eql(f32, old, data[0 .. count * 4])) return;
    @memcpy(old, data[0 .. count * 4]);
    _ = M(*const fn (w.Obj, u32, [*]const f32, u32) callconv(.winapi) Hr, d, if (stage == 2) 109 else 94)(d, reg, data, count);
}
fn bind(slot: u32, texture: u32, sampler: u32) void {
    const d = dev orelse return;
    const obj: w.Ptr = if (textures.get(texture)) |t| t.obj else null;
    setTexture(d, slot, obj);
    if (known_sampler[slot]) |s| if (s == sampler) return;
    known_sampler[slot] = sampler;
    const Set = *const fn (w.Obj, u32, u32, u32) callconv(.winapi) Hr;
    const set = M(Set, d, 69);
    const wrap: u32 = if (sampler == 0 or sampler >= 3) 1 else 3;
    const filter: u32 = if (sampler == 2) 1 else 2;
    _ = set(d, slot, 1, wrap);
    _ = set(d, slot, 2, wrap);
    _ = set(d, slot, 5, filter);
    _ = set(d, slot, 6, if (sampler >= 3) 3 else filter);
    _ = set(d, slot, 7, filter);
    _ = set(d, slot, 10, switch (sampler) {
        3 => 2,
        4 => 8,
        else => 1,
    });
}
fn state(blend: u32, depth: u32, cull: u32) void {
    const d = dev orelse return;
    rs(d, 27, @intFromBool(blend > 0));
    rs(d, 19, if (blend == 1) 5 else 2);
    rs(d, 20, if (blend == 2) 2 else 6);
    rs(d, 7, @intFromBool(depth < 2));
    rs(d, 14, @intFromBool(depth == 0));
    rs(d, 23, 4);
    rs(d, 22, switch (cull) {
        0 => 2,
        1 => 1,
        else => 3,
    });
}
fn program(h: u32) void {
    const d = dev orelse return;
    const p = programs.get(h) orelse return;
    _ = M(SetObj, d, 92)(d, p.vs);
    _ = M(SetObj, d, 107)(d, p.ps);
    _ = M(SetObj, d, 87)(d, p.decl);
    stride = p.stride;
}
fn draw(a: *const api.Draw) void {
    const d = dev orelse return;
    const vb = buffers.get(a.vertices) orelse return;
    const ib = buffers.get(a.indices) orelse return;
    const Stream = *const fn (w.Obj, u32, w.Ptr, u32, u32) callconv(.winapi) Hr;
    const Freq = *const fn (w.Obj, u32, u32) callconv(.winapi) Hr;
    if (vb.obj != known_vb or stride != known_stride) {
        _ = M(Stream, d, 100)(d, 0, vb.obj, 0, stride);
        known_vb = vb.obj;
        known_stride = stride;
    }
    if (ib.obj != known_ib) {
        _ = M(SetObj, d, 104)(d, ib.obj);
        known_ib = ib.obj;
    }
    if (a.instance_count > 0) {
        const inst = buffers.get(a.instances) orelse return;
        _ = M(Stream, d, 100)(d, 1, inst.obj, a.instance_first * api.instance_stride, api.instance_stride);
        _ = M(Freq, d, 102)(d, 0, 0x40000000 | a.instance_count);
        _ = M(Freq, d, 102)(d, 1, 0x80000001);
        instanced = true;
    } else if (instanced) {
        _ = M(Freq, d, 102)(d, 0, 1);
        _ = M(Freq, d, 102)(d, 1, 1);
        instanced = false;
    }
    const verts = vb.size / stride;
    const base = @min(a.base, verts);
    _ = M(*const fn (w.Obj, u32, i32, u32, u32, u32, u32) callconv(.winapi) Hr, d, 82)(d, 4, @bitCast(base), 0, verts - base, a.first, a.count / 3);
}
fn present(vsync: bool) bool {
    const d = dev orelse return false;
    endScene(d);
    if (vsync != vsync_on) {
        vsync_on = vsync;
        if (!resize(back_w, back_h)) return false;
    }
    return M(*const fn (w.Obj, w.Ptr, w.Ptr, w.Ptr, w.Ptr, u32) callconv(.winapi) Hr, d, 121)(d, null, null, null, null, 0) >= 0;
}
fn readback(out: [*]u8, cap: u32) bool {
    const d = dev orelse return false;
    if (cap < back_w * back_h * 4) return false;
    var surf: w.Ptr = null;
    if (M(*const fn (w.Obj, u32, u32, u32, u32, *w.Ptr, w.Ptr) callconv(.winapi) Hr, d, 36)(d, back_w, back_h, 21, 2, &surf, null) < 0) return false;
    defer w.release(surf);
    if (M(*const fn (w.Obj, w.Ptr, w.Ptr) callconv(.winapi) Hr, d, 32)(d, back, surf) < 0) return false;
    const s = surf orelse return false;
    var l: Locked = .{};
    if (M(*const fn (w.Obj, *Locked, ?*const w.Rect, u32) callconv(.winapi) Hr, s, 13)(s, &l, null, 0x10) < 0) return false;
    const pitch: usize = @intCast(@max(l.pitch, 0));
    if (l.bits) |bits| for (0..back_h) |y| for (0..back_w) |x| {
        const src = bits[y * pitch + x * 4 ..];
        const dst = out[(y * back_w + x) * 4 ..];
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = 255;
    };
    _ = M(*const fn (w.Obj) callconv(.winapi) Hr, s, 14)(s);
    return true;
}

pub const backend: api.Backend = .{ .init = init, .shutdown = shutdown, .resize = resize, .bufferCreate = bufferCreate, .bufferUpdate = bufferUpdate, .bufferDestroy = bufferDestroy, .textureCreate = textureCreate, .textureUpdate = textureUpdate, .textureDestroy = textureDestroy, .targetCreate = targetCreate, .targetTexture = targetTexture, .targetDestroy = targetDestroy, .programCreate = programCreate, .pass = pass, .viewport = viewport, .scissor = scissor, .constants = constants, .bind = bind, .state = state, .draw = draw, .program = program, .present = present, .readback = readback };
