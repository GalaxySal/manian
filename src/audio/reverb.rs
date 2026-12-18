use super::dsp::{at, put};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ReverbZone {
    #[default]
    OpenField,
    StreetCanyon,
    Tunnel,
    Interior,
}

#[derive(Clone, Copy)]
struct Preset {
    size: f32,
    rt60: f32,
    damp_hz: f32,
    wet: f32,
    predelay: f32,
}

impl ReverbZone {
    fn preset(self) -> Preset {
        match self {
            ReverbZone::OpenField => Preset { size: 1.15, rt60: 0.45, damp_hz: 3500.0, wet: 0.10, predelay: 0.045 },
            ReverbZone::StreetCanyon => Preset { size: 1.0, rt60: 1.5, damp_hz: 4800.0, wet: 0.26, predelay: 0.022 },
            ReverbZone::Tunnel => Preset { size: 1.9, rt60: 3.4, damp_hz: 3600.0, wet: 0.40, predelay: 0.012 },
            ReverbZone::Interior => Preset { size: 0.5, rt60: 0.6, damp_hz: 5500.0, wet: 0.24, predelay: 0.006 },
        }
    }
}

const LINES: usize = 4;
const BASE: [f32; LINES] = [1031.0, 1327.0, 1523.0, 1873.0];
const LINE_CAP: usize = 8192;
const PRE_CAP: usize = 8192;

struct Line {
    buf: Vec<f32>,
    w: usize,
    len: f32,
    damp: f32,
}

impl Line {
    fn read(&self, d: f32) -> f32 {
        let d = d.clamp(2.0, (LINE_CAP - 3) as f32);
        let i = d as usize;
        let f = d - i as f32;
        let a = at(&self.buf, self.w.wrapping_sub(i) % LINE_CAP);
        let b = at(&self.buf, self.w.wrapping_sub(i + 1) % LINE_CAP);
        a + (b - a) * f
    }
}

struct Allpass {
    buf: Vec<f32>,
    w: usize,
    len: usize,
}

impl Allpass {
    fn tick(&mut self, x: f32) -> f32 {
        let d = at(&self.buf, self.w);
        let y = d - 0.6 * x;
        put(&mut self.buf, self.w, x + 0.6 * y);
        self.w = (self.w + 1) % self.len.max(1);
        y
    }
}

pub struct Reverb {
    rate: f32,
    lines: Vec<Line>,
    pre: Vec<f32>,
    pre_w: usize,
    pre_len: f32,
    ap: [Allpass; 2],
    target: Preset,
    size: f32,
    rt60: f32,
    wet: f32,
    damp_k: f32,
    in_lp: f32,
}

impl Reverb {
    pub fn new(rate: f32) -> Reverb {
        let lines = BASE.iter().map(|_| Line { buf: vec![0.0; LINE_CAP], w: 0, len: 1000.0, damp: 0.0 }).collect();
        let t = ReverbZone::OpenField.preset();
        Reverb {
            rate,
            lines,
            pre: vec![0.0; PRE_CAP],
            pre_w: 0,
            pre_len: 100.0,
            ap: [Allpass { buf: vec![0.0; 400], w: 0, len: (142.0 * rate / 48000.0) as usize }, Allpass { buf: vec![0.0; 400], w: 0, len: (107.0 * rate / 48000.0) as usize }],
            target: t,
            size: t.size,
            rt60: t.rt60,
            wet: t.wet,
            damp_k: 0.5,
            in_lp: 0.0,
        }
    }

    pub fn set_zone(&mut self, z: ReverbZone) {
        self.target = z.preset();
    }

    pub fn process(&mut self, send: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let k = 1.0 - (-1.0 / (0.6 * self.rate)).exp();
        let scale = self.rate / 48000.0;
        let mut fb = [0.0f32; LINES];
        for ((s, l), r) in send.iter().zip(out_l.iter_mut()).zip(out_r.iter_mut()) {
            self.size += (self.target.size - self.size) * k;
            self.rt60 += (self.target.rt60 - self.rt60) * k;
            self.wet += (self.target.wet - self.wet) * k;
            let damp_target = 1.0 - (-std::f32::consts::TAU * self.target.damp_hz / self.rate).exp();
            self.damp_k += (damp_target - self.damp_k) * k;
            self.pre_len += (self.target.predelay * self.rate - self.pre_len) * k;

            put(&mut self.pre, self.pre_w, *s);
            let pd = self.pre_len.clamp(1.0, (PRE_CAP - 2) as f32) as usize;
            let delayed = at(&self.pre, self.pre_w.wrapping_sub(pd) % PRE_CAP);
            self.pre_w = (self.pre_w + 1) % PRE_CAP;
            self.in_lp += (delayed - self.in_lp) * 0.6;
            let mut x = self.in_lp;
            for a in &mut self.ap {
                x = a.tick(x);
            }

            let mut outs = [0.0f32; LINES];
            for ((line, o), base) in self.lines.iter_mut().zip(outs.iter_mut()).zip(BASE.iter()) {
                line.len += (base * self.size * scale - line.len) * 0.0005;
                let v = line.read(line.len);
                let g = 10f32.powf(-3.0 * line.len / (self.rt60.max(0.1) * self.rate));
                line.damp += (v - line.damp) * self.damp_k;
                *o = line.damp * g;
            }
            let sum = outs.iter().sum::<f32>() * 0.5;
            for (f, o) in fb.iter_mut().zip(outs.iter()) {
                *f = sum - o;
            }
            for (line, f) in self.lines.iter_mut().zip(fb.iter()) {
                let w = line.w;
                put(&mut line.buf, w, f + x * 0.35);
                line.w = (w + 1) % LINE_CAP;
            }
            let (a, b, c, d) = (outs[0], outs[1], outs[2], outs[3]);
            *l += (a - b + c - d) * 0.5 * self.wet;
            *r += (a + b - c - d) * 0.5 * self.wet;
        }
    }
}
