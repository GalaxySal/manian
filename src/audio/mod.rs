//! Audio engine: a lock-free command ring feeds a mixer that runs on the WASAPI thread. All
//! sounds are synthesised from physical models or played from loaded samples.

mod dsp;
mod mixer;
mod reverb;
mod ring;
mod sample;
pub mod synth;
mod types;

pub use mixer::{BLOCK, Command, Mixer, POOL};
pub use reverb::ReverbZone;
pub use sample::Sample;
pub use types::*;

use crate::ffi::{AudioInfo, Platform};
use crate::mesh::vehicle_spec::{EngineSound, HornSound};
use ring::Producer;
use std::ffi::c_void;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, Ordering};

const RING_CAPACITY: usize = 2048;

/// Game-thread side of the audio engine: every call turns into one ring command.
pub struct Control {
    tx: Producer<Command>,
    next: u32,
    samples: Vec<Arc<Sample>>,
    lost: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineVoice(pub VoiceId);

impl EngineVoice {
    pub fn set(&self, audio: &mut Control, rpm: f32, throttle: f32, load: f32) {
        audio.set_controls(self.0, [rpm, throttle, load, 0.0]);
    }

    pub fn shift(&self, audio: &mut Control) {
        audio.trigger(self.0, 1);
    }

    pub fn stop(&self, audio: &mut Control, fade: f32) {
        audio.stop(self.0, fade);
    }
}

/// Creates the game-side controller and the mixer for offline rendering or a custom device.
pub fn offline(rate: u32) -> (Control, Mixer) {
    let (tx, rx) = ring::channel(RING_CAPACITY);
    (Control { tx, next: 1, samples: Vec::new(), lost: 0 }, Mixer::new(rate, rx))
}

impl Control {
    fn send(&mut self, c: Command) {
        if self.tx.push(c).is_err() {
            self.lost += 1;
        }
    }

    /// Commands dropped because the ring was full.
    pub fn lost_commands(&self) -> u32 {
        self.lost
    }

    pub fn add_sample(&mut self, s: Sample) -> SampleId {
        self.samples.push(Arc::new(s));
        SampleId(self.samples.len() as u32)
    }

    pub fn load_wav(&mut self, bytes: &[u8]) -> Option<SampleId> {
        Sample::from_wav(bytes).map(|s| self.add_sample(s))
    }

    /// The returned id is valid even if the voice pool was full and the sound was dropped.
    pub fn play(&mut self, sound: Sound, params: Params3D) -> VoiceId {
        let id = VoiceId(self.next);
        self.next = self.next.wrapping_add(1).max(1);
        let sample = match sound {
            Sound::Sample { id, .. } => match self.samples.get((id.0 as usize).wrapping_sub(1)) {
                Some(s) => Some(s.clone()),
                None => return VoiceId(0),
            },
            _ => None,
        };
        self.send(Command::Play { id, sound, sample, params });
        id
    }

    pub fn stop(&mut self, id: VoiceId, fade_seconds: f32) {
        self.send(Command::Stop { id, fade: fade_seconds });
    }

    pub fn update_voice(&mut self, id: VoiceId, spatial: Spatial) {
        self.send(Command::Update { id, spatial });
    }

    pub fn set_controls(&mut self, id: VoiceId, ctl: [f32; 4]) {
        self.send(Command::Control { id, ctl });
    }

    pub fn trigger(&mut self, id: VoiceId, bits: u32) {
        self.send(Command::Trigger { id, bits });
    }

    pub fn listener(&mut self, l: Listener) {
        self.send(Command::Listener(l));
    }

    pub fn set_volumes(&mut self, v: Volumes) {
        self.send(Command::Volumes(v));
    }

    pub fn reverb_zone(&mut self, z: ReverbZone) {
        self.send(Command::Zone(z));
    }

    pub fn ambience(&mut self, mix: AmbienceMix) {
        self.send(Command::Ambience(mix));
    }

    pub fn ui(&mut self, kind: UiSound) -> VoiceId {
        self.play(Sound::Ui(kind), Params3D::flat())
    }

    pub fn engine_voice(&mut self, spec: EngineSound, seed: u32, params: Params3D) -> EngineVoice {
        EngineVoice(self.play(Sound::Engine { spec, seed }, params))
    }

    /// Holds the horn while the gate is on: send `set_controls(id, [1.0, 0.0, 0.0, 0.0])`.
    pub fn horn_voice(&mut self, spec: HornSound, params: Params3D) -> VoiceId {
        self.play(Sound::Horn { spec }, params)
    }
}

struct Host {
    mixer: AtomicPtr<Mixer>,
}

extern "C" fn callback(user: *mut c_void, out: *mut f32, frames: u32, channels: u32) {
    let len = frames as usize * channels as usize;
    if out.is_null() || len == 0 {
        return;
    }
    // SAFETY: WASAPI hands us `frames` interleaved frames of `channels` floats.
    let buf = unsafe { std::slice::from_raw_parts_mut(out, len) };
    // SAFETY: `user` is the Host owned by Audio, which outlives audio_close.
    let host = unsafe { &*user.cast::<Host>() };
    let ptr = host.mixer.load(Ordering::Acquire);
    if ptr.is_null() {
        buf.fill(0.0);
        return;
    }
    // SAFETY: the mixer is only touched by this thread until Audio::drop has closed the device.
    let mixer = unsafe { &mut *ptr };
    mixer.render(buf, channels as usize);
}

/// The running device. Dereferences to [`Control`].
pub struct Audio<'p> {
    platform: &'p Platform,
    control: Control,
    host: Box<Host>,
    pub info: AudioInfo,
}

impl<'p> Audio<'p> {
    pub fn start(platform: &'p Platform) -> Option<Audio<'p>> {
        let host = Box::new(Host { mixer: AtomicPtr::new(std::ptr::null_mut()) });
        let user = std::ptr::from_ref(&*host).cast_mut().cast::<c_void>();
        // SAFETY: the Host stays boxed and alive until audio_close returns in Drop.
        let info = unsafe { platform.audio_open(callback, user) }?;
        let (control, mixer) = offline(info.sample_rate);
        host.mixer.store(Box::into_raw(Box::new(mixer)), Ordering::Release);
        Some(Audio { platform, control, host, info })
    }
}

impl Deref for Audio<'_> {
    type Target = Control;

    fn deref(&self) -> &Control {
        &self.control
    }
}

impl DerefMut for Audio<'_> {
    fn deref_mut(&mut self) -> &mut Control {
        &mut self.control
    }
}

impl Drop for Audio<'_> {
    fn drop(&mut self) {
        self.platform.audio_close();
        let ptr = self.host.mixer.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if !ptr.is_null() {
            // SAFETY: the device is closed, so the callback can no longer reach the mixer.
            drop(unsafe { Box::from_raw(ptr) });
        }
    }
}

#[cfg(test)]
mod tests;
