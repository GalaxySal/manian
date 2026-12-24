//! What the windows are drawn with: colours, faces and a canvas that uses the graphics card where it can.
use crate::gdi::Sheet;
pub use crate::gdi::{Image, start};
use crate::gpu::Gpu;
use std::ffi::c_void;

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
impl Theme {
    /// The colours on the way from one theme to another: the ground slides, the writing changes sides halfway and stays readable.
    pub fn mix(self, to: Self, k: f32) -> Self {
        let mut back = self.back;
        for (o, to) in back.iter_mut().zip(to.back) {
            *o = (f32::from(*o) + (f32::from(to) - f32::from(*o)) * k).round() as u8;
        }
        Self { back, ..if k < 0.5 { self } else { to } }
    }
}
pub const fn theme(dark: bool) -> Theme {
    if dark { Theme { back: [24, 28, 32, 255], ink: [232, 226, 211, 255], alert: [232, 112, 86, 255], fine: [156, 184, 124, 255] } } else { Theme { back: PAPER, ink: INK, alert: OXIDE, fine: MOSS } }
}
/// One of the game's own faces, carried inside the program.
#[derive(Clone, Copy)]
pub struct Face {
    pub name: &'static str,
    /// Size against the size asked for, so that every face looks equally large.
    pub scale: f32,
    /// Distance from the top of a line to its baseline, in sizes asked for.
    pub base: f32,
    /// How far GDI+ has to raise the same line.
    pub lift: f32,
    pub bold: u32,
}
pub const NAME: Face = Face { name: "Brygada 1918", scale: 0.93, base: 0.995, lift: 0.0, bold: 600 };
pub const HEAD: Face = Face { name: "Alumni Sans", scale: 1.25, base: 0.995, lift: 0.18, bold: 600 };
pub const BODY: Face = Face { name: "Alegreya Sans", scale: 1.15, base: 1.06, lift: -0.19, bold: 700 };
pub(crate) const FILES: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/AlegreyaSans-Regular.ttf"),
    include_bytes!("../../../assets/fonts/AlegreyaSans-Bold.ttf"),
    include_bytes!("../../../assets/fonts/AlumniSans.ttf"),
    include_bytes!("../../../assets/fonts/Brygada1918.ttf"),
];

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn fade([r, g, b, a]: Col, k: f32) -> Col {
    [r, g, b, (f32::from(a) * k) as u8]
}

/// Everything the pages draw goes through here, in design units.
pub enum Canvas {
    Card(Box<Gpu>),
    Paper(Sheet),
}
macro_rules! either {
    ($c:expr, $s:ident => $e:expr) => {
        match $c {
            Canvas::Card($s) => $e,
            Canvas::Paper($s) => $e,
        }
    };
}
impl Canvas {
    pub(crate) fn card(window: Ptr, size: [i32; 2], scale: f32) -> Option<Self> {
        Gpu::new(Some(window), size.map(|v| v.max(1) as u32), scale).map(|g| Self::Card(Box::new(g)))
    }
    pub(crate) fn paper([w, h]: [i32; 2], scale: f32) -> Option<Self> {
        Sheet::new(w, h, scale).map(Self::Paper)
    }
    pub fn rect(&self, r: Rect, col: Col) {
        either!(self, c => c.rect(r, col));
    }
    /// Blends from one colour to another between two points.
    pub fn blend(&self, r: Rect, from: ([f32; 2], Col), to: ([f32; 2], Col)) {
        either!(self, c => c.blend(r, from, to));
    }
    pub fn round(&self, r: Rect, radius: f32, col: Col) {
        either!(self, c => c.round(r, radius, col));
    }
    pub fn shape(&self, at: &[[f32; 2]], col: Col) {
        either!(self, c => c.shape(at, col));
    }
    /// Fills an area with a picture, cropping whatever does not fit; `near` above one looks closer.
    pub fn picture(&self, i: &Image, r: Rect, near: f32) {
        let [iw, ih] = i.size;
        let k = (r[2] / iw).max(r[3] / ih) * near;
        let (sw, sh) = (r[2] / k, r[3] / k);
        either!(self, c => c.picture(i, r, [(iw - sw) * 0.5, (ih - sh) * 0.5, sw, sh]));
    }
    pub fn clip(&self, r: Option<Rect>) {
        either!(self, c => c.clip(r));
    }
    pub fn measure(&self, face: Face, size: f32, bold: bool, s: &str) -> f32 {
        either!(self, c => c.measure(face, size, bold, s))
    }
    /// Draws one line and returns its width.
    pub fn text(&self, face: Face, size: f32, bold: bool, at: [f32; 2], s: &str, col: Col) -> f32 {
        either!(self, c => c.text(face, size, bold, at, s, col));
        self.measure(face, size, bold, s)
    }
    pub fn mid(&self, face: Face, size: f32, bold: bool, [x, y]: [f32; 2], s: &str, col: Col) {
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
