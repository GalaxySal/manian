const std = @import("std");
const api = @import("../api.zig");
const win32 = @import("../win32.zig");
const backend = @import("backend.zig");
const hlsl = @import("d3dcompile.zig");

const HRESULT = win32.HRESULT;
const GUID = win32.GUID;
const Slot = ?*const anyopaque;

const Opaque = extern struct { vt: *const win32.IUnknownVtbl };
const Srv = Opaque;
const Rtv = Opaque;
const Dsv = Opaque;
const InputLayout = Opaque;
const VertexShader = Opaque;
const PixelShader = Opaque;
const BlendState = Opaque;
const DepthState = Opaque;
const RasterState = Opaque;
const Sampler = Opaque;

const Device = extern struct { vt: *const DeviceVtbl };
const DeviceVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    VSSetConstantBuffers: *const fn (*Device, u32, u32, [*]const ?*Buffer) callconv(.winapi) void,
    PSSetShaderResources: *const fn (*Device, u32, u32, [*]const ?*Srv) callconv(.winapi) void,
    PSSetShader: *const fn (*Device, ?*PixelShader) callconv(.winapi) void,
    PSSetSamplers: *const fn (*Device, u32, u32, [*]const ?*Sampler) callconv(.winapi) void,
    VSSetShader: *const fn (*Device, ?*VertexShader) callconv(.winapi) void,
    DrawIndexed: *const fn (*Device, u32, u32, i32) callconv(.winapi) void,
    Draw: Slot,
    PSSetConstantBuffers: *const fn (*Device, u32, u32, [*]const ?*Buffer) callconv(.winapi) void,
    IASetInputLayout: *const fn (*Device, ?*InputLayout) callconv(.winapi) void,
    IASetVertexBuffers: *const fn (*Device, u32, u32, [*]const ?*Buffer, [*]const u32, [*]const u32) callconv(.winapi) void,
    IASetIndexBuffer: *const fn (*Device, ?*Buffer, u32, u32) callconv(.winapi) void,
    DrawIndexedInstanced: *const fn (*Device, u32, u32, u32, i32, u32) callconv(.winapi) void,
    DrawInstanced: Slot,
    GSSetConstantBuffers: Slot,
    GSSetShader: Slot,
    IASetPrimitiveTopology: *const fn (*Device, u32) callconv(.winapi) void,
    VSSetShaderResources: Slot,
    VSSetSamplers: Slot,
    SetPredication: Slot,
    GSSetShaderResources: Slot,
    GSSetSamplers: Slot,
    OMSetRenderTargets: *const fn (*Device, u32, ?[*]const ?*Rtv, ?*Dsv) callconv(.winapi) void,
    OMSetBlendState: *const fn (*Device, ?*BlendState, *const [4]f32, u32) callconv(.winapi) void,
    OMSetDepthStencilState: *const fn (*Device, ?*DepthState, u32) callconv(.winapi) void,
    SOSetTargets: Slot,
    DrawAuto: Slot,
    RSSetState: *const fn (*Device, ?*RasterState) callconv(.winapi) void,
    RSSetViewports: *const fn (*Device, u32, [*]const Viewport) callconv(.winapi) void,
    RSSetScissorRects: *const fn (*Device, u32, [*]const win32.RECT) callconv(.winapi) void,
    CopySubresourceRegion: Slot,
    CopyResource: *const fn (*Device, *anyopaque, *anyopaque) callconv(.winapi) void,
    UpdateSubresource: *const fn (*Device, *anyopaque, u32, ?*const Box, *const anyopaque, u32, u32) callconv(.winapi) void,
    ClearRenderTargetView: *const fn (*Device, *Rtv, *const [4]f32) callconv(.winapi) void,
    ClearDepthStencilView: *const fn (*Device, *Dsv, u32, f32, u8) callconv(.winapi) void,
    getters_and_misc: [32]Slot,
    ClearState: Slot,
    Flush: Slot,
    CreateBuffer: *const fn (*Device, *const BufferDesc, ?*const SubresourceData, *?*Buffer) callconv(.winapi) HRESULT,
    CreateTexture1D: Slot,
    CreateTexture2D: *const fn (*Device, *const Texture2DDesc, ?[*]const SubresourceData, *?*Texture2D) callconv(.winapi) HRESULT,
    CreateTexture3D: Slot,
    CreateShaderResourceView: *const fn (*Device, *anyopaque, ?*const anyopaque, *?*Srv) callconv(.winapi) HRESULT,
    CreateRenderTargetView: *const fn (*Device, *anyopaque, ?*const anyopaque, *?*Rtv) callconv(.winapi) HRESULT,
    CreateDepthStencilView: *const fn (*Device, *anyopaque, ?*const anyopaque, *?*Dsv) callconv(.winapi) HRESULT,
    CreateInputLayout: *const fn (*Device, [*]const InputElement, u32, *const anyopaque, usize, *?*InputLayout) callconv(.winapi) HRESULT,
    CreateVertexShader: *const fn (*Device, *const anyopaque, usize, *?*VertexShader) callconv(.winapi) HRESULT,
    CreateGeometryShader: Slot,
    CreateGeometryShaderWithStreamOutput: Slot,
    CreatePixelShader: *const fn (*Device, *const anyopaque, usize, *?*PixelShader) callconv(.winapi) HRESULT,
    CreateBlendState: *const fn (*Device, *const BlendDesc, *?*BlendState) callconv(.winapi) HRESULT,
    CreateDepthStencilState: *const fn (*Device, *const DepthStencilDesc, *?*DepthState) callconv(.winapi) HRESULT,
    CreateRasterizerState: *const fn (*Device, *const RasterizerDesc, *?*RasterState) callconv(.winapi) HRESULT,
    CreateSamplerState: *const fn (*Device, *const SamplerDesc, *?*Sampler) callconv(.winapi) HRESULT,
};

comptime {
    const p = @sizeOf(usize);
    if (@offsetOf(DeviceVtbl, "OMSetRenderTargets") != 24 * p) @compileError("ID3D10Device vtable: OMSetRenderTargets");
    if (@offsetOf(DeviceVtbl, "ClearDepthStencilView") != 36 * p) @compileError("ID3D10Device vtable: ClearDepthStencilView");
    if (@offsetOf(DeviceVtbl, "ClearState") != 69 * p) @compileError("ID3D10Device vtable: ClearState");
    if (@offsetOf(DeviceVtbl, "CreateBuffer") != 71 * p) @compileError("ID3D10Device vtable: CreateBuffer");
    if (@offsetOf(DeviceVtbl, "CreateInputLayout") != 78 * p) @compileError("ID3D10Device vtable: CreateInputLayout");
    if (@offsetOf(DeviceVtbl, "CreateSamplerState") != 86 * p) @compileError("ID3D10Device vtable: CreateSamplerState");
}

const Buffer = extern struct { vt: *const BufferVtbl };
const BufferVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    resource: [7]Slot,
    Map: *const fn (*Buffer, u32, u32, *?*anyopaque) callconv(.winapi) HRESULT,
    Unmap: *const fn (*Buffer) callconv(.winapi) void,
};

const Texture2D = extern struct { vt: *const Texture2DVtbl };
const Texture2DVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    resource: [7]Slot,
    Map: *const fn (*Texture2D, u32, u32, u32, *MappedTexture2D) callconv(.winapi) HRESULT,
    Unmap: *const fn (*Texture2D, u32) callconv(.winapi) void,
};

