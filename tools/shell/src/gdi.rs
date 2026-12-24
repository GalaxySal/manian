//! Antialiased drawing through GDI+, which every Windows installation carries.
use crate::paint::{BODY, Col, FILES, Face, Rect, wide};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;

type Ptr = *mut c_void;
/// GDI+'s list of the game's faces.
static FACES: OnceLock<usize> = OnceLock::new();

#[repr(C)]
struct Startup {
    version: u32,
    debug: Ptr,
    no_thread: i32,
    no_codecs: i32,
}
const DOTS: i32 = 0x000E_200B;
#[repr(C)]
struct Held {
    size: [u32; 2],
    stride: i32,
    format: i32,
    scan: Ptr,
    reserved: usize,
}
#[link(name = "gdiplus", kind = "raw-dylib")]
unsafe extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const Startup, out: Ptr) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, format: i32, scan: Ptr, out: *mut Ptr) -> i32;
    fn GdipCreateBitmapFromStream(stream: Ptr, out: *mut Ptr) -> i32;
    fn GdipGetImageGraphicsContext(image: Ptr, out: *mut Ptr) -> i32;
    fn GdipCreateFromHDC(dc: Ptr, out: *mut Ptr) -> i32;
    fn GdipDeleteGraphics(g: Ptr) -> i32;
    fn GdipBitmapLockBits(i: Ptr, r: *const [i32; 4], how: u32, format: i32, out: *mut Held) -> i32;
    fn GdipBitmapUnlockBits(i: Ptr, held: *mut Held) -> i32;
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
    fn GdipNewPrivateFontCollection(out: *mut Ptr) -> i32;
    fn GdipPrivateAddMemoryFont(set: Ptr, file: *const u8, len: i32) -> i32;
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

fn argb([r, g, b, a]: Col) -> u32 {
    u32::from_be_bytes([a, r, g, b])
}
/// Must run once before anything is painted.
pub fn start() -> bool {
    let mut token = 0;
    let input = Startup { version: 1, debug: null_mut(), no_thread: 0, no_codecs: 0 };
    let ok = unsafe { GdiplusStartup(&mut token, &input, null_mut()) == 0 };
    FACES.get_or_init(|| {
        let mut set = null_mut();
        unsafe {
            GdipNewPrivateFontCollection(&mut set);
            for f in FILES {
                // GDI+ reads the file in place for as long as the program runs, and only from an even address.
                let kept: &[u64] = f.chunks(8).map(|c| c.iter().rev().fold(0, |v, b| v << 8 | u64::from(*b))).collect::<Vec<_>>().leak();
                GdipPrivateAddMemoryFont(set, kept.as_ptr().cast(), f.len() as i32);
            }
        }
        set as usize
    });
    ok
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
    pub(crate) fn key(&self) -> usize {
        self.raw as usize
    }
    /// The picture as bytes, blue first, with its width and height.
    pub(crate) fn dots(&self) -> Option<(Vec<u8>, [u32; 2])> {
        let size = self.size.map(|v| v as u32);
        let area = [0, 0, size[0] as i32, size[1] as i32];
        let mut out = vec![0u8; (size[0] * size[1] * 4) as usize];
        // The bits go straight into `out`.
        let mut held = Held { size, stride: size[0] as i32 * 4, format: DOTS, scan: out.as_mut_ptr().cast(), reserved: 0 };
        let read = unsafe { GdipBitmapLockBits(self.raw, &area, 5, DOTS, &mut held) == 0 && GdipBitmapUnlockBits(self.raw, &mut held) == 0 };
        read.then_some((out, size))
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe { GdipDisposeImage(self.raw) };
    }
}

/// An off-screen picture of the window, `scale` pixels to the design unit, for machines where the graphics card cannot be used.
pub struct Sheet {
    image: Ptr,
    g: Ptr,
    format: Ptr,
}
impl Sheet {
    pub fn new(w: i32, h: i32, scale: f32) -> Option<Self> {
        let (mut image, mut g, mut format) = (null_mut(), null_mut(), null_mut());
        unsafe {
            if GdipCreateBitmapFromScan0(w, h, 0, DOTS, null_mut(), &mut image) != 0 {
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

    /// A sheet that already holds a finished frame.
    #[cfg(feature = "probe")]
    pub fn of(dots: &mut [u8], w: i32, h: i32) -> Option<Self> {
        let (mut image, mut g, mut format) = (null_mut(), null_mut(), null_mut());
        unsafe {
            let made = GdipCreateBitmapFromScan0(w, h, w * 4, DOTS, dots.as_mut_ptr().cast(), &mut image) == 0 && GdipGetImageGraphicsContext(image, &mut g) == 0;
            (made && GdipStringFormatGetGenericTypographic(&mut format) == 0).then_some(Self { image, g, format })
        }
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
    pub fn picture(&self, i: &Image, [x, y, w, h]: Rect, [sx, sy, sw, sh]: Rect) {
        unsafe { GdipDrawImageRectRect(self.g, i.raw, x, y, w, h, sx, sy, sw, sh, 2, null_mut(), null_mut(), null_mut()) };
    }
    pub fn clip(&self, r: Option<Rect>) {
        unsafe {
            match r {
                Some([x, y, w, h]) => GdipSetClipRect(self.g, x, y, w, h, 0),
                None => GdipResetClip(self.g),
            }
        };
    }

    fn font<T>(&self, face: Face, size: f32, bold: bool, f: impl FnOnce(Ptr) -> T) -> Option<T> {
        let (mut family, mut font) = (null_mut(), null_mut());
        let mut out = None;
        unsafe {
            // GDI+ turns variable fonts down now and then; the plain one always works.
            let set = FACES.get().map_or(null_mut(), |s| *s as Ptr);
            if [face.name, BODY.name].iter().any(|n| GdipCreateFontFamilyFromName(wide(n).as_ptr(), set, &mut family) == 0) {
                if GdipCreateFont(family, size * face.scale, i32::from(bold), 2, &mut font) == 0 {
                    out = Some(f(font));
                    GdipDeleteFont(font);
                }
                GdipDeleteFontFamily(family);
            }
        }
        out
    }
    pub fn measure(&self, face: Face, size: f32, bold: bool, s: &str) -> f32 {
        let t: Vec<u16> = s.encode_utf16().collect();
        let (area, mut out) = ([0.0, 0.0, 9000.0, 900.0], [0.0f32; 4]);
        self.font(face, size, bold, |f| unsafe {
            GdipMeasureString(self.g, t.as_ptr(), t.len() as i32, f, &area, self.format, &mut out, null_mut(), null_mut());
            out[2]
        })
        .unwrap_or(0.0)
    }
    pub fn text(&self, face: Face, size: f32, bold: bool, [x, y]: [f32; 2], s: &str, col: Col) {
        let t: Vec<u16> = s.encode_utf16().collect();
        self.font(face, size, bold, |f| {
            self.fill(col, |b| unsafe {
                GdipDrawString(self.g, t.as_ptr(), t.len() as i32, f, &[x, y - face.lift * size, 9000.0, 900.0], self.format, b);
            });
        });
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            GdipDisposeImage(self.image);
        }
    }
}
