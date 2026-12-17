use crate::core::geom::Aabb;
use crate::gfx::{Blend, Gfx, Indices, Material, MaterialId, MeshId, Program, TextureData, TextureId};
use crate::procgen::mesh::{MeshData, Model, SkinnedMeshData};
use crate::procgen::texture::{self, TexKind};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MatKey {
    Terrain,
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
    Glass,
    WindowLit,
    Wood,
    Metal,
    Painted,
    CarPaint,
    CarGlass,
    CarRubber,
    CarChrome,
    CarLight,
    Skin,
    Cloth,
    Hair,
    Leaves,
    Bark,
    Grass,
    Water,
    Signage,
    Emissive,
    Particle,
    ParticleAdd,
}

impl MatKey {
    pub const ALL: [MatKey; 32] = [
        MatKey::Terrain,
        MatKey::Asphalt,
        MatKey::RoadMarking,
        MatKey::Sidewalk,
        MatKey::Cobble,
        MatKey::Plaster,
        MatKey::Brick,
        MatKey::Stone,
        MatKey::Concrete,
        MatKey::RoofTile,
        MatKey::RoofFlat,
        MatKey::Glass,
        MatKey::WindowLit,
        MatKey::Wood,
        MatKey::Metal,
        MatKey::Painted,
        MatKey::CarPaint,
        MatKey::CarGlass,
        MatKey::CarRubber,
        MatKey::CarChrome,
        MatKey::CarLight,
        MatKey::Skin,
        MatKey::Cloth,
        MatKey::Hair,
        MatKey::Leaves,
        MatKey::Bark,
        MatKey::Grass,
        MatKey::Water,
        MatKey::Signage,
        MatKey::Emissive,
        MatKey::Particle,
        MatKey::ParticleAdd,
    ];

    pub fn is_transparent(self) -> bool {
        matches!(self, MatKey::Glass | MatKey::CarGlass | MatKey::Water | MatKey::Particle | MatKey::ParticleAdd)
    }

    pub fn casts_shadow(self) -> bool {
        !matches!(self, MatKey::Glass | MatKey::CarGlass | MatKey::Water | MatKey::Particle | MatKey::ParticleAdd | MatKey::RoadMarking | MatKey::Emissive)
    }
}

#[derive(Clone, Debug, Default)]
pub struct GpuModel {
    pub parts: Vec<(MatKey, MeshId, MaterialId)>,
    pub bounds: Option<Aabb>,
}

pub struct AssetLibrary {
    textures: HashMap<TexKind, TextureId>,
    materials: HashMap<MatKey, MaterialId>,
    skinned_materials: HashMap<MatKey, MaterialId>,
    white: TextureId,
}

impl AssetLibrary {
    pub fn new(gfx: &mut Gfx) -> AssetLibrary {
        let mut textures = HashMap::new();
        for kind in TexKind::ALL {
            let data = texture::generate(kind);
            textures.insert(kind, gfx.create_texture(&data));
        }
        let white = gfx.create_texture(&TextureData::rgba_with_mips(4, 4, vec![255; 64], false));
        let mut lib = AssetLibrary { textures, materials: HashMap::new(), skinned_materials: HashMap::new(), white };
        for key in MatKey::ALL {
            let m = lib.material_desc(key, false);
            let id = gfx.create_material(&m);
            lib.materials.insert(key, id);
            if matches!(key, MatKey::Skin | MatKey::Cloth | MatKey::Hair) {
                let sm = lib.material_desc(key, true);
                let sid = gfx.create_material(&sm);
                lib.skinned_materials.insert(key, sid);
            }
        }
        lib
    }

    pub fn texture(&self, kind: TexKind) -> TextureId {
        self.textures.get(&kind).copied().unwrap_or(self.white)
    }

    pub fn white(&self) -> TextureId {
        self.white
    }

    fn material_desc(&self, key: MatKey, skinned: bool) -> Material {
        let (program, tex) = texture::material_setup(key);
        let program = if skinned { Program::Skinned } else { program };
        let mut m = Material::new(program);
        for (slot, kind) in tex.iter().enumerate() {
            m = m.with_texture(slot, kind.map(|k| self.texture(k)).unwrap_or(self.white));
        }
        m.params0 = texture::material_params(key);
        if key.is_transparent() {
            m = m.with_blend(if key == MatKey::ParticleAdd { Blend::Add } else { Blend::Alpha });
        }
        if matches!(key, MatKey::Leaves | MatKey::Grass) {
            m = m.with_blend(Blend::Cutout);
            m.double_sided = true;
        }
        m
    }

    pub fn material(&self, key: MatKey) -> MaterialId {
        self.materials.get(&key).copied().unwrap_or_default()
    }

    pub fn skinned_material(&self, key: MatKey) -> MaterialId {
        self.skinned_materials.get(&key).copied().unwrap_or_default()
    }

    pub fn upload_mesh(gfx: &mut Gfx, mesh: &MeshData) -> MeshId {
        if mesh.is_empty() {
            return MeshId(0);
        }
        match mesh.indices_u16() {
            Some(i16s) => gfx.create_mesh(&mesh.vertices, Indices::U16(&i16s), false),
            None => gfx.create_mesh(&mesh.vertices, Indices::U32(&mesh.indices), false),
        }
    }

    pub fn upload_skinned(gfx: &mut Gfx, mesh: &SkinnedMeshData) -> MeshId {
        if mesh.indices.is_empty() {
            return MeshId(0);
        }
        gfx.create_mesh(&mesh.vertices, Indices::U32(&mesh.indices), false)
    }

    pub fn upload_model(&self, gfx: &mut Gfx, model: &Model) -> GpuModel {
        let mut out = GpuModel { parts: Vec::with_capacity(model.parts.len()), bounds: None };
        for (mat, mesh) in &model.parts {
            let id = Self::upload_mesh(gfx, mesh);
            if id.is_valid() {
                out.parts.push((*mat, id, self.material(*mat)));
            }
        }
        let b = model.bounds();
        out.bounds = b.is_valid().then_some(b);
        out
    }

    pub fn release_model(gfx: &mut Gfx, model: &GpuModel) {
        for (_, mesh, _) in &model.parts {
            gfx.destroy_mesh(*mesh);
        }
    }
}
