pub mod ambience;
pub mod percussive;
pub mod vehicle;

use super::sample::{Sample, SamplePlayer};
use super::types::Sound;
use percussive::Percussive;
use std::sync::Arc;
use vehicle::{Engine, Horn, Siren, Tyre, Wind};

pub struct Ctx {
    pub rate: f32,
    pub pitch: f32,
    pub ctl: [f32; 4],
    pub triggers: u32,
}

#[allow(clippy::large_enum_variant)]
pub enum Source {
    Free,
    Engine(Engine),
    Tyre(Tyre),
    Wind(Wind),
    Horn(Horn),
    Siren(Siren),
    Perc(Percussive),
    Sample(SamplePlayer),
}

impl Source {
    pub fn build(sound: &Sound, sample: Option<Arc<Sample>>, rate: f32) -> Source {
        match *sound {
            Sound::Engine { spec, seed } => Source::Engine(Engine::new(rate, spec, seed)),
            Sound::Tyre { surface, seed } => Source::Tyre(Tyre::new(rate, surface, seed)),
            Sound::Wind { seed } => Source::Wind(Wind::new(rate, seed)),
            Sound::Horn { spec } => Source::Horn(Horn::new(rate, spec)),
            Sound::Siren { kind } => Source::Siren(Siren::new(rate, kind, 7)),
            Sound::Weapon { weapon, place, distant, seed } => Source::Perc(percussive::weapon(rate, weapon, place, distant, seed)),
            Sound::BulletImpact { surface, seed } => Source::Perc(percussive::bullet_impact(rate, surface, seed)),
            Sound::Footstep { surface, gait, seed } => Source::Perc(percussive::footstep(rate, surface, gait, seed)),
            Sound::Door { kind, seed } => Source::Perc(percussive::door(rate, kind, seed)),
            Sound::GlassBreak { seed } => Source::Perc(percussive::glass_break(rate, seed)),
            Sound::MetalCrash { energy, seed } => Source::Perc(percussive::metal_crash(rate, energy, seed)),
            Sound::Splash { energy, seed } => Source::Perc(percussive::splash(rate, energy, seed)),
            Sound::Thunder { distance_km, seed } => Source::Perc(percussive::thunder(rate, distance_km, seed)),
            Sound::Ui(kind) => Source::Perc(percussive::ui(rate, kind, 3)),
            Sound::Sample { looped, offset, .. } => match sample {
                Some(s) => {
                    let pos = f64::from(offset.max(0.0)) * f64::from(s.rate);
                    Source::Sample(SamplePlayer { sample: s, pos, looped })
                }
                None => Source::Free,
            },
        }
    }

    pub fn stereo(&self) -> bool {
        matches!(self, Source::Sample(p) if p.sample.channels == 2)
    }

    /// Seconds a voice may stay virtual before it is dropped; infinite for continuous sources.
    pub fn life(&self, rate: f32) -> f32 {
        match self {
            Source::Perc(p) => p.seconds(rate),
            Source::Sample(p) if !p.looped => p.sample.frames() as f32 / p.sample.rate.max(1) as f32,
            Source::Free => 0.0,
            _ => f32::INFINITY,
        }
    }

    /// Returns false when the source has finished.
    pub fn render(&mut self, ctx: &Ctx, l: &mut [f32], r: &mut [f32]) -> bool {
        match self {
            Source::Free => false,
            Source::Engine(s) => {
                s.render(ctx, l);
                true
            }
            Source::Tyre(s) => {
                s.render(ctx, l);
                true
            }
            Source::Wind(s) => {
                s.render(ctx, l);
                true
            }
            Source::Horn(s) => {
                s.render(ctx, l);
                true
            }
            Source::Siren(s) => {
                s.render(ctx, l);
                true
            }
            Source::Perc(s) => s.render(l),
            Source::Sample(s) => s.render(ctx.rate, ctx.pitch, l, r),
        }
    }
}
