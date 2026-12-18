use super::Ctx;
use crate::audio::dsp::{Biquad, Delay, Noise, Smooth, coef, decay_per_sample, flush};
use crate::audio::types::{SirenKind, Surface};
use crate::math::smoothstep;
use crate::mesh::vehicle_spec::{EngineSound, HornSound};
use crate::noise::hash32;
use std::f32::consts::{PI, TAU};

const MAX_CYL: usize = 12;

pub struct Engine {
    rate: f32,
    cyl: usize,
    pos: [f32; MAX_CYL],
    amp: [f32; MAX_CYL],
    last_u: [f32; MAX_CYL],
    diesel: bool,
    turbo: f32,
    intake: f32,
    disp: f32,
    exhaust_hz: f32,
    rng: Noise,
    cycle: f32,
    rpm: Smooth,
    thr: Smooth,
    load: Smooth,
    wobble: f32,
    pipe: Delay<2048>,
    pipe_lp: f32,
    pipe_hz: f32,
    res: [Biquad; 3],
    low: [Biquad; 2],
    dc: Biquad,
    mech: Biquad,
    intake_bp: Biquad,
    click_bp: Biquad,
    click_env: f32,
    pop_bp: Biquad,
    pop_env: f32,
    lift: f32,
    prev_thr: f32,
    boost: f32,
    whistle: [f32; 2],
    bov_bp: Biquad,
    bov_env: f32,
    bov_t: f32,
    shift: f32,
}

impl Engine {
    pub fn new(rate: f32, spec: EngineSound, seed: u32) -> Engine {
        let cyl = usize::from(spec.cylinders).clamp(1, MAX_CYL);
        let mut rng = Noise::new(seed ^ 0x51ed);
        let mut pos = [0.0; MAX_CYL];
        let mut amp = [1.0; MAX_CYL];
        for (i, (p, a)) in pos.iter_mut().zip(amp.iter_mut()).enumerate().take(cyl) {
            *p = (i as f32 + rng.range(-1.0, 1.0) * spec.irregularity * 0.5) / cyl as f32;
            *a = 1.0 + rng.range(-0.05, 0.05) + rng.range(-1.0, 1.0) * spec.irregularity * 0.5;
        }
        let hz = spec.exhaust_hz * (1.0 + rng.range(-0.03, 0.03));
        let diesel = spec.diesel;
        Engine {
            rate,
            cyl,
            pos,
            amp,
            last_u: [1.0; MAX_CYL],
            diesel,
            turbo: spec.turbo.clamp(0.0, 1.0),
            intake: spec.intake.clamp(0.0, 1.0),
            disp: spec.displacement.max(0.05),
            exhaust_hz: hz.max(20.0),
            rng,
            cycle: rng.unit(),
            rpm: Smooth::new(spec.idle_rpm, 0.03, rate),
            thr: Smooth::new(0.0, 0.04, rate),
            load: Smooth::new(0.0, 0.05, rate),
            wobble: 0.0,
            pipe: Delay::default(),
            pipe_lp: 0.0,
            pipe_hz: hz,
            res: [Biquad::peaking(hz * 0.5, 2.0, 3.0, rate), Biquad::peaking(hz, 3.0, 5.0, rate), Biquad::peaking(hz * 2.7, 4.0, 3.0, rate)],
            low: [Biquad::lowpass(1500.0, 0.7, rate); 2],
            dc: Biquad::highpass(22.0, 0.7, rate),
            mech: Biquad::bandpass(2600.0, 0.8, rate),
            intake_bp: Biquad::bandpass(500.0, 0.9, rate),
            click_bp: Biquad::bandpass(if diesel { 1100.0 } else { 1800.0 }, 1.2, rate),
            click_env: 0.0,
            pop_bp: Biquad::bandpass(650.0, 1.2, rate),
            pop_env: 0.0,
            lift: 0.0,
            prev_thr: 0.0,
            boost: 0.0,
            whistle: [0.0; 2],
            bov_bp: Biquad::bandpass(3500.0, 0.7, rate),
            bov_env: 0.0,
            bov_t: 0.0,
            shift: 0.0,
        }
    }

