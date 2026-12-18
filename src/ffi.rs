use std::ffi::c_void;

pub const OK: i32 = 0;

pub const WINDOW_WINDOWED: u32 = 0;
pub const WINDOW_BORDERLESS: u32 = 1;

pub const EV_CLOSE: u32 = 1;
pub const EV_RESIZE: u32 = 2;
pub const EV_KEY_DOWN: u32 = 3;
pub const EV_KEY_UP: u32 = 4;
pub const EV_CHAR: u32 = 5;
pub const EV_MOUSE_DELTA: u32 = 6;
pub const EV_MOUSE_BUTTON: u32 = 7;
pub const EV_WHEEL: u32 = 8;
pub const EV_FOCUS: u32 = 9;
pub const EV_CURSOR: u32 = 10;

pub const CURSOR_NORMAL: u32 = 0;
pub const CURSOR_CAPTURED: u32 = 1;

pub const BACKEND_AUTO: u32 = 0;
pub const BACKEND_D3D10: u32 = 1;
pub const BACKEND_GL33: u32 = 2;
pub const BACKEND_D3D9: u32 = 3;

pub const BUF_VERTEX: u32 = 0;
pub const BUF_INDEX16: u32 = 1;
pub const BUF_INDEX32: u32 = 2;

pub const FMT_RGBA8: u32 = 0;
pub const FMT_R8: u32 = 1;
pub const FMT_RGBA16F: u32 = 2;
pub const FMT_R32F: u32 = 3;

pub const LAYOUT_STATIC: u32 = 0;
pub const LAYOUT_STATIC_INST: u32 = 1;
pub const LAYOUT_SKIN: u32 = 2;
pub const LAYOUT_UI: u32 = 3;

pub const SAMPLER_LINEAR_WRAP: u32 = 0;
pub const SAMPLER_LINEAR_CLAMP: u32 = 1;
pub const SAMPLER_POINT_CLAMP: u32 = 2;
pub const SAMPLER_ANISO_WRAP: u32 = 3;

pub const BLEND_OPAQUE: u32 = 0;
pub const BLEND_ALPHA: u32 = 1;
pub const BLEND_ADD: u32 = 2;
pub const BLEND_PREMUL: u32 = 3;

pub const DEPTH_WRITE: u32 = 0;
pub const DEPTH_TEST: u32 = 1;
pub const DEPTH_OFF: u32 = 2;

pub const CULL_BACK: u32 = 0;
pub const CULL_NONE: u32 = 1;
pub const CULL_FRONT: u32 = 2;

pub const STAGE_VS: u32 = 0;
pub const STAGE_PS: u32 = 1;

pub const CLEAR_COLOR: u32 = 1;
pub const CLEAR_DEPTH: u32 = 2;

pub const MAX_VS_CONSTS: u32 = 224;
pub const MAX_PS_CONSTS: u32 = 64;
pub const MAX_TEXTURE_SLOTS: u32 = 8;

