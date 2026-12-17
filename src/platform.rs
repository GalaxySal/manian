use crate::ffi;
use std::ffi::{CString, c_void};

pub mod vk {
    pub const BACK: u8 = 0x08;
    pub const TAB: u8 = 0x09;
    pub const RETURN: u8 = 0x0D;
    pub const SHIFT: u8 = 0x10;
    pub const CONTROL: u8 = 0x11;
    pub const MENU: u8 = 0x12;
    pub const ESCAPE: u8 = 0x1B;
    pub const SPACE: u8 = 0x20;
    pub const PRIOR: u8 = 0x21;
    pub const NEXT: u8 = 0x22;
    pub const END: u8 = 0x23;
    pub const HOME: u8 = 0x24;
    pub const LEFT: u8 = 0x25;
    pub const UP: u8 = 0x26;
    pub const RIGHT: u8 = 0x27;
    pub const DOWN: u8 = 0x28;
    pub const DELETE: u8 = 0x2E;
    pub const KEY_0: u8 = 0x30;
    pub const KEY_A: u8 = 0x41;
    pub const F1: u8 = 0x70;
    pub const LSHIFT: u8 = 0xA0;
    pub const RSHIFT: u8 = 0xA1;
    pub const LCONTROL: u8 = 0xA2;
    pub const RCONTROL: u8 = 0xA3;
    pub const OEM_3: u8 = 0xC0;

    pub const fn letter(c: u8) -> u8 {
        KEY_A + (c.to_ascii_uppercase().saturating_sub(b'A'))
    }
    pub const fn digit(d: u8) -> u8 {
        KEY_0 + if d > 9 { 9 } else { d }
    }
    pub const fn f(n: u8) -> u8 {
        F1 + if n == 0 {
            0
        } else if n > 12 {
            11
        } else {
            n - 1
        }
    }
}

pub mod pad {
    pub const DPAD_UP: u32 = 0x0001;
    pub const DPAD_DOWN: u32 = 0x0002;
    pub const DPAD_LEFT: u32 = 0x0004;
    pub const DPAD_RIGHT: u32 = 0x0008;
    pub const START: u32 = 0x0010;
    pub const BACK: u32 = 0x0020;
    pub const LEFT_THUMB: u32 = 0x0040;
    pub const RIGHT_THUMB: u32 = 0x0080;
    pub const LEFT_SHOULDER: u32 = 0x0100;
    pub const RIGHT_SHOULDER: u32 = 0x0200;
    pub const A: u32 = 0x1000;
    pub const B: u32 = 0x2000;
    pub const X: u32 = 0x4000;
    pub const Y: u32 = 0x8000;
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub raw: ffi::Input,
}

impl Input {
    pub fn key_down(&self, k: u8) -> bool {
        self.raw.keys_down.get(usize::from(k)).copied().unwrap_or(0) != 0
    }
    pub fn key_pressed(&self, k: u8) -> bool {
        self.raw.keys_pressed.get(usize::from(k)).copied().unwrap_or(0) != 0
    }
    pub fn mouse_down(&self, bit: u32) -> bool {
        self.raw.mouse_buttons & bit != 0
    }
    pub fn mouse_pressed(&self, bit: u32) -> bool {
        self.raw.mouse_pressed & bit != 0
    }
    pub fn mouse_released(&self, bit: u32) -> bool {
        self.raw.mouse_released & bit != 0
    }
    pub fn mouse_delta(&self) -> (f32, f32) {
        (self.raw.mouse_dx, self.raw.mouse_dy)
    }
    pub fn mouse_pos(&self) -> (f32, f32) {
        (self.raw.mouse_x, self.raw.mouse_y)
    }
    pub fn wheel(&self) -> f32 {
        self.raw.wheel
    }
    pub fn text(&self) -> impl Iterator<Item = char> + '_ {
        let n = (self.raw.text_len as usize).min(self.raw.text.len());
        self.raw.text.iter().take(n).filter_map(|&c| char::from_u32(c))
    }
    pub fn size(&self) -> (u32, u32) {
        (self.raw.width, self.raw.height)
    }
    pub fn focused(&self) -> bool {
        self.raw.focused != 0
    }
    pub fn resized(&self) -> bool {
        self.raw.resized != 0
    }
    pub fn pad(&self) -> &ffi::Gamepad {
        &self.raw.gamepad
    }
    pub fn pad_down(&self, bit: u32) -> bool {
        self.raw.gamepad.connected != 0 && self.raw.gamepad.buttons & bit != 0
    }
    pub fn pad_pressed(&self, bit: u32) -> bool {
        self.raw.gamepad.connected != 0 && self.raw.gamepad.pressed & bit != 0
    }
}

pub struct Platform {
    alive: bool,
}

