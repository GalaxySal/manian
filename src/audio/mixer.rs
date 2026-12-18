use super::dsp::{Limiter, at, coef, put};
use super::reverb::{Reverb, ReverbZone};
use super::ring::Consumer;
use super::sample::Sample;
use super::synth::ambience::Ambience;
use super::synth::{Ctx, Source};
use super::types::*;
use crate::math::{Vec3, clamp01, smoothstep};
use std::sync::Arc;

pub const BLOCK: usize = 128;
pub const POOL: usize = 64;
const RENDER_BUDGET: usize = 40;
const SPEED_OF_SOUND: f32 = 343.0;

pub enum Command {
    Play { id: VoiceId, sound: Sound, sample: Option<Arc<Sample>>, params: Params3D },
    Stop { id: VoiceId, fade: f32 },
    Update { id: VoiceId, spatial: Spatial },
    Control { id: VoiceId, ctl: [f32; 4] },
    Trigger { id: VoiceId, bits: u32 },
    Listener(Listener),
    Volumes(Volumes),
    Zone(ReverbZone),
    Ambience(AmbienceMix),
}

struct Voice {
    id: u32,
    source: Source,
    stereo: bool,
    bus: usize,
    priority: u8,
    falloff: Falloff,
    send: f32,
    spatial: bool,
    pan2d: f32,
    pos: Vec3,
    vel: Vec3,
    gain: f32,
    pitch: f32,
    occlusion: f32,
    ctl: [f32; 4],
    pending: u32,
    doppler: f32,
    gains: [f32; 3],
    lp: [f32; 4],
    fade: f32,
    fade_rate: f32,
    life: f32,
    fresh: bool,
    key: f32,
}

impl Voice {
    fn free() -> Voice {
        Voice {
            id: 0,
            source: Source::Free,
            stereo: false,
            bus: 0,
            priority: 0,
            falloff: Falloff::SMALL,
            send: 0.0,
            spatial: true,
            pan2d: 0.0,
            pos: Vec3::default(),
            vel: Vec3::default(),
            gain: 1.0,
            pitch: 1.0,
            occlusion: 0.0,
            ctl: [0.0; 4],
            pending: 0,
            doppler: 1.0,
            gains: [0.0; 3],
            lp: [0.0; 4],
            fade: 1.0,
            fade_rate: 0.0,
            life: 0.0,
            fresh: true,
            key: 0.0,
        }
    }
}

struct Defaults {
    bus: Bus,
    falloff: Falloff,
    priority: u8,
    send: f32,
    spatial: bool,
}

fn defaults(s: &Sound) -> Defaults {
    let d = |bus, falloff, priority, send| Defaults { bus, falloff, priority, send, spatial: true };
    match *s {
        Sound::Engine { .. } => d(Bus::Sfx, Falloff::VEHICLE, 120, 0.12),
        Sound::Tyre { .. } => d(Bus::Sfx, Falloff { reference: 4.0, max_distance: 120.0, rolloff: 1.2 }, 90, 0.08),
        Sound::Wind { .. } => d(Bus::Sfx, Falloff::SMALL, 60, 0.0),
        Sound::Horn { .. } => d(Bus::Sfx, Falloff::VEHICLE, 130, 0.15),
        Sound::Siren { .. } => d(Bus::Sfx, Falloff { reference: 10.0, max_distance: 700.0, rolloff: 1.0 }, 140, 0.2),
        Sound::Weapon { place, distant, .. } => d(Bus::Sfx, Falloff::LOUD, 200, if distant { 0.45 } else { 0.1 + 0.15 * place_send(place) }),
        Sound::BulletImpact { .. } => d(Bus::Sfx, Falloff { reference: 3.0, max_distance: 90.0, rolloff: 1.2 }, 70, 0.15),
        Sound::Footstep { .. } => d(Bus::Sfx, Falloff::SMALL, 50, 0.12),
        Sound::Door { .. } => d(Bus::Sfx, Falloff { reference: 3.0, max_distance: 70.0, rolloff: 1.2 }, 60, 0.2),
        Sound::GlassBreak { .. } => d(Bus::Sfx, Falloff { reference: 4.0, max_distance: 160.0, rolloff: 1.1 }, 100, 0.25),
        Sound::MetalCrash { .. } => d(Bus::Sfx, Falloff::VEHICLE, 110, 0.2),
        Sound::Splash { .. } => d(Bus::Sfx, Falloff { reference: 3.0, max_distance: 100.0, rolloff: 1.2 }, 70, 0.1),
        Sound::Thunder { .. } => d(Bus::Ambience, Falloff::HUGE, 180, 0.3),
        Sound::Ui(_) => Defaults { bus: Bus::Ui, falloff: Falloff::SMALL, priority: 250, send: 0.0, spatial: false },
        Sound::Sample { .. } => d(Bus::Sfx, Falloff::VEHICLE, 100, 0.1),
    }
}