const SwapChain = extern struct { vt: *const SwapChainVtbl };
const SwapChainVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    private_data: [3]Slot,
    GetParent: *const fn (*SwapChain, *const GUID, *?*anyopaque) callconv(.winapi) HRESULT,
    GetDevice: Slot,
    Present: *const fn (*SwapChain, u32, u32) callconv(.winapi) HRESULT,
    GetBuffer: *const fn (*SwapChain, u32, *const GUID, *?*anyopaque) callconv(.winapi) HRESULT,
    SetFullscreenState: Slot,
    GetFullscreenState: Slot,
    GetDesc: Slot,
    ResizeBuffers: *const fn (*SwapChain, u32, u32, u32, u32, u32) callconv(.winapi) HRESULT,
};

const Factory = extern struct { vt: *const FactoryVtbl };
const FactoryVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    object: [4]Slot,
    EnumAdapters: Slot,
    MakeWindowAssociation: *const fn (*Factory, win32.HWND, u32) callconv(.winapi) HRESULT,
};

const DxgiDevice = extern struct { vt: *const DxgiDeviceVtbl };
const DxgiDeviceVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    object: [4]Slot,
    GetAdapter: *const fn (*DxgiDevice, *?*Adapter) callconv(.winapi) HRESULT,
};

const Adapter = extern struct { vt: *const AdapterVtbl };
const AdapterVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    object: [4]Slot,
    EnumOutputs: Slot,
    GetDesc: *const fn (*Adapter, *AdapterDesc) callconv(.winapi) HRESULT,
};

const SampleDesc = extern struct { Count: u32, Quality: u32 };

const SwapChainDesc = extern struct {
    Width: u32,
    Height: u32,
    RefreshNumerator: u32,
    RefreshDenominator: u32,
    Format: u32,
    ScanlineOrdering: u32,
    Scaling: u32,
    SampleDesc: SampleDesc,
    BufferUsage: u32,
    BufferCount: u32,
    OutputWindow: win32.HWND,
    Windowed: win32.BOOL,
    SwapEffect: u32,
    Flags: u32,
};

const AdapterDesc = extern struct {
    Description: [128]u16,
    VendorId: u32,
    DeviceId: u32,
    SubSysId: u32,
    Revision: u32,
    DedicatedVideoMemory: usize,
    DedicatedSystemMemory: usize,
    SharedSystemMemory: usize,
    LuidLow: u32,
    LuidHigh: i32,
};

const BufferDesc = extern struct {
    ByteWidth: u32,
    Usage: u32,
    BindFlags: u32,
    CPUAccessFlags: u32,
    MiscFlags: u32,
};

const SubresourceData = extern struct {
    pSysMem: *const anyopaque,
    SysMemPitch: u32,
    SysMemSlicePitch: u32,
};

const Texture2DDesc = extern struct {
    Width: u32,
    Height: u32,
    MipLevels: u32,
    ArraySize: u32,
    Format: u32,
    SampleDesc: SampleDesc,
    Usage: u32,
    BindFlags: u32,
    CPUAccessFlags: u32,
    MiscFlags: u32,
};

const MappedTexture2D = extern struct {
    pData: ?*anyopaque,
    RowPitch: u32,
};

const Box = extern struct { left: u32, top: u32, front: u32, right: u32, bottom: u32, back: u32 };

const Viewport = extern struct {
    TopLeftX: i32,
    TopLeftY: i32,
    Width: u32,
    Height: u32,
    MinDepth: f32,
    MaxDepth: f32,
};

const InputElement = extern struct {
    SemanticName: [*:0]const u8,
    SemanticIndex: u32,
    Format: u32,
    InputSlot: u32,
    AlignedByteOffset: u32,
    InputSlotClass: u32,
    InstanceDataStepRate: u32,
};

const BlendDesc = extern struct {
    AlphaToCoverageEnable: win32.BOOL,
    BlendEnable: [8]win32.BOOL,
    SrcBlend: u32,
    DestBlend: u32,
    BlendOp: u32,
    SrcBlendAlpha: u32,
    DestBlendAlpha: u32,
    BlendOpAlpha: u32,
    RenderTargetWriteMask: [8]u8,
};

const StencilOpDesc = extern struct { FailOp: u32, DepthFailOp: u32, PassOp: u32, Func: u32 };

const DepthStencilDesc = extern struct {
    DepthEnable: win32.BOOL,
    DepthWriteMask: u32,
    DepthFunc: u32,
    StencilEnable: win32.BOOL,
    StencilReadMask: u8,
    StencilWriteMask: u8,
    FrontFace: StencilOpDesc,
    BackFace: StencilOpDesc,
};

const RasterizerDesc = extern struct {
    FillMode: u32,
    CullMode: u32,
    FrontCounterClockwise: win32.BOOL,
    DepthBias: i32,
    DepthBiasClamp: f32,
    SlopeScaledDepthBias: f32,
    DepthClipEnable: win32.BOOL,
    ScissorEnable: win32.BOOL,
    MultisampleEnable: win32.BOOL,
    AntialiasedLineEnable: win32.BOOL,
};

const SamplerDesc = extern struct {
    Filter: u32,
    AddressU: u32,
    AddressV: u32,
    AddressW: u32,
    MipLODBias: f32,
    MaxAnisotropy: u32,
    ComparisonFunc: u32,
    BorderColor: [4]f32,
    MinLOD: f32,
    MaxLOD: f32,
};

const CreateFn1 = *const fn (?*anyopaque, u32, ?win32.HMODULE, u32, u32, u32, *SwapChainDesc, *?*SwapChain, *?*Device) callconv(.winapi) HRESULT;
const CreateFn = *const fn (?*anyopaque, u32, ?win32.HMODULE, u32, u32, *SwapChainDesc, *?*SwapChain, *?*Device) callconv(.winapi) HRESULT;

const IID_IDXGIFactory = GUID{ .data1 = 0x7b7166ec, .data2 = 0x21c7, .data3 = 0x44ae, .data4 = .{ 0xb2, 0x1a, 0xc9, 0xae, 0x32, 0x1a, 0xe3, 0x69 } };
const IID_IDXGIDevice = GUID{ .data1 = 0x54ec77fa, .data2 = 0x1377, .data3 = 0x44e6, .data4 = .{ 0x8c, 0x32, 0x88, 0xfd, 0x5f, 0x44, 0xc8, 0x4c } };
const IID_ID3D10Texture2D = GUID{ .data1 = 0x9b7e4c04, .data2 = 0x342c, .data3 = 0x4106, .data4 = .{ 0xa1, 0x9f, 0x4f, 0x27, 0x04, 0xf6, 0x89, 0xf0 } };

const FMT_RGBA32F: u32 = 2;
const FMT_RGB32F: u32 = 6;
const FMT_RGBA16F: u32 = 10;
const FMT_RG32F: u32 = 16;
const FMT_RGBA8: u32 = 28;
const FMT_R32F: u32 = 41;
const FMT_R32U: u32 = 42;
const FMT_D24S8: u32 = 45;
const FMT_R16U: u32 = 57;
const FMT_R8: u32 = 61;

