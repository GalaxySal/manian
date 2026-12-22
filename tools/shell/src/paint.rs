//! Antialiased drawing through GDI+, which every Windows installation carries.
use std::ffi::c_void;
use std::ptr::null_mut;

type Ptr = *mut c_void;
pub type Rect = [f32; 4];
pub type Col = [u8; 4];

pub const PAPER: Col = [238, 230, 211, 255];
pub const INK: Col = [27, 32, 36, 255];
pub const OXIDE: Col = [186, 62, 40, 255];
pub const MOSS: Col = [92, 114, 70, 255];
/// Colours of a sheet: ground, writing, warnings and good news.
#[derive(Clone, Copy)]
pub struct Theme {
    pub back: Col,
    pub ink: Col,
    pub alert: Col,
    pub fine: Col,
}
pub const fn theme(dark: bool) -> Theme {
    if dark { Theme { back: [24, 28, 32, 255], ink: [232, 226, 211, 255], alert: [232, 112, 86, 255], fine: [156, 184, 124, 255] } } else { Theme { back: PAPER, ink: INK, alert: OXIDE, fine: MOSS } }
}
pub const HEAD: &str = "Bahnschrift";
pub const BODY: &str = "Segoe UI";

#[repr(C)]
struct Startup {
    version: u32,
    debug: Ptr,
    no_thread: i32,
    no_codecs: i32,
}
#[link(name = "gdiplus", kind = "raw-dylib")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const Startup, out: Ptr) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32, scan: Ptr, out: *mut Ptr) -> i32;
    fn GdipCreateBitmapFromStream(stream: Ptr, out: *mut Ptr) -> i32;
    fn GdipGetImageGraphicsContext(image: Ptr, out: *mut Ptr) -> i32;
    fn GdipCreateFromHDC(dc: Ptr, out: *mut Ptr) -> i32;
    fn GdipDeleteGraphics(g: Ptr) -> i32;
    fn GdipDisposeImage(i: Ptr) -> i32;
    fn GdipSetSmoothingMode(g: Ptr, mode: i32) -> i32;
    fn GdipSetTextRenderingHint(g: Ptr, mode: i32) -> i32;
    fn GdipSetInterpolationMode(g: Ptr, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: Ptr, mode: i32) -> i32;
    fn GdipScaleWorldTransform(g: Ptr, x: f32, y: f32, order: i32) -> i32;
    fn GdipSetClipRect(g: Ptr, x: f32, y: f32, w: f32, h: f32, mode: i32) -> i32;
    fn GdipResetClip(g: Ptr) -> i32;
    fn GdipCreateSolidFill(argb: u32, out: *mut Ptr) -> i32;
    fn GdipCreateLineBrush(a: *const [f32; 2], b: *const [f32; 2], c0: u32, c1: u32, wrap: i32, out: *mut Ptr) -> i32;
    fn GdipDeleteBrush(b: Ptr) -> i32;
    fn GdipFillRectangle(g: Ptr, b: Ptr, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipCreatePath(mode: i32, out: *mut Ptr) -> i32;
    fn GdipAddPathArc(p: Ptr, x: f32, y: f32, w: f32, h: f32, from: f32, sweep: f32) -> i32;
    fn GdipAddPathPolygon(p: Ptr, at: *const [f32; 2], n: i32) -> i32;
    fn GdipClosePathFigure(p: Ptr) -> i32;
    fn GdipFillPath(g: Ptr, b: Ptr, p: Ptr) -> i32;
    fn GdipDeletePath(p: Ptr) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, set: Ptr, out: *mut Ptr) -> i32;
    fn GdipDeleteFontFamily(f: Ptr) -> i32;
    fn GdipCreateFont(family: Ptr, size: f32, style: i32, unit: i32, out: *mut Ptr) -> i32;
    fn GdipDeleteFont(f: Ptr) -> i32;
    fn GdipStringFormatGetGenericTypographic(out: *mut Ptr) -> i32;
    fn GdipDrawString(g: Ptr, s: *const u16, n: i32, font: Ptr, r: *const Rect, format: Ptr, brush: Ptr) -> i32;
    fn GdipMeasureString(g: Ptr, s: *const u16, n: i32, font: Ptr, r: *const Rect, format: Ptr, out: *mut Rect, chars: *mut i32, lines: *mut i32) -> i32;
    fn GdipDrawImageRectRect(g: Ptr, i: Ptr, dx: f32, dy: f32, dw: f32, dh: f32, sx: f32, sy: f32, sw: f32, sh: f32, unit: i32, attr: Ptr, abort: Ptr, data: Ptr) -> i32;
    fn GdipDrawImageRect(g: Ptr, i: Ptr, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipGetImageWidth(i: Ptr, out: *mut u32) -> i32;
    fn GdipGetImageHeight(i: Ptr, out: *mut u32) -> i32;
}
#[link(name = "shlwapi", kind = "raw-dylib")]
unsafe extern "system" {
    fn SHCreateMemStream(data: *const u8, len: u32) -> Ptr;
}
#[cfg(feature = "probe")]
#[link(name = "gdiplus", kind = "raw-dylib")]
unsafe extern "system" {
    fn GdipSaveImageToFile(i: Ptr, name: *const u16, class: *const [u8; 16], params: Ptr) -> i32;
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn argb([r, g, b, a]: Col) -> u32 {
    u32::from_be_bytes([a, r, g, b])
}
pub fn fade([r, g, b, a]: Col, k: f32) -> Col {
    [r, g, b, (f32::from(a) * k) as u8]
}

/// Must run once before anything is painted.
pub fn start() -> bool {
    let mut token = 0;
    let input = Startup { version: 1, debug: null_mut(), no_thread: 0, no_codecs: 0 };
    unsafe { GdiplusStartup(&mut token, &input, null_mut()) == 0 }
}

pub struct Image {
    raw: Ptr,
    pub size: [f32; 2],
}
impl Image {
    pub fn decode(file: &'static [u8]) -> Option<Self> {
        let mut raw = null_mut();
        let mut size = [0u32; 2];
        unsafe {
            let s = SHCreateMemStream(file.as_ptr(), file.len() as u32);
            if s.is_null() || GdipCreateBitmapFromStream(s, &mut raw) != 0 {
                return None;
            }
            GdipGetImageWidth(raw, &mut size[0]);
            GdipGetImageHeight(raw, &mut size[1]);
        }
        Some(Self { raw, size: size.map(|v| v as f32) })
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe { GdipDisposeImage(self.raw) };
    }
}

/// An off-screen picture of the window, `scale` pixels to the design unit.
pub struct Canvas {
    image: Ptr,
    g: Ptr,
    format: Ptr,
}
impl Canvas {
    pub fn new(w: i32, h: i32, scale: f32) -> Option<Self> {
        let (mut image, mut g, mut format) = (null_mut(), null_mut(), null_mut());
        unsafe {
            if GdipCreateBitmapFromScan0(w, h, 0, 0x000E_200B, null_mut(), &mut image) != 0 {
                return None;
            }
            if GdipGetImageGraphicsContext(image, &mut g) != 0 || GdipStringFormatGetGenericTypographic(&mut format) != 0 {
                GdipDisposeImage(image);
                return None;
            }
            GdipSetSmoothingMode(g, 4);
            GdipSetTextRenderingHint(g, 4);
            GdipSetInterpolationMode(g, 7);
            GdipSetPixelOffsetMode(g, 4);
            GdipScaleWorldTransform(g, scale, scale, 0);
        }
        Some(Self { image, g, format })
    }
    pub(crate) fn show(&self, dc: Ptr, w: i32, h: i32) {
        let mut g = null_mut();
        unsafe {
            if GdipCreateFromHDC(dc, &mut g) == 0 {
                GdipSetInterpolationMode(g, 5);
                GdipSetPixelOffsetMode(g, 4);
                GdipDrawImageRect(g, self.image, 0.0, 0.0, w as f32, h as f32);
                GdipDeleteGraphics(g);
            }
        }
    }
    #[cfg(feature = "probe")]
    pub fn save(&self, path: &str) -> bool {
        const PNG: [u8; 16] = [0x06, 0xF4, 0x7C, 0x55, 0x04, 0x1A, 0xD3, 0x11, 0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E];
        unsafe { GdipSaveImageToFile(self.image, wide(path).as_ptr(), &PNG, null_mut()) == 0 }
    }

    fn fill(&self, col: Col, f: impl FnOnce(Ptr)) {
        let mut b = null_mut();
        unsafe {
            if GdipCreateSolidFill(argb(col), &mut b) == 0 {
                f(b);
                GdipDeleteBrush(b);
            }
        }
    }
    pub fn rect(&self, [x, y, w, h]: Rect, col: Col) {
        self.fill(col, |b| unsafe {
            GdipFillRectangle(self.g, b, x, y, w, h);
        });
    }
    /// Blends from one colour to another between two points.
    pub fn blend(&self, [x, y, w, h]: Rect, from: ([f32; 2], Col), to: ([f32; 2], Col)) {
        let mut b = null_mut();
        unsafe {
            if GdipCreateLineBrush(&from.0, &to.0, argb(from.1), argb(to.1), 3, &mut b) == 0 {
                GdipFillRectangle(self.g, b, x, y, w, h);
                GdipDeleteBrush(b);
            }
        }
    }
    pub fn round(&self, [x, y, w, h]: Rect, r: f32, col: Col) {
        let d = (r * 2.0).min(w).min(h).max(0.1);
        self.path(col, |p| unsafe {
            GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p);
        });
    }
    pub fn shape(&self, at: &[[f32; 2]], col: Col) {
        self.path(col, |p| unsafe {
            GdipAddPathPolygon(p, at.as_ptr(), at.len() as i32);
        });
    }
    fn path(&self, col: Col, f: impl FnOnce(Ptr)) {
        let mut p = null_mut();
        unsafe {
            if GdipCreatePath(1, &mut p) != 0 {
                return;
            }
            f(p);
            self.fill(col, |b| {
                GdipFillPath(self.g, b, p);
            });
            GdipDeletePath(p);
        }
    }
    /// Fills an area with a picture, cropping whatever does not fit.
    pub fn picture(&self, i: &Image, [x, y, w, h]: Rect) {
        let [iw, ih] = i.size;
        let k = (w / iw).max(h / ih);
        let (sw, sh) = (w / k, h / k);
        unsafe { GdipDrawImageRectRect(self.g, i.raw, x, y, w, h, (iw - sw) * 0.5, (ih - sh) * 0.5, sw, sh, 2, null_mut(), null_mut(), null_mut()) };
    }
    pub fn clip(&self, r: Option<Rect>) {
        unsafe {
            match r {
                Some([x, y, w, h]) => GdipSetClipRect(self.g, x, y, w, h, 0),
                None => GdipResetClip(self.g),
            }
        };
    }

    fn font<T>(&self, face: &str, size: f32, bold: bool, f: impl FnOnce(Ptr) -> T) -> Option<T> {
        let (mut family, mut font) = (null_mut(), null_mut());
        let mut out = None;
        unsafe {
            if [face, BODY].iter().any(|n| GdipCreateFontFamilyFromName(wide(n).as_ptr(), null_mut(), &mut family) == 0) {
                if GdipCreateFont(family, size, i32::from(bold), 2, &mut font) == 0 {
                    out = Some(f(font));
                    GdipDeleteFont(font);
                }
                GdipDeleteFontFamily(family);
            }
        }
        out
    }
    pub fn measure(&self, face: &str, size: f32, bold: bool, s: &str) -> f32 {
        let t: Vec<u16> = s.encode_utf16().collect();
        let (area, mut out) = ([0.0, 0.0, 9000.0, 900.0], [0.0f32; 4]);
        self.font(face, size, bold, |f| unsafe {
            GdipMeasureString(self.g, t.as_ptr(), t.len() as i32, f, &area, self.format, &mut out, null_mut(), null_mut());
            out[2]
        })
        .unwrap_or(0.0)
    }
    /// Draws one line and returns its width.
    pub fn text(&self, face: &str, size: f32, bold: bool, [x, y]: [f32; 2], s: &str, col: Col) -> f32 {
        let t: Vec<u16> = s.encode_utf16().collect();
        self.font(face, size, bold, |f| {
            self.fill(col, |b| unsafe {
                GdipDrawString(self.g, t.as_ptr(), t.len() as i32, f, &[x, y, 9000.0, 900.0], self.format, b);
            });
        });
        self.measure(face, size, bold, s)
    }
    pub fn mid(&self, face: &str, size: f32, bold: bool, [x, y]: [f32; 2], s: &str, col: Col) {
        let w = self.measure(face, size, bold, s);
        self.text(face, size, bold, [x - w * 0.5, y], s, col);
    }
    /// Draws wrapped lines and returns the height used.
    pub fn block(&self, size: f32, [x, y]: [f32; 2], width: f32, s: &str, col: Col) -> f32 {
        let mut top = y;
        let mut line = String::new();
        for w in s.split(' ') {
            let longer = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
            if self.measure(BODY, size, false, &longer) > width && !line.is_empty() {
                self.text(BODY, size, false, [x, top], &line, col);
                top += size * 1.5;
                line = w.to_string();
            } else {
                line = longer;
            }
        }
        self.text(BODY, size, false, [x, top], &line, col);
        top + size * 1.5 - y
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.image);
        }
    }
}
