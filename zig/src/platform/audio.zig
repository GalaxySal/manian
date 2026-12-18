const std = @import("std");
const api = @import("../api.zig");
const w = @import("../win32.zig");

const ENGINE_RATE: u32 = 48000;
const CHANNELS: u32 = 2;
const BUFFER_HNS: i64 = 150_000;
const RETRY_MS: u64 = 500;
const MAX_RATE: u32 = 768_000;

const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 0x00040000;
const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x08000000;
const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x80000000;
const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
const AUDCLNT_E_DEVICE_INVALIDATED: w.HRESULT = @bitCast(@as(u32, 0x88890004));
const AUDCLNT_E_SERVICE_NOT_RUNNING: w.HRESULT = @bitCast(@as(u32, 0x88890010));
const E_NOINTERFACE: w.HRESULT = @bitCast(@as(u32, 0x80004002));
const E_RENDER: u32 = 0;
const E_CONSOLE: u32 = 0;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
const SPEAKER_STEREO: u32 = 0x3;

const CLSID_MMDeviceEnumerator: w.GUID = .{ .data1 = 0xBCDE0395, .data2 = 0xE52F, .data3 = 0x467C, .data4 = .{ 0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E } };
const IID_IMMDeviceEnumerator: w.GUID = .{ .data1 = 0xA95664D2, .data2 = 0x9614, .data3 = 0x4F35, .data4 = .{ 0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6 } };
const IID_IAudioClient: w.GUID = .{ .data1 = 0x1CB9AD4C, .data2 = 0xDBFA, .data3 = 0x4C32, .data4 = .{ 0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2 } };
const IID_IAudioRenderClient: w.GUID = .{ .data1 = 0xF294ACFC, .data2 = 0x3146, .data3 = 0x4483, .data4 = .{ 0xA7, 0xBF, 0xAD, 0xDC, 0xA7, 0xC2, 0x60, 0xE2 } };
const IID_IMMNotificationClient: w.GUID = .{ .data1 = 0x7991EEC9, .data2 = 0x7E89, .data3 = 0x4D85, .data4 = .{ 0x83, 0x90, 0x6C, 0x70, 0x3C, 0xEC, 0x60, 0xC0 } };
const IID_IUnknown: w.GUID = .{ .data1 = 0x00000000, .data2 = 0x0000, .data3 = 0x0000, .data4 = .{ 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46 } };
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: w.GUID = .{ .data1 = 0x00000003, .data2 = 0x0000, .data3 = 0x0010, .data4 = .{ 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71 } };

const WaveFormatEx = extern struct {
    wFormatTag: u16 align(1),
    nChannels: u16 align(1),
    nSamplesPerSec: u32 align(1),
    nAvgBytesPerSec: u32 align(1),
    nBlockAlign: u16 align(1),
    wBitsPerSample: u16 align(1),
    cbSize: u16 align(1),
};

const WaveFormatExtensible = extern struct {
    format: WaveFormatEx align(1),
    wValidBitsPerSample: u16 align(1),
    dwChannelMask: u32 align(1),
    subFormat: w.GUID align(1),
};

const PropertyKey = extern struct {
    fmtid: w.GUID,
    pid: u32,
};

const Obj = *anyopaque;

const EnumeratorVtbl = extern struct {
    unknown: w.IUnknownVtbl,
    EnumAudioEndpoints: *const fn (Obj, u32, u32, *?*anyopaque) callconv(.winapi) w.HRESULT,
    GetDefaultAudioEndpoint: *const fn (Obj, u32, u32, *?*anyopaque) callconv(.winapi) w.HRESULT,
    GetDevice: *const fn (Obj, [*:0]const u16, *?*anyopaque) callconv(.winapi) w.HRESULT,
    RegisterEndpointNotificationCallback: *const fn (Obj, *Notify) callconv(.winapi) w.HRESULT,
    UnregisterEndpointNotificationCallback: *const fn (Obj, *Notify) callconv(.winapi) w.HRESULT,
};