#[repr(C)]
pub struct WindowDesc {
    pub width: u32,
    pub height: u32,
    pub mode: u32,
    pub title: *const u16,
    pub title_len: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Event {
    pub kind: u32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Gamepad {
    pub connected: u32,
    pub buttons: u32,
    pub lt: f32,
    pub rt: f32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct AudioInfo {
    pub sample_rate: u32,
    pub channels: u32,
    pub period_frames: u32,
}

pub type AudioCallback = extern "C" fn(user: *mut c_void, out: *mut f32, frames: u32, channels: u32);

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct FontMetrics {
    pub ascent: i32,
    pub descent: i32,
    pub line_gap: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Glyph {
    pub width: u32,
    pub height: u32,
    pub bearing_x: i32,
    pub bearing_y: i32,
    pub advance: i32,
}

#[repr(C)]
pub struct GfxDesc {
    pub width: u32,
    pub height: u32,
    pub vsync: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Caps {
    pub backend: u32,
    pub max_texture: u32,
    pub float_targets: u32,
    pub instancing: u32,
    pub vram_mb: u32,
    pub adapter: [u8; 128],
}

impl Default for Caps {
    fn default() -> Self {
        Self { backend: 0, max_texture: 0, float_targets: 0, instancing: 0, vram_mb: 0, adapter: [0; 128] }
    }
}

impl Caps {
    pub fn adapter_name(&self) -> String {
        let end = self.adapter.iter().position(|&b| b == 0).unwrap_or(self.adapter.len());
        String::from_utf8_lossy(self.adapter.get(..end).unwrap_or(&[])).into_owned()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Draw {
    pub vertex_buffer: u32,
    pub index_buffer: u32,
    pub instance_buffer: u32,
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    pub instance_count: u32,
    pub instance_offset: u32,
}

unsafe extern "C" {
    fn mn_platform_init(desc: *const WindowDesc) -> i32;
    fn mn_platform_shutdown();
    fn mn_poll_events(out: *mut Event, cap: u32) -> u32;
    fn mn_window_size(w: *mut u32, h: *mut u32);
    fn mn_set_cursor_mode(mode: u32);
    fn mn_set_window_mode(mode: u32);
    fn mn_time_ns() -> u64;
    fn mn_error_box(text: *const u16, len: u32);
    fn mn_gamepad_state(index: u32, out: *mut Gamepad) -> i32;
    fn mn_gamepad_rumble(index: u32, low: f32, high: f32);
    fn mn_audio_open(cb: AudioCallback, user: *mut c_void, out: *mut AudioInfo) -> i32;
    fn mn_audio_close();
    fn mn_font_open(face: *const u16, face_len: u32, px: i32, weight: u32, out: *mut FontMetrics) -> i32;
    fn mn_font_glyph(font: i32, codepoint: u32, out: *mut Glyph, pixels: *mut u8, cap: u32) -> i32;
    fn mn_font_close(font: i32);

    fn mn_gfx_init(pref: u32, desc: *const GfxDesc, caps: *mut Caps) -> i32;
    fn mn_gfx_shutdown();
    fn mn_gfx_error(buf: *mut u8, cap: u32) -> u32;
    fn mn_gfx_resize(w: u32, h: u32);
    fn mn_frame_begin() -> i32;
    fn mn_frame_end(vsync: u32) -> i32;
    fn mn_buffer_create(kind: u32, size: u32, data: *const u8, dynamic: u32) -> u32;
    fn mn_buffer_update(h: u32, offset: u32, size: u32, data: *const u8);
    fn mn_buffer_destroy(h: u32);
    fn mn_texture_create(w: u32, h: u32, format: u32, mips: u32, data: *const u8) -> u32;
    fn mn_texture_update(t: u32, x: u32, y: u32, w: u32, h: u32, data: *const u8);
    fn mn_texture_destroy(t: u32);
    fn mn_target_create(w: u32, h: u32, format: u32, depth: u32) -> u32;
    fn mn_target_texture(t: u32) -> u32;
    fn mn_target_destroy(t: u32);
    fn mn_program_create(layout: u32, vs: *const u8, vs_len: u32, ps: *const u8, ps_len: u32) -> u32;
    fn mn_program_destroy(h: u32);
    fn mn_begin_pass(target: u32, clear: u32, rgba: *const [f32; 4], depth: f32);
    fn mn_viewport(x: i32, y: i32, w: u32, h: u32);
    fn mn_scissor(x: i32, y: i32, w: u32, h: u32);
    fn mn_bind_program(h: u32);
    fn mn_constants(stage: u32, first: u32, count: u32, data: *const f32);
    fn mn_bind_texture(slot: u32, tex: u32, sampler: u32);
    fn mn_render_state(blend: u32, depth: u32, cull: u32);
    fn mn_draw(d: *const Draw);
    fn mn_screenshot(out: *mut u8, cap: u32, w: *mut u32, h: *mut u32) -> i32;
}

fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

pub fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub struct Platform {
    _private: (),
}

impl Platform {
    pub fn open(title: &str, width: u32, height: u32, mode: u32) -> Option<Platform> {
        let t = utf16(title);
        let desc = WindowDesc { width, height, mode, title: t.as_ptr(), title_len: len32(t.len()) };
        // SAFETY: desc and the title buffer outlive the call.
        let r = unsafe { mn_platform_init(&desc) };
        (r == OK).then_some(Platform { _private: () })
    }

    pub fn poll(&self, out: &mut Vec<Event>) {
        out.clear();
        let mut buf = [Event::default(); 128];
        loop {
            // SAFETY: buf has room for the given capacity.
            let n = unsafe { mn_poll_events(buf.as_mut_ptr(), len32(buf.len())) } as usize;
            out.extend_from_slice(buf.get(..n.min(buf.len())).unwrap_or(&[]));
            if n < buf.len() {
                break;
            }
        }
    }

    pub fn window_size(&self) -> (u32, u32) {
        let (mut w, mut h) = (0, 0);
        // SAFETY: valid out pointers.
        unsafe { mn_window_size(&mut w, &mut h) };
        (w, h)
    }

    pub fn set_cursor_mode(&self, mode: u32) {
        // SAFETY: plain value call.
        unsafe { mn_set_cursor_mode(mode) }
    }

    pub fn set_window_mode(&self, mode: u32) {
        // SAFETY: plain value call.
        unsafe { mn_set_window_mode(mode) }
    }

    pub fn time_ns(&self) -> u64 {
        // SAFETY: no arguments.
        unsafe { mn_time_ns() }
    }

    pub fn error_box(&self, text: &str) {
        let t = utf16(text);
        // SAFETY: pointer and length describe t.
        unsafe { mn_error_box(t.as_ptr(), len32(t.len())) }
    }

    pub fn gamepad(&self, index: u32) -> Option<Gamepad> {
        let mut g = Gamepad::default();
        // SAFETY: valid out pointer.
        let r = unsafe { mn_gamepad_state(index, &mut g) };
        (r == OK && g.connected != 0).then_some(g)
    }

    pub fn rumble(&self, index: u32, low: f32, high: f32) {
        // SAFETY: plain value call.
        unsafe { mn_gamepad_rumble(index, low, high) }
    }

    /// # Safety
    /// `user` must stay valid and safe to use from the audio thread until `audio_close` returns.
    pub unsafe fn audio_open(&self, cb: AudioCallback, user: *mut c_void) -> Option<AudioInfo> {
        let mut info = AudioInfo::default();
        // SAFETY: the caller guarantees `user`.
        let r = unsafe { mn_audio_open(cb, user, &mut info) };
        (r == OK).then_some(info)
    }

    pub fn audio_close(&self) {
        // SAFETY: no arguments.
        unsafe { mn_audio_close() }
    }

    pub fn font_open(&self, face: &str, px: i32, weight: u32) -> Option<(i32, FontMetrics)> {
        let f = utf16(face);
        let mut m = FontMetrics::default();
        // SAFETY: pointer and length describe f.
        let id = unsafe { mn_font_open(f.as_ptr(), len32(f.len()), px, weight, &mut m) };
        (id > 0).then_some((id, m))
    }

    pub fn font_glyph(&self, font: i32, codepoint: u32, pixels: &mut Vec<u8>) -> Option<Glyph> {
        let mut g = Glyph::default();
        // SAFETY: a null pixel pointer asks only for metrics.
        let r = unsafe { mn_font_glyph(font, codepoint, &mut g, std::ptr::null_mut(), 0) };
        if r != OK {
            return None;
        }
        let need = (g.width as usize).saturating_mul(g.height as usize);
        pixels.clear();
        pixels.resize(need, 0);
        if need > 0 {
            // SAFETY: pixels holds `need` bytes.
            let r = unsafe { mn_font_glyph(font, codepoint, &mut g, pixels.as_mut_ptr(), len32(need)) };
            if r != OK {
                return None;
            }
        }
        Some(g)
    }

    pub fn font_close(&self, font: i32) {
        // SAFETY: plain value call.
        unsafe { mn_font_close(font) }
    }
}

impl Drop for Platform {
    fn drop(&mut self) {
        // SAFETY: the platform was initialised by `open`.
        unsafe { mn_platform_shutdown() }
    }
}

pub struct Gfx {
    pub backend: u32,
    pub caps: Caps,
}

pub fn gfx_error() -> String {
    let mut buf = [0u8; 1024];
    // SAFETY: buf has the given capacity.
    let n = unsafe { mn_gfx_error(buf.as_mut_ptr(), len32(buf.len())) } as usize;
    String::from_utf8_lossy(buf.get(..n.min(buf.len())).unwrap_or(&[])).into_owned()
}

impl Gfx {
    pub fn init(_platform: &Platform, pref: u32, width: u32, height: u32, vsync: bool) -> Result<Gfx, String> {
        let desc = GfxDesc { width, height, vsync: u32::from(vsync) };
        let mut caps = Caps::default();
        // SAFETY: valid pointers for the duration of the call.
        let r = unsafe { mn_gfx_init(pref, &desc, &mut caps) };
        match u32::try_from(r) {
            Ok(backend) if backend > 0 => Ok(Gfx { backend, caps }),
            _ => Err(gfx_error()),
        }
    }

    pub fn resize(&self, w: u32, h: u32) {
        // SAFETY: plain value call.
        unsafe { mn_gfx_resize(w, h) }
    }

    pub fn frame_begin(&self) -> bool {
        // SAFETY: no arguments.
        unsafe { mn_frame_begin() == OK }
    }

    pub fn frame_end(&self, vsync: bool) -> bool {
        // SAFETY: plain value call.
        unsafe { mn_frame_end(u32::from(vsync)) == OK }
    }

    pub fn buffer_create(&self, kind: u32, bytes: &[u8], dynamic: bool) -> u32 {
        // SAFETY: pointer and length describe bytes.
        unsafe { mn_buffer_create(kind, len32(bytes.len()), bytes.as_ptr(), u32::from(dynamic)) }
    }

    pub fn buffer_create_empty(&self, kind: u32, size: u32) -> u32 {
        // SAFETY: a null pointer creates an uninitialised dynamic buffer.
        unsafe { mn_buffer_create(kind, size, std::ptr::null(), 1) }
    }

    pub fn buffer_update(&self, h: u32, offset: u32, bytes: &[u8]) {
        // SAFETY: pointer and length describe bytes.
        unsafe { mn_buffer_update(h, offset, len32(bytes.len()), bytes.as_ptr()) }
    }

    pub fn buffer_destroy(&self, h: u32) {
        // SAFETY: plain value call.
        unsafe { mn_buffer_destroy(h) }
    }

    pub fn texture_create(&self, w: u32, h: u32, format: u32, mips: u32, data: Option<&[u8]>) -> u32 {
        let p = data.map_or(std::ptr::null(), <[u8]>::as_ptr);
        // SAFETY: data, when present, holds every mip level tightly packed.
        unsafe { mn_texture_create(w, h, format, mips, p) }
    }

    pub fn texture_update(&self, t: u32, x: u32, y: u32, w: u32, h: u32, data: &[u8]) {
        // SAFETY: data holds w*h texels of the texture's format.
        unsafe { mn_texture_update(t, x, y, w, h, data.as_ptr()) }
    }

    pub fn texture_destroy(&self, t: u32) {
        // SAFETY: plain value call.
        unsafe { mn_texture_destroy(t) }
    }

    pub fn target_create(&self, w: u32, h: u32, format: u32, depth: bool) -> u32 {
        // SAFETY: plain value call.
        unsafe { mn_target_create(w, h, format, u32::from(depth)) }
    }

    pub fn target_texture(&self, t: u32) -> u32 {
        // SAFETY: plain value call.
        unsafe { mn_target_texture(t) }
    }

    pub fn target_destroy(&self, t: u32) {
        // SAFETY: plain value call.
        unsafe { mn_target_destroy(t) }
    }

    pub fn program_create(&self, layout: u32, vs: &str, ps: &str) -> Result<u32, String> {
        // SAFETY: pointers and lengths describe the sources.
        let h = unsafe { mn_program_create(layout, vs.as_ptr(), len32(vs.len()), ps.as_ptr(), len32(ps.len())) };
        if h == 0 { Err(gfx_error()) } else { Ok(h) }
    }

    pub fn program_destroy(&self, h: u32) {
        // SAFETY: plain value call.
        unsafe { mn_program_destroy(h) }
    }

    pub fn begin_pass(&self, target: u32, clear: u32, rgba: [f32; 4], depth: f32) {
        // SAFETY: rgba lives on the stack for the call.
        unsafe { mn_begin_pass(target, clear, &rgba, depth) }
    }

    pub fn viewport(&self, x: i32, y: i32, w: u32, h: u32) {
        // SAFETY: plain value call.
        unsafe { mn_viewport(x, y, w, h) }
    }

    pub fn scissor(&self, x: i32, y: i32, w: u32, h: u32) {
        // SAFETY: plain value call.
        unsafe { mn_scissor(x, y, w, h) }
    }

    pub fn bind_program(&self, h: u32) {
        // SAFETY: plain value call.
        unsafe { mn_bind_program(h) }
    }

    pub fn constants(&self, stage: u32, first: u32, data: &[[f32; 4]]) {
        let max = if stage == STAGE_VS { MAX_VS_CONSTS } else { MAX_PS_CONSTS };
        let count = len32(data.len()).min(max.saturating_sub(first));
        if count == 0 {
            return;
        }
        // SAFETY: count vec4s are readable from data.
        unsafe { mn_constants(stage, first, count, data.as_ptr().cast::<f32>()) }
    }

    pub fn bind_texture(&self, slot: u32, tex: u32, sampler: u32) {
        // SAFETY: plain value call.
        unsafe { mn_bind_texture(slot, tex, sampler) }
    }

    pub fn render_state(&self, blend: u32, depth: u32, cull: u32) {
        // SAFETY: plain value call.
        unsafe { mn_render_state(blend, depth, cull) }
    }

    pub fn draw(&self, d: &Draw) {
        // SAFETY: d is a valid reference.
        unsafe { mn_draw(d) }
    }

    pub fn screenshot(&self) -> Option<(u32, u32, Vec<u8>)> {
        let (mut w, mut h) = (0u32, 0u32);
        // SAFETY: a zero capacity only queries the size.
        unsafe { mn_screenshot(std::ptr::null_mut(), 0, &mut w, &mut h) };
        let need = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if need == 0 {
            return None;
        }
        let mut buf = vec![0u8; need];
        // SAFETY: buf holds `need` bytes.
        let r = unsafe { mn_screenshot(buf.as_mut_ptr(), len32(need), &mut w, &mut h) };
        (r == OK).then_some((w, h, buf))
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        // SAFETY: the backend was initialised by `init`.
        unsafe { mn_gfx_shutdown() }
    }
}
