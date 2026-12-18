use crate::audio::dsp::{Biquad, Noise, Smooth, coef};
use crate::audio::types::AmbienceMix;
use crate::math::{lerp, smoothstep};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Default)]
struct Tweet {
    on: bool,
    t: f32,
    dur: f32,
    f0: f32,
    f1: f32,
    phase: f32,
    vib: f32,
    vib_rate: f32,
    vib_depth: f32,
    amp: f32,
    pan: f32,
    harsh: f32,
}

impl Tweet {
    fn tick(&mut self, dt: f32, noise: f32) -> (f32, f32) {
        if !self.on {
            return (0.0, 0.0);
        }
        self.t += dt;
        let u = self.t / self.dur;
        if u >= 1.0 {
            self.on = false;
            return (0.0, 0.0);
        }
        self.vib = (self.vib + self.vib_rate * dt).fract();
        let f = lerp(self.f0, self.f1, u) * (1.0 + self.vib_depth * (self.vib * TAU).sin());
        self.phase = (self.phase + f * dt).fract();
        let p = self.phase * TAU;
        let env = (PI * u).sin().powi(2);
        let s = (p.sin() + 0.3 * (2.0 * p).sin() * (0.4 + self.harsh) + self.harsh * 0.35 * noise) * env * self.amp;
        let a = (self.pan + 1.0) * PI * 0.25;
        (s * a.cos(), s * a.sin())
    }
}

#[derive(Clone, Copy, Default)]
struct Cricket {
    carrier: f32,
    phase: f32,
    chirp_t: f32,
    chirp_rate: f32,
    pulse_rate: f32,
    pan: f32,
}

#[derive(Clone, Copy, Default)]
struct Wave {
    t: f32,
    len: f32,
    amp: f32,
}

impl Wave {
    fn env(&self) -> f32 {
        let u = self.t;
        let e = if u < 0.4 { (u / 0.4).powf(2.2) } else { (-(u - 0.4) * 4.5).exp() };
        e * self.amp
    }

    fn advance(&mut self, dt: f32, rng: &mut Noise) {
        self.t += dt / self.len.max(1.0);
        if self.t >= 1.0 {
            self.t = 0.0;
            self.len = rng.range(6.0, 11.0);
            self.amp = rng.range(0.5, 1.0);
        }
    }
}

pub struct Ambience {
    rate: f32,
    rng: [Noise; 2],
    ev: Noise,
    mix: AmbienceMix,
    w: [Smooth; 7],
    swell: [f32; 2],
    city_low: [Biquad; 2],
    city_low2: [Biquad; 2],
    city_mid: [Biquad; 2],
    horn: Tweet,
    horn2: Tweet,
    horn_timer: f32,
    moped_t: f32,
    moped_len: f32,
    moped_phase: f32,
    moped_f: f32,
    moped_pan: f32,
    moped_dir: f32,
    moped_timer: f32,
    moped_bp: Biquad,
    waves: [Wave; 2],
    sea_lp: [Biquad; 2],
    sea_hp: [Biquad; 2],
    gull: Tweet,
    gull_left: u8,
    gull_timer: f32,
    wind_bp: [Biquad; 2],
    wind_hp: [Biquad; 2],
    gust: f32,
    slow: f32,
    crickets: [Cricket; 4],
    birds: [Tweet; 3],
    bird_left: u8,
    bird_timer: f32,
    rain_hp: [Biquad; 2],
    rain_low: [Biquad; 2],
    drop_bp: [Biquad; 2],
    drop_env: [f32; 2],
}

