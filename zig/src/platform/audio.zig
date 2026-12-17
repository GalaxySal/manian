const std = @import("std");
const api = @import("../api.zig");
const w = @import("../win.zig");
const sys = @import("sys.zig");

const HRESULT = sys.HRESULT;
const GUID = sys.GUID;
const Opaque = *const anyopaque;

const CLSID_MMDeviceEnumerator = GUID{ .data1 = 0xBCDE0395, .data2 = 0xE52F, .data3 = 0x467C, .data4 = .{ 0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E } };
const IID_IMMDeviceEnumerator = GUID{ .data1 = 0xA95664D2, .data2 = 0x9614, .data3 = 0x4F35, .data4 = .{ 0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6 } };
const IID_IAudioClient = GUID{ .data1 = 0x1CB9AD4C, .data2 = 0xDBFA, .data3 = 0x4C32, .data4 = .{ 0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2 } };
const IID_IAudioRenderClient = GUID{ .data1 = 0xF294ACFC, .data2 = 0x3146, .data3 = 0x4483, .data4 = .{ 0xA7, 0xBF, 0xAD, 0xDC, 0xA7, 0xC2, 0x60, 0xE2 } };
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT = GUID{ .data1 = 0x00000003, .data2 = 0x0000, .data3 = 0x0010, .data4 = .{ 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71 } };

const E_RENDER: u32 = 0;
const E_CONSOLE: u32 = 0;
const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 0x0004_0000;
const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;
const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;
const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
const AUDCLNT_E_DEVICE_INVALIDATED: HRESULT = @bitCast(@as(u32, 0x8889_0004));
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
const SPEAKER_STEREO: u32 = 0x3;

const IMMDeviceEnumerator = extern struct { vtbl: *const extern struct {
    QueryInterface: Opaque,
    AddRef: Opaque,
    Release: *const fn (*IMMDeviceEnumerator) callconv(.winapi) u32,
    EnumAudioEndpoints: Opaque,
    GetDefaultAudioEndpoint: *const fn (*IMMDeviceEnumerator, u32, u32, *?*IMMDevice) callconv(.winapi) HRESULT,
} };

const IMMDevice = extern struct { vtbl: *const extern struct {
    QueryInterface: Opaque,
    AddRef: Opaque,
    Release: *const fn (*IMMDevice) callconv(.winapi) u32,
    Activate: *const fn (*IMMDevice, *const GUID, u32, ?*anyopaque, *?*IAudioClient) callconv(.winapi) HRESULT,
} };

const IAudioClient = extern struct { vtbl: *const extern struct {
    QueryInterface: Opaque,
    AddRef: Opaque,
    Release: *const fn (*IAudioClient) callconv(.winapi) u32,
    Initialize: *const fn (*IAudioClient, u32, u32, i64, i64, *const WaveFormatExtensible, ?*const GUID) callconv(.winapi) HRESULT,
    GetBufferSize: *const fn (*IAudioClient, *u32) callconv(.winapi) HRESULT,
    GetStreamLatency: Opaque,
    GetCurrentPadding: *const fn (*IAudioClient, *u32) callconv(.winapi) HRESULT,
    IsFormatSupported: Opaque,
    GetMixFormat: Opaque,
    GetDevicePeriod: Opaque,
    Start: *const fn (*IAudioClient) callconv(.winapi) HRESULT,
    Stop: *const fn (*IAudioClient) callconv(.winapi) HRESULT,
    Reset: Opaque,
    SetEventHandle: *const fn (*IAudioClient, sys.HANDLE) callconv(.winapi) HRESULT,
    GetService: *const fn (*IAudioClient, *const GUID, *?*IAudioRenderClient) callconv(.winapi) HRESULT,
} };

const IAudioRenderClient = extern struct { vtbl: *const extern struct {
    QueryInterface: Opaque,
    AddRef: Opaque,
    Release: *const fn (*IAudioRenderClient) callconv(.winapi) u32,
    GetBuffer: *const fn (*IAudioRenderClient, u32, *?[*]u8) callconv(.winapi) HRESULT,
    ReleaseBuffer: *const fn (*IAudioRenderClient, u32, u32) callconv(.winapi) HRESULT,
} };

