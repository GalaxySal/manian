const api = @import("../api.zig");
const w = @import("../win.zig");
const d3d10 = @import("d3d10.zig");
const gl33 = @import("gl33.zig");
const d3d9 = @import("d3d9.zig");

var active: u32 = 0;

fn tryInit(backend: u32, hwnd: w.HWND, cfg: *const api.GfxConfig, info: *api.GfxInfo) u32 {
    const r = switch (backend) {
        api.BACKEND_D3D10 => d3d10.init(hwnd, cfg, info),
        api.BACKEND_GL33 => gl33.init(hwnd, cfg, info),
        api.BACKEND_D3D9 => d3d9.init(hwnd, cfg, info),
        else => api.ERR_ARG,
    };
    if (r == api.OK) {
        active = backend;
        info.backend = backend;
    } else {
        switch (backend) {
            api.BACKEND_D3D10 => d3d10.shutdown(),
            api.BACKEND_GL33 => gl33.shutdown(),
            api.BACKEND_D3D9 => d3d9.shutdown(),
            else => {},
        }
    }
    return r;
}

pub fn init(hwnd: w.HWND, backend: u32, cfg: *const api.GfxConfig, info: *api.GfxInfo) u32 {
    if (active != 0) shutdown();
    if (backend != api.BACKEND_AUTO) return tryInit(backend, hwnd, cfg, info);
    const order = [_]u32{ api.BACKEND_D3D10, api.BACKEND_GL33, api.BACKEND_D3D9 };
    var last: u32 = api.ERR_UNSUPPORTED;
    for (order) |b| {
        last = tryInit(b, hwnd, cfg, info);
        if (last == api.OK) return api.OK;
    }
    return last;
}

pub fn activeBackend() u32 {
    return active;
}

pub fn shutdown() void {
    switch (active) {
        api.BACKEND_D3D10 => d3d10.shutdown(),
        api.BACKEND_GL33 => gl33.shutdown(),
        api.BACKEND_D3D9 => d3d9.shutdown(),
        else => {},
    }
    active = 0;
}

pub fn resize(width: u32, height: u32) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.resize(width, height),
        api.BACKEND_GL33 => gl33.resize(width, height),
        api.BACKEND_D3D9 => d3d9.resize(width, height),
        else => api.ERR_FAIL,
    };
}

pub fn setConfig(cfg: *const api.GfxConfig) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.setConfig(cfg),
        api.BACKEND_GL33 => gl33.setConfig(cfg),
        api.BACKEND_D3D9 => d3d9.setConfig(cfg),
        else => api.ERR_FAIL,
    };
}

pub fn meshCreate(desc: *const api.MeshDesc) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.meshCreate(desc),
        api.BACKEND_GL33 => gl33.meshCreate(desc),
        api.BACKEND_D3D9 => d3d9.meshCreate(desc),
        else => 0,
    };
}

pub fn meshUpdate(handle: u32, desc: *const api.MeshDesc) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.meshUpdate(handle, desc),
        api.BACKEND_GL33 => gl33.meshUpdate(handle, desc),
        api.BACKEND_D3D9 => d3d9.meshUpdate(handle, desc),
        else => api.ERR_FAIL,
    };
}

pub fn meshDestroy(handle: u32) void {
    switch (active) {
        api.BACKEND_D3D10 => d3d10.meshDestroy(handle),
        api.BACKEND_GL33 => gl33.meshDestroy(handle),
        api.BACKEND_D3D9 => d3d9.meshDestroy(handle),
        else => {},
    }
}

pub fn textureCreate(desc: *const api.TextureDesc) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.textureCreate(desc),
        api.BACKEND_GL33 => gl33.textureCreate(desc),
        api.BACKEND_D3D9 => d3d9.textureCreate(desc),
        else => 0,
    };
}

