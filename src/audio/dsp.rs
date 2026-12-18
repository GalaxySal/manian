use crate::noise::hash32;
use std::f32::consts::TAU;

#[inline]
pub fn at(a: &[f32], i: usize) -> f32 {
    a.get(i).copied().unwrap_or(0.0)
}

#[inline]
pub fn put(a: &mut [f32], i: usize, v: f32) {
    if let Some(s) = a.get_mut(i) {
        *s = v;
    }
}

#[inline]
pub fn coef(fc: f32, sr: f32) -> f32 {
    1.0 - (-TAU * fc.clamp(1.0, sr * 0.45) / sr).exp()
}

#[inline]
pub fn decay_per_sample(t60: f32, sr: f32) -> f32 {
    (-6.9078 / (t60.max(1e-4) * sr)).exp()
}

#[inline]
pub fn flush(x: f32) -> f32 {
    if x.abs() < 1e-18 { 0.0 } else { x }
}

#[derive(Clone, Copy, Debug)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Noise {
        Noise(hash32(seed.wrapping_add(0x9e37_79b9)) | 1)
    }

    #[inline]
    fn step(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    #[inline]
    pub fn white(&mut self) -> f32 {
        self.step() as i32 as f32 * (1.0 / 2_147_483_648.0)
    }

    #[inline]
    pub fn unit(&mut self) -> f32 {
        (self.step() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn from(b: [f32; 3], a: [f32; 3]) -> Biquad {
        let r = 1.0 / a[0];
        Biquad { b0: b[0] * r, b1: b[1] * r, b2: b[2] * r, a1: a[1] * r, a2: a[2] * r, z1: 0.0, z2: 0.0 }
    }

    fn base(fc: f32, q: f32, sr: f32) -> (f32, f32, f32) {
        let w = TAU * fc.clamp(10.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        (c, s, s / (2.0 * q.max(0.05)))
    }

    pub fn lowpass(fc: f32, q: f32, sr: f32) -> Biquad {
        let (c, _, al) = Biquad::base(fc, q, sr);
        Biquad::from([(1.0 - c) * 0.5, 1.0 - c, (1.0 - c) * 0.5], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    pub fn highpass(fc: f32, q: f32, sr: f32) -> Biquad {
        let (c, _, al) = Biquad::base(fc, q, sr);
        Biquad::from([(1.0 + c) * 0.5, -(1.0 + c), (1.0 + c) * 0.5], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    pub fn bandpass(fc: f32, q: f32, sr: f32) -> Biquad {
        let (c, _, al) = Biquad::base(fc, q, sr);
        Biquad::from([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    pub fn peaking(fc: f32, q: f32, gain_db: f32, sr: f32) -> Biquad {
        let (c, _, al) = Biquad::base(fc, q, sr);
        let a = 10f32.powf(gain_db / 40.0);
        Biquad::from([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a])
    }

    pub fn retune(&mut self, other: Biquad) {
        let (z1, z2) = (self.z1, self.z2);
        *self = other;
        self.z1 = z1;
        self.z2 = z2;
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Smooth {
    pub v: f32,
    k: f32,
}

impl Smooth {
    pub fn new(v: f32, seconds: f32, sr: f32) -> Smooth {
        Smooth { v, k: 1.0 - (-1.0 / (seconds.max(1e-4) * sr)).exp() }
    }

    #[inline]
    pub fn to(&mut self, target: f32) -> f32 {
        self.v += (target - self.v) * self.k;
        self.v
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mode {
    c1: f32,
    c2: f32,
    y1: f32,
    y2: f32,
    inject: f32,
    gain: f32,
}

impl Mode {
    pub fn new(freq: f32, t60: f32, gain: f32, sr: f32) -> Mode {
        let r = decay_per_sample(t60, sr);
        let th = TAU * freq.clamp(5.0, sr * 0.45) / sr;
        Mode { c1: 2.0 * r * th.cos(), c2: -r * r, y1: 0.0, y2: 0.0, inject: 0.0, gain: gain * th.sin() }
    }

    #[inline]
    pub fn excite(&mut self, amp: f32) {
        self.inject += amp * self.gain;
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let y = flush(self.c1 * self.y1 + self.c2 * self.y2 + self.inject);
        self.inject = 0.0;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[derive(Clone, Debug)]
pub struct Delay<const N: usize> {
    buf: [f32; N],
    w: usize,
}

impl<const N: usize> Default for Delay<N> {
    fn default() -> Self {
        Delay { buf: [0.0; N], w: 0 }
    }
}

impl<const N: usize> Delay<N> {
    #[inline]
    pub fn read(&self, samples: f32) -> f32 {
        let d = samples.clamp(1.0, (N - 2) as f32);
        let i = d as usize;
        let f = d - i as f32;
        let a = at(&self.buf, self.w.wrapping_sub(i) % N);
        let b = at(&self.buf, self.w.wrapping_sub(i + 1) % N);
        a + (b - a) * f
    }

    #[inline]
    pub fn push(&mut self, x: f32) {
        self.w = (self.w + 1) % N;
        put(&mut self.buf, self.w, x);
    }
}

pub struct Limiter {
    la: usize,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    w: usize,
    gain: f32,
    attack: f32,
    release: f32,
    thresh: f32,
}

impl Limiter {
    pub fn new(rate: f32) -> Limiter {
        let la = ((rate * 0.0015) as usize).clamp(8, 256);
        Limiter {
            la,
            buf_l: vec![0.0; la],
            buf_r: vec![0.0; la],
            w: 0,
            gain: 1.0,
            attack: 1.0 - (-6.0 / la as f32).exp(),
            release: 1.0 - (-1.0 / (0.15 * rate)).exp(),
            thresh: 0.89,
        }
    }

    #[inline]
    pub fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        let peak = l.abs().max(r.abs());
        let target = if peak > self.thresh { self.thresh / peak } else { 1.0 };
        if target < self.gain {
            self.gain += (target - self.gain) * self.attack;
        } else {
            self.gain += (target - self.gain) * self.release;
        }
        let dl = at(&self.buf_l, self.w);
        let dr = at(&self.buf_r, self.w);
        put(&mut self.buf_l, self.w, l);
        put(&mut self.buf_r, self.w, r);
        self.w = (self.w + 1) % self.la;
        ((dl * self.gain).clamp(-0.999, 0.999), (dr * self.gain).clamp(-0.999, 0.999))
    }
}
