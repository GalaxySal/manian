pub mod vehicle;

use crate::core::geom::{Obb, Ray};
use crate::core::math::{Vec3, vec3};
use crate::world::{Map, SEA_LEVEL};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Terrain,
    Water,
    Building(u32),
    Prop(u32),
    Dynamic(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f32,
    pub pos: Vec3,
    pub normal: Vec3,
    pub kind: HitKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterMove {
    pub pos: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub ground_normal: Vec3,
    pub hit_wall: bool,
    pub in_water: bool,
}

pub struct StaticWorld {
    map: Arc<Map>,
}

impl StaticWorld {
    pub fn new(map: Arc<Map>) -> StaticWorld {
        StaticWorld { map }
    }

    pub fn map(&self) -> &Map {
        &self.map
    }

    pub fn ground_height(&self, x: f32, z: f32) -> f32 {
        self.map.height_at(x, z)
    }

    pub fn raycast(&self, ray: &Ray, max_t: f32) -> Option<Hit> {
        let mut t = 0.0;
        let step = 0.5;
        while t < max_t {
            let p = ray.at(t);
            let g = self.map.height_at(p.x, p.z);
            if p.y <= g {
                return Some(Hit { t, pos: p.with_y(g), normal: self.map.normal_at(p.x, p.z), kind: HitKind::Terrain });
            }
            if p.y <= SEA_LEVEL {
                return Some(Hit { t, pos: p, normal: Vec3::Y, kind: HitKind::Water });
            }
            t += step;
        }
        None
    }

    pub fn colliders_near(&self, center: Vec3, radius: f32, out: &mut Vec<(Obb, HitKind)>) {
        let _ = (center, radius);
        out.clear();
    }

    pub fn move_character(&self, pos: Vec3, radius: f32, height: f32, velocity: Vec3, dt: f32) -> CharacterMove {
        let _ = (radius, height);
        let mut p = pos + velocity * dt;
        let g = self.map.height_at(p.x, p.z);
        let grounded = p.y <= g + 0.05;
        let mut v = velocity;
        if p.y < g {
            p.y = g;
            v.y = v.y.max(0.0);
        }
        CharacterMove { pos: p, velocity: v, grounded, ground_normal: vec3(0.0, 1.0, 0.0), hit_wall: false, in_water: g < SEA_LEVEL && p.y < SEA_LEVEL }
    }
}
