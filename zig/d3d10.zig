const std = @import("std");
const w = @import("win.zig");
const api = @import("api.zig");

const M = w.method;
const Hr = i32;
const Buffer = struct { obj: w.Ptr = null, kind: u32 = 0, dynamic: bool = false };
const Texture = struct { obj: w.Ptr = null, view: w.Ptr = null, format: u32 = 0 };
const Target = struct { texture: u32 = 0, view: w.Ptr = null, depth: w.Ptr = null, depth_view: w.Ptr = null, width: u32 = 0, height: u32 = 0 };
const Program = struct { vs: w.Ptr = null, ps: w.Ptr = null, layout: w.Ptr = null, stride: u32 = 0 };
const Sample = extern struct { count: u32 = 1, quality: u32 = 0 };
const TexDesc = extern struct { width: u32, height: u32, mips: u32 = 1, array: u32 = 1, format: u32, sample: Sample = .{}, usage: u32 = 0, bind: u32, cpu: u32 = 0, misc: u32 = 0 };
const BufDesc = extern struct { size: u32, usage: u32, bind: u32, cpu: u32, misc: u32 = 0 };
const Init = extern struct { data: ?*const anyopaque, pitch: u32 = 0, slice: u32 = 0 };
const Mapped = extern struct { data: ?[*]u8 = null, pitch: u32 = 0 };
const Box = extern struct { left: u32, top: u32, front: u32 = 0, right: u32, bottom: u32, back: u32 = 1 };
const View = extern struct { x: i32 = 0, y: i32 = 0, w: u32, h: u32, near: f32 = 0, far: f32 = 1 };
const SwapDesc = extern struct {
    width: u32,
    height: u32,
    refresh: [2]u32 = .{ 0, 1 },
    format: u32 = 28,
    scan: u32 = 0,
    scaling: u32 = 0,
    sample: Sample = .{},
    usage: u32 = 0x20,
    buffers: u32 = 2,
    window: w.Ptr,
    windowed: i32 = 1,
    effect: u32 = 0,
    flags: u32 = 0,
};
const Element = extern struct { semantic: [*:0]const u8, index: u32, format: u32, slot: u32, offset: u32, class: u32, step: u32 };
const BlendDesc = extern struct { a2c: i32 = 0, enable: [8]i32 = @splat(0), src: u32 = 2, dst: u32 = 1, op: u32 = 1, src_a: u32 = 1, dst_a: u32 = 2, op_a: u32 = 1, mask: [8]u8 = @splat(15) };
const Face = extern struct { a: u32 = 1, b: u32 = 1, c: u32 = 1, f: u32 = 8 };
const DepthDesc = extern struct { enable: i32, write: u32, func: u32 = 4, stencil: i32 = 0, masks: u16 = 0xffff, front: Face = .{}, back: Face = .{} };
const RasterDesc = extern struct { fill: u32 = 3, cull: u32, ccw: i32 = 1, bias: i32 = 0, clamp: f32 = 0, slope: f32 = 0, clip: i32 = 1, scissor: i32, ms: i32 = 0, aa: i32 = 0 };
const SamplerDesc = extern struct { filter: u32, u: u32, v: u32, wrap: u32, bias: f32 = 0, aniso: u32, func: u32 = 1, border: [4]f32 = @splat(0), min: f32 = 0, max: f32 = 1000 };

var dev: w.Ptr = null;
var swap: w.Ptr = null;
var back_view: w.Ptr = null;
var back_depth: w.Ptr = null;
var back_depth_view: w.Ptr = null;
var back_w: u32 = 0;
var back_h: u32 = 0;
var buffers: api.Pool(Buffer, api.max_buffers) = .{};
var textures: api.Pool(Texture, api.max_textures) = .{};
var targets: api.Pool(Target, api.max_targets) = .{};
var programs: api.Pool(Program, api.max_programs) = .{};
var blends: [4]w.Ptr = @splat(null);
var depths: [3]w.Ptr = @splat(null);
var rasters: [2][3]w.Ptr = @splat(@splat(null));
var samplers: [5]w.Ptr = @splat(null);
var cbuffers: [3]w.Ptr = @splat(null);
const sizes = [3]u32{ api.low_regs, api.high_regs, api.pixel_regs };
var shadow: [3][api.high_regs * 4]f32 = @splat(@splat(0));
var dirty: [3]bool = @splat(true);
var scissored = false;
var cull_mode: u32 = 0;
var stride: u32 = 28;
var bound_vb: u32 = 0;
var bound_ib: u32 = 0;
var bound_inst: u32 = 0;