const USAGE_DEFAULT: u32 = 0;
const USAGE_IMMUTABLE: u32 = 1;
const USAGE_DYNAMIC: u32 = 2;
const USAGE_STAGING: u32 = 3;
const BIND_VERTEX: u32 = 0x1;
const BIND_INDEX: u32 = 0x2;
const BIND_CONSTANT: u32 = 0x4;
const BIND_SRV: u32 = 0x8;
const BIND_RTV: u32 = 0x20;
const BIND_DSV: u32 = 0x40;
const CPU_WRITE: u32 = 0x10000;
const CPU_READ: u32 = 0x20000;
const MAP_READ: u32 = 1;
const MAP_DISCARD: u32 = 4;
const MAP_NO_OVERWRITE: u32 = 5;
const CLEAR_DEPTH: u32 = 1;
const CLEAR_STENCIL: u32 = 2;
const TOPOLOGY_TRIANGLELIST: u32 = 4;
const PER_VERTEX: u32 = 0;
const PER_INSTANCE: u32 = 1;
const DXGI_USAGE_RENDER_TARGET_OUTPUT: u32 = 0x20;
const DXGI_MWA_NO_ALT_ENTER: u32 = 2;
const DRIVER_HARDWARE: u32 = 0;
const CREATE_SINGLETHREADED: u32 = 1;
const FEATURE_LEVEL_10_0: u32 = 0xa000;
const SDK_VERSION_10_1: u32 = 0x20;
const SDK_VERSION_10: u32 = 29;

const ERR_REMOVED = hlsl.hres(0x887A0005);
const ERR_HUNG = hlsl.hres(0x887A0006);
const ERR_RESET = hlsl.hres(0x887A0007);

const strides = [4]u32{ 32, 32, 40, 20 };
const INSTANCE_STRIDE: u32 = 64;

fn el(name: [*:0]const u8, index: u32, format: u32, slot: u32, offset: u32) InputElement {
    return .{
        .SemanticName = name,
        .SemanticIndex = index,
        .Format = format,
        .InputSlot = slot,
        .AlignedByteOffset = offset,
        .InputSlotClass = if (slot == 1) PER_INSTANCE else PER_VERTEX,
        .InstanceDataStepRate = if (slot == 1) 1 else 0,
    };
}

const static_elems = [_]InputElement{
    el("POSITION", 0, FMT_RGB32F, 0, 0),
    el("NORMAL", 0, FMT_RGBA8, 0, 12),
    el("TEXCOORD", 0, FMT_RG32F, 0, 16),
    el("COLOR", 0, FMT_RGBA8, 0, 24),
    el("TEXCOORD", 1, FMT_RGBA8, 0, 28),
};
const inst_elems = static_elems ++ [_]InputElement{
    el("TEXCOORD", 4, FMT_RGBA32F, 1, 0),
    el("TEXCOORD", 5, FMT_RGBA32F, 1, 16),
    el("TEXCOORD", 6, FMT_RGBA32F, 1, 32),
    el("TEXCOORD", 7, FMT_RGBA32F, 1, 48),
};
const skin_elems = static_elems ++ [_]InputElement{
    el("BLENDINDICES", 0, FMT_RGBA8, 0, 32),
    el("BLENDWEIGHT", 0, FMT_RGBA8, 0, 36),
};
const ui_elems = [_]InputElement{
    el("POSITION", 0, FMT_RG32F, 0, 0),
    el("TEXCOORD", 0, FMT_RG32F, 0, 8),
    el("COLOR", 0, FMT_RGBA8, 0, 16),
};

fn layoutElems(layout: u32) []const InputElement {
    return switch (layout) {
        api.LAYOUT_STATIC_INST => &inst_elems,
        api.LAYOUT_SKIN => &skin_elems,
        api.LAYOUT_UI => &ui_elems,
        else => &static_elems,
    };
}

const Buf = struct { buf: *Buffer, kind: u32, size: u32, dynamic: bool };
const Tex = struct { tex: *Texture2D, srv: *Srv, w: u32, h: u32, format: u32, owned_by_target: bool };
const Target = struct { tex: u32, color: *Texture2D, rtv: *Rtv, depth: ?*Texture2D, dsv: ?*Dsv, w: u32, h: u32 };
const Program = struct { vs: *VertexShader, ps: *PixelShader, layout: *InputLayout, kind: u32 };

var buffers: backend.Pool(Buf, 8192) = .{};
var textures: backend.Pool(Tex, 4096) = .{};
var targets: backend.Pool(Target, 128) = .{};
var programs: backend.Pool(Program, 512) = .{};

var dev: ?*Device = null;
var swap: ?*SwapChain = null;
var bb_rtv: ?*Rtv = null;
var bb_depth: ?*Texture2D = null;
var bb_dsv: ?*Dsv = null;
var bb_w: u32 = 0;
var bb_h: u32 = 0;
var vs_cb: ?*Buffer = null;
var ps_cb: ?*Buffer = null;
var blend_states: [4]?*BlendState = @splat(null);
var depth_states: [3]?*DepthState = @splat(null);
var raster_states: [6]?*RasterState = @splat(null);
var samplers: [4]?*Sampler = @splat(null);

var vc: [api.MAX_VS_CONSTS * 4]f32 = @splat(0);
var pc: [api.MAX_PS_CONSTS * 4]f32 = @splat(0);
var vc_high: u32 = 0;
var pc_high: u32 = 0;
var vc_dirty = false;
var pc_dirty = false;

const NONE: u32 = 0xFFFFFFFF;
var cur_blend: u32 = NONE;
var cur_depth: u32 = NONE;
var cur_cull: u32 = api.CULL_BACK;
var cur_scissor = false;
var cur_raster: u32 = NONE;
var cur_program: u32 = 0;
var cur_vs: ?*VertexShader = null;
var cur_ps: ?*PixelShader = null;
var cur_il: ?*InputLayout = null;
var cur_vb: ?*Buffer = null;
var cur_vb_stride: u32 = 0;
var cur_inst: ?*Buffer = null;
var cur_inst_offset: u32 = 0;
var cur_ib: ?*Buffer = null;
var cur_ib_format: u32 = 0;
var slot_srv: [api.MAX_TEXTURE_SLOTS]?*Srv = @splat(null);
var slot_sampler: [api.MAX_TEXTURE_SLOTS]u32 = @splat(NONE);
var cur_w: u32 = 0;
var cur_h: u32 = 0;
var caps_v: api.Caps = std.mem.zeroes(api.Caps);

fn rel(p: anytype) void {
    if (p) |o| win32.release(o);
}

