use super::Lod;
use super::mesh::{Model, Surf};
use crate::assets::MatKey;
use crate::core::math::{Quat, Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PropKind {
    TreePlane,
    TreePine,
    TreeOlive,
    TreeCypress,
    TreePalm,
    Bush,
    Rock,
    StreetLamp,
    TrafficLight,
    Bench,
    Bin,
    Bollard,
    Kiosk,
    BusStop,
    Fence,
    Barrier,
    SignPost,
    PowerPole,
    Hydrant,
    Planter,
}

impl PropKind {
    pub const ALL: [PropKind; 20] = [
        PropKind::TreePlane,
        PropKind::TreePine,
        PropKind::TreeOlive,
        PropKind::TreeCypress,
        PropKind::TreePalm,
        PropKind::Bush,
        PropKind::Rock,
        PropKind::StreetLamp,
        PropKind::TrafficLight,
        PropKind::Bench,
        PropKind::Bin,
        PropKind::Bollard,
        PropKind::Kiosk,
        PropKind::BusStop,
        PropKind::Fence,
        PropKind::Barrier,
        PropKind::SignPost,
        PropKind::PowerPole,
        PropKind::Hydrant,
        PropKind::Planter,
    ];

    pub fn collision_half(self) -> Option<Vec3> {
        match self {
            PropKind::Bush | PropKind::Rock => None,
            PropKind::TreePlane | PropKind::TreePine | PropKind::TreeOlive | PropKind::TreeCypress | PropKind::TreePalm => Some(vec3(0.3, 2.0, 0.3)),
            PropKind::StreetLamp | PropKind::TrafficLight | PropKind::SignPost | PropKind::PowerPole => Some(vec3(0.12, 2.5, 0.12)),
            PropKind::Kiosk => Some(vec3(1.5, 1.4, 1.2)),
            PropKind::BusStop => Some(vec3(2.0, 1.3, 0.8)),
            PropKind::Fence => Some(vec3(1.5, 0.6, 0.05)),
            PropKind::Barrier => Some(vec3(1.0, 0.5, 0.3)),
            _ => Some(vec3(0.3, 0.5, 0.3)),
        }
    }

    pub fn light(self) -> Option<(f32, Vec3, f32)> {
        match self {
            PropKind::StreetLamp => Some((6.5, vec3(1.0, 0.82, 0.6), 18.0)),
            _ => None,
        }
    }
}

pub fn build(kind: PropKind, lod: Lod) -> Model {
    let _ = lod;
    let mut m = Model::default();
    let h = kind.collision_half().unwrap_or(vec3(0.4, 0.4, 0.4));
    m.part(MatKey::Metal).add_box(vec3(0.0, h.y, 0.0), h, Quat::IDENTITY, 1.0, &Surf::default());
    m
}