fn place_send(p: Place) -> f32 {
    match p {
        Place::Outdoor => 1.0,
        Place::Street => 2.0,
        Place::Interior => 2.4,
    }
}

struct Spat {
    gain: f32,
    pan: f32,
    cutoff: f32,
    send: f32,
    pitch: f32,
}

pub struct Mixer {
    rate: f32,
    rx: Consumer<Command>,
    voices: Vec<Voice>,
    listener: Listener,
    right: Vec3,
    volumes: Volumes,
    bus_gain: [f32; BUS_COUNT],
    master_gain: f32,
    reverb: Reverb,
    ambience: Ambience,
    limiter: Limiter,
    bus_l: [[f32; BLOCK]; BUS_COUNT],
    bus_r: [[f32; BLOCK]; BUS_COUNT],
    send: [f32; BLOCK],
    wet_l: [f32; BLOCK],
    wet_r: [f32; BLOCK],
    src_l: [f32; BLOCK],
    src_r: [f32; BLOCK],
    rendered: usize,
}

impl Mixer {
    pub fn new(rate: u32, rx: Consumer<Command>) -> Mixer {
        let rate = rate.clamp(8000, 96000) as f32;
        let mut voices = Vec::with_capacity(POOL);
        for _ in 0..POOL {
            voices.push(Voice::free());
        }
        let listener = Listener::default();
        let volumes = Volumes::default();
        let mut m = Mixer {
            rate,
            rx,
            voices,
            right: Vec3 { x: 1.0, y: 0.0, z: 0.0 },
            listener,
            volumes,
            bus_gain: [0.0; BUS_COUNT],
            master_gain: 0.0,
            reverb: Reverb::new(rate),
            ambience: Ambience::new(rate, 0x5eed),
            limiter: Limiter::new(rate),
            bus_l: [[0.0; BLOCK]; BUS_COUNT],
            bus_r: [[0.0; BLOCK]; BUS_COUNT],
            send: [0.0; BLOCK],
            wet_l: [0.0; BLOCK],
            wet_r: [0.0; BLOCK],
            src_l: [0.0; BLOCK],
            src_r: [0.0; BLOCK],
            rendered: 0,
        };
        m.bus_gain = m.bus_targets();
        m.master_gain = m.volumes.master;
        m
    }

