use super::Lod;
use super::mesh::SkinnedMeshData;
use crate::assets::MatKey;
use crate::core::math::{Mat4, Quat, Vec3, vec3};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BoneId {
    Root,
    Pelvis,
    Spine,
    Chest,
    Neck,
    Head,
    ShoulderL,
    UpperArmL,
    LowerArmL,
    HandL,
    ShoulderR,
    UpperArmR,
    LowerArmR,
    HandR,
    ThighL,
    ShinL,
    FootL,
    ThighR,
    ShinR,
    FootR,
}

impl BoneId {
    pub const COUNT: usize = 20;
    pub const ALL: [BoneId; 20] = [
        BoneId::Root,
        BoneId::Pelvis,
        BoneId::Spine,
        BoneId::Chest,
        BoneId::Neck,
        BoneId::Head,
        BoneId::ShoulderL,
        BoneId::UpperArmL,
        BoneId::LowerArmL,
        BoneId::HandL,
        BoneId::ShoulderR,
        BoneId::UpperArmR,
        BoneId::LowerArmR,
        BoneId::HandR,
        BoneId::ThighL,
        BoneId::ShinL,
        BoneId::FootL,
        BoneId::ThighR,
        BoneId::ShinR,
        BoneId::FootR,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bone {
    pub parent: Option<BoneId>,
    pub bind_local: Vec3,
}

#[derive(Clone, Debug)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub inverse_bind: Vec<Mat4>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gender {
    Male,
    Female,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HumanLook {
    pub seed: u32,
    pub gender: Gender,
    pub height: f32,
    pub build: f32,
    pub skin: [f32; 3],
    pub hair: [f32; 3],
    pub top: [f32; 3],
    pub bottom: [f32; 3],
    pub shoes: [f32; 3],
    pub outfit: Outfit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Outfit {
    Casual,
    Suit,
    Worker,
    Police,
    Jandarma,
    Prisoner,
    Beach,
    Elder,
    Protagonist,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimKind {
    Idle,
    Walk,
    Run,
    Sprint,
    Crouch,
    Jump,
    Fall,
    Sit,
    Drive,
    AimPistol,
    AimRifle,
    Punch,
    Hurt,
    Dead,
    EnterVehicle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimState {
    pub kind: AnimKind,
    pub phase: f32,
    pub blend_from: AnimKind,
    pub blend: f32,
    pub speed: f32,
    pub aim_pitch: f32,
    pub lean: f32,
}

impl Default for AnimState {
    fn default() -> Self {
        AnimState { kind: AnimKind::Idle, phase: 0.0, blend_from: AnimKind::Idle, blend: 1.0, speed: 0.0, aim_pitch: 0.0, lean: 0.0 }
    }
}

pub struct HumanModel {
    pub parts: BTreeMap<MatKey, SkinnedMeshData>,
    pub skeleton: Skeleton,
    pub height: f32,
}

pub fn random_look(seed: u32, outfit: Outfit) -> HumanLook {
    let _ = seed;
    HumanLook {
        seed,
        gender: Gender::Male,
        height: 1.76,
        build: 0.5,
        skin: [0.78, 0.6, 0.48],
        hair: [0.12, 0.08, 0.06],
        top: [0.3, 0.35, 0.45],
        bottom: [0.2, 0.2, 0.25],
        shoes: [0.1, 0.1, 0.1],
        outfit,
    }
}

pub fn skeleton(look: &HumanLook) -> Skeleton {
    let s = look.height / 1.76;
    let b = |parent: Option<BoneId>, x: f32, y: f32, z: f32| Bone { parent, bind_local: vec3(x, y, z) * s };
    use BoneId::*;
    let bones = vec![
        b(None, 0.0, 0.0, 0.0),
        b(Some(Root), 0.0, 0.98, 0.0),
        b(Some(Pelvis), 0.0, 0.12, 0.0),
        b(Some(Spine), 0.0, 0.22, 0.0),
        b(Some(Chest), 0.0, 0.2, 0.0),
        b(Some(Neck), 0.0, 0.1, 0.0),
        b(Some(Chest), 0.08, 0.15, 0.0),
        b(Some(ShoulderL), 0.12, 0.0, 0.0),
        b(Some(UpperArmL), 0.28, 0.0, 0.0),
        b(Some(LowerArmL), 0.26, 0.0, 0.0),
        b(Some(Chest), -0.08, 0.15, 0.0),
        b(Some(ShoulderR), -0.12, 0.0, 0.0),
        b(Some(UpperArmR), -0.28, 0.0, 0.0),
        b(Some(LowerArmR), -0.26, 0.0, 0.0),
        b(Some(Pelvis), 0.1, -0.05, 0.0),
        b(Some(ThighL), 0.0, -0.44, 0.0),
        b(Some(ShinL), 0.0, -0.43, 0.0),
        b(Some(Pelvis), -0.1, -0.05, 0.0),
        b(Some(ThighR), 0.0, -0.44, 0.0),
        b(Some(ShinR), 0.0, -0.43, 0.0),
    ];
    let mut world = vec![Vec3::ZERO; bones.len()];
    for (i, bone) in bones.iter().enumerate() {
        let parent = bone.parent.and_then(|p| world.get(p.index()).copied()).unwrap_or(Vec3::ZERO);
        if let Some(w) = world.get_mut(i) {
            *w = parent + bone.bind_local;
        }
    }
    let inverse_bind = world.iter().map(|p| Mat4::translation(-*p)).collect();
    Skeleton { bones, inverse_bind }
}

pub fn build(look: &HumanLook, lod: Lod) -> HumanModel {
    let _ = lod;
    HumanModel { parts: BTreeMap::new(), skeleton: skeleton(look), height: look.height }
}

pub fn pose(skel: &Skeleton, anim: &AnimState, root: &Mat4, out: &mut Vec<Mat4>) {
    let _ = anim;
    out.clear();
    let mut world: Vec<Mat4> = Vec::with_capacity(skel.bones.len());
    for bone in &skel.bones {
        let parent = bone.parent.and_then(|p| world.get(p.index()).copied()).unwrap_or(*root);
        world.push(parent * Mat4::from_trs(bone.bind_local, Quat::IDENTITY, Vec3::ONE));
    }
    for (w, ib) in world.iter().zip(skel.inverse_bind.iter()) {
        out.push(*w * *ib);
    }
}