const WaveFormatExtensible = extern struct {
    wFormatTag: u16,
    nChannels: u16,
    nSamplesPerSec: u32,
    nAvgBytesPerSec: u32,
    nBlockAlign: u16,
    wBitsPerSample: u16,
    cbSize: u16,
    wValidBitsPerSample: u16,
    dwChannelMask: u32,
    SubFormat: GUID,
};

comptime {
    if (@sizeOf(WaveFormatExtensible) != 40) @compileError("WAVEFORMATEXTENSIBLE size");
}

const SAMPLE_RATE: u32 = 48000;
const CHANNELS: u32 = 2;
const BUFFER_HNS: i64 = 200_000;
const RING_FRAMES: u32 = 32768;
const RING_MASK: u32 = RING_FRAMES - 1;
const RING_LIMIT: u32 = SAMPLE_RATE / 2;
const OPEN_TIMEOUT_MS: u32 = 5000;
const REOPEN_DELAY_MS: u32 = 1000;

const format = WaveFormatExtensible{
    .wFormatTag = WAVE_FORMAT_EXTENSIBLE,
    .nChannels = CHANNELS,
    .nSamplesPerSec = SAMPLE_RATE,
    .nAvgBytesPerSec = SAMPLE_RATE * CHANNELS * 4,
    .nBlockAlign = CHANNELS * 4,
    .wBitsPerSample = 32,
    .cbSize = 22,
    .wValidBitsPerSample = 32,
    .dwChannelMask = SPEAKER_STEREO,
    .SubFormat = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
};

var ring: [RING_FRAMES * CHANNELS]f32 = @splat(0);
var write_pos = std.atomic.Value(u32).init(0);
var read_pos = std.atomic.Value(u32).init(0);
var device_padding = std.atomic.Value(u32).init(0);
var running = std.atomic.Value(bool).init(false);
var open_status = std.atomic.Value(u32).init(api.ERR_FAIL);

var thread: ?sys.HANDLE = null;
var stop_event: ?sys.HANDLE = null;
var ready_event: ?sys.HANDLE = null;
var buffer_event: ?sys.HANDLE = null;

const Device = struct {
    enumerator: ?*IMMDeviceEnumerator = null,
    device: ?*IMMDevice = null,
    client: ?*IAudioClient = null,
    render: ?*IAudioRenderClient = null,
    frames: u32 = 0,
};

var dev: Device = .{};

fn ringSegment(start: u32, len: u32) []f32 {
    const a: usize = @as(usize, start) * CHANNELS;
    const b: usize = a + @as(usize, len) * CHANNELS;
    return ring[a..b];
}

fn ringUsed(wp: u32, rp: u32) u32 {
    return @min(wp -% rp, RING_FRAMES);
}

pub fn open(sample_rate: u32, channels: u32) u32 {
    if (sample_rate != SAMPLE_RATE or channels != CHANNELS) return api.ERR_ARG;
    if (thread != null) return api.OK;
    write_pos.store(0, .monotonic);
    read_pos.store(0, .monotonic);
    device_padding.store(0, .monotonic);
    open_status.store(api.ERR_FAIL, .monotonic);

    stop_event = sys.CreateEventW(null, 1, 0, null);
    ready_event = sys.CreateEventW(null, 1, 0, null);
    buffer_event = sys.CreateEventW(null, 0, 0, null);
    const ready = ready_event orelse return fail(api.ERR_FAIL);
    if (stop_event == null or buffer_event == null) return fail(api.ERR_FAIL);

    thread = sys.CreateThread(null, 0, threadMain, null, 0, null);
    if (thread == null) return fail(api.ERR_FAIL);
    _ = sys.WaitForSingleObject(ready, OPEN_TIMEOUT_MS);
    const status = open_status.load(.acquire);
    if (status != api.OK) return fail(status);
    running.store(true, .release);
    return api.OK;
}

fn fail(status: u32) u32 {
    close();
    return status;
}

