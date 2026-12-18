const std = @import("std");
const api = @import("../api.zig");
const win32 = @import("../win32.zig");
const backend = @import("backend.zig");
const hlsl = @import("d3dcompile.zig");

const HRESULT = win32.HRESULT;
const Slot = ?*const anyopaque;

const Opaque = extern struct { vt: *const win32.IUnknownVtbl };
const VertexShader = Opaque;
const PixelShader = Opaque;
const VertexDecl = Opaque;

const D3D = extern struct { vt: *const D3DVtbl };
const D3DVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    RegisterSoftwareDevice: Slot,
    GetAdapterCount: Slot,
    GetAdapterIdentifier: *const fn (*D3D, u32, u32, *AdapterIdentifier) callconv(.winapi) HRESULT,
    GetAdapterModeCount: Slot,
    EnumAdapterModes: Slot,
    GetAdapterDisplayMode: Slot,
    CheckDeviceType: Slot,
    CheckDeviceFormat: *const fn (*D3D, u32, u32, u32, u32, u32, u32) callconv(.winapi) HRESULT,
    CheckDeviceMultiSampleType: Slot,
    CheckDepthStencilMatch: Slot,
    CheckDeviceFormatConversion: Slot,
    GetDeviceCaps: *const fn (*D3D, u32, u32, *Caps9) callconv(.winapi) HRESULT,
    GetAdapterMonitor: Slot,
    CreateDevice: Slot,
    GetAdapterModeCountEx: Slot,
    EnumAdapterModesEx: Slot,
    GetAdapterDisplayModeEx: Slot,
    CreateDeviceEx: *const fn (*D3D, u32, u32, win32.HWND, u32, *PresentParameters, ?*anyopaque, *?*Device) callconv(.winapi) HRESULT,
};

const Device = extern struct { vt: *const DeviceVtbl };
const DeviceVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    TestCooperativeLevel: Slot,
    GetAvailableTextureMem: *const fn (*Device) callconv(.winapi) u32,
    EvictManagedResources: Slot,
    GetDirect3D: Slot,
    GetDeviceCaps: *const fn (*Device, *Caps9) callconv(.winapi) HRESULT,
    misc_8_17: [10]Slot,
    GetBackBuffer: *const fn (*Device, u32, u32, u32, *?*Surface) callconv(.winapi) HRESULT,
    misc_19_22: [4]Slot,
    CreateTexture: *const fn (*Device, u32, u32, u32, u32, u32, u32, *?*Texture, ?*anyopaque) callconv(.winapi) HRESULT,
    CreateVolumeTexture: Slot,
    CreateCubeTexture: Slot,
    CreateVertexBuffer: *const fn (*Device, u32, u32, u32, u32, *?*Buf9, ?*anyopaque) callconv(.winapi) HRESULT,
    CreateIndexBuffer: *const fn (*Device, u32, u32, u32, u32, *?*Buf9, ?*anyopaque) callconv(.winapi) HRESULT,
    CreateRenderTarget: Slot,
    CreateDepthStencilSurface: *const fn (*Device, u32, u32, u32, u32, u32, win32.BOOL, *?*Surface, ?*anyopaque) callconv(.winapi) HRESULT,
    UpdateSurface: *const fn (*Device, *Surface, ?*const win32.RECT, *Surface, ?*const win32.POINT) callconv(.winapi) HRESULT,
    UpdateTexture: *const fn (*Device, *Texture, *Texture) callconv(.winapi) HRESULT,
    GetRenderTargetData: *const fn (*Device, *Surface, *Surface) callconv(.winapi) HRESULT,
    GetFrontBufferData: Slot,
    StretchRect: Slot,
    ColorFill: Slot,
    CreateOffscreenPlainSurface: *const fn (*Device, u32, u32, u32, u32, *?*Surface, ?*anyopaque) callconv(.winapi) HRESULT,
    SetRenderTarget: *const fn (*Device, u32, ?*Surface) callconv(.winapi) HRESULT,
    GetRenderTarget: Slot,
    SetDepthStencilSurface: *const fn (*Device, ?*Surface) callconv(.winapi) HRESULT,
    GetDepthStencilSurface: *const fn (*Device, *?*Surface) callconv(.winapi) HRESULT,
    BeginScene: *const fn (*Device) callconv(.winapi) HRESULT,
    EndScene: *const fn (*Device) callconv(.winapi) HRESULT,
    Clear: *const fn (*Device, u32, ?*const anyopaque, u32, u32, f32, u32) callconv(.winapi) HRESULT,
    misc_44_46: [3]Slot,
    SetViewport: *const fn (*Device, *const Viewport9) callconv(.winapi) HRESULT,
    misc_48_56: [9]Slot,
    SetRenderState: *const fn (*Device, u32, u32) callconv(.winapi) HRESULT,
    misc_58_64: [7]Slot,
    SetTexture: *const fn (*Device, u32, ?*Texture) callconv(.winapi) HRESULT,
    misc_66_68: [3]Slot,
    SetSamplerState: *const fn (*Device, u32, u32, u32) callconv(.winapi) HRESULT,
    misc_70_74: [5]Slot,
    SetScissorRect: *const fn (*Device, *const win32.RECT) callconv(.winapi) HRESULT,
    misc_76_81: [6]Slot,
    DrawIndexedPrimitive: *const fn (*Device, u32, i32, u32, u32, u32, u32) callconv(.winapi) HRESULT,
    misc_83_85: [3]Slot,
    CreateVertexDeclaration: *const fn (*Device, [*]const VertexElement, *?*VertexDecl) callconv(.winapi) HRESULT,
    SetVertexDeclaration: *const fn (*Device, ?*VertexDecl) callconv(.winapi) HRESULT,
    misc_88_90: [3]Slot,
    CreateVertexShader: *const fn (*Device, *const anyopaque, *?*VertexShader) callconv(.winapi) HRESULT,
    SetVertexShader: *const fn (*Device, ?*VertexShader) callconv(.winapi) HRESULT,
    GetVertexShader: Slot,
    SetVertexShaderConstantF: *const fn (*Device, u32, [*]const f32, u32) callconv(.winapi) HRESULT,
    misc_95_99: [5]Slot,
    SetStreamSource: *const fn (*Device, u32, ?*Buf9, u32, u32) callconv(.winapi) HRESULT,
    GetStreamSource: Slot,
    SetStreamSourceFreq: *const fn (*Device, u32, u32) callconv(.winapi) HRESULT,
    GetStreamSourceFreq: Slot,
    SetIndices: *const fn (*Device, ?*Buf9) callconv(.winapi) HRESULT,
    GetIndices: Slot,
    CreatePixelShader: *const fn (*Device, *const anyopaque, *?*PixelShader) callconv(.winapi) HRESULT,
    SetPixelShader: *const fn (*Device, ?*PixelShader) callconv(.winapi) HRESULT,
    GetPixelShader: Slot,
    SetPixelShaderConstantF: *const fn (*Device, u32, [*]const f32, u32) callconv(.winapi) HRESULT,
    misc_110_120: [11]Slot,
    PresentEx: *const fn (*Device, ?*const win32.RECT, ?*const win32.RECT, ?win32.HWND, ?*const anyopaque, u32) callconv(.winapi) HRESULT,
    misc_122_131: [10]Slot,
    ResetEx: *const fn (*Device, *PresentParameters, ?*anyopaque) callconv(.winapi) HRESULT,
};

