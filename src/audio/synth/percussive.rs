use crate::audio::dsp::{Biquad, Mode, Noise, coef, decay_per_sample, flush};
use crate::audio::types::*;
use std::f32::consts::TAU;

const MAX_HITS: usize = 64;
const LAYERS: usize = 4;
const MODES: usize = 12;
const CHIRPS: usize = 6;
pub const ALL_GROUPS: u8 = 255;
const L_ALL: u8 = 0b1111;
const THUMP_A: u8 = 0x10;

#[derive(Clone, Copy)]
enum Filter {
    Low,
    High,
    Band,
}

#[derive(Clone, Copy, Default)]
struct Hit {
    at: u32,
    amp: f32,
    group: u8,
    layers: u8,
    chirp: f32,
}

#[derive(Clone, Copy, Default)]
struct Layer {
    filt: Biquad,
    env: f32,
    sm: f32,
    decay: f32,
    attack: f32,
    gain: f32,
}

#[derive(Clone, Copy, Default)]
struct Thump {
    phase: f32,
    f: f32,
    f_end: f32,
    fk: f32,
    amp: f32,
    decay: f32,
    gain: f32,
    f_start: f32,
}

#[derive(Clone, Copy, Default)]
struct Chirp {
    phase: f32,
    f: f32,
    rise: f32,
    amp: f32,
    decay: f32,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    mode: Mode,
    group: u8,
}

pub struct Percussive {
    rate: f32,
    rng: Noise,
    t: u32,
    len: u32,
    hits: [Hit; MAX_HITS],
    nhits: usize,
    next: usize,
    layers: [Layer; LAYERS],
    nl: usize,
    modes: [Slot; MODES],
    nm: usize,
    thump: Thump,
    chirps: [Chirp; CHIRPS],
    master: f32,
}

impl Percussive {
    fn empty(rate: f32, seed: u32, secs: f32, master: f32) -> Percussive {
        Percussive {
            rate,
            rng: Noise::new(seed),
            t: 0,
            len: (secs * rate) as u32,
            hits: [Hit::default(); MAX_HITS],
            nhits: 0,
            next: 0,
            layers: [Layer::default(); LAYERS],
            nl: 0,
            modes: [Slot::default(); MODES],
            nm: 0,
            thump: Thump::default(),
            chirps: [Chirp::default(); CHIRPS],
            master,
        }
    }

    fn layer(&mut self, kind: Filter, fc: f32, q: f32, t60: f32, attack: f32, gain: f32) {
        let f = match kind {
            Filter::Low => Biquad::lowpass(fc, q, self.rate),
            Filter::High => Biquad::highpass(fc, q, self.rate),
            Filter::Band => Biquad::bandpass(fc, q, self.rate),
        };
        if let Some(l) = self.layers.get_mut(self.nl) {
            *l = Layer { filt: f, env: 0.0, sm: 0.0, decay: decay_per_sample(t60, self.rate), attack: coef(1.0 / (attack.max(0.0002) * std::f32::consts::TAU), self.rate), gain };
            self.nl += 1;
        }
    }

    fn mode(&mut self, group: u8, freq: f32, t60: f32, gain: f32) {
        let f = freq * self.rng.range(0.96, 1.05);
        if let Some(s) = self.modes.get_mut(self.nm) {
            *s = Slot { mode: Mode::new(f, t60 * self.rng.range(0.85, 1.15), gain, self.rate), group };
            self.nm += 1;
        }
    }

    fn thump(&mut self, f0: f32, f1: f32, glide: f32, t60: f32, gain: f32) {
        self.thump = Thump { phase: 0.0, f: f0, f_end: f1, fk: coef(1.0 / (glide * TAU), self.rate), amp: 0.0, decay: decay_per_sample(t60, self.rate), gain, f_start: f0 };
    }

    fn hit(&mut self, at: f32, amp: f32, group: u8, layers: u8, chirp: f32) {
        if let Some(h) = self.hits.get_mut(self.nhits) {
            *h = Hit { at: (at.max(0.0) * self.rate) as u32, amp, group, layers, chirp };
            self.nhits += 1;
        }
    }