pub fn close() void {
    running.store(false, .release);
    if (thread) |t| {
        if (stop_event) |e| _ = sys.SetEvent(e);
        _ = sys.WaitForSingleObject(t, sys.INFINITE);
    }
    sys.closeHandle(&thread);
    sys.closeHandle(&stop_event);
    sys.closeHandle(&ready_event);
    sys.closeHandle(&buffer_event);
    write_pos.store(0, .monotonic);
    read_pos.store(0, .monotonic);
    device_padding.store(0, .monotonic);
}

pub fn write(samples: [*]const f32, frames: u32) u32 {
    if (!running.load(.acquire)) return 0;
    const wp = write_pos.load(.monotonic);
    const rp = read_pos.load(.acquire);
    const used = ringUsed(wp, rp);
    const free = RING_LIMIT -| used;
    const n = @min(frames, free);
    if (n == 0) return 0;
    const start = wp & RING_MASK;
    const first = @min(n, RING_FRAMES - start);
    const src = samples[0 .. @as(usize, n) * CHANNELS];
    const split = @as(usize, first) * CHANNELS;
    @memcpy(ringSegment(start, first), src[0..split]);
    @memcpy(ringSegment(0, n - first), src[split..]);
    write_pos.store(wp +% n, .release);
    return n;
}

pub fn buffered() u32 {
    if (!running.load(.acquire)) return 0;
    const used = ringUsed(write_pos.load(.acquire), read_pos.load(.acquire));
    return used +| device_padding.load(.monotonic);
}

fn consume(dst: []align(1) f32, frames: u32) u32 {
    const rp = read_pos.load(.monotonic);
    const wp = write_pos.load(.acquire);
    const n = @min(frames, ringUsed(wp, rp));
    const start = rp & RING_MASK;
    const first = @min(n, RING_FRAMES - start);
    const split = @as(usize, first) * CHANNELS;
    const total = @as(usize, n) * CHANNELS;
    @memcpy(dst[0..split], ringSegment(start, first));
    @memcpy(dst[split..total], ringSegment(0, n - first));
    @memset(dst[total..], 0);
    read_pos.store(rp +% n, .release);
    return n;
}

fn release(comptime T: type, p: *?*T) void {
    if (p.*) |o| _ = o.vtbl.Release(o);
    p.* = null;
}

fn releaseDevice() void {
    if (dev.client) |c| _ = c.vtbl.Stop(c);
    release(IAudioRenderClient, &dev.render);
    release(IAudioClient, &dev.client);
    release(IMMDevice, &dev.device);
    dev.frames = 0;
    device_padding.store(0, .monotonic);
}

fn activateClient(device: *IMMDevice) ?*IAudioClient {
    var out: ?*IAudioClient = null;
    if (!w.succeeded(device.vtbl.Activate(device, &IID_IAudioClient, sys.CLSCTX_ALL, null, &out))) return null;
    return out;
}

fn openDevice() bool {
    const event = buffer_event orelse return false;
    if (dev.enumerator == null) {
        if (!w.succeeded(sys.CoCreateInstance(&CLSID_MMDeviceEnumerator, null, sys.CLSCTX_ALL, &IID_IMMDeviceEnumerator, @ptrCast(&dev.enumerator)))) return false;
    }
    const en = dev.enumerator orelse return false;
    if (!w.succeeded(en.vtbl.GetDefaultAudioEndpoint(en, E_RENDER, E_CONSOLE, &dev.device))) return false;
    const device = dev.device orelse return false;

    const base_flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
    const convert = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    for ([_]u32{ base_flags | convert, base_flags }) |flags| {
        const client = activateClient(device) orelse return false;
        if (w.succeeded(client.vtbl.Initialize(client, AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_HNS, 0, &format, null))) {
            dev.client = client;
            break;
        }
        _ = client.vtbl.Release(client);
    }
    const client = dev.client orelse return false;
    if (!w.succeeded(client.vtbl.SetEventHandle(client, event))) return false;
    if (!w.succeeded(client.vtbl.GetBufferSize(client, &dev.frames)) or dev.frames == 0) return false;
    if (!w.succeeded(client.vtbl.GetService(client, &IID_IAudioRenderClient, &dev.render))) return false;
    if (!w.succeeded(fill())) return false;
    return w.succeeded(client.vtbl.Start(client));
}