    pub fn render(&mut self, ctx: &Ctx, out: &mut [f32]) {
        let sr = self.rate;
        let rpm_t = ctx.ctl.first().copied().unwrap_or(0.0).max(0.0);
        let thr_t = ctx.ctl.get(1).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let load_t = ctx.ctl.get(2).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        if ctx.triggers & 1 != 0 {
            self.shift = 0.18;
            if self.boost > 0.3 && self.turbo > 0.05 {
                self.bov_env = self.boost * 0.7;
            }
        }
        if self.prev_thr > 0.5 && thr_t < 0.1 && self.boost > 0.35 && self.turbo > 0.05 {
            self.bov_env = self.boost;
        }
        self.prev_thr = thr_t;

        let rpm_now = self.rpm.v;
        let fc = (650.0 + 2600.0 * self.load.v + rpm_now * 0.35) / (1.0 + 0.1 * self.disp) * if self.diesel { 0.8 } else { 1.0 };
        let lp = Biquad::lowpass(fc, 0.7, sr);
        for f in &mut self.low {
            f.retune(lp);
        }
        self.intake_bp.retune(Biquad::bandpass(350.0 + rpm_now * 0.15, 0.9, sr));
        let pipe_hz = self.exhaust_hz * (0.92 + 0.16 * self.load.v);
        self.pipe_hz += (pipe_hz - self.pipe_hz) * 0.2;
        let delay = sr / (2.0 * self.pipe_hz.max(20.0));
        let feedback = -(0.35 + 0.12 * self.load.v);
        let level = 0.2 * (1.0 + 0.04 * self.disp.min(8.0));
        let crack = if self.diesel { 0.0 } else { 0.35 + 0.5 * self.turbo };
        let knock = if self.diesel { 0.9 } else { 0.12 };
        let click_decay = decay_per_sample(if self.diesel { 0.012 } else { 0.006 }, sr);
        let cyl_f = self.cyl as f32;
        let k_lift_up = 1.0 / (0.05 * sr);
        let k_lift_dn = 1.0 / (1.0 * sr);
        let bov_decay = decay_per_sample(0.35, sr);
        let pop_decay = decay_per_sample(0.012, sr);
        let boost_up = 1.0 / (0.5 * sr);
        let boost_dn = 1.0 / (0.25 * sr);
        let shift_step = 1.0 / (0.18 * sr);
        let turbo_amp = 0.02 * self.turbo;

        for o in out.iter_mut() {
            self.wobble += (self.rng.white() * 0.03 - self.wobble) * 0.0008;
            let rpm = self.rpm.to(rpm_t) * (1.0 + self.wobble * (1.0 - self.thr.v * 0.8));
            let thr = self.thr.to(thr_t);
            let load_raw = self.load.to(load_t);
            self.shift = (self.shift - shift_step).max(0.0);
            let load = load_raw * (1.0 - 0.85 * (self.shift * 5.5).min(1.0));
            let drive = 0.25 * thr + 0.75 * load;

            self.cycle += rpm * ctx.pitch / (120.0 * sr);
            if self.cycle >= 1.0 {
                self.cycle -= 1.0;
            }
            let width = (0.85 - 0.5 * (0.7 * load + 0.3 * thr)) * if self.diesel { 0.8 } else { 1.0 };
            let a_base = 0.55 + 0.45 * drive;
            let mut pulse = 0.0;
            let mut fired = false;
            for ((p, a), last) in self.pos.iter().zip(self.amp.iter()).zip(self.last_u.iter_mut()).take(self.cyl) {
                let u = (self.cycle - p).rem_euclid(1.0) * cyl_f;
                if u < *last - 0.5 {
                    fired = true;
                }
                *last = u;
                let x = u / width;
                if x < 1.0 {
                    let r = x.sqrt();
                    let s = (PI * r * r.sqrt()).sin();
                    pulse += s * s * a * a_base;
                }
            }
            if fired {
                self.click_env = knock * (0.4 + 0.6 * drive) * self.rng.range(0.6, 1.0);
            }

            let lifting = thr < 0.08 && rpm > 2200.0;
            let target = if lifting { 1.0 } else { 0.0 };
            self.lift += (target - self.lift) * if target > self.lift { k_lift_up } else { k_lift_dn };
            if self.lift > 0.05 && self.rng.unit() < self.lift * 16.0 * crack / sr {
                self.pop_env = self.rng.range(0.4, 1.0);
            }
            let pop = self.pop_bp.tick(self.rng.white()) * self.pop_env * 0.9;
            self.pop_env = flush(self.pop_env * pop_decay);

            let x = pulse + pop;
            let fb = self.pipe.read(delay);
            self.pipe_lp += (fb - self.pipe_lp) * 0.55;
            let y = x + feedback * self.pipe_lp;
            self.pipe.push(y);
            let mut s = 0.45 * x + 0.55 * y;
            s = self.dc.tick(s);
            for r in &mut self.res {
                s = r.tick(s);
            }
            for f in &mut self.low {
                s = f.tick(s);
            }

            let n = self.rng.white();
            let click = self.click_bp.tick(n) * self.click_env;
            self.click_env = flush(self.click_env * click_decay);
            let mech = self.mech.tick(n) * 0.012 * (rpm / 6000.0).min(1.5);
            let intake = self.intake_bp.tick(n) * self.intake * (0.015 + 0.07 * thr) * (rpm / 6000.0).min(1.5);
            let mut mix = s + click + mech + intake;

            if self.turbo > 0.05 {
                let spool = thr * load_raw * smoothstep(1500.0, 3500.0, rpm);
                self.boost += (spool - self.boost) * if spool > self.boost { boost_up } else { boost_dn };
                let f1 = (2500.0 + 7500.0 * self.boost + rpm * 0.6) * ctx.pitch;
                self.whistle[0] = (self.whistle[0] + f1 / sr).fract();
                self.whistle[1] = (self.whistle[1] + f1 * 1.51 / sr).fract();
                let b2 = self.boost * self.boost;
                mix += ((self.whistle[0] * TAU).sin() * 0.6 + (self.whistle[1] * TAU).sin() * 0.25) * turbo_amp * b2;
                if self.bov_env > 1e-3 {
                    self.bov_t += 22.0 / sr;
                    let flutter = 0.6 + 0.4 * (self.bov_t * TAU).sin();
                    mix += self.bov_bp.tick(n) * self.bov_env * flutter * 0.06;
                    self.bov_env = flush(self.bov_env * bov_decay);
                    self.boost *= 0.9995;
                }
            }
            *o = mix * level * (0.8 + 0.4 * (rpm / 6000.0).min(1.2));
        }
    }
}

