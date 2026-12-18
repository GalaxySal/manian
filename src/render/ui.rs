//! Batched 2D canvas in back-buffer pixels: shapes with 1 px anti-aliased edges, images and text
//! from a glyph atlas rasterised on demand through the platform font API.

use super::Renderer;
use crate::ffi::{self, Draw, Gfx, Platform};
use crate::gfx::UiVertex;
use crate::math::{Mat4, TAU, vec3};
use std::collections::HashMap;

const ATLAS: u32 = 1024;
const WHITE: f32 = 2.0 / ATLAS as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// Bahnschrift, falling back to Segoe UI.
    Sans,
    /// Georgia, falling back to Cambria.
    Serif,
}

impl Face {
    fn names(self) -> [&'static str; 2] {
        match self {
            Face::Sans => ["Bahnschrift", "Segoe UI"],
            Face::Serif => ["Georgia", "Cambria"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontKey {
    pub face: Face,
    pub px: u16,
    /// GDI weight: 400 regular, 600 semibold, 700 bold.
    pub weight: u16,
}

impl FontKey {
    pub const fn sans(px: u16, weight: u16) -> FontKey {
        FontKey { face: Face::Sans, px, weight }
    }

    pub const fn serif(px: u16, weight: u16) -> FontKey {
        FontKey { face: Face::Serif, px, weight }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
struct FontSlot {
    id: i32,
    ascent: f32,
    height: f32,
}

#[derive(Clone, Copy)]
struct GlyphEntry {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    bx: f32,
    by: f32,
    adv: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct Cmd {
    tex: u32,
    rgba: bool,
    clip: Option<[i32; 4]>,
    first: u32,
    count: u32,
}

pub struct Canvas {
    atlas: u32,
    verts: Vec<UiVertex>,
    idx: Vec<u32>,
    cmds: Vec<Cmd>,
    clips: Vec<[i32; 4]>,
    fonts: HashMap<FontKey, FontSlot>,
    glyphs: HashMap<(FontKey, u32), Option<GlyphEntry>>,
    shelf: (u32, u32, u32),
    pending: Vec<(u32, u32, u32, u32, Vec<u8>)>,
    scratch: Vec<u8>,
}

fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

impl Canvas {
    pub fn new(gfx: &Gfx) -> Option<Canvas> {
        let mut init = vec![0u8; (ATLAS * ATLAS) as usize];
        for y in 0..4usize {
            for x in 0..4usize {
                if let Some(p) = init.get_mut(y * ATLAS as usize + x) {
                    *p = 255;
                }
            }
        }
        let atlas = gfx.texture_create(ATLAS, ATLAS, ffi::FMT_R8, 1, Some(&init));
        (atlas != 0).then(|| Canvas {
            atlas,
            verts: Vec::with_capacity(8192),
            idx: Vec::with_capacity(16384),
            cmds: Vec::new(),
            clips: Vec::new(),
            fonts: HashMap::new(),
            glyphs: HashMap::new(),
            shelf: (8, 0, 0),
            pending: Vec::new(),
            scratch: Vec::new(),
        })
    }

    pub fn destroy(self, gfx: &Gfx, platform: &Platform) {
        gfx.texture_destroy(self.atlas);
        for f in self.fonts.values() {
            if f.id > 0 {
                platform.font_close(f.id);
            }
        }
    }

    fn cmd(&mut self, tex: u32, rgba: bool) -> u32 {
        let clip = self.clips.last().copied();
        let first = len32(self.idx.len());
        match self.cmds.last() {
            Some(c) if c.tex == tex && c.rgba == rgba && c.clip == clip => {}
            _ => self.cmds.push(Cmd { tex, rgba, clip, first, count: 0 }),
        }
        len32(self.verts.len())
    }

    fn tris(&mut self, list: &[u32]) {
        self.idx.extend_from_slice(list);
        if let Some(c) = self.cmds.last_mut() {
            c.count += len32(list.len());
        }
    }

    fn vtx(&mut self, x: f32, y: f32, u: f32, v: f32, c: [u8; 4]) {
        self.verts.push(UiVertex { pos: [x, y], uv: [u, v], color: c });
    }

    pub fn push_clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let mut r = [x.floor() as i32, y.floor() as i32, w.ceil().max(1.0) as i32, h.ceil().max(1.0) as i32];
        if let Some(p) = self.clips.last() {
            let x0 = r[0].max(p[0]);
            let y0 = r[1].max(p[1]);
            let x1 = (r[0] + r[2]).min(p[0] + p[2]);
            let y1 = (r[1] + r[3]).min(p[1] + p[3]);
            r = [x0, y0, (x1 - x0).max(1), (y1 - y0).max(1)];
        }
        self.clips.push(r);
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [u8; 4]) {
        let b = self.cmd(0, false);
        for (px, py) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
            self.vtx(px, py, WHITE, WHITE, c);
        }
        self.tris(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: [u8; 4]) {
        self.fill_rect(x, y, w, t, c);
        self.fill_rect(x, y + h - t, w, t, c);
        self.fill_rect(x, y + t, t, h - 2.0 * t, c);
        self.fill_rect(x + w - t, y + t, t, h - 2.0 * t, c);
    }

    /// Vertical gradient from `top` to `bottom`.
    pub fn gradient_rect(&mut self, x: f32, y: f32, w: f32, h: f32, top: [u8; 4], bottom: [u8; 4]) {
        let b = self.cmd(0, false);
        for (px, py, c) in [(x, y, top), (x + w, y, top), (x + w, y + h, bottom), (x, y + h, bottom)] {
            self.vtx(px, py, WHITE, WHITE, c);
        }
        self.tris(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: [u8; 4]) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-4 {
            return;
        }
        let (nx, ny) = (-dy / len, dx / len);
        let hw = width * 0.5;
        let inner = (hw - 0.5).max(0.0);
        let a = |k: f32| [c[0], c[1], c[2], (f32::from(c[3]) * k) as u8];
        let core = a(width.min(1.0));
        let edges = [(-(hw + 0.5), a(0.0)), (-inner, core), (inner, core), (hw + 0.5, a(0.0))];
        let b = self.cmd(0, false);
        for (o, col) in edges {
            self.vtx(x0 + nx * o, y0 + ny * o, WHITE, WHITE, col);
            self.vtx(x1 + nx * o, y1 + ny * o, WHITE, WHITE, col);
        }
        for s in 0..3 {
            let i = b + s * 2;
            self.tris(&[i, i + 1, i + 3, i, i + 3, i + 2]);
        }
    }

    pub fn polyline(&mut self, pts: &[(f32, f32)], width: f32, c: [u8; 4]) {
        for w in pts.windows(2) {
            if let [a, b] = w {
                self.line(a.0, a.1, b.0, b.1, width, c);
            }
        }
    }

    fn rings(&mut self, cx: f32, cy: f32, rings: &[(f32, f32)], a0: f32, a1: f32, c: [u8; 4]) {
        let r_max = rings.iter().map(|r| r.0).fold(0.0, f32::max);
        let n = ((r_max * (a1 - a0).abs() / 3.0) as u32).clamp(8, 160);
        let b = self.cmd(0, false);
        for &(r, k) in rings {
            let col = [c[0], c[1], c[2], (f32::from(c[3]) * k) as u8];
            for i in 0..=n {
                let a = a0 + (a1 - a0) * i as f32 / n as f32;
                self.vtx(cx + a.cos() * r, cy + a.sin() * r, WHITE, WHITE, col);
            }
        }
        let row = n + 1;
        for ring in 0..len32(rings.len()).saturating_sub(1) {
            for i in 0..n {
                let p = b + ring * row + i;
                let q = p + row;
                self.tris(&[p, p + 1, q + 1, p, q + 1, q]);
            }
        }
    }

    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: [u8; 4]) {
        self.rings(cx, cy, &[(0.0, 1.0), ((r - 0.5).max(0.0), 1.0), (r + 0.5, 0.0)], 0.0, TAU, c);
    }

    /// Filled pie slice between angles `a0` and `a1` (radians, clockwise on screen from +x).
    pub fn pie(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, c: [u8; 4]) {
        self.rings(cx, cy, &[(0.0, 1.0), ((r - 0.5).max(0.0), 1.0), (r + 0.5, 0.0)], a0, a1, c);
    }

    /// Stroked arc from `angles.0` to `angles.1` (radians, clockwise on screen from +x).
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, thickness: f32, angles: (f32, f32), c: [u8; 4]) {
        let (a0, a1) = angles;
        let h = thickness * 0.5;
        let k = thickness.min(1.0);
        let (ri, ro) = ((r - h + 0.5).min(r), (r + h - 0.5).max(r));
        self.rings(cx, cy, &[((r - h - 0.5).max(0.0), 0.0), (ri, k), (ro, k), (r + h + 0.5, 0.0)], a0, a1, c);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, thickness: f32, c: [u8; 4]) {
        self.arc(cx, cy, r, thickness, (0.0, TAU), c);
    }

    /// Textured quad. `rgba` textures are multiplied by `c`; R8 textures are coverage.
    #[allow(clippy::too_many_arguments)]
    pub fn image(&mut self, tex: u32, rgba: bool, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], c: [u8; 4]) {
        let b = self.cmd(tex, rgba);
        let [u0, v0, u1, v1] = uv;
        self.vtx(x, y, u0, v0, c);
        self.vtx(x + w, y, u1, v0, c);
        self.vtx(x + w, y + h, u1, v1, c);
        self.vtx(x, y + h, u0, v1, c);
        self.tris(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    fn font(&mut self, p: &Platform, key: FontKey) -> FontSlot {
        if let Some(f) = self.fonts.get(&key) {
            return *f;
        }
        let px = i32::from(key.px.max(4));
        let opened = key.face.names().iter().find_map(|n| p.font_open(n, px, u32::from(key.weight)));
        let slot = match opened {
            Some((id, m)) => FontSlot { id, ascent: m.ascent as f32, height: (m.ascent + m.descent + m.line_gap) as f32 },
            None => FontSlot { id: 0, ascent: px as f32 * 0.8, height: px as f32 * 1.2 },
        };
        self.fonts.insert(key, slot);
        slot
    }

    fn glyph(&mut self, p: &Platform, key: FontKey, cp: u32) -> Option<GlyphEntry> {
        if let Some(g) = self.glyphs.get(&(key, cp)) {
            return *g;
        }
        let f = self.font(p, key);
        let entry = if f.id > 0 { p.font_glyph(f.id, cp, &mut self.scratch).and_then(|g| self.pack(g)) } else { None };
        self.glyphs.insert((key, cp), entry);
        entry
    }

    fn pack(&mut self, g: ffi::Glyph) -> Option<GlyphEntry> {
        let (w, h) = (g.width, g.height);
        let mut e = GlyphEntry { x: 0, y: 0, w, h, bx: g.bearing_x as f32, by: g.bearing_y as f32, adv: g.advance as f32 };
        if w == 0 || h == 0 {
            return Some(e);
        }
        if w + 2 > ATLAS || h + 2 > ATLAS {
            return None;
        }
        let (mut sx, mut sy, mut sh) = self.shelf;
        if sx + w + 1 > ATLAS {
            sx = 0;
            sy += sh + 1;
            sh = 0;
        }
        if sy + h + 1 > ATLAS {
            self.glyphs.clear();
            sx = 8;
            sy = 0;
            sh = 0;
        }
        e.x = sx;
        e.y = sy;
        self.pending.push((sx, sy, w, h, self.scratch.clone()));
        self.shelf = (sx + w + 1, sy, sh.max(h));
        Some(e)
    }

    pub fn line_height(&mut self, p: &Platform, key: FontKey) -> f32 {
        self.font(p, key).height
    }

    pub fn measure(&mut self, p: &Platform, key: FontKey, text: &str) -> f32 {
        let mut best: f32 = 0.0;
        let mut w = 0.0;
        for ch in text.chars() {
            if ch == '\n' {
                best = best.max(w);
                w = 0.0;
                continue;
            }
            w += self.glyph(p, key, ch as u32).map_or(0.0, |g| g.adv);
        }
        best.max(w)
    }

    /// Draws `text` with its first line's top at `y`; returns the width of the widest line.
    pub fn text(&mut self, p: &Platform, key: FontKey, x: f32, y: f32, text: &str, c: [u8; 4]) -> f32 {
        let f = self.font(p, key);
        let mut pen = x.round();
        let mut base = (y + f.ascent).round();
        let mut best: f32 = 0.0;
        for ch in text.chars() {
            if ch == '\n' {
                best = best.max(pen - x);
                pen = x.round();
                base += f.height.round();
                continue;
            }
            let Some(g) = self.glyph(p, key, ch as u32) else { continue };
            if g.w > 0 {
                let gx = pen + g.bx;
                let gy = base - g.by;
                let s = 1.0 / ATLAS as f32;
                let uv = [g.x as f32 * s, g.y as f32 * s, (g.x + g.w) as f32 * s, (g.y + g.h) as f32 * s];
                let b = self.cmd(0, false);
                let [u0, v0, u1, v1] = uv;
                let (w, h) = (g.w as f32, g.h as f32);
                self.vtx(gx, gy, u0, v0, c);
                self.vtx(gx + w, gy, u1, v0, c);
                self.vtx(gx + w, gy + h, u1, v1, c);
                self.vtx(gx, gy + h, u0, v1, c);
                self.tris(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            }
            pen += g.adv;
        }
        best.max(pen - x)
    }

    /// Draws one line aligned inside the span `x .. x + w`.
    #[allow(clippy::too_many_arguments)]
    pub fn text_aligned(&mut self, p: &Platform, key: FontKey, x: f32, y: f32, w: f32, align: Align, text: &str, c: [u8; 4]) -> f32 {
        let tw = self.measure(p, key, text);
        let x0 = match align {
            Align::Left => x,
            Align::Center => x + (w - tw) * 0.5,
            Align::Right => x + w - tw,
        };
        self.text(p, key, x0, y, text, c)
    }

    pub(crate) fn flush(&mut self, gfx: &Gfx, r: &mut Renderer, progs: (u32, u32), w: u32, h: u32) {
        for (x, y, gw, gh, px) in self.pending.drain(..) {
            gfx.texture_update(self.atlas, x, y, gw, gh, &px);
        }
        if !self.verts.is_empty()
            && let (Some(voff), Some(ioff)) = (r.ring_ui_v.push(gfx, &self.verts), r.ring_ui_i.push(gfx, &self.idx))
        {
            let fix = if r.backend() == ffi::BACKEND_D3D9 { Mat4::translation(vec3(-1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32, 0.0)) } else { Mat4::IDENTITY };
            let ortho = fix * Mat4::orthographic(0.0, w as f32, h as f32, 0.0, -1.0, 1.0);
            gfx.viewport(0, 0, w, h);
            gfx.render_state(ffi::BLEND_ALPHA, ffi::DEPTH_OFF, ffi::CULL_NONE);
            let base = i32::try_from(voff / len32(std::mem::size_of::<UiVertex>())).unwrap_or(0);
            let first = ioff / 4;
            let mut prog = 0;
            for c in &self.cmds {
                if c.count == 0 {
                    continue;
                }
                let p = if c.rgba { progs.1 } else { progs.0 };
                if p != prog {
                    gfx.bind_program(p);
                    gfx.constants(ffi::STAGE_VS, 0, &ortho.rows());
                    prog = p;
                }
                match c.clip {
                    Some([x, y, cw, ch]) => gfx.scissor(x, y, cw.max(1) as u32, ch.max(1) as u32),
                    None => gfx.scissor(0, 0, 0, 0),
                }
                gfx.bind_texture(0, if c.tex == 0 { self.atlas } else { c.tex }, ffi::SAMPLER_LINEAR_CLAMP);
                gfx.draw(&Draw { vertex_buffer: r.ring_ui_v.buf, index_buffer: r.ring_ui_i.buf, first_index: first + c.first, index_count: c.count, base_vertex: base, ..Draw::default() });
            }
            gfx.scissor(0, 0, 0, 0);
        }
        self.verts.clear();
        self.idx.clear();
        self.cmds.clear();
        self.clips.clear();
    }
}