impl Platform {
    pub fn init(title: &str, width: u32, height: u32, fullscreen: bool) -> Result<Platform, String> {
        let t = CString::new(title).map_err(|e| e.to_string())?;
        let cfg = ffi::WindowConfig { width, height, fullscreen: u32::from(fullscreen), pad: 0, title: t.as_ptr() };
        let r = unsafe { ffi::mn_platform_init(&cfg) };
        if r != ffi::OK {
            return Err(format!("window creation failed ({r})"));
        }
        Ok(Platform { alive: true })
    }
    pub fn window_handle(&self) -> *mut c_void {
        unsafe { ffi::mn_platform_window() }
    }
    pub fn poll(&mut self, input: &mut Input) -> bool {
        let alive = unsafe { ffi::mn_platform_poll(&mut input.raw) };
        self.alive = alive != 0;
        self.alive
    }
    pub fn time(&self) -> f64 {
        unsafe { ffi::mn_platform_time() }
    }
    pub fn sleep_ms(&self, ms: u32) {
        unsafe { ffi::mn_platform_sleep_ms(ms) }
    }
    pub fn set_mouse_capture(&self, on: bool) {
        unsafe { ffi::mn_platform_set_mouse_capture(u32::from(on)) }
    }
    pub fn set_fullscreen(&self, on: bool) -> bool {
        unsafe { ffi::mn_platform_set_fullscreen(u32::from(on)) == ffi::OK }
    }
    pub fn set_title(&self, title: &str) {
        if let Ok(t) = CString::new(title) {
            unsafe { ffi::mn_platform_set_title(t.as_ptr()) }
        }
    }
    pub fn rumble(&self, low: f32, high: f32) {
        unsafe { ffi::mn_gamepad_rumble(low.clamp(0.0, 1.0), high.clamp(0.0, 1.0)) }
    }
}

impl Drop for Platform {
    fn drop(&mut self) {
        unsafe { ffi::mn_platform_shutdown() }
    }
}

pub fn message_box(text: &str) {
    if let Ok(t) = CString::new(text.replace('\0', " ")) {
        unsafe { ffi::mn_platform_message(t.as_ptr()) }
    }
}

pub struct AudioOut {
    open: bool,
}

impl AudioOut {
    pub fn open(sample_rate: u32, channels: u32) -> Option<AudioOut> {
        let r = unsafe { ffi::mn_audio_open(sample_rate, channels) };
        (r == ffi::OK).then_some(AudioOut { open: true })
    }
    pub fn write(&self, interleaved: &[f32], channels: u32) -> usize {
        if !self.open || channels == 0 {
            return 0;
        }
        let frames = (interleaved.len() / channels as usize) as u32;
        unsafe { ffi::mn_audio_write(interleaved.as_ptr(), frames) as usize }
    }
    pub fn buffered_frames(&self) -> usize {
        unsafe { ffi::mn_audio_buffered() as usize }
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        if self.open {
            unsafe { ffi::mn_audio_close() }
        }
    }
}

pub struct RasterFont {
    pub atlas_w: u32,
    pub atlas_h: u32,
    pub atlas: Vec<u8>,
    pub glyphs: Vec<ffi::Glyph>,
    pub line_height: f32,
    pub ascent: f32,
}

pub fn rasterize_font(face: &str, pixel_height: u32, weight: u32, codepoints: &[u32], atlas_w: u32, atlas_h: u32) -> Option<RasterFont> {
    let f = CString::new(face).ok()?;
    let mut atlas = vec![0u8; (atlas_w as usize).checked_mul(atlas_h as usize)?];
    let mut glyphs = vec![ffi::Glyph::default(); codepoints.len()];
    let mut desc = ffi::FontDesc {
        face: f.as_ptr(),
        pixel_height,
        weight,
        codepoints: codepoints.as_ptr(),
        count: codepoints.len() as u32,
        atlas_w,
        atlas_h,
        atlas: atlas.as_mut_ptr(),
        glyphs: glyphs.as_mut_ptr(),
        line_height: 0.0,
        ascent: 0.0,
    };
    let r = unsafe { ffi::mn_font_rasterize(&mut desc) };
    (r == ffi::OK).then_some(RasterFont { atlas_w, atlas_h, atlas, glyphs, line_height: desc.line_height, ascent: desc.ascent })
}

pub struct Library {
    handle: u64,
}

impl Library {
    pub fn open(path: &str) -> Option<Library> {
        let p = CString::new(path).ok()?;
        let h = unsafe { ffi::mn_dll_open(p.as_ptr()) };
        (h != 0).then_some(Library { handle: h })
    }
    pub fn symbol(&self, name: &str) -> Option<*const c_void> {
        let n = CString::new(name).ok()?;
        let p = unsafe { ffi::mn_dll_symbol(self.handle, n.as_ptr()) };
        (!p.is_null()).then_some(p)
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        unsafe { ffi::mn_dll_close(self.handle) }
    }
}