pub fn init(hwnd: win32.HWND, desc: *const api.GfxDesc) ?backend.Backend {
    if (dev != null) {
        backend.setError("Direct3D 10 already initialised");
        return null;
    }
    if (!hlsl.load()) return null;
    var w = desc.width;
    var h = desc.height;
    if (w == 0 or h == 0) {
        var r: win32.RECT = undefined;
        if (win32.GetClientRect(hwnd, &r) != 0) {
            w = hlsl.clampU32(@as(i64, r.right) - r.left);
            h = hlsl.clampU32(@as(i64, r.bottom) - r.top);
        }
    }
    w = @max(w, 1);
    h = @max(h, 1);
    var scd = SwapChainDesc{
        .Width = w,
        .Height = h,
        .RefreshNumerator = 0,
        .RefreshDenominator = 0,
        .Format = FMT_RGBA8,
        .ScanlineOrdering = 0,
        .Scaling = 0,
        .SampleDesc = .{ .Count = 1, .Quality = 0 },
        .BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT,
        .BufferCount = 2,
        .OutputWindow = hwnd,
        .Windowed = 1,
        .SwapEffect = 0,
        .Flags = 0,
    };
    if (!createDevice(&scd)) return null;
    const d = dev orelse return null;
    const sc = swap orelse return null;
    bb_w = w;
    bb_h = h;

    var factory: ?*anyopaque = null;
    if (win32.succeeded(sc.vt.GetParent(sc, &IID_IDXGIFactory, &factory))) {
        if (factory) |f| {
            const fac: *Factory = @ptrCast(@alignCast(f));
            _ = fac.vt.MakeWindowAssociation(fac, hwnd, DXGI_MWA_NO_ALT_ENTER);
            win32.release(fac);
        }
    }

    if (!createBackbuffer() or !createStates(d)) {
        shutdown();
        return null;
    }
    d.vt.IASetPrimitiveTopology(d, TOPOLOGY_TRIANGLELIST);
    d.vt.VSSetConstantBuffers(d, 0, 1, &[1]?*Buffer{vs_cb});
    d.vt.PSSetConstantBuffers(d, 1, 1, &[1]?*Buffer{ps_cb});
    fillCaps(d);
    return .{
        .shutdown = &shutdown,
        .resize = &resize,
        .caps = &getCaps,
        .frame_begin = &frameBegin,
        .frame_end = &frameEnd,
        .buffer_create = &bufferCreate,
        .buffer_update = &bufferUpdate,
        .buffer_destroy = &bufferDestroy,
        .texture_create = &textureCreate,
        .texture_update = &textureUpdate,
        .texture_destroy = &textureDestroy,
        .target_create = &targetCreate,
        .target_texture = &targetTexture,
        .target_destroy = &targetDestroy,
        .program_create = &programCreate,
        .program_destroy = &programDestroy,
        .begin_pass = &beginPass,
        .viewport = &viewport,
        .scissor = &scissor,
        .bind_program = &bindProgram,
        .constants = &constants,
        .bind_texture = &bindTexture,
        .render_state = &renderState,
        .draw = &draw,
        .screenshot = &screenshot,
    };
}

fn createDevice(scd: *SwapChainDesc) bool {
    var last: HRESULT = 0;
    if (win32.LoadLibraryW(win32.utf16("d3d10_1.dll"))) |m| {
        if (win32.loadProc(CreateFn1, m, "D3D10CreateDeviceAndSwapChain1")) |f| {
            last = f(null, DRIVER_HARDWARE, null, CREATE_SINGLETHREADED, FEATURE_LEVEL_10_0, SDK_VERSION_10_1, scd, &swap, &dev);
            if (win32.succeeded(last) and dev != null and swap != null) return true;
            rel(swap);
            rel(dev);
            swap = null;
            dev = null;
        }
    }
    if (win32.LoadLibraryW(win32.utf16("d3d10.dll"))) |m| {
        if (win32.loadProc(CreateFn, m, "D3D10CreateDeviceAndSwapChain")) |f| {
            last = f(null, DRIVER_HARDWARE, null, CREATE_SINGLETHREADED, SDK_VERSION_10, scd, &swap, &dev);
            if (win32.succeeded(last) and dev != null and swap != null) return true;
            rel(swap);
            rel(dev);
            swap = null;
            dev = null;
        }
    }
    if (last == 0) {
        backend.setError("d3d10_1.dll and d3d10.dll could not be loaded");
    } else {
        hlsl.fail("Direct3D 10 device creation failed", last);
    }
    return false;
}

fn createDepth(d: *Device, w: u32, h: u32, tex: *?*Texture2D, dsv: *?*Dsv) bool {
    const td = Texture2DDesc{
        .Width = w,
        .Height = h,
        .MipLevels = 1,
        .ArraySize = 1,
        .Format = FMT_D24S8,
        .SampleDesc = .{ .Count = 1, .Quality = 0 },
        .Usage = USAGE_DEFAULT,
        .BindFlags = BIND_DSV,
        .CPUAccessFlags = 0,
        .MiscFlags = 0,
    };
    var hr = d.vt.CreateTexture2D(d, &td, null, tex);
    const t = tex.* orelse {
        hlsl.fail("depth buffer creation failed", hr);
        return false;
    };
    hr = d.vt.CreateDepthStencilView(d, t, null, dsv);
    if (!win32.succeeded(hr) or dsv.* == null) {
        win32.release(t);
        tex.* = null;
        dsv.* = null;
        hlsl.fail("depth view creation failed", hr);
        return false;
    }
    return true;
}

fn createBackbuffer() bool {
    const d = dev orelse return false;
    const sc = swap orelse return false;
    var bb: ?*anyopaque = null;
    var hr = sc.vt.GetBuffer(sc, 0, &IID_ID3D10Texture2D, &bb);
    const b = bb orelse {
        hlsl.fail("swap chain buffer unavailable", hr);
        return false;
    };
    hr = d.vt.CreateRenderTargetView(d, b, null, &bb_rtv);
    win32.release(b);
    if (!win32.succeeded(hr) or bb_rtv == null) {
        bb_rtv = null;
        hlsl.fail("back buffer view creation failed", hr);
        return false;
    }
    return createDepth(d, bb_w, bb_h, &bb_depth, &bb_dsv);
}

fn releaseBackbuffer() void {
    rel(bb_rtv);
    rel(bb_dsv);
    rel(bb_depth);
    bb_rtv = null;
    bb_dsv = null;
    bb_depth = null;
}

fn blendDesc(mode: u32) BlendDesc {
    var b = BlendDesc{
        .AlphaToCoverageEnable = 0,
        .BlendEnable = @splat(0),
        .SrcBlend = 2,
        .DestBlend = 1,
        .BlendOp = 1,
        .SrcBlendAlpha = 2,
        .DestBlendAlpha = 1,
        .BlendOpAlpha = 1,
        .RenderTargetWriteMask = @splat(0xF),
    };
    const pair: [2]u32 = switch (mode) {
        api.BLEND_ALPHA => .{ 5, 6 },
        api.BLEND_ADD => .{ 2, 2 },
        api.BLEND_PREMUL => .{ 2, 6 },
        else => return b,
    };
    b.BlendEnable[0] = 1;
    b.SrcBlend = pair[0];
    b.DestBlend = pair[1];
    b.SrcBlendAlpha = pair[0];
    b.DestBlendAlpha = pair[1];
    return b;
}

