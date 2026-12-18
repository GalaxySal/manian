//! Rasterises Turkish and English lines through the GDI glyph path into target/fontcheck.png.

use manian::ffi::{self, FontMetrics, Platform};

const W: usize = 1100;
const H: usize = 250;
const PAPER: [u8; 3] = [24, 26, 29];
const INK: [u8; 3] = [226, 222, 212];
const ACCENT: [u8; 3] = [214, 120, 64];

struct Canvas {
    px: Vec<u8>,
    glyph: Vec<u8>,
}

impl Canvas {
    fn new() -> Canvas {
        let mut px = Vec::with_capacity(W * H * 4);
        for _ in 0..W * H {
            px.extend_from_slice(&[PAPER[0], PAPER[1], PAPER[2], 255]);
        }
        Canvas { px, glyph: Vec::new() }
    }

    fn blend(&mut self, x: i64, y: i64, coverage: u8, color: [u8; 3]) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
            return;
        };
        if x >= W || y >= H {
            return;
        }
        let i = (y * W + x) * 4;
        let a = u32::from(coverage);
        if let Some(p) = self.px.get_mut(i..i + 3) {
            for (c, &t) in p.iter_mut().zip(&color) {
                *c = ((u32::from(*c) * (255 - a) + u32::from(t) * a + 127) / 255) as u8;
            }
        }
    }

    fn text(&mut self, platform: &Platform, face: &Face, s: &str, x: i64, baseline: i64, color: [u8; 3]) -> (i64, usize) {
        let mut pen = x;
        let mut missing = 0;
        let mut bitmap = std::mem::take(&mut self.glyph);
        for ch in s.chars() {
            let Some(g) = platform.font_glyph(face.id, u32::from(ch), &mut bitmap) else {
                missing += 1;
                continue;
            };
            let gx = pen + i64::from(g.bearing_x);
            let gy = baseline - i64::from(g.bearing_y);
            for (row, line) in bitmap.chunks_exact((g.width as usize).max(1)).take(g.height as usize).enumerate() {
                for (col, &c) in line.iter().enumerate() {
                    if c > 0 {
                        self.blend(gx + col as i64, gy + row as i64, c, color);
                    }
                }
            }
            pen += i64::from(g.advance);
        }
        self.glyph = bitmap;
        (pen, missing)
    }

    fn rule(&mut self, x0: i64, x1: i64, y: i64, color: [u8; 3]) {
        for x in x0..x1 {
            self.blend(x, y, 255, color);
        }
    }
}

struct Face {
    id: i32,
    metrics: FontMetrics,
}

fn open(platform: &Platform, name: &'static str, px: i32, weight: u32) -> Option<Face> {
    let (id, metrics) = platform.font_open(name, px, weight)?;
    println!("{name} {px}px w{weight}: ascent {} descent {} gap {}", metrics.ascent, metrics.descent, metrics.line_gap);
    Some(Face { id, metrics })
}

fn main() {
    let Some(platform) = Platform::open("Manian fontcheck", 320, 240, ffi::WINDOW_WINDOWED) else {
        eprintln!("window failed");
        return;
    };
    let faces = [
        open(&platform, "Bahnschrift", 44, 600),
        open(&platform, "Bahnschrift", 26, 400),
        open(&platform, "Segoe UI", 22, 400),
        open(&platform, "Segoe UI", 22, 700),
    ];
    if platform.font_open("Manian Nonexistent Face", 20, 400).is_some() {
        eprintln!("a missing face was silently substituted");
    } else {
        println!("missing face rejected");
    }
    let lines = [
        ("Gece yarısı Karaköy iskelesi", INK),
        ("ĞÜŞÖÇİ ğüşöçı — Şoför, çığlığı duyunca gözünü açtı.", ACCENT),
        ("Pijamalı hasta yağız şoföre çabucak güvendi. 0123456789", INK),
        ("The quick brown fox jumps over the lazy dog — 4,7 km", INK),
    ];
    let mut canvas = Canvas::new();
    let mut y = 24i64;
    let mut total_missing = 0;
    for (face, (line, color)) in faces.iter().zip(lines) {
        let Some(face) = face else {
            eprintln!("font missing for line: {line}");
            continue;
        };
        y += i64::from(face.metrics.ascent);
        let (end, missing) = canvas.text(&platform, face, line, 40, y, color);
        total_missing += missing;
        y += i64::from(face.metrics.descent) + i64::from(face.metrics.line_gap) + 14;
        canvas.rule(40, end, y - 7, [70, 72, 76]);
    }
    let space = faces.iter().flatten().next().and_then(|f| platform.font_glyph(f.id, u32::from(' '), &mut canvas.glyph));
    if let Some(g) = space {
        println!("space glyph: {}x{} advance {}", g.width, g.height, g.advance);
    }
    for f in faces.iter().flatten() {
        platform.font_close(f.id);
    }
    println!("missing glyphs: {total_missing}");
    let Some(png) = manian::png::encode_rgba(W as u32, H as u32, &canvas.px) else {
        eprintln!("png encode failed");
        return;
    };
    match std::fs::write("target/fontcheck.png", png) {
        Ok(()) => println!("wrote target/fontcheck.png ({W}x{H})"),
        Err(e) => eprintln!("write failed: {e}"),
    }
}