pub struct Tyre {
    rate: f32,
    surface: Surface,
    rng: Noise,
    speed: Smooth,
    slip: Smooth,
    low: Biquad,
    band: Biquad,
    grit: Biquad,
    squeal_phase: f32,
    jitter: f32,
    tread_phase: f32,
    bump_phase: f32,
    bump_env: f32,
    grain_env: f32,
    squeal_lp: Biquad,
}

impl Tyre {
    pub fn new(rate: f32, surface: Surface, seed: u32) -> Tyre {
        Tyre {
            rate,
            surface,
            rng: Noise::new(seed ^ 0x77e1),
            speed: Smooth::new(0.0, 0.08, rate),
            slip: Smooth::new(0.0, 0.05, rate),
            low: Biquad::lowpass(600.0, 0.7, rate),
            band: Biquad::bandpass(700.0, 0.5, rate),
            grit: Biquad::highpass(2200.0, 0.7, rate),
            squeal_phase: 0.0,
            jitter: 0.0,
            tread_phase: 0.0,
            bump_phase: 0.0,
            bump_env: 0.0,
            grain_env: 0.0,
            squeal_lp: Biquad::lowpass(4200.0, 0.7, rate),
        }
    }

    pub fn render(&mut self, ctx: &Ctx, out: &mut [f32]) {
        let sr = self.rate;
        let speed_t = ctx.ctl.first().copied().unwrap_or(0.0).abs();
        let slip_t = ctx.ctl.get(1).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let v0 = self.speed.v;
        self.band.retune(Biquad::bandpass(500.0 + 40.0 * v0, 0.5, sr));
        let loose = matches!(self.surface, Surface::Gravel | Surface::Grass);
        let (rumble, hiss, tread) = match self.surface {
            Surface::Asphalt | Surface::Stone | Surface::Wood | Surface::Metal => (0.45, 0.55, 0.05),
            Surface::Cobble => (0.6, 0.25, 0.0),
            Surface::Gravel => (0.35, 0.15, 0.0),
            Surface::Grass => (0.5, 0.1, 0.0),
        };
        let bump_len = decay_per_sample(0.012, sr);
        let grain_len = decay_per_sample(0.004, sr);
        for o in out.iter_mut() {
            let v = self.speed.to(speed_t);
            let slip = self.slip.to(slip_t);
            let vn = (v / 25.0).min(1.6);
            let amp = vn.powf(1.3) * 0.5;
            let n = self.rng.white();
            let mut s = self.low.tick(n) * rumble + self.band.tick(n) * hiss;
            match self.surface {
                Surface::Cobble => {
                    self.bump_phase += v / 0.09 / sr;
                    if self.bump_phase >= 1.0 {
                        self.bump_phase -= 1.0;
                        self.bump_env = self.rng.range(0.4, 1.0);
                    }
                    s += self.low.tick(self.rng.white()) * self.bump_env * 2.2;
                    self.bump_env = flush(self.bump_env * bump_len);
                }
                Surface::Gravel => {
                    if self.rng.unit() < (140.0 + 45.0 * v) / sr {
                        self.grain_env = self.rng.range(0.4, 1.0);
                    }
                    s += self.grit.tick(n) * self.grain_env * 1.6;
                    self.grain_env = flush(self.grain_env * grain_len);
                }
                Surface::Grass => {
                    s += self.grit.tick(n) * 0.08;
                }
                _ => {
                    self.tread_phase = (self.tread_phase + v / 0.028 / sr).fract();
                    s += (self.tread_phase * TAU).sin() * tread * (0.5 + 0.5 * self.band.tick(n).abs() * 4.0);
                }
            }
            let mut mix = s * amp;
            let slide = smoothstep(0.35, 0.9, slip) * smoothstep(1.0, 4.0, v);
            if slide > 1e-3 {
                if loose {
                    mix += self.grit.tick(self.rng.white()) * slide * 0.22 + self.low.tick(n) * slide * 0.12;
                } else {
                    self.jitter += (self.rng.white() * 0.5 - self.jitter) * 0.002;
                    let f = (780.0 + 22.0 * v.min(30.0)) * (1.0 + self.jitter) * ctx.pitch;
                    self.squeal_phase = (self.squeal_phase + f / sr).fract();
                    let p = self.squeal_phase * TAU;
                    let tone = (2.4 * p.sin() + 0.5 * (2.0 * p).sin()).tanh();
                    let am = 0.75 + 0.25 * (self.jitter * 40.0).clamp(-1.0, 1.0);
                    let sq = self.squeal_lp.tick(tone) * am;
                    mix += (sq * 0.12 + self.grit.tick(self.rng.white()) * 0.05) * slide;
                }
            }
            *o = mix;
        }
    }
}

