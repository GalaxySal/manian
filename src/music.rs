//! The score: instruments, written parts and the director that decides what plays.
use crate::math::*;
use std::sync::Arc;

const RATE: f32 = 48000.0;
pub type Clip = Arc<Vec<[i16; 2]>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Track {
    Theme,
    City,
    Country,
    Night,
    /// Two layers of one piece; the mixer keeps them in step.
    Tense,
    Action,
    Done,
    Failed,
    Count,
}
/// Tracks that loop under the game; the last two are played once.
pub const BEDS: usize = Track::Done as usize;

/// A stereo loop with a shared room; notes that run past the end wrap to the start.
pub struct Tape {
    dry: Vec<[f32; 2]>,
    wet: Vec<f32>,
    beat: f32,
    wrap: bool,
}
impl Tape {
    pub fn new(beats: f32, bpm: f32, wrap: bool) -> Self {
        let beat = 60.0 / bpm;
        let n = (beats * beat * RATE) as usize;
        Self { dry: vec![[0.0; 2]; n], wet: vec![0.0; n], beat, wrap }
    }
    /// Lays another recording of the same length over this one.
    pub fn merge(&mut self, o: &Self) {
        for (a, b) in self.dry.iter_mut().flatten().zip(o.dry.iter().flatten()) {
            *a += b;
        }
        for (a, b) in self.wet.iter_mut().zip(&o.wet) {
            *a += b;
        }
    }
    /// Mixes `len` seconds of a mono voice starting at a beat.
    fn lay(&mut self, at: f32, len: f32, pan: f32, wet: f32, mut f: impl FnMut(f32) -> f32) {
        let start = (at.max(0.0) * self.beat * RATE) as usize;
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI * 0.25;
        let (l, r) = (a.cos(), a.sin());
        let n = self.dry.len();
        for i in 0..(len * RATE) as usize {
            let mut k = start + i;
            if k >= n {
                if !self.wrap {
                    return;
                }
                k %= n;
            }
            let x = f(i as f32 / RATE);
            if let Some(o) = self.dry.get_mut(k) {
                o[0] += x * l;
                o[1] += x * r;
            }
            if let Some(o) = self.wet.get_mut(k) {
                *o += x * wet;
            }
        }
    }

    pub fn piano(&mut self, at: f32, beats: f32, note: f32, vel: f32) {
        let f = hz(note);
        let hold = beats * self.beat;
        let len = (hold + 0.5).min(6.0);
        let n = ((8500.0 / f) as usize).clamp(3, 14);
        let mut parts: Vec<(Osc, f32, f32)> = Vec::new();
        for k in 1..=n {
            let kf = k as f32;
            let stretch = (1.0 + 0.00035 * kf * kf).sqrt();
            let amp = (kf * PI * 0.13).sin().abs() * (-kf * lerp(0.5, 0.17, vel)).exp();
            let fade = 0.5 + kf * 0.3 + f / 700.0;
            for bend in [0.9997, 1.0004] {
                parts.push((Osc::new(f * kf * stretch * bend), amp * 0.5, fade));
            }
        }
        let mut thump = Grain::new(note as u32);
        let g = vel * 0.55;
        let mut damper = 1.0f32;
        self.lay(at, len, (note - 64.0) / 60.0, 0.32, move |t| {
            if t > hold {
                damper *= 0.99975;
            }
            let mut x = 0.0;
            for (o, a, d) in &mut parts {
                x += o.next() * *a;
                *a *= 1.0 - *d * (1.0 + 2.5 * (-t * 5.0).exp()) / RATE;
            }
            (x + thump.band(120.0, 1400.0) * (-t * 90.0).exp() * 0.35) * (t * 420.0).min(1.0) * damper * g
        });
    }

