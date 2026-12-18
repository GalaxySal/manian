//! Loading screen and the developer overlay (F3).

use crate::ffi::Platform;
use crate::render::{Align, Canvas, FontKey};

/// Loading progress: `None` while the amount of work is unknown.
pub fn loading(c: &mut Canvas, p: &Platform, w: u32, h: u32, status: &str, progress: Option<f32>, time: f32) {
    let (wf, hf) = (w as f32, h as f32);
    let s = (hf / 720.0).clamp(0.75, 2.0);
    c.fill_rect(0.0, 0.0, wf, hf, [13, 14, 16, 255]);
    let title = FontKey::sans((54.0 * s) as u16, 300);
    let x = (wf * 0.08).round();
    let y = (hf * 0.62).round();
    let mut cx = x;
    for ch in "MANIAN".chars() {
        let mut buf = [0u8; 4];
        let g = ch.encode_utf8(&mut buf);
        c.text(p, title, cx, y, g, [236, 230, 218, 255]);
        cx += c.measure(p, title, g) + 14.0 * s;
    }
    let small = FontKey::sans((15.0 * s) as u16, 400);
    let by = y + 82.0 * s;
    c.text(p, small, x, by, status, [200, 194, 182, 190]);
    let bw = (cx - x - 14.0 * s).max(260.0 * s);
    let ty = by + 30.0 * s;
    c.fill_rect(x, ty, bw, 1.0, [236, 230, 218, 48]);
    match progress {
        Some(f) => c.fill_rect(x, ty - 0.5, bw * f.clamp(0.0, 1.0), 2.0, [214, 128, 70, 230]),
        None => {
            let seg = bw * 0.18;
            let k = (time * 0.6).fract();
            let a = x + (bw + seg) * k - seg;
            let (l, r) = (a.max(x), (a + seg).min(x + bw));
            if r > l {
                c.fill_rect(l, ty - 0.5, r - l, 2.0, [214, 128, 70, 230]);
            }
        }
    }
}

/// Monospace-free key/value block in the top-left corner.
pub fn dev(c: &mut Canvas, p: &Platform, lines: &[(&str, String)]) {
    let font = FontKey::sans(14, 400);
    let lh = c.line_height(p, font).max(14.0) + 2.0;
    let w = 330.0;
    c.fill_rect(8.0, 8.0, w, lh * lines.len() as f32 + 12.0, [8, 9, 11, 170]);
    for (i, (k, v)) in lines.iter().enumerate() {
        let y = 14.0 + i as f32 * lh;
        c.text(p, font, 16.0, y, k, [170, 166, 158, 255]);
        c.text_aligned(p, font, 110.0, y, w - 110.0, Align::Left, v, [238, 234, 226, 255]);
    }
}
