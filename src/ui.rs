use crate::ffi::{self, Glyph, Vertex};
use crate::math::*;
use crate::render::{Run, UiBatch};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};

static LANG: AtomicU8 = AtomicU8::new(0);
pub fn set_lang(l: u8) {
    LANG.store(l, Ordering::Relaxed);
}
/// Picks the text for the active language.
pub fn tr<'a>(turkish: &'a str, english: &'a str) -> &'a str {
    if LANG.load(Ordering::Relaxed) == 0 { turkish } else { english }
}
pub fn upper(s: &str) -> String {
    if LANG.load(Ordering::Relaxed) == 0 { s.chars().flat_map(|c| if c == 'i' { vec!['İ'] } else { c.to_uppercase().collect() }).collect() } else { s.to_uppercase() }
}

pub type Col = [u8; 4];
pub const PAPER: Col = [238, 230, 211, 255];
pub const INK: Col = [27, 32, 36, 255];
pub const OXIDE: Col = [186, 62, 40, 255];
pub const SEA: Col = [122, 156, 166, 255];
pub const MUSTARD: Col = [212, 164, 62, 255];
pub const MOSS: Col = [112, 132, 88, 255];
pub fn fade(c: Col, a: f32) -> Col {
    let [r, g, b, k] = c;
    [r, g, b, (f32::from(k) * a.clamp(0.0, 1.0)) as u8]
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Tiny,
    Text,
    Head,
    Figure,
    Name,
    Title,
    /// The phone's own faces.
    Small,
    Label,
    Clock,
    Icon,
    /// Fixed width, for the laptop's console.
    Mono,
}
const FACES: [(Font, &str, f32, i32); 11] = [
    (Font::Tiny, "Bahnschrift", 14.0, 400),
    (Font::Text, "Bahnschrift", 19.0, 400),
    (Font::Head, "Bahnschrift", 27.0, 600),
    (Font::Figure, "Bahnschrift", 46.0, 300),
    (Font::Name, "Constantia", 32.0, 400),
    (Font::Title, "Constantia", 92.0, 400),
    (Font::Small, "Segoe UI", 13.0, 400),
    (Font::Label, "Segoe UI", 15.5, 600),
    (Font::Clock, "Segoe UI", 54.0, 300),
    (Font::Icon, "Segoe MDL2 Assets", 24.0, 400),
    (Font::Mono, "Consolas", 15.0, 400),
];
const ATLAS: u32 = 2048;
/// Side of the filled circle baked into the atlas for rounded shapes.
const DOT: u32 = 128;

/// Glyphs of the system icon font used by the phone.
pub mod icon {
    pub const PIN: char = '\u{E707}';
    pub const CHAT: char = '\u{E8BD}';
    pub const CALL: char = '\u{E717}';
    pub const CAMERA: char = '\u{E722}';
    pub const PHOTO: char = '\u{E91B}';
    pub const GEAR: char = '\u{E713}';
    pub const CARD: char = '\u{E8C7}';
    pub const CAR: char = '\u{E804}';
    pub const SUN: char = '\u{E706}';
    pub const CLOUD: char = '\u{E753}';
    pub const MUSIC: char = '\u{E8D6}';
    pub const PARCEL: char = '\u{E7B8}';
    pub const HOME: char = '\u{E80F}';
    pub const BACK: char = '\u{E72B}';
    pub const NEXT: char = '\u{E76C}';
    pub const CLOSE: char = '\u{E711}';
    pub const BIN: char = '\u{E74D}';
    pub const HANG: char = '\u{E778}';
    pub const PERSON: char = '\u{E77B}';
    pub const STAR: char = '\u{E735}';
    pub const WRENCH: char = '\u{E90F}';
    pub const HEART: char = '\u{E95E}';
    pub const PAPER: char = '\u{E12A}';
    pub const PLAY: char = '\u{E768}';
    pub const PAUSE: char = '\u{E769}';
    pub const MOON: char = '\u{E708}';
    pub const BELL: char = '\u{EA8F}';
    pub const MUTE: char = '\u{E7ED}';
    pub const TAG: char = '\u{E8EC}';
    pub const GO: char = '\u{E819}';
    pub const FOLDER: char = '\u{EC50}';
    pub const GLOBE: char = '\u{E774}';
    pub const MAIL: char = '\u{E715}';
    pub const CALC: char = '\u{E8EF}';
    pub const GAME: char = '\u{E7FC}';
    pub const PROMPT: char = '\u{E756}';
    pub const SEARCH: char = '\u{E721}';
    pub const WIFI: char = '\u{E701}';
    pub const VOLUME: char = '\u{E767}';
    pub const LEAST: char = '\u{E921}';
    pub const MOST: char = '\u{E922}';
    pub const LESS: char = '\u{E923}';
    pub const CROSS: char = '\u{E8BB}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const BULB: char = '\u{EA80}';
    pub const KEYS: char = '\u{E765}';
    pub const MOUSE: char = '\u{E962}';
    pub const HEADSET: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const AGAIN: char = '\u{E72C}';
    pub const NOTE: char = '\u{E70B}';
    pub const LAPTOP: char = '\u{E7F8}';
    pub const MINE: char = '\u{E7C1}';
    pub const PLUS: char = '\u{E710}';
    pub const CHART: char = '\u{E9D9}';
    pub const COLOUR: char = '\u{E790}';
    pub const UP: char = '\u{E74A}';
    pub const CART: char = '\u{E7BF}';
    pub const SCISSORS: char = '\u{E8C6}';
    pub const PANEL: char = '\u{E89F}';
    pub const PAIR: char = '\u{E89A}';
    pub const WIDE: char = '\u{E740}';
    pub const ALL: [char; 63] = [
        PIN, CHAT, CALL, CAMERA, PHOTO, GEAR, CARD, CAR, SUN, CLOUD, MUSIC, PARCEL, HOME, BACK, NEXT, CLOSE, BIN, HANG, PERSON, STAR, WRENCH, HEART, PAPER, PLAY, PAUSE, MOON, BELL, MUTE, TAG, GO,
        FOLDER, GLOBE, MAIL, CALC, GAME, PROMPT, SEARCH, WIFI, VOLUME, LEAST, MOST, LESS, CROSS, POWER, LOCK, BULB, KEYS, MOUSE, HEADSET, SPEAKER, AGAIN, NOTE, LAPTOP, MINE, PLUS, CHART, COLOUR, UP,
        CART, SCISSORS, PANEL, PAIR, WIDE,
    ];
}

