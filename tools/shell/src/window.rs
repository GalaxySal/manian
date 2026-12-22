//! One borderless window that repaints on demand and reports what was clicked.
use crate::paint::{BODY, Canvas, Col, Rect, Theme, fade, wide};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

type Ptr = *mut c_void;

#[repr(C)]
struct Class {
    size: u32,
    style: u32,
    proc: unsafe extern "system" fn(Ptr, u32, usize, isize) -> isize,
    extra: [i32; 2],
    instance: Ptr,
    icon: Ptr,
    cursor: Ptr,
    back: Ptr,
    menu: *const u16,
    name: *const u16,
    small: Ptr,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct Message {
    window: Ptr,
    id: u32,
    a: usize,
    b: isize,
    time: u32,
    at: [i32; 2],
    extra: u32,
}
#[repr(C)]
struct PaintInfo {
    dc: Ptr,
    erase: i32,
    area: Area,
    rest: [i32; 2],
    reserved: [u8; 32],
}
#[link(name = "user32")]
unsafe extern "system" {
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
    fn GetDpiForSystem() -> u32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn RegisterClassExW(c: *const Class) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Ptr, menu: Ptr, instance: Ptr, data: Ptr) -> Ptr;
    fn DefWindowProcW(w: Ptr, m: u32, a: usize, b: isize) -> isize;
    fn GetMessageW(m: *mut Message, w: Ptr, lo: u32, hi: u32) -> i32;
    fn TranslateMessage(m: *const Message) -> i32;
    fn DispatchMessageW(m: *const Message) -> isize;
    fn PostQuitMessage(code: i32);
    fn BeginPaint(w: Ptr, p: *mut PaintInfo) -> Ptr;
    fn EndPaint(w: Ptr, p: *const PaintInfo) -> i32;
    fn InvalidateRect(w: Ptr, r: *const Area, erase: i32) -> i32;
    fn GetClientRect(w: Ptr, r: *mut Area) -> i32;
    fn SetWindowPos(w: Ptr, after: Ptr, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn ShowWindow(w: Ptr, how: i32) -> i32;
    fn SetForegroundWindow(w: Ptr) -> i32;
    fn SetTimer(w: Ptr, id: usize, ms: u32, f: Ptr) -> usize;
    fn LoadIconW(instance: Ptr, name: usize) -> Ptr;
    fn LoadCursorW(instance: Ptr, name: usize) -> Ptr;
    fn SetCursor(c: Ptr) -> Ptr;
    fn ScreenToClient(w: Ptr, p: *mut [i32; 2]) -> i32;
    fn GetKeyState(k: i32) -> i16;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Ptr;
}
#[link(name = "dwmapi", kind = "raw-dylib")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(w: Ptr, k: u32, v: *const u32, n: u32) -> i32;
}

/// What the program wants done after a click or a tick.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Nothing,
    Repaint,
    Hide,
    Show,
    Minimise,
    Close,
}
pub trait App {
    fn draw(&mut self, p: &mut Page);
    /// Something registered while drawing was clicked.
    fn tap(&mut self, id: u32) -> Do;
    /// Called ten times a second.
    fn tick(&mut self) -> Do;
    /// Whether the window may be closed now.
    fn may_close(&self) -> bool {
        true
    }
}
pub const CLOSE: u32 = u32::MAX;
pub const MINIMISE: u32 = u32::MAX - 1;