    fn finish(mut self) -> Percussive {
        if let Some(h) = self.hits.get_mut(..self.nhits) {
            h.sort_unstable_by_key(|x| x.at);
        }
        self
    }

    fn fire(&mut self, h: Hit) {
        for (i, l) in self.layers.iter_mut().take(self.nl).enumerate() {
            if h.layers & (1 << i) != 0 {
                l.env += h.amp * l.gain;
            }
        }
        for s in self.modes.iter_mut().take(self.nm) {
            if h.group == ALL_GROUPS || h.group == s.group {
                s.mode.excite(h.amp);
            }
        }
        if h.layers & THUMP_A != 0 {
            self.thump.amp += h.amp;
            self.thump.f = self.thump.f_start;
        }
        if h.chirp != 0.0 {
            let (f, rise) = if h.chirp > 0.0 { (h.chirp, 9.0) } else { (-h.chirp, -7.0) };
            let t60 = if h.chirp > 0.0 { 0.07 } else { 0.22 };
            let decay = decay_per_sample(t60, self.rate);
            if let Some(c) = self.chirps.iter_mut().find(|c| c.amp < 1e-3) {
                *c = Chirp { phase: 0.0, f, rise, amp: h.amp, decay };
            }
        }
    }

    pub fn seconds(&self, rate: f32) -> f32 {
        self.len as f32 / rate
    }

    pub fn render(&mut self, out: &mut [f32]) -> bool {
        for o in out.iter_mut() {
            while let Some(h) = self.hits.get(self.next).copied().filter(|h| self.next < self.nhits && h.at <= self.t) {
                self.fire(h);
                self.next += 1;
            }
            let n = self.rng.white();
            let mut s = 0.0;
            for l in self.layers.iter_mut().take(self.nl) {
                l.sm += (l.env - l.sm) * l.attack;
                l.env = flush(l.env * l.decay);
                s += l.filt.tick(n * l.sm);
            }
            for m in self.modes.iter_mut().take(self.nm) {
                s += m.mode.tick();
            }
            let th = &mut self.thump;
            if th.amp > 1e-4 {
                th.f += (th.f_end - th.f) * th.fk;
                th.phase = (th.phase + th.f / self.rate).fract();
                s += (th.phase * TAU).sin() * th.amp * th.gain;
                th.amp = flush(th.amp * th.decay);
            }
            for c in &mut self.chirps {
                if c.amp > 1e-4 {
                    c.f *= 1.0 + c.rise / self.rate;
                    c.phase = (c.phase + c.f / self.rate).fract();
                    s += (c.phase * TAU).sin() * c.amp;
                    c.amp = flush(c.amp * c.decay);
                }
            }
            *o = s * self.master;
            self.t += 1;
        }
        self.t < self.len
    }
}

fn metal_modes(p: &mut Percussive, group: u8, base: f32, gain: f32, t60: f32) {
    for (i, ratio) in [1.0, 2.32, 4.1, 6.3, 8.7].into_iter().enumerate() {
        p.mode(group, base * ratio, t60 / (1.0 + i as f32 * 0.6), gain / (1.0 + i as f32 * 0.5));
    }
}