    /// Electric piano: a struck tine heard through a small amplifier that pulses.
    pub fn keys(&mut self, at: f32, beats: f32, note: f32, vel: f32) {
        let (f, hold) = (hz(note), beats * self.beat);
        let (mut p, mut q) = (0.0f32, 0.0f32);
        self.lay(at, hold + 0.35, (note - 62.0) / 50.0, 0.3, move |t| {
            p = (p + f / RATE).fract();
            q = (q + f * 7.02 / RATE).fract();
            let bite = vel * 1.9 * (-t * 3.2).exp() + 0.12;
            let body = (p * TAU + (p * TAU).sin() * bite).sin();
            let tine = (q * TAU).sin() * (-t * 16.0).exp() * vel * 0.22;
            let fade = (t * 260.0).min(1.0) * (-t * (0.5 + f / 900.0)).exp() * (1.0 - smooth(hold, hold + 0.33, t));
            (body + tine) * fade * (0.88 + 0.12 * (t * 4.3 * TAU).sin()) * vel * 0.5
        });
    }
    /// Plays the whole recording from a tired record: slow drift in pitch, dull highs, dust and hiss.
    pub fn worn(&mut self, dull: f32, seed: u32) {
        let n = self.dry.len();
        // Whole turns of the drift fit the loop, so its end meets its start.
        let turns = (n as f32 / RATE * 0.55).round();
        let src = self.dry.clone();
        let cut = 1.0 - (-dull * TAU / RATE).exp();
        let mut low = [[0.0f32; 2]; 2];
        let mut air = Grain::new(seed);
        let (mut pop, mut side) = (0.0f32, 0.0f32);
        for (i, o) in self.dry.iter_mut().enumerate() {
            let turn = i as f32 / n as f32 * turns * TAU;
            let back = 60.0 + 34.0 * turn.sin() + 9.0 * (turn * 7.0).sin();
            let whole = back.floor();
            let (a, b) = (src.at((i + n - whole as usize) % n), src.at((i + n - whole as usize - 1) % n));
            let dust = air.white();
            if dust > 0.99988 {
                (pop, side) = (0.05 + 0.1 * air.white().abs(), air.white());
            }
            pop *= -0.72;
            let hiss = air.band(900.0, 5200.0) * 0.006;
            for (c, o) in o.iter_mut().enumerate() {
                let x = lerp(a.at(c), b.at(c), back - whole);
                let [l0, l1] = low.each_mut().map(|l| l.get_mut(c));
                if let (Some(p), Some(q)) = (l0, l1) {
                    *p += (x - *p) * cut;
                    *q += (*p - *q) * cut;
                    *o = *q + hiss + pop * if c == 0 { 0.6 - side * 0.4 } else { 0.6 + side * 0.4 };
                }
            }
        }
    }

    /// Brings the recording in and lets it go.
    pub fn fade(&mut self, up: f32, down: f32) {
        let n = self.dry.len() as f32;
        let k = |i: usize| (i as f32 / (up * RATE)).min(1.0) * smooth(0.0, 1.0, (n - i as f32) / (down * RATE));
        for (i, o) in self.dry.iter_mut().enumerate() {
            *o = o.map(|x| x * k(i));
        }
        for (i, o) in self.wet.iter_mut().enumerate() {
            *o *= k(i);
        }
    }

    /// Bowed section: detuned saws through a soft filter, slow in and slow out.
    pub fn strings(&mut self, at: f32, beats: f32, note: f32, vel: f32, attack: f32) {
        let hold = beats * self.beat;
        for v in 0..4u32 {
            let u = |k: u32| unit(hash(v * 31 + note as u32 * 7 + k));
            let f = hz(note) * (1.0 + (u(1) - 0.5) * 0.009);
            let (rate, start) = (4.6 + u(2) * 1.1, u(3) * TAU);
            let mut phase = u(4);
            let (mut a, mut b) = (0.0f32, 0.0f32);
            let late = u(5) * 0.03;
            let release = attack.clamp(0.09, 0.7);
            self.lay(at, hold + release * 3.0, (v as f32 - 1.5) * 0.5, 0.5, move |t| {
                let bow = smooth(0.0, attack, t - late) * if t > hold { (-(t - hold) / release * 2.6).exp() } else { 1.0 };
                let vib = 1.0 + (t * rate * TAU + start).sin() * 0.0032 * smooth(0.25, 0.9, t);
                let step = f * vib / RATE;
                phase = (phase + step).fract();
                let x = saw(phase, step);
                let cut = ((1300.0 + 5200.0 * vel * (0.45 + 0.55 * bow)) * TAU / RATE).min(0.9);
                a += (x - a) * cut;
                b += (a - b) * cut;
                b * bow * vel * 0.2
            });
        }
    }

    /// End-blown reed flute: breath, a scoop into the note, vibrato that grows.
    pub fn ney(&mut self, at: f32, beats: f32, note: f32, vel: f32) {
        let hold = beats * self.beat;
        let f = hz(note);
        let mut air = Grain::new(note as u32 * 13 + at as u32);
        let mut phase = 0.0f32;
        let drift = unit(hash(at as u32 + 5));
        self.lay(at, hold + 0.18, 0.18, 0.62, move |t| {
            let env = smooth(0.0, 0.11, t) * (1.0 - smooth(hold - 0.05, hold + 0.17, t)) * (0.82 + 0.18 * (t * 1.4 + drift * 6.0).sin());
            let scoop = -0.032 * (-t * 17.0).exp();
            let vib = (t * (4.7 + drift * 0.5) * TAU).sin() * 0.0085 * smooth(0.35, 1.3, t);
            phase = (phase + f * (1.0 + scoop + vib) / RATE).fract();
            let p = phase * TAU;
            let tone = p.sin() + (p * 2.0).sin() * 0.42 * (0.7 + 0.3 * env) + (p * 3.0).sin() * 0.2 + (p * 4.0).sin() * 0.06;
            let breath = air.band(f * 1.2, f * 5.0) * (0.24 + 0.7 * (-t * 13.0).exp());
            (tone * 0.3 + breath * 0.5) * env * vel * 0.62
        });
    }

