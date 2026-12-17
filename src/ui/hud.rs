use super::draw::Ui;
use crate::core::math::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlipKind {
    Player,
    Waypoint,
    Objective,
    Police,
    Enemy,
    SafeHouse,
    Shop,
    Garage,
    Job,
    Hospital,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blip {
    pub pos: Vec2,
    pub kind: BlipKind,
}

#[derive(Clone, Debug, Default)]
pub struct HudState {
    pub health: f32,
    pub armor: f32,
    pub money: i64,
    pub wanted: u8,
    pub weapon: String,
    pub ammo_clip: u32,
    pub ammo_total: u32,
    pub speed_kmh: Option<f32>,
    pub area: String,
    pub clock_hours: f32,
    pub objective: String,
    pub notifications: Vec<String>,
    pub subtitle: String,
    pub player_pos: Vec2,
    pub player_heading: f32,
    pub blips: Vec<Blip>,
    pub crosshair: bool,
    pub interact_hint: String,
    pub fps: f32,
    pub debug: Vec<String>,
}

pub fn draw(ui: &mut Ui, s: &HudState) {
    let _ = (ui, s);
}