pub fn weapon(rate: f32, weapon: Weapon, place: Place, distant: bool, seed: u32) -> Percussive {
    let mut p = Percussive::empty(rate, seed, if distant { 4.0 } else { 3.0 }, 1.25);
    let rifle = weapon == Weapon::Rifle;
    let tail_t60 = match place {
        Place::Outdoor => 0.3,
        Place::Street => 0.6,
        Place::Interior => 0.3,
    } * if distant { 2.0 } else { 1.0 };
    let v = p.rng.range(0.92, 1.08);
    if distant {
        p.layer(Filter::Low, 1500.0, 0.7, 0.04, 0.0015, 0.12);
        p.layer(Filter::Band, if rifle { 220.0 } else { 300.0 }, 0.7, 0.18, 0.006, 1.0);
        p.layer(Filter::Low, 520.0, 0.6, tail_t60, 0.04, 0.6);
        p.thump(if rifle { 90.0 } else { 120.0 }, 38.0, 0.05, 0.3, 1.2);
    } else if rifle {
        p.layer(Filter::High, 1100.0 * v, 0.7, 0.022, 0.0001, 1.3);
        p.layer(Filter::Band, 420.0, 0.7, 0.09, 0.0006, 1.0);
        p.layer(Filter::Low, 1000.0, 0.6, tail_t60, 0.004, 0.4);
        p.layer(Filter::Band, 3200.0, 1.0, 0.012, 0.0001, 0.5);
        p.thump(115.0, 38.0, 0.03, 0.16, 0.9);
    } else {
        p.layer(Filter::High, 1800.0 * v, 0.7, 0.014, 0.0001, 1.1);
        p.layer(Filter::Band, 650.0, 0.7, 0.06, 0.0004, 0.9);
        p.layer(Filter::Low, 1200.0, 0.6, tail_t60, 0.003, 0.32);
        p.layer(Filter::Band, 3800.0, 1.0, 0.008, 0.0001, 0.4);
        p.thump(150.0, 55.0, 0.025, 0.09, 0.8);
    }
    let crack_gain = if place == Place::Interior { 1.25 } else { 1.0 };
    p.hit(0.0, crack_gain * v, 0, L_ALL | THUMP_A, 0.0);
    if !distant {
        metal_modes(&mut p, 1, if rifle { 1500.0 } else { 2300.0 }, 0.6, if rifle { 0.07 } else { 0.05 });
        p.hit(if rifle { 0.075 } else { 0.05 }, 0.11, 1, 0, 0.0);
        p.hit(if rifle { 0.19 } else { 0.14 }, 0.05, 1, 0, 0.0);
    }
    let echoes = match place {
        Place::Outdoor => 2,
        Place::Street => 6,
        Place::Interior => 3,
    };
    let mut at = 0.05;
    let mut amp = if distant { 0.5 } else { 0.28 };
    for _ in 0..echoes {
        at += p.rng.range(0.04, if place == Place::Street { 0.16 } else { 0.08 });
        amp *= p.rng.range(0.6, 0.85);
        p.hit(at, amp, 200, 0b0110, 0.0);
    }
    p.finish()
}

pub fn bullet_impact(rate: f32, surface: Surface, seed: u32) -> Percussive {
    let mut p = Percussive::empty(rate, seed, 1.2, 0.75);
    let v = p.rng.range(0.85, 1.1);
    match surface {
        Surface::Asphalt | Surface::Cobble | Surface::Stone => {
            p.layer(Filter::High, 3000.0, 0.7, 0.01, 0.0001, 0.7);
            p.layer(Filter::Band, 1200.0, 0.7, 0.04, 0.0003, 0.5);
            p.mode(0, 2800.0, 0.06, 0.4);
            p.mode(0, 1500.0, 0.08, 0.3);
            p.hit(0.0, v, 0, L_ALL, 0.0);
            if p.rng.chance(0.6) {
                let f = p.rng.range(2500.0, 4200.0);
                p.hit(0.004, 0.22, 0, 0, -f);
            }
        }
        Surface::Metal => {
            p.layer(Filter::High, 3500.0, 0.7, 0.006, 0.0001, 0.8);
            metal_modes(&mut p, 0, 900.0 * v, 0.7, 0.3);
            p.hit(0.0, v, 0, L_ALL, 0.0);
            let f = p.rng.range(3500.0, 5500.0);
            p.hit(0.006, 0.3, 0, 0, -f);
        }
        Surface::Wood => {
            p.layer(Filter::Band, 800.0, 0.7, 0.03, 0.0003, 0.8);
            p.layer(Filter::High, 4000.0, 0.7, 0.01, 0.0001, 0.3);
            p.mode(0, 300.0, 0.09, 0.7);
            p.mode(0, 700.0, 0.06, 0.5);
            p.hit(0.0, v, 0, L_ALL, 0.0);
        }
        Surface::Grass | Surface::Gravel => {
            p.layer(Filter::Low, 420.0, 0.7, 0.07, 0.001, 0.9);
            p.layer(Filter::Band, if surface == Surface::Gravel { 3000.0 } else { 2200.0 }, 0.8, 0.02, 0.0005, 0.35);
            p.thump(130.0, 60.0, 0.03, 0.06, 0.5);
            p.hit(0.0, v, 0, L_ALL | THUMP_A, 0.0);
            if surface == Surface::Gravel {
                for _ in 0..8 {
                    let at = p.rng.range(0.01, 0.15);
                    let a = p.rng.range(0.1, 0.35);
                    p.hit(at, a, 0, 0b0010, 0.0);
                }
            }
        }
    }
    p.finish()
}