    /// Long-necked lute: two courses a hair apart, picked near the bridge.
    pub fn saz(&mut self, at: f32, note: f32, vel: f32, ring: f32) {
        for (k, (bend, late, g)) in [(1.0, 0.0, 1.0), (1.0022, 0.004, 0.75), (0.5005, 0.007, 0.34)].into_iter().enumerate() {
            let mut s = Pluck::new(hz(note) * bend, note as u32 * 3 + k as u32 + (at * 8.0) as u32, vel);
            let (mut body, mut prev) = (0.0f32, 0.0f32);
            self.lay(at + late / self.beat, ring.min(3.5), -0.22 + k as f32 * 0.06, 0.24, move |t| {
                let x = s.next();
                body += (x - body) * 0.09;
                let bright = x - prev * 0.55;
                prev = x;
                (bright * 0.7 + body * 0.75) * vel * g * (1.0 - smooth(ring - 0.12, ring, t)) * 0.75
            });
        }
    }

    pub fn bass(&mut self, at: f32, beats: f32, note: f32, vel: f32) {
        let hold = beats * self.beat;
        let (mut a, mut b, mut c) = (Osc::new(hz(note)), Osc::new(hz(note) * 2.0), Osc::new(hz(note) * 3.0));
        self.lay(at, hold + 0.08, 0.0, 0.05, move |t| {
            let e = (t * 160.0).min(1.0) * (0.35 + 0.65 * (-t * 2.4).exp()) * (1.0 - smooth(hold - 0.02, hold + 0.07, t));
            ((a.next() + b.next() * 0.42 * (-t * 3.0).exp() + c.next() * 0.16 * (-t * 7.0).exp()) * 1.5).tanh() * e * vel * 0.42
        });
    }

    /// Low brass in unison: saws whose filter opens with the breath.
    pub fn brass(&mut self, at: f32, beats: f32, note: f32, vel: f32) {
        let hold = beats * self.beat;
        for v in 0..3u32 {
            let f = hz(note) * (1.0 + (v as f32 - 1.0) * 0.0035);
            let mut phase = unit(hash(v + 90));
            let (mut a, mut b) = (0.0f32, 0.0f32);
            self.lay(at, hold + 0.25, (v as f32 - 1.0) * 0.4, 0.42, move |t| {
                let e = smooth(0.0, 0.045, t) * (0.72 + 0.28 * (-t * 5.0).exp()) * (1.0 - smooth(hold - 0.03, hold + 0.2, t));
                let step = f * (1.0 - 0.018 * (-t * 32.0).exp()) / RATE;
                phase = (phase + step).fract();
                let cut = ((420.0 + 5200.0 * vel * e * e) * TAU / RATE).min(0.9);
                a += (saw(phase, step) - a) * cut;
                b += (a - b) * cut;
                (b * 1.7).tanh() * e * vel * 0.3
            });
        }
    }

    pub fn drum(&mut self, kind: Drum, at: f32, vel: f32) {
        let mut n = Grain::new((at * 97.0) as u32 + kind as u32 * 1009);
        let sway = 1.0 + (unit(hash((at * 53.0) as u32)) - 0.5) * 0.05;
        let ring = move |t: f32, f: f32, d: f32| (t * f * sway * TAU).sin() * (-t * d).exp();
        match kind {
            Drum::Kick => self.lay(at, 0.45, 0.0, 0.04, move |t| {
                let p = 46.0 * t + 3.1 * (1.0 - (-t * 38.0).exp());
                ((p * TAU).sin() * (-t * 8.5).exp() * 1.5 + n.band(900.0, 5000.0) * (-t * 260.0).exp()).tanh() * vel * 0.72
            }),
            Drum::Snare => self.lay(at, 0.35, 0.08, 0.2, move |t| (n.band(1100.0, 8000.0) * (-t * 19.0).exp() * 0.95 + ring(t, 188.0, 24.0) * 0.5 + ring(t, 331.0, 34.0) * 0.25) * vel * 0.8),
            Drum::Hat => self.lay(at, 0.08, 0.32, 0.05, move |t| n.band(6500.0, 15000.0) * (-t * 60.0).exp() * vel * 0.95),
            Drum::Shaker => self.lay(at, 0.12, -0.35, 0.08, move |t| n.band(4200.0, 11000.0) * smooth(0.0, 0.03, t) * (-t * 38.0).exp() * vel * 0.7),
            Drum::Dum => self.lay(at, 0.7, -0.1, 0.22, move |t| {
                (ring(t, 82.0 + 26.0 * (-t * 30.0).exp(), 7.5) + ring(t, 131.0, 13.0) * 0.4 + ring(t, 176.0, 17.0) * 0.22 + n.band(200.0, 1500.0) * (-t * 55.0).exp() * 0.5) * vel * 0.62
            }),
            Drum::Tek => self.lay(at, 0.22, 0.16, 0.2, move |t| {
                (ring(t, 412.0, 34.0) * 0.5 + ring(t, 655.0, 45.0) * 0.4 + ring(t, 1120.0, 60.0) * 0.2 + n.band(1800.0, 7000.0) * (-t * 85.0).exp() * 0.9) * vel * 0.42
            }),
            Drum::Tom => self.lay(at, 0.7, -0.25, 0.3, move |t| (ring(t, 96.0 + 40.0 * (-t * 22.0).exp(), 7.0) * 1.1 + n.band(300.0, 2200.0) * (-t * 45.0).exp() * 0.5).tanh() * vel * 0.66),
        }
    }

