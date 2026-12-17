use super::text::Font;
use crate::gfx::{Blend, Draw, Gfx, Indices, Material, MaterialId, MeshId, Program, TextureId, VertexUi};
use crate::render::RenderList;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub type Rgba = [u8; 4];

pub struct Ui {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub font: Option<Font>,
    pub font_bold: Option<Font>,
    vertices: Vec<VertexUi>,
    indices: Vec<u32>,
    batches: Vec<(TextureId, u32, u32)>,
    mesh: MeshId,
    materials: Vec<(TextureId, MaterialId)>,
    white: TextureId,
}

impl Ui {
    pub fn new(gfx: &mut Gfx, white: TextureId) -> Ui {
        let font = Font::load(gfx, &["Bahnschrift", "Segoe UI", "Arial"], 32, 400);
        let font_bold = Font::load(gfx, &["Bahnschrift SemiBold", "Segoe UI Semibold", "Arial"], 48, 600);
        Ui {
            width: 1.0,
            height: 1.0,
            scale: 1.0,
            font,
            font_bold,
            vertices: Vec::new(),
            indices: Vec::new(),
            batches: Vec::new(),
            mesh: MeshId(0),
            materials: Vec::new(),
            white,
        }
    }

    pub fn begin(&mut self, width: u32, height: u32) {
        self.width = width.max(1) as f32;
        self.height = height.max(1) as f32;
        self.scale = (self.height / 1080.0).max(0.5);
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
    }

    fn batch_for(&mut self, tex: TextureId) {
        let start = self.indices.len() as u32;
        match self.batches.last_mut() {
            Some(b) if b.0 == tex => {}
            _ => self.batches.push((tex, start, 0)),
        }
    }

    fn push_quad(&mut self, tex: TextureId, r: Rect, uv: [f32; 4], color: Rgba) {
        self.batch_for(tex);
        let b = self.vertices.len() as u32;
        let v = |x: f32, y: f32, u: f32, vv: f32| VertexUi { pos: [x, y], uv: [u, vv], color };
        self.vertices.push(v(r.x, r.y, uv[0], uv[1]));
        self.vertices.push(v(r.x + r.w, r.y, uv[2], uv[1]));
        self.vertices.push(v(r.x + r.w, r.y + r.h, uv[2], uv[3]));
        self.vertices.push(v(r.x, r.y + r.h, uv[0], uv[3]));
        self.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        if let Some(last) = self.batches.last_mut() {
            last.2 += 6;
        }
    }

    pub fn rect(&mut self, r: Rect, color: Rgba) {
        let w = self.white;
        self.push_quad(w, r, [0.0, 0.0, 1.0, 1.0], color);
    }

    pub fn image(&mut self, tex: TextureId, r: Rect, uv: [f32; 4], color: Rgba) {
        self.push_quad(tex, r, uv, color);
    }

    pub fn text(&mut self, x: f32, y: f32, size: f32, color: Rgba, align: Align, s: &str) -> f32 {
        let Some(font) = self.font.as_ref() else { return 0.0 };
        let scale = size / font.pixel_height.max(1.0);
        let width = font.measure(s, size);
        let mut pen = match align {
            Align::Left => x,
            Align::Center => x - width * 0.5,
            Align::Right => x - width,
        };
        let (aw, ah) = (font.atlas_w as f32, font.atlas_h as f32);
        let tex = font.texture;
        let mut quads = Vec::with_capacity(s.len());
        for c in s.chars() {
            let Some(g) = font.glyph(c) else { continue };
            if g.w > 0 && g.h > 0 {
                let r = Rect::new(pen + f32::from(g.xoff) * scale, y + f32::from(g.yoff) * scale, f32::from(g.w) * scale, f32::from(g.h) * scale);
                let uv = [f32::from(g.x) / aw, f32::from(g.y) / ah, f32::from(g.x + g.w) / aw, f32::from(g.y + g.h) / ah];
                quads.push((r, uv));
            }
            pen += g.advance * scale;
        }
        for (r, uv) in quads {
            self.push_quad(tex, r, uv, color);
        }
        width
    }

    fn material(&mut self, gfx: &mut Gfx, tex: TextureId) -> MaterialId {
        if let Some((_, m)) = self.materials.iter().find(|(t, _)| *t == tex) {
            return *m;
        }
        let is_font = self.font.as_ref().is_some_and(|f| f.texture == tex) || self.font_bold.as_ref().is_some_and(|f| f.texture == tex);
        let mut m = Material::new(Program::Ui).with_texture(0, tex).with_blend(Blend::Alpha);
        m.params0.x = if is_font { 1.0 } else { 0.0 };
        m.double_sided = true;
        let id = gfx.create_material(&m);
        self.materials.push((tex, id));
        id
    }

    pub fn end(&mut self, gfx: &mut Gfx, list: &mut RenderList) {
        if self.indices.is_empty() {
            return;
        }
        if !self.mesh.is_valid() {
            self.mesh = gfx.create_mesh(&self.vertices, Indices::U32(&self.indices), true);
        } else if !gfx.update_mesh(self.mesh, &self.vertices, Indices::U32(&self.indices)) {
            return;
        }
        let batches = std::mem::take(&mut self.batches);
        for (tex, first, count) in &batches {
            let mat = self.material(gfx, *tex);
            list.push_ui(Draw {
                mesh: self.mesh.0,
                material: mat.0,
                first_index: *first,
                index_count: *count,
                instance_first: 0,
                instance_count: 1,
                bone_first: 0,
                bone_count: 0,
            });
        }
        self.batches = batches;
    }
}