comptime {
    const p = @sizeOf(usize);
    if (@offsetOf(DeviceVtbl, "GetDeviceCaps") != 7 * p) @compileError("IDirect3DDevice9 vtable: GetDeviceCaps");
    if (@offsetOf(DeviceVtbl, "GetBackBuffer") != 18 * p) @compileError("IDirect3DDevice9 vtable: GetBackBuffer");
    if (@offsetOf(DeviceVtbl, "CreateTexture") != 23 * p) @compileError("IDirect3DDevice9 vtable: CreateTexture");
    if (@offsetOf(DeviceVtbl, "CreateOffscreenPlainSurface") != 36 * p) @compileError("IDirect3DDevice9 vtable: CreateOffscreenPlainSurface");
    if (@offsetOf(DeviceVtbl, "Clear") != 43 * p) @compileError("IDirect3DDevice9 vtable: Clear");
    if (@offsetOf(DeviceVtbl, "SetViewport") != 47 * p) @compileError("IDirect3DDevice9 vtable: SetViewport");
    if (@offsetOf(DeviceVtbl, "SetRenderState") != 57 * p) @compileError("IDirect3DDevice9 vtable: SetRenderState");
    if (@offsetOf(DeviceVtbl, "SetTexture") != 65 * p) @compileError("IDirect3DDevice9 vtable: SetTexture");
    if (@offsetOf(DeviceVtbl, "SetSamplerState") != 69 * p) @compileError("IDirect3DDevice9 vtable: SetSamplerState");
    if (@offsetOf(DeviceVtbl, "SetScissorRect") != 75 * p) @compileError("IDirect3DDevice9 vtable: SetScissorRect");
    if (@offsetOf(DeviceVtbl, "DrawIndexedPrimitive") != 82 * p) @compileError("IDirect3DDevice9 vtable: DrawIndexedPrimitive");
    if (@offsetOf(DeviceVtbl, "CreateVertexDeclaration") != 86 * p) @compileError("IDirect3DDevice9 vtable: CreateVertexDeclaration");
    if (@offsetOf(DeviceVtbl, "CreateVertexShader") != 91 * p) @compileError("IDirect3DDevice9 vtable: CreateVertexShader");
    if (@offsetOf(DeviceVtbl, "SetStreamSource") != 100 * p) @compileError("IDirect3DDevice9 vtable: SetStreamSource");
    if (@offsetOf(DeviceVtbl, "CreatePixelShader") != 106 * p) @compileError("IDirect3DDevice9 vtable: CreatePixelShader");
    if (@offsetOf(DeviceVtbl, "SetPixelShaderConstantF") != 109 * p) @compileError("IDirect3DDevice9 vtable: SetPixelShaderConstantF");
    if (@offsetOf(DeviceVtbl, "PresentEx") != 121 * p) @compileError("IDirect3DDevice9Ex vtable: PresentEx");
    if (@offsetOf(DeviceVtbl, "ResetEx") != 132 * p) @compileError("IDirect3DDevice9Ex vtable: ResetEx");
    if (@offsetOf(D3DVtbl, "GetDeviceCaps") != 14 * p) @compileError("IDirect3D9Ex vtable: GetDeviceCaps");
    if (@offsetOf(D3DVtbl, "CreateDeviceEx") != 20 * p) @compileError("IDirect3D9Ex vtable: CreateDeviceEx");
    if (@sizeOf(Caps9) != 304) @compileError("D3DCAPS9 size");
}

const Texture = extern struct { vt: *const TextureVtbl };
const TextureVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    resource_and_base: [15]Slot,
    GetSurfaceLevel: *const fn (*Texture, u32, *?*Surface) callconv(.winapi) HRESULT,
    LockRect: *const fn (*Texture, u32, *LockedRect, ?*const win32.RECT, u32) callconv(.winapi) HRESULT,
    UnlockRect: *const fn (*Texture, u32) callconv(.winapi) HRESULT,
};

const Surface = extern struct { vt: *const SurfaceVtbl };
const SurfaceVtbl = extern struct {
    unk: win32.IUnknownVtbl,
    resource: [10]Slot,
    LockRect: *const fn (*Surface, *LockedRect, ?*const win32.RECT, u32) callconv(.winapi) HRESULT,
    UnlockRect: *const fn (*Surface) callconv(.winapi) HRESULT,
};

const Buf9 = extern struct { vt: *const Buf9Vtbl };
const Buf9Vtbl = extern struct {
    unk: win32.IUnknownVtbl,
    resource: [8]Slot,
    Lock: *const fn (*Buf9, u32, u32, *?*anyopaque, u32) callconv(.winapi) HRESULT,
    Unlock: *const fn (*Buf9) callconv(.winapi) HRESULT,
};

const PresentParameters = extern struct {
    BackBufferWidth: u32,
    BackBufferHeight: u32,
    BackBufferFormat: u32,
    BackBufferCount: u32,
    MultiSampleType: u32,
    MultiSampleQuality: u32,
    SwapEffect: u32,
    hDeviceWindow: ?win32.HWND,
    Windowed: win32.BOOL,
    EnableAutoDepthStencil: win32.BOOL,
    AutoDepthStencilFormat: u32,
    Flags: u32,
    FullScreen_RefreshRateInHz: u32,
    PresentationInterval: u32,
};

const AdapterIdentifier = extern struct {
    Driver: [512]u8,
    Description: [512]u8,
    DeviceName: [32]u8,
    DriverVersion: i64,
    VendorId: u32,
    DeviceId: u32,
    SubSysId: u32,
    Revision: u32,
    DeviceIdentifier: win32.GUID,
    WHQLLevel: u32,
};

const Caps9 = extern struct {
    DeviceType: u32,
    AdapterOrdinal: u32,
    Caps: u32,
    Caps2: u32,
    Caps3: u32,
    PresentationIntervals: u32,
    CursorCaps: u32,
    DevCaps: u32,
    PrimitiveMiscCaps: u32,
    RasterCaps: u32,
    ZCmpCaps: u32,
    SrcBlendCaps: u32,
    DestBlendCaps: u32,
    AlphaCmpCaps: u32,
    ShadeCaps: u32,
    TextureCaps: u32,
    TextureFilterCaps: u32,
    CubeTextureFilterCaps: u32,
    VolumeTextureFilterCaps: u32,
    TextureAddressCaps: u32,
    VolumeTextureAddressCaps: u32,
    LineCaps: u32,
    MaxTextureWidth: u32,
    MaxTextureHeight: u32,
    MaxVolumeExtent: u32,
    MaxTextureRepeat: u32,
    MaxTextureAspectRatio: u32,
    MaxAnisotropy: u32,
    MaxVertexW: f32,
    GuardBandLeft: f32,
    GuardBandTop: f32,
    GuardBandRight: f32,
    GuardBandBottom: f32,
    ExtentsAdjust: f32,
    StencilCaps: u32,
    FVFCaps: u32,
    TextureOpCaps: u32,
    MaxTextureBlendStages: u32,
    MaxSimultaneousTextures: u32,
    VertexProcessingCaps: u32,
    MaxActiveLights: u32,
    MaxUserClipPlanes: u32,
    MaxVertexBlendMatrices: u32,
    MaxVertexBlendMatrixIndex: u32,
    MaxPointSize: f32,
    MaxPrimitiveCount: u32,
    MaxVertexIndex: u32,
    MaxStreams: u32,
    MaxStreamStride: u32,
    VertexShaderVersion: u32,
    MaxVertexShaderConst: u32,
    PixelShaderVersion: u32,
    PixelShader1xMaxValue: f32,
    DevCaps2: u32,
    MaxNpatchTessellationLevel: f32,
    Reserved5: u32,
    MasterAdapterOrdinal: u32,
    AdapterOrdinalInGroup: u32,
    NumberOfAdaptersInGroup: u32,
    DeclTypes: u32,
    NumSimultaneousRTs: u32,
    StretchRectFilterCaps: u32,
    VS20Caps: [4]u32,
    PS20Caps: [5]u32,
    VertexTextureFilterCaps: u32,
    MaxVShaderInstructionsExecuted: u32,
    MaxPShaderInstructionsExecuted: u32,
    MaxVertexShader30InstructionSlots: u32,
    MaxPixelShader30InstructionSlots: u32,
};

const LockedRect = extern struct { Pitch: i32, pBits: ?*anyopaque };

const Viewport9 = extern struct { X: u32, Y: u32, Width: u32, Height: u32, MinZ: f32, MaxZ: f32 };