fn createTex(d: w.Obj, desc: *const TexDesc, init_data: ?[*]const Init) w.Ptr {
    var out: w.Ptr = null;
    _ = M(*const fn (w.Obj, *const TexDesc, ?[*]const Init, *w.Ptr) callconv(.winapi) Hr, d, 73)(d, desc, init_data, &out);
    return out;
}
fn makeView(d: w.Obj, index: usize, res: w.Ptr) w.Ptr {
    var out: w.Ptr = null;
    if (res != null) _ = M(*const fn (w.Obj, w.Ptr, w.Ptr, *w.Ptr) callconv(.winapi) Hr, d, index)(d, res, null, &out);
    return out;
}
fn makeState(d: w.Obj, index: usize, desc: *const anyopaque) w.Ptr {
    var out: w.Ptr = null;
    _ = M(*const fn (w.Obj, *const anyopaque, *w.Ptr) callconv(.winapi) Hr, d, index)(d, desc, &out);
    return out;
}

fn init(hwnd: *anyopaque, width: u32, height: u32) bool {
    const Create = *const fn (w.Ptr, u32, w.Ptr, u32, u32, *const SwapDesc, *w.Ptr, *w.Ptr) callconv(.winapi) Hr;
    const create = w.symbol(Create, "d3d10.dll", "D3D10CreateDeviceAndSwapChain") orelse {
        api.fail("d3d10.dll missing");
        return false;
    };
    const desc: SwapDesc = .{ .width = width, .height = height, .window = hwnd };
    if (create(null, 0, null, 0, 29, &desc, &swap, &dev) < 0) {
        api.fail("D3D10 device creation failed");
        return false;
    }
    const d = dev orelse return false;
    if (!attach(width, height)) return false;
    for (0..4) |i| {
        var b: BlendDesc = .{};
        if (i > 0) b.enable[0] = 1;
        b.src = switch (i) {
            1 => 5,
            else => 2,
        };
        b.dst = switch (i) {
            1, 3 => 6,
            2 => 2,
            else => 1,
        };
        blends[i] = makeState(d, 83, &b);
    }
    for (0..3) |i| {
        const s: DepthDesc = .{ .enable = @intFromBool(i < 2), .write = @intFromBool(i == 0) };
        depths[i] = makeState(d, 84, &s);
        for (0..2) |sc| {
            const r: RasterDesc = .{ .cull = switch (i) {
                0 => 3,
                1 => 1,
                else => 2,
            }, .scissor = @intFromBool(sc == 1) };
            rasters[sc][i] = makeState(d, 85, &r);
        }
    }
    const sampler_descs = [5]SamplerDesc{
        .{ .filter = 0x15, .u = 1, .v = 1, .wrap = 1, .aniso = 1 },
        .{ .filter = 0x15, .u = 3, .v = 3, .wrap = 3, .aniso = 1 },
        .{ .filter = 0, .u = 3, .v = 3, .wrap = 3, .aniso = 1 },
        .{ .filter = 0x55, .u = 1, .v = 1, .wrap = 1, .aniso = 2 },
        .{ .filter = 0x55, .u = 1, .v = 1, .wrap = 1, .aniso = 8 },
    };
    for (&sampler_descs, 0..) |*s, i| samplers[i] = makeState(d, 86, s);
    for (0..3) |i| {
        const bd: BufDesc = .{ .size = sizes[i] * 16, .usage = 0, .bind = 4, .cpu = 0 };
        _ = M(*const fn (w.Obj, *const BufDesc, ?*const Init, *w.Ptr) callconv(.winapi) Hr, d, 71)(d, &bd, null, &cbuffers[i]);
    }
    const SetCb = *const fn (w.Obj, u32, u32, [*]const w.Ptr) callconv(.winapi) void;
    M(SetCb, d, 3)(d, 0, 2, &cbuffers);
    M(SetCb, d, 10)(d, 0, 1, cbuffers[2..].ptr);
    M(*const fn (w.Obj, u32) callconv(.winapi) void, d, 18)(d, 4);
    return true;
}

