use super::{mix, rgb, shade};
use crate::gfx::{Material, material};
use crate::math::Vec3;
use crate::noise::{hash3, perlin2, unit};
use crate::math::vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    TShirt,
    Polo,
    Shirt,
    Blouse,
    Sweater,
    Uniform,
    PrisonShirt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outer {
    LeatherJacket,
    DenimJacket,
    SuitJacket,
    Coat,
    Cardigan,
    PoliceJacket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bottom {
    Jeans,
    Trousers,
    Shorts,
    Skirt,
    Dress,
    Overalls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shoes {
    Sneakers,
    Leather,
    Boots,
    Sandals,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Headwear {
    None,
    Hijab,
    PoliceCap,
    Beret,
    FlatCap,
    Beanie,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Plain,
    Stripes,
    Check,
    Knit,
    Camo,
    Denim,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outfit {
    pub top: Top,
    pub top_color: [u8; 4],
    pub top_pattern: Pattern,
    pub outer: Option<(Outer, [u8; 4])>,
    pub bottom: Bottom,
    pub bottom_color: [u8; 4],
    pub bottom_pattern: Pattern,
    pub shoes: Shoes,
    pub shoe_color: [u8; 4],
    pub headwear: Headwear,
    pub head_color: [u8; 4],
    /// Tie when `Some`; worn with shirts.
    pub tie: Option<[u8; 4]>,
    pub tucked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub thick: f32,
    pub ease: f32,
    /// Maximum radius decrease per metre going down (how the cloth hangs off the chest).
    pub drape: f32,
    pub color: [u8; 4],
    pub pattern: Pattern,
    pub mat: [u8; 4],
    pub id: u8,
}

impl Layer {
    pub fn skin(color: [u8; 4]) -> Layer {
        Layer { thick: 0.0, ease: 0.0, drape: 99.0, color, pattern: Pattern::Plain, mat: material(0.55, 0.0, 0.0, Material::Skin), id: 0 }
    }

    pub fn is_skin(&self) -> bool {
        self.id == 0
    }

    /// Vertex colour of the layer at a model-space point; `seed` varies weave noise per person.
    pub fn paint(&self, p: Vec3, seed: u32) -> [u8; 4] {
        let c = self.color;
        let jitter = |k: f32| {
            let h = hash3((p.x * 400.0) as i32, (p.y * 400.0) as i32, (p.z * 400.0) as i32, seed);
            shade(c, 1.0 + (unit(h) - 0.5) * k)
        };
        match self.pattern {
            Pattern::Plain => jitter(0.05),
            Pattern::Knit => jitter(0.16),
            Pattern::Stripes => {
                if ((p.y * 26.0).floor() as i32).rem_euclid(2) == 0 { shade(c, 0.55) } else { c }
            }
            Pattern::Check => {
                let a = ((p.y * 22.0).floor() as i32 + (p.x * 22.0 + p.z * 22.0).floor() as i32).rem_euclid(2);
                if a == 0 { shade(c, 0.7) } else { mix(c, rgb(230, 225, 215), 0.15) }
            }
            Pattern::Camo => {
                let n = perlin2(vec2(p.x * 9.0 + p.z * 7.0, p.y * 9.0), seed);
                let m = perlin2(vec2(p.y * 13.0 + 3.1, p.x * 11.0 - p.z * 13.0), seed ^ 77);
                if n > 0.25 {
                    shade(c, 0.6)
                } else if m > 0.3 {
                    mix(c, rgb(120, 104, 70), 0.6)
                } else if n < -0.35 {
                    mix(c, rgb(40, 42, 30), 0.7)
                } else {
                    c
                }
            }
            Pattern::Denim => {
                let fade = (perlin2(vec2(p.x * 6.0, p.y * 5.0), seed) * 0.5 + 0.5) * 0.25;
                jitter(0.08).map(|v| v.saturating_add((fade * 60.0) as u8))
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn cloth(thick: f32, ease: f32, drape: f32, color: [u8; 4], pattern: Pattern, class: Material, rough: f32, id: u8) -> Layer {
    Layer { thick, ease, drape, color, pattern, mat: material(rough, 0.0, 0.0, class), id }
}

impl Outfit {
    pub fn top_layer(&self) -> Layer {
        let (t, e, d, class) = match self.top {
            Top::TShirt | Top::Polo => (0.003, 0.010, 0.35, Material::Fabric),
            Top::Shirt | Top::Uniform | Top::PrisonShirt => (0.003, 0.008, 0.45, Material::Cloth),
            Top::Blouse => (0.002, 0.008, 0.4, Material::Fabric),
            Top::Sweater => (0.007, 0.012, 0.35, Material::Fabric),
        };
        cloth(t, e, d, self.top_color, self.top_pattern, class, 0.8, 1)
    }

    pub fn outer_layer(&self) -> Option<Layer> {
        let (kind, c) = self.outer?;
        let (t, e, d, class, r) = match kind {
            Outer::LeatherJacket => (0.010, 0.016, 0.25, Material::Leather, 0.45),
            Outer::DenimJacket => (0.008, 0.016, 0.25, Material::Cloth, 0.85),
            Outer::SuitJacket => (0.008, 0.014, 0.2, Material::Cloth, 0.7),
            Outer::Coat => (0.012, 0.022, 0.15, Material::Cloth, 0.85),
            Outer::Cardigan => (0.006, 0.012, 0.3, Material::Fabric, 0.9),
            Outer::PoliceJacket => (0.010, 0.016, 0.25, Material::Cloth, 0.75),
        };
        let pattern = match kind {
            Outer::Cardigan => Pattern::Knit,
            Outer::DenimJacket => Pattern::Denim,
            _ => Pattern::Plain,
        };
        Some(cloth(t, e, d, c, pattern, class, r, 3))
    }

    pub fn bottom_layer(&self) -> Layer {
        let (t, e) = match self.bottom {
            Bottom::Jeans => (0.004, 0.005),
            Bottom::Trousers | Bottom::Overalls => (0.004, 0.010),
            Bottom::Shorts => (0.004, 0.014),
            Bottom::Skirt | Bottom::Dress => (0.003, 0.006),
        };
        let class = if self.bottom == Bottom::Dress { Material::Fabric } else { Material::Cloth };
        cloth(t, e, 0.3, self.bottom_color, self.bottom_pattern, class, 0.85, 2)
    }

    pub fn shoe_layer(&self) -> Layer {
        let (class, r) = match self.shoes {
            Shoes::Sneakers => (Material::Fabric, 0.8),
            Shoes::Leather | Shoes::Boots => (Material::Leather, 0.35),
            Shoes::Sandals => (Material::Leather, 0.6),
        };
        cloth(0.004, 0.0, 9.0, self.shoe_color, Pattern::Plain, class, r, 4)
    }

    /// Torso hem heights as fractions of body height.
    pub fn top_hem(&self) -> f32 {
        if self.tucked && !matches!(self.bottom, Bottom::Skirt | Bottom::Dress) {
            return 0.0;
        }
        match self.top {
            Top::TShirt | Top::Polo | Top::Sweater => 0.505,
            Top::Blouse => 0.53,
            _ => 0.49,
        }
    }

    pub fn waist(&self) -> f32 {
        match self.bottom {
            Bottom::Jeans | Bottom::Shorts => 0.585,
            Bottom::Overalls => 0.74,
            Bottom::Dress => 0.86,
            _ => 0.6,
        }
    }

    pub fn outer_hem(&self) -> f32 {
        match self.outer.map(|o| o.0) {
            Some(Outer::SuitJacket) => 0.455,
            Some(Outer::Coat) => 0.0,
            Some(Outer::Cardigan) => 0.48,
            Some(_) => 0.50,
            None => 1.0,
        }
    }

    /// Long-sleeve fraction of arm length covered from the shoulder.
    pub fn sleeve(&self) -> f32 {
        if self.outer.is_some() {
            return 0.97;
        }
        match self.top {
            Top::TShirt | Top::Polo => 0.27,
            Top::Blouse => 0.62,
            _ => 0.96,
        }
    }

    /// Fraction of leg length (hip to ankle) covered by the bottom garment.
    pub fn leg_cover(&self) -> f32 {
        match self.bottom {
            Bottom::Shorts => 0.42,
            Bottom::Skirt | Bottom::Dress => 0.0,
            _ => 1.0,
        }
    }

    /// Hem height (fraction of body height) of a skirt-like tube, if any.
    pub fn skirt(&self) -> Option<(f32, Layer)> {
        if self.outer.map(|o| o.0) == Some(Outer::Coat) {
            return self.outer_layer().map(|l| (0.30, l));
        }
        match self.bottom {
            Bottom::Skirt => Some((0.31, self.bottom_layer())),
            Bottom::Dress => Some((0.27, self.bottom_layer())),
            _ => None,
        }
    }

    pub fn boot_top(&self) -> f32 {
        if self.shoes == Shoes::Boots { 0.80 } else { 1.0 }
    }
}