fn fill() HRESULT {
    const client = dev.client orelse return AUDCLNT_E_DEVICE_INVALIDATED;
    const render = dev.render orelse return AUDCLNT_E_DEVICE_INVALIDATED;
    var padding: u32 = 0;
    const hp = client.vtbl.GetCurrentPadding(client, &padding);
    if (!w.succeeded(hp)) return hp;
    padding = @min(padding, dev.frames);
    const avail = dev.frames - padding;
    if (avail > 0) {
        var data: ?[*]u8 = null;
        const hb = render.vtbl.GetBuffer(render, avail, &data);
        if (!w.succeeded(hb)) return hb;
        var flags: u32 = AUDCLNT_BUFFERFLAGS_SILENT;
        if (data) |bytes| {
            const dst: [*]align(1) f32 = @ptrCast(bytes);
            if (consume(dst[0 .. @as(usize, avail) * CHANNELS], avail) > 0) flags = 0;
        }
        const hr = render.vtbl.ReleaseBuffer(render, avail, flags);
        if (!w.succeeded(hr)) return hr;
    }
    device_padding.store(dev.frames, .monotonic);
    return 0;
}

const Mmcss = struct {
    handle: sys.HANDLE,
    revert: *const fn (sys.HANDLE) callconv(.winapi) sys.BOOL,
};

fn raisePriority() ?Mmcss {
    if (w.LoadLibraryW(std.unicode.utf8ToUtf16LeStringLiteral("avrt.dll"))) |m| {
        const AvSet = *const fn ([*:0]const u16, *u32) callconv(.winapi) ?sys.HANDLE;
        const set = sys.loadProc(AvSet, m, "AvSetMmThreadCharacteristicsW");
        const revert = sys.loadProc(@FieldType(Mmcss, "revert"), m, "AvRevertMmThreadCharacteristics");
        if (set) |enter| if (revert) |leave| {
            var task: u32 = 0;
            if (enter(std.unicode.utf8ToUtf16LeStringLiteral("Pro Audio"), &task)) |h| return .{ .handle = h, .revert = leave };
        };
    }
    _ = sys.SetThreadPriority(sys.GetCurrentThread(), sys.THREAD_PRIORITY_TIME_CRITICAL);
    return null;
}

fn waitStop(ms: u32) bool {
    const stop = stop_event orelse return true;
    return sys.WaitForSingleObject(stop, ms) != sys.WAIT_TIMEOUT;
}

fn run() void {
    const stop = stop_event orelse return;
    const event = buffer_event orelse return;
    const handles = [2]sys.HANDLE{ stop, event };
    while (true) {
        if (dev.client == null) {
            if (openDevice()) continue;
            releaseDevice();
            if (waitStop(REOPEN_DELAY_MS)) return;
            continue;
        }
        const r = sys.WaitForMultipleObjects(handles.len, &handles, 0, 200);
        if (r == sys.WAIT_OBJECT_0 or r == sys.WAIT_FAILED) return;
        if (!w.succeeded(fill())) releaseDevice();
    }
}

fn threadMain(_: ?*anyopaque) callconv(.winapi) u32 {
    const co = sys.CoInitializeEx(null, sys.COINIT_MULTITHREADED);
    const mmcss = raisePriority();
    var status: u32 = api.ERR_FAIL;
    if (w.succeeded(co)) {
        status = if (openDevice()) api.OK else api.ERR_UNSUPPORTED;
    }
    open_status.store(status, .release);
    if (ready_event) |e| _ = sys.SetEvent(e);
    if (status == api.OK) run();
    releaseDevice();
    release(IMMDeviceEnumerator, &dev.enumerator);
    if (mmcss) |m| _ = m.revert(m.handle);
    if (w.succeeded(co)) sys.CoUninitialize();
    return 0;
}