pub struct Wind {
    rate: f32,
    rng: Noise,
    speed: Smooth,
    gust: f32,
    low: Biquad,
    band: Biquad,
    whistle: Biquad,
    slow: f32,
}

impl Wind {
    pub fn new(rate: f32, seed: u32) -> Wind {
        Wind { rate, rng: Noise::new(seed ^ 0x3a17), speed: Smooth::new(0.0, 0.3, rate), gust: 0.0, low: Biquad::lowpass(300.0, 0.6, rate), band: Biquad::bandpass(500.0, 0.4, rate), whistle: Biquad::bandpass(1500.0, 7.0, rate), slow: 0.0 }
    }

    pub fn render(&mut self, ctx: &Ctx, out: &mut [f32]) {
        let sr = self.rate;
        let target = ctx.ctl.first().copied().unwrap_or(0.0).abs();
        let v = self.speed.v;
        self.band.retune(Biquad::bandpass(250.0 + 28.0 * v, 0.4, sr));
        self.low.retune(Biquad::lowpass(150.0 + 10.0 * v, 0.6, sr));
        self.whistle.retune(Biquad::bandpass(1100.0 + 14.0 * v, 7.0, sr));
        let k = coef(0.4, sr);
        for o in out.iter_mut() {
            let v = self.speed.to(target);
            self.slow += (self.rng.white() - self.slow) * k * 0.3;
            self.gust += (self.slow * 2.0 - self.gust) * k;
            let g = (0.75 + 0.5 * self.gust).max(0.1);
            let amp = (v / 35.0).powi(2) * 0.4 * g;
            let n = self.rng.white();
            let whistle = self.whistle.tick(n) * smoothstep(18.0, 40.0, v) * 0.25;
            *o = (self.low.tick(n) * 0.7 + self.band.tick(n) * 0.6 + whistle) * amp;
        }
    }
}