/// The canvas together with what can be clicked on it.
pub struct Page<'a> {
    pub c: &'a Canvas,
    hits: Vec<(Rect, u32)>,
    mouse: [f32; 2],
    focus: Option<usize>,
}
fn inside([x, y, w, h]: Rect, [a, b]: [f32; 2]) -> bool {
    a >= x && a < x + w && b >= y && b < y + h
}
impl Page<'_> {
    /// Registers an area; true while the mouse or the keyboard is on it.
    pub fn hit(&mut self, r: Rect, id: u32) -> bool {
        self.hits.push((r, id));
        inside(r, self.mouse) || self.focus == Some(self.hits.len() - 1)
    }
    pub fn button(&mut self, r: Rect, s: &str, back: Col, ink: Col, id: Option<u32>) {
        let over = id.is_some_and(|i| self.hit(r, i));
        let [x, y, w, h] = r;
        self.c.round(r, 4.0, if id.is_some() { back } else { fade(back, 0.35) });
        if over {
            self.c.round(r, 4.0, [255, 255, 255, 34]);
        }
        let size = (h * 0.4).min(19.0);
        self.c.mid(BODY, size, true, [x + w * 0.5, y + h * 0.5 - size * 0.68], s, if id.is_some() { ink } else { fade(ink, 0.6) });
    }
    /// A quiet text button.
    pub fn link(&mut self, [x, y]: [f32; 2], s: &str, col: Col, id: u32) -> f32 {
        let w = self.c.measure(BODY, 13.5, false, s);
        let over = self.hit([x - 6.0, y - 5.0, w + 12.0, 28.0], id);
        self.c.text(BODY, 13.5, false, [x, y], s, col);
        self.c.rect([x, y + 19.0, w, 1.0], fade(col, if over { 1.0 } else { 0.3 }));
        w
    }
    pub fn check(&mut self, [x, y]: [f32; 2], s: &str, on: bool, Theme { back, ink, .. }: Theme, id: u32) {
        let w = self.c.measure(BODY, 14.0, false, s);
        let over = self.hit([x - 4.0, y - 4.0, w + 40.0, 28.0], id);
        self.c.round([x, y, 20.0, 20.0], 3.0, fade(ink, if over { 0.9 } else { 0.6 }));
        self.c.round([x + 1.5, y + 1.5, 17.0, 17.0], 2.0, if on { ink } else { back });
        if on {
            self.c.shape(&[[x + 4.0, y + 10.5], [x + 6.0, y + 8.5], [x + 8.7, y + 11.3], [x + 14.0, y + 5.6], [x + 16.0, y + 7.6], [x + 8.7, y + 15.2]], back);
        }
        self.c.text(BODY, 14.0, false, [x + 30.0, y + 0.5], s, ink);
    }
    /// Close and minimise signs in the upper right corner.
    pub fn frame(&mut self, w: f32, col: Col) {
        let (a, b) = (self.hit([w - 46.0, 0.0, 46.0, 36.0], CLOSE), self.hit([w - 92.0, 0.0, 46.0, 36.0], MINIMISE));
        if a {
            self.c.rect([w - 46.0, 0.0, 46.0, 36.0], [186, 62, 40, 255]);
        }
        if b {
            self.c.rect([w - 92.0, 0.0, 46.0, 36.0], fade(col, 0.14));
        }
        let (x, y, k) = (w - 23.0, 18.0, 5.2);
        let ink = if a { [255, 255, 255, 255] } else { col };
        for s in [1.0, -1.0] {
            let n = 0.55 * s;
            self.c.shape(&[[x - k - n, y - s * k + 0.55], [x - k + n, y - s * k - 0.55], [x + k + n, y + s * k - 0.55], [x + k - n, y + s * k + 0.55]], ink);
        }
        self.c.rect([w - 74.0, 18.0, 10.5, 1.2], col);
    }
}