const VertexElement = extern struct { Stream: u16, Offset: u16, Type: u8, Method: u8, Usage: u8, UsageIndex: u8 };

const CreateFn = *const fn (u32, *?*D3D) callconv(.winapi) HRESULT;

const SDK_VERSION: u32 = 32;
const ADAPTER: u32 = 0;
const HAL: u32 = 1;
const CREATE_FPU_PRESERVE: u32 = 0x2;
const CREATE_SOFTWARE_VP: u32 = 0x20;
const CREATE_HARDWARE_VP: u32 = 0x40;
const CREATE_MIXED_VP: u32 = 0x80;
const DEVCAPS_HWTNL: u32 = 0x10000;
const CAPS2_DYNAMICTEXTURES: u32 = 0x20000000;
const DTCAPS_UBYTE4N: u32 = 0x2;
const FILTERCAPS_MINFANISOTROPIC: u32 = 0x400;

const D3DFMT_A8R8G8B8: u32 = 21;
const D3DFMT_X8R8G8B8: u32 = 22;
const D3DFMT_L8: u32 = 50;
const D3DFMT_D24S8: u32 = 75;
const D3DFMT_INDEX16: u32 = 101;
const D3DFMT_INDEX32: u32 = 102;
const D3DFMT_A16B16G16R16F: u32 = 113;
const D3DFMT_R32F: u32 = 114;

const POOL_DEFAULT: u32 = 0;
const POOL_SYSTEMMEM: u32 = 2;
const USAGE_RENDERTARGET: u32 = 0x1;
const USAGE_WRITEONLY: u32 = 0x8;
const USAGE_DYNAMIC: u32 = 0x200;
const USAGE_QUERY_FILTER: u32 = 0x20000;
const RTYPE_TEXTURE: u32 = 3;
const LOCK_READONLY: u32 = 0x10;
const LOCK_NOOVERWRITE: u32 = 0x1000;
const LOCK_DISCARD: u32 = 0x2000;
const SWAPEFFECT_DISCARD: u32 = 1;
const INTERVAL_ONE: u32 = 1;
const INTERVAL_IMMEDIATE: u32 = 0x80000000;
const CLEAR_TARGET: u32 = 1;
const CLEAR_ZBUFFER: u32 = 2;
const CLEAR_STENCIL: u32 = 4;
const PT_TRIANGLELIST: u32 = 4;
const STREAMSOURCE_INDEXEDDATA: u32 = 1 << 30;
const STREAMSOURCE_INSTANCEDATA: u32 = 2 << 30;

const RS_ZENABLE: u32 = 7;
const RS_ZWRITEENABLE: u32 = 14;
const RS_ALPHATESTENABLE: u32 = 15;
const RS_SRCBLEND: u32 = 19;
const RS_DESTBLEND: u32 = 20;
const RS_CULLMODE: u32 = 22;
const RS_ZFUNC: u32 = 23;
const RS_ALPHABLENDENABLE: u32 = 27;
const RS_STENCILENABLE: u32 = 52;
const RS_LIGHTING: u32 = 137;
const RS_BLENDOP: u32 = 171;
const RS_SCISSORTESTENABLE: u32 = 174;
const RS_SEPARATEALPHABLENDENABLE: u32 = 206;

const BLEND_ONE: u32 = 2;
const BLEND_SRCALPHA: u32 = 5;
const BLEND_INVSRCALPHA: u32 = 6;
const BLENDOP_ADD: u32 = 1;
const CMP_LESSEQUAL: u32 = 4;
const CULL_NONE: u32 = 1;
const CULL_CW: u32 = 2;
const CULL_CCW: u32 = 3;

const SAMP_ADDRESSU: u32 = 1;
const SAMP_ADDRESSV: u32 = 2;
const SAMP_MAGFILTER: u32 = 5;
const SAMP_MINFILTER: u32 = 6;
const SAMP_MIPFILTER: u32 = 7;
const SAMP_MAXANISOTROPY: u32 = 10;
const TEXF_POINT: u32 = 1;
const TEXF_LINEAR: u32 = 2;
const TEXF_ANISOTROPIC: u32 = 3;
const TADDRESS_WRAP: u32 = 1;
const TADDRESS_CLAMP: u32 = 3;

const DECLTYPE_FLOAT2: u8 = 1;
const DECLTYPE_FLOAT3: u8 = 2;
const DECLTYPE_FLOAT4: u8 = 3;
const DECLTYPE_UBYTE4N: u8 = 8;
const DECLTYPE_UNUSED: u8 = 17;
const USAGE_POSITION: u8 = 0;
const USAGE_BLENDWEIGHT: u8 = 1;
const USAGE_BLENDINDICES: u8 = 2;
const USAGE_NORMAL: u8 = 3;
const USAGE_TEXCOORD: u8 = 5;
const USAGE_COLOR: u8 = 10;

const ERR_DEVICELOST = hlsl.hres(0x88760868);
const ERR_DEVICEREMOVED = hlsl.hres(0x88760870);
const ERR_DEVICEHUNG = hlsl.hres(0x88760874);

const strides = [4]u32{ 32, 32, 40, 20 };
const INSTANCE_STRIDE: u32 = 64;

fn ve(stream: u16, offset: u16, kind: u8, usage: u8, index: u8) VertexElement {
    return .{ .Stream = stream, .Offset = offset, .Type = kind, .Method = 0, .Usage = usage, .UsageIndex = index };
}

const decl_end = ve(0xFF, 0, DECLTYPE_UNUSED, 0, 0);
const static_head = [_]VertexElement{
    ve(0, 0, DECLTYPE_FLOAT3, USAGE_POSITION, 0),
    ve(0, 12, DECLTYPE_UBYTE4N, USAGE_NORMAL, 0),
    ve(0, 16, DECLTYPE_FLOAT2, USAGE_TEXCOORD, 0),
    ve(0, 24, DECLTYPE_UBYTE4N, USAGE_COLOR, 0),
    ve(0, 28, DECLTYPE_UBYTE4N, USAGE_TEXCOORD, 1),
};
const static_decl = static_head ++ [_]VertexElement{decl_end};
const inst_decl = static_head ++ [_]VertexElement{
    ve(1, 0, DECLTYPE_FLOAT4, USAGE_TEXCOORD, 4),
    ve(1, 16, DECLTYPE_FLOAT4, USAGE_TEXCOORD, 5),
    ve(1, 32, DECLTYPE_FLOAT4, USAGE_TEXCOORD, 6),
    ve(1, 48, DECLTYPE_FLOAT4, USAGE_TEXCOORD, 7),
    decl_end,
};
const skin_decl = static_head ++ [_]VertexElement{
    ve(0, 32, DECLTYPE_UBYTE4N, USAGE_BLENDINDICES, 0),
    ve(0, 36, DECLTYPE_UBYTE4N, USAGE_BLENDWEIGHT, 0),
    decl_end,
};
const ui_decl = [_]VertexElement{
    ve(0, 0, DECLTYPE_FLOAT2, USAGE_POSITION, 0),
    ve(0, 8, DECLTYPE_FLOAT2, USAGE_TEXCOORD, 0),
    ve(0, 16, DECLTYPE_UBYTE4N, USAGE_COLOR, 0),
    decl_end,
};

const Buf = struct { buf: *Buf9, kind: u32, size: u32, dynamic: bool };
const Tex = struct { tex: *Texture, w: u32, h: u32, format: u32, d3dfmt: u32, dynamic: bool, owned_by_target: bool };
const Target = struct { tex: u32, color: *Texture, surf: *Surface, depth: ?*Surface, w: u32, h: u32 };
const Program = struct { vs: *VertexShader, ps: *PixelShader, kind: u32 };

var buffers: backend.Pool(Buf, 8192) = .{};
var textures: backend.Pool(Tex, 4096) = .{};
var targets: backend.Pool(Target, 128) = .{};
var programs: backend.Pool(Program, 512) = .{};