const DeviceVtbl = extern struct {
    unknown: w.IUnknownVtbl,
    Activate: *const fn (Obj, *const w.GUID, u32, ?*anyopaque, *?*anyopaque) callconv(.winapi) w.HRESULT,
    OpenPropertyStore: *const fn (Obj, u32, *?*anyopaque) callconv(.winapi) w.HRESULT,
    GetId: *const fn (Obj, *?[*:0]u16) callconv(.winapi) w.HRESULT,
    GetState: *const fn (Obj, *u32) callconv(.winapi) w.HRESULT,
};

const ClientVtbl = extern struct {
    unknown: w.IUnknownVtbl,
    Initialize: *const fn (Obj, u32, u32, i64, i64, *const WaveFormatEx, ?*const w.GUID) callconv(.winapi) w.HRESULT,
    GetBufferSize: *const fn (Obj, *u32) callconv(.winapi) w.HRESULT,
    GetStreamLatency: *const fn (Obj, *i64) callconv(.winapi) w.HRESULT,
    GetCurrentPadding: *const fn (Obj, *u32) callconv(.winapi) w.HRESULT,
    IsFormatSupported: *const fn (Obj, u32, *const WaveFormatEx, *?*WaveFormatEx) callconv(.winapi) w.HRESULT,
    GetMixFormat: *const fn (Obj, *?*WaveFormatEx) callconv(.winapi) w.HRESULT,
    GetDevicePeriod: *const fn (Obj, ?*i64, ?*i64) callconv(.winapi) w.HRESULT,
    Start: *const fn (Obj) callconv(.winapi) w.HRESULT,
    Stop: *const fn (Obj) callconv(.winapi) w.HRESULT,
    Reset: *const fn (Obj) callconv(.winapi) w.HRESULT,
    SetEventHandle: *const fn (Obj, w.HANDLE) callconv(.winapi) w.HRESULT,
    GetService: *const fn (Obj, *const w.GUID, *?*anyopaque) callconv(.winapi) w.HRESULT,
};

const RenderVtbl = extern struct {
    unknown: w.IUnknownVtbl,
    GetBuffer: *const fn (Obj, u32, *?[*]u8) callconv(.winapi) w.HRESULT,
    ReleaseBuffer: *const fn (Obj, u32, u32) callconv(.winapi) w.HRESULT,
};

const NotifyVtbl = extern struct {
    QueryInterface: *const fn (*Notify, *const w.GUID, *?*anyopaque) callconv(.winapi) w.HRESULT,
    AddRef: *const fn (*Notify) callconv(.winapi) u32,
    Release: *const fn (*Notify) callconv(.winapi) u32,
    OnDeviceStateChanged: *const fn (*Notify, ?[*:0]const u16, u32) callconv(.winapi) w.HRESULT,
    OnDeviceAdded: *const fn (*Notify, ?[*:0]const u16) callconv(.winapi) w.HRESULT,
    OnDeviceRemoved: *const fn (*Notify, ?[*:0]const u16) callconv(.winapi) w.HRESULT,
    OnDefaultDeviceChanged: *const fn (*Notify, u32, u32, ?[*:0]const u16) callconv(.winapi) w.HRESULT,
    OnPropertyValueChanged: *const fn (*Notify, ?[*:0]const u16, PropertyKey) callconv(.winapi) w.HRESULT,
};

const Notify = extern struct {
    vtbl: *const NotifyVtbl,
};

fn vt(comptime V: type, obj: Obj) *const V {
    const pp: *const *const V = @ptrCast(@alignCast(obj));
    return pp.*;
}

fn guidEq(a: *const w.GUID, b: *const w.GUID) bool {
    if (a.data1 != b.data1 or a.data2 != b.data2 or a.data3 != b.data3) return false;
    for (a.data4, b.data4) |x, y| if (x != y) return false;
    return true;
}

fn nQueryInterface(self: *Notify, iid: *const w.GUID, out: *?*anyopaque) callconv(.winapi) w.HRESULT {
    if (guidEq(iid, &IID_IUnknown) or guidEq(iid, &IID_IMMNotificationClient)) {
        out.* = self;
        return 0;
    }
    out.* = null;
    return E_NOINTERFACE;
}

fn nAddRef(_: *Notify) callconv(.winapi) u32 {
    return 1;
}