struct State {
    app: Box<dyn App>,
    canvas: Option<(Canvas, [i32; 2])>,
    size: [f32; 2],
    hits: Vec<(Rect, u32)>,
    mouse: [f32; 2],
    focus: Option<usize>,
    pressed: Option<u32>,
}
impl State {
    fn at(&self) -> Option<u32> {
        self.hits.iter().rev().find(|(r, _)| inside(*r, self.mouse)).map(|h| h.1)
    }
    fn draw(&mut self, w: i32, h: i32) {
        if self.canvas.as_ref().is_none_or(|c| c.1 != [w, h]) {
            self.canvas = Canvas::new(w, h, w as f32 / self.size[0]).map(|c| (c, [w, h]));
        }
        if let Some((c, _)) = &self.canvas {
            let mut p = Page { c, hits: Vec::new(), mouse: self.mouse, focus: self.focus };
            self.app.draw(&mut p);
            self.hits = p.hits;
        }
    }
}
fn obey(window: Ptr, d: Do) {
    unsafe {
        match d {
            Do::Nothing => {}
            Do::Repaint => {
                InvalidateRect(window, null(), 0);
            }
            Do::Hide => {
                ShowWindow(window, 0);
            }
            Do::Show => {
                ShowWindow(window, 5);
                SetForegroundWindow(window);
                InvalidateRect(window, null(), 0);
            }
            Do::Minimise => {
                ShowWindow(window, 6);
            }
            Do::Close => PostQuitMessage(0),
        }
    }
}
thread_local! {
    static STATE: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) };
}
/// Runs `f` on the window's state; a call that arrives while another is running is skipped.
fn with<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}
fn press(window: Ptr, id: Option<u32>) {
    let what = match id {
        Some(CLOSE) => with(|s| if s.app.may_close() { Do::Close } else { Do::Nothing }),
        Some(MINIMISE) => Some(Do::Minimise),
        Some(i) => with(|s| s.app.tap(i)),
        None => None,
    };
    obey(window, what.unwrap_or(Do::Nothing));
}

unsafe extern "system" fn proc(window: Ptr, m: u32, a: usize, b: isize) -> isize {
    let point = |b: isize| [(b & 0xFFFF) as i16 as i32, (b >> 16 & 0xFFFF) as i16 as i32];
    let units = |p: [i32; 2]| {
        let mut r = Area::default();
        unsafe { GetClientRect(window, &mut r) };
        with(|s| p.map(|v| v as f32 * s.size[0] / r.right.max(1) as f32)).unwrap_or_default()
    };
    match m {
        // Paint.
        0x000F => {
            let mut info = PaintInfo { dc: null_mut(), erase: 0, area: Area::default(), rest: [0; 2], reserved: [0; 32] };
            let mut r = Area::default();
            unsafe {
                let dc = BeginPaint(window, &mut info);
                GetClientRect(window, &mut r);
                with(|s| {
                    s.draw(r.right, r.bottom);
                    if let Some((c, _)) = &s.canvas {
                        c.show(dc, r.right, r.bottom);
                    }
                });
                EndPaint(window, &info);
            }
            0
        }
        0x0014 => 1,
        // The top strip drags the window wherever nothing can be clicked.
        0x0084 => {
            let mut p = point(b);
            unsafe { ScreenToClient(window, &mut p) };
            let at = units(p);
            let free = with(|s| at[1] < 60.0 && !s.hits.iter().any(|h| inside(h.0, at))).unwrap_or(false);
            if free { 2 } else { 1 }
        }
        0x0200 => {
            let at = units(point(b));
            let changed = with(|s| {
                let old = s.at();
                s.mouse = at;
                old != s.at() || s.focus.take().is_some()
            });
            if changed == Some(true) {
                obey(window, Do::Repaint);
            }
            0
        }
        0x02A3 | 0x00A0 => {
            if with(|s| std::mem::replace(&mut s.mouse, [-1.0; 2])[0] >= 0.0) == Some(true) {
                obey(window, Do::Repaint);
            }
            unsafe { DefWindowProcW(window, m, a, b) }
        }
        0x0201 => {
            let at = units(point(b));
            with(|s| {
                s.mouse = at;
                s.pressed = s.at();
            });
            0
        }
        0x0202 => {
            let id = with(|s| s.pressed.take().filter(|p| s.at() == Some(*p))).flatten();
            press(window, id);
            0
        }
        // Tab walks through what can be clicked, Enter and Space press it, Escape closes.
        0x0100 => {
            match a {
                0x1B => press(window, Some(CLOSE)),
                0x09 => {
                    let back = unsafe { GetKeyState(0x10) } < 0;
                    with(|s| {
                        let n = s.hits.len().max(1);
                        s.focus = Some(s.focus.map_or(if back { n - 1 } else { 0 }, |f| if back { (f + n - 1) % n } else { (f + 1) % n }));
                    });
                    obey(window, Do::Repaint);
                }
                0x0D | 0x20 => {
                    let id = with(|s| s.focus.and_then(|f| s.hits.get(f)).map(|h| h.1)).flatten();
                    press(window, id);
                }
                _ => {}
            }
            0
        }
        0x0020 if b & 0xFFFF == 1 => {
            let hand = with(|s| s.at().is_some_and(|i| i < MINIMISE)).unwrap_or(false);
            unsafe { SetCursor(LoadCursorW(null_mut(), if hand { 32649 } else { 32512 })) };
            1
        }
        0x0113 => {
            let d = with(|s| s.app.tick()).unwrap_or(Do::Nothing);
            obey(window, d);
            0
        }
        // The window moved to a screen with another scale.
        0x02E0 => {
            let r = unsafe { *(b as *const Area) };
            unsafe { SetWindowPos(window, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, 0x14) };
            0
        }
        0x0010 => {
            press(window, Some(CLOSE));
            0
        }
        _ => unsafe { DefWindowProcW(window, m, a, b) },
    }
}