    /// Adds the room, sets the level and packs the samples.
    pub fn print(self, level: f32) -> Clip {
        let Self { mut dry, wet, wrap, .. } = self;
        let mut room = Room::new();
        for _ in 0..if wrap { 1 } else { 0 } {
            for x in wet.iter().skip(wet.len().saturating_sub(4 * RATE as usize)) {
                room.run(*x);
            }
        }
        for (o, x) in dry.iter_mut().zip(&wet) {
            let (l, r) = room.run(*x);
            o[0] += l;
            o[1] += r;
        }
        let power = dry.iter().map(|o| o[0] * o[0] + o[1] * o[1]).sum::<f32>() / (dry.len().max(1) * 2) as f32;
        let g = level / power.sqrt().max(1e-4);
        let soft = |x: f32| {
            let a = x.abs();
            if a < 0.6 { x } else { x.signum() * (0.6 + 0.38 * ((a - 0.6) / 0.38).tanh()) }
        };
        Arc::new(dry.iter().map(|o| o.map(|x| (soft(x * g) * 32000.0) as i16)).collect())
    }
}

#[derive(Clone, Copy)]
pub enum Drum {
    Kick,
    Snare,
    Hat,
    Shaker,
    Dum,
    Tek,
    Tom,
}

fn hz(note: f32) -> f32 {
    440.0 * 2.0f32.powf((note - 69.0) / 12.0)
}
/// Sawtooth with its step rounded off so high notes stay clean.
fn saw(p: f32, step: f32) -> f32 {
    let round = if p < step {
        let t = p / step;
        t + t - t * t - 1.0
    } else if p > 1.0 - step {
        let t = (p - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    };
    2.0 * p - 1.0 - round
}
/// Sine by rotation; far cheaper than calling `sin` per sample.
struct Osc {
    s: f32,
    c: f32,
    ds: f32,
    dc: f32,
}
impl Osc {
    fn new(f: f32) -> Self {
        let (ds, dc) = (f * TAU / RATE).sin_cos();
        Self { s: 0.0, c: 1.0, ds, dc }
    }
    fn next(&mut self) -> f32 {
        let (s, c) = (self.s * self.dc + self.c * self.ds, self.c * self.dc - self.s * self.ds);
        let fix = 1.5 - 0.5 * (s * s + c * c);
        (self.s, self.c) = (s * fix, c * fix);
        self.s
    }
}
struct Grain {
    r: u32,
    a: f32,
    b: f32,
}
impl Grain {
    fn new(seed: u32) -> Self {
        Self { r: hash(seed) | 1, a: 0.0, b: 0.0 }
    }
    fn white(&mut self) -> f32 {
        self.r ^= self.r << 13;
        self.r ^= self.r >> 17;
        self.r ^= self.r << 5;
        (self.r >> 8) as f32 / 8_388_608.0 - 1.0
    }
    fn band(&mut self, lo: f32, hi: f32) -> f32 {
        let x = self.white();
        self.a += (x - self.a) * (1.0 - (-hi * TAU / RATE).exp());
        self.b += (self.a - self.b) * (1.0 - (-lo * TAU / RATE).exp());
        self.a - self.b
    }
}
/// Plucked string with a fractional loop, so every fret is in tune.
struct Pluck {
    buf: Vec<f32>,
    i: usize,
    k: f32,
    x1: f32,
    y1: f32,
    last: f32,
    keep: f32,
}
impl Pluck {
    fn new(f: f32, seed: u32, vel: f32) -> Self {
        let period = RATE / f - 0.5;
        let n = (period - 0.3).floor().max(2.0);
        let part = period - n;
        let mut g = Grain::new(seed);
        let mut lp = 0.0;
        let mut buf: Vec<f32> = (0..n as usize)
            .map(|_| {
                lp += (g.white() - lp) * lerp(0.35, 0.75, vel);
                lp
            })
            .collect();
        let raw = buf.clone();
        let near = (n * 0.13) as usize;
        for (i, b) in buf.iter_mut().enumerate() {
            *b -= raw.at((i + raw.len() - near.min(raw.len())) % raw.len());
        }
        Self { buf, i: 0, k: (1.0 - part) / (1.0 + part), x1: 0.0, y1: 0.0, last: 0.0, keep: 0.5f32.powf(1.0 / (f * 0.55)) }
    }
    fn next(&mut self) -> f32 {
        let x = self.buf.at(self.i);
        let mean = (x + self.last) * 0.5 * self.keep;
        self.last = x;
        let y = self.k * (mean - self.y1) + self.x1;
        (self.x1, self.y1) = (mean, y);
        put(&mut self.buf, self.i, y);
        self.i = (self.i + 1) % self.buf.len();
        x
    }
}
/// Hall: eight damped delays fed through a mixing matrix.
struct Room {
    line: [(Vec<f32>, usize, f32); 8],
    pre: (Vec<f32>, usize),
}
impl Room {
    fn new() -> Self {
        Self { line: [1933, 2341, 2707, 3169, 3539, 4027, 4513, 5009].map(|n| (vec![0.0; n], 0, 0.0)), pre: (vec![0.0; 1100], 0) }
    }
    fn run(&mut self, x: f32) -> (f32, f32) {
        let (p, i) = &mut self.pre;
        let input = p.at(*i);
        put(p, *i, x);
        *i = (*i + 1) % p.len();
        let mut taps = [0.0f32; 8];
        for (t, (b, i, lp)) in taps.iter_mut().zip(&mut self.line) {
            *lp += (b.at(*i) - *lp) * 0.38;
            *t = *lp;
        }
        let sum = taps.iter().sum::<f32>() * 0.25;
        for (t, (b, i, _)) in taps.iter().zip(&mut self.line) {
            put(b, *i, input * 0.5 + (t - sum) * 0.86);
            *i = (*i + 1) % b.len();
        }
        let [a, b, c, d, e, f, g, h] = taps;
        ((a - c + e - g) * 0.5, (b - d + f - h) * 0.5)
    }
}

/// (length in beats, midi note; 0 rests)
type Line = &'static [(f32, u8)];
const THEME: Line = &[
    (1.5, 69),
    (0.5, 70),
    (1.0, 69),
    (1.0, 65),
    (1.0, 67),
    (0.5, 65),
    (0.5, 64),
    (2.0, 65),
    (1.0, 62),
    (1.0, 65),
    (1.5, 70),
    (0.5, 69),
    (1.0, 67),
    (0.5, 65),
    (1.0, 64),
    (1.5, 61),
    (1.5, 69),
    (0.5, 70),
    (2.0, 74),
    (0.5, 72),
    (0.5, 70),
    (1.0, 67),
    (2.0, 70),
    (1.0, 67),
    (0.5, 65),
    (1.5, 63),
    (1.0, 67),
    (0.5, 65),
    (0.5, 64),
    (1.0, 61),
    (2.0, 62),
];
const ANSWER: Line =
    &[(3.0, 74), (1.0, 72), (4.0, 69), (1.5, 70), (0.5, 72), (2.0, 74), (1.0, 72), (3.0, 69), (2.0, 70), (2.0, 67), (1.5, 69), (2.5, 65), (1.0, 67), (1.0, 63), (2.0, 67), (2.0, 64), (2.0, 61)];
const ROAD: Line = &[
    (2.0, 69),
    (1.0, 69),
    (1.0, 71),
    (2.0, 72),
    (1.0, 71),
    (1.0, 69),
    (1.0, 67),
    (4.0, 69),
    (1.0, 67),
    (1.0, 65),
    (3.0, 64),
    (2.0, 65),
    (2.0, 67),
    (2.0, 69),
    (1.0, 67),
    (1.0, 65),
    (1.0, 64),
    (6.0, 62),
    (3.0, 0),
    (2.0, 74),
    (1.0, 74),
    (1.0, 72),
    (2.0, 71),
    (1.0, 72),
    (1.0, 71),
    (1.0, 69),
    (4.0, 71),
    (2.0, 69),
    (3.0, 67),
    (2.0, 69),
    (1.0, 67),
    (1.0, 65),
    (2.0, 64),
    (1.0, 65),
    (1.0, 64),
    (1.0, 60),
    (9.0, 62),
];
/// Chords as a bass note and three upper voices.
type Chord = [u8; 4];
const DM: Chord = [38, 57, 62, 65];
const DM_C: Chord = [36, 57, 62, 65];
const BB: Chord = [34, 58, 62, 65];
const A7: Chord = [33, 57, 61, 64];
const GM: Chord = [31, 58, 62, 67];
const EB: Chord = [39, 58, 63, 67];
const FM: Chord = [41, 57, 60, 65];
const G: Chord = [31, 59, 62, 67];
const C: Chord = [36, 55, 60, 64];
const AM: Chord = [33, 57, 60, 64];
const A_PART: [Chord; 8] = [DM, DM_C, BB, A7, DM, GM, EB, A7];
const B_PART: [Chord; 8] = [GM, DM, BB, FM, GM, DM, EB, A7];

fn sing(line: Line, mut each: impl FnMut(f32, f32, f32)) {
    let mut at = 0.0;
    for (len, note) in line {
        if *note > 0 {
            each(at, *len, f32::from(*note));
        }
        at += len;
    }
}
fn upper(c: Chord) -> [f32; 3] {
    [c[1], c[2], c[3]].map(f32::from)
}

fn theme() -> Clip {
    let mut t = Tape::new(96.0, 72.0, true);
    for part in 0..3 {
        let base = part as f32 * 32.0;
        let chords = if part == 1 { B_PART } else { A_PART };
        for (b, c) in chords.into_iter().enumerate() {
            let at = base + b as f32 * 4.0;
            let v = upper(c);
            let low = f32::from(c[0]);
            t.piano(at, 3.9, low, 0.42);
            for (k, n) in [low + 12.0, v[0], v[1], v[2], v[1], v[0], v[1]].into_iter().enumerate() {
                t.piano(at + 0.5 + k as f32 * 0.5, 1.4, n, 0.2 + 0.05 * (k % 2) as f32);
            }
            if part > 0 {
                for n in v {
                    t.strings(at, 4.0, n, 0.34, 0.6);
                }
                t.strings(at, 4.0, low + 12.0, 0.4, 0.5);
            }
        }
        if part == 1 {
            sing(ANSWER, |at, len, n| t.ney(base + at, len, n, 0.62));
        } else {
            sing(THEME, |at, len, n| {
                t.piano(base + at, len + 0.4, n, 0.55);
                if part == 2 {
                    t.strings(base + at, len, n + 12.0, 0.3, 0.16);
                }
            });
        }
    }
    t.print(0.105)
}

fn city() -> Clip {
    let mut t = Tape::new(96.0, 94.0, true);
    for bar in 0..24usize {
        let at = bar as f32 * 4.0;
        let c = if (8..16).contains(&bar) { B_PART } else { A_PART }.at(bar % 8);
        let low = f32::from(c[0]);
        let low = if low < 33.0 { low + 12.0 } else { low };
        for (q, len, n, v) in [(0.0, 1.3, low, 0.8), (1.5, 0.45, low + 12.0, 0.45), (2.0, 0.9, low + 7.0, 0.6), (3.5, 0.45, low + 12.0, 0.5)] {
            t.bass(at + q, len, n, v);
        }
        for (q, v) in [(0.5, 0.2), (1.5, 0.27), (2.75, 0.2), (3.5, 0.24)] {
            for n in upper(c) {
                t.piano(at + q, 0.4, n + 12.0, v);
            }
        }
        t.drum(Drum::Kick, at, 0.5);
        t.drum(Drum::Kick, at + 2.5, 0.36);
        for q in 0..8 {
            let q = q as f32 * 0.5;
            t.drum(Drum::Shaker, at + q + if q.fract() > 0.0 { 0.05 } else { 0.0 }, if q.fract() > 0.0 { 0.75 } else { 0.4 });
        }
        t.drum(Drum::Tek, at + 1.0, 0.5);
        t.drum(Drum::Tek, at + 3.0, 0.55);
        if bar % 4 == 3 {
            for (q, v) in [(3.25, 0.25), (3.5, 0.32), (3.75, 0.4)] {
                t.drum(Drum::Tek, at + q, v);
            }
        }
        if bar >= 8 {
            for n in upper(c) {
                t.strings(at, 4.0, n, 0.2, 0.7);
            }
        }
    }
    sing(THEME, |at, len, n| {
        t.saz(at, n, 0.6, len * 0.7 + 0.6);
        if len >= 1.5 {
            t.saz(at + len - 0.25, n + 1.0, 0.25, 0.25);
        }
    });
    sing(ANSWER, |at, len, n| t.ney(32.0 + at, len, n, 0.42));
    sing(THEME, |at, len, n| {
        t.saz(64.0 + at, n, 0.6, len * 0.7 + 0.6);
        t.piano(64.0 + at, len, n + 12.0, 0.26);
    });
    t.print(0.11)
}

/// Nine-beat road tune, counted two, two, two, three.
fn country() -> Clip {
    let chords: [Chord; 8] = [DM, AM, FM, DM, G, G, C, DM];
    let mut t = Tape::new(216.0, 208.0, true);
    for bar in 0..24usize {
        let at = bar as f32 * 9.0;
        let c = chords.at(bar % 8);
        let low = f32::from(c[0]);
        t.bass(at, 3.5, if low < 33.0 { low + 12.0 } else { low }, 0.6);
        t.bass(at + 6.0, 2.6, low + if low < 33.0 { 19.0 } else { 7.0 }, 0.45);
        for (k, q) in [0.0, 2.0, 4.0, 6.0, 7.0, 8.0].into_iter().enumerate() {
            let n = upper(c).at(k % 3);
            t.saz(at + q, n - 12.0, if q == 0.0 { 0.34 } else { 0.2 }, 1.3);
        }
        if bar >= 4 {
            for (q, d, v) in [(0.0, Drum::Dum, 0.62), (2.0, Drum::Tek, 0.3), (4.0, Drum::Dum, 0.42), (6.0, Drum::Tek, 0.46), (7.0, Drum::Tek, 0.2), (8.0, Drum::Tek, 0.32)] {
                t.drum(d, at + q, v);
            }
        }
        if bar >= 8 {
            t.strings(at, 9.0, 50.0, 0.2, 0.9);
            t.strings(at, 9.0, upper(c).at(2), 0.17, 0.9);
        }
    }
    for part in 0..3 {
        sing(ROAD, |at, len, n| {
            let at = part as f32 * 72.0 + at;
            if part == 1 {
                t.ney(at, len, n, 0.56);
            } else {
                t.saz(at, n, 0.62, len * 0.29 + 0.7);
                if part == 2 {
                    t.ney(at, len, n - 12.0, 0.3);
                }
                if len >= 4.0 {
                    for k in 1..len as usize {
                        t.saz(at + k as f32, n, 0.26, 0.5);
                    }
                }
            }
        });
    }
    t.print(0.105)
}

fn night() -> Clip {
    let mut t = Tape::new(64.0, 56.0, true);
    for (b, c) in A_PART.into_iter().chain(B_PART).enumerate() {
        let at = b as f32 * 4.0;
        for n in upper(c) {
            t.strings(at, 4.0, n - 12.0, 0.26, 1.3);
        }
        t.bass(at, 3.8, f32::from(c[0]).max(33.0), 0.36);
        for (k, q) in [1.0, 1.75, 3.0].into_iter().enumerate() {
            t.piano(at + q, 2.5, upper(c).at((k * 2 + b) % 3) + 12.0, 0.18);
        }
        t.drum(Drum::Dum, at, 0.16);
    }
    sing(THEME, |at, len, n| t.piano(at, len + 1.0, n, 0.36));
    sing(ANSWER, |at, len, n| t.ney(32.0 + at, len, n - 12.0, 0.4));
    t.print(0.085)
}

const CHASE: [(f32, Chord); 8] = [(38.0, DM), (38.0, DM), (39.0, EB), (38.0, DM), (34.0, BB), (36.0, C), (38.0, DM), (33.0, A7)];
fn tense() -> Clip {
    let mut t = Tape::new(128.0, 134.0, true);
    for bar in 0..32usize {
        let at = bar as f32 * 4.0;
        let (root, c) = CHASE.at(bar % 8);
        for (k, d) in [0.0, 0.0, 12.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 12.0, 0.0, 1.0, 0.0, 7.0, 3.0].into_iter().enumerate() {
            t.bass(at + k as f32 * 0.25, 0.2, root + d, if k % 4 == 0 { 0.6 } else { 0.38 });
        }
        for k in 0..8 {
            let v = upper(c);
            let n = [v[0], v[1], v[2], v[1]].at(k % 4);
            t.strings(at + k as f32 * 0.5, 0.24, n, if k % 2 == 0 { 0.85 } else { 0.6 }, 0.02);
        }
        for k in 0..16 {
            t.drum(Drum::Hat, at + k as f32 * 0.25, [0.7, 0.25, 0.42, 0.25].at(k % 4));
        }
        if bar % 8 >= 4 {
            t.strings(at, 4.0, v_top(c), 0.3, 0.25);
        }
    }
    t.print(0.115)
}
fn v_top(c: Chord) -> f32 {
    f32::from(c[3]) + 12.0
}
fn action() -> Clip {
    let mut t = Tape::new(128.0, 134.0, true);
    for bar in 0..32usize {
        let at = bar as f32 * 4.0;
        for (q, v) in [(0.0, 1.0), (0.75, 0.6), (2.0, 0.9), (2.5, 0.75)] {
            t.drum(Drum::Kick, at + q, v);
        }
        t.drum(Drum::Snare, at + 1.0, 0.8);
        t.drum(Drum::Snare, at + 3.0, 0.85);
        for (q, v) in [(0.0, 0.5), (0.5, 0.3), (0.75, 0.4), (1.25, 0.3), (1.5, 0.45), (1.75, 0.3), (2.25, 0.35), (2.75, 0.45), (3.25, 0.3), (3.5, 0.5), (3.75, 0.4)] {
            t.drum(Drum::Tek, at + q, v);
        }
        if bar % 4 == 3 {
            for k in 0..6 {
                t.drum(Drum::Tom, at + 2.5 + k as f32 * 0.25, 0.5 + k as f32 * 0.09);
            }
        }
        let (root, _) = CHASE.at(bar % 8);
        if (bar / 8) % 2 == 0 {
            t.brass(at, 0.5, root + 12.0, 0.8);
            t.brass(at + 1.5, 0.35, root + 12.0, 0.62);
            t.brass(at + 2.5, 1.0, root + 13.0, 0.7);
        } else {
            t.brass(at, 0.4, root + 12.0, 0.5);
        }
    }
    // The theme's opening, slowed to half speed over the second and fourth phrase.
    for start in [32.0, 96.0] {
        sing(THEME.get(..15).unwrap_or(THEME), |at, len, n| {
            t.brass(start + at * 2.0, len * 1.9, n - 12.0, 0.78);
            t.strings(start + at * 2.0, len * 2.0, n + 12.0, 0.5, 0.06);
        });
    }
    t.print(0.13)
}
fn done() -> Clip {
    let mut t = Tape::new(11.0, 96.0, false);
    for (k, (at, n)) in [(0.0, 62.0), (0.5, 65.0), (1.0, 69.0), (1.5, 70.0), (2.0, 69.0), (3.0, 74.0)].into_iter().enumerate() {
        t.saz(at, n, 0.6, 1.8);
        t.piano(at, 2.0, n, 0.4 + k as f32 * 0.03);
    }
    for (at, c, len) in [(0.0, BB, 2.0), (2.0, C, 1.0), (3.0, [38, 57, 62, 66], 4.5)] {
        for n in upper(c) {
            t.strings(at, len, n, 0.45, 0.2);
            t.piano(at, len, n, 0.3);
        }
        t.bass(at, len, f32::from(c[0]), 0.7);
    }
    t.drum(Drum::Dum, 0.0, 0.6);
    t.drum(Drum::Dum, 3.0, 0.8);
    t.print(0.13)
}
fn failed() -> Clip {
    let mut t = Tape::new(9.0, 66.0, false);
    for (at, n) in [(0.0, 69.0), (1.0, 65.0), (2.0, 63.0), (3.0, 62.0)] {
        t.piano(at, 3.0, n, 0.42);
        t.piano(at, 3.0, n - 12.0, 0.35);
    }
    for n in [38.0, 45.0, 50.0] {
        t.strings(0.0, 5.0, n, 0.42, 0.5);
    }
    t.drum(Drum::Dum, 0.0, 0.7);
    t.drum(Drum::Dum, 3.0, 0.6);
    t.print(0.1)
}

/// Renders every piece, most urgent first.
pub fn compose(mut ready: impl FnMut(Track, Clip)) {
    ready(Track::Theme, theme());
    ready(Track::Done, done());
    ready(Track::Failed, failed());
    ready(Track::Tense, tense());
    ready(Track::Action, action());
    ready(Track::City, city());
    ready(Track::Country, country());
    ready(Track::Night, night());
}

/// What the director looks at each frame.
#[derive(Clone, Copy, Default)]
pub struct Mood {
    pub wanted: u8,
    pub seen: bool,
    pub foes: bool,
    pub night: bool,
    pub urban: bool,
    /// Something in the world is already playing music.
    pub busy: bool,
    pub quiet: bool,
}
/// Chooses tracks: silence between calm pieces, layers that build during trouble.
pub struct Director {
    calm: Option<Track>,
    left: f32,
    danger: f32,
    fight: f32,
    turn: u32,
    pub level: [f32; BEDS],
}
impl Default for Director {
    fn default() -> Self {
        Self { calm: None, left: 6.0, danger: 0.0, fight: 0.0, turn: 0, level: [0.0; BEDS] }
    }
}
impl Director {
    pub fn step(&mut self, m: Mood, dt: f32) {
        let hot = m.foes || m.wanted >= 2 && m.seen;
        self.danger = if m.wanted > 0 || m.foes { 5.0 } else { (self.danger - dt).max(0.0) };
        self.fight = if hot { 9.0 } else { (self.fight - dt).max(0.0) };
        self.left -= dt;
        self.level = [0.0; BEDS];
        if self.danger > 0.0 {
            put(&mut self.level, Track::Tense as usize, 0.8);
            put(&mut self.level, Track::Action as usize, if self.fight > 0.0 { 0.85 } else { 0.0 });
            self.calm = None;
            self.left = 20.0;
            return;
        }
        if m.busy {
            self.calm = None;
            self.left = self.left.max(8.0);
            return;
        }
        if self.left <= 0.0 {
            self.turn += 1;
            if self.calm.take().is_some() {
                self.left = 35.0 + 40.0 * unit(hash(self.turn));
            } else {
                let t = if m.night {
                    Track::Night
                } else if !m.urban {
                    Track::Country
                } else if self.turn % 6 == 5 {
                    Track::Theme
                } else {
                    Track::City
                };
                self.calm = Some(t);
                self.left = 118.0;
            }
        }
        if let Some(t) = self.calm {
            put(&mut self.level, t as usize, if m.quiet { 0.3 } else { 0.55 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn director_follows_trouble() {
        let mut d = Director::default();
        let mut run = |m: Mood, secs: usize| {
            for _ in 0..secs * 10 {
                d.step(m, 0.1);
            }
            d.level
        };
        let town = Mood { urban: true, ..Mood::default() };
        assert!(run(town, 8).at(Track::City as usize) > 0.0);
        let l = run(Mood { wanted: 1, ..town }, 1);
        assert!(l.at(Track::Tense as usize) > 0.0 && l.at(Track::Action as usize) == 0.0 && l.at(Track::City as usize) == 0.0);
        assert!(run(Mood { wanted: 3, seen: true, ..town }, 1).at(Track::Action as usize) > 0.0);
        assert_eq!(run(town, 12), [0.0; BEDS]);
    }
}
