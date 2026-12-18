use super::face;
use super::outfit::{Bottom, Headwear, Layer, Outer, Outfit, Pattern, Shoes, Top};
use super::{Geo, Influences, Lod, SkinnedMesh, Surf, curve, curve5, mix, rgb, section, shade, table};
use crate::anim::{BONE_COUNT, Bone, Skeleton};
use crate::math::{TAU, Vec3, smoothstep, vec3};
use crate::noise::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sex {
    Male,
    Female,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HairStyle {
    Short,
    Buzz,
    SidePart,
    Long,
    Bun,
    Curly,
    Receding,
    Bald,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FacialHair {
    None,
    Stubble,
    Moustache,
    Goatee,
    ShortBeard,
    FullBeard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Archetype {
    OfficeWorker,
    Student,
    Elderly,
    Labourer,
    Tourist,
    PoliceOfficer,
    Jandarma,
    Prisoner,
    Fisherman,
    Shopkeeper,
}

impl Archetype {
    pub const ALL: [Archetype; 10] = [
        Archetype::OfficeWorker,
        Archetype::Student,
        Archetype::Elderly,
        Archetype::Labourer,
        Archetype::Tourist,
        Archetype::PoliceOfficer,
        Archetype::Jandarma,
        Archetype::Prisoner,
        Archetype::Fisherman,
        Archetype::Shopkeeper,
    ];
}

/// Facial proportions, each roughly in [-1, 1] around an average face.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FaceShape {
    pub width: f32,
    pub length: f32,
    pub jaw: f32,
    pub chin: f32,
    pub cheekbones: f32,
    pub brow: f32,
    pub forehead: f32,
    pub nose_length: f32,
    pub nose_width: f32,
    pub nose_bridge: f32,
    pub nose_hook: f32,
    pub lips: f32,
    pub mouth_width: f32,
    pub eye_spacing: f32,
    pub eye_size: f32,
    pub ears: f32,
}

impl FaceShape {
    pub fn from_seed(seed: u32) -> FaceShape {
        let mut r = Rng::new(u64::from(seed) ^ 0x0FAC_E5EE_D000);
        let mut n = || (r.normal() * 0.45).clamp(-1.0, 1.0);
        FaceShape {
            width: n(),
            length: n(),
            jaw: n(),
            chin: n(),
            cheekbones: n(),
            brow: n(),
            forehead: n(),
            nose_length: n(),
            nose_width: n(),
            nose_bridge: n(),
            nose_hook: n(),
            lips: n(),
            mouth_width: n(),
            eye_spacing: n(),
            eye_size: n(),
            ears: n(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HumanParams {
    pub seed: u32,
    pub sex: Sex,
    pub age: f32,
    pub height: f32,
    /// 0 slim, 0.4 average, 1 heavy.
    pub build: f32,
    pub muscle: f32,
    pub shoulders: f32,
    pub hips: f32,
    pub legs: f32,
    pub bust: f32,
    pub skin: [u8; 4],
    pub face: FaceShape,
    pub eye_color: [u8; 4],
    pub hair: HairStyle,
    pub hair_color: [u8; 4],
    pub facial_hair: FacialHair,
    pub outfit: Outfit,
}

/// sRGB skin albedo from melanin in [0, 1] with a slight warm/cool shift.
pub fn skin_tone(melanin: f32, warmth: f32) -> [u8; 4] {
    const T: [(f32, [f32; 3]); 7] = [
        (0.0, [238.0, 210.0, 192.0]),
        (0.15, [228.0, 188.0, 162.0]),
        (0.3, [214.0, 168.0, 134.0]),
        (0.45, [196.0, 148.0, 110.0]),
        (0.6, [172.0, 122.0, 88.0]),
        (0.78, [135.0, 92.0, 64.0]),
        (1.0, [92.0, 60.0, 44.0]),
    ];
    let m = melanin.clamp(0.0, 1.0);
    let ch = |k: usize| {
        let pts: Vec<(f32, f32)> = T.iter().map(|(x, c)| (*x, c.get(k).copied().unwrap_or(0.0))).collect();
        table(&pts, m)
    };
    let w = warmth.clamp(-1.0, 1.0) * 6.0;
    rgb((ch(0) + w).clamp(0.0, 255.0) as u8, ch(1).clamp(0.0, 255.0) as u8, (ch(2) - w).clamp(0.0, 255.0) as u8)
}

const HAIR: [[u8; 4]; 8] = [
    [24, 20, 18, 255],
    [46, 33, 24, 255],
    [78, 55, 37, 255],
    [118, 88, 58, 255],
    [112, 54, 30, 255],
    [178, 146, 96, 255],
    [146, 144, 140, 255],
    [214, 210, 202, 255],
];

const EYES: [[u8; 4]; 5] = [[58, 34, 20, 255], [92, 58, 30, 255], [108, 88, 44, 255], [82, 108, 70, 255], [78, 108, 148, 255]];

fn pick<T: Copy>(r: &mut Rng, items: &[(T, f32)]) -> Option<T> {
    let total: f32 = items.iter().map(|i| i.1).sum();
    let mut x = r.f32() * total;
    for &(v, w) in items {
        if x < w {
            return Some(v);
        }
        x -= w;
    }
    items.last().map(|i| i.0)
}

fn pc<T: Copy>(r: &mut Rng, items: &[(T, f32)], fallback: T) -> T {
    pick(r, items).unwrap_or(fallback)
}

fn tone(r: &mut Rng, base: [u8; 4], var: f32) -> [u8; 4] {
    shade(base, 1.0 + (r.f32() - 0.5) * var)
}

impl HumanParams {
    /// Deterministic pedestrian for a seed and archetype.
    pub fn random(seed: u32, arch: Archetype) -> HumanParams {
        use Archetype as A;
        let mut r = Rng::new(u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ arch as u64);
        let female_p = match arch {
            A::Labourer | A::Jandarma | A::Fisherman => 0.04,
            A::PoliceOfficer | A::Prisoner => 0.18,
            A::Shopkeeper => 0.3,
            _ => 0.5,
        };
        let sex = if r.chance(female_p) { Sex::Female } else { Sex::Male };
        let fem = sex == Sex::Female;
        let age = match arch {
            A::Student => r.range(18.0, 26.0),
            A::Elderly => r.range(64.0, 75.0),
            A::Jandarma => r.range(20.0, 34.0),
            A::PoliceOfficer => r.range(24.0, 50.0),
            A::Tourist => r.range(20.0, 70.0),
            A::Fisherman => r.range(30.0, 72.0),
            _ => r.range(22.0, 62.0),
        };
        let height = (if fem { 1.63 } else { 1.76 } + r.normal() * 0.065 - if age > 60.0 { 0.025 } else { 0.0 }).clamp(1.48, 1.98);
        let build = (0.38 + r.normal() * 0.2 + (age - 30.0).max(0.0) * 0.004 + if arch == A::Student { -0.08 } else { 0.0 }).clamp(0.0, 1.0);
        let muscle = (match arch {
            A::Labourer | A::Jandarma | A::Fisherman => 0.6,
            A::PoliceOfficer => 0.5,
            A::Elderly => 0.15,
            _ => 0.35,
        } + r.normal() * 0.15)
            .clamp(0.0, 1.0);
        let melanin = if arch == A::Tourist {
            pc(&mut r, &[(0.05, 0.4), (0.15, 0.3), (0.3, 0.15), (0.6, 0.08), (0.85, 0.07)], 0.15)
        } else {
            pc(&mut r, &[(0.2, 0.15), (0.3, 0.3), (0.4, 0.3), (0.5, 0.15), (0.75, 0.06), (0.9, 0.04)], 0.35)
        } + r.range(-0.06, 0.06);
        let skin = skin_tone(melanin, r.range(-1.0, 1.0));
        let light = melanin < 0.22;
        let hair_idx = if light { pc(&mut r, &[(2, 0.3), (3, 0.25), (5, 0.3), (4, 0.15)], 3) } else { pc(&mut r, &[(0, 0.5), (1, 0.35), (2, 0.12), (4, 0.03)], 0) };
        let base_hair = HAIR.get(hair_idx).copied().unwrap_or([30, 24, 20, 255]);
        let grey = smoothstep(38.0, 72.0, age) * r.range(0.6, 1.0);
        let hair_color = mix(base_hair, if age > 66.0 { HAIR[7] } else { HAIR[6] }, grey);
        let eye_color = EYES.get(if light { pc(&mut r, &[(1, 0.25), (2, 0.2), (3, 0.2), (4, 0.35)], 4) } else { pc(&mut r, &[(0, 0.62), (1, 0.22), (2, 0.1), (3, 0.04), (4, 0.02)], 0) }).copied().unwrap_or(EYES[0]);
        let hair = if fem {
            pc(&mut r, &[(HairStyle::Long, 0.45), (HairStyle::Bun, 0.25), (HairStyle::Curly, 0.15), (HairStyle::Short, 0.15)], HairStyle::Long)
        } else if age > 50.0 && r.chance(0.45) {
            pc(&mut r, &[(HairStyle::Receding, 0.6), (HairStyle::Bald, 0.4)], HairStyle::Receding)
        } else {
            match arch {
                A::Jandarma | A::Prisoner => HairStyle::Buzz,
                A::PoliceOfficer => pc(&mut r, &[(HairStyle::Short, 0.6), (HairStyle::Buzz, 0.4)], HairStyle::Short),
                _ => pc(&mut r, &[(HairStyle::Short, 0.4), (HairStyle::SidePart, 0.25), (HairStyle::Buzz, 0.15), (HairStyle::Curly, 0.12), (HairStyle::Long, 0.08)], HairStyle::Short),
            }
        };
        let facial_hair = if fem || arch == A::Jandarma {
            FacialHair::None
        } else if arch == A::PoliceOfficer {
            pc(&mut r, &[(FacialHair::None, 0.6), (FacialHair::Moustache, 0.4)], FacialHair::None)
        } else {
            pc(
                &mut r,
                &[(FacialHair::None, 0.3), (FacialHair::Stubble, 0.25), (FacialHair::Moustache, if age > 40.0 { 0.2 } else { 0.06 }), (FacialHair::Goatee, 0.06), (FacialHair::ShortBeard, 0.14), (FacialHair::FullBeard, 0.06)],
                FacialHair::None,
            )
        };
        let outfit = outfit_for(&mut r, arch, sex, age);
        HumanParams {
            seed,
            sex,
            age,
            height,
            build,
            muscle,
            shoulders: (r.normal() * 0.4).clamp(-1.0, 1.0),
            hips: (r.normal() * 0.4).clamp(-1.0, 1.0),
            legs: (r.normal() * 0.4).clamp(-1.0, 1.0),
            bust: if fem { r.range(0.35, 1.0) } else { 0.0 },
            skin,
            face: FaceShape::from_seed(seed.wrapping_mul(2_654_435_761) ^ arch as u32),
            eye_color,
            hair,
            hair_color,
            facial_hair,
            outfit,
        }
    }

    /// The player character: a grounded man in his mid-thirties with a trimmed beard.
    pub fn protagonist() -> HumanParams {
        HumanParams {
            seed: 0x0D0_6A11,
            sex: Sex::Male,
            age: 34.0,
            height: 1.80,
            build: 0.42,
            muscle: 0.62,
            shoulders: 0.4,
            hips: -0.2,
            legs: 0.2,
            bust: 0.0,
            skin: skin_tone(0.36, 0.4),
            face: FaceShape { width: 0.1, length: 0.25, jaw: 0.55, chin: 0.35, cheekbones: 0.45, brow: 0.5, forehead: 0.1, nose_length: 0.3, nose_width: 0.1, nose_bridge: 0.5, nose_hook: 0.35, lips: -0.1, mouth_width: 0.1, eye_spacing: -0.1, eye_size: -0.2, ears: -0.2 },
            eye_color: [52, 32, 20, 255],
            hair: HairStyle::SidePart,
            hair_color: [30, 24, 20, 255],
            facial_hair: FacialHair::ShortBeard,
            outfit: Outfit {
                top: Top::TShirt,
                top_color: rgb(92, 94, 96),
                top_pattern: Pattern::Plain,
                outer: Some((Outer::LeatherJacket, rgb(38, 32, 30))),
                bottom: Bottom::Jeans,
                bottom_color: rgb(38, 46, 66),
                bottom_pattern: Pattern::Denim,
                shoes: Shoes::Boots,
                shoe_color: rgb(70, 46, 30),
                headwear: Headwear::None,
                head_color: rgb(0, 0, 0),
                tie: None,
                tucked: false,
            },
        }
    }

    pub fn male(&self) -> f32 {
        if self.sex == Sex::Male { 1.0 } else { 0.0 }
    }
}

fn outfit_for(r: &mut Rng, arch: Archetype, sex: Sex, age: f32) -> Outfit {
    use Archetype as A;
    let fem = sex == Sex::Female;
    let neutral = [rgb(40, 40, 44), rgb(70, 66, 60), rgb(120, 112, 100), rgb(36, 44, 64), rgb(84, 64, 48), rgb(150, 146, 138)];
    let bright = [rgb(196, 64, 52), rgb(52, 106, 160), rgb(224, 196, 80), rgb(236, 232, 222), rgb(78, 140, 96), rgb(210, 120, 150), rgb(240, 150, 60)];
    let shirts = [rgb(232, 232, 228), rgb(170, 196, 222), rgb(220, 206, 190), rgb(200, 210, 200), rgb(236, 220, 226)];
    let c = |r: &mut Rng, set: &[[u8; 4]]| {
        let b = r.pick(set).copied().unwrap_or([128, 128, 128, 255]);
        tone(r, b, 0.15)
    };
    let mut o = Outfit {
        top: Top::TShirt,
        top_color: c(r, &bright),
        top_pattern: Pattern::Plain,
        outer: None,
        bottom: Bottom::Jeans,
        bottom_color: tone(r, rgb(44, 58, 88), 0.3),
        bottom_pattern: Pattern::Denim,
        shoes: Shoes::Sneakers,
        shoe_color: c(r, &[rgb(236, 236, 232), rgb(30, 30, 32), rgb(120, 120, 124), rgb(60, 70, 110)]),
        headwear: Headwear::None,
        head_color: rgb(0, 0, 0),
        tie: None,
        tucked: false,
    };
    let headscarf = |r: &mut Rng, o: &mut Outfit, p: f32| {
        if fem && r.chance(p) {
            o.headwear = Headwear::Hijab;
            o.head_color = c(r, &[rgb(120, 40, 60), rgb(40, 50, 90), rgb(200, 190, 170), rgb(90, 110, 90), rgb(60, 50, 48), rgb(170, 120, 140)]);
        }
    };
    match arch {
        A::OfficeWorker => {
            o.top = if fem { Top::Blouse } else { Top::Shirt };
            o.top_color = c(r, &shirts);
            o.top_pattern = if r.chance(0.2) { Pattern::Stripes } else { Pattern::Plain };
            o.tucked = true;
            let suit = c(r, &[rgb(34, 36, 42), rgb(50, 54, 62), rgb(70, 66, 60), rgb(28, 34, 52)]);
            if r.chance(0.7) {
                o.outer = Some((Outer::SuitJacket, suit));
            }
            o.bottom = if fem && r.chance(0.5) { Bottom::Skirt } else { Bottom::Trousers };
            o.bottom_color = suit;
            o.bottom_pattern = Pattern::Plain;
            o.shoes = Shoes::Leather;
            o.shoe_color = c(r, &[rgb(22, 20, 20), rgb(60, 38, 26)]);
            if !fem && r.chance(0.5) {
                o.tie = Some(c(r, &[rgb(120, 30, 40), rgb(30, 40, 90), rgb(60, 60, 64), rgb(40, 80, 70)]));
            }
            headscarf(r, &mut o, 0.15);
        }
        A::Student => {
            o.top = if r.chance(0.3) { Top::Sweater } else { Top::TShirt };
            o.top_pattern = if o.top == Top::Sweater { Pattern::Knit } else { Pattern::Plain };
            if r.chance(0.3) {
                o.outer = Some((Outer::DenimJacket, tone(r, rgb(70, 96, 140), 0.2)));
            }
            if fem && r.chance(0.3) {
                o.bottom = Bottom::Skirt;
                o.bottom_color = c(r, &neutral);
                o.bottom_pattern = Pattern::Plain;
            }
            headscarf(r, &mut o, 0.2);
        }
        A::Elderly => {
            o.top = if fem { Top::Blouse } else { Top::Shirt };
            o.top_color = c(r, &shirts);
            o.top_pattern = if r.chance(0.3) { Pattern::Check } else { Pattern::Plain };
            o.tucked = !fem;
            o.outer = Some((if r.chance(0.6) { Outer::Cardigan } else { Outer::Coat }, c(r, &neutral)));
            o.bottom = if fem { Bottom::Skirt } else { Bottom::Trousers };
            o.bottom_color = c(r, &neutral);
            o.bottom_pattern = Pattern::Plain;
            o.shoes = Shoes::Leather;
            o.shoe_color = c(r, &[rgb(30, 26, 24), rgb(70, 50, 36)]);
            if fem {
                headscarf(r, &mut o, 0.65);
            } else if r.chance(0.5) {
                o.headwear = Headwear::FlatCap;
                o.head_color = c(r, &neutral);
            }
        }
        A::Labourer => {
            o.top = Top::TShirt;
            o.top_color = c(r, &neutral);
            o.bottom = Bottom::Overalls;
            o.bottom_color = c(r, &[rgb(40, 56, 96), rgb(200, 110, 40), rgb(70, 74, 60)]);
            o.bottom_pattern = Pattern::Plain;
            o.shoes = Shoes::Boots;
            o.shoe_color = rgb(60, 44, 30);
            if r.chance(0.3) {
                o.headwear = Headwear::Beanie;
                o.head_color = c(r, &neutral);
            }
        }
        A::Tourist => {
            o.top = if r.chance(0.3) { Top::Polo } else { Top::TShirt };
            o.top_pattern = if r.chance(0.15) { Pattern::Stripes } else { Pattern::Plain };
            o.bottom = if r.chance(0.6) { Bottom::Shorts } else if fem && r.chance(0.4) { Bottom::Dress } else { Bottom::Jeans };
            if o.bottom != Bottom::Jeans {
                o.bottom_color = c(r, &[rgb(200, 186, 150), rgb(60, 80, 110), rgb(230, 228, 220), rgb(110, 120, 80)]);
                o.bottom_pattern = Pattern::Plain;
            }
            if o.bottom == Bottom::Dress {
                o.bottom_color = c(r, &bright);
                o.top_color = o.bottom_color;
            }
            o.shoes = if r.chance(0.4) { Shoes::Sandals } else { Shoes::Sneakers };
            if o.shoes == Shoes::Sandals {
                o.shoe_color = rgb(96, 70, 48);
            }
        }
        A::PoliceOfficer => {
            o.top = Top::Uniform;
            o.top_color = rgb(150, 178, 206);
            o.tucked = true;
            if r.chance(0.5) {
                o.outer = Some((Outer::PoliceJacket, rgb(26, 32, 52)));
            }
            o.bottom = Bottom::Trousers;
            o.bottom_color = rgb(28, 34, 54);
            o.bottom_pattern = Pattern::Plain;
            o.shoes = Shoes::Leather;
            o.shoe_color = rgb(16, 16, 18);
            o.headwear = Headwear::PoliceCap;
            o.head_color = rgb(26, 32, 52);
        }
        A::Jandarma => {
            o.top = Top::Uniform;
            o.top_color = rgb(92, 98, 66);
            o.top_pattern = Pattern::Camo;
            o.tucked = true;
            o.bottom = Bottom::Trousers;
            o.bottom_color = rgb(92, 98, 66);
            o.bottom_pattern = Pattern::Camo;
            o.shoes = Shoes::Boots;
            o.shoe_color = rgb(26, 24, 22);
            o.headwear = Headwear::Beret;
            o.head_color = rgb(44, 66, 44);
        }
        A::Prisoner => {
            o.top = Top::PrisonShirt;
            o.top_color = rgb(112, 120, 128);
            o.bottom = Bottom::Trousers;
            o.bottom_color = rgb(104, 110, 118);
            o.bottom_pattern = Pattern::Plain;
            o.shoes = Shoes::Sneakers;
            o.shoe_color = rgb(200, 200, 196);
        }
        A::Fisherman => {
            o.top = Top::Sweater;
            o.top_color = c(r, &[rgb(36, 46, 70), rgb(90, 86, 80), rgb(120, 40, 36), rgb(210, 204, 190)]);
            o.top_pattern = Pattern::Knit;
            o.bottom = Bottom::Trousers;
            o.bottom_color = c(r, &neutral);
            o.bottom_pattern = Pattern::Plain;
            o.shoes = Shoes::Boots;
            o.shoe_color = if r.chance(0.5) { rgb(210, 170, 40) } else { rgb(30, 32, 34) };
            if r.chance(0.6) {
                o.headwear = Headwear::Beanie;
                o.head_color = c(r, &[rgb(36, 46, 70), rgb(140, 40, 36), rgb(60, 60, 60)]);
            }
        }
        A::Shopkeeper => {
            o.top = if fem { Top::Blouse } else { Top::Shirt };
            o.top_color = c(r, &shirts);
            o.top_pattern = if r.chance(0.3) { Pattern::Check } else { Pattern::Plain };
            o.tucked = !fem && r.chance(0.6);
            if r.chance(0.5) {
                o.outer = Some((Outer::Cardigan, c(r, &neutral)));
            }
            o.bottom = if fem && r.chance(0.5) { Bottom::Skirt } else { Bottom::Trousers };
            o.bottom_color = c(r, &neutral);
            o.bottom_pattern = Pattern::Plain;
            o.shoes = Shoes::Leather;
            o.shoe_color = rgb(40, 30, 26);
            headscarf(r, &mut o, 0.35);
        }
    }
    if age > 60.0 && o.bottom == Bottom::Shorts {
        o.bottom = Bottom::Trousers;
    }
    o
}

/// Proportions shared by the rig and the mesh.
pub(crate) struct Dims {
    pub h: f32,
    pub male: f32,
    pub fat: f32,
    pub muscle: f32,
    pub hs: f32,
    pub head_origin: Vec3,
    pub j: [Vec3; BONE_COUNT],
}

pub(crate) const ARM_A: f32 = std::f32::consts::FRAC_PI_4;

impl Dims {
    pub fn new(p: &HumanParams) -> Dims {
        let h = p.height.clamp(1.4, 2.1);
        let m = p.male();
        let hs = (h / 1.75).sqrt() * if m > 0.5 { 1.0 } else { 0.95 };
        let hip_y = h * (0.525 + p.legs * 0.008);
        let mut j = [Vec3::ZERO; BONE_COUNT];
        let mut put = |b: Bone, v: Vec3| {
            if let Some(s) = j.get_mut(b.index()) {
                *s = v;
            }
        };
        let head_origin = vec3(0.0, h - 0.115 * hs, 0.0);
        put(Bone::Root, Vec3::ZERO);
        put(Bone::Pelvis, vec3(0.0, hip_y + 0.02 * h, 0.0));
        put(Bone::Spine1, vec3(0.0, h * 0.60, 0.018 * h));
        put(Bone::Spine2, vec3(0.0, h * 0.67, 0.02 * h));
        put(Bone::Chest, vec3(0.0, h * 0.74, 0.018 * h));
        put(Bone::Neck, vec3(0.0, h * 0.838, 0.012 * h));
        put(Bone::Head, head_origin + vec3(0.0, -0.025 * hs, 0.012 * hs));
        put(Bone::Jaw, head_origin + vec3(0.0, -0.012 * hs, -0.005 * hs));
        let sw = h * (0.096 + 0.008 * m + 0.004 * p.shoulders);
        let hw = h * (0.05 + 0.005 * (1.0 - m) + 0.003 * p.hips);
        let (ua, fa) = (0.172 * h, 0.150 * h);
        let d = vec3(-ARM_A.sin(), -ARM_A.cos(), 0.0);
        let nrm = vec3(ARM_A.cos(), -ARM_A.sin(), 0.0);
        let fwd = vec3(0.0, 0.0, -1.0);
        let sh = vec3(-sw, h * 0.812, 0.0);
        let el = sh + d * ua;
        let wr = el + d * fa;
        let kn = vec3(-hw - 0.004 * h, h * 0.285, -0.004 * h);
        let an = vec3(-hw - 0.008 * h, h * 0.045, 0.008 * h);
        let thumb = wr + d * (0.012 * h) + fwd * (0.014 * h) + nrm * (0.006 * h);
        let tdir = (d * 0.6 + fwd * 0.65 + nrm * 0.35).normalize_or(d);
        let left = [
            (Bone::ClavicleL, vec3(-0.018 * h, h * 0.818, -0.01 * h)),
            (Bone::UpperArmL, sh),
            (Bone::ForearmL, el),
            (Bone::ForearmTwistL, el + d * (fa * 0.55)),
            (Bone::HandL, wr),
            (Bone::FingersL, wr + d * (0.058 * h)),
            (Bone::Fingers2L, wr + d * (0.080 * h)),
            (Bone::ThumbL, thumb),
            (Bone::Thumb2L, thumb + tdir * (0.022 * h)),
            (Bone::ThighL, vec3(-hw, hip_y, 0.0)),
            (Bone::CalfL, kn),
            (Bone::FootL, an),
            (Bone::ToeL, vec3(an.x - 0.004 * h, 0.012 * h, an.z - 0.112 * h)),
        ];
        for (b, v) in left {
            put(b, v);
            put(b.mirror(), vec3(-v.x, v.y, v.z));
        }
        Dims { h, male: m, fat: p.build - 0.4, muscle: p.muscle, hs, head_origin, j }
    }

    pub fn at(&self, b: Bone) -> Vec3 {
        self.j.get(b.index()).copied().unwrap_or(Vec3::ZERO)
    }
}

pub fn skeleton(p: &HumanParams) -> Skeleton {
    Skeleton::from_joints(Dims::new(p).j)
}

pub(crate) fn inf(list: &[(Bone, f32)]) -> Influences {
    let mut v: Vec<(u8, f32)> = Vec::with_capacity(8);
    for &(b, w) in list {
        if w <= 1e-4 {
            continue;
        }
        if let Some(e) = v.iter_mut().find(|e| e.0 == b as u8) {
            e.1 += w;
        } else {
            v.push((b as u8, w));
        }
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut out = [(0u8, 0.0f32); 4];
    for (o, s) in out.iter_mut().zip(v.iter()) {
        *o = *s;
    }
    let sum: f32 = out.iter().map(|x| x.1).sum();
    if sum <= 1e-6 {
        return [(Bone::Pelvis as u8, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)];
    }
    out.map(|(b, w)| (b, w / sum))
}

struct Row {
    t: f32,
    layer: Layer,
}

/// Row parameters with duplicated rows at layer boundaries so hems form a crisp step.
fn rows(ts: &[f32], layer_at: &dyn Fn(f32) -> Layer) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    for w in ts.windows(2) {
        let [a, b] = [w.first().copied().unwrap_or(0.0), w.get(1).copied().unwrap_or(0.0)];
        out.push(Row { t: a, layer: layer_at(a + 1e-4) });
        let steps = 24;
        let mut prev = layer_at(a + 1e-4);
        for k in 1..steps {
            let t = a + (b - a) * k as f32 / steps as f32;
            let l = layer_at(t);
            if l.id != prev.id {
                let tb = t - (b - a) * 0.5 / steps as f32;
                out.push(Row { t: tb, layer: prev });
                out.push(Row { t: tb, layer: l });
                prev = l;
            }
        }
    }
    if let Some(&t) = ts.last() {
        out.push(Row { t, layer: layer_at(t - 1e-4) });
    }
    out
}

pub(crate) struct Body<'a> {
    pub p: &'a HumanParams,
    pub d: Dims,
    pub g: Geo,
    pub lod: Lod,
    pub o: Outfit,
}

impl Body<'_> {
    fn skin_layer(&self) -> Layer {
        Layer::skin(self.p.skin)
    }

    /// Emits a loft: `base(t, theta) -> (point, ring centre)`; garments are offset outward, eased
    /// horizontally and draped so loose cloth hangs instead of following every hollow.
    fn loft(&mut self, rows: &[Row], n: usize, down_increasing: bool, base: &dyn Fn(f32, f32) -> (Vec3, Vec3), weights: &dyn Fn(f32, Vec3) -> Influences, skin_tint: &dyn Fn(f32, Vec3) -> [u8; 4]) {
        let nr = rows.len();
        if nr < 2 || n < 3 {
            return;
        }
        let mut pts: Vec<(Vec3, Vec3, f32)> = Vec::with_capacity(nr * n);
        for r in rows {
            for i in 0..n {
                let th = i as f32 / n as f32 * TAU;
                let (p, c) = base(r.t, th);
                let rad = (p - c).length();
                pts.push((p, c, rad));
            }
        }
        let mut radius: Vec<f32> = pts.iter().map(|x| x.2).collect();
        for (j, r) in rows.iter().enumerate() {
            if r.layer.is_skin() {
                continue;
            }
            let row: Vec<f32> = (0..n).map(|i| radius.get(j * n + i).copied().unwrap_or(0.0) + r.layer.thick + r.layer.ease).collect();
            for i in 0..n {
                let a = row.get((i + n - 1) % n).copied().unwrap_or(0.0);
                let b = row.get((i + 1) % n).copied().unwrap_or(0.0);
                let c = row.get(i).copied().unwrap_or(0.0);
                let k = if r.layer.ease > 0.009 { 0.97 } else { 0.0 };
                if let Some(v) = radius.get_mut(j * n + i) {
                    *v = c.max(a.max(b) * k);
                }
            }
        }
        let order: Vec<usize> = if down_increasing { (0..nr).collect() } else { (0..nr).rev().collect() };
        for w in order.windows(2) {
            let (Some(&ja), Some(&jb)) = (w.first(), w.get(1)) else { continue };
            let (Some(ra), Some(rb)) = (rows.get(ja), rows.get(jb)) else { continue };
            if ra.layer.id != rb.layer.id || rb.layer.is_skin() {
                continue;
            }
            for i in 0..n {
                let (Some(pa), Some(pb)) = (pts.get(ja * n + i), pts.get(jb * n + i)) else { continue };
                let dy = (pa.0 - pb.0).length();
                let above = radius.get(ja * n + i).copied().unwrap_or(0.0);
                if let Some(v) = radius.get_mut(jb * n + i) {
                    *v = v.max(above - rb.layer.drape * dy);
                }
            }
        }
        let vstart = self.g.len();
        let istart = self.g.idx.len();
        let seed = self.p.seed;
        let mut final_pts: Vec<Vec3> = Vec::with_capacity(pts.len());
        for (k, (p, c, r0)) in pts.iter().enumerate() {
            let r = radius.get(k).copied().unwrap_or(*r0);
            let dir = if *r0 > 1e-6 { (*p - *c) / *r0 } else { Vec3::ZERO };
            final_pts.push(*c + dir * r);
        }
        self.g.grid(n, nr, true, false, |i, j| {
            let pos = final_pts.get(j * n + i).copied().unwrap_or(Vec3::ZERO);
            let row = rows.get(j);
            let (color, mat) = match row {
                Some(r) if !r.layer.is_skin() => (r.layer.paint(pos, seed), r.layer.mat),
                Some(r) => (skin_tint(r.t, pos), r.layer.mat),
                None => ([255; 4], [0; 4]),
            };
            Surf { pos, color, mat, uv: [i as f32 / n as f32, row.map_or(0.0, |r| r.t)] }
        });
        for j in 0..nr {
            let t = rows.get(j).map_or(0.0, |r| r.t);
            for i in 0..n {
                let k = vstart + j * n + i;
                let pos = self.g.pos.get(k).copied().unwrap_or(Vec3::ZERO);
                if let Some(s) = self.g.skin.get_mut(k) {
                    *s = weights(t, pos);
                }
            }
        }
        let centers: Vec<Vec3> = pts.iter().map(|x| x.1).collect();
        self.g.orient_outward(vstart, istart, &centers);
    }

    fn torso(&mut self) {
        let h = self.d.h;
        let m = self.d.male;
        let fat = self.d.fat;
        let mu = self.d.muscle;
        let p = *self.p;
        let ys: &[f32] = match self.lod {
            Lod::L0 => &[0.455, 0.48, 0.51, 0.545, 0.58, 0.62, 0.66, 0.70, 0.74, 0.775, 0.80, 0.82, 0.837, 0.86, 0.9],
            Lod::L1 => &[0.455, 0.52, 0.6, 0.68, 0.76, 0.81, 0.84, 0.9],
            Lod::L2 => &[0.455, 0.53, 0.63, 0.74, 0.81, 0.85, 0.9],
        };
        let o = self.o;
        let skin = self.skin_layer();
        let top = o.top_layer();
        let outer = o.outer_layer();
        let bottom = o.bottom_layer();
        let neck_top = match o.top {
            Top::Shirt | Top::Uniform | Top::PrisonShirt | Top::Polo => 0.848,
            Top::Sweater => 0.842,
            _ => 0.834,
        };
        let layer_at = |y: f32| -> Layer {
            if let Some(ol) = outer
                && y >= o.outer_hem()
                && y < 0.846
            {
                return ol;
            }
            let bottom_on = y < o.waist() && y >= 0.0;
            if o.bottom == Bottom::Dress && y < 0.83 {
                return bottom;
            }
            if bottom_on && (o.top_hem() <= 0.0 || y < o.top_hem() || o.bottom == Bottom::Overalls) {
                if o.bottom == Bottom::Overalls && y > 0.6 && y < 0.74 {
                    return bottom;
                }
                if matches!(o.bottom, Bottom::Skirt) || o.bottom != Bottom::Overalls || y <= 0.6 {
                    return bottom;
                }
            }
            if y < neck_top { top } else { skin }
        };
        let rs = rows(ys, &layer_at);
        type K = (f32, f32, f32, f32, f32);
        const MALE: [K; 13] = [
            (0.455, 0.084, 0.060, 0.070, 0.0),
            (0.50, 0.100, 0.066, 0.084, 0.0),
            (0.545, 0.104, 0.068, 0.078, 0.0),
            (0.58, 0.096, 0.066, 0.066, 0.0),
            (0.62, 0.088, 0.066, 0.060, 0.0),
            (0.67, 0.092, 0.070, 0.064, 0.0),
            (0.72, 0.100, 0.074, 0.068, 0.0),
            (0.76, 0.104, 0.072, 0.072, 0.0),
            (0.80, 0.106, 0.060, 0.066, 0.0),
            (0.825, 0.092, 0.048, 0.056, 0.002),
            (0.842, 0.046, 0.036, 0.040, 0.004),
            (0.87, 0.036, 0.034, 0.036, 0.004),
            (0.90, 0.034, 0.032, 0.036, 0.004),
        ];
        const FEMALE: [K; 13] = [
            (0.455, 0.090, 0.062, 0.076, 0.0),
            (0.50, 0.108, 0.068, 0.092, 0.0),
            (0.545, 0.110, 0.068, 0.084, 0.0),
            (0.58, 0.096, 0.064, 0.068, 0.0),
            (0.62, 0.078, 0.060, 0.058, 0.0),
            (0.67, 0.082, 0.062, 0.060, 0.0),
            (0.72, 0.090, 0.066, 0.064, 0.0),
            (0.76, 0.094, 0.064, 0.066, 0.0),
            (0.80, 0.096, 0.054, 0.060, 0.0),
            (0.825, 0.085, 0.044, 0.052, 0.002),
            (0.842, 0.040, 0.032, 0.036, 0.004),
            (0.87, 0.031, 0.030, 0.032, 0.004),
            (0.90, 0.030, 0.029, 0.032, 0.004),
        ];
        let col = |k: usize, y: f32| -> f32 {
            let a = curve5(&MALE, k, y);
            let b = curve5(&FEMALE, k, y);
            b + (a - b) * m
        };
        let bust = p.bust;
        let base = move |y: f32, th: f32| -> (Vec3, Vec3) {
            let neck = smoothstep(0.83, 0.85, y);
            let body = 1.0 - neck;
            let wscale = 1.0 + body * (0.22 * fat + 0.06 * mu * smoothstep(0.66, 0.8, y) + 0.04 * p.shoulders * smoothstep(0.74, 0.82, y) + 0.03 * p.hips * (1.0 - smoothstep(0.5, 0.62, y)));
            let a = col(0, y) * h * wscale;
            let f = col(1, y) * h * (1.0 + body * 0.2 * fat);
            let b = col(2, y) * h * (1.0 + body * 0.15 * fat);
            let cz = col(3, y) * h;
            let c = vec3(0.0, y * h, cz);
            let s = section(a, f, b, 2.2 + body * 0.25, th);
            let mut q = c + s;
            let front = (-s.z / f.max(1e-4)).clamp(0.0, 1.0);
            let back = (s.z / b.max(1e-4)).clamp(0.0, 1.0);
            let x = q.x / h;
            let g = |dx: f32, dy: f32, sx: f32, sy: f32| (-(dx * dx) / (sx * sx) - (dy * dy) / (sy * sy)).exp();
            let mut out = 0.0;
            let breast_y = 0.712 - 0.01 * bust;
            for side in [-1.0f32, 1.0] {
                let dy = y - breast_y;
                let sy = if dy > 0.0 { 0.05 } else { 0.026 };
                out += front * g(x - side * 0.045, dy, 0.034, sy) * (0.022 * bust * (1.0 - m) + (0.004 + 0.008 * mu) * m);
                out += back * g(x - side * 0.042, y - 0.50, 0.045, 0.04) * (0.012 + 0.008 * (1.0 - m) + 0.006 * fat);
                out += back * g(x - side * 0.06, y - 0.765, 0.03, 0.03) * 0.004;
            }
            out += front * g(x, y - 0.615, 0.09, 0.055) * (fat.max(-0.1) * (0.045 * m + 0.03 * (1.0 - m)) + (p.age - 30.0).max(0.0) * 0.0002);
            out -= back * g(x, y - 0.68, 0.012, 0.12) * 0.004;
            let dir = vec3(s.x, 0.0, s.z).normalize_or(Vec3::X);
            q += dir * (out * h * body);
            (q, c)
        };
        let j = self.d.j;
        let at = |b: Bone| j.get(b.index()).copied().unwrap_or(Vec3::ZERO);
        let weights = move |_: f32, q: Vec3| -> Influences {
            let chain = [(Bone::Pelvis, at(Bone::Pelvis).y), (Bone::Spine1, at(Bone::Spine1).y), (Bone::Spine2, at(Bone::Spine2).y), (Bone::Chest, at(Bone::Chest).y), (Bone::Neck, at(Bone::Neck).y), (Bone::Head, at(Bone::Head).y)];
            let mut list: Vec<(Bone, f32)> = vec![(Bone::Pelvis, 1.0)];
            for w in chain.windows(2) {
                if let [(_, _), (b1, y1)] = *w {
                    let bw = if b1 == Bone::Head { 0.012 * h } else { 0.035 * h };
                    let t = smoothstep(y1 - bw, y1 + bw, q.y);
                    if t > 0.0 {
                        for e in list.iter_mut() {
                            e.1 *= 1.0 - t;
                        }
                        list.push((b1, t));
                    }
                }
            }
            let side_left = q.x < 0.0;
            let thigh = if side_left { Bone::ThighL } else { Bone::ThighR };
            let clav = if side_left { Bone::ClavicleL } else { Bone::ClavicleR };
            let arm = if side_left { Bone::UpperArmL } else { Bone::UpperArmR };
            let hip_y = at(Bone::ThighL).y;
            let wt = (1.0 - smoothstep(hip_y - 0.07 * h, hip_y + 0.035 * h, q.y)) * smoothstep(0.0, 0.06 * h, q.x.abs()) * 0.6;
            let sh = at(arm);
            let ds = (q - vec3(sh.x.signum() * sh.x.abs(), sh.y, sh.z)).length();
            let wa = (1.0 - smoothstep(0.03 * h, 0.075 * h, ds)) * 0.45;
            let wc = smoothstep(0.75 * h, 0.8 * h, q.y) * smoothstep(0.03 * h, 0.09 * h, q.x.abs()) * (1.0 - smoothstep(0.835 * h, 0.85 * h, q.y)) * 0.55;
            let side = (wt + wa + wc).min(0.9);
            let mut v: Vec<(Bone, f32)> = list.into_iter().map(|(b, w)| (b, w * (1.0 - side))).collect();
            v.push((thigh, wt));
            v.push((arm, wa));
            v.push((clav, wc));
            inf(&v)
        };
        let skin_c = self.p.skin;
        let tint = move |_: f32, _: Vec3| skin_c;
        let n = self.lod.pick(14, 9, 6);
        self.loft(&rs, n, false, &base, &weights, &tint);
        if self.lod != Lod::L2 && !matches!(o.top, Top::TShirt | Top::Sweater | Top::Blouse) && o.bottom != Bottom::Dress && o.outer.is_none_or(|x| x.0 != Outer::Coat) {
            self.collar(&base, top, outer);
        }
        if let Some(tie) = o.tie
            && self.lod != Lod::L2
        {
            self.tie(&base, tie);
        }
    }

    fn collar(&mut self, base: &dyn Fn(f32, f32) -> (Vec3, Vec3), top: Layer, outer: Option<Layer>) {
        let h = self.d.h;
        let n = self.lod.pick(14, 8, 6);
        let l = outer.unwrap_or(top);
        let vstart = self.g.len();
        let istart = self.g.idx.len();
        let seed = self.p.seed;
        let mut centers = Vec::new();
        self.g.grid(n, 3, true, false, |i, j| {
            let th = i as f32 / n as f32 * TAU;
            let front = th.sin().max(0.0);
            let open = smoothstep(0.75, 1.0, front);
            let y = [0.836, 0.852, 0.862].get(j).copied().unwrap_or(0.85) - open * 0.02 * j as f32;
            let (p, c) = base(y, th);
            let out = [0.004, 0.006, 0.012].get(j).copied().unwrap_or(0.006) * h;
            let dir = (p - c).normalize_or(Vec3::X);
            let pos = p + dir * (out + l.thick);
            Surf::new(pos, shade(l.paint(pos, seed), if j == 2 { 0.9 } else { 1.0 }), l.mat)
        });
        for k in vstart..self.g.len() {
            let pos = self.g.pos.get(k).copied().unwrap_or(Vec3::ZERO);
            centers.push(vec3(0.0, pos.y, 0.004 * h));
            if let Some(s) = self.g.skin.get_mut(k) {
                *s = inf(&[(Bone::Chest, 0.4), (Bone::Neck, 0.6)]);
            }
        }
        self.g.orient_outward(vstart, istart, &centers);
        let iend = self.g.idx.len();
        self.g.double_side(vstart, istart, iend);
    }

    fn tie(&mut self, base: &dyn Fn(f32, f32) -> (Vec3, Vec3), color: [u8; 4]) {
        let h = self.d.h;
        let ys = [0.835, 0.80, 0.74, 0.66, 0.62];
        let mat = super::mat_of(crate::gfx::Material::Fabric, 0.5);
        let vstart = self.g.len();
        let istart = self.g.idx.len();
        self.g.grid(2, ys.len(), false, true, |i, j| {
            let y = ys.get(j).copied().unwrap_or(0.7);
            let (p, _) = base(y, std::f32::consts::FRAC_PI_2);
            let w = if j == 0 { 0.008 } else { 0.012 + 0.01 * j as f32 / ys.len() as f32 } * h * 0.5;
            let tip = if j + 1 == ys.len() { 0.01 * h } else { 0.0 };
            let x = if i == 0 { -w } else { w };
            Surf::new(vec3(x, p.y - if x.abs() > 0.0 { 0.0 } else { tip }, p.z - 0.012 * h), shade(color, 1.0 - 0.1 * i as f32), mat)
        });
        for k in vstart..self.g.len() {
            let y = self.g.pos.get(k).map_or(0.0, |p| p.y);
            let w = if y > self.d.at(Bone::Chest).y { inf(&[(Bone::Chest, 1.0)]) } else { inf(&[(Bone::Spine2, 0.6), (Bone::Chest, 0.4)]) };
            if let Some(s) = self.g.skin.get_mut(k) {
                *s = w;
            }
        }
        let _ = istart;
    }

    fn arm(&mut self) {
        let h = self.d.h;
        let m = self.d.male;
        let fat = self.d.fat;
        let mu = self.d.muscle;
        let o = self.o;
        let sh = self.d.at(Bone::UpperArmL);
        let el = self.d.at(Bone::ForearmL);
        let wr = self.d.at(Bone::HandL);
        let len = (el - sh).length() + (wr - el).length();
        let d = (wr - sh).normalize_or(-Vec3::Y);
        let e1 = vec3(ARM_A.cos(), -ARM_A.sin(), 0.0);
        let e2 = vec3(0.0, 0.0, -1.0);
        let elbow_s = (el - sh).length() / len.max(1e-4);
        let sleeve = o.sleeve();
        let skin = self.skin_layer();
        let mut cloth = o.outer_layer().unwrap_or_else(|| o.top_layer());
        cloth.ease *= 0.35;
        cloth.thick *= 0.7;
        let bare_arms = o.bottom == Bottom::Dress && o.outer.is_none();
        let layer_at = move |s: f32| if s < sleeve && !(bare_arms && s > 0.08) { cloth } else { skin };
        let ss: &[f32] = match self.lod {
            Lod::L0 => &[-0.09, 0.0, 0.14, 0.3, 0.45, 0.53, 0.6, 0.72, 0.86, 1.0],
            Lod::L1 => &[-0.09, 0.1, 0.5, 0.6, 1.0],
            Lod::L2 => &[-0.06, 0.5, 1.0],
        };
        let rs = rows(ss, &layer_at);
        let r1t = [(-0.09, 0.022), (0.0, 0.032), (0.12, 0.035), (0.30, 0.035), (0.45, 0.030), (0.534, 0.028), (0.62, 0.031), (0.80, 0.024), (1.0, 0.016)];
        let r2t = [(-0.09, 0.025), (0.0, 0.036), (0.12, 0.038), (0.30, 0.039), (0.45, 0.032), (0.534, 0.030), (0.62, 0.032), (0.80, 0.024), (1.0, 0.023)];
        let k = (0.88 + 0.12 * m) * (1.0 + 0.14 * mu + 0.22 * fat.max(-0.2));
        let base = move |s: f32, th: f32| {
            let c = sh + d * (s * len);
            let r1 = curve(&r1t, s) * h * k;
            let r2 = curve(&r2t, s) * h * k;
            let (sn, cs) = th.sin_cos();
            (c + e1 * (cs * r1) + e2 * (sn * r2), c)
        };
        let weights = move |s: f32, _: Vec3| -> Influences {
            let mut v: Vec<(Bone, f32)> = Vec::new();
            let wc = 1.0 - smoothstep(-0.09, 0.08, s);
            let wf = smoothstep(elbow_s - 0.05, elbow_s + 0.05, s);
            let wh = smoothstep(0.94, 1.02, s);
            let tw = ((s - elbow_s) / (1.0 - elbow_s)).clamp(0.0, 1.0);
            v.push((Bone::ClavicleL, wc * 0.5));
            v.push((Bone::UpperArmL, (1.0 - wf) * (1.0 - wc * 0.5)));
            v.push((Bone::ForearmL, wf * (1.0 - tw) * (1.0 - wh)));
            v.push((Bone::ForearmTwistL, wf * tw * (1.0 - wh)));
            v.push((Bone::HandL, wh));
            inf(&v)
        };
        let skin_c = self.p.skin;
        let tint = move |s: f32, _: Vec3| if (s - elbow_s).abs() < 0.04 { shade(skin_c, 0.95) } else { skin_c };
        let n = self.lod.pick(8, 5, 4);
        self.loft(&rs, n, true, &base, &weights, &tint);
    }

    fn leg(&mut self) {
        let h = self.d.h;
        let m = self.d.male;
        let fat = self.d.fat;
        let mu = self.d.muscle;
        let o = self.o;
        let hip = self.d.at(Bone::ThighL);
        let knee = self.d.at(Bone::CalfL);
        let ankle = self.d.at(Bone::FootL);
        let len = (ankle - hip).length();
        let knee_v = (hip.y - knee.y) / (hip.y - ankle.y).max(1e-4);
        let skin = self.skin_layer();
        let mut bottom = o.bottom_layer();
        bottom.ease *= 0.6;
        let shoe = o.shoe_layer();
        let cover = o.leg_cover();
        let boot = o.boot_top();
        let layer_at = move |v: f32| {
            if v >= boot {
                shoe
            } else if v < cover {
                bottom
            } else {
                skin
            }
        };
        let vs: &[f32] = match self.lod {
            Lod::L0 => &[-0.10, 0.02, 0.18, 0.34, 0.46, 0.52, 0.58, 0.68, 0.8, 0.92, 1.0],
            Lod::L1 => &[-0.10, 0.2, 0.47, 0.56, 0.75, 1.0],
            Lod::L2 => &[-0.1, 0.5, 1.0],
        };
        let rs = rows(vs, &layer_at);
        type K = (f32, f32, f32, f32, f32);
        const T: [K; 11] = [
            (-0.10, 0.060, 0.044, 0.060, 0.070),
            (0.0, 0.066, 0.052, 0.064, 0.072),
            (0.12, 0.060, 0.050, 0.060, 0.060),
            (0.30, 0.052, 0.044, 0.056, 0.050),
            (0.45, 0.040, 0.036, 0.045, 0.040),
            (0.505, 0.036, 0.034, 0.040, 0.036),
            (0.56, 0.034, 0.033, 0.036, 0.042),
            (0.66, 0.036, 0.034, 0.034, 0.050),
            (0.80, 0.028, 0.026, 0.028, 0.034),
            (0.93, 0.021, 0.020, 0.022, 0.024),
            (1.0, 0.020, 0.019, 0.022, 0.022),
        ];
        let col = |k: usize, v: f32| -> f32 { curve5(&T, k, v) };
        let base = move |v: f32, th: f32| {
            let c = hip + (ankle - hip) * v.max(-0.2) + vec3(0.0, if v < 0.0 { -v * len * 0.0 } else { 0.0 }, 0.0);
            let thigh = 1.0 - smoothstep(0.3, 0.5, v);
            let s = (1.0 + fat * (0.35 * thigh + 0.12) + mu * 0.08) * (1.0 + (1.0 - m) * (0.07 * thigh - 0.04 * (1.0 - thigh)));
            let (sn, cs) = th.sin_cos();
            let a = if cs > 0.0 { col(1, v) } else { col(0, v) } * h * s;
            let f = col(2, v) * h * s;
            let b = col(3, v) * h * s;
            let e = 2.3;
            let kq = (cs.abs().powf(e) / a.max(1e-5).powf(e) + sn.abs().powf(e) / if sn >= 0.0 { f } else { b }.max(1e-5).powf(e)).powf(-1.0 / e);
            (c + vec3(cs * kq, 0.0, -sn * kq), c)
        };
        let weights = move |v: f32, _: Vec3| -> Influences {
            let wp = 1.0 - smoothstep(-0.1, 0.1, v);
            let wk = smoothstep(knee_v - 0.05, knee_v + 0.05, v);
            let wf = smoothstep(0.95, 1.03, v);
            inf(&[(Bone::Pelvis, wp * 0.6), (Bone::ThighL, (1.0 - wk) * (1.0 - wp * 0.6)), (Bone::CalfL, wk * (1.0 - wf)), (Bone::FootL, wf)])
        };
        let skin_c = self.p.skin;
        let tint = move |v: f32, _: Vec3| if (v - knee_v).abs() < 0.04 { shade(skin_c, 0.96) } else { skin_c };
        let n = self.lod.pick(9, 6, 5);
        self.loft(&rs, n, true, &base, &weights, &tint);
    }

    fn foot(&mut self) {
        let h = self.d.h;
        let o = self.o;
        let an = self.d.at(Bone::FootL);
        let shoe = o.shoe_layer();
        let skin_c = self.p.skin;
        let sole_c = match o.shoes {
            Shoes::Sneakers => rgb(230, 228, 222),
            Shoes::Boots => rgb(36, 30, 26),
            _ => rgb(30, 26, 24),
        };
        let sole_h = match o.shoes {
            Shoes::Sneakers => 0.014,
            Shoes::Boots => 0.012,
            Shoes::Leather => 0.007,
            Shoes::Sandals => 0.008,
        } * h;
        let len = 0.152 * h;
        let z0 = an.z + 0.036 * h;
        let us: &[f32] = match self.lod {
            Lod::L0 => &[0.0, 0.04, 0.16, 0.36, 0.58, 0.76, 0.9, 1.0],
            Lod::L1 => &[0.0, 0.15, 0.5, 0.85, 1.0],
            Lod::L2 => &[0.0, 0.4, 1.0],
        };
        let wt = [(0.0, 0.006), (0.03, 0.018), (0.12, 0.024), (0.28, 0.027), (0.45, 0.030), (0.62, 0.034), (0.76, 0.036), (0.88, 0.032), (0.96, 0.022), (1.0, 0.006)];
        let ht = [(0.0, 0.012), (0.03, 0.040), (0.12, 0.058), (0.28, 0.064), (0.45, 0.052), (0.62, 0.040), (0.76, 0.032), (0.88, 0.027), (0.96, 0.020), (1.0, 0.010)];
        let sandal = o.shoes == Shoes::Sandals;
        let pointy = if o.shoes == Shoes::Leather { 0.85 } else { 1.0 };
        let n = self.lod.pick(8, 5, 4);
        let nr = us.len();
        let toe_u = 0.74;
        let vstart = self.g.len();
        let istart = self.g.idx.len();
        let seed = self.p.seed;
        let mut centers = Vec::new();
        self.g.grid(n, nr, true, false, |i, j| {
            let u = us.get(j).copied().unwrap_or(0.0);
            let th = i as f32 / n as f32 * TAU;
            let w = table(&wt, u) * h * if u > 0.8 { pointy } else { 1.0 };
            let top = table(&ht, u) * h;
            let cx = an.x - 0.006 * h * u;
            let (sn, cs) = th.sin_cos();
            let e = 3.0;
            let rx = w;
            let ry = top * 0.5;
            let k = (cs.abs().powf(e) / rx.max(1e-5).powf(e) + sn.abs().powf(e) / ry.max(1e-5).powf(e)).powf(-1.0 / e);
            let pos = vec3(cx + cs * k, ry + sn * k, z0 - u * len);
            let color = if pos.y < sole_h {
                sole_c
            } else if sandal && pos.y > sole_h * 2.5 && (u < 0.25 || u > 0.4) {
                skin_c
            } else {
                shoe.paint(pos, seed)
            };
            let mat = if pos.y < sole_h { super::mat_of(crate::gfx::Material::Rubber, 0.9) } else if color == skin_c { Layer::skin(skin_c).mat } else { shoe.mat };
            Surf::new(pos, color, mat)
        });
        for k in vstart..self.g.len() {
            let pos = self.g.pos.get(k).copied().unwrap_or(Vec3::ZERO);
            let u = (z0 - pos.z) / len;
            centers.push(vec3(an.x, pos.y.min(0.03 * h).max(0.012 * h), pos.z));
            if let Some(s) = self.g.skin.get_mut(k) {
                let wt = smoothstep(toe_u - 0.05, toe_u + 0.05, u);
                *s = inf(&[(Bone::FootL, 1.0 - wt), (Bone::ToeL, wt)]);
            }
        }
        self.g.orient_outward(vstart, istart, &centers);
    }

    fn hand(&mut self) {
        let h = self.d.h;
        let wr = self.d.at(Bone::HandL);
        let d = (self.d.at(Bone::FingersL) - wr).normalize_or(-Vec3::Y);
        let nrm = vec3(ARM_A.cos(), -ARM_A.sin(), 0.0);
        let t = vec3(0.0, 0.0, -1.0);
        let k = (0.92 + 0.08 * self.d.male) * (1.0 + 0.1 * self.d.fat.max(0.0));
        let skin_c = self.p.skin;
        let mat = Layer::skin(skin_c).mat;
        let palm_len = 0.058 * h;
        let tube = |g: &mut Geo, start: Vec3, dir: Vec3, side: Vec3, len: f32, ss: &[(f32, f32, f32)], n: usize, w: &dyn Fn(f32) -> Influences| {
            let up = dir.cross(side).normalize_or(nrm);
            let vstart = g.len();
            let istart = g.idx.len();
            let nr = ss.len();
            g.grid(n, nr, true, false, |i, j| {
                let (s, rw, rt) = ss.get(j).copied().unwrap_or((0.0, 0.01, 0.01));
                let th = i as f32 / n as f32 * TAU;
                let (sn, cs) = th.sin_cos();
                let e = 2.4;
                let kk = (cs.abs().powf(e) / rw.max(1e-5).powf(e) + sn.abs().powf(e) / rt.max(1e-5).powf(e)).powf(-1.0 / e);
                let pos = start + dir * (s * len) + side * (cs * kk) + up * (sn * kk);
                let shade_k = if sn > 0.3 && up.dot(nrm) > 0.0 { 1.04 } else { 1.0 };
                Surf::new(pos, shade(skin_c, shade_k), mat)
            });
            let mut centers = Vec::new();
            for kv in vstart..g.len() {
                let pos = g.pos.get(kv).copied().unwrap_or(Vec3::ZERO);
                let s = (pos - start).dot(dir) / len.max(1e-5);
                centers.push(start + dir * (s.clamp(0.0, 1.0) * len));
                if let Some(sk) = g.skin.get_mut(kv) {
                    *sk = w(s);
                }
            }
            g.orient_outward(vstart, istart, &centers);
        };
        let palm = [(0.0, 0.017, 0.011), (0.25, 0.022, 0.010), (0.6, 0.024, 0.0085), (0.92, 0.0235, 0.0075), (1.0, 0.021, 0.006)].map(|(s, a, b)| (s, a * h * k, b * h * k));
        let wpalm = |s: f32| inf(&[(Bone::HandL, 1.0 - smoothstep(0.9, 1.1, s) * 0.3), (Bone::FingersL, smoothstep(0.9, 1.1, s) * 0.3), (Bone::ForearmTwistL, (1.0 - smoothstep(-0.1, 0.15, s)) * 0.4)]);
        let palm_n = self.lod.pick(8, 6, 4);
        if self.lod == Lod::L2 {
            let ss = [(0.0, 0.017 * h, 0.011 * h), (0.5, 0.024 * h, 0.009 * h), (1.0, 0.012 * h, 0.006 * h)];
            tube(&mut self.g, wr, d, t, 0.1 * h, &ss, 4, &|s| inf(&[(Bone::HandL, 1.0 - s * 0.5), (Bone::FingersL, s * 0.5)]));
            return;
        }
        let palm_ss = if self.lod == Lod::L0 { palm.to_vec() } else { vec![palm[0], palm[2], palm[4]] };
        tube(&mut self.g, wr, d, t, palm_len, &palm_ss, palm_n, &wpalm);
        let knuckle = wr + d * palm_len;
        let fw = |s: f32| inf(&[(Bone::HandL, 1.0 - smoothstep(-0.1, 0.15, s)), (Bone::FingersL, smoothstep(-0.1, 0.15, s) * (1.0 - smoothstep(0.4, 0.6, s))), (Bone::Fingers2L, smoothstep(0.4, 0.6, s))]);
        if self.lod == Lod::L0 {
            for (off, l, r) in [(0.0165, 0.040, 0.0052), (0.0055, 0.044, 0.0054), (-0.0055, 0.041, 0.0051), (-0.0162, 0.033, 0.0045)] {
                let start = knuckle - d * (0.006 * h) + t * (off * h * k) - nrm * (0.001 * h);
                let fd = (d + t * (off * 1.2)).normalize_or(d);
                let rr = r * h * k;
                let ss = [(0.0, rr, rr * 0.95), (0.35, rr * 0.95, rr * 0.9), (0.7, rr * 0.88, rr * 0.82), (0.93, rr * 0.75, rr * 0.7), (1.0, rr * 0.3, rr * 0.3)];
                tube(&mut self.g, start, fd, t, l * h * k + 0.006 * h, &ss, 5, &fw);
            }
        } else {
            let ss = [(0.0, 0.022 * h * k, 0.0065 * h * k), (0.6, 0.02 * h * k, 0.006 * h * k), (1.0, 0.012 * h * k, 0.004 * h * k)];
            tube(&mut self.g, knuckle - d * (0.004 * h), d, t, 0.046 * h * k, &ss, 6, &fw);
        }
        let tb = self.d.at(Bone::ThumbL);
        let tdir = (self.d.at(Bone::Thumb2L) - tb).normalize_or(d);
        let tr = 0.0068 * h * k;
        let ss = [(-0.3, tr * 1.3, tr * 1.1), (0.2, tr, tr * 0.95), (0.6, tr * 0.9, tr * 0.85), (0.92, tr * 0.75, tr * 0.7), (1.0, tr * 0.3, tr * 0.3)];
        let ss: Vec<_> = if self.lod == Lod::L0 { ss.to_vec() } else { vec![ss[0], ss[2], ss[4]] };
        let tw = |s: f32| inf(&[(Bone::HandL, 1.0 - smoothstep(-0.2, 0.2, s)), (Bone::ThumbL, smoothstep(-0.2, 0.2, s) * (1.0 - smoothstep(0.45, 0.65, s))), (Bone::Thumb2L, smoothstep(0.45, 0.65, s))]);
        tube(&mut self.g, tb, tdir, tdir.cross(nrm).normalize_or(t), 0.044 * h * k, &ss, self.lod.pick(5, 4, 4), &tw);
    }

    fn skirt(&mut self) {
        let Some((hem, layer)) = self.o.skirt() else { return };
        let h = self.d.h;
        let waist = if self.o.outer.map(|o| o.0) == Some(Outer::Coat) { 0.52 } else { self.o.waist().min(0.6) };
        let hip_y = self.d.at(Bone::ThighL).y;
        let ys: Vec<f32> = match self.lod {
            Lod::L0 => (0..7).map(|k| waist + (hem - waist) * k as f32 / 6.0).collect(),
            Lod::L1 => (0..4).map(|k| waist + (hem - waist) * k as f32 / 3.0).collect(),
            Lod::L2 => vec![waist, hem],
        };
        let rs: Vec<Row> = ys.iter().map(|&y| Row { t: y, layer }).collect();
        let m = self.d.male;
        let fat = self.d.fat;
        let base = move |y: f32, th: f32| {
            let drop = ((waist - y) / (waist - hem).max(1e-3)).clamp(0.0, 1.0);
            let a = (0.104 + 0.006 * (1.0 - m) + 0.018 * drop) * h * (1.0 + 0.2 * fat);
            let f = (0.072 + 0.012 * drop) * h * (1.0 + 0.2 * fat);
            let b = (0.088 + 0.008 * drop) * h * (1.0 + 0.15 * fat);
            let top = smoothstep(0.0, 0.25, drop);
            let a = a * (0.9 + 0.1 * top);
            let c = vec3(0.0, y * h, 0.0);
            let s = section(a + layer.thick, f + layer.thick, b + layer.thick, 2.2, th);
            let wave = (th * 7.0).sin() * 0.004 * h * drop;
            let dir = vec3(s.x, 0.0, s.z).normalize_or(Vec3::X);
            (c + s + dir * wave, c)
        };
        let weights = move |_: f32, q: Vec3| {
            let k = smoothstep(hip_y, hip_y - 0.2 * h, q.y) * 0.85;
            let wl = 0.5 + 0.5 * (-q.x / (0.1 * h)).clamp(-1.0, 1.0);
            inf(&[(Bone::Pelvis, 1.0 - k), (Bone::ThighL, k * wl), (Bone::ThighR, k * (1.0 - wl))])
        };
        let skin_c = self.p.skin;
        let tint = move |_: f32, _: Vec3| skin_c;
        let n = self.lod.pick(16, 10, 6);
        let istart = self.g.idx.len();
        let vstart = self.g.len();
        self.loft(&rs, n, false, &base, &weights, &tint);
        let iend = self.g.idx.len();
        let _ = vstart;
        self.g.double_side(vstart, istart, iend);
    }
}

/// Builds a complete clothed, skinned person on its own skeleton (see `skeleton`).
pub fn build_human(p: &HumanParams, lod: Lod) -> SkinnedMesh {
    let d = Dims::new(p);
    let skel = Skeleton::from_joints(d.j);
    let mut b = Body { p, d, g: Geo::new(), lod, o: p.outfit };
    b.torso();
    let side_start = b.g.len();
    let side_istart = b.g.idx.len();
    b.arm();
    b.hand();
    b.leg();
    b.foot();
    b.g.mirror_skin(side_start, side_istart);
    b.skirt();
    face::head(&mut b);
    ambient_occlusion(&mut b.g, &b.d);
    b.g.to_skinned(skel)
}

fn capsule(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-8)).clamp(0.0, 1.0);
    (p - (a + ab * t)).length() - r
}

/// Bakes cavity occlusion into `ao` by marching a capsule approximation of the body.
fn ambient_occlusion(g: &mut Geo, d: &Dims) {
    let h = d.h;
    let at = |b: Bone| d.at(b);
    let caps = [
        (at(Bone::ThighL) + vec3(0.02 * h, 0.0, 0.0), at(Bone::ThighR) - vec3(0.02 * h, 0.0, 0.0), 0.06 * h),
        (at(Bone::Pelvis), at(Bone::Chest), 0.06 * h),
        (at(Bone::Chest) + vec3(-0.05 * h, 0.0, -0.01 * h), at(Bone::Chest) + vec3(0.05 * h, 0.0, -0.01 * h), 0.06 * h),
        (at(Bone::Neck), at(Bone::Head), 0.03 * h),
        (d.head_origin + vec3(0.0, 0.02, 0.0), d.head_origin - vec3(0.0, 0.05, 0.03), 0.06 * d.hs),
        (at(Bone::UpperArmL), at(Bone::ForearmL), 0.03 * h),
        (at(Bone::ForearmL), at(Bone::HandL), 0.022 * h),
        (at(Bone::UpperArmR), at(Bone::ForearmR), 0.03 * h),
        (at(Bone::ForearmR), at(Bone::HandR), 0.022 * h),
        (at(Bone::ThighL), at(Bone::CalfL), 0.045 * h),
        (at(Bone::CalfL), at(Bone::FootL), 0.03 * h),
        (at(Bone::ThighR), at(Bone::CalfR), 0.045 * h),
        (at(Bone::CalfR), at(Bone::FootR), 0.03 * h),
    ];
    for ((p, n), ao) in g.pos.iter().zip(g.nrm.iter()).zip(g.ao.iter_mut()) {
        let mut occ = 0.0;
        for (k, dist) in [0.03f32, 0.1].iter().enumerate() {
            let q = *p + *n * *dist;
            let s = caps.iter().fold(f32::MAX, |m, c| m.min(capsule(q, c.0, c.1, c.2)));
            occ += ((dist - s) / dist).clamp(0.0, 1.0) * [0.6, 0.4].get(k).copied().unwrap_or(0.0);
        }
        *ao = (*ao * (1.0 - occ * 0.75)).clamp(0.15, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_people() -> Vec<HumanParams> {
        let mut v = vec![HumanParams::protagonist()];
        for (i, a) in Archetype::ALL.iter().enumerate() {
            for s in 0..3 {
                v.push(HumanParams::random(i as u32 * 31 + s, *a));
            }
        }
        v
    }

    #[test]
    fn meshes_are_valid_and_within_budget() {
        for p in all_people() {
            for lod in Lod::ALL {
                let m = build_human(&p, lod);
                let tris = m.triangle_count();
                let (lo, hi) = lod.pick((2400, 4000), (700, 1400), (180, 480));
                assert!(tris >= lo && tris <= hi, "{:?} {:?} {lod:?}: {tris}", p.sex, p.outfit.top);
                assert!(!m.indices.is_empty());
                for v in &m.vertices {
                    assert_eq!(v.weights.iter().map(|&w| u32::from(w)).sum::<u32>(), 255);
                    assert!(v.bones.iter().all(|&b| usize::from(b) < BONE_COUNT));
                    assert!(v.pos.iter().all(|c| c.is_finite()));
                }
                assert!(m.indices.iter().all(|&i| usize::from(i) < m.vertices.len()));
                assert!(m.bounds.max.y > p.height * 0.97 && m.bounds.max.y < p.height * 1.08 && m.bounds.min.y > -0.01);
            }
        }
    }

    #[test]
    fn random_is_deterministic_and_varied() {
        let a = HumanParams::random(5, Archetype::Tourist);
        let b = HumanParams::random(5, Archetype::Tourist);
        assert_eq!(a, b);
        let c = HumanParams::random(6, Archetype::Tourist);
        assert!(a != c);
        const { assert!(BONE_COUNT <= 60) };
    }
}
