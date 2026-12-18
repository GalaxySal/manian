pub mod shader;

use crate::math::Vec3;

/// Static mesh vertex, 32 bytes. Layout `LAYOUT_STATIC`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// xyz: normal packed as n*0.5+0.5; w: baked ambient occlusion (255 = open).
    pub normal: [u8; 4],
    pub uv: [f32; 2],
    pub color: [u8; 4],
    /// x: roughness, y: metalness, z: emissive, w: material class (see `Material`).
    pub material: [u8; 4],
}

/// Skinned vertex, 40 bytes. Layout `LAYOUT_SKIN`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkinVertex {
    pub pos: [f32; 3],
    pub normal: [u8; 4],
    pub uv: [f32; 2],
    pub color: [u8; 4],
    pub material: [u8; 4],
    pub bones: [u8; 4],
    pub weights: [u8; 4],
}

/// 2D vertex, 20 bytes. Layout `LAYOUT_UI`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// Per-instance data, 64 bytes, read from the instance stream of `LAYOUT_STATIC_INST`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Instance {
    /// Rows 0..3 of an affine object-to-world matrix.
    pub rows: [[f32; 4]; 3],
    pub tint: [f32; 4],
}

/// Material classes stored in `Vertex::material[3]`; shaders add procedural detail per class.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Generic = 0,
    Plaster = 1,
    Stone = 2,
    Brick = 3,
    Glass = 4,
    Asphalt = 5,
    Grass = 6,
    CarPaint = 7,
    Skin = 8,
    Cloth = 9,
    Metal = 10,
    Wood = 11,
    RoofTile = 12,
    Foliage = 13,
    Water = 14,
    Sand = 15,
    Concrete = 16,
    Rock = 17,
    Dirt = 18,
    Rubber = 19,
    Light = 20,
    Hair = 21,
    Leather = 22,
    Fabric = 23,
    Ceramic = 24,
    Screen = 25,
}

pub fn pack_normal(n: Vec3, ao: f32) -> [u8; 4] {
    let q = |v: f32| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0 + 0.5) as u8;
    [q(n.x), q(n.y), q(n.z), (ao.clamp(0.0, 1.0) * 255.0 + 0.5) as u8]
}

pub fn pack_unorm(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

pub fn material(roughness: f32, metal: f32, emissive: f32, class: Material) -> [u8; 4] {
    [pack_unorm(roughness), pack_unorm(metal), pack_unorm(emissive), class as u8]
}

/// # Safety
/// Implementors must be `repr(C)` plain data with no padding bytes.
pub unsafe trait Pod: Copy {}

// SAFETY: all of these are padding-free plain data.
unsafe impl Pod for Vertex {}
// SAFETY: padding-free plain data.
unsafe impl Pod for SkinVertex {}
// SAFETY: padding-free plain data.
unsafe impl Pod for UiVertex {}
// SAFETY: padding-free plain data.
unsafe impl Pod for Instance {}
// SAFETY: primitive.
unsafe impl Pod for u8 {}
// SAFETY: primitive.
unsafe impl Pod for u16 {}
// SAFETY: primitive.
unsafe impl Pod for u32 {}
// SAFETY: primitive.
unsafe impl Pod for f32 {}
// SAFETY: array of primitives.
unsafe impl Pod for [f32; 4] {}

pub fn as_bytes<T: Pod>(v: &[T]) -> &[u8] {
    // SAFETY: Pod guarantees every byte of T is initialised; the view covers exactly the slice.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), std::mem::size_of_val(v)) }
}