fn nRelease(_: *Notify) callconv(.winapi) u32 {
    return 1;
}

fn nStateChanged(_: *Notify, _: ?[*:0]const u16, _: u32) callconv(.winapi) w.HRESULT {
    return 0;
}

fn nDeviceId(_: *Notify, _: ?[*:0]const u16) callconv(.winapi) w.HRESULT {
    return 0;
}

fn nDefaultChanged(_: *Notify, flow: u32, role: u32, _: ?[*:0]const u16) callconv(.winapi) w.HRESULT {
    if (flow == E_RENDER and role == E_CONSOLE) {
        if (reopen_event) |e| _ = w.SetEvent(e);
    }
    return 0;
}

fn nPropertyChanged(_: *Notify, _: ?[*:0]const u16, _: PropertyKey) callconv(.winapi) w.HRESULT {
    return 0;
}

const notify_vtbl: NotifyVtbl = .{
    .QueryInterface = nQueryInterface,
    .AddRef = nAddRef,
    .Release = nRelease,
    .OnDeviceStateChanged = nStateChanged,
    .OnDeviceAdded = nDeviceId,
    .OnDeviceRemoved = nDeviceId,
    .OnDefaultDeviceChanged = nDefaultChanged,
    .OnPropertyValueChanged = nPropertyChanged,
};

var notify: Notify = .{ .vtbl = &notify_vtbl };

var thread: ?w.HANDLE = null;
var stop_event: ?w.HANDLE = null;
var ready_event: ?w.HANDLE = null;
var reopen_event: ?w.HANDLE = null;
var callback: ?api.AudioCallback = null;
var user_ptr: ?*anyopaque = null;
var init_status: i32 = api.ERR_FAILED;
var info: api.AudioInfo = .{ .sample_rate = 0, .channels = 0, .period_frames = 0 };

