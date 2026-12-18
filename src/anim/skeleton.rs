use super::Xform;
use crate::math::{Mat4, Quat, Vec3};

pub const BONE_COUNT: usize = 34;
pub const NO_PARENT: u8 = u8::MAX;

/// Humanoid rig. Rest orientations are identity, so every local rotation is expressed in model
/// axes at rest (character faces -Z, its left is -X). Arms rest in an A-pose 45 degrees down.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bone {
    Root,
    Pelvis,
    Spine1,
    Spine2,
    Chest,
    Neck,
    Head,
    Jaw,
    ClavicleL,
    UpperArmL,
    ForearmL,
    ForearmTwistL,
    HandL,
    FingersL,
    Fingers2L,
    ThumbL,
    Thumb2L,
    ClavicleR,
    UpperArmR,
    ForearmR,
    ForearmTwistR,
    HandR,
    FingersR,
    Fingers2R,
    ThumbR,
    Thumb2R,
    ThighL,
    CalfL,
    FootL,
    ToeL,
    ThighR,
    CalfR,
    FootR,
    ToeR,
}

impl Bone {
    pub const ALL: [Bone; BONE_COUNT] = [
        Bone::Root,
        Bone::Pelvis,
        Bone::Spine1,
        Bone::Spine2,
        Bone::Chest,
        Bone::Neck,
        Bone::Head,
        Bone::Jaw,
        Bone::ClavicleL,
        Bone::UpperArmL,
        Bone::ForearmL,
        Bone::ForearmTwistL,
        Bone::HandL,
        Bone::FingersL,
        Bone::Fingers2L,
        Bone::ThumbL,
        Bone::Thumb2L,
        Bone::ClavicleR,
        Bone::UpperArmR,
        Bone::ForearmR,
        Bone::ForearmTwistR,
        Bone::HandR,
        Bone::FingersR,
        Bone::Fingers2R,
        Bone::ThumbR,
        Bone::Thumb2R,
        Bone::ThighL,
        Bone::CalfL,
        Bone::FootL,
        Bone::ToeL,
        Bone::ThighR,
        Bone::CalfR,
        Bone::FootR,
        Bone::ToeR,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Option<Bone> {
        Bone::ALL.get(i).copied()
    }

    pub fn parent(self) -> Option<Bone> {
        use Bone::*;
        Some(match self {
            Root => return None,
            Pelvis => Root,
            Spine1 => Pelvis,
            Spine2 => Spine1,
            Chest => Spine2,
            Neck => Chest,
            Head => Neck,
            Jaw => Head,
            ClavicleL | ClavicleR => Chest,
            UpperArmL => ClavicleL,
            UpperArmR => ClavicleR,
            ForearmL => UpperArmL,
            ForearmR => UpperArmR,
            ForearmTwistL | HandL => ForearmL,
            ForearmTwistR | HandR => ForearmR,
            FingersL | ThumbL => HandL,
            FingersR | ThumbR => HandR,
            Fingers2L => FingersL,
            Fingers2R => FingersR,
            Thumb2L => ThumbL,
            Thumb2R => ThumbR,
            ThighL | ThighR => Pelvis,
            CalfL => ThighL,
            CalfR => ThighR,
            FootL => CalfL,
            FootR => CalfR,
            ToeL => FootL,
            ToeR => FootR,
        })
    }

    /// The same bone on the other side of the body.
    pub fn mirror(self) -> Bone {
        let i = self.index();
        let j = match i {
            8..=16 => i + 9,
            17..=25 => i - 9,
            26..=29 => i + 4,
            30..=33 => i - 4,
            _ => i,
        };
        Bone::from_index(j).unwrap_or(self)
    }

    pub fn name(self) -> &'static str {
        use Bone::*;
        match self {
            Root => "root",
            Pelvis => "pelvis",
            Spine1 => "spine1",
            Spine2 => "spine2",
            Chest => "chest",
            Neck => "neck",
            Head => "head",
            Jaw => "jaw",
            ClavicleL => "clavicle_l",
            UpperArmL => "upperarm_l",
            ForearmL => "forearm_l",
            ForearmTwistL => "forearm_twist_l",
            HandL => "hand_l",
            FingersL => "fingers_l",
            Fingers2L => "fingers2_l",
            ThumbL => "thumb_l",
            Thumb2L => "thumb2_l",
            ClavicleR => "clavicle_r",
            UpperArmR => "upperarm_r",
            ForearmR => "forearm_r",
            ForearmTwistR => "forearm_twist_r",
            HandR => "hand_r",
            FingersR => "fingers_r",
            Fingers2R => "fingers2_r",
            ThumbR => "thumb_r",
            Thumb2R => "thumb2_r",
            ThighL => "thigh_l",
            CalfL => "calf_l",
            FootL => "foot_l",
            ToeL => "toe_l",
            ThighR => "thigh_r",
            CalfR => "calf_r",
            FootR => "foot_r",
            ToeR => "toe_r",
        }
    }

    pub fn is_left(self) -> bool {
        matches!(self.index(), 8..=16 | 26..=29)
    }
}

#[derive(Clone, Debug)]
pub struct Skeleton {
    pub parents: [u8; BONE_COUNT],
    /// Local rest transforms (translation from parent joint, identity rotation).
    pub rest: [Xform; BONE_COUNT],
    /// Model-space joint positions in the bind pose.
    pub joints: [Vec3; BONE_COUNT],
    pub inv_bind: [Mat4; BONE_COUNT],
    /// Hip-joint height; clip translations authored for 0.93 m are scaled by `hip_height / 0.93`.
    pub hip_height: f32,
}

impl Skeleton {
    /// Builds the rig from model-space joint positions indexed by `Bone`.
    pub fn from_joints(joints: [Vec3; BONE_COUNT]) -> Skeleton {
        let mut parents = [NO_PARENT; BONE_COUNT];
        let mut rest = [Xform::IDENTITY; BONE_COUNT];
        let mut inv_bind = [Mat4::IDENTITY; BONE_COUNT];
        for b in Bone::ALL {
            let i = b.index();
            let p = b.parent();
            let jp = p.and_then(|p| joints.get(p.index()).copied()).unwrap_or(Vec3::ZERO);
            let j = joints.get(i).copied().unwrap_or(Vec3::ZERO);
            if let Some(slot) = parents.get_mut(i) {
                *slot = p.map_or(NO_PARENT, |p| p as u8);
            }
            if let Some(r) = rest.get_mut(i) {
                *r = Xform { t: j - jp, r: Quat::IDENTITY };
            }
            if let Some(m) = inv_bind.get_mut(i) {
                *m = Mat4::translation(-j);
            }
        }
        let hip_height = joints.get(Bone::ThighL.index()).map_or(0.93, |j| j.y.max(0.3));
        Skeleton { parents, rest, joints, inv_bind, hip_height }
    }

    pub fn joint(&self, b: Bone) -> Vec3 {
        self.joints.get(b.index()).copied().unwrap_or(Vec3::ZERO)
    }

    pub fn parent(&self, i: usize) -> Option<usize> {
        self.parents.get(i).copied().filter(|&p| p != NO_PARENT).map(usize::from)
    }

    pub fn translation_scale(&self) -> f32 {
        self.hip_height / 0.93
    }
}
