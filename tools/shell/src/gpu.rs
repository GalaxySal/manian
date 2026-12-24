//! Drawing on the graphics card with Direct2D and DirectWrite, laid over the desktop by DirectComposition.
use crate::paint::{Col, FILES, Face, Image, Rect, wide};
use crate::system::{Com, Guid};
use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

type Ptr = *mut c_void;
const FACTORY_2D: Guid = [0x62, 0xD3, 0x12, 0xBB, 0xEE, 0xDA, 0x9A, 0x4B, 0xAA, 0x1D, 0x14, 0xBA, 0x40, 0x1C, 0xFA, 0x1F];
const FACTORY_TEXT: Guid = [0x9A, 0xB9, 0x8D, 0x95, 0x2A, 0xBE, 0x09, 0x4F, 0xAF, 0x7D, 0x65, 0x18, 0x98, 0x03, 0xD1, 0xD3];
const FACTORY_SCREEN: Guid = [0x1C, 0x3A, 0xC8, 0x50, 0x72, 0xE0, 0x48, 0x4C, 0x87, 0xB0, 0x36, 0x30, 0xFA, 0x36, 0xA6, 0xD0];
const SCREEN_DEVICE: Guid = [0xFA, 0x77, 0xEC, 0x54, 0x77, 0x13, 0xE6, 0x44, 0x8C, 0x32, 0x88, 0xFD, 0x5F, 0x44, 0xC8, 0x4C];
const SCREEN_SURFACE: Guid = [0x6C, 0xB5, 0xFC, 0xCA, 0xC3, 0x6A, 0x89, 0x48, 0xBF, 0x47, 0x9E, 0x23, 0xBB, 0xD2, 0x60, 0xEC];
const COMPOSER: Guid = [0x3A, 0xA9, 0x7E, 0xC3, 0xAA, 0xE7, 0x0D, 0x45, 0xB1, 0x6F, 0x97, 0x46, 0xCB, 0x04, 0x07, 0xF3];
/// Blue, green, red and alpha, a byte each, colours already multiplied by alpha.
const FORMAT: [u32; 2] = [87, 1];