pub fn footstep(rate: f32, surface: Surface, gait: Gait, seed: u32) -> Percussive {
    let mut p = Percussive::empty(rate, seed, 0.7, 0.55);
    let (amp, toe_at, toe_amp) = match gait {
        Gait::Sneak => (0.4, 0.13, 0.55),
        Gait::Walk => (0.7, 0.085, 0.6),
        Gait::Run => (1.0, 0.05, 0.9),
    };
    let amp = amp * p.rng.range(0.85, 1.1);
    let toe_at = toe_at * p.rng.range(0.9, 1.1);
    match surface {
        Surface::Asphalt => {
            p.layer(Filter::Low, 1500.0, 0.7, 0.03, 0.001, 1.0);
            p.layer(Filter::Band, 3000.0, 0.8, 0.01, 0.0004, 0.25);
            p.mode(0, 90.0, 0.07, 0.5);
        }
        Surface::Cobble | Surface::Stone => {
            p.layer(Filter::Band, 2500.0, 0.8, 0.012, 0.0003, 0.6);
            p.layer(Filter::High, 4000.0, 0.7, 0.005, 0.0001, 0.45);
            let s = if surface == Surface::Cobble { 0.75 } else { 1.0 };
            p.mode(0, 220.0 * s, 0.08, 0.6);
            p.mode(0, 540.0 * s, 0.05, 0.4);
            p.mode(0, 1250.0 * s, 0.04, 0.3);
        }
        Surface::Wood => {
            p.layer(Filter::Low, 900.0, 0.7, 0.02, 0.0005, 0.5);
            p.layer(Filter::High, 3500.0, 0.7, 0.006, 0.0002, 0.2);
            for (f, t, g) in [(140.0, 0.25, 0.8), (260.0, 0.18, 0.6), (410.0, 0.12, 0.45), (720.0, 0.07, 0.3)] {
                p.mode(0, f, t, g);
            }
        }
        Surface::Grass => {
            p.layer(Filter::Band, 2200.0, 0.5, 0.07, 0.008, 1.2);
            p.layer(Filter::Low, 300.0, 0.7, 0.04, 0.004, 0.9);
        }
        Surface::Gravel => {
            p.layer(Filter::Band, 3200.0, 0.8, 0.005, 0.0003, 1.2);
            p.layer(Filter::High, 6000.0, 0.7, 0.003, 0.0001, 0.9);
            p.layer(Filter::Low, 600.0, 0.7, 0.03, 0.001, 1.1);
        }
        Surface::Metal => {
            p.layer(Filter::High, 3000.0, 0.7, 0.006, 0.0002, 0.35);
            p.layer(Filter::Low, 700.0, 0.7, 0.03, 0.001, 0.4);
            metal_modes(&mut p, 0, 280.0, 0.5, 0.4);
        }
    }
    let grain_layers = if surface == Surface::Gravel { 0b0111 } else { L_ALL };
    p.hit(0.0, amp, 0, grain_layers, 0.0);
    p.hit(toe_at, amp * toe_amp, 0, grain_layers, 0.0);
    if surface == Surface::Gravel {
        let n = if gait == Gait::Run { 10 } else { 16 };
        for _ in 0..n {
            let at = p.rng.range(0.0, toe_at + 0.07);
            let a = amp * p.rng.range(0.1, 0.45);
            p.hit(at, a, 0, 0b0011, 0.0);
        }
    }
    p.finish()
}