pub struct Horn {
    rate: f32,
    tones: [f32; 2],
    phase: [f32; 2],
    level: f32,
    env: f32,
    rng: Noise,
    res: [Biquad; 2],
    hp: Biquad,
    lp: Biquad,
}

impl Horn {
    pub fn new(rate: f32, spec: HornSound) -> Horn {
        let mut rng = Noise::new(hash32(spec.tones[0].to_bits() ^ spec.tones[1].to_bits().rotate_left(7)));
        let t0 = spec.tones[0].max(80.0);
        let t1 = spec.tones[1].max(80.0);
        Horn {
            rate,
            tones: [t0, t1 * 1.004],
            phase: [rng.unit(), rng.unit()],
            level: spec.level.clamp(0.0, 1.5) * 0.3,
            env: 0.0,
            rng,
            res: [Biquad::peaking(1100.0, 2.0, 8.0, rate), Biquad::peaking(2400.0, 3.0, 5.0, rate)],
            hp: Biquad::highpass(220.0, 0.7, rate),
            lp: Biquad::lowpass(5200.0, 0.7, rate),
        }
    }

    pub fn render(&mut self, ctx: &Ctx, out: &mut [f32]) {
        let gate = if ctx.ctl.first().copied().unwrap_or(0.0) > 0.5 { 1.0 } else { 0.0 };
        let up = 1.0 / (0.012 * self.rate);
        let down = 1.0 / (0.045 * self.rate);
        for o in out.iter_mut() {
            self.env += (gate - self.env) * if gate > self.env { up * 4.0 } else { down * 4.0 };
            let rise = 0.97 + 0.03 * (self.env * self.env).min(1.0);
            let mut s = 0.0;
            for (p, f) in self.phase.iter_mut().zip(self.tones.iter()) {
                *p = (*p + f * rise * ctx.pitch / self.rate).fract();
                let x = *p * TAU;
                s += (2.2 * x.sin()).tanh() + 0.25 * (3.0 * x + 0.7).sin();
            }
            s += self.rng.white() * 0.04;
            s = self.hp.tick(s);
            for r in &mut self.res {
                s = r.tick(s);
            }
            *o = self.lp.tick(s) * self.env * self.level * 0.5;
        }
    }
}

pub struct Siren {
    rate: f32,
    kind: SirenKind,
    t: f32,
    f: f32,
    phase: f32,
    res: [Biquad; 2],
    lp: Biquad,
    fade: f32,
}

impl Siren {
    pub fn new(rate: f32, kind: SirenKind, seed: u32) -> Siren {
        let mut rng = Noise::new(seed);
        Siren { rate, kind, t: rng.unit() * 3.0, f: 700.0, phase: 0.0, res: [Biquad::peaking(1000.0, 1.5, 6.0, rate), Biquad::peaking(1900.0, 2.0, 4.0, rate)], lp: Biquad::lowpass(3800.0, 0.7, rate), fade: 0.0 }
    }

    pub fn render(&mut self, ctx: &Ctx, out: &mut [f32]) {
        let dt = 1.0 / self.rate;
        for o in out.iter_mut() {
            self.t += dt;
            let target = match self.kind {
                SirenKind::PoliceWail => 650.0 + 800.0 * (0.5 - 0.5 * (TAU * self.t / 4.8).cos()),
                SirenKind::PoliceYelp => 650.0 + 850.0 * (0.5 - 0.5 * (TAU * self.t / 0.32).cos()),
                SirenKind::JandarmaTwoTone => {
                    if (self.t / 1.3).fract() < 0.5 { 660.0 } else { 880.0 }
                }
            };
            let k = if self.kind == SirenKind::JandarmaTwoTone { 0.002 } else { 0.01 };
            self.f += (target - self.f) * k;
            self.fade += (1.0 - self.fade) * 0.002;
            self.phase = (self.phase + self.f * ctx.pitch * dt).fract();
            let x = self.phase * TAU;
            let mut s = (2.0 * x.sin() + 0.4 * (2.0 * x).sin()).tanh();
            for r in &mut self.res {
                s = r.tick(s);
            }
            *o = self.lp.tick(s) * 0.22 * self.fade;
        }
    }
}