fn createStates(d: *Device) bool {
    const cbs = [2]u32{ api.MAX_VS_CONSTS * 16, api.MAX_PS_CONSTS * 16 };
    const outs = [2]*?*Buffer{ &vs_cb, &ps_cb };
    for (cbs, outs) |size, out| {
        const bd = BufferDesc{ .ByteWidth = size, .Usage = USAGE_DYNAMIC, .BindFlags = BIND_CONSTANT, .CPUAccessFlags = CPU_WRITE, .MiscFlags = 0 };
        const hr = d.vt.CreateBuffer(d, &bd, null, out);
        if (!win32.succeeded(hr) or out.* == null) {
            hlsl.fail("constant buffer creation failed", hr);
            return false;
        }
    }
    for (&blend_states, 0..) |*s, i| {
        const bd = blendDesc(@truncate(i));
        const hr = d.vt.CreateBlendState(d, &bd, s);
        if (!win32.succeeded(hr) or s.* == null) {
            hlsl.fail("blend state creation failed", hr);
            return false;
        }
    }
    const keep = StencilOpDesc{ .FailOp = 1, .DepthFailOp = 1, .PassOp = 1, .Func = 8 };
    for (&depth_states, 0..) |*s, i| {
        const dd = DepthStencilDesc{
            .DepthEnable = @intFromBool(i != api.DEPTH_OFF),
            .DepthWriteMask = @intFromBool(i == api.DEPTH_WRITE),
            .DepthFunc = 4,
            .StencilEnable = 0,
            .StencilReadMask = 0xFF,
            .StencilWriteMask = 0xFF,
            .FrontFace = keep,
            .BackFace = keep,
        };
        const hr = d.vt.CreateDepthStencilState(d, &dd, s);
        if (!win32.succeeded(hr) or s.* == null) {
            hlsl.fail("depth state creation failed", hr);
            return false;
        }
    }
    const cull_modes = [3]u32{ 3, 1, 2 };
    for (&raster_states, 0..) |*s, i| {
        const rd = RasterizerDesc{
            .FillMode = 3,
            .CullMode = cull_modes[i / 2],
            .FrontCounterClockwise = 1,
            .DepthBias = 0,
            .DepthBiasClamp = 0,
            .SlopeScaledDepthBias = 0,
            .DepthClipEnable = 1,
            .ScissorEnable = @intFromBool(i % 2 == 1),
            .MultisampleEnable = 0,
            .AntialiasedLineEnable = 0,
        };
        const hr = d.vt.CreateRasterizerState(d, &rd, s);
        if (!win32.succeeded(hr) or s.* == null) {
            hlsl.fail("rasterizer state creation failed", hr);
            return false;
        }
    }
    const filters = [4]u32{ 0x15, 0x15, 0x00, 0x55 };
    const address = [4]u32{ 1, 3, 3, 1 };
    for (&samplers, 0..) |*s, i| {
        const sd = SamplerDesc{
            .Filter = filters[i],
            .AddressU = address[i],
            .AddressV = address[i],
            .AddressW = address[i],
            .MipLODBias = 0,
            .MaxAnisotropy = if (i == api.SAMPLER_ANISO_WRAP) 8 else 1,
            .ComparisonFunc = 1,
            .BorderColor = .{ 0, 0, 0, 0 },
            .MinLOD = 0,
            .MaxLOD = std.math.floatMax(f32),
        };
        const hr = d.vt.CreateSamplerState(d, &sd, s);
        if (!win32.succeeded(hr) or s.* == null) {
            hlsl.fail("sampler creation failed", hr);
            return false;
        }
    }
    return true;
}

fn fillCaps(d: *Device) void {
    caps_v = std.mem.zeroes(api.Caps);
    caps_v.backend = api.BACKEND_D3D10;
    caps_v.max_texture = 8192;
    caps_v.float_targets = 1;
    caps_v.instancing = 1;
    var dd: ?*anyopaque = null;
    if (!win32.succeeded(d.vt.unk.QueryInterface(d, &IID_IDXGIDevice, &dd))) return;
    const dxd: *DxgiDevice = @ptrCast(@alignCast(dd orelse return));
    defer win32.release(dxd);
    var ad: ?*Adapter = null;
    if (!win32.succeeded(dxd.vt.GetAdapter(dxd, &ad))) return;
    const a = ad orelse return;
    defer win32.release(a);
    var desc: AdapterDesc = undefined;
    if (!win32.succeeded(a.vt.GetDesc(a, &desc))) return;
    hlsl.utf16ToUtf8(&caps_v.adapter, &desc.Description);
    caps_v.vram_mb = std.math.cast(u32, desc.DedicatedVideoMemory / (1024 * 1024)) orelse 0xFFFFFFFF;
}

fn getCaps(out: *api.Caps) void {
    out.* = caps_v;
}

fn shutdown() void {
    var it = programs.iterator();
    while (it.next()) |p| releaseProgram(p.*);
    programs = .{};
    var tt = targets.iterator();
    while (tt.next()) |t| releaseTarget(t.*);
    targets = .{};
    var xt = textures.iterator();
    while (xt.next()) |t| {
        win32.release(t.srv);
        win32.release(t.tex);
    }
    textures = .{};
    var bt = buffers.iterator();
    while (bt.next()) |b| win32.release(b.buf);
    buffers = .{};
    for (&blend_states) |*s| {
        rel(s.*);
        s.* = null;
    }
    for (&depth_states) |*s| {
        rel(s.*);
        s.* = null;
    }
    for (&raster_states) |*s| {
        rel(s.*);
        s.* = null;
    }
    for (&samplers) |*s| {
        rel(s.*);
        s.* = null;
    }
    rel(vs_cb);
    rel(ps_cb);
    vs_cb = null;
    ps_cb = null;
    releaseBackbuffer();
    if (dev) |d| {
        d.vt.OMSetRenderTargets(d, 0, null, null);
        d.vt.PSSetShaderResources(d, 0, api.MAX_TEXTURE_SLOTS, &@as([api.MAX_TEXTURE_SLOTS]?*Srv, @splat(null)));
    }
    rel(swap);
    rel(dev);
    swap = null;
    dev = null;
    resetCache();
}

fn resetCache() void {
    cur_blend = NONE;
    cur_depth = NONE;
    cur_cull = api.CULL_BACK;
    cur_scissor = false;
    cur_raster = NONE;
    cur_program = 0;
    cur_vs = null;
    cur_ps = null;
    cur_il = null;
    cur_vb = null;
    cur_vb_stride = 0;
    cur_inst = null;
    cur_inst_offset = 0;
    cur_ib = null;
    cur_ib_format = 0;
    slot_srv = @splat(null);
    slot_sampler = @splat(NONE);
    vc_dirty = true;
    pc_dirty = true;
}

fn resize(w: u32, h: u32) void {
    const d = dev orelse return;
    const sc = swap orelse return;
    if (w == 0 or h == 0 or (w == bb_w and h == bb_h and bb_rtv != null)) return;
    d.vt.OMSetRenderTargets(d, 0, null, null);
    releaseBackbuffer();
    const hr = sc.vt.ResizeBuffers(sc, 0, w, h, 0, 0);
    if (!win32.succeeded(hr)) {
        hlsl.fail("swap chain resize failed", hr);
        return;
    }
    bb_w = w;
    bb_h = h;
    _ = createBackbuffer();
}

fn frameBegin() i32 {
    return if (dev != null) api.OK else api.ERR_FAILED;
}

fn frameEnd(vsync: u32) i32 {
    const sc = swap orelse return api.ERR_FAILED;
    const hr = sc.vt.Present(sc, @intFromBool(vsync != 0), 0);
    if (hr == ERR_REMOVED or hr == ERR_HUNG or hr == ERR_RESET) {
        hlsl.fail("Direct3D 10 device lost", hr);
        return api.ERR_DEVICE_LOST;
    }
    if (!win32.succeeded(hr)) {
        hlsl.fail("present failed", hr);
        return api.ERR_FAILED;
    }
    return api.OK;
}

