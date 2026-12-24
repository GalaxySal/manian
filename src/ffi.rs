use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Event {
    pub kind: u32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Pad {
    pub packet: u32,
    pub buttons: u16,
    pub lt: u8,
    pub rt: u8,
    pub lx: i16,
    pub ly: i16,
    pub rx: i16,
    pub ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Glyph {
    pub w: u32,
    pub h: u32,
    pub x: i32,
    pub y: i32,
    pub advance: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DrawArgs {
    pub vertices: u32,
    pub indices: u32,
    pub first: u32,
    pub count: u32,
    pub base: u32,
    pub instances: u32,
    pub instance_first: u32,
    pub instance_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nrm: [u8; 4],
    pub uv: [f32; 2],
    pub col: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SkinVertex {
    pub v: Vertex,
    pub bones: [u8; 4],
    pub weights: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Instance {
    pub rows: [[f32; 4]; 3],
    pub tint: [f32; 4],
}

/// # Safety
/// Implementors are `repr(C)` plain data without padding.
pub unsafe trait Pod: Copy {}
unsafe impl Pod for Vertex {}
unsafe impl Pod for SkinVertex {}
unsafe impl Pod for Instance {}
unsafe impl Pod for u8 {}
unsafe impl Pod for u16 {}
unsafe impl Pod for u32 {}
unsafe impl Pod for f32 {}

fn bytes<T: Pod>(data: &[T]) -> (*const u8, u32) {
    (data.as_ptr().cast(), size_of_val(data) as u32)
}

pub type AudioFill = extern "C" fn(*mut f32, u32);

unsafe extern "C" {
    fn mn_open(w: i32, h: i32, full: u32) -> u32;
    fn mn_mode(w: i32, h: i32, full: u32);
    fn mn_size(out: *mut [u32; 2]);
    fn mn_poll(out: *mut Event, cap: u32) -> u32;
    fn mn_capture(on: u32);
    fn mn_gamepad(out: *mut Pad) -> u32;
    fn mn_audio_open(cb: AudioFill) -> u32;
    fn mn_audio_close();
    fn mn_font_add(bytes: *const u8, len: u32);
    fn mn_font_open(face: *const u16, px: i32, weight: i32, ascent: *mut i32, line: *mut i32) -> u32;
    fn mn_font_glyph(font: u32, code: u32, out: *mut Glyph, pixels: *mut u8, cap: u32) -> u32;
    fn mn_gfx_init(pref: u32) -> u32;
    fn mn_gfx_shutdown();
    fn mn_error(out: *mut u8, cap: u32) -> u32;
    fn mn_resize(w: u32, h: u32) -> u32;
    fn mn_buffer(kind: u32, size: u32, data: *const u8, dynamic: u32) -> u32;
    fn mn_buffer_update(h: u32, off: u32, data: *const u8, size: u32);
    fn mn_buffer_free(h: u32);
    fn mn_texture(w: u32, h: u32, format: u32, mips: u32, data: *const u8) -> u32;
    fn mn_texture_update(h: u32, x: u32, y: u32, w: u32, th: u32, data: *const u8);
    fn mn_target(w: u32, h: u32, format: u32) -> u32;
    fn mn_target_texture(h: u32) -> u32;
    fn mn_target_free(h: u32);
    fn mn_texture_free(h: u32);
    fn mn_compile(sm4: u32, pixel: u32, src: *const u8, len: u32, out: *mut u8, cap: u32) -> i32;
    fn mn_program(layout: u32, vs: *const u8, vn: u32, ps: *const u8, pn: u32) -> u32;
    fn mn_pass(target: u32, clear: u32, color: *const [f32; 4]);
    fn mn_viewport(x: i32, y: i32, w: i32, h: i32, near: f32, far: f32);
    fn mn_scissor(x: i32, y: i32, w: i32, h: i32);
    fn mn_constants(stage: u32, first: u32, count: u32, data: *const f32);
    fn mn_bind(slot: u32, texture: u32, sampler: u32);
    fn mn_state(blend: u32, depth: u32, cull: u32);
    fn mn_use(program: u32);
    fn mn_draw(args: *const DrawArgs);
    fn mn_present(vsync: u32) -> u32;
    fn mn_readback(out: *mut u8, cap: u32) -> u32;
    fn timeBeginPeriod(ms: u32) -> u32;
}
#[link(name = "winmm")]
unsafe extern "C" {}

pub fn open(w: i32, h: i32, full: bool) -> bool {
    unsafe {
        timeBeginPeriod(1);
        mn_open(w, h, full.into()) != 0
    }
}
pub fn set_mode(w: i32, h: i32, full: bool) {
    unsafe { mn_mode(w, h, full.into()) }
}
pub fn size() -> [u32; 2] {
    let mut s = [1; 2];
    unsafe { mn_size(&mut s) };
    s
}
pub fn poll(out: &mut [Event]) -> usize {
    unsafe { mn_poll(out.as_mut_ptr(), out.len() as u32) as usize }
}
pub fn capture(on: bool) {
    unsafe { mn_capture(on.into()) }
}
pub fn gamepad() -> Option<Pad> {
    let mut p = Pad::default();
    (unsafe { mn_gamepad(&mut p) } != 0).then_some(p)
}
pub fn audio_open(cb: AudioFill) -> bool {
    unsafe { mn_audio_open(cb) != 0 }
}
pub fn audio_close() {
    unsafe { mn_audio_close() }
}
/// # Safety
/// `ptr` must address `frames * 2` writable floats, as the audio callback receives them.
pub unsafe fn audio_slice<'a>(ptr: *mut f32, frames: u32) -> &'a mut [f32] {
    unsafe { std::slice::from_raw_parts_mut(ptr, frames as usize * 2) }
}
/// Lends a font file to this program only.
pub fn font_add(file: &'static [u8]) {
    // Windows takes a copy, but wants to read it from an even address.
    let even: Vec<u64> = file.chunks(8).map(|c| c.iter().rev().fold(0, |v, b| v << 8 | u64::from(*b))).collect();
    unsafe { mn_font_add(even.as_ptr().cast(), file.len() as u32) }
}
pub fn font_open(face: &str, px: i32, weight: i32) -> (u32, i32, i32) {
    let wide: Vec<u16> = face.encode_utf16().chain([0]).collect();
    let (mut asc, mut line) = (0, 0);
    let h = unsafe { mn_font_open(wide.as_ptr(), px, weight, &mut asc, &mut line) };
    (h, asc, line)
}
pub fn font_glyph(font: u32, code: u32, pixels: &mut [u8]) -> Option<Glyph> {
    let mut g = Glyph::default();
    (unsafe { mn_font_glyph(font, code, &mut g, pixels.as_mut_ptr(), pixels.len() as u32) } != 0).then_some(g)
}
pub fn gfx_init(pref: u32) -> u32 {
    unsafe { mn_gfx_init(pref) }
}
pub fn gfx_shutdown() {
    unsafe { mn_gfx_shutdown() }
}
pub fn error() -> String {
    let mut b = vec![0u8; 2048];
    let n = unsafe { mn_error(b.as_mut_ptr(), b.len() as u32) };
    b.truncate(n as usize);
    String::from_utf8_lossy(&b).into_owned()
}
pub fn resize(w: u32, h: u32) -> bool {
    unsafe { mn_resize(w, h) != 0 }
}
pub fn buffer<T: Pod>(kind: u32, data: &[T]) -> u32 {
    let (p, n) = bytes(data);
    unsafe { mn_buffer(kind, n, p, 0) }
}
pub fn buffer_dynamic(kind: u32, size: u32) -> u32 {
    unsafe { mn_buffer(kind, size, std::ptr::null(), 1) }
}
pub fn buffer_update<T: Pod>(h: u32, off: u32, data: &[T]) {
    let (p, n) = bytes(data);
    unsafe { mn_buffer_update(h, off, p, n) }
}
pub fn buffer_free(h: u32) {
    unsafe { mn_buffer_free(h) }
}
pub fn texture(w: u32, h: u32, format: u32, mips: u32, data: Option<&[u8]>) -> u32 {
    unsafe { mn_texture(w, h, format, mips, data.map_or(std::ptr::null(), <[u8]>::as_ptr)) }
}
pub fn texture_update(h: u32, x: u32, y: u32, w: u32, th: u32, data: &[u8]) {
    if data.len() >= (w * th) as usize {
        unsafe { mn_texture_update(h, x, y, w, th, data.as_ptr()) }
    }
}
pub fn texture_free(h: u32) {
    unsafe { mn_texture_free(h) }
}
pub fn target(w: u32, h: u32, format: u32) -> u32 {
    unsafe { mn_target(w, h, format) }
}
pub fn target_texture(h: u32) -> u32 {
    unsafe { mn_target_texture(h) }
}
pub fn target_free(h: u32) {
    unsafe { mn_target_free(h) }
}
/// Direct3D bytecode for a shader.
pub fn compile(sm4: bool, pixel: bool, src: &str) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; 1 << 18];
    let n = unsafe { mn_compile(sm4.into(), pixel.into(), src.as_ptr(), src.len() as u32, out.as_mut_ptr(), out.len() as u32) };
    out.truncate(n.unsigned_abs() as usize);
    if n > 0 { Ok(out) } else { Err(String::from_utf8_lossy(&out).into_owned()) }
}
/// Bytecode for Direct3D, source text for OpenGL.
pub fn program(layout: u32, vs: &[u8], ps: &[u8]) -> u32 {
    unsafe { mn_program(layout, vs.as_ptr(), vs.len() as u32, ps.as_ptr(), ps.len() as u32) }
}
pub fn pass(target: u32, clear: u32, color: [f32; 4]) {
    unsafe { mn_pass(target, clear, &color) }
}
/// Draws into a rectangle and into part of the depth range from then on.
pub fn viewport(w: i32, h: i32, [near, far]: [f32; 2]) {
    unsafe { mn_viewport(0, 0, w, h, near, far) }
}
pub fn scissor(x: i32, y: i32, w: i32, h: i32) {
    unsafe { mn_scissor(x, y, w, h) }
}
pub fn constants(stage: u32, first: u32, data: &[[f32; 4]]) {
    unsafe { mn_constants(stage, first, data.len() as u32, data.as_ptr().cast()) }
}
pub fn bind(slot: u32, texture: u32, sampler: u32) {
    unsafe { mn_bind(slot, texture, sampler) }
}
pub fn state(blend: u32, depth: u32, cull: u32) {
    unsafe { mn_state(blend, depth, cull) }
}
pub fn use_program(p: u32) {
    unsafe { mn_use(p) }
}
pub fn draw(args: &DrawArgs) {
    unsafe { mn_draw(args) }
}
pub fn present(vsync: bool) -> bool {
    unsafe { mn_present(vsync.into()) != 0 }
}
pub fn readback(out: &mut [u8]) -> bool {
    unsafe { mn_readback(out.as_mut_ptr(), out.len() as u32) != 0 }
}
pub fn message_box(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(h: *mut c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Manian").as_ptr(), 0x10) };
}
