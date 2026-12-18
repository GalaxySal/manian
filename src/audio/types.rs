use crate::math::{Vec3, vec3};
use crate::mesh::vehicle_spec::{EngineSound, HornSound};
use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VoiceId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SampleId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bus {
    Sfx,
    Music,
    Ambience,
    Ui,
    Dialogue,
}

pub const BUS_COUNT: usize = 5;

impl Bus {
    pub fn index(self) -> usize {
        match self {
            Bus::Sfx => 0,
            Bus::Music => 1,
            Bus::Ambience => 2,
            Bus::Ui => 3,
            Bus::Dialogue => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Asphalt,
    Cobble,
    Gravel,
    Grass,
    Stone,
    Wood,
    Metal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Sneak,
    Walk,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Pistol,
    Rifle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Outdoor,
    Street,
    Interior,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorKind {
    Open,
    Close,
    CarSlam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SirenKind {
    PoliceWail,
    PoliceYelp,
    JandarmaTwoTone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSound {
    Click,
    Confirm,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    /// Controls: rpm, throttle 0..1, load 0..1. Trigger 1 is a gear shift.
    Engine { spec: EngineSound, seed: u32 },
    /// Controls: speed m/s, slip 0..1.
    Tyre { surface: Surface, seed: u32 },
    /// Controls: airspeed m/s.
    Wind { seed: u32 },
    /// Controls: gate 0/1.
    Horn { spec: HornSound },
    Siren { kind: SirenKind },
    Weapon { weapon: Weapon, place: Place, distant: bool, seed: u32 },
    BulletImpact { surface: Surface, seed: u32 },
    Footstep { surface: Surface, gait: Gait, seed: u32 },
    Door { kind: DoorKind, seed: u32 },
    GlassBreak { seed: u32 },
    MetalCrash { energy: f32, seed: u32 },
    Splash { energy: f32, seed: u32 },
    Thunder { distance_km: f32, seed: u32 },
    Ui(UiSound),
    Sample { id: SampleId, looped: bool, offset: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falloff {
    pub reference: f32,
    pub max_distance: f32,
    pub rolloff: f32,
}

impl Falloff {
    pub const SMALL: Falloff = Falloff { reference: 1.5, max_distance: 45.0, rolloff: 1.3 };
    pub const VEHICLE: Falloff = Falloff { reference: 5.0, max_distance: 250.0, rolloff: 1.0 };
    pub const LOUD: Falloff = Falloff { reference: 6.0, max_distance: 1500.0, rolloff: 0.85 };
    pub const HUGE: Falloff = Falloff { reference: 300.0, max_distance: 12000.0, rolloff: 0.6 };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params3D {
    pub pos: Vec3,
    pub vel: Vec3,
    pub gain: f32,
    pub pitch: f32,
    /// 0 = clear line of sight, 1 = fully blocked.
    pub occlusion: f32,
    pub spatial: bool,
    /// Stereo position of non-spatial voices, -1..1.
    pub pan: f32,
    pub bus: Option<Bus>,
    pub falloff: Option<Falloff>,
    pub priority: Option<u8>,
    pub reverb_send: Option<f32>,
}

impl Default for Params3D {
    fn default() -> Self {
        Params3D { pos: vec3(0.0, 0.0, 0.0), vel: vec3(0.0, 0.0, 0.0), gain: 1.0, pitch: 1.0, occlusion: 0.0, spatial: true, pan: 0.0, bus: None, falloff: None, priority: None, reverb_send: None }
    }
}

impl Params3D {
    pub fn at(pos: Vec3) -> Params3D {
        Params3D { pos, ..Params3D::default() }
    }

    pub fn moving(pos: Vec3, vel: Vec3) -> Params3D {
        Params3D { pos, vel, ..Params3D::default() }
    }

    pub fn flat() -> Params3D {
        Params3D { spatial: false, ..Params3D::default() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spatial {
    pub pos: Vec3,
    pub vel: Vec3,
    pub gain: f32,
    pub pitch: f32,
    pub occlusion: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub pos: Vec3,
    pub vel: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
}

impl Default for Listener {
    fn default() -> Self {
        Listener { pos: vec3(0.0, 0.0, 0.0), vel: vec3(0.0, 0.0, 0.0), forward: vec3(0.0, 0.0, -1.0), up: vec3(0.0, 1.0, 0.0) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub dialogue: f32,
}

impl Volumes {
    pub fn from_settings(s: &Settings) -> Volumes {
        Volumes { master: s.master_volume, music: s.music_volume, sfx: s.sfx_volume, dialogue: s.dialogue_volume }
    }
}

impl Default for Volumes {
    fn default() -> Self {
        Volumes { master: 0.9, music: 0.6, sfx: 0.9, dialogue: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct AmbienceMix {
    pub city: f32,
    pub sea: f32,
    pub country: f32,
    pub rain: f32,
    /// 0 = day (birds), 1 = night (crickets).
    pub night: f32,
    pub wind: f32,
    /// 0 = soft ground, 1 = hard roofs and metal.
    pub rain_hardness: f32,
}