fn bufferCreate(kind: u32, size: u32, data: ?[*]const u8, dynamic: u32) u32 {
    const d = dev orelse return 0;
    if (kind > api.BUF_INDEX32 or size == 0) {
        backend.setError("invalid buffer kind or size");
        return 0;
    }
    const is_dynamic = dynamic != 0;
    if (!is_dynamic and data == null) {
        backend.setError("static buffer needs initial data");
        return 0;
    }
    const bd = BufferDesc{
        .ByteWidth = size,
        .Usage = if (is_dynamic) USAGE_DYNAMIC else USAGE_IMMUTABLE,
        .BindFlags = if (kind == api.BUF_VERTEX) BIND_VERTEX else BIND_INDEX,
        .CPUAccessFlags = if (is_dynamic) CPU_WRITE else 0,
        .MiscFlags = 0,
    };
    var init_data: SubresourceData = undefined;
    var init_ptr: ?*const SubresourceData = null;
    if (data) |p| {
        init_data = .{ .pSysMem = p, .SysMemPitch = 0, .SysMemSlicePitch = 0 };
        init_ptr = &init_data;
    }
    var buf: ?*Buffer = null;
    const hr = d.vt.CreateBuffer(d, &bd, init_ptr, &buf);
    const b = buf orelse {
        hlsl.fail("buffer creation failed", hr);
        return 0;
    };
    if (!win32.succeeded(hr)) {
        win32.release(b);
        hlsl.fail("buffer creation failed", hr);
        return 0;
    }
    const handle = buffers.add(.{ .buf = b, .kind = kind, .size = size, .dynamic = is_dynamic });
    if (handle == 0) {
        win32.release(b);
        backend.setError("too many buffers");
    }
    return handle;
}

fn bufferUpdate(h: u32, offset: u32, size: u32, data: [*]const u8) void {
    const b = buffers.get(h) orelse return;
    if (!b.dynamic) {
        backend.setError("buffer_update on a static buffer");
        return;
    }
    if (size == 0 or @as(u64, offset) + size > b.size) {
        backend.setError("buffer_update out of range");
        return;
    }
    var mapped: ?*anyopaque = null;
    const hr = b.buf.vt.Map(b.buf, if (offset == 0) MAP_DISCARD else MAP_NO_OVERWRITE, 0, &mapped);
    const m = mapped orelse {
        hlsl.fail("buffer map failed", hr);
        return;
    };
    const dst: [*]u8 = @ptrCast(m);
    @memcpy(dst[offset .. offset + size], data[0..size]);
    b.buf.vt.Unmap(b.buf);
}

fn bufferDestroy(h: u32) void {
    const b = buffers.remove(h) orelse return;
    if (cur_vb == b.buf) cur_vb = null;
    if (cur_inst == b.buf) cur_inst = null;
    if (cur_ib == b.buf) cur_ib = null;
    win32.release(b.buf);
}

fn dxgiFormat(format: u32) u32 {
    return switch (format) {
        api.FMT_RGBA8 => FMT_RGBA8,
        api.FMT_R8 => FMT_R8,
        api.FMT_RGBA16F => FMT_RGBA16F,
        api.FMT_R32F => FMT_R32F,
        else => 0,
    };
}

fn textureCreate(w: u32, h: u32, format: u32, mips: u32, data: ?[*]const u8) u32 {
    const d = dev orelse return 0;
    const fmt = dxgiFormat(format);
    const bpp = hlsl.bytesPerTexel(format);
    if (fmt == 0 or w == 0 or h == 0 or w > 8192 or h > 8192) {
        backend.setError("invalid texture size or format");
        return 0;
    }
    const levels = @max(mips, 1);
    if (levels > hlsl.mipLevelsFor(w, h)) {
        backend.setError("too many mip levels");
        return 0;
    }
    const td = Texture2DDesc{
        .Width = w,
        .Height = h,
        .MipLevels = levels,
        .ArraySize = 1,
        .Format = fmt,
        .SampleDesc = .{ .Count = 1, .Quality = 0 },
        .Usage = USAGE_DEFAULT,
        .BindFlags = BIND_SRV,
        .CPUAccessFlags = 0,
        .MiscFlags = 0,
    };
    var subs: [16]SubresourceData = undefined;
    var subs_ptr: ?[*]const SubresourceData = null;
    if (data) |p| {
        var off: usize = 0;
        var i: u5 = 0;
        while (i < levels) : (i += 1) {
            const lw = @max(w >> i, 1);
            const lh = @max(h >> i, 1);
            subs[i] = .{ .pSysMem = p + off, .SysMemPitch = lw * bpp, .SysMemSlicePitch = lw * bpp * lh };
            off += @as(usize, lw) * bpp * lh;
        }
        subs_ptr = &subs;
    }
    var tex: ?*Texture2D = null;
    var hr = d.vt.CreateTexture2D(d, &td, subs_ptr, &tex);
    const t = tex orelse {
        hlsl.fail("texture creation failed", hr);
        return 0;
    };
    var srv: ?*Srv = null;
    hr = d.vt.CreateShaderResourceView(d, t, null, &srv);
    const s = srv orelse {
        win32.release(t);
        hlsl.fail("texture view creation failed", hr);
        return 0;
    };
    const handle = textures.add(.{ .tex = t, .srv = s, .w = w, .h = h, .format = format, .owned_by_target = false });
    if (handle == 0) {
        win32.release(s);
        win32.release(t);
        backend.setError("too many textures");
    }
    return handle;
}

fn textureUpdate(h: u32, x: u32, y: u32, w: u32, hh: u32, data: [*]const u8) void {
    const d = dev orelse return;
    const t = textures.get(h) orelse return;
    if (w == 0 or hh == 0 or @as(u64, x) + w > t.w or @as(u64, y) + hh > t.h) {
        backend.setError("texture_update out of range");
        return;
    }
    const box = Box{ .left = x, .top = y, .front = 0, .right = x + w, .bottom = y + hh, .back = 1 };
    d.vt.UpdateSubresource(d, t.tex, 0, &box, data, w * hlsl.bytesPerTexel(t.format), 0);
}

fn unbindSrv(srv: *Srv) void {
    const d = dev orelse return;
    for (&slot_srv, 0..) |*s, i| {
        if (s.* == srv) {
            d.vt.PSSetShaderResources(d, @truncate(i), 1, &[1]?*Srv{null});
            s.* = null;
        }
    }
}

fn textureDestroy(h: u32) void {
    const t = textures.get(h) orelse return;
    if (t.owned_by_target) return;
    const v = textures.remove(h) orelse return;
    unbindSrv(v.srv);
    win32.release(v.srv);
    win32.release(v.tex);
}