pub fn textureUpdate(handle: u32, desc: *const api.TextureDesc) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.textureUpdate(handle, desc),
        api.BACKEND_GL33 => gl33.textureUpdate(handle, desc),
        api.BACKEND_D3D9 => d3d9.textureUpdate(handle, desc),
        else => api.ERR_FAIL,
    };
}

pub fn textureDestroy(handle: u32) void {
    switch (active) {
        api.BACKEND_D3D10 => d3d10.textureDestroy(handle),
        api.BACKEND_GL33 => gl33.textureDestroy(handle),
        api.BACKEND_D3D9 => d3d9.textureDestroy(handle),
        else => {},
    }
}

pub fn materialCreate(desc: *const api.MaterialDesc) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.materialCreate(desc),
        api.BACKEND_GL33 => gl33.materialCreate(desc),
        api.BACKEND_D3D9 => d3d9.materialCreate(desc),
        else => 0,
    };
}

pub fn materialUpdate(handle: u32, desc: *const api.MaterialDesc) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.materialUpdate(handle, desc),
        api.BACKEND_GL33 => gl33.materialUpdate(handle, desc),
        api.BACKEND_D3D9 => d3d9.materialUpdate(handle, desc),
        else => api.ERR_FAIL,
    };
}

pub fn materialDestroy(handle: u32) void {
    switch (active) {
        api.BACKEND_D3D10 => d3d10.materialDestroy(handle),
        api.BACKEND_GL33 => gl33.materialDestroy(handle),
        api.BACKEND_D3D9 => d3d9.materialDestroy(handle),
        else => {},
    }
}

pub fn beginFrame(fc: *const api.FrameConstants) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.beginFrame(fc),
        api.BACKEND_GL33 => gl33.beginFrame(fc),
        api.BACKEND_D3D9 => d3d9.beginFrame(fc),
        else => api.ERR_FAIL,
    };
}

pub fn setInstances(data: [*]const api.Instance, count: u32) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.setInstances(data, count),
        api.BACKEND_GL33 => gl33.setInstances(data, count),
        api.BACKEND_D3D9 => d3d9.setInstances(data, count),
        else => api.ERR_FAIL,
    };
}

pub fn setBones(data: [*]const api.Bone, count: u32) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.setBones(data, count),
        api.BACKEND_GL33 => gl33.setBones(data, count),
        api.BACKEND_D3D9 => d3d9.setBones(data, count),
        else => api.ERR_FAIL,
    };
}

pub fn beginPass(pass: u32) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.beginPass(pass),
        api.BACKEND_GL33 => gl33.beginPass(pass),
        api.BACKEND_D3D9 => d3d9.beginPass(pass),
        else => api.ERR_FAIL,
    };
}

pub fn draw(draws: [*]const api.Draw, count: u32) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.draw(draws, count),
        api.BACKEND_GL33 => gl33.draw(draws, count),
        api.BACKEND_D3D9 => d3d9.draw(draws, count),
        else => api.ERR_FAIL,
    };
}

pub fn capture(out: [*]u8, cap: u32, width: *u32, height: *u32) u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.capture(out, cap, width, height),
        api.BACKEND_GL33 => gl33.capture(out, cap, width, height),
        api.BACKEND_D3D9 => d3d9.capture(out, cap, width, height),
        else => api.ERR_FAIL,
    };
}

pub fn endFrame() u32 {
    return switch (active) {
        api.BACKEND_D3D10 => d3d10.endFrame(),
        api.BACKEND_GL33 => gl33.endFrame(),
        api.BACKEND_D3D9 => d3d9.endFrame(),
        else => api.ERR_FAIL,
    };
}

pub fn stats(out: *api.GfxStats) void {
    switch (active) {
        api.BACKEND_D3D10 => d3d10.stats(out),
        api.BACKEND_GL33 => gl33.stats(out),
        api.BACKEND_D3D9 => d3d9.stats(out),
        else => out.* = .{ .draw_calls = 0, .triangles = 0, .meshes = 0, .textures = 0, .gpu_memory_kb = 0, .pad = @splat(0) },
    }
}
