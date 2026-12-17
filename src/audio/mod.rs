use crate::core::math::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Footstep,
    FootstepGravel,
    Pistol,
    Rifle,
    Shotgun,
    Impact,
    BulletHit,
    GlassBreak,
    Horn,
    DoorOpen,
    DoorClose,
    EngineStart,
    Explosion,
    Punch,
    UiMove,
    UiSelect,
    UiBack,
    Pickup,
    Cash,
    MissionPassed,
    MissionFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LoopKind {
    Siren,
    SirenJandarma,
    Rain,
    Wind,
    City,
    Nature,
    Sea,
    Skid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct VoiceId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineParams {
    pub cylinders: u32,
    pub idle_rpm: f32,
    pub max_rpm: f32,
    pub size: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambience {
    pub city: f32,
    pub nature: f32,
    pub sea: f32,
    pub rain: f32,
    pub wind: f32,
    pub night: f32,
}

pub struct AudioSystem {
    master: f32,
}

impl AudioSystem {
    pub fn new() -> AudioSystem {
        AudioSystem { master: 1.0 }
    }
    pub fn set_volumes(&mut self, master: f32, sfx: f32, ambience: f32) {
        let _ = (sfx, ambience);
        self.master = master;
    }
    pub fn set_listener(&mut self, pos: Vec3, forward: Vec3, vel: Vec3) {
        let _ = (pos, forward, vel);
    }
    pub fn play(&mut self, sound: Sound, pos: Option<Vec3>, volume: f32, pitch: f32) {
        let _ = (sound, pos, volume, pitch);
    }
    pub fn start_engine(&mut self, params: EngineParams) -> VoiceId {
        let _ = params;
        VoiceId(0)
    }
    pub fn set_engine(&mut self, id: VoiceId, rpm: f32, load: f32, pos: Vec3, vel: Vec3) {
        let _ = (id, rpm, load, pos, vel);
    }
    pub fn start_loop(&mut self, kind: LoopKind, pos: Option<Vec3>, volume: f32) -> VoiceId {
        let _ = (kind, pos, volume);
        VoiceId(0)
    }
    pub fn set_voice(&mut self, id: VoiceId, pos: Option<Vec3>, volume: f32, pitch: f32) {
        let _ = (id, pos, volume, pitch);
    }
    pub fn stop(&mut self, id: VoiceId) {
        let _ = id;
    }
    pub fn set_ambience(&mut self, a: Ambience) {
        let _ = a;
    }
    pub fn update(&mut self, dt: f32) {
        let _ = dt;
    }
}

impl Default for AudioSystem {
    fn default() -> Self {
        AudioSystem::new()
    }
}
