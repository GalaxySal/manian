use super::Lod;
use super::mesh::{Model, Surf};
use crate::assets::MatKey;
use crate::core::math::{Quat, vec3};
use crate::world::BuildingSpec;

pub fn build(spec: &BuildingSpec, lod: Lod) -> Model {
    let _ = lod;
    let mut m = Model::default();
    let half = vec3(spec.half.x, spec.height * 0.5, spec.half.y);
    let c = vec3(spec.center.x, spec.base_y + spec.height * 0.5, spec.center.y);
    m.part(MatKey::Plaster).add_box(c, half, Quat::from_yaw(spec.yaw), 0.25, &Surf::default());
    m
}