fn attach(width: u32, height: u32) bool {
    const d = dev orelse return false;
    const s = swap orelse return false;
    const id: w.Guid = .{ .a = 0x9B7E4C04, .b = 0x342C, .c = 0x4106, .d = .{ 0xA1, 0x9F, 0x4F, 0x27, 0x04, 0xF6, 0x89, 0xF0 } };
    var tex: w.Ptr = null;
    if (M(*const fn (w.Obj, u32, *const w.Guid, *w.Ptr) callconv(.winapi) Hr, s, 9)(s, 0, &id, &tex) < 0) return false;
    back_view = makeView(d, 76, tex);
    w.release(tex);
    const dd: TexDesc = .{ .width = width, .height = height, .format = 45, .bind = 64 };
    back_depth = createTex(d, &dd, null);
    back_depth_view = makeView(d, 77, back_depth);
    back_w = width;
    back_h = height;
    return back_view != null and back_depth_view != null;
}

fn detach() void {
    if (dev) |d| M(*const fn (w.Obj, u32, w.Ptr, w.Ptr) callconv(.winapi) void, d, 24)(d, 0, null, null);
    w.release(back_view);
    w.release(back_depth_view);
    w.release(back_depth);
    back_view = null;
    back_depth_view = null;
    back_depth = null;
}

fn resize(width: u32, height: u32) bool {
    const s = swap orelse return false;
    detach();
    if (M(*const fn (w.Obj, u32, u32, u32, u32, u32) callconv(.winapi) Hr, s, 13)(s, 2, width, height, 28, 0) < 0) return false;
    return attach(width, height);
}

fn shutdown() void {
    detach();
    for (1..api.max_targets + 1) |h| targetDestroy(@truncate(h));
    for (1..api.max_textures + 1) |h| textureDestroy(@truncate(h));
    for (1..api.max_buffers + 1) |h| bufferDestroy(@truncate(h));
    for (1..api.max_programs + 1) |h| if (programs.get(@truncate(h))) |p| {
        w.release(p.vs);
        w.release(p.ps);
        w.release(p.layout);
        programs.drop(@truncate(h));
    };
    for (blends) |x| w.release(x);
    for (depths) |x| w.release(x);
    for (rasters) |r| for (r) |x| w.release(x);
    for (samplers) |x| w.release(x);
    for (cbuffers) |x| w.release(x);
    w.release(swap);
    w.release(dev);
    swap = null;
    dev = null;
}

fn bufferCreate(kind: u32, size: u32, data: ?[*]const u8, dynamic: bool) u32 {
    const d = dev orelse return 0;
    const desc: BufDesc = .{ .size = size, .usage = if (dynamic) 2 else if (data != null) 1 else 0, .bind = if (kind == 0) 1 else 2, .cpu = if (dynamic) 0x10000 else 0 };
    const init_data: Init = .{ .data = data };
    var obj: w.Ptr = null;
    if (M(*const fn (w.Obj, *const BufDesc, ?*const Init, *w.Ptr) callconv(.winapi) Hr, d, 71)(d, &desc, if (data != null) &init_data else null, &obj) < 0) {
        api.fail("D3D10 buffer allocation failed");
        return 0;
    }
    const h = buffers.add(.{ .obj = obj, .kind = kind, .dynamic = dynamic });
    if (h == 0) w.release(obj);
    return h;
}
fn bufferUpdate(h: u32, off: u32, data: [*]const u8, size: u32) void {
    const b = buffers.get(h) orelse return;
    const o = b.obj orelse return;
    var p: ?[*]u8 = null;
    if (M(*const fn (w.Obj, u32, u32, *?[*]u8) callconv(.winapi) Hr, o, 10)(o, if (off == 0) 4 else 5, 0, &p) < 0) return;
    if (p) |q| @memcpy(q[off .. off + size], data[0..size]);
    M(*const fn (w.Obj) callconv(.winapi) void, o, 11)(o);
}
fn bufferDestroy(h: u32) void {
    const b = buffers.get(h) orelse return;
    w.release(b.obj);
    buffers.drop(h);
    if (bound_vb == h) bound_vb = 0;
    if (bound_ib == h) bound_ib = 0;
    if (bound_inst == h) bound_inst = 0;
}