#[link(name = "d2d1", kind = "raw-dylib")]
unsafe extern "system" {
    fn D2D1CreateFactory(threads: u32, id: *const Guid, options: *const u32, out: *mut Ptr) -> i32;
}
#[link(name = "dwrite", kind = "raw-dylib")]
unsafe extern "system" {
    fn DWriteCreateFactory(kind: u32, id: *const Guid, out: *mut Ptr) -> i32;
}
#[link(name = "d3d11", kind = "raw-dylib")]
unsafe extern "system" {
    fn D3D11CreateDevice(adapter: Ptr, driver: u32, software: Ptr, flags: u32, levels: *const u32, n: u32, sdk: u32, out: *mut Ptr, level: *mut u32, context: *mut Ptr) -> i32;
}
#[link(name = "dcomp", kind = "raw-dylib")]
unsafe extern "system" {
    fn DCompositionCreateDevice(device: Ptr, id: *const Guid, out: *mut Ptr) -> i32;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Pair<T>(T, T);
#[repr(C)]
struct ChainInfo {
    size: [u32; 2],
    format: u32,
    stereo: i32,
    samples: [u32; 2],
    usage: u32,
    buffers: u32,
    scaling: u32,
    swap: u32,
    alpha: u32,
    flags: u32,
}
#[repr(C)]
struct BitmapInfo {
    format: [u32; 2],
    dpi: [f32; 2],
    options: u32,
    colours: Ptr,
}
#[repr(C)]
struct Rounded {
    rect: [f32; 4],
    radius: [f32; 2],
}

/// Calls the numbered method of a COM object; the types must be the method's true ones.
macro_rules! call {
    ($o:expr, $i:literal $(, $a:expr => $t:ty)*) => {
        $o.method::<unsafe extern "system" fn(Ptr $(, $t)*) -> i32>($i)($o.0 $(, $a)*)
    };
}
/// The same for a method that hands out an object through its last argument.
macro_rules! make {
    ($o:expr, $i:literal $(, $a:expr => $t:ty)*) => {{
        let mut p: Ptr = null_mut();
        let end = $o.method::<unsafe extern "system" fn(Ptr $(, $t)*, *mut Ptr) -> i32>($i)($o.0 $(, $a)*, &mut p);
        (end >= 0 && !p.is_null()).then(|| Com(p))
    }};
}
fn given(f: impl FnOnce(*mut Ptr) -> i32) -> Option<Com> {
    let mut p = null_mut();
    (f(&mut p) >= 0 && !p.is_null()).then(|| Com(p))
}
fn floats(c: Col) -> [f32; 4] {
    c.map(|v| f32::from(v) / 255.0)
}
fn sides([x, y, w, h]: Rect) -> [f32; 4] {
    [x, y, x + w, y + h]
}

/// What a frame ends up in: a window, or memory when pictures of the pages are taken.
struct Screen {
    chain: Com,
    composer: Com,
    _target: Com,
    _visual: Com,
}
pub struct Gpu {
    g: Com,
    flat: Com,
    text: Com,
    faces: Com,
    even: Com,
    pictures: RefCell<Vec<(usize, Com)>>,
    screen: Option<Screen>,
    page: Option<Com>,
    #[cfg(feature = "probe")]
    size: [u32; 2],
    scale: f32,
}
impl Gpu {
    /// `window` is where the frames go; without one they stay in memory.
    pub fn new(window: Option<Ptr>, size: [u32; 2], scale: f32) -> Option<Self> {
        unsafe {
            // Hardware first, then Windows' own software renderer.
            let device = [1, 5].into_iter().find_map(|driver| given(|out| D3D11CreateDevice(null_mut(), driver, null_mut(), 0x20, null(), 0, 7, out, null_mut(), null_mut())))?;
            let bridge = make!(device, 0, &SCREEN_DEVICE => *const Guid)?;
            let flat = given(|out| D2D1CreateFactory(0, &FACTORY_2D, null(), out))?;
            let g = make!(make!(flat, 17, bridge.0 => Ptr)?, 4, 0 => u32)?;
            let text = given(|out| DWriteCreateFactory(0, &FACTORY_TEXT, out))?;
            let faces = Self::faces(&text)?;
            // Figures of even height; most of these faces have no other, the reading face does.
            let even = make!(text, 16)?;
            call!(even, 3, Pair(0x6D75_6E6C, 1) => Pair<u32>);
            let mut gpu = Self {
                g,
                flat,
                text,
                faces,
                even,
                pictures: RefCell::default(),
                screen: None,
                page: None,
                #[cfg(feature = "probe")]
                size,
                scale,
            };
            if let Some(w) = window {
                let card = make!(bridge, 7)?;
                let maker = make!(card, 6, &FACTORY_SCREEN => *const Guid)?;
                let info = ChainInfo { size, format: 87, stereo: 0, samples: [1, 0], usage: 0x20, buffers: 2, scaling: 0, swap: 3, alpha: 1, flags: 0 };
                let chain = make!(maker, 24, bridge.0 => Ptr, &info => *const ChainInfo, null_mut() => Ptr)?;
                let composer = given(|out| DCompositionCreateDevice(bridge.0, &COMPOSER, out))?;
                let target = make!(composer, 6, w => Ptr, 1 => i32)?;
                let visual = make!(composer, 7)?;
                let set = call!(visual, 15, chain.0 => Ptr) >= 0 && call!(target, 3, visual.0 => Ptr) >= 0 && call!(composer, 3) >= 0;
                if !set {
                    return None;
                }
                gpu.screen = Some(Screen { chain, composer, _target: target, _visual: visual });
            }
            gpu.aim(size)?;
            Some(gpu)
        }
    }
    unsafe fn faces(text: &Com) -> Option<Com> {
        unsafe {
            let loader = make!(text, 44)?;
            if call!(text, 13, loader.0 => Ptr) < 0 {
                return None;
            }
            let list = make!(text, 43)?;
            for f in FILES {
                let file = make!(loader, 4, text.0 => Ptr, f.as_ptr() => *const u8, f.len() as u32 => u32, null_mut() => Ptr)?;
                call!(list, 7, file.0 => Ptr);
            }
            make!(text, 37, make!(list, 6)?.0 => Ptr)
        }
    }
    /// Points the brushes at a page of the given size.
    fn aim(&mut self, size: [u32; 2]) -> Option<()> {
        unsafe {
            self.g.method::<unsafe extern "system" fn(Ptr, Ptr)>(74)(self.g.0, null_mut());
            self.page = None;
            let info = |options| BitmapInfo { format: FORMAT, dpi: [96.0; 2], options, colours: null_mut() };
            let page = match &self.screen {
                Some(s) => {
                    let sheet = make!(s.chain, 9, 0 => u32, &SCREEN_SURFACE => *const Guid)?;
                    make!(self.g, 62, sheet.0 => Ptr, &info(3) => *const BitmapInfo)?
                }
                None => make!(self.g, 57, Pair(size[0], size[1]) => Pair<u32>, null() => *const u8, 0 => u32, &info(1) => *const BitmapInfo)?,
            };
            self.g.method::<unsafe extern "system" fn(Ptr, Ptr)>(74)(self.g.0, page.0);
            self.page = Some(page);
        }
        Some(())
    }
    pub fn resize(&mut self, size: [u32; 2], scale: f32) -> Option<()> {
        self.scale = scale;
        unsafe {
            self.g.method::<unsafe extern "system" fn(Ptr, Ptr)>(74)(self.g.0, null_mut());
            self.page = None;
            if let Some(s) = &self.screen
                && call!(s.chain, 13, 2 => u32, size[0] => u32, size[1] => u32, 87 => u32, 0 => u32) < 0
            {
                return None;
            }
        }
        self.aim(size)
    }
    pub fn begin(&self) {
        unsafe {
            self.g.method::<unsafe extern "system" fn(Ptr)>(48)(self.g.0);
            self.g.method::<unsafe extern "system" fn(Ptr, *const f32)>(47)(self.g.0, [0.0f32; 4].as_ptr());
            self.g.method::<unsafe extern "system" fn(Ptr, u32)>(34)(self.g.0, 2);
            let k = self.scale;
            self.g.method::<unsafe extern "system" fn(Ptr, *const f32)>(30)(self.g.0, [k, 0.0, 0.0, k, 0.0, 0.0].as_ptr());
        }
    }
    /// Ends the frame and shows it at the screen's next refresh; false once the graphics device is gone.
    pub fn end(&self) -> bool {
        unsafe {
            let drawn = call!(self.g, 49, null_mut() => Ptr, null_mut() => Ptr) >= 0;
            drawn && self.screen.as_ref().is_none_or(|s| call!(s.chain, 8, 1 => u32, 0 => u32) >= 0 && call!(s.composer, 3) >= 0)
        }
    }

    fn brush(&self, col: Col, f: impl FnOnce(Ptr)) {
        if let Some(b) = unsafe { make!(self.g, 8, floats(col).as_ptr() => *const f32, null() => *const f32) } {
            f(b.0);
        }
    }
    pub fn rect(&self, r: Rect, col: Col) {
        self.brush(col, |b| unsafe { self.g.method::<unsafe extern "system" fn(Ptr, *const f32, Ptr)>(17)(self.g.0, sides(r).as_ptr(), b) });
    }
    pub fn blend(&self, r: Rect, from: ([f32; 2], Col), to: ([f32; 2], Col)) {
        let stop = |at: f32, c: Col| {
            let [r, g, b, a] = floats(c);
            [at, r, g, b, a]
        };
        let stops = [stop(0.0, from.1), stop(1.0, to.1)];
        unsafe {
            let Some(row) = make!(self.g, 9, stops.as_ptr() => *const [f32; 5], 2 => u32, 0 => u32, 0 => u32) else { return };
            let ends = [from.0, to.0];
            if let Some(b) = make!(self.g, 10, ends.as_ptr() => *const [f32; 2], null() => *const f32, row.0 => Ptr) {
                self.g.method::<unsafe extern "system" fn(Ptr, *const f32, Ptr)>(17)(self.g.0, sides(r).as_ptr(), b.0);
            }
        }
    }
    pub fn round(&self, r: Rect, radius: f32, col: Col) {
        let shape = Rounded { rect: sides(r), radius: [radius.min(r[2] * 0.5).min(r[3] * 0.5); 2] };
        self.brush(col, |b| unsafe { self.g.method::<unsafe extern "system" fn(Ptr, *const Rounded, Ptr)>(19)(self.g.0, &shape, b) });
    }
    pub fn shape(&self, at: &[[f32; 2]], col: Col) {
        let Some(([x, y], rest)) = at.split_first() else { return };
        unsafe {
            let Some(path) = make!(self.flat, 10) else { return };
            let Some(pen) = make!(path, 17) else { return };
            pen.method::<unsafe extern "system" fn(Ptr, Pair<f32>, u32)>(5)(pen.0, Pair(*x, *y), 0);
            pen.method::<unsafe extern "system" fn(Ptr, *const [f32; 2], u32)>(6)(pen.0, rest.as_ptr(), rest.len() as u32);
            pen.method::<unsafe extern "system" fn(Ptr, u32)>(8)(pen.0, 1);
            if call!(pen, 9) >= 0 {
                self.brush(col, |b| self.g.method::<unsafe extern "system" fn(Ptr, Ptr, Ptr, Ptr)>(23)(self.g.0, path.0, b, null_mut()));
            }
        }
    }
    pub fn picture(&self, i: &Image, to: Rect, from: Rect) {
        let mut kept = self.pictures.borrow_mut();
        if !kept.iter().any(|p| p.0 == i.key()) {
            let Some((dots, [w, h])) = i.dots() else { return };
            let info = BitmapInfo { format: FORMAT, dpi: [96.0; 2], options: 0, colours: null_mut() };
            let made = unsafe { make!(self.g, 57, Pair(w, h) => Pair<u32>, dots.as_ptr() => *const u8, w * 4 => u32, &info => *const BitmapInfo) };
            kept.extend(made.map(|b| (i.key(), b)));
        }
        if let Some((_, b)) = kept.iter().find(|p| p.0 == i.key()) {
            unsafe {
                self.g.method::<unsafe extern "system" fn(Ptr, Ptr, *const f32, f32, u32, *const f32, *const f32)>(85)(self.g.0, b.0, sides(to).as_ptr(), 1.0, 5, sides(from).as_ptr(), null());
            }
        }
    }
    pub fn clip(&self, r: Option<Rect>) {
        unsafe {
            match r {
                Some(r) => self.g.method::<unsafe extern "system" fn(Ptr, *const f32, u32)>(45)(self.g.0, sides(r).as_ptr(), 0),
                None => self.g.method::<unsafe extern "system" fn(Ptr)>(46)(self.g.0),
            }
        }
    }

    fn line(&self, face: Face, size: f32, bold: bool, s: &str) -> Option<Com> {
        let t: Vec<u16> = s.encode_utf16().collect();
        let weight = if bold { face.bold } else { 400 };
        unsafe {
            let how =
                make!(self.text, 15, wide(face.name).as_ptr() => *const u16, self.faces.0 => Ptr, weight => u32, 0 => u32, 5 => u32, size * face.scale => f32, wide("tr-TR").as_ptr() => *const u16)?;
            let l = make!(self.text, 18, t.as_ptr() => *const u16, t.len() as u32 => u32, how.0 => Ptr, 9000.0 => f32, 900.0 => f32)?;
            call!(l, 40, self.even.0 => Ptr, Pair(0, t.len() as u32) => Pair<u32>);
            Some(l)
        }
    }
    pub fn measure(&self, face: Face, size: f32, bold: bool, s: &str) -> f32 {
        // Left, top, width, width with the spaces at the end, and four more.
        let mut m = [0.0f32; 9];
        if let Some(l) = self.line(face, size, bold, s) {
            unsafe { call!(l, 60, m.as_mut_ptr() => *mut f32) };
        }
        m[3]
    }
    pub fn text(&self, face: Face, size: f32, bold: bool, [x, y]: [f32; 2], s: &str, col: Col) {
        let Some(l) = self.line(face, size, bold, s) else { return };
        // Three counts, the height, the baseline and a flag.
        let (mut m, mut n) = ([0u32; 6], 0);
        unsafe { call!(l, 59, m.as_mut_ptr() => *mut u32, 1 => u32, &mut n => *mut u32) };
        let top = y + face.base * size - f32::from_bits(m[4]);
        self.brush(col, |b| unsafe { self.g.method::<unsafe extern "system" fn(Ptr, Pair<f32>, Ptr, Ptr, u32)>(28)(self.g.0, Pair(x, top), l.0, b, 0) });
    }

    /// The finished frame, row after row.
    #[cfg(feature = "probe")]
    pub fn read(&self) -> Option<Vec<u8>> {
        #[repr(C)]
        struct Mapped {
            pitch: u32,
            bits: *const u8,
        }
        let [w, h] = self.size;
        let info = BitmapInfo { format: FORMAT, dpi: [96.0; 2], options: 6, colours: null_mut() };
        unsafe {
            let copy = make!(self.g, 57, Pair(w, h) => Pair<u32>, null() => *const u8, 0 => u32, &info => *const BitmapInfo)?;
            if call!(copy, 8, null() => *const u32, self.page.as_ref()?.0 => Ptr, null() => *const u32) < 0 {
                return None;
            }
            let mut m = Mapped { pitch: 0, bits: null() };
            if call!(copy, 14, 1 => u32, &mut m => *mut Mapped) < 0 {
                return None;
            }
            let out = (0..h as usize).flat_map(|y| std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w as usize * 4).to_vec()).collect();
            call!(copy, 15);
            Some(out)
        }
    }
}