    pub fn rate(&self) -> u32 {
        self.rate as u32
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.id != 0).count()
    }

    pub fn rendered_voices(&self) -> usize {
        self.rendered
    }

    fn bus_targets(&self) -> [f32; BUS_COUNT] {
        let v = self.volumes;
        let mut t = [0.0; BUS_COUNT];
        for (bus, g) in [(Bus::Sfx, v.sfx), (Bus::Music, v.music), (Bus::Ambience, v.sfx), (Bus::Ui, v.sfx), (Bus::Dialogue, v.dialogue)] {
            put(&mut t, bus.index(), g.clamp(0.0, 1.0));
        }
        t
    }

    fn apply(&mut self, c: Command) {
        match c {
            Command::Play { id, sound, sample, params } => self.play(id, &sound, sample, &params),
            Command::Stop { id, fade } => {
                let rate = self.rate;
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id.0) {
                    if fade <= 0.0 {
                        v.id = 0;
                        v.source = Source::Free;
                    } else {
                        v.fade_rate = 1.0 / (fade * rate);
                    }
                }
            }
            Command::Update { id, spatial } => {
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id.0) {
                    v.pos = spatial.pos;
                    v.vel = spatial.vel;
                    v.gain = spatial.gain.max(0.0);
                    v.pitch = spatial.pitch.clamp(0.25, 4.0);
                    v.occlusion = clamp01(spatial.occlusion);
                }
            }
            Command::Control { id, ctl } => {
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id.0) {
                    v.ctl = ctl;
                }
            }
            Command::Trigger { id, bits } => {
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id.0) {
                    v.pending |= bits;
                }
            }
            Command::Listener(l) => {
                self.right = l.forward.cross(l.up).normalize_or(Vec3 { x: 1.0, y: 0.0, z: 0.0 });
                self.listener = l;
            }
            Command::Volumes(v) => self.volumes = v,
            Command::Zone(z) => self.reverb.set_zone(z),
            Command::Ambience(m) => self.ambience.set_mix(m),
        }
    }

    fn play(&mut self, id: VoiceId, sound: &Sound, sample: Option<Arc<Sample>>, p: &Params3D) {
        let def = defaults(sound);
        let source = Source::build(sound, sample, self.rate);
        if matches!(source, Source::Free) {
            return;
        }
        let priority = p.priority.unwrap_or(def.priority);
        let slot = match self.voices.iter().position(|v| v.id == 0) {
            Some(i) => i,
            None => {
                let mut best: Option<(usize, u8, f32)> = None;
                for (i, v) in self.voices.iter().enumerate() {
                    let better = match best {
                        None => true,
                        Some((_, bp, bk)) => (v.priority, v.key) < (bp, bk),
                    };
                    if better {
                        best = Some((i, v.priority, v.key));
                    }
                }
                match best {
                    Some((i, bp, _)) if bp <= priority => i,
                    _ => return,
                }
            }
        };
        let rate = self.rate;
        if let Some(v) = self.voices.get_mut(slot) {
            *v = Voice::free();
            v.id = id.0;
            v.stereo = source.stereo();
            v.life = source.life(rate);
            v.source = source;
            v.bus = p.bus.unwrap_or(def.bus).index();
            v.priority = priority;
            v.falloff = p.falloff.unwrap_or(def.falloff);
            v.send = p.reverb_send.unwrap_or(def.send);
            v.spatial = p.spatial && def.spatial;
            v.pan2d = p.pan.clamp(-1.0, 1.0);
            v.pos = p.pos;
            v.vel = p.vel;
            v.gain = p.gain.max(0.0);
            v.pitch = p.pitch.clamp(0.25, 4.0);
            v.occlusion = clamp01(p.occlusion);
            v.key = f32::MAX;
        }
    }

    fn spatialise(&self, v: &Voice) -> Spat {
        if !v.spatial {
            return Spat { gain: v.gain, pan: v.pan2d, cutoff: 20000.0, send: v.send * v.gain, pitch: v.pitch };
        }
        let l = &self.listener;
        let rel = v.pos - l.pos;
        let dist = rel.length().max(0.01);
        let dir = rel / dist;
        let x = rel.dot(self.right);
        let fwd = rel.dot(l.forward);
        let horiz = (x * x + fwd * fwd).sqrt().max(1e-3);
        let near = smoothstep(0.1, 1.5, horiz);
        let pan = x / horiz * near;
        let behind = clamp01(-fwd / horiz) * smoothstep(0.3, 2.0, horiz);
        let f = v.falloff;
        let mut gd = (f.reference / dist.max(f.reference)).powf(f.rolloff);
        let edge = f.max_distance * 0.8;
        if dist > edge {
            gd *= clamp01(1.0 - (dist - edge) / (f.max_distance - edge).max(1.0));
        }
        let occ = v.occlusion;
        let gain = v.gain * gd * (1.0 - 0.55 * occ) * (1.0 - 0.18 * behind);
        let air = 19000.0 / (1.0 + dist * 0.02);
        let cutoff = air * (1.0 - 0.65 * behind) * (1.0 - 0.93 * occ);
        let vl = l.vel.dot(dir);
        let vs = v.vel.dot(dir);
        let doppler = ((SPEED_OF_SOUND + vl) / (SPEED_OF_SOUND + vs).max(50.0)).clamp(0.7, 1.5);
        let send = v.send * v.gain * gd.sqrt() * (1.0 - 0.3 * occ);
        Spat { gain, pan, cutoff, send, pitch: v.pitch * doppler }
    }

    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let ch = channels.max(1);
        let total = out.len() / ch;
        let mut done = 0;
        while done < total {
            let n = (total - done).min(BLOCK);
            while let Some(c) = self.rx.pop() {
                self.apply(c);
            }
            self.block(n);
            for i in 0..n {
                let l = at(&self.bus_l[0], i);
                let r = at(&self.bus_r[0], i);
                let base = (done + i) * ch;
                if let Some(frame) = out.get_mut(base..base + ch) {
                    if ch == 1 {
                        if let Some(o) = frame.first_mut() {
                            *o = 0.5 * (l + r);
                        }
                    } else {
                        frame.fill(0.0);
                        if let Some(o) = frame.get_mut(0) {
                            *o = l;
                        }
                        if let Some(o) = frame.get_mut(1) {
                            *o = r;
                        }
                    }
                }
            }
            done += n;
        }
    }

    fn block(&mut self, n: usize) {
        let sr = self.rate;
        let dt = n as f32 / sr;
        for b in 0..BUS_COUNT {
            if let (Some(l), Some(r)) = (self.bus_l.get_mut(b), self.bus_r.get_mut(b)) {
                l.fill(0.0);
                r.fill(0.0);
            }
        }
        self.send.fill(0.0);

        let mut keys = [0.0f32; POOL];
        let mut audible = 0;
        for i in 0..self.voices.len() {
            let spat = match self.voices.get(i) {
                Some(v) if v.id != 0 => self.spatialise(v),
                _ => continue,
            };
            if let (Some(v), Some(k)) = (self.voices.get_mut(i), keys.get_mut(i)) {
                v.fade = (v.fade - v.fade_rate * n as f32).max(-1.0);
                v.key = spat.gain * v.fade.max(0.0) * (1.0 + f32::from(v.priority) / 64.0);
                *k = if v.key > 0.0015 { v.key } else { 0.0 };
                if *k > 0.0 {
                    audible += 1;
                }
            }
        }
        let mut threshold = 0.0;
        if audible > RENDER_BUDGET {
            let mut sorted = keys;
            sorted.sort_unstable_by(|a, b| b.total_cmp(a));
            threshold = at(&sorted, RENDER_BUDGET);
        }

        let mut rendered = 0;
        for i in 0..self.voices.len() {
            let (live, key) = match (self.voices.get(i), keys.get(i)) {
                (Some(v), Some(k)) if v.id != 0 => (v.fade > 0.0, *k),
                _ => continue,
            };
            if !live {
                if let Some(v) = self.voices.get_mut(i) {
                    v.id = 0;
                    v.source = Source::Free;
                }
                continue;
            }
            if key <= threshold || key <= 0.0 {
                if let Some(v) = self.voices.get_mut(i) {
                    v.fresh = true;
                    v.life -= dt;
                    if v.life <= 0.0 {
                        v.id = 0;
                        v.source = Source::Free;
                    }
                }
                continue;
            }
            let spat = match self.voices.get(i) {
                Some(v) => self.spatialise(v),
                None => continue,
            };
            rendered += 1;
            self.render_voice(i, n, &spat);
        }
        self.rendered = rendered;

        if self.ambience.audible() {
            if let (Some(l), Some(r)) = (self.src_l.get_mut(..n), self.src_r.get_mut(..n)) {
                self.ambience.render(l, r);
            }
            let bus = Bus::Ambience.index();
            if let (Some(bl), Some(br)) = (self.bus_l.get_mut(bus), self.bus_r.get_mut(bus)) {
                for (((o1, o2), a), b) in bl.iter_mut().zip(br.iter_mut()).zip(self.src_l.iter()).zip(self.src_r.iter()).take(n) {
                    *o1 += a;
                    *o2 += b;
                }
            }
        }

        let targets = self.bus_targets();
        let mut mix_l = [0.0f32; BLOCK];
        let mut mix_r = [0.0f32; BLOCK];
        for b in 0..BUS_COUNT {
            let cur = at(&self.bus_gain, b);
            let tgt = at(&targets, b);
            let step = (tgt - cur) / n as f32;
            if let (Some(bl), Some(br)) = (self.bus_l.get(b), self.bus_r.get(b)) {
                for (k, ((ml, mr), (l, r))) in mix_l.iter_mut().zip(mix_r.iter_mut()).zip(bl.iter().zip(br.iter())).take(n).enumerate() {
                    let g = cur + step * (k + 1) as f32;
                    *ml += l * g;
                    *mr += r * g;
                }
            }
            put(&mut self.bus_gain, b, tgt);
        }
        self.wet_l.fill(0.0);
        self.wet_r.fill(0.0);
        if let (Some(s), Some(wl), Some(wr)) = (self.send.get(..n), self.wet_l.get_mut(..n), self.wet_r.get_mut(..n)) {
            self.reverb.process(s, wl, wr);
        }
        let mg_target = self.volumes.master.clamp(0.0, 1.0);
        let mg_step = (mg_target - self.master_gain) / n as f32;
        let mut mg = self.master_gain;
        for k in 0..n {
            mg += mg_step;
            let l = (at(&mix_l, k) + at(&self.wet_l, k)) * mg;
            let r = (at(&mix_r, k) + at(&self.wet_r, k)) * mg;
            let (l, r) = self.limiter.tick(l, r);
            put(&mut self.bus_l[0], k, l);
            put(&mut self.bus_r[0], k, r);
        }
        self.master_gain = mg_target;
    }

    fn render_voice(&mut self, i: usize, n: usize, spat: &Spat) {
        let sr = self.rate;
        let Some(v) = self.voices.get_mut(i) else { return };
        let ctx = Ctx { rate: sr, pitch: 1.0, ctl: v.ctl, triggers: v.pending };
        v.pending = 0;
        let k = 1.0 - (-(n as f32) / (0.04 * sr)).exp();
        v.doppler += (spat.pitch - v.doppler) * if v.fresh { 1.0 } else { k };
        let ctx = Ctx { pitch: v.doppler, ..ctx };
        let (Some(l), Some(r)) = (self.src_l.get_mut(..n), self.src_r.get_mut(..n)) else { return };
        l.fill(0.0);
        r.fill(0.0);
        let alive = v.source.render(&ctx, l, r);
        let stereo2d = v.stereo && !v.spatial;
        let fade = v.fade.clamp(0.0, 1.0);
        let (gl, gr) = if stereo2d {
            (spat.gain * fade, spat.gain * fade)
        } else {
            let a = (spat.pan + 1.0) * std::f32::consts::FRAC_PI_4;
            (a.cos() * spat.gain * fade, a.sin() * spat.gain * fade)
        };
        let gs = spat.send * fade;
        let target = [gl, gr, gs];
        let start = if v.fresh { [0.0; 3] } else { v.gains };
        v.fresh = false;
        let filt = spat.cutoff < sr * 0.4;
        let a = coef(spat.cutoff, sr);
        let inv = 1.0 / n as f32;
        let bus = v.bus;
        let (Some(bl), Some(br)) = (self.bus_l.get_mut(bus), self.bus_r.get_mut(bus)) else { return };
        let [l1, l2, l3, l4] = &mut v.lp;
        for (idx, (((xl, xr), (ol, or)), s)) in l.iter().zip(r.iter()).zip(bl.iter_mut().zip(br.iter_mut())).zip(self.send.iter_mut()).enumerate() {
            let t = (idx + 1) as f32 * inv;
            let g0 = start[0] + (target[0] - start[0]) * t;
            let g1 = start[1] + (target[1] - start[1]) * t;
            let g2 = start[2] + (target[2] - start[2]) * t;
            let (mut yl, mut yr) = if stereo2d { (*xl, *xr) } else if v.stereo { (0.5 * (xl + xr), 0.5 * (xl + xr)) } else { (*xl, *xl) };
            if filt {
                *l1 += a * (yl - *l1);
                *l2 += a * (*l1 - *l2);
                yl = *l2;
                if stereo2d {
                    *l3 += a * (yr - *l3);
                    *l4 += a * (*l3 - *l4);
                    yr = *l4;
                } else {
                    yr = yl;
                }
            }
            *ol += yl * g0;
            *or += yr * g1;
            *s += 0.5 * (yl + yr) * g2;
        }
        v.gains = target;
        if !alive {
            v.id = 0;
            v.source = Source::Free;
        }
    }
}