struct Letter {
    g: Glyph,
    uv: [f32; 4],
}
pub struct Ui {
    pub batch: UiBatch,
    pub atlas: u32,
    letters: HashMap<(Font, char), Letter>,
    metric: HashMap<Font, (f32, f32)>,
    baked: f32,
    pub k: f32,
    pub w: f32,
    pub h: f32,
    clip: [i32; 4],
    /// Added to every position, so a surface can be laid out in its own coordinates.
    pub origin: V2,
}

impl Ui {
    pub fn new(size: [u32; 2]) -> Self {
        let baked = (size[1] as f32 / 900.0).clamp(0.7, 1.7);
        let atlas = ffi::texture(ATLAS, ATLAS, 1, 1, Some(&vec![0; (ATLAS * ATLAS) as usize]));
        ffi::texture_update(atlas, 0, 0, 4, 4, &[255; 16]);
        let mut u = Self { batch: UiBatch::default(), atlas, letters: HashMap::new(), metric: HashMap::new(), baked, k: 1.0, w: 1440.0, h: 900.0, clip: [0; 4], origin: V2::default() };
        let dot: Vec<u8> = (0..DOT * DOT)
            .map(|i| {
                let r = DOT as f32 * 0.5;
                let d = v2((i % DOT) as f32 + 0.5 - r, (i / DOT) as f32 + 0.5 - r).len();
                ((r - 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8
            })
            .collect();
        ffi::texture_update(atlas, 8, 0, DOT, DOT, &dot);
        let mut pen = (12 + DOT, 0u32, DOT);
        let mut px = vec![0u8; 256 * 256];
        let set: Vec<char> = (' '..='~').chain("çğıöşüÇĞİÖŞÜâîû·–—’“”•°₺→←↑↓×÷√±…".chars()).collect();
        for (f, face, size, weight) in FACES {
            let (h, asc, line) = ffi::font_open(face, (size * baked) as i32, weight);
            u.metric.insert(f, (asc as f32, line as f32));
            for c in if f == Font::Icon { &icon::ALL[..] } else { &set[..] } {
                if f == Font::Title && !c.is_alphabetic() || f == Font::Clock && !c.is_ascii() && *c != '°' {
                    continue;
                }
                let Some(g) = ffi::font_glyph(h, *c as u32, &mut px) else { continue };
                if pen.0 + g.w + 2 > ATLAS {
                    pen = (0, pen.1 + pen.2 + 2, 0);
                }
                if pen.1 + g.h + 2 > ATLAS {
                    break;
                }
                if g.w > 0 {
                    ffi::texture_update(atlas, pen.0, pen.1, g.w, g.h, &px);
                }
                let s = 1.0 / ATLAS as f32;
                u.letters.insert((f, *c), Letter { g, uv: [pen.0 as f32 * s, pen.1 as f32 * s, (pen.0 + g.w) as f32 * s, (pen.1 + g.h) as f32 * s] });
                pen = (pen.0 + g.w + 2, pen.1, pen.2.max(g.h));
            }
        }
        u
    }
    /// Starts a batch for a surface `size` pixels large with a fixed virtual height.
    pub fn begin(&mut self, size: [u32; 2], tall: f32) {
        self.batch.verts.clear();
        self.batch.runs.clear();
        self.k = size[1] as f32 / tall;
        self.h = tall;
        self.w = size[0] as f32 / self.k;
        self.clip = [0, 0, 0, 0];
        self.origin = V2::default();
    }
    pub fn clip(&mut self, r: Option<[f32; 4]>) {
        let o = self.origin;
        self.clip = r.map_or([0; 4], |[x, y, w, h]| [x + o.x, y + o.y, w.max(1.0), h.max(1.0)].map(|v| (v * self.k) as i32));
    }
    fn run(&mut self, image: u32) {
        let clip = self.clip;
        if self.batch.runs.last().is_none_or(|r| r.image != image || r.clip != clip) {
            self.batch.runs.push(Run { start: self.batch.verts.len(), image, clip });
        }
    }
    pub fn quad(&mut self, p: [V2; 4], uv: [[f32; 2]; 4], col: Col, image: u32) {
        self.run(image);
        for (p, uv) in p.iter().zip(uv) {
            let p = *p + self.origin;
            self.batch.verts.push(Vertex { pos: [p.x * self.k, p.y * self.k, 0.0], nrm: [0; 4], uv, col });
        }
    }
    pub fn shape(&mut self, p: [V2; 4], col: Col) {
        let c = 2.0 / ATLAS as f32;
        self.quad(p, [[c, c]; 4], col, 0);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Col) {
        self.shape([v2(x, y), v2(x + w, y), v2(x + w, y + h), v2(x, y + h)], col);
    }
    /// Four corners, each with its own colour.
    pub fn blend(&mut self, p: [V2; 4], cols: [Col; 4]) {
        self.shape(p, cols[0]);
        for (v, c) in self.batch.verts.iter_mut().rev().zip(cols.iter().rev()) {
            v.col = *c;
        }
    }
    pub fn image(&mut self, x: f32, y: f32, w: f32, h: f32, tex: u32, uv: [f32; 4], col: Col) {
        let [a, b, c, d] = uv;
        self.quad([v2(x, y), v2(x + w, y), v2(x + w, y + h), v2(x, y + h)], [[a, b], [c, b], [c, d], [a, d]], col, tex);
    }
    /// Like `image`, but the texture's alpha cuts the shape out.
    pub fn stamp(&mut self, x: f32, y: f32, w: f32, h: f32, tex: u32, uv: [f32; 4], col: Col) {
        self.image(x, y, w, h, tex, uv, col);
        for v in self.batch.verts.iter_mut().rev().take(4) {
            v.nrm = [255; 4];
        }
    }
    /// Rectangle with smooth corners of radius `r`.
    pub fn round(&mut self, [x, y, w, h]: [f32; 4], r: f32, col: Col) {
        let r = r.min(w * 0.5).min(h * 0.5);
        let s = 1.0 / ATLAS as f32;
        let (d, half) = (DOT as f32 * s, DOT as f32 * 0.5 * s);
        let u0 = 8.0 * s;
        let (xs, ys) = ([x, x + r, x + w - r, x + w], [y, y + r, y + h - r, y + h]);
        let (us, vs) = ([u0, u0 + half, u0 + half, u0 + d], [0.0, half, half, d]);
        for (j, (yy, vv)) in ys.windows(2).zip(vs.windows(2)).enumerate() {
            for (i, (xx, uu)) in xs.windows(2).zip(us.windows(2)).enumerate() {
                let ([x0, x1], [y0, y1], [a, c], [b, e]) = ([xx.at(0), xx.at(1)], [yy.at(0), yy.at(1)], [uu.at(0), uu.at(1)], [vv.at(0), vv.at(1)]);
                if x1 - x0 > 0.01 && y1 - y0 > 0.01 && (i != 1 || j != 1 || w > r * 2.0) {
                    self.quad([v2(x0, y0), v2(x1, y0), v2(x1, y1), v2(x0, y1)], [[a, b], [c, b], [c, e], [a, e]], col, 0);
                }
            }
        }
    }
    /// An icon centred on a point, `size` times its natural 24 units.
    pub fn icon(&mut self, c: V2, i: char, size: f32, col: Col) {
        let Some(l) = self.letters.get(&(Font::Icon, i)) else { return };
        let (w, h) = (l.g.w as f32 / self.baked * size * 0.5, l.g.h as f32 / self.baked * size * 0.5);
        let [a, b, d, e] = l.uv;
        self.quad([c + v2(-w, -h), c + v2(w, -h), c + v2(w, h), c + v2(-w, h)], [[a, b], [d, b], [d, e], [a, e]], col, 0);
    }
    pub fn line(&mut self, a: V2, b: V2, w: f32, col: Col) {
        let n = (b - a).norm().perp() * (w * 0.5);
        self.shape([a + n, b + n, b - n, a - n], col);
    }
    pub fn disc(&mut self, c: V2, r: f32, col: Col) {
        let n = 14;
        for i in (0..n).step_by(2) {
            let p = |i: i32| {
                let a = i as f32 / n as f32 * TAU;
                c + v2(a.cos(), a.sin()) * r
            };
            self.shape([c, p(i), p(i + 1), p(i + 2)], col);
        }
    }
    pub fn arc(&mut self, c: V2, r: f32, a0: f32, a1: f32, w: f32, col: Col) {
        let n = ((a1 - a0).abs() * 8.0).ceil().max(1.0) as i32;
        for i in 0..n {
            let p = |i: i32, r: f32| {
                let a = lerp(a0, a1, i as f32 / n as f32);
                c + v2(a.sin(), -a.cos()) * r
            };
            self.shape([p(i, r), p(i + 1, r), p(i + 1, r - w), p(i, r - w)], col);
        }
    }
    pub fn measure(&self, f: Font, s: &str) -> f32 {
        s.chars().filter_map(|c| self.letters.get(&(f, c))).map(|l| l.g.advance).sum::<f32>() / self.baked
    }
    pub fn line_height(&self, f: Font) -> f32 {
        self.metric.get(&f).map_or(20.0, |m| m.1) / self.baked
    }
    /// Draws text with its top edge at `y`; returns the width.
    pub fn text(&mut self, f: Font, x: f32, y: f32, s: &str, col: Col) -> f32 {
        let s0 = 1.0 / self.baked;
        let asc = self.metric.get(&f).map_or(0.0, |m| m.0) * s0;
        let snap = |v: f32, k: f32| (v * k).round() / k;
        let exact = (self.k - self.baked).abs() < 0.01;
        let (mut px, base) = (x, if exact { snap(y + asc, self.k) } else { y + asc });
        for c in s.chars() {
            let Some(l) = self.letters.get(&(f, c)) else { continue };
            let (g, [u0, v0, u1, v1]) = (l.g, l.uv);
            if g.w > 0 {
                let (gx, gy) = (px + g.x as f32 * s0, base - g.y as f32 * s0);
                let gx = if exact { snap(gx, self.k) } else { gx };
                let (w, h) = (g.w as f32 * s0, g.h as f32 * s0);
                self.quad([v2(gx, gy), v2(gx + w, gy), v2(gx + w, gy + h), v2(gx, gy + h)], [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], col, 0);
            }
            px += g.advance * s0;
        }
        px - x
    }
    /// Text over the live scene, with a soft offset copy for contrast.
    pub fn over(&mut self, f: Font, x: f32, y: f32, s: &str, col: Col) -> f32 {
        let shade = [10, 12, 14, (f32::from(col[3]) * 0.55) as u8];
        self.text(f, x + 1.0, y + 1.5, s, shade);
        self.text(f, x, y, s, col)
    }
    pub fn right(&mut self, f: Font, x: f32, y: f32, s: &str, col: Col) {
        let w = self.measure(f, s);
        self.over(f, x - w, y, s, col);
    }
    pub fn center(&mut self, f: Font, x: f32, y: f32, s: &str, col: Col) {
        let w = self.measure(f, s);
        self.over(f, x - w * 0.5, y, s, col);
    }
    /// Centred text without the shade used over the scene.
    pub fn mid(&mut self, f: Font, x: f32, y: f32, s: &str, col: Col) {
        let w = self.measure(f, s);
        self.text(f, x - w * 0.5, y, s, col);
    }
    pub fn wrap(&self, f: Font, s: &str, w: f32) -> Vec<String> {
        let mut out = Vec::new();
        for para in s.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if self.measure(f, &next) > w && !line.is_empty() {
                    out.push(std::mem::replace(&mut line, word.to_string()));
                } else {
                    line = next;
                }
            }
            out.push(line);
        }
        out
    }
}