const Stream = struct {
    device: ?Obj = null,
    client: ?Obj = null,
    render: ?Obj = null,
    frames: u32 = 0,
    rate: u32 = 0,
    period: u32 = 0,

    fn close(s: *Stream) void {
        if (s.client) |c| _ = vt(ClientVtbl, c).Stop(c);
        if (s.render) |r| w.release(r);
        if (s.client) |c| w.release(c);
        if (s.device) |d| w.release(d);
        s.* = .{};
    }

    fn mixRate(client: Obj) u32 {
        var mix: ?*WaveFormatEx = null;
        if (!w.succeeded(vt(ClientVtbl, client).GetMixFormat(client, &mix))) return 0;
        const m = mix orelse return 0;
        const rate = m.nSamplesPerSec;
        w.CoTaskMemFree(m);
        return rate;
    }

    fn open(s: *Stream, enumerator: Obj, event: w.HANDLE, want_rate: u32) i32 {
        s.close();
        var dev: ?*anyopaque = null;
        if (!w.succeeded(vt(EnumeratorVtbl, enumerator).GetDefaultAudioEndpoint(enumerator, E_RENDER, E_CONSOLE, &dev))) return api.ERR_UNSUPPORTED;
        const d = dev orelse return api.ERR_UNSUPPORTED;
        s.device = d;
        var cl: ?*anyopaque = null;
        if (!w.succeeded(vt(DeviceVtbl, d).Activate(d, &IID_IAudioClient, w.CLSCTX_ALL, null, &cl))) return s.fail();
        const c = cl orelse return s.fail();
        s.client = c;
        const rate = if (want_rate != 0) want_rate else mixRate(c);
        if (rate == 0 or rate > MAX_RATE) return s.fail();
        const fmt: WaveFormatExtensible = .{
            .format = .{
                .wFormatTag = WAVE_FORMAT_EXTENSIBLE,
                .nChannels = CHANNELS,
                .nSamplesPerSec = rate,
                .nAvgBytesPerSec = rate * CHANNELS * 4,
                .nBlockAlign = CHANNELS * 4,
                .wBitsPerSample = 32,
                .cbSize = @sizeOf(WaveFormatExtensible) - @sizeOf(WaveFormatEx),
            },
            .wValidBitsPerSample = 32,
            .dwChannelMask = SPEAKER_STEREO,
            .subFormat = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
        };
        const cv = vt(ClientVtbl, c);
        const flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        if (!w.succeeded(cv.Initialize(c, AUDCLNT_SHAREMODE_SHARED, flags, BUFFER_HNS, 0, &fmt.format, null))) return s.fail();
        var frames: u32 = 0;
        if (!w.succeeded(cv.GetBufferSize(c, &frames)) or frames == 0) return s.fail();
        var period_hns: i64 = 0;
        if (!w.succeeded(cv.GetDevicePeriod(c, &period_hns, null))) period_hns = 100_000;
        if (!w.succeeded(cv.SetEventHandle(c, event))) return s.fail();
        var rc: ?*anyopaque = null;
        if (!w.succeeded(cv.GetService(c, &IID_IAudioRenderClient, &rc))) return s.fail();
        const r = rc orelse return s.fail();
        s.render = r;
        s.frames = frames;
        s.rate = rate;
        const p: u64 = @intCast(std.math.clamp(period_hns, 1, 10_000_000));
        s.period = @intCast(@min(p * rate / 10_000_000, frames));
        var data: ?[*]u8 = null;
        if (w.succeeded(vt(RenderVtbl, r).GetBuffer(r, frames, &data))) {
            _ = vt(RenderVtbl, r).ReleaseBuffer(r, frames, AUDCLNT_BUFFERFLAGS_SILENT);
        }
        if (!w.succeeded(cv.Start(c))) return s.fail();
        return api.OK;
    }

    fn fail(s: *Stream) i32 {
        s.close();
        return api.ERR_FAILED;
    }

    fn lost(hr: w.HRESULT) bool {
        return hr == AUDCLNT_E_DEVICE_INVALIDATED or hr == AUDCLNT_E_SERVICE_NOT_RUNNING;
    }

    fn feed(s: *Stream) bool {
        const c = s.client orelse return false;
        const r = s.render orelse return false;
        const cb = callback orelse return true;
        var pad: u32 = 0;
        if (!w.succeeded(vt(ClientVtbl, c).GetCurrentPadding(c, &pad))) return false;
        if (pad >= s.frames) return true;
        const n = s.frames - pad;
        var data: ?[*]u8 = null;
        const hr = vt(RenderVtbl, r).GetBuffer(r, n, &data);
        if (!w.succeeded(hr)) return !lost(hr);
        const p = data orelse {
            _ = vt(RenderVtbl, r).ReleaseBuffer(r, n, AUDCLNT_BUFFERFLAGS_SILENT);
            return true;
        };
        cb(user_ptr, @ptrCast(@alignCast(p)), n, CHANNELS);
        return !lost(vt(RenderVtbl, r).ReleaseBuffer(r, n, 0));
    }
};

const AvSetFn = *const fn ([*:0]const u16, *u32) callconv(.winapi) ?w.HANDLE;
const AvRevertFn = *const fn (w.HANDLE) callconv(.winapi) w.BOOL;

const MmTask = struct {
    lib: ?w.HMODULE = null,
    task: ?w.HANDLE = null,
    revert: ?AvRevertFn = null,

    fn begin() MmTask {
        var t: MmTask = .{};
        if (w.LoadLibraryW(w.utf16("avrt.dll"))) |m| {
            t.lib = m;
            t.revert = w.loadProc(AvRevertFn, m, "AvRevertMmThreadCharacteristics");
            if (w.loadProc(AvSetFn, m, "AvSetMmThreadCharacteristicsW")) |set| {
                var index: u32 = 0;
                t.task = set(w.utf16("Games"), &index);
            }
        }
        if (t.task == null) _ = w.SetThreadPriority(w.GetCurrentThread(), w.THREAD_PRIORITY_TIME_CRITICAL);
        return t;
    }

    fn end(t: *MmTask) void {
        if (t.task) |h| {
            if (t.revert) |rv| _ = rv(h);
        }
        if (t.lib) |m| _ = w.FreeLibrary(m);
        t.* = .{};
    }
};

