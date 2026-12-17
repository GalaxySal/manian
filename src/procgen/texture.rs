use crate::assets::MatKey;
use crate::core::math::{Vec4, vec4};
use crate::core::rng::{fbm2, hash_str};
use crate::gfx::{Program, TextureData};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TexKind {
    Grass,
    Rock,
    Sand,
    Dirt,
    Asphalt,
    RoadMarking,
    Sidewalk,
    Cobble,
    Plaster,
    Brick,
    Stone,
    Concrete,
    RoofTile,
    RoofFlat,
    Wood,
    Metal,
    Window,
    CarPaint,
    Rubber,
    Skin,
    Cloth,
    Hair,
    Leaves,
    Bark,
    GrassCard,
    WaterNormal,
    Signage,
    Particle,
}

impl TexKind {
    pub const ALL: [TexKind; 28] = [
        TexKind::Grass,
        TexKind::Rock,
        TexKind::Sand,
        TexKind::Dirt,
        TexKind::Asphalt,
        TexKind::RoadMarking,
        TexKind::Sidewalk,
        TexKind::Cobble,
        TexKind::Plaster,
        TexKind::Brick,
        TexKind::Stone,
        TexKind::Concrete,
        TexKind::RoofTile,
        TexKind::RoofFlat,
        TexKind::Wood,
        TexKind::Metal,
        TexKind::Window,
        TexKind::CarPaint,
        TexKind::Rubber,
        TexKind::Skin,
        TexKind::Cloth,
        TexKind::Hair,
        TexKind::Leaves,
        TexKind::Bark,
        TexKind::GrassCard,
        TexKind::WaterNormal,
        TexKind::Signage,
        TexKind::Particle,
    ];

    fn base_color(self) -> [f32; 3] {
        match self {
            TexKind::Grass => [0.30, 0.42, 0.18],
            TexKind::Rock => [0.45, 0.43, 0.40],
            TexKind::Sand => [0.80, 0.72, 0.55],
            TexKind::Dirt => [0.42, 0.33, 0.24],
            TexKind::Asphalt => [0.20, 0.20, 0.21],
            TexKind::RoadMarking => [0.92, 0.92, 0.88],
            TexKind::Sidewalk => [0.62, 0.60, 0.57],
            TexKind::Cobble => [0.48, 0.46, 0.44],
            TexKind::Plaster => [0.88, 0.85, 0.80],
            TexKind::Brick => [0.60, 0.32, 0.24],
            TexKind::Stone => [0.72, 0.68, 0.60],
            TexKind::Concrete => [0.62, 0.62, 0.60],
            TexKind::RoofTile => [0.62, 0.30, 0.20],
            TexKind::RoofFlat => [0.35, 0.35, 0.36],
            TexKind::Wood => [0.48, 0.34, 0.22],
            TexKind::Metal => [0.60, 0.62, 0.64],
            TexKind::Window => [0.20, 0.25, 0.30],
            TexKind::CarPaint => [1.0, 1.0, 1.0],
            TexKind::Rubber => [0.08, 0.08, 0.08],
            TexKind::Skin => [0.80, 0.62, 0.50],
            TexKind::Cloth => [0.80, 0.80, 0.80],
            TexKind::Hair => [0.15, 0.10, 0.07],
            TexKind::Leaves => [0.25, 0.40, 0.15],
            TexKind::Bark => [0.32, 0.25, 0.18],
            TexKind::GrassCard => [0.35, 0.48, 0.20],
            TexKind::WaterNormal => [0.5, 0.5, 1.0],
            TexKind::Signage => [0.9, 0.9, 0.9],
            TexKind::Particle => [1.0, 1.0, 1.0],
        }
    }
}

pub fn generate(kind: TexKind) -> TextureData {
    let size = 128u32;
    let seed = hash_str(&format!("{kind:?}"));
    let base = kind.base_color();
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let n = fbm2(seed, x as f32 / 16.0, y as f32 / 16.0, 4, 2.0, 0.5) * 0.15 + 1.0;
            for c in base {
                px.push(((c * n).clamp(0.0, 1.0) * 255.0) as u8);
            }
            px.push(255);
        }
    }
    TextureData::rgba_with_mips(size, size, px, false)
}

pub fn material_setup(key: MatKey) -> (Program, [Option<TexKind>; 4]) {
    let one = |t: TexKind| [Some(t), None, None, None];
    match key {
        MatKey::Terrain => (Program::Terrain, [Some(TexKind::Grass), Some(TexKind::Rock), Some(TexKind::Sand), Some(TexKind::Dirt)]),
        MatKey::Asphalt => (Program::Lit, one(TexKind::Asphalt)),
        MatKey::RoadMarking => (Program::Lit, one(TexKind::RoadMarking)),
        MatKey::Sidewalk => (Program::Lit, one(TexKind::Sidewalk)),
        MatKey::Cobble => (Program::Lit, one(TexKind::Cobble)),
        MatKey::Plaster => (Program::Lit, one(TexKind::Plaster)),
        MatKey::Brick => (Program::Lit, one(TexKind::Brick)),
        MatKey::Stone => (Program::Lit, one(TexKind::Stone)),
        MatKey::Concrete => (Program::Lit, one(TexKind::Concrete)),
        MatKey::RoofTile => (Program::Lit, one(TexKind::RoofTile)),
        MatKey::RoofFlat => (Program::Lit, one(TexKind::RoofFlat)),
        MatKey::Glass => (Program::Glass, one(TexKind::Window)),
        MatKey::WindowLit => (Program::Lit, one(TexKind::Window)),
        MatKey::Wood => (Program::Lit, one(TexKind::Wood)),
        MatKey::Metal | MatKey::CarChrome => (Program::Lit, one(TexKind::Metal)),
        MatKey::Painted | MatKey::CarPaint => (Program::Lit, one(TexKind::CarPaint)),
        MatKey::CarGlass => (Program::Glass, one(TexKind::Window)),
        MatKey::CarRubber => (Program::Lit, one(TexKind::Rubber)),
        MatKey::CarLight | MatKey::Emissive => (Program::Unlit, one(TexKind::Particle)),
        MatKey::Skin => (Program::Lit, one(TexKind::Skin)),
        MatKey::Cloth => (Program::Lit, one(TexKind::Cloth)),
        MatKey::Hair => (Program::Lit, one(TexKind::Hair)),
        MatKey::Leaves => (Program::Foliage, one(TexKind::Leaves)),
        MatKey::Bark => (Program::Lit, one(TexKind::Bark)),
        MatKey::Grass => (Program::Foliage, one(TexKind::GrassCard)),
        MatKey::Water => (Program::Water, one(TexKind::WaterNormal)),
        MatKey::Signage => (Program::Lit, one(TexKind::Signage)),
        MatKey::Particle | MatKey::ParticleAdd => (Program::Unlit, one(TexKind::Particle)),
    }
}

pub fn material_params(key: MatKey) -> Vec4 {
    match key {
        MatKey::Terrain => vec4(0.12, 0.12, 0.0, 0.0),
        MatKey::Asphalt | MatKey::Sidewalk | MatKey::Cobble => vec4(0.25, 0.25, 0.0, 0.0),
        MatKey::CarPaint => vec4(1.0, 1.0, 1.0, 0.0),
        _ => vec4(1.0, 1.0, 0.0, 0.0),
    }
}