impl Ambience {
    pub fn new(rate: f32, seed: u32) -> Ambience {
        let mut ev = Noise::new(seed ^ 0xa3b1);
        let crickets = std::array::from_fn(|i| Cricket {
            carrier: 4100.0 + 230.0 * i as f32 + ev.range(-60.0, 60.0),
            phase: 0.0,
            chirp_t: ev.unit(),
            chirp_rate: ev.range(1.8, 2.9),
            pulse_rate: ev.range(26.0, 36.0),
            pan: ev.range(-0.9, 0.9),
        });
        let waves = [Wave { t: ev.unit(), len: ev.range(6.0, 11.0), amp: 0.8 }, Wave { t: ev.unit(), len: ev.range(6.0, 11.0), amp: 0.7 }];
        let pair = |f: &dyn Fn() -> Biquad| [f(), f()];
        Ambience {
            rate,
            rng: [Noise::new(seed ^ 1), Noise::new(seed ^ 2)],
            ev,
            mix: AmbienceMix::default(),
            w: [Smooth::new(0.0, 1.2 / 128.0, rate); 7],
            swell: [0.0; 2],
            city_low: pair(&|| Biquad::lowpass(170.0, 0.7, rate)),
            city_low2: pair(&|| Biquad::lowpass(90.0, 0.7, rate)),
            city_mid: pair(&|| Biquad::bandpass(750.0, 0.5, rate)),
            horn: Tweet::default(),
            horn2: Tweet::default(),
            horn_timer: 5.0,
            moped_t: 0.0,
            moped_len: 0.0,
            moped_phase: 0.0,
            moped_f: 140.0,
            moped_pan: 0.0,
            moped_dir: 1.0,
            moped_timer: 9.0,
            moped_bp: Biquad::bandpass(800.0, 0.6, rate),
            waves,
            sea_lp: pair(&|| Biquad::lowpass(600.0, 0.7, rate)),
            sea_hp: pair(&|| Biquad::highpass(1800.0, 0.7, rate)),
            gull: Tweet::default(),
            gull_left: 0,
            gull_timer: 6.0,
            wind_bp: pair(&|| Biquad::bandpass(450.0, 0.4, rate)),
            wind_hp: pair(&|| Biquad::highpass(3000.0, 0.7, rate)),
            gust: 0.0,
            slow: 0.0,
            crickets,
            birds: [Tweet::default(); 3],
            bird_left: 0,
            bird_timer: 3.0,
            rain_hp: pair(&|| Biquad::highpass(1800.0, 0.7, rate)),
            rain_low: pair(&|| Biquad::lowpass(500.0, 0.7, rate)),
            drop_bp: pair(&|| Biquad::bandpass(3000.0, 1.0, rate)),
            drop_env: [0.0; 2],
        }
    }

    pub fn set_mix(&mut self, mix: AmbienceMix) {
        self.mix = mix;
    }

    pub fn audible(&self) -> bool {
        self.w.iter().any(|s| s.v > 1e-3) || self.mix.city + self.mix.sea + self.mix.country + self.mix.rain + self.mix.wind > 1e-3
    }

    fn spawn_horn(&mut self) {
        let pairs = [(330.0, 390.0), (420.0, 500.0), (360.0, 440.0), (300.0, 360.0)];
        let (a, b) = pairs.get(self.ev.range(0.0, 3.99) as usize).copied().unwrap_or((400.0, 480.0));
        let dur = self.ev.range(0.18, 0.55);
        let pan = self.ev.range(-0.9, 0.9);
        let amp = self.ev.range(0.03, 0.06);
        self.horn = Tweet { on: true, t: 0.0, dur, f0: a, f1: a, phase: 0.0, vib: 0.0, vib_rate: 0.0, vib_depth: 0.0, amp, pan, harsh: 0.0 };
        self.horn2 = Tweet { f0: b * 1.004, f1: b * 1.004, ..self.horn };
        self.horn_timer = self.ev.range(4.0, 14.0);
    }

    fn spawn_gull(&mut self) {
        let f0 = self.ev.range(1700.0, 2600.0);
        let dur = self.ev.range(0.28, 0.45);
        let pan = self.ev.range(-0.8, 0.8);
        self.gull = Tweet { on: true, t: 0.0, dur, f0, f1: f0 * self.ev.range(0.55, 0.75), phase: 0.0, vib: 0.0, vib_rate: self.ev.range(14.0, 22.0), vib_depth: 0.05, amp: self.ev.range(0.03, 0.05), pan, harsh: 0.9 };
        if self.gull_left == 0 {
            self.gull_left = 1 + (self.ev.unit() * 3.0) as u8;
        }
    }