fn dxgi(format: u32) u32 {
    return switch (format) {
        1 => 61,
        2 => 41,
        3 => 10,
        4 => 77,
        else => 28,
    };
}
fn textureCreate(tw: u32, th: u32, format: u32, mips: u32, data: ?[*]const u8) u32 {
    const d = dev orelse return 0;
    var subs: [16]Init = @splat(.{ .data = null });
    if (mips == 0 or mips > subs.len) return 0;
    if (data) |base| {
        var off: usize = 0;
        for (0..mips) |i| {
            const mw = @max(tw >> @truncate(i), 1);
            const mh = @max(th >> @truncate(i), 1);
            subs[i] = .{ .data = base + off, .pitch = api.rowBytes(format, mw) };
            off += @as(usize, api.rowBytes(format, mw)) * api.rows(format, mh);
        }
    }
    const desc: TexDesc = .{ .width = tw, .height = th, .mips = mips, .format = dxgi(format), .bind = 8 };
    const obj = createTex(d, &desc, if (data != null) &subs else null) orelse {
        api.fail("D3D10 texture allocation failed");
        return 0;
    };
    return textures.add(.{ .obj = obj, .view = makeView(d, 75, obj), .format = format });
}
fn textureUpdate(h: u32, x: u32, y: u32, tw: u32, th: u32, data: [*]const u8) void {
    const d = dev orelse return;
    const t = textures.get(h) orelse return;
    const box: Box = .{ .left = x, .top = y, .right = x + tw, .bottom = y + th };
    M(*const fn (w.Obj, w.Ptr, u32, *const Box, [*]const u8, u32, u32) callconv(.winapi) void, d, 34)(d, t.obj, 0, &box, data, tw * api.texelSize(t.format), 0);
}
fn textureDestroy(h: u32) void {
    const t = textures.get(h) orelse return;
    w.release(t.view);
    w.release(t.obj);
    textures.drop(h);
}
fn targetCreate(tw: u32, th: u32, format: u32) u32 {
    if (targets.full() or textures.full()) {
        api.fail("too many render targets");
        return 0;
    }
    const d = dev orelse return 0;
    const cd: TexDesc = .{ .width = tw, .height = th, .format = dxgi(format), .bind = 8 | 32 };
    const dd: TexDesc = .{ .width = tw, .height = th, .format = 45, .bind = 64 };
    const color = createTex(d, &cd, null);
    const depth = createTex(d, &dd, null);
    if (color == null or depth == null) {
        w.release(color);
        w.release(depth);
        api.fail("D3D10 target allocation failed");
        return 0;
    }
    const tex = textures.add(.{ .obj = color, .view = makeView(d, 75, color), .format = format });
    return targets.add(.{ .texture = tex, .view = makeView(d, 76, color), .depth = depth, .depth_view = makeView(d, 77, depth), .width = tw, .height = th });
}
fn targetTexture(h: u32) u32 {
    return if (targets.get(h)) |t| t.texture else 0;
}
fn targetDestroy(h: u32) void {
    const t = targets.get(h) orelse return;
    w.release(t.view);
    w.release(t.depth_view);
    w.release(t.depth);
    textureDestroy(t.texture);
    targets.drop(h);
}

fn programCreate(layout: u32, vs: [*]const u8, vn: u32, ps: [*]const u8, pn: u32) u32 {
    const d = dev orelse return 0;
    var p: Program = .{ .stride = api.strides[layout] };
    const Shader = *const fn (w.Obj, [*]const u8, usize, *w.Ptr) callconv(.winapi) Hr;
    if (M(Shader, d, 79)(d, vs, vn, &p.vs) < 0) return 0;
    if (M(Shader, d, 82)(d, ps, pn, &p.ps) < 0) return 0;
    var elements: [12]Element = undefined;
    const attrs = api.layouts[layout];
    for (attrs, 0..) |a, i| elements[i] = .{
        .semantic = "TEXCOORD",
        .index = @truncate(i),
        .format = switch (a.kind) {
            .f2 => 16,
            .f3 => 6,
            .f4 => 2,
            .u4 => 28,
        },
        .slot = a.slot,
        .offset = a.offset,
        .class = a.slot,
        .step = a.slot,
    };
    const Layout = *const fn (w.Obj, [*]const Element, u32, [*]const u8, usize, *w.Ptr) callconv(.winapi) Hr;
    if (M(Layout, d, 78)(d, &elements, @truncate(attrs.len), vs, vn, &p.layout) < 0) {
        api.fail("D3D10 input layout mismatch");
        return 0;
    }
    return programs.add(p);
}