/// Opens the window and runs until it is closed.
pub fn run(title: &str, size: [f32; 2], app: Box<dyn App>) -> bool {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        if !crate::paint::start() {
            return false;
        }
        STATE.with(|s| *s.borrow_mut() = Some(State { app, canvas: None, size, hits: Vec::new(), mouse: [-1.0; 2], focus: None, pressed: None }));
        let (screen, instance) = ([GetSystemMetrics(0), GetSystemMetrics(1)], GetModuleHandleW(null()));
        let k = (GetDpiForSystem() as f32 / 96.0).min(screen[0] as f32 / size[0] * 0.96).min(screen[1] as f32 / size[1] * 0.92);
        let [w, h] = size.map(|v| (v * k).round() as i32);
        let (name, title) = (wide("ManianShell"), wide(title));
        let icon = LoadIconW(instance, 1);
        let class = Class {
            size: size_of::<Class>() as u32,
            style: 0x0002_0000,
            proc,
            extra: [0; 2],
            instance,
            icon,
            cursor: LoadCursorW(null_mut(), 32512),
            back: null_mut(),
            menu: null(),
            name: name.as_ptr(),
            small: icon,
        };
        if RegisterClassExW(&class) == 0 {
            return false;
        }
        let window = CreateWindowExW(0x0004_0000, name.as_ptr(), title.as_ptr(), 0x800A_0000, (screen[0] - w) / 2, (screen[1] - h) / 2, w, h, null_mut(), null_mut(), instance, null_mut());
        if window.is_null() {
            return false;
        }
        DwmSetWindowAttribute(window, 33, &2, 4);
        SetTimer(window, 1, 100, null_mut());
        ShowWindow(window, 5);
        SetForegroundWindow(window);
        let mut m = Message { window: null_mut(), id: 0, a: 0, b: 0, time: 0, at: [0; 2], extra: 0 };
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        STATE.with(|s| s.borrow_mut().take());
    }
    true
}

/// Paints one page into a picture file without opening a window.
#[cfg(feature = "probe")]
pub fn shot(app: &mut dyn App, size: [f32; 2], path: &str) -> bool {
    crate::paint::start()
        && Canvas::new(size[0] as i32, size[1] as i32, 1.0).is_some_and(|c| {
            app.draw(&mut Page { c: &c, hits: Vec::new(), mouse: [-1.0; 2], focus: None });
            c.save(path)
        })
}