    fn spawn_bird(&mut self) {
        let f0 = self.ev.range(2400.0, 5200.0);
        let up = self.ev.unit() < 0.5;
        let dur = self.ev.range(0.07, 0.22);
        let pan = self.ev.range(-0.9, 0.9);
        let rate = self.ev.range(8.0, 40.0);
        let depth = self.ev.range(0.0, 0.08);
        let amp = self.ev.range(0.012, 0.03);
        let f1 = f0 * if up { 1.4 } else { 0.7 };
        if let Some(b) = self.birds.iter_mut().find(|b| !b.on) {
            *b = Tweet { on: true, t: 0.0, dur, f0, f1, phase: 0.0, vib: 0.0, vib_rate: rate, vib_depth: depth, amp, pan, harsh: 0.0 };
        }
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let sr = self.rate;
        let dt = 1.0 / sr;
        let m = self.mix;
        let targets = [m.city, m.sea, m.country, m.rain, m.night, m.wind, m.rain_hardness];
        for (s, t) in self.w.iter_mut().zip(targets) {
            s.to(t);
        }
        let n = out_l.len() as f32;
        let (city, sea, country, rain, night, wind, hard) = (self.w[0].v, self.w[1].v, self.w[2].v, self.w[3].v, self.w[4].v, self.w[5].v, self.w[6].v);
        let wind_amt = wind.max(country * 0.6).max(sea * 0.35);
        let block_dt = n * dt;

        for w in &mut self.waves {
            w.advance(block_dt, &mut self.ev);
        }
        if sea > 1e-3 {
            for (i, w) in self.waves.iter().enumerate() {
                let e = w.env();
                if let (Some(lp), Some(hp)) = (self.sea_lp.get_mut(i), self.sea_hp.get_mut(i)) {
                    lp.retune(Biquad::lowpass(350.0 + 2800.0 * e, 0.7, sr));
                    hp.retune(Biquad::highpass(1400.0 + 1500.0 * e, 0.7, sr));
                }
            }
        }
        let gust_k = coef(0.35, sr);
        let swell_k = coef(0.22, sr);
        if wind_amt > 1e-3 {
            let c = 300.0 + 700.0 * self.gust.abs().min(1.0);
            for b in &mut self.wind_bp {
                b.retune(Biquad::bandpass(c, 0.4, sr));
            }
        }
        if rain > 1e-3 {
            let c = 2200.0 + 2600.0 * hard;
            for b in &mut self.drop_bp {
                b.retune(Biquad::bandpass(c, 1.0, sr));
            }
        }
        if self.moped_t > 0.0 {
            self.moped_bp.retune(Biquad::bandpass(650.0 + self.moped_f * 2.0, 0.6, sr));
        }
        let drop_rate = (500.0 + 900.0 * rain) / sr;
        let drop_decay = (-1.0 / (0.002 * sr)).exp();
        let moped_on = city > 1e-3;
        let cricket_on = country * night > 1e-3;
        let bird_on = country * (1.0 - night) > 1e-3;

        for (l_out, r_out) in out_l.iter_mut().zip(out_r.iter_mut()) {
            let nl = self.rng[0].white();
            let nr = self.rng[1].white();
            let noise = [nl, nr];
            let mut o = [0.0f32; 2];

            if city > 1e-3 {
                for (c, nz) in noise.iter().copied().enumerate() {
                    let Some(sv) = self.swell.get_mut(c) else { continue };
                    *sv += (nz - *sv) * swell_k * 0.02;
                    let sw = (0.75 + 2.5 * *sv).clamp(0.3, 1.3);
                    let (Some(l1), Some(l2), Some(mid)) = (self.city_low.get_mut(c), self.city_low2.get_mut(c), self.city_mid.get_mut(c)) else { continue };
                    let bed = l1.tick(nz) * 0.55 + l2.tick(nz) * 1.1;
                    let hiss = mid.tick(nz) * 0.09 * sw;
                    if let Some(out) = o.get_mut(c) {
                        *out += (bed * 0.22 * sw + hiss) * 4.0 * city;
                    }
                }
                self.horn_timer -= dt;
                if self.horn_timer <= 0.0 {
                    self.spawn_horn();
                }
                let h1 = self.horn.tick(dt, 0.0);
                let h2 = self.horn2.tick(dt, 0.0);
                o[0] += (h1.0 + h2.0) * city;
                o[1] += (h1.1 + h2.1) * city;
            }
            if moped_on {
                if self.moped_t <= 0.0 {
                    self.moped_timer -= dt;
                    if self.moped_timer <= 0.0 {
                        self.moped_len = self.ev.range(4.0, 7.0);
                        self.moped_t = self.moped_len;
                        self.moped_f = self.ev.range(105.0, 190.0);
                        self.moped_dir = if self.ev.unit() < 0.5 { 1.0 } else { -1.0 };
                        self.moped_timer = self.ev.range(8.0, 22.0);
                    }
                } else {
                    self.moped_t -= dt;
                    let u = 1.0 - (self.moped_t / self.moped_len).clamp(0.0, 1.0);
                    let f = self.moped_f * (1.06 - 0.12 * smoothstep(0.3, 0.7, u));
                    self.moped_phase = (self.moped_phase + f * dt).fract();
                    let p = self.moped_phase * TAU;
                    let jit = 1.0 + 0.2 * self.ev.white();
                    let s = (p.sin() + 0.5 * (2.0 * p + 0.5).sin() + 0.35 * (3.0 * p).sin() + 0.2 * (5.0 * p).sin()) * jit;
                    let env = (PI * u).sin().powi(2) * 0.05;
                    let s = self.moped_bp.tick(s) * env * city;
                    self.moped_pan = self.moped_dir * (2.0 * u - 1.0) * 0.9;
                    let a = (self.moped_pan + 1.0) * PI * 0.25;
                    o[0] += s * a.cos();
                    o[1] += s * a.sin();
                }
            }
            if sea > 1e-3 {
                for (c, nz) in noise.iter().copied().enumerate() {
                    let (Some(w), Some(lp), Some(hp)) = (self.waves.get(c), self.sea_lp.get_mut(c), self.sea_hp.get_mut(c)) else { continue };
                    let e = w.env();
                    let body = lp.tick(nz) * (0.05 + 0.45 * e);
                    let foam = hp.tick(nz) * 0.18 * e * e;
                    if let Some(out) = o.get_mut(c) {
                        *out += (body + foam) * 1.8 * sea;
                    }
                }
                self.gull_timer -= dt;
                if self.gull_timer <= 0.0 {
                    self.spawn_gull();
                    if self.gull_left > 0 {
                        self.gull_left -= 1;
                    }
                    self.gull_timer = if self.gull_left > 0 { self.ev.range(0.45, 0.7) } else { self.ev.range(7.0, 22.0) };
                }
                let g = self.gull.tick(dt, nl);
                o[0] += g.0 * sea;
                o[1] += g.1 * sea;
            }
            if wind_amt > 1e-3 {
                self.slow += (self.ev.white() - self.slow) * gust_k * 0.01;
                self.gust += (self.slow * 4.0 - self.gust) * gust_k * 0.1;
                let g = (0.65 + 0.5 * self.gust).clamp(0.1, 1.4);
                for (c, nz) in noise.iter().copied().enumerate() {
                    let (Some(bp), Some(hp)) = (self.wind_bp.get_mut(c), self.wind_hp.get_mut(c)) else { continue };
                    let s = (bp.tick(nz) * 0.2 * g + hp.tick(nz) * 0.03 * g * g * country) * 4.0;
                    if let Some(out) = o.get_mut(c) {
                        *out += s * wind_amt;
                    }
                }
            }
            if cricket_on {
                let level = country * night;
                for cr in &mut self.crickets {
                    cr.chirp_t = (cr.chirp_t + cr.chirp_rate * dt).fract();
                    let in_chirp = cr.chirp_t < 0.28;
                    if in_chirp {
                        cr.phase = (cr.phase + cr.carrier * dt).fract();
                        let pp = (cr.chirp_t * 0.45 * cr.pulse_rate * 8.0).fract();
                        let pulse = 0.5 - 0.5 * (pp * TAU).cos();
                        let s = (cr.phase * TAU).sin() * pulse * 0.022 * level;
                        let a = (cr.pan + 1.0) * PI * 0.25;
                        o[0] += s * a.cos();
                        o[1] += s * a.sin();
                    }
                }
            }
            if bird_on {
                self.bird_timer -= dt;
                if self.bird_timer <= 0.0 {
                    if self.bird_left == 0 {
                        self.bird_left = 2 + (self.ev.unit() * 5.0) as u8;
                    }
                    self.spawn_bird();
                    self.bird_left -= 1;
                    self.bird_timer = if self.bird_left > 0 { self.ev.range(0.09, 0.2) } else { self.ev.range(2.0, 9.0) };
                }
                let day = (1.0 - night) * country;
                for b in &mut self.birds {
                    let t = b.tick(dt, 0.0);
                    o[0] += t.0 * day;
                    o[1] += t.1 * day;
                }
            }
            if rain > 1e-3 {
                for (c, nz) in noise.iter().copied().enumerate() {
                    let (Some(hp), Some(low), Some(bp), Some(env)) = (self.rain_hp.get_mut(c), self.rain_low.get_mut(c), self.drop_bp.get_mut(c), self.drop_env.get_mut(c)) else { continue };
                    if self.ev.unit() < drop_rate {
                        *env = self.ev.range(0.3, 1.0);
                    }
                    let drops = bp.tick(nz) * *env * (0.5 + 0.9 * hard);
                    *env *= drop_decay;
                    let s = hp.tick(nz) * 0.07 * 1.6 + low.tick(nz) * 0.05 * 3.0 + drops * 0.35;
                    if let Some(out) = o.get_mut(c) {
                        *out += s * rain;
                    }
                }
            }
            *l_out = o[0];
            *r_out = o[1];
        }
    }
}