fn targetCreate(w: u32, h: u32, format: u32, depth: u32) u32 {
    const d = dev orelse return 0;
    const fmt = dxgiFormat(format);
    if (fmt == 0 or w == 0 or h == 0 or w > 8192 or h > 8192) {
        backend.setError("invalid target size or format");
        return 0;
    }
    const td = Texture2DDesc{
        .Width = w,
        .Height = h,
        .MipLevels = 1,
        .ArraySize = 1,
        .Format = fmt,
        .SampleDesc = .{ .Count = 1, .Quality = 0 },
        .Usage = USAGE_DEFAULT,
        .BindFlags = BIND_SRV | BIND_RTV,
        .CPUAccessFlags = 0,
        .MiscFlags = 0,
    };
    var tex: ?*Texture2D = null;
    var hr = d.vt.CreateTexture2D(d, &td, null, &tex);
    const t = tex orelse {
        hlsl.fail("target creation failed", hr);
        return 0;
    };
    var srv: ?*Srv = null;
    var rtv: ?*Rtv = null;
    hr = d.vt.CreateShaderResourceView(d, t, null, &srv);
    if (srv != null) hr = d.vt.CreateRenderTargetView(d, t, null, &rtv);
    var dtex: ?*Texture2D = null;
    var dsv: ?*Dsv = null;
    const depth_ok = depth == 0 or createDepth(d, w, h, &dtex, &dsv);
    if (srv == null or rtv == null or !depth_ok) {
        rel(srv);
        rel(rtv);
        win32.release(t);
        if (depth_ok) hlsl.fail("target view creation failed", hr);
        return 0;
    }
    const s = srv orelse return 0;
    const r = rtv orelse return 0;
    const th = textures.add(.{ .tex = t, .srv = s, .w = w, .h = h, .format = format, .owned_by_target = true });
    const handle = if (th != 0) targets.add(.{ .tex = th, .color = t, .rtv = r, .depth = dtex, .dsv = dsv, .w = w, .h = h }) else 0;
    if (handle == 0) {
        _ = textures.remove(th);
        win32.release(s);
        win32.release(r);
        win32.release(t);
        rel(dsv);
        rel(dtex);
        backend.setError("too many targets");
    }
    return handle;
}

fn targetTexture(t: u32) u32 {
    const tg = targets.get(t) orelse return 0;
    return tg.tex;
}

fn releaseTarget(t: Target) void {
    if (textures.remove(t.tex)) |tex| {
        unbindSrv(tex.srv);
        win32.release(tex.srv);
    }
    win32.release(t.rtv);
    win32.release(t.color);
    rel(t.dsv);
    rel(t.depth);
}

fn targetDestroy(t: u32) void {
    const tg = targets.remove(t) orelse return;
    releaseTarget(tg);
}

fn programCreate(layout: u32, vs: [*]const u8, vs_len: u32, ps: [*]const u8, ps_len: u32) u32 {
    const d = dev orelse return 0;
    if (layout > api.LAYOUT_UI) {
        backend.setError("invalid vertex layout");
        return 0;
    }
    const vbc = hlsl.compile(vs, vs_len, .vs, .sm4) orelse return 0;
    defer vbc.release();
    const pbc = hlsl.compile(ps, ps_len, .ps, .sm4) orelse return 0;
    defer pbc.release();
    var v: ?*VertexShader = null;
    var p: ?*PixelShader = null;
    var il: ?*InputLayout = null;
    var hr = d.vt.CreateVertexShader(d, vbc.ptr, vbc.len, &v);
    if (v != null) hr = d.vt.CreatePixelShader(d, pbc.ptr, pbc.len, &p);
    if (p != null) {
        const elems = layoutElems(layout);
        hr = d.vt.CreateInputLayout(d, elems.ptr, @truncate(elems.len), vbc.ptr, vbc.len, &il);
    }
    if (v == null or p == null or il == null) {
        rel(v);
        rel(p);
        rel(il);
        hlsl.fail("shader object creation failed", hr);
        return 0;
    }
    const prog = Program{ .vs = v orelse return 0, .ps = p orelse return 0, .layout = il orelse return 0, .kind = layout };
    const handle = programs.add(prog);
    if (handle == 0) {
        releaseProgram(prog);
        backend.setError("too many programs");
    }
    return handle;
}

fn releaseProgram(p: Program) void {
    win32.release(p.vs);
    win32.release(p.ps);
    win32.release(p.layout);
}

fn programDestroy(h: u32) void {
    const p = programs.remove(h) orelse return;
    if (cur_program == h) cur_program = 0;
    if (cur_vs == p.vs) cur_vs = null;
    if (cur_ps == p.ps) cur_ps = null;
    if (cur_il == p.layout) cur_il = null;
    releaseProgram(p);
}

fn applyRaster() void {
    const d = dev orelse return;
    const idx = cur_cull * 2 + @intFromBool(cur_scissor);
    if (idx == cur_raster or idx >= raster_states.len) return;
    d.vt.RSSetState(d, raster_states[idx]);
    cur_raster = idx;
}

fn setViewport(x: i32, y: i32, w: u32, h: u32) void {
    const d = dev orelse return;
    const vp = [1]Viewport{.{ .TopLeftX = x, .TopLeftY = y, .Width = w, .Height = h, .MinDepth = 0, .MaxDepth = 1 }};
    d.vt.RSSetViewports(d, 1, &vp);
}

fn beginPass(target: u32, clear: u32, rgba: *const [4]f32, depth: f32) void {
    const d = dev orelse return;
    var rtv: *Rtv = undefined;
    var dsv: ?*Dsv = null;
    if (target == 0) {
        rtv = bb_rtv orelse return;
        dsv = bb_dsv;
        cur_w = bb_w;
        cur_h = bb_h;
    } else {
        const t = targets.get(target) orelse return;
        if (textures.get(t.tex)) |tex| unbindSrv(tex.srv);
        rtv = t.rtv;
        dsv = t.dsv;
        cur_w = t.w;
        cur_h = t.h;
    }
    d.vt.OMSetRenderTargets(d, 1, &[1]?*Rtv{rtv}, dsv);
    setViewport(0, 0, cur_w, cur_h);
    cur_scissor = false;
    applyRaster();
    if (clear & api.CLEAR_COLOR != 0) d.vt.ClearRenderTargetView(d, rtv, rgba);
    if (clear & api.CLEAR_DEPTH != 0) {
        if (dsv) |ds| d.vt.ClearDepthStencilView(d, ds, CLEAR_DEPTH | CLEAR_STENCIL, depth, 0);
    }
}

fn viewport(x: i32, y: i32, w: u32, h: u32) void {
    setViewport(x, y, w, h);
}

fn scissor(x: i32, y: i32, w: u32, h: u32) void {
    const d = dev orelse return;
    if (w == 0 or h == 0) {
        cur_scissor = false;
        applyRaster();
        return;
    }
    const r = [1]win32.RECT{.{ .left = x, .top = y, .right = hlsl.clampI32(@as(i64, x) + w), .bottom = hlsl.clampI32(@as(i64, y) + h) }};
    d.vt.RSSetScissorRects(d, 1, &r);
    cur_scissor = true;
    applyRaster();
}

fn bindProgram(h: u32) void {
    const d = dev orelse return;
    const p = programs.get(h) orelse return;
    cur_program = h;
    if (cur_vs != p.vs) {
        d.vt.VSSetShader(d, p.vs);
        cur_vs = p.vs;
    }
    if (cur_ps != p.ps) {
        d.vt.PSSetShader(d, p.ps);
        cur_ps = p.ps;
    }
    if (cur_il != p.layout) {
        d.vt.IASetInputLayout(d, p.layout);
        cur_il = p.layout;
    }
}

fn constants(stage: u32, first: u32, count: u32, data: [*]const f32) void {
    const max: u32 = if (stage == api.STAGE_VS) api.MAX_VS_CONSTS else api.MAX_PS_CONSTS;
    if (stage > api.STAGE_PS or first >= max or count == 0) return;
    const n = @min(count, max - first);
    const lo: usize = @as(usize, first) * 4;
    const hi: usize = lo + @as(usize, n) * 4;
    const dst: []f32 = if (stage == api.STAGE_VS) vc[lo..hi] else pc[lo..hi];
    const src = data[0 .. hi - lo];
    if (std.mem.eql(f32, dst, src)) return;
    @memcpy(dst, src);
    if (stage == api.STAGE_VS) {
        vc_dirty = true;
        vc_high = @max(vc_high, first + n);
    } else {
        pc_dirty = true;
        pc_high = @max(pc_high, first + n);
    }
}

