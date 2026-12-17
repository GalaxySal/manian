use crate::ffi::Glyph;
use crate::gfx::{Gfx, TextureData, TextureFormat, TextureId};
use crate::platform;
use std::collections::HashMap;

pub struct Font {
    pub texture: TextureId,
    pub atlas_w: u32,
    pub atlas_h: u32,
    pub pixel_height: f32,
    pub line_height: f32,
    pub ascent: f32,
    glyphs: HashMap<char, Glyph>,
}

pub fn charset() -> Vec<u32> {
    let mut v: Vec<u32> = (0x20..0x7F).collect();
    v.extend("çÇğĞıİöÖşŞüÜâÂîÎûÛéÉäÄßàèùñ€₺°×·–—“”‘’…«»•".chars().map(u32::from));
    v
}

impl Font {
    pub fn load(gfx: &mut Gfx, faces: &[&str], pixel_height: u32, weight: u32) -> Option<Font> {
        let cps = charset();
        let (aw, ah) = (1024u32, 1024u32);
        let raster = faces.iter().find_map(|f| platform::rasterize_font(f, pixel_height, weight, &cps, aw, ah))?;
        let data = TextureData { width: aw, height: ah, format: TextureFormat::R8, mips: 1, clamp: true, point_filter: false, pixels: raster.atlas };
        let texture = gfx.create_texture(&data);
        let glyphs = raster.glyphs.iter().filter_map(|g| char::from_u32(g.codepoint).map(|c| (c, *g))).collect();
        Some(Font { texture, atlas_w: aw, atlas_h: ah, pixel_height: pixel_height as f32, line_height: raster.line_height, ascent: raster.ascent, glyphs })
    }

    pub fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?'))
    }

    pub fn measure(&self, text: &str, size: f32) -> f32 {
        let scale = size / self.pixel_height.max(1.0);
        text.chars().filter_map(|c| self.glyph(c)).map(|g| g.advance * scale).sum()
    }
}
