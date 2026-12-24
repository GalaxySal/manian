//! One borderless window that repaints on demand and reports what was clicked.
use crate::motion::Motion;
use crate::paint::{BODY, Canvas, Col, Face, Rect, Theme, fade, wide};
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
    fn DestroyWindow(w: Ptr) -> i32;
    fn SystemParametersInfoW(what: u32, n: u32, out: Ptr, save: u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Ptr;
}
#[link(name = "dwmapi", kind = "raw-dylib")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(w: Ptr, k: u32, v: *const u32, n: u32) -> i32;
    fn DwmExtendFrameIntoClientArea(w: Ptr, edges: *const Area) -> i32;
    fn DwmFlush() -> i32;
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
    fn dark(&self) -> bool;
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
    pressed: Option<u32>,
    motion: &'a mut Motion,
    glass: bool,
}
/// Kinds of movement.
const OVER: u8 = 0;
const DOWN: u8 = 1;
const WORDS: u8 = 2;
const OWN: u8 = 3;
fn inside([x, y, w, h]: Rect, [a, b]: [f32; 2]) -> bool {
    a >= x && a < x + w && b >= y && b < y + h
}
impl Page<'_> {
    /// Registers an area; true while the mouse or the keyboard is on it.
    pub fn hit(&mut self, r: Rect, id: u32) -> bool {
        self.hits.push((r, id));
        inside(r, self.mouse) || self.focus == Some(self.hits.len() - 1)
    }
    /// How strongly the mouse is on an area, between nothing and one.
    pub fn warmth(&mut self, r: Rect, id: u32) -> f32 {
        let over = self.hit(r, id);
        self.motion.glide((OVER, id), f32::from(u8::from(over)), 130.0)
    }
    /// A value of the page itself that slides to its new state.
    pub fn glide(&mut self, id: u32, to: f32, length: f32) -> f32 {
        self.motion.glide((OWN, id), to, length)
    }
    /// The side with the choices: tinted glass where Windows offers it, plain colour elsewhere.
    pub fn panel(&self, r: Rect, back: Col) {
        self.c.rect(r, if self.glass { fade(back, 0.76) } else { back });
    }
    /// A line that slides away sideways when it changes.
    pub fn turning(&mut self, id: u32, (face, size, bold): (Face, f32, bool), [x, y]: [f32; 2], s: &str, col: Col, way: f32) {
        let Some((old, k)) = self.motion.turned((WORDS, id), s) else {
            self.c.text(face, size, bold, [x, y], s, col);
            return;
        };
        self.c.text(face, size, bold, [x - way * 12.0 * k, y], &old, fade(col, (1.0 - k * 1.6).max(0.0)));
        self.c.text(face, size, bold, [x + way * 12.0 * (1.0 - k), y], s, fade(col, k));
    }
    pub fn button(&mut self, r: Rect, s: &str, back: Col, ink: Col, id: Option<u32>) {
        let over = id.map_or(0.0, |i| self.warmth(r, i));
        let down = id.map_or(0.0, |i| self.motion.glide((DOWN, i), f32::from(u8::from(self.pressed == id && over > 0.0)), 120.0));
        let [x, y, w, h] = r;
        let seat = [x + down * 1.5, y + down * 1.5, w - down * 3.0, h - down * 3.0];
        self.c.round(seat, 4.0, if id.is_some() { back } else { fade(back, 0.35) });
        self.c.round(seat, 4.0, fade([255, 255, 255, 34], over * (1.0 - down * 0.7)));
        let size = (h * 0.4).min(19.0);
        self.c.mid(BODY, size, true, [x + w * 0.5, y + h * 0.5 - size * 0.68], s, if id.is_some() { ink } else { fade(ink, 0.6) });
    }
    /// A quiet text button.
    pub fn link(&mut self, [x, y]: [f32; 2], s: &str, col: Col, id: u32) -> f32 {
        let w = self.c.measure(BODY, 13.5, false, s);
        let over = self.warmth([x - 6.0, y - 5.0, w + 12.0, 28.0], id);
        self.c.text(BODY, 13.5, false, [x, y], s, col);
        self.c.rect([x, y + 19.0, w, 1.0], fade(col, 0.3 + over * 0.7));
        w
    }
    pub fn check(&mut self, [x, y]: [f32; 2], s: &str, on: bool, Theme { back, ink, .. }: Theme, id: u32) {
        let w = self.c.measure(BODY, 14.0, false, s);
        let over = self.warmth([x - 4.0, y - 4.0, w + 40.0, 28.0], id);
        let full = self.glide(id, f32::from(u8::from(on)), 130.0);
        self.c.round([x, y, 20.0, 20.0], 3.0, fade(ink, 0.6 + over * 0.3));
        self.c.round([x + 1.5, y + 1.5, 17.0, 17.0], 2.0, back);
        self.c.round([x + 1.5, y + 1.5, 17.0, 17.0], 2.0, fade(ink, full));
        if on {
            self.c.shape(&[[x + 4.0, y + 10.5], [x + 6.0, y + 8.5], [x + 8.7, y + 11.3], [x + 14.0, y + 5.6], [x + 16.0, y + 7.6], [x + 8.7, y + 15.2]], fade(back, full));
        }
        self.c.text(BODY, 14.0, false, [x + 30.0, y + 0.5], s, ink);
    }
    /// Close and minimise signs in the upper right corner.
    pub fn frame(&mut self, w: f32, col: Col) {
        let (a, b) = (self.warmth([w - 46.0, 0.0, 46.0, 36.0], CLOSE), self.warmth([w - 92.0, 0.0, 46.0, 36.0], MINIMISE));
        self.c.rect([w - 46.0, 0.0, 46.0, 36.0], fade([186, 62, 40, 255], a));
        self.c.rect([w - 92.0, 0.0, 46.0, 36.0], fade(col, b * 0.14));
        let (x, y, k) = (w - 23.0, 18.0, 5.2);
        let ink = if a > 0.5 { [255, 255, 255, 255] } else { col };
        for s in [1.0, -1.0] {
            let n = 0.55 * s;
            self.c.shape(&[[x - k - n, y - s * k + 0.55], [x - k + n, y - s * k - 0.55], [x + k + n, y + s * k - 0.55], [x + k - n, y + s * k + 0.55]], ink);
        }
        self.c.rect([w - 74.0, 18.0, 10.5, 1.2], col);
        // A line around whatever the keyboard is on.
        if let Some(([x, y, w, h], _)) = self.focus.and_then(|f| self.hits.get(f)).copied() {
            for side in [[x, y, w, 2.0], [x, y + h - 2.0, w, 2.0], [x, y + 2.0, 2.0, h - 4.0], [x + w - 2.0, y + 2.0, 2.0, h - 4.0]] {
                self.c.rect(side, col);
            }
        }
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
    motion: Motion,
    /// Where the graphics card draws; nothing when the pages are painted in memory.
    card: Option<Ptr>,
    glass: bool,
    lost: u32,
}
impl State {
    fn at(&self) -> Option<u32> {
        self.hits.iter().rev().find(|(r, _)| inside(*r, self.mouse)).map(|h| h.1)
    }
    fn draw(&mut self, w: i32, h: i32) {
        if self.canvas.as_ref().is_none_or(|c| c.1 != [w, h]) {
            let scale = w as f32 / self.size[0];
            self.canvas = match (self.canvas.take(), self.card) {
                (Some((Canvas::Card(mut g), _)), Some(_)) => g.resize([w.max(1) as u32, h.max(1) as u32], scale).map(|()| Canvas::Card(g)),
                (_, Some(window)) => Canvas::card(window, [w, h], scale),
                (_, None) => Canvas::paper([w, h], scale),
            }
            .map(|c| (c, [w, h]));
        }
        self.motion.moving = false;
        let mut whole = self.canvas.is_some();
        if let Some((c, _)) = &self.canvas {
            if let Canvas::Card(g) = c {
                g.begin();
            }
            let mut p = Page { c, hits: Vec::new(), mouse: self.mouse, focus: self.focus, pressed: self.pressed, motion: &mut self.motion, glass: self.glass };
            self.app.draw(&mut p);
            self.hits = p.hits;
            if let Canvas::Card(g) = c {
                whole = g.end();
            }
        }
        // The graphics device can vanish, after a driver update for instance; a new one is made for the next frame.
        if whole {
            self.lost = 0;
        } else {
            (self.canvas, self.lost) = (None, self.lost + 1);
            self.motion.moving = self.lost < 5;
        }
    }
    /// Follows what Windows is set to: light or dark, glass or plain, moving or still.
    fn suit(&mut self, window: Ptr) {
        let (mut moves, mut contrast) = (1i32, [size_of::<[usize; 2]>() as u32, 0, 0, 0]);
        unsafe {
            SystemParametersInfoW(0x1042, 0, (&raw mut moves).cast(), 0);
            SystemParametersInfoW(0x42, contrast[0], contrast.as_mut_ptr().cast(), 0);
            DwmSetWindowAttribute(window, 20, &u32::from(self.app.dark()), 4);
            let wanted = self.card.is_some() && contrast[1] & 1 == 0 && crate::system::clear();
            let given = DwmSetWindowAttribute(window, 38, &if wanted { 3 } else { 1 }, 4) >= 0;
            self.glass = wanted && given;
        }
        self.motion.still = moves == 0;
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
fn paint(window: Ptr, dc: Ptr) {
    let mut r = Area::default();
    unsafe { GetClientRect(window, &mut r) };
    let more = with(|s| {
        if r.right > 0 {
            s.draw(r.right, r.bottom);
        }
        if let (Some((Canvas::Paper(c), _)), false) = (&s.canvas, dc.is_null()) {
            c.show(dc, r.right, r.bottom);
            if s.motion.moving {
                unsafe { DwmFlush() };
            }
        }
        r.right > 0 && s.motion.moving
    });
    if more == Some(true) {
        unsafe { InvalidateRect(window, null(), 0) };
    }
}
fn press(window: Ptr, id: Option<u32>) {
    let what = match id {
        Some(CLOSE) => with(|s| if s.app.may_close() { Do::Close } else { Do::Nothing }),
        Some(MINIMISE) => Some(Do::Minimise),
        Some(i) => with(|s| {
            let (was, d) = (s.app.dark(), s.app.tap(i));
            if s.app.dark() != was {
                s.suit(window);
            }
            d
        }),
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
            // The frame is asked for again only after this request has ended, or the wish would be lost.
            let dc = unsafe { BeginPaint(window, &mut info) };
            if with(|s| s.card.is_some()) == Some(true) {
                unsafe { EndPaint(window, &info) };
                paint(window, null_mut());
            } else {
                paint(window, dc);
                unsafe { EndPaint(window, &info) };
                if with(|s| s.motion.moving) == Some(true) {
                    obey(window, Do::Repaint);
                }
            }
            0
        }
        0x0014 => 1,
        // The page covers the whole window, while Windows still treats it as one with a frame: shadow, corners, opening and closing are its own.
        0x0083 if a != 0 && with(|s| s.card.is_some()) == Some(true) => 0,
        0x0086 => unsafe { DefWindowProcW(window, m, a, -1) },
        0x001A => {
            with(|s| s.suit(window));
            obey(window, Do::Repaint);
            0
        }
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
                s.focus.take().is_some() | (old != s.at())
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
            obey(window, Do::Repaint);
            0
        }
        0x0202 => {
            let id = with(|s| s.pressed.take().filter(|p| s.at() == Some(*p))).flatten();
            obey(window, Do::Repaint);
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

/// Whether the plain way of drawing is asked for, to see what other machines would.
fn plain() -> bool {
    cfg!(feature = "probe") && std::env::var_os("MANIAN_PLAIN").is_some()
}
/// Opens the window and runs until it is closed.
pub fn run(title: &str, size: [f32; 2], app: Box<dyn App>) -> bool {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        if !crate::paint::start() {
            return false;
        }
        STATE.with(|s| {
            *s.borrow_mut() = Some(State { app, canvas: None, size, hits: Vec::new(), mouse: [-1.0; 2], focus: None, pressed: None, motion: Motion::default(), card: None, glass: false, lost: 0 })
        });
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
        let open =
            |ex: u32, style: u32| CreateWindowExW(ex | 0x0004_0000, name.as_ptr(), title.as_ptr(), style, (screen[0] - w) / 2, (screen[1] - h) / 2, w, h, null_mut(), null_mut(), instance, null_mut());
        // First a window without a surface of its own, which the graphics card fills; where that fails, a plain one.
        let mut window = open(0x0020_0000, 0x00C2_0000);
        if window.is_null() {
            return false;
        }
        let canvas = if plain() { None } else { Canvas::card(window, [w, h], w as f32 / size[0]) };
        if let Some(c) = canvas {
            with(|s| (s.canvas, s.card) = (Some((c, [w, h])), Some(window)));
            DwmExtendFrameIntoClientArea(window, &Area { left: -1, top: -1, right: -1, bottom: -1 });
            // Same place and size, but the frame is worked out again.
            SetWindowPos(window, null_mut(), 0, 0, w, h, 0x36);
        } else {
            DestroyWindow(window);
            window = open(0, 0x800A_0000);
            if window.is_null() {
                return false;
            }
        }
        DwmSetWindowAttribute(window, 33, &2, 4);
        with(|s| s.suit(window));
        // The first frame is ready before the window is seen.
        paint(window, null_mut());
        SetTimer(window, 1, 100, null_mut());
        ShowWindow(window, 5);
        SetForegroundWindow(window);
        let mut m = Message { window: null_mut(), id: 0, a: 0, b: 0, time: 0, at: [0; 2], extra: 0 };
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        // Windows plays its closing movement.
        DestroyWindow(window);
        STATE.with(|s| s.borrow_mut().take());
    }
    true
}

/// Paints one page into a picture file without opening a window: how large, which way of drawing, and what the mouse has pressed before.
#[cfg(feature = "probe")]
pub fn shot(app: &mut dyn App, size: [f32; 2], path: &str) -> bool {
    use crate::{gdi::Sheet, gpu::Gpu};
    let scale = std::env::var("MANIAN_SCALE").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
    let whole = size.map(|v| (v * scale).round() as u32);
    let mut motion = Motion::default();
    let mut draw = |c: &Canvas| app.draw(&mut Page { c, hits: Vec::new(), mouse: [-1.0; 2], focus: None, pressed: None, motion: &mut motion, glass: false });
    if !crate::paint::start() {
        return false;
    }
    if plain() {
        return Sheet::new(whole[0] as i32, whole[1] as i32, scale).map(Canvas::Paper).is_some_and(|c| {
            draw(&c);
            matches!(&c, Canvas::Paper(s) if s.save(path))
        });
    }
    let Some(c) = Gpu::new(None, whole, scale).map(|g| Canvas::Card(Box::new(g))) else { return false };
    let Canvas::Card(g) = &c else { return false };
    g.begin();
    draw(&c);
    let mut dots = if g.end() { g.read().unwrap_or_default() } else { Vec::new() };
    !dots.is_empty() && Sheet::of(&mut dots, whole[0] as i32, whole[1] as i32).is_some_and(|s| s.save(path))
}