fn run(enumerator: Obj, stop: w.HANDLE, reopen: w.HANDLE, event: w.HANDLE) void {
    var s: Stream = .{};
    var status = s.open(enumerator, event, ENGINE_RATE);
    if (status != api.OK) status = s.open(enumerator, event, 0);
    init_status = status;
    if (status == api.OK) info = .{ .sample_rate = s.rate, .channels = CHANNELS, .period_frames = s.period };
    const rate = s.rate;
    if (ready_event) |e| _ = w.SetEvent(e);
    if (status != api.OK) return;

    const handles = [_]w.HANDLE{ stop, event, reopen };
    var want_reopen = false;
    var retry_at: u64 = 0;
    while (true) {
        const r = w.WaitForMultipleObjects(handles.len, &handles, 0, 200);
        if (r == w.WAIT_OBJECT_0) break;
        if (r == w.WAIT_OBJECT_0 + 2) want_reopen = true;
        if (want_reopen or s.client == null) {
            const now = w.GetTickCount64();
            if (now < retry_at) continue;
            if (s.open(enumerator, event, rate) == api.OK) {
                want_reopen = false;
            } else {
                retry_at = now + RETRY_MS;
                continue;
            }
        }
        if (!s.feed()) {
            s.close();
            want_reopen = true;
        }
    }
    s.close();
}

fn threadMain(_: ?*anyopaque) callconv(.winapi) u32 {
    const co = w.CoInitializeEx(null, w.COINIT_MULTITHREADED);
    var mm = MmTask.begin();
    init_status = api.ERR_UNSUPPORTED;
    const stop = stop_event;
    const reopen = reopen_event;
    const event = w.CreateEventW(null, 0, 0, null);
    var en: ?*anyopaque = null;
    if (w.succeeded(co) and stop != null and reopen != null and event != null) {
        _ = w.CoCreateInstance(&CLSID_MMDeviceEnumerator, null, w.CLSCTX_ALL, &IID_IMMDeviceEnumerator, &en);
    }
    if (en) |e| {
        const ev = vt(EnumeratorVtbl, e);
        const registered = w.succeeded(ev.RegisterEndpointNotificationCallback(e, &notify));
        if (stop) |st| if (reopen) |ro| if (event) |bev| run(e, st, ro, bev);
        if (registered) _ = ev.UnregisterEndpointNotificationCallback(e, &notify);
        w.release(e);
    }
    if (event) |e| _ = w.CloseHandle(e);
    if (ready_event) |e| _ = w.SetEvent(e);
    mm.end();
    if (w.succeeded(co)) w.CoUninitialize();
    return 0;
}

fn closeEvents() void {
    inline for (.{ &stop_event, &ready_event, &reopen_event }) |p| {
        if (p.*) |h| _ = w.CloseHandle(h);
        p.* = null;
    }
}

pub fn open(cb: api.AudioCallback, user: ?*anyopaque, out: *api.AudioInfo) i32 {
    out.* = .{ .sample_rate = 0, .channels = 0, .period_frames = 0 };
    if (thread != null) return api.ERR_FAILED;
    stop_event = w.CreateEventW(null, 1, 0, null);
    ready_event = w.CreateEventW(null, 1, 0, null);
    reopen_event = w.CreateEventW(null, 0, 0, null);
    if (stop_event == null or ready_event == null or reopen_event == null) {
        closeEvents();
        return api.ERR_FAILED;
    }
    callback = cb;
    user_ptr = user;
    init_status = api.ERR_FAILED;
    info = .{ .sample_rate = 0, .channels = 0, .period_frames = 0 };
    const t = w.CreateThread(null, 0, threadMain, null, 0, null) orelse {
        closeEvents();
        return api.ERR_FAILED;
    };
    thread = t;
    if (ready_event) |e| _ = w.WaitForSingleObject(e, w.INFINITE);
    if (init_status != api.OK) {
        const status = init_status;
        close();
        return status;
    }
    out.* = info;
    return api.OK;
}

pub fn close() void {
    const t = thread orelse return;
    if (stop_event) |e| _ = w.SetEvent(e);
    _ = w.WaitForSingleObject(t, w.INFINITE);
    _ = w.CloseHandle(t);
    thread = null;
    closeEvents();
    callback = null;
    user_ptr = null;
}