fn upload(cb: ?*Buffer, src: []const f32) void {
    const b = cb orelse return;
    var mapped: ?*anyopaque = null;
    _ = b.vt.Map(b, MAP_DISCARD, 0, &mapped);
    const m = mapped orelse return;
    const dst: [*]f32 = @ptrCast(@alignCast(m));
    @memcpy(dst[0..src.len], src);
    b.vt.Unmap(b);
}

fn flushConstants() void {
    if (vc_dirty) {
        upload(vs_cb, vc[0 .. @as(usize, vc_high) * 4]);
        vc_dirty = false;
    }
    if (pc_dirty) {
        upload(ps_cb, pc[0 .. @as(usize, pc_high) * 4]);
        pc_dirty = false;
    }
}

fn bindTexture(slot: u32, tex: u32, sampler: u32) void {
    const d = dev orelse return;
    if (slot >= api.MAX_TEXTURE_SLOTS) return;
    const srv: ?*Srv = if (textures.get(tex)) |t| t.srv else null;
    if (slot_srv[slot] != srv) {
        d.vt.PSSetShaderResources(d, slot, 1, &[1]?*Srv{srv});
        slot_srv[slot] = srv;
    }
    const s = if (sampler < samplers.len) sampler else api.SAMPLER_LINEAR_WRAP;
    if (slot_sampler[slot] != s) {
        d.vt.PSSetSamplers(d, slot, 1, &[1]?*Sampler{samplers[s]});
        slot_sampler[slot] = s;
    }
}

fn renderState(blend: u32, depth: u32, cull: u32) void {
    const d = dev orelse return;
    const b = if (blend < blend_states.len) blend else api.BLEND_OPAQUE;
    const z = if (depth < depth_states.len) depth else api.DEPTH_WRITE;
    if (b != cur_blend) {
        d.vt.OMSetBlendState(d, blend_states[b], &.{ 0, 0, 0, 0 }, 0xFFFFFFFF);
        cur_blend = b;
    }
    if (z != cur_depth) {
        d.vt.OMSetDepthStencilState(d, depth_states[z], 0);
        cur_depth = z;
    }
    cur_cull = if (cull <= api.CULL_FRONT) cull else api.CULL_BACK;
    applyRaster();
}

fn draw(dr: *const api.Draw) void {
    const d = dev orelse return;
    const p = programs.get(cur_program) orelse return;
    const vb = buffers.get(dr.vertex_buffer) orelse return;
    const ib = buffers.get(dr.index_buffer) orelse return;
    if (vb.kind != api.BUF_VERTEX or ib.kind == api.BUF_VERTEX or dr.index_count == 0) return;
    const isize_: u64 = if (ib.kind == api.BUF_INDEX32) 4 else 2;
    if ((@as(u64, dr.first_index) + dr.index_count) * isize_ > ib.size) return;
    const instanced = p.kind == api.LAYOUT_STATIC_INST;
    var inst: ?*Buf = null;
    if (instanced) {
        const ibuf = buffers.get(dr.instance_buffer) orelse return;
        if (dr.instance_count == 0 or ibuf.kind != api.BUF_VERTEX) return;
        if (@as(u64, dr.instance_offset) + @as(u64, dr.instance_count) * INSTANCE_STRIDE > ibuf.size) return;
        inst = ibuf;
    }
    flushConstants();
    const stride = strides[p.kind];
    if (cur_vb != vb.buf or cur_vb_stride != stride) {
        d.vt.IASetVertexBuffers(d, 0, 1, &[1]?*Buffer{vb.buf}, &[1]u32{stride}, &[1]u32{0});
        cur_vb = vb.buf;
        cur_vb_stride = stride;
    }
    const fmt: u32 = if (ib.kind == api.BUF_INDEX32) FMT_R32U else FMT_R16U;
    if (cur_ib != ib.buf or cur_ib_format != fmt) {
        d.vt.IASetIndexBuffer(d, ib.buf, fmt, 0);
        cur_ib = ib.buf;
        cur_ib_format = fmt;
    }
    if (inst) |ibuf| {
        if (cur_inst != ibuf.buf or cur_inst_offset != dr.instance_offset) {
            d.vt.IASetVertexBuffers(d, 1, 1, &[1]?*Buffer{ibuf.buf}, &[1]u32{INSTANCE_STRIDE}, &[1]u32{dr.instance_offset});
            cur_inst = ibuf.buf;
            cur_inst_offset = dr.instance_offset;
        }
        d.vt.DrawIndexedInstanced(d, dr.index_count, dr.instance_count, dr.first_index, dr.base_vertex, 0);
    } else {
        d.vt.DrawIndexed(d, dr.index_count, dr.first_index, dr.base_vertex);
    }
}

fn screenshot(out: ?[*]u8, cap: u32, w: *u32, h: *u32) i32 {
    const d = dev orelse return api.ERR_FAILED;
    const sc = swap orelse return api.ERR_FAILED;
    w.* = bb_w;
    h.* = bb_h;
    const need: u64 = @as(u64, bb_w) * bb_h * 4;
    const dst = out orelse return api.ERR_BAD_ARG;
    if (cap < need) return api.ERR_BAD_ARG;
    var bb: ?*anyopaque = null;
    var hr = sc.vt.GetBuffer(sc, 0, &IID_ID3D10Texture2D, &bb);
    const b: *Texture2D = @ptrCast(@alignCast(bb orelse {
        hlsl.fail("swap chain buffer unavailable", hr);
        return api.ERR_FAILED;
    }));
    defer win32.release(b);
    const td = Texture2DDesc{
        .Width = bb_w,
        .Height = bb_h,
        .MipLevels = 1,
        .ArraySize = 1,
        .Format = FMT_RGBA8,
        .SampleDesc = .{ .Count = 1, .Quality = 0 },
        .Usage = USAGE_STAGING,
        .BindFlags = 0,
        .CPUAccessFlags = CPU_READ,
        .MiscFlags = 0,
    };
    var staging: ?*Texture2D = null;
    hr = d.vt.CreateTexture2D(d, &td, null, &staging);
    const st = staging orelse {
        hlsl.fail("staging texture creation failed", hr);
        return api.ERR_FAILED;
    };
    defer win32.release(st);
    d.vt.CopyResource(d, st, b);
    var mapped: MappedTexture2D = .{ .pData = null, .RowPitch = 0 };
    hr = st.vt.Map(st, 0, MAP_READ, 0, &mapped);
    const src: [*]const u8 = @ptrCast(mapped.pData orelse {
        hlsl.fail("staging map failed", hr);
        return api.ERR_FAILED;
    });
    const row: usize = @as(usize, bb_w) * 4;
    var y: usize = 0;
    while (y < bb_h) : (y += 1) {
        const s = src + y * mapped.RowPitch;
        const o = dst + y * row;
        @memcpy(o[0..row], s[0..row]);
        var x: usize = 3;
        while (x < row) : (x += 4) o[x] = 255;
    }
    st.vt.Unmap(st, 0);
    return api.OK;
}
