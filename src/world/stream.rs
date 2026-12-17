use super::Map;
use crate::assets::AssetLibrary;
use crate::core::math::Vec3;
use crate::gfx::Gfx;
use crate::render::{Camera, RenderList};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct StreamStats {
    pub chunks_loaded: usize,
    pub chunks_pending: usize,
    pub triangles: usize,
}

pub struct WorldStreamer {
    map: Arc<Map>,
    view_distance: f32,
    focus: Vec3,
}

impl WorldStreamer {
    pub fn new(map: Arc<Map>, view_distance: f32) -> WorldStreamer {
        WorldStreamer { map, view_distance, focus: Vec3::ZERO }
    }

    pub fn map(&self) -> &Arc<Map> {
        &self.map
    }

    pub fn set_view_distance(&mut self, d: f32) {
        self.view_distance = d.clamp(300.0, 6000.0);
    }

    pub fn update(&mut self, gfx: &mut Gfx, assets: &AssetLibrary, focus: Vec3) {
        let _ = (gfx, assets);
        self.focus = focus;
    }

    pub fn draw(&self, list: &mut RenderList, camera: &Camera, night: f32) {
        let _ = (list, camera, night, self.view_distance);
    }

    pub fn stats(&self) -> StreamStats {
        StreamStats::default()
    }

    pub fn release(&mut self, gfx: &mut Gfx) {
        let _ = gfx;
    }
}