var d3d: ?*D3D = null;
var dev: ?*Device = null;
var pp: PresentParameters = std.mem.zeroes(PresentParameters);
var bb_surf: ?*Surface = null;
var bb_depth: ?*Surface = null;
var decls: [4]?*VertexDecl = @splat(null);
var dynamic_textures = false;
var index32 = false;
var max_aniso: u32 = 1;
var lost = false;
var in_scene = false;

var vc: [api.MAX_VS_CONSTS * 4]f32 = @splat(0);
var pc: [api.MAX_PS_CONSTS * 4]f32 = @splat(0);

const NONE: u32 = 0xFFFFFFFF;
var cur_blend: u32 = NONE;
var cur_depth: u32 = NONE;
var cur_cull: u32 = NONE;
var cur_scissor = false;
var cur_program: u32 = 0;
var cur_vs: ?*VertexShader = null;
var cur_ps: ?*PixelShader = null;
var cur_decl: ?*VertexDecl = null;
var cur_vb: ?*Buf9 = null;
var cur_vb_stride: u32 = 0;
var cur_inst: ?*Buf9 = null;
var cur_inst_offset: u32 = 0;
var cur_ib: ?*Buf9 = null;
var slot_tex: [api.MAX_TEXTURE_SLOTS]?*Texture = @splat(null);
var slot_sampler: [api.MAX_TEXTURE_SLOTS]u32 = @splat(NONE);
var cur_rt: ?*Surface = null;
var cur_w: u32 = 0;
var cur_h: u32 = 0;
var caps_v: api.Caps = std.mem.zeroes(api.Caps);

fn rel(p: anytype) void {
    if (p) |o| win32.release(o);
}