pub fn door(rate: f32, kind: DoorKind, seed: u32) -> Percussive {
    let mut p = Percussive::empty(rate, seed, 1.1, 0.6);
    let v = p.rng.range(0.9, 1.1);
    match kind {
        DoorKind::Open => {
            p.layer(Filter::High, 2500.0, 0.7, 0.01, 0.0002, 0.6);
            p.layer(Filter::Band, 700.0, 6.0, 0.25, 0.08, 0.25);
            p.mode(0, 1900.0, 0.04, 0.6);
            p.mode(0, 3100.0, 0.03, 0.4);
            p.mode(1, 160.0, 0.09, 0.7);
            p.hit(0.0, 0.6 * v, 0, 0b0001, 0.0);
            p.hit(0.06, 0.7, 255, 0b0010, 0.0);
            p.hit(0.32, 0.22 * v, 1, 0b0100, 0.0);
        }
        DoorKind::Close => {
            p.layer(Filter::Low, 500.0, 0.7, 0.08, 0.001, 0.8);
            p.layer(Filter::High, 2500.0, 0.7, 0.008, 0.0002, 0.5);
            for (f, t, g) in [(95.0, 0.14, 0.9), (170.0, 0.1, 0.6), (260.0, 0.08, 0.4)] {
                p.mode(0, f, t, g);
            }
            p.mode(1, 1900.0, 0.04, 0.5);
            p.mode(1, 3100.0, 0.03, 0.35);
            p.hit(0.0, v, 0, 0b0001, 0.0);
            p.hit(0.028, 0.5, 1, 0b0010, 0.0);
        }
        DoorKind::CarSlam => {
            p.layer(Filter::Low, 450.0, 0.7, 0.1, 0.001, 0.9);
            p.layer(Filter::Band, 600.0, 0.5, 0.12, 0.003, 0.35);
            p.layer(Filter::High, 2500.0, 0.7, 0.01, 0.0002, 0.5);
            for (f, t, g) in [(85.0, 0.18, 0.9), (140.0, 0.15, 0.7), (230.0, 0.12, 0.5)] {
                p.mode(0, f, t, g);
            }
            for (f, t, g) in [(700.0, 0.25, 0.3), (1250.0, 0.2, 0.25), (2100.0, 0.16, 0.2)] {
                p.mode(1, f, t, g);
            }
            p.mode(2, 1900.0, 0.03, 0.5);
            p.mode(2, 3300.0, 0.02, 0.35);
            p.hit(0.0, v, 0, 0b0011, 0.0);
            p.hit(0.0, 0.6, 1, 0, 0.0);
            p.hit(0.025, 0.5, 2, 0b0100, 0.0);
            p.hit(0.12 * v, 0.22, 0, 0b0001, 0.0);
        }
    }
    p.finish()
}

pub fn glass_break(rate: f32, seed: u32) -> Percussive {
    let mut p = Percussive::empty(rate, seed, 1.9, 0.45);
    p.layer(Filter::High, 2500.0, 0.7, 0.03, 0.0001, 1.0);
    p.layer(Filter::Band, 5500.0, 2.0, 0.012, 0.0002, 0.35);
    for g in 0..8u8 {
        let f = p.rng.range(2000.0, 9000.0);
        let t = p.rng.range(0.15, 0.5);
        p.mode(g, f, t, 0.5);
    }
    p.hit(0.0, 1.0, 255, 0b0001, 0.0);
    let mut at = 0.015;
    for i in 0..30 {
        at += p.rng.range(0.005, 0.05) * (1.0 + i as f32 * 0.12);
        let g = (p.rng.unit() * 8.0) as u8;
        let a = 0.7 * (-at * 1.8).exp() * p.rng.range(0.5, 1.0);
        p.hit(at, a, g, 0b0010, 0.0);
    }
    p.finish()
}