fn pass(target: u32, clear: u32, color: *const [4]f32) void {
    const d = dev orelse return;
    const none: [8]w.Ptr = @splat(null);
    M(*const fn (w.Obj, u32, u32, [*]const w.Ptr) callconv(.winapi) void, d, 4)(d, 0, 8, &none);
    var rtv = back_view;
    var dsv = back_depth_view;
    var tw = back_w;
    var th = back_h;
    if (targets.get(target)) |t| {
        rtv = t.view;
        dsv = t.depth_view;
        tw = t.width;
        th = t.height;
    }
    M(*const fn (w.Obj, u32, *const w.Ptr, w.Ptr) callconv(.winapi) void, d, 24)(d, 1, &rtv, dsv);
    if (clear & 1 != 0) M(*const fn (w.Obj, w.Ptr, *const [4]f32) callconv(.winapi) void, d, 35)(d, rtv, color);
    if (clear & 2 != 0) M(*const fn (w.Obj, w.Ptr, u32, f32, u8) callconv(.winapi) void, d, 36)(d, dsv, 3, 1, 0);
    viewport(0, 0, @bitCast(tw), @bitCast(th), .{ 0, 1 });
    scissor(0, 0, 0, 0);
}
fn viewport(x: i32, y: i32, vw: i32, vh: i32, depth: [2]f32) void {
    const d = dev orelse return;
    const v: View = .{ .x = x, .y = y, .w = @max(vw, 1), .h = @max(vh, 1), .near = depth[0], .far = depth[1] };
    M(*const fn (w.Obj, u32, *const View) callconv(.winapi) void, d, 30)(d, 1, &v);
}
fn scissor(x: i32, y: i32, sw: i32, sh: i32) void {
    const d = dev orelse return;
    scissored = sw > 0 and sh > 0;
    if (scissored) {
        const r: w.Rect = .{ .left = x, .top = y, .right = x + sw, .bottom = y + sh };
        M(*const fn (w.Obj, u32, *const w.Rect) callconv(.winapi) void, d, 31)(d, 1, &r);
    }
    applyRaster(d);
}
fn applyRaster(d: w.Obj) void {
    M(*const fn (w.Obj, w.Ptr) callconv(.winapi) void, d, 29)(d, rasters[@intFromBool(scissored)][cull_mode]);
}
fn constants(stage: u32, first: u32, count: u32, data: [*]const f32) void {
    const old = shadow[stage][first * 4 .. (first + count) * 4];
    if (std.mem.eql(f32, old, data[0 .. count * 4])) return;
    @memcpy(old, data[0 .. count * 4]);
    dirty[stage] = true;
}
fn bind(slot: u32, texture: u32, sampler: u32) void {
    const d = dev orelse return;
    const view: w.Ptr = if (textures.get(texture)) |t| t.view else null;
    M(*const fn (w.Obj, u32, u32, *const w.Ptr) callconv(.winapi) void, d, 4)(d, slot, 1, &view);
    M(*const fn (w.Obj, u32, u32, *const w.Ptr) callconv(.winapi) void, d, 6)(d, slot, 1, &samplers[sampler]);
}
fn state(blend: u32, depth: u32, cull: u32) void {
    const d = dev orelse return;
    const factor: [4]f32 = @splat(1);
    M(*const fn (w.Obj, w.Ptr, *const [4]f32, u32) callconv(.winapi) void, d, 25)(d, blends[blend], &factor, 0xffffffff);
    M(*const fn (w.Obj, w.Ptr, u32) callconv(.winapi) void, d, 26)(d, depths[depth], 0);
    cull_mode = cull;
    applyRaster(d);
}
fn program(h: u32) void {
    const d = dev orelse return;
    const p = programs.get(h) orelse return;
    M(*const fn (w.Obj, w.Ptr) callconv(.winapi) void, d, 7)(d, p.vs);
    M(*const fn (w.Obj, w.Ptr) callconv(.winapi) void, d, 5)(d, p.ps);
    M(*const fn (w.Obj, w.Ptr) callconv(.winapi) void, d, 11)(d, p.layout);
    if (stride != p.stride) bound_vb = 0;
    stride = p.stride;
}
fn draw(a: *const api.Draw) void {
    const d = dev orelse return;
    const vb = buffers.get(a.vertices) orelse return;
    const ib = buffers.get(a.indices) orelse return;
    for (0..3) |i| if (dirty[i]) {
        dirty[i] = false;
        M(*const fn (w.Obj, w.Ptr, u32, ?*const Box, *const anyopaque, u32, u32) callconv(.winapi) void, d, 34)(d, cbuffers[i], 0, null, &shadow[i], 0, 0);
    };
    const zero: u32 = 0;
    const SetVb = *const fn (w.Obj, u32, u32, *const w.Ptr, *const u32, *const u32) callconv(.winapi) void;
    if (bound_vb != a.vertices) {
        M(SetVb, d, 12)(d, 0, 1, &vb.obj, &stride, &zero);
        bound_vb = a.vertices;
    }
    if (bound_ib != a.indices) {
        M(*const fn (w.Obj, w.Ptr, u32, u32) callconv(.winapi) void, d, 13)(d, ib.obj, if (ib.kind == 2) 42 else 57, 0);
        bound_ib = a.indices;
    }
    const base: i32 = @bitCast(a.base);
    if (a.instance_count > 0) {
        const inst = buffers.get(a.instances) orelse return;
        if (bound_inst != a.instances) {
            const is: u32 = api.instance_stride;
            M(SetVb, d, 12)(d, 1, 1, &inst.obj, &is, &zero);
            bound_inst = a.instances;
        }
        M(*const fn (w.Obj, u32, u32, u32, i32, u32) callconv(.winapi) void, d, 14)(d, a.count, a.instance_count, a.first, base, a.instance_first);
    } else M(*const fn (w.Obj, u32, u32, i32) callconv(.winapi) void, d, 8)(d, a.count, a.first, base);
}
fn present(vsync: bool) bool {
    const s = swap orelse return false;
    return M(*const fn (w.Obj, u32, u32) callconv(.winapi) Hr, s, 8)(s, @intFromBool(vsync), 0) >= 0;
}
fn readback(out: [*]u8, cap: u32) bool {
    const d = dev orelse return false;
    const s = swap orelse return false;
    if (cap < back_w * back_h * 4) return false;
    const id: w.Guid = .{ .a = 0x9B7E4C04, .b = 0x342C, .c = 0x4106, .d = .{ 0xA1, 0x9F, 0x4F, 0x27, 0x04, 0xF6, 0x89, 0xF0 } };
    var tex: w.Ptr = null;
    if (M(*const fn (w.Obj, u32, *const w.Guid, *w.Ptr) callconv(.winapi) Hr, s, 9)(s, 0, &id, &tex) < 0) return false;
    defer w.release(tex);
    const desc: TexDesc = .{ .width = back_w, .height = back_h, .format = 28, .usage = 3, .bind = 0, .cpu = 0x20000 };
    const staging = createTex(d, &desc, null) orelse return false;
    defer w.release(staging);
    M(*const fn (w.Obj, w.Ptr, w.Ptr) callconv(.winapi) void, d, 33)(d, staging, tex);
    var m: Mapped = .{};
    if (M(*const fn (w.Obj, u32, u32, u32, *Mapped) callconv(.winapi) Hr, staging, 10)(staging, 0, 1, 0, &m) < 0) return false;
    if (m.data) |src| for (0..back_h) |y| @memcpy(out[y * back_w * 4 ..][0 .. back_w * 4], src[y * m.pitch ..][0 .. back_w * 4]);
    M(*const fn (w.Obj, u32) callconv(.winapi) void, staging, 11)(staging, 0);
    return true;
}

pub const backend: api.Backend = .{ .init = init, .shutdown = shutdown, .resize = resize, .bufferCreate = bufferCreate, .bufferUpdate = bufferUpdate, .bufferDestroy = bufferDestroy, .textureCreate = textureCreate, .textureUpdate = textureUpdate, .textureDestroy = textureDestroy, .targetCreate = targetCreate, .targetTexture = targetTexture, .targetDestroy = targetDestroy, .programCreate = programCreate, .pass = pass, .viewport = viewport, .scissor = scissor, .constants = constants, .bind = bind, .state = state, .draw = draw, .program = program, .present = present, .readback = readback };