pub fn init(hwnd: win32.HWND, desc: *const api.GfxDesc) ?backend.Backend {
    if (dev != null) {
        backend.setError("Direct3D 9 already initialised");
        return null;
    }
    if (!hlsl.load()) return null;
    const m = win32.LoadLibraryW(win32.utf16("d3d9.dll")) orelse {
        backend.setError("d3d9.dll could not be loaded");
        return null;
    };
    const create = win32.loadProc(CreateFn, m, "Direct3DCreate9Ex") orelse {
        backend.setError("Direct3DCreate9Ex missing (Direct3D 9Ex needs Windows Vista or later)");
        return null;
    };
    var hr = create(SDK_VERSION, &d3d);
    const d9 = d3d orelse {
        hlsl.fail("Direct3DCreate9Ex failed", hr);
        return null;
    };
    var caps: Caps9 = std.mem.zeroes(Caps9);
    hr = d9.vt.GetDeviceCaps(d9, ADAPTER, HAL, &caps);
    if (!win32.succeeded(hr)) {
        hlsl.fail("Direct3D 9 device caps unavailable", hr);
        shutdown();
        return null;
    }
    if ((caps.VertexShaderVersion & 0xFFFF) < 0x0300 or (caps.PixelShaderVersion & 0xFFFF) < 0x0300) {
        backend.setError("Direct3D 9 device lacks shader model 3.0");
        shutdown();
        return null;
    }
    if (caps.DeclTypes & DTCAPS_UBYTE4N == 0) {
        backend.setError("Direct3D 9 device lacks UBYTE4N vertex data");
        shutdown();
        return null;
    }
    var w = desc.width;
    var h = desc.height;
    if (w == 0 or h == 0) {
        var r: win32.RECT = undefined;
        if (win32.GetClientRect(hwnd, &r) != 0) {
            w = hlsl.clampU32(@as(i64, r.right) - r.left);
            h = hlsl.clampU32(@as(i64, r.bottom) - r.top);
        }
    }
    pp = .{
        .BackBufferWidth = @max(w, 1),
        .BackBufferHeight = @max(h, 1),
        .BackBufferFormat = D3DFMT_X8R8G8B8,
        .BackBufferCount = 1,
        .MultiSampleType = 0,
        .MultiSampleQuality = 0,
        .SwapEffect = SWAPEFFECT_DISCARD,
        .hDeviceWindow = hwnd,
        .Windowed = 1,
        .EnableAutoDepthStencil = 1,
        .AutoDepthStencilFormat = D3DFMT_D24S8,
        .Flags = 0,
        .FullScreen_RefreshRateInHz = 0,
        .PresentationInterval = if (desc.vsync != 0) INTERVAL_ONE else INTERVAL_IMMEDIATE,
    };
    const modes = [3]u32{ CREATE_HARDWARE_VP, CREATE_MIXED_VP, CREATE_SOFTWARE_VP };
    const first: usize = if (caps.DevCaps & DEVCAPS_HWTNL != 0) 0 else 2;
    for (modes[first..]) |vp| {
        var params = pp;
        hr = d9.vt.CreateDeviceEx(d9, ADAPTER, HAL, hwnd, vp | CREATE_FPU_PRESERVE, &params, null, &dev);
        if (win32.succeeded(hr) and dev != null) {
            pp = params;
            break;
        }
        rel(dev);
        dev = null;
    }
    const d = dev orelse {
        hlsl.fail("Direct3D 9 device creation failed", hr);
        shutdown();
        return null;
    };
    hr = d.vt.GetDeviceCaps(d, &caps);
    if (!win32.succeeded(hr)) {
        hlsl.fail("Direct3D 9 device caps unavailable", hr);
        shutdown();
        return null;
    }
    dynamic_textures = caps.Caps2 & CAPS2_DYNAMICTEXTURES != 0;
    index32 = caps.MaxVertexIndex > 0xFFFF;
    max_aniso = if (caps.TextureFilterCaps & FILTERCAPS_MINFANISOTROPIC != 0) @max(@min(caps.MaxAnisotropy, 8), 1) else 1;

    const decl_src = [4][]const VertexElement{ &static_decl, &inst_decl, &skin_decl, &ui_decl };
    for (decl_src, &decls) |src, *out| {
        hr = d.vt.CreateVertexDeclaration(d, src.ptr, out);
        if (!win32.succeeded(hr) or out.* == null) {
            hlsl.fail("vertex declaration creation failed", hr);
            shutdown();
            return null;
        }
    }
    if (!acquireBackbuffer()) {
        shutdown();
        return null;
    }
    applyDefaults();
    fillCaps(d9, d, &caps);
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

fn supports(d9: *D3D, usage: u32, rtype: u32, fmt: u32) bool {
    return d9.vt.CheckDeviceFormat(d9, ADAPTER, HAL, D3DFMT_X8R8G8B8, usage, rtype, fmt) == 0;
}

fn fillCaps(d9: *D3D, d: *Device, caps: *const Caps9) void {
    caps_v = std.mem.zeroes(api.Caps);
    caps_v.backend = api.BACKEND_D3D9;
    caps_v.max_texture = @min(caps.MaxTextureWidth, caps.MaxTextureHeight);
    caps_v.instancing = 1;
    const half = supports(d9, USAGE_RENDERTARGET, RTYPE_TEXTURE, D3DFMT_A16B16G16R16F) and supports(d9, USAGE_QUERY_FILTER, RTYPE_TEXTURE, D3DFMT_A16B16G16R16F);
    caps_v.float_targets = @intFromBool(half and supports(d9, USAGE_RENDERTARGET, RTYPE_TEXTURE, D3DFMT_R32F));
    caps_v.vram_mb = d.vt.GetAvailableTextureMem(d) / (1024 * 1024);
    var id: AdapterIdentifier = undefined;
    if (!win32.succeeded(d9.vt.GetAdapterIdentifier(d9, ADAPTER, 0, &id))) return;
    var wide: [512]u16 = undefined;
    const n = MultiByteToWideChar(0, 0, &id.Description, -1, &wide, wide.len);
    if (n <= 0) return;
    hlsl.utf16ToUtf8(&caps_v.adapter, &wide);
}

extern "kernel32" fn MultiByteToWideChar(cp: u32, flags: u32, src: [*]const u8, len: i32, dst: [*]u16, cap: i32) callconv(.winapi) i32;

fn getCaps(out: *api.Caps) void {
    out.* = caps_v;
}

fn acquireBackbuffer() bool {
    const d = dev orelse return false;
    var hr = d.vt.GetBackBuffer(d, 0, 0, 0, &bb_surf);
    if (!win32.succeeded(hr) or bb_surf == null) {
        bb_surf = null;
        hlsl.fail("back buffer unavailable", hr);
        return false;
    }
    hr = d.vt.GetDepthStencilSurface(d, &bb_depth);
    if (!win32.succeeded(hr)) bb_depth = null;
    return true;
}

fn applyDefaults() void {
    const d = dev orelse return;
    _ = d.vt.SetRenderState(d, RS_LIGHTING, 0);
    _ = d.vt.SetRenderState(d, RS_ALPHATESTENABLE, 0);
    _ = d.vt.SetRenderState(d, RS_STENCILENABLE, 0);
    _ = d.vt.SetRenderState(d, RS_SEPARATEALPHABLENDENABLE, 0);
    _ = d.vt.SetRenderState(d, RS_BLENDOP, BLENDOP_ADD);
    _ = d.vt.SetRenderState(d, RS_ZFUNC, CMP_LESSEQUAL);
    _ = d.vt.SetRenderState(d, RS_SCISSORTESTENABLE, 0);
    _ = d.vt.SetVertexShaderConstantF(d, 0, &vc, api.MAX_VS_CONSTS);
    _ = d.vt.SetPixelShaderConstantF(d, 0, &pc, api.MAX_PS_CONSTS);
    cur_blend = NONE;
    cur_depth = NONE;
    cur_cull = NONE;
    cur_scissor = false;
    cur_program = 0;
    cur_vs = null;
    cur_ps = null;
    cur_decl = null;
    cur_vb = null;
    cur_vb_stride = 0;
    cur_inst = null;
    cur_inst_offset = 0;
    cur_ib = null;
    slot_tex = @splat(null);
    slot_sampler = @splat(NONE);
    renderState(api.BLEND_OPAQUE, api.DEPTH_WRITE, api.CULL_BACK);
}

fn shutdown() void {
    if (dev) |d| {
        if (in_scene) _ = d.vt.EndScene(d);
        var i: u32 = 0;
        while (i < api.MAX_TEXTURE_SLOTS) : (i += 1) _ = d.vt.SetTexture(d, i, null);
        _ = d.vt.SetStreamSource(d, 0, null, 0, 0);
        _ = d.vt.SetStreamSource(d, 1, null, 0, 0);
        _ = d.vt.SetIndices(d, null);
        _ = d.vt.SetVertexShader(d, null);
        _ = d.vt.SetPixelShader(d, null);
        _ = d.vt.SetVertexDeclaration(d, null);
        if (bb_surf) |s| _ = d.vt.SetRenderTarget(d, 0, s);
        _ = d.vt.SetDepthStencilSurface(d, bb_depth);
    }
    cur_rt = null;
    in_scene = false;
    var it = programs.iterator();
    while (it.next()) |p| releaseProgram(p.*);
    programs = .{};
    var tt = targets.iterator();
    while (tt.next()) |t| releaseTarget(t.*);
    targets = .{};
    var xt = textures.iterator();
    while (xt.next()) |t| win32.release(t.tex);
    textures = .{};
    var bt = buffers.iterator();
    while (bt.next()) |b| win32.release(b.buf);
    buffers = .{};
    for (&decls) |*dc| {
        rel(dc.*);
        dc.* = null;
    }
    rel(bb_surf);
    rel(bb_depth);
    bb_surf = null;
    bb_depth = null;
    rel(dev);
    rel(d3d);
    dev = null;
    d3d = null;
    lost = false;
}

fn reset(w: u32, h: u32, interval: u32) void {
    const d = dev orelse return;
    if (in_scene) _ = d.vt.EndScene(d);
    in_scene = false;
    rel(bb_surf);
    rel(bb_depth);
    bb_surf = null;
    bb_depth = null;
    var params = pp;
    params.BackBufferWidth = w;
    params.BackBufferHeight = h;
    params.PresentationInterval = interval;
    const hr = d.vt.ResetEx(d, &params, null);
    if (win32.succeeded(hr)) {
        pp = params;
    } else if (hr == ERR_DEVICEREMOVED or hr == ERR_DEVICEHUNG) {
        lost = true;
        hlsl.fail("Direct3D 9 device lost during reset", hr);
        return;
    } else {
        hlsl.fail("Direct3D 9 reset failed", hr);
    }
    _ = acquireBackbuffer();
    cur_rt = bb_surf;
    applyDefaults();
}

fn resize(w: u32, h: u32) void {
    if (dev == null or w == 0 or h == 0) return;
    if (w == pp.BackBufferWidth and h == pp.BackBufferHeight and bb_surf != null) return;
    reset(w, h, pp.PresentationInterval);
}

fn frameBegin() i32 {
    const d = dev orelse return api.ERR_FAILED;
    if (lost) return api.ERR_DEVICE_LOST;
    if (!in_scene) {
        const hr = d.vt.BeginScene(d);
        if (!win32.succeeded(hr)) {
            hlsl.fail("BeginScene failed", hr);
            return api.ERR_FAILED;
        }
        in_scene = true;
    }
    return api.OK;
}

fn frameEnd(vsync: u32) i32 {
    const d = dev orelse return api.ERR_FAILED;
    if (lost) return api.ERR_DEVICE_LOST;
    if (in_scene) _ = d.vt.EndScene(d);
    in_scene = false;
    const interval = if (vsync != 0) INTERVAL_ONE else INTERVAL_IMMEDIATE;
    if (interval != pp.PresentationInterval) {
        reset(pp.BackBufferWidth, pp.BackBufferHeight, interval);
        if (lost) return api.ERR_DEVICE_LOST;
    }
    const hr = d.vt.PresentEx(d, null, null, null, null, 0);
    if (hr == ERR_DEVICEREMOVED or hr == ERR_DEVICEHUNG or hr == ERR_DEVICELOST) {
        lost = true;
        hlsl.fail("Direct3D 9 device lost", hr);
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
    if (kind == api.BUF_INDEX32 and !index32) {
        backend.setError("32-bit indices unsupported by this Direct3D 9 device");
        return 0;
    }
    const is_dynamic = dynamic != 0;
    if (!is_dynamic and data == null) {
        backend.setError("static buffer needs initial data");
        return 0;
    }
    const usage: u32 = if (is_dynamic) USAGE_DYNAMIC | USAGE_WRITEONLY else USAGE_WRITEONLY;
    var buf: ?*Buf9 = null;
    const hr = if (kind == api.BUF_VERTEX)
        d.vt.CreateVertexBuffer(d, size, usage, 0, POOL_DEFAULT, &buf, null)
    else
        d.vt.CreateIndexBuffer(d, size, usage, if (kind == api.BUF_INDEX32) D3DFMT_INDEX32 else D3DFMT_INDEX16, POOL_DEFAULT, &buf, null);
    const b = buf orelse {
        hlsl.fail("buffer creation failed", hr);
        return 0;
    };
    if (data) |src| {
        if (!fill(b, 0, size, src, if (is_dynamic) LOCK_DISCARD else 0)) {
            win32.release(b);
            return 0;
        }
    }
    const handle = buffers.add(.{ .buf = b, .kind = kind, .size = size, .dynamic = is_dynamic });
    if (handle == 0) {
        win32.release(b);
        backend.setError("too many buffers");
    }
    return handle;
}

fn fill(b: *Buf9, offset: u32, size: u32, src: [*]const u8, flags: u32) bool {
    var p: ?*anyopaque = null;
    const hr = b.vt.Lock(b, offset, size, &p, flags);
    const m = p orelse {
        hlsl.fail("buffer lock failed", hr);
        return false;
    };
    const dst: [*]u8 = @ptrCast(m);
    @memcpy(dst[0..size], src[0..size]);
    _ = b.vt.Unlock(b);
    return true;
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
    _ = fill(b.buf, offset, size, data, if (offset == 0) LOCK_DISCARD else LOCK_NOOVERWRITE);
}

fn bufferDestroy(h: u32) void {
    const b = buffers.remove(h) orelse return;
    if (dev) |d| {
        if (cur_vb == b.buf) {
            _ = d.vt.SetStreamSource(d, 0, null, 0, 0);
            cur_vb = null;
        }
        if (cur_inst == b.buf) {
            _ = d.vt.SetStreamSource(d, 1, null, 0, 0);
            cur_inst = null;
        }
        if (cur_ib == b.buf) {
            _ = d.vt.SetIndices(d, null);
            cur_ib = null;
        }
    }
    win32.release(b.buf);
}

fn d3dFormat(format: u32) u32 {
    return switch (format) {
        api.FMT_RGBA8 => D3DFMT_A8R8G8B8,
        api.FMT_R8 => D3DFMT_L8,
        api.FMT_RGBA16F => D3DFMT_A16B16G16R16F,
        api.FMT_R32F => D3DFMT_R32F,
        else => 0,
    };
}

fn copyRows(dst: [*]u8, pitch: usize, src: [*]const u8, w: u32, h: u32, format: u32) void {
    const row: usize = @as(usize, w) * hlsl.bytesPerTexel(format);
    var y: usize = 0;
    while (y < h) : (y += 1) {
        const o = dst + y * pitch;
        const s = src + y * row;
        if (format == api.FMT_RGBA8) {
            var x: usize = 0;
            while (x + 4 <= row) : (x += 4) {
                o[x] = s[x + 2];
                o[x + 1] = s[x + 1];
                o[x + 2] = s[x];
                o[x + 3] = s[x + 3];
            }
        } else {
            @memcpy(o[0..row], s[0..row]);
        }
    }
}

fn lockedBits(lr: LockedRect) ?struct { ptr: [*]u8, pitch: usize } {
    const p = lr.pBits orelse return null;
    const pitch = std.math.cast(usize, lr.Pitch) orelse return null;
    return .{ .ptr = @ptrCast(p), .pitch = pitch };
}

fn textureCreate(w: u32, h: u32, format: u32, mips: u32, data: ?[*]const u8) u32 {
    const d = dev orelse return 0;
    const fmt = d3dFormat(format);
    if (fmt == 0 or w == 0 or h == 0 or w > caps_v.max_texture or h > caps_v.max_texture) {
        backend.setError("invalid texture size or format");
        return 0;
    }
    const levels = @max(mips, 1);
    if (levels > hlsl.mipLevelsFor(w, h)) {
        backend.setError("too many mip levels");
        return 0;
    }
    const bpp = hlsl.bytesPerTexel(format);
    var tex: ?*Texture = null;
    var dynamic = false;
    if (data) |src| {
        var sys: ?*Texture = null;
        var hr = d.vt.CreateTexture(d, w, h, levels, 0, fmt, POOL_SYSTEMMEM, &sys, null);
        const s = sys orelse {
            hlsl.fail("staging texture creation failed", hr);
            return 0;
        };
        defer win32.release(s);
        var off: usize = 0;
        var i: u5 = 0;
        while (i < levels) : (i += 1) {
            const lw = @max(w >> i, 1);
            const lh = @max(h >> i, 1);
            var lr: LockedRect = .{ .Pitch = 0, .pBits = null };
            hr = s.vt.LockRect(s, i, &lr, null, 0);
            const bits = lockedBits(lr) orelse {
                hlsl.fail("staging texture lock failed", hr);
                return 0;
            };
            copyRows(bits.ptr, bits.pitch, src + off, lw, lh, format);
            _ = s.vt.UnlockRect(s, i);
            off += @as(usize, lw) * bpp * lh;
        }
        hr = d.vt.CreateTexture(d, w, h, levels, 0, fmt, POOL_DEFAULT, &tex, null);
        const t = tex orelse {
            hlsl.fail("texture creation failed", hr);
            return 0;
        };
        hr = d.vt.UpdateTexture(d, s, t);
        if (!win32.succeeded(hr)) {
            win32.release(t);
            hlsl.fail("texture upload failed", hr);
            return 0;
        }
    } else {
        dynamic = dynamic_textures;
        const hr = d.vt.CreateTexture(d, w, h, levels, if (dynamic) USAGE_DYNAMIC else 0, fmt, POOL_DEFAULT, &tex, null);
        if (tex == null) {
            hlsl.fail("texture creation failed", hr);
            return 0;
        }
    }
    const t = tex orelse return 0;
    const handle = textures.add(.{ .tex = t, .w = w, .h = h, .format = format, .d3dfmt = fmt, .dynamic = dynamic, .owned_by_target = false });
    if (handle == 0) {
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
    const xi = std.math.cast(i32, x) orelse return;
    const yi = std.math.cast(i32, y) orelse return;
    const rect = win32.RECT{ .left = xi, .top = yi, .right = hlsl.clampI32(@as(i64, xi) + w), .bottom = hlsl.clampI32(@as(i64, yi) + hh) };
    var lr: LockedRect = .{ .Pitch = 0, .pBits = null };
    if (t.dynamic) {
        const hr = t.tex.vt.LockRect(t.tex, 0, &lr, &rect, 0);
        const bits = lockedBits(lr) orelse {
            hlsl.fail("texture lock failed", hr);
            return;
        };
        copyRows(bits.ptr, bits.pitch, data, w, hh, t.format);
        _ = t.tex.vt.UnlockRect(t.tex, 0);
        return;
    }
    var sys: ?*Surface = null;
    var hr = d.vt.CreateOffscreenPlainSurface(d, w, hh, t.d3dfmt, POOL_SYSTEMMEM, &sys, null);
    const s = sys orelse {
        hlsl.fail("staging surface creation failed", hr);
        return;
    };
    defer win32.release(s);
    hr = s.vt.LockRect(s, &lr, null, 0);
    const bits = lockedBits(lr) orelse {
        hlsl.fail("staging surface lock failed", hr);
        return;
    };
    copyRows(bits.ptr, bits.pitch, data, w, hh, t.format);
    _ = s.vt.UnlockRect(s);
    var level: ?*Surface = null;
    hr = t.tex.vt.GetSurfaceLevel(t.tex, 0, &level);
    const dst = level orelse {
        hlsl.fail("texture surface unavailable", hr);
        return;
    };
    defer win32.release(dst);
    hr = d.vt.UpdateSurface(d, s, null, dst, &win32.POINT{ .x = xi, .y = yi });
    if (!win32.succeeded(hr)) hlsl.fail("texture update failed", hr);
}

fn unbindTexture(tex: *Texture) void {
    const d = dev orelse return;
    for (&slot_tex, 0..) |*s, i| {
        if (s.* == tex) {
            _ = d.vt.SetTexture(d, @truncate(i), null);
            s.* = null;
        }
    }
}

fn textureDestroy(h: u32) void {
    const t = textures.get(h) orelse return;
    if (t.owned_by_target) return;
    const v = textures.remove(h) orelse return;
    unbindTexture(v.tex);
    win32.release(v.tex);
}

fn targetCreate(w: u32, h: u32, format: u32, depth: u32) u32 {
    const d = dev orelse return 0;
    const d9 = d3d orelse return 0;
    var fmt = d3dFormat(format);
    if (fmt == D3DFMT_L8 and !supports(d9, USAGE_RENDERTARGET, RTYPE_TEXTURE, D3DFMT_L8)) fmt = D3DFMT_A8R8G8B8;
    if (fmt == 0 or w == 0 or h == 0 or w > caps_v.max_texture or h > caps_v.max_texture) {
        backend.setError("invalid target size or format");
        return 0;
    }
    var tex: ?*Texture = null;
    var hr = d.vt.CreateTexture(d, w, h, 1, USAGE_RENDERTARGET, fmt, POOL_DEFAULT, &tex, null);
    const t = tex orelse {
        hlsl.fail("target creation failed", hr);
        return 0;
    };
    var surf: ?*Surface = null;
    hr = t.vt.GetSurfaceLevel(t, 0, &surf);
    const s = surf orelse {
        win32.release(t);
        hlsl.fail("target surface unavailable", hr);
        return 0;
    };
    var ds: ?*Surface = null;
    if (depth != 0) {
        hr = d.vt.CreateDepthStencilSurface(d, w, h, D3DFMT_D24S8, 0, 0, 0, &ds, null);
        if (ds == null) {
            win32.release(s);
            win32.release(t);
            hlsl.fail("target depth creation failed", hr);
            return 0;
        }
    }
    const th = textures.add(.{ .tex = t, .w = w, .h = h, .format = format, .d3dfmt = fmt, .dynamic = false, .owned_by_target = true });
    const handle = if (th != 0) targets.add(.{ .tex = th, .color = t, .surf = s, .depth = ds, .w = w, .h = h }) else 0;
    if (handle == 0) {
        _ = textures.remove(th);
        win32.release(s);
        win32.release(t);
        rel(ds);
        backend.setError("too many targets");
    }
    return handle;
}

fn targetTexture(t: u32) u32 {
    const tg = targets.get(t) orelse return 0;
    return tg.tex;
}

fn releaseTarget(t: Target) void {
    _ = textures.remove(t.tex);
    unbindTexture(t.color);
    if (cur_rt == t.surf) {
        if (dev) |d| {
            if (bb_surf) |b| _ = d.vt.SetRenderTarget(d, 0, b);
            _ = d.vt.SetDepthStencilSurface(d, bb_depth);
        }
        cur_rt = bb_surf;
    }
    win32.release(t.surf);
    win32.release(t.color);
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
    const vbc = hlsl.compile(vs, vs_len, .vs, .sm3) orelse return 0;
    defer vbc.release();
    const pbc = hlsl.compile(ps, ps_len, .ps, .sm3) orelse return 0;
    defer pbc.release();
    var v: ?*VertexShader = null;
    var p: ?*PixelShader = null;
    var hr = d.vt.CreateVertexShader(d, vbc.ptr, &v);
    if (v != null) hr = d.vt.CreatePixelShader(d, pbc.ptr, &p);
    const vsh = v orelse {
        hlsl.fail("vertex shader creation failed", hr);
        return 0;
    };
    const psh = p orelse {
        win32.release(vsh);
        hlsl.fail("pixel shader creation failed", hr);
        return 0;
    };
    const prog = Program{ .vs = vsh, .ps = psh, .kind = layout };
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
}

fn programDestroy(h: u32) void {
    const p = programs.remove(h) orelse return;
    if (cur_program == h) cur_program = 0;
    if (dev) |d| {
        if (cur_vs == p.vs) {
            _ = d.vt.SetVertexShader(d, null);
            cur_vs = null;
        }
        if (cur_ps == p.ps) {
            _ = d.vt.SetPixelShader(d, null);
            cur_ps = null;
        }
    }
    releaseProgram(p);
}

fn setScissorEnabled(on: bool) void {
    const d = dev orelse return;
    if (cur_scissor == on) return;
    _ = d.vt.SetRenderState(d, RS_SCISSORTESTENABLE, @intFromBool(on));
    cur_scissor = on;
}

fn setViewport(x: i32, y: i32, w: u32, h: u32) void {
    const d = dev orelse return;
    const x0 = @min(hlsl.clampU32(x), cur_w);
    const y0 = @min(hlsl.clampU32(y), cur_h);
    const x1 = @min(hlsl.clampU32(@as(i64, x) + w), cur_w);
    const y1 = @min(hlsl.clampU32(@as(i64, y) + h), cur_h);
    if (x1 <= x0 or y1 <= y0) return;
    const vp = Viewport9{ .X = x0, .Y = y0, .Width = x1 - x0, .Height = y1 - y0, .MinZ = 0, .MaxZ = 1 };
    _ = d.vt.SetViewport(d, &vp);
}

fn beginPass(target: u32, clear: u32, rgba: *const [4]f32, depth: f32) void {
    const d = dev orelse return;
    var surf: *Surface = undefined;
    var ds: ?*Surface = null;
    if (target == 0) {
        surf = bb_surf orelse return;
        ds = bb_depth;
        cur_w = pp.BackBufferWidth;
        cur_h = pp.BackBufferHeight;
    } else {
        const t = targets.get(target) orelse return;
        unbindTexture(t.color);
        surf = t.surf;
        ds = t.depth;
        cur_w = t.w;
        cur_h = t.h;
    }
    _ = d.vt.SetRenderTarget(d, 0, surf);
    _ = d.vt.SetDepthStencilSurface(d, ds);
    cur_rt = surf;
    setViewport(0, 0, cur_w, cur_h);
    setScissorEnabled(false);
    var flags: u32 = 0;
    if (clear & api.CLEAR_COLOR != 0) flags |= CLEAR_TARGET;
    if (clear & api.CLEAR_DEPTH != 0 and ds != null) flags |= CLEAR_ZBUFFER | CLEAR_STENCIL;
    if (flags == 0) return;
    var argb: u32 = 0;
    const order = [4]u5{ 16, 8, 0, 24 };
    for (rgba, order) |c, shift| {
        const v: u32 = @round(std.math.clamp(c, 0, 1) * 255);
        argb |= v << shift;
    }
    _ = d.vt.Clear(d, 0, null, flags, argb, std.math.clamp(depth, 0, 1), 0);
}

fn viewport(x: i32, y: i32, w: u32, h: u32) void {
    setViewport(x, y, w, h);
}

fn scissor(x: i32, y: i32, w: u32, h: u32) void {
    const d = dev orelse return;
    if (w == 0 or h == 0) {
        setScissorEnabled(false);
        return;
    }
    const r = win32.RECT{
        .left = hlsl.clampI32(@min(@max(x, 0), cur_w)),
        .top = hlsl.clampI32(@min(@max(y, 0), cur_h)),
        .right = hlsl.clampI32(@min(@max(@as(i64, x) + w, 0), cur_w)),
        .bottom = hlsl.clampI32(@min(@max(@as(i64, y) + h, 0), cur_h)),
    };
    _ = d.vt.SetScissorRect(d, &r);
    setScissorEnabled(true);
}

fn bindProgram(h: u32) void {
    const d = dev orelse return;
    const p = programs.get(h) orelse return;
    cur_program = h;
    if (cur_vs != p.vs) {
        _ = d.vt.SetVertexShader(d, p.vs);
        cur_vs = p.vs;
    }
    if (cur_ps != p.ps) {
        _ = d.vt.SetPixelShader(d, p.ps);
        cur_ps = p.ps;
    }
    const decl = decls[p.kind];
    if (cur_decl != decl) {
        _ = d.vt.SetVertexDeclaration(d, decl);
        cur_decl = decl;
    }
}

fn constants(stage: u32, first: u32, count: u32, data: [*]const f32) void {
    const d = dev orelse return;
    const max: u32 = if (stage == api.STAGE_VS) api.MAX_VS_CONSTS else api.MAX_PS_CONSTS;
    if (stage > api.STAGE_PS or first >= max or count == 0) return;
    const n = @min(count, max - first);
    const lo: usize = @as(usize, first) * 4;
    const hi: usize = lo + @as(usize, n) * 4;
    const dst: []f32 = if (stage == api.STAGE_VS) vc[lo..hi] else pc[lo..hi];
    @memcpy(dst, data[0 .. hi - lo]);
    if (stage == api.STAGE_VS) {
        _ = d.vt.SetVertexShaderConstantF(d, first, dst.ptr, n);
    } else {
        _ = d.vt.SetPixelShaderConstantF(d, first, dst.ptr, n);
    }
}

fn bindTexture(slot: u32, tex: u32, sampler: u32) void {
    const d = dev orelse return;
    if (slot >= api.MAX_TEXTURE_SLOTS) return;
    const t: ?*Texture = if (textures.get(tex)) |x| x.tex else null;
    if (slot_tex[slot] != t) {
        _ = d.vt.SetTexture(d, slot, t);
        slot_tex[slot] = t;
    }
    const s = if (sampler <= api.SAMPLER_ANISO_WRAP) sampler else api.SAMPLER_LINEAR_WRAP;
    if (slot_sampler[slot] == s) return;
    slot_sampler[slot] = s;
    const address: u32 = if (s == api.SAMPLER_LINEAR_WRAP or s == api.SAMPLER_ANISO_WRAP) TADDRESS_WRAP else TADDRESS_CLAMP;
    const filter: u32 = if (s == api.SAMPLER_POINT_CLAMP) TEXF_POINT else TEXF_LINEAR;
    const aniso = s == api.SAMPLER_ANISO_WRAP and max_aniso > 1;
    _ = d.vt.SetSamplerState(d, slot, SAMP_ADDRESSU, address);
    _ = d.vt.SetSamplerState(d, slot, SAMP_ADDRESSV, address);
    _ = d.vt.SetSamplerState(d, slot, SAMP_MAGFILTER, filter);
    _ = d.vt.SetSamplerState(d, slot, SAMP_MINFILTER, if (aniso) TEXF_ANISOTROPIC else filter);
    _ = d.vt.SetSamplerState(d, slot, SAMP_MIPFILTER, filter);
    _ = d.vt.SetSamplerState(d, slot, SAMP_MAXANISOTROPY, if (aniso) max_aniso else 1);
}

fn renderState(blend: u32, depth: u32, cull: u32) void {
    const d = dev orelse return;
    const b = if (blend <= api.BLEND_PREMUL) blend else api.BLEND_OPAQUE;
    const z = if (depth <= api.DEPTH_OFF) depth else api.DEPTH_WRITE;
    const c = if (cull <= api.CULL_FRONT) cull else api.CULL_BACK;
    if (b != cur_blend) {
        if (b == api.BLEND_OPAQUE) {
            _ = d.vt.SetRenderState(d, RS_ALPHABLENDENABLE, 0);
        } else {
            const src: u32 = if (b == api.BLEND_ALPHA) BLEND_SRCALPHA else BLEND_ONE;
            const dst: u32 = if (b == api.BLEND_ADD) BLEND_ONE else BLEND_INVSRCALPHA;
            _ = d.vt.SetRenderState(d, RS_ALPHABLENDENABLE, 1);
            _ = d.vt.SetRenderState(d, RS_SRCBLEND, src);
            _ = d.vt.SetRenderState(d, RS_DESTBLEND, dst);
        }
        cur_blend = b;
    }
    if (z != cur_depth) {
        _ = d.vt.SetRenderState(d, RS_ZENABLE, @intFromBool(z != api.DEPTH_OFF));
        _ = d.vt.SetRenderState(d, RS_ZWRITEENABLE, @intFromBool(z == api.DEPTH_WRITE));
        cur_depth = z;
    }
    if (c != cur_cull) {
        const mode: u32 = switch (c) {
            api.CULL_NONE => CULL_NONE,
            api.CULL_FRONT => CULL_CCW,
            else => CULL_CW,
        };
        _ = d.vt.SetRenderState(d, RS_CULLMODE, mode);
        cur_cull = c;
    }
}

fn draw(dr: *const api.Draw) void {
    const d = dev orelse return;
    const p = programs.get(cur_program) orelse return;
    const vb = buffers.get(dr.vertex_buffer) orelse return;
    const ib = buffers.get(dr.index_buffer) orelse return;
    if (vb.kind != api.BUF_VERTEX or ib.kind == api.BUF_VERTEX or dr.index_count < 3) return;
    const isize_: u64 = if (ib.kind == api.BUF_INDEX32) 4 else 2;
    if ((@as(u64, dr.first_index) + dr.index_count) * isize_ > ib.size) return;
    const stride = strides[p.kind];
    const total: i64 = vb.size / stride;
    const verts = hlsl.clampU32(total - @max(dr.base_vertex, 0));
    if (verts == 0) return;
    const instanced = p.kind == api.LAYOUT_STATIC_INST;
    var inst: ?*Buf = null;
    if (instanced) {
        const ibuf = buffers.get(dr.instance_buffer) orelse return;
        if (dr.instance_count == 0 or dr.instance_count >= (1 << 30) or ibuf.kind != api.BUF_VERTEX) return;
        if (@as(u64, dr.instance_offset) + @as(u64, dr.instance_count) * INSTANCE_STRIDE > ibuf.size) return;
        inst = ibuf;
    }
    if (cur_vb != vb.buf or cur_vb_stride != stride) {
        _ = d.vt.SetStreamSource(d, 0, vb.buf, 0, stride);
        cur_vb = vb.buf;
        cur_vb_stride = stride;
    }
    if (cur_ib != ib.buf) {
        _ = d.vt.SetIndices(d, ib.buf);
        cur_ib = ib.buf;
    }
    const prims = dr.index_count / 3;
    if (inst) |ibuf| {
        if (cur_inst != ibuf.buf or cur_inst_offset != dr.instance_offset) {
            _ = d.vt.SetStreamSource(d, 1, ibuf.buf, dr.instance_offset, INSTANCE_STRIDE);
            cur_inst = ibuf.buf;
            cur_inst_offset = dr.instance_offset;
        }
        _ = d.vt.SetStreamSourceFreq(d, 0, STREAMSOURCE_INDEXEDDATA | dr.instance_count);
        _ = d.vt.SetStreamSourceFreq(d, 1, STREAMSOURCE_INSTANCEDATA | 1);
        _ = d.vt.DrawIndexedPrimitive(d, PT_TRIANGLELIST, dr.base_vertex, 0, verts, dr.first_index, prims);
        _ = d.vt.SetStreamSourceFreq(d, 0, 1);
        _ = d.vt.SetStreamSourceFreq(d, 1, 1);
    } else {
        _ = d.vt.DrawIndexedPrimitive(d, PT_TRIANGLELIST, dr.base_vertex, 0, verts, dr.first_index, prims);
    }
}

fn screenshot(out: ?[*]u8, cap: u32, w: *u32, h: *u32) i32 {
    const d = dev orelse return api.ERR_FAILED;
    const bb = bb_surf orelse return api.ERR_FAILED;
    const bw = pp.BackBufferWidth;
    const bh = pp.BackBufferHeight;
    w.* = bw;
    h.* = bh;
    const need: u64 = @as(u64, bw) * bh * 4;
    const dst = out orelse return api.ERR_BAD_ARG;
    if (cap < need) return api.ERR_BAD_ARG;
    var sys: ?*Surface = null;
    var hr = d.vt.CreateOffscreenPlainSurface(d, bw, bh, pp.BackBufferFormat, POOL_SYSTEMMEM, &sys, null);
    const s = sys orelse {
        hlsl.fail("screenshot surface creation failed", hr);
        return api.ERR_FAILED;
    };
    defer win32.release(s);
    hr = d.vt.GetRenderTargetData(d, bb, s);
    if (!win32.succeeded(hr)) {
        hlsl.fail("back buffer read failed", hr);
        return api.ERR_FAILED;
    }
    var lr: LockedRect = .{ .Pitch = 0, .pBits = null };
    hr = s.vt.LockRect(s, &lr, null, LOCK_READONLY);
    const bits = lockedBits(lr) orelse {
        hlsl.fail("screenshot lock failed", hr);
        return api.ERR_FAILED;
    };
    const row: usize = @as(usize, bw) * 4;
    var y: usize = 0;
    while (y < bh) : (y += 1) {
        const src = bits.ptr + y * bits.pitch;
        const o = dst + y * row;
        var x: usize = 0;
        while (x < row) : (x += 4) {
            o[x] = src[x + 2];
            o[x + 1] = src[x + 1];
            o[x + 2] = src[x];
            o[x + 3] = 255;
        }
    }
    _ = s.vt.UnlockRect(s);
    return api.OK;
}