pub fn metal_crash(rate: f32, energy: f32, seed: u32) -> Percussive {
    let e = energy.clamp(0.0, 1.0);
    let mut p = Percussive::empty(rate, seed, 1.6, 0.25 + 0.3 * e);
    p.layer(Filter::Low, 300.0, 0.7, 0.15, 0.001, 0.8);
    p.layer(Filter::Band, 2500.0, 1.0, 0.05, 0.001, 0.4);
    for (g, (f, t)) in [(180.0, 0.6), (420.0, 0.55), (780.0, 0.45), (1330.0, 0.35), (2100.0, 0.3), (3300.0, 0.2)].into_iter().enumerate() {
        p.mode(g as u8, f, t, 0.5);
    }
    p.thump(90.0, 40.0, 0.03, 0.12, 0.9 * e);
    p.hit(0.0, 0.5 + 0.5 * e, 255, L_ALL | THUMP_A, 0.0);
    let n = 2 + (e * 9.0) as usize;
    let span = 0.25 + e * 0.6;
    for _ in 0..n {
        let at = p.rng.range(0.02, span);
        let g = (p.rng.unit() * 6.0) as u8;
        let a = p.rng.range(0.2, 0.7) * (0.4 + 0.6 * e);
        p.hit(at, a, g, 0b0011, 0.0);
    }
    p.finish()
}

pub fn splash(rate: f32, energy: f32, seed: u32) -> Percussive {
    let e = energy.clamp(0.0, 1.0);
    let mut p = Percussive::empty(rate, seed, 1.2, 0.3 + 0.4 * e);
    p.layer(Filter::Band, 1500.0, 0.6, 0.25, 0.012, 1.0);
    p.layer(Filter::Low, 400.0, 0.7, 0.3, 0.01, 0.6);
    p.thump(110.0, 50.0, 0.05, 0.12, 0.5 * e);
    p.hit(0.0, 0.4 + 0.6 * e, 0, 0b0011 | THUMP_A, 0.0);
    for _ in 0..(2 + (e * 5.0) as usize) {
        let at = p.rng.range(0.02, 0.4);
        let f = p.rng.range(400.0, 1800.0);
        let a = p.rng.range(0.08, 0.22);
        p.hit(at, a, 0, 0, f);
    }
    p.finish()
}

pub fn thunder(rate: f32, distance_km: f32, seed: u32) -> Percussive {
    let d = distance_km.clamp(0.1, 12.0);
    let near = (-d * 0.8).exp();
    let mut p = Percussive::empty(rate, seed, 6.0 + d * 0.8, 1.6);
    p.layer(Filter::Low, 90.0, 0.7, 2.5 + d * 0.5, 0.15 + 0.03 * d, 1.0);
    p.layer(Filter::Low, 220.0, 0.7, 1.2 + d * 0.2, 0.06 + 0.02 * d, 0.6);
    p.layer(Filter::High, 1500.0, 0.7, 0.2, 0.0005, 1.4 * near);
    p.hit(0.0, 0.8, 0, 0b0101, 0.0);
    for i in 0..(5 + (d * 0.5) as usize) {
        let at = p.rng.range(0.3, 1.5 + 0.8 * d);
        let a = p.rng.range(0.25, 0.8) / (1.0 + i as f32 * 0.25);
        p.hit(at, a, 0, 0b0011, 0.0);
    }
    p.finish()
}

pub fn ui(rate: f32, kind: UiSound, seed: u32) -> Percussive {
    let mut p = Percussive::empty(rate, seed, 0.6, 0.45);
    p.layer(Filter::High, 4000.0, 0.7, 0.004, 0.0002, 0.12);
    match kind {
        UiSound::Click => {
            p.mode(0, 2200.0, 0.03, 0.8);
            p.hit(0.0, 0.5, 0, 0b0001, 0.0);
        }
        UiSound::Confirm => {
            p.mode(0, 880.0, 0.25, 0.8);
            p.mode(0, 1760.0, 0.12, 0.2);
            p.mode(1, 1320.0, 0.32, 0.8);
            p.mode(1, 2640.0, 0.14, 0.2);
            p.hit(0.0, 0.5, 0, 0b0001, 0.0);
            p.hit(0.085, 0.5, 1, 0, 0.0);
        }
        UiSound::Back => {
            p.mode(0, 660.0, 0.2, 0.8);
            p.mode(1, 440.0, 0.25, 0.8);
            p.hit(0.0, 0.45, 0, 0b0001, 0.0);
            p.hit(0.07, 0.45, 1, 0, 0.0);
        }
    }
    p.finish()
}
