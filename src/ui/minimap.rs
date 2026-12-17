use super::draw::Ui;
use super::hud::Blip;
use crate::core::math::Vec2;
use crate::gfx::{Gfx, TextureId};
use crate::world::Map;

pub struct Minimap {
    pub texture: TextureId,
    pub size: u32,
}

impl Minimap {
    pub fn build(gfx: &mut Gfx, map: &Map) -> Minimap {
        let _ = (gfx, map);
        Minimap { texture: TextureId(0), size: 0 }
    }
    pub fn draw(&self, ui: &mut Ui, center: Vec2, heading: f32, zoom: f32, blips: &[Blip]) {
        let _ = (ui, center, heading, zoom, blips);
    }
    pub fn draw_full(&self, ui: &mut Ui, focus: Vec2, zoom: f32, blips: &[Blip]) {
        let _ = (ui, focus, zoom, blips);
    }
}
