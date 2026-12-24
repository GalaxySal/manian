//! Mixer and synthesis. The mixer lives on the device thread; the game only sends messages.
use crate::ffi;
use crate::math::*;
use crate::music::{self, Track};
use crate::radio::OnAir;
use crate::voice;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

pub const RATE: f32 = 48000.0;
const SHOTS: &[u8] = include_bytes!("../assets/shots.bin");
pub type Clip = Arc<Vec<f32>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Snd {
    Shot0,
    Shot1,
    Shot2,
    Shot3,
    Shot4,
    Shot5,
    StepHard,
    StepSoft,
    StepWood,
    StepGravel,
    Metal,
    Crash,
    Glass,
    Punch,
    CarDoor,
    Door,
    Click,
    Tick,
    Cash,
    Reload,
    Empty,
    Boom,
    Ricochet,
    Flush,
    Lift,
    Thunder,
    Breath,
    Switch,
    Splash,
    Stroke,
    Bubble,
    Bell,
    Snip,
    Clipper,
    Wings,
    Purr,
    Reap,
    Pour,
    Sip,
    Clink,
    Ring,
    Moo,
    Bleat,
    Cluck,
    Bark,
    Milk,
    /// A stag in the hills, and a fox at night.
    Bellow,
    Yap,
    /// Football: the ball, the referee, and the stands.
    Kick,
    Whistle,
    Whistles,
    Cheer,
    Gasp,
    /// Curtain rings along a rail, cloth on its own, the beads of a blind and falling slats.
    Rail,
    Cloth,
    Chain,
    Slats,
    /// Air let out of the brakes, and a trailer locking on.
    Hiss,
    Clunk,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Loop {
    Wind,
    City,
    Sea,
    Rain,
    Insects,
    Skid,
    Tap,
    Stove,
    Fire,
    Freewheel,
    /// Air moved by blades, and a drum going round.
    Blades,
    Drum,
    /// Winch and cables of a lift.
    Winch,
    /// Thousands of people waiting for a goal.
    Crowd,
    /// The cooling unit of a trailer.
    Reefer,
    Count,
}
#[derive(Clone, Copy, Default)]
pub struct Engine {
    pub id: u32,
    pub pos: V3,
    pub rpm: f32,
    pub load: f32,
    pub size: f32,
    pub siren: bool,
    pub horn: bool,
    pub speed: f32,
    pub own: bool,
}
#[derive(Clone, Default)]
pub struct Frame {
    pub ear: Xf,
    pub engines: Vec<Engine>,
    pub loops: [f32; Loop::Count as usize],
    pub indoor: f32,
    pub volume: [f32; 3],
    pub score: [f32; music::BEDS],
    pub radio: Radio,
    /// Where the person talking is; nowhere for a voice on the phone.
    pub mouth: Option<V3>,
}
/// The receiver being heard: what it is tuned to, how loud, and how small its speaker is.
#[derive(Clone, Copy, Default)]
pub struct Radio {
    pub on: Option<OnAir>,
    pub gain: f32,
    pub thin: f32,
    /// A news programme: bulletins only, no songs.
    pub news: bool,
    /// Where the speakers stand, if they are not all around, and how much a wall takes off the top.
    pub from: Option<V3>,
    pub dull: f32,
}
enum Msg {
    Speak(Option<Clip>),
    Said(Clip, V3, f32),
    Tone(Clip),
    Flash(Clip),
    Play(Snd, Option<V3>, f32, f32),
    Frame(Box<Frame>),
    Song(OnAir, music::Clip),
    Score(Track, music::Clip),
    Sting(Track),
}

static LINK: OnceLock<mpsc::Sender<Msg>> = OnceLock::new();
static BOOTH: OnceLock<mpsc::Sender<(OnAir, bool)>> = OnceLock::new();
/// The song the mixer holds, counted from one.
static HELD: AtomicU32 = AtomicU32::new(0);
static LEVEL: AtomicU32 = AtomicU32::new(0);
#[cfg(feature = "probe")]
pub const ALL: [Snd; 59] = [
    Snd::Shot0,
    Snd::Shot1,
    Snd::Shot2,
    Snd::Shot3,
    Snd::Shot4,
    Snd::Shot5,
    Snd::StepHard,
    Snd::StepSoft,
    Snd::StepWood,
    Snd::StepGravel,
    Snd::Metal,
    Snd::Crash,
    Snd::Glass,
    Snd::Punch,
    Snd::CarDoor,
    Snd::Door,
    Snd::Click,
    Snd::Tick,
    Snd::Cash,
    Snd::Reload,
    Snd::Empty,
    Snd::Boom,
    Snd::Ricochet,
    Snd::Flush,
    Snd::Lift,
    Snd::Thunder,
    Snd::Breath,
    Snd::Switch,
    Snd::Splash,
    Snd::Stroke,
    Snd::Bubble,
    Snd::Bell,
    Snd::Snip,
    Snd::Clipper,
    Snd::Wings,
    Snd::Purr,
    Snd::Reap,
    Snd::Pour,
    Snd::Sip,
    Snd::Clink,
    Snd::Ring,
    Snd::Moo,
    Snd::Bleat,
    Snd::Cluck,
    Snd::Bark,
    Snd::Milk,
    Snd::Bellow,
    Snd::Yap,
    Snd::Kick,
    Snd::Whistle,
    Snd::Whistles,
    Snd::Cheer,
    Snd::Gasp,
    Snd::Rail,
    Snd::Cloth,
    Snd::Chain,
    Snd::Slats,
    Snd::Hiss,
    Snd::Clunk,
];
/// Everything sent to the device since the probe last emptied it.
#[cfg(feature = "probe")]
pub static TAP: Mutex<Vec<f32>> = Mutex::new(Vec::new());
static MIXER: Mutex<Option<Mixer>> = Mutex::new(None);

/// Loudness of the television's music programme.
pub fn level() -> f32 {
    f32::from_bits(LEVEL.load(Ordering::Relaxed))
}
pub fn play(s: Snd, at: V3, gain: f32) {
    vary(s, at, gain, 1.0);
}
pub fn vary(s: Snd, at: V3, gain: f32, pitch: f32) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Play(s, Some(at), gain, pitch));
    }
}
pub fn ui(s: Snd) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Play(s, None, 0.5, 1.0));
    }
}
/// Plays a short closing phrase once over everything else.
pub fn sting(t: Track) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Sting(t));
    }
}
/// Asks the booth for a song; it answers once the song is composed.
pub fn tune(on: OnAir) {
    if let Some(l) = BOOTH.get() {
        let _ = l.send((on, true));
    }
}
/// Has the booth compose a song that will be wanted later.
pub fn warm(on: OnAir) {
    static LAST: AtomicU32 = AtomicU32::new(0);
    if LAST.swap(tag(on), Ordering::Relaxed) != tag(on)
        && let Some(l) = BOOTH.get()
    {
        let _ = l.send((on, false));
    }
}
fn tag(on: OnAir) -> u32 {
    (on.station * 16 + on.song + 1) as u32
}
/// Whether the song has been composed and is in the mixer.
pub fn ready(on: OnAir) -> bool {
    HELD.load(Ordering::Relaxed) == tag(on)
}
/// Starts a line of dialogue, or cuts the current one short.
pub fn speak(c: Option<Clip>) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Speak(c));
    }
}
/// A recorded voice coming out of something in the room.
pub fn voice_at(c: Clip, at: V3, gain: f32) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Said(c, at, gain));
    }
}
/// Plays a sound made elsewhere at the mixer's rate, right at the ear.
pub fn tone(c: Clip) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Tone(c));
    }
}
/// Breaks into whatever the radio or television is playing.
pub fn flash(c: Clip) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Flash(c));
    }
}
pub fn frame(f: Frame) {
    if let Some(l) = LINK.get() {
        let _ = l.send(Msg::Frame(Box::new(f)));
    }
}

struct Voice {
    clip: Clip,
    at: f32,
    rate: f32,
    gain: f32,
    pos: Option<V3>,
    lp: f32,
    wait: f32,
    speech: bool,
}
#[derive(Default)]
struct Motor {
    e: Engine,
    live: bool,
    gain: f32,
    rpm: f32,
    load: f32,
    phase: f32,
    noise: f32,
    lp: f32,
    siren: f32,
    siren_phase: f32,
    horn: [f32; 2],
    horn_gain: f32,
    siren_gain: f32,
}
struct Reverb {
    comb: [(Vec<f32>, usize, f32); 6],
    pass: [(Vec<f32>, usize); 4],
}
/// State of the radio's tone and level.
#[derive(Default)]
struct Speaker {
    gain: f32,
    low: [f32; 2],
    high: [f32; 2],
}
struct Mixer {
    rx: mpsc::Receiver<Msg>,
    clips: Vec<Clip>,
    loops: Vec<(Clip, usize, f32)>,
    voices: Vec<Voice>,
    motors: Vec<Motor>,
    score: Vec<(music::Clip, usize, f32)>,
    sting: Option<(Track, usize)>,
    frame: Frame,
    song: (Option<OnAir>, music::Clip, usize),
    speaker: Speaker,
    /// The bulletin on the air and how far it has been read, in seconds.
    flash: (Clip, f32),
    /// How far music steps back for a voice.
    hush: f32,
    reverb: Reverb,
    rng: u32,
    duck: f32,
    limit: f32,
}

fn noise1(r: &mut u32) -> f32 {
    *r ^= *r << 13;
    *r ^= *r >> 17;
    *r ^= *r << 5;
    (*r >> 8) as f32 / 8_388_608.0 - 1.0
}

impl Mixer {
    fn place(ear: &Xf, p: V3, near: f32) -> (f32, f32, f32) {
        let d = p - ear.t;
        let l = d.len();
        let g = 1.0 / (1.0 + (l / near).powf(1.6));
        let side = if l > 0.3 { d.dot(ear.x) / l } else { 0.0 } * smooth(0.0, 2.5, l);
        let a = (side * 0.8 + 1.0) * PI * 0.25;
        (g * a.cos(), g * a.sin(), (1.0 - l / 420.0).clamp(0.06, 1.0))
    }
    fn play_score(&mut self, out: &mut [f32], volume: f32) {
        const UNIT: f32 = 1.0 / 32768.0;
        let sting = self.sting.and_then(|(t, at)| self.score.get(t as usize).map(|s| (s.0.clone(), at)));
        let hush = if sting.is_some() { 0.25 } else { 1.0 };
        let frames = out.len() / 2;
        // Both chase layers read from one position, so the drums join on the beat.
        let shared = self.score.get(Track::Tense as usize).map_or(0, |s| s.1);
        for (i, (c, at, g)) in self.score.iter_mut().enumerate().take(music::BEDS) {
            let goal = self.frame.score.at(i) * volume * hush;
            if i == Track::Action as usize {
                *at = shared;
            }
            if c.is_empty() || (goal < 0.0005 && *g < 0.0005) {
                *at = 0;
                continue;
            }
            let rate = if i >= Track::Tense as usize { 0.00005 } else { 0.000_02 };
            for o in out.as_chunks_mut::<2>().0 {
                *g += (goal - *g) * rate;
                let s = c.at(*at);
                *at = (*at + 1) % c.len();
                o[0] += f32::from(s[0]) * UNIT * *g;
                o[1] += f32::from(s[1]) * UNIT * *g;
            }
        }
        if let Some((c, at)) = sting {
            for (o, s) in out.as_chunks_mut::<2>().0.iter_mut().zip(c.iter().skip(at)) {
                o[0] += f32::from(s[0]) * UNIT * volume;
                o[1] += f32::from(s[1]) * UNIT * volume;
            }
            self.sting = self.sting.map(|(t, at)| (t, at + frames)).filter(|s| s.1 < c.len());
        }
    }
    fn fill(&mut self, out: &mut [f32]) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Play(s, pos, gain, pitch) => {
                    if let Some(c) = self.clips.get(s as usize) {
                        if self.voices.len() > 40 {
                            self.voices.swap_remove(0);
                        }
                        let far = pos.map_or(0.0, |p| (p - self.frame.ear.t).len());
                        if (s as usize) < 6 || s == Snd::Boom {
                            self.duck = self.duck.max((1.0 - far / 60.0).clamp(0.0, 0.6));
                        }
                        self.voices.push(Voice { clip: c.clone(), at: 0.0, rate: pitch, gain, pos, lp: 0.0, wait: far / 343.0 * RATE, speech: false });
                    }
                }
                Msg::Speak(c) => {
                    self.voices.retain(|v| !v.speech);
                    self.voices.extend(c.map(|clip| Voice { clip, at: 0.0, rate: voice::RATE / RATE, gain: 1.0, pos: None, lp: 0.0, wait: 0.0, speech: true }));
                }
                Msg::Said(clip, at, gain) => self.voices.push(Voice { clip, at: 0.0, rate: voice::RATE / RATE, gain, pos: Some(at), lp: 0.0, wait: 0.0, speech: false }),
                Msg::Tone(clip) => self.voices.push(Voice { clip, at: 0.0, rate: 1.0, gain: 0.5, pos: None, lp: 0.0, wait: 0.0, speech: false }),
                Msg::Flash(c) => self.flash = (c, -0.6),
                Msg::Frame(f) => {
                    self.frame = *f;
                    for m in &mut self.motors {
                        m.live = false;
                    }
                    for e in &self.frame.engines {
                        let slot = self.motors.iter().position(|m| m.e.id == e.id && m.gain > 0.0).or_else(|| self.motors.iter().position(|m| !m.live && m.gain <= 0.001));
                        if let Some(m) = slot.and_then(|i| self.motors.get_mut(i)) {
                            if m.gain <= 0.001 {
                                m.rpm = e.rpm;
                            }
                            m.e = *e;
                            m.live = true;
                            m.gain = m.gain.max(0.002);
                        }
                    }
                }
                Msg::Score(t, c) => {
                    if let Some(s) = self.score.get_mut(t as usize) {
                        s.0 = c;
                    }
                }
                Msg::Sting(t) => self.sting = Some((t, 0)),
                Msg::Song(on, c) => {
                    self.song = (Some(on), c, usize::MAX);
                    HELD.store(tag(on), Ordering::Relaxed);
                }
            }
        }
        out.fill(0.0);
        let frames = out.len() / 2;
        let [master, fx, music] = self.frame.volume;
        let ear = self.frame.ear;
        let inside = self.frame.indoor;
        let mut send = vec![0.0f32; frames];
        for v in &mut self.voices {
            if v.speech {
                v.pos = self.frame.mouth;
            }
            let near = if v.speech {
                9.0
            } else if v.clip.len() > 60000 {
                26.0
            } else {
                7.0
            };
            let (l, r, bright) = v.pos.map_or((0.7, 0.7, 1.0), |p| Self::place(&ear, p, near));
            let gain = v.gain * fx;
            for (o, s) in out.as_chunks_mut::<2>().0.iter_mut().zip(send.iter_mut()) {
                if v.wait > 0.0 {
                    v.wait -= 1.0;
                    continue;
                }
                let i = v.at as usize;
                let (a, b) = (v.clip.at(i), v.clip.at(i + 1));
                let x = lerp(a, b, v.at - i as f32);
                v.lp += (x - v.lp) * bright;
                v.at += v.rate;
                let x = v.lp * gain;
                let [ol, or] = o;
                *ol += x * l;
                *or += x * r;
                if v.pos.is_some() {
                    *s += x * (l + r) * 0.5;
                }
            }
        }
        self.voices.retain(|v| (v.at as usize) < v.clip.len());
        for m in &mut self.motors {
            if m.gain <= 0.0005 && !m.live {
                continue;
            }
            let goal = f32::from(m.live);
            let (l, r, bright) = if m.e.own { (0.62, 0.62, 1.0 - inside * 0.6) } else { Self::place(&ear, m.e.pos, 7.5) };
            let size = m.e.size;
            let running = m.e.rpm > 1.0;
            for (o, s) in out.as_chunks_mut::<2>().0.iter_mut().zip(send.iter_mut()) {
                m.gain += (goal - m.gain) * 0.00012;
                m.rpm += (m.e.rpm - m.rpm) * 0.00035;
                m.load += (m.e.load - m.load) * 0.0006;
                let mut x = 0.0;
                if running {
                    let f = m.rpm / 60.0 * 0.5 / (0.7 + size * 0.5);
                    m.phase += f / RATE;
                    if m.phase >= 1.0 {
                        m.phase -= 1.0;
                    }
                    let mut p = 0.0;
                    for (k, off) in [0.0f32, 0.252, 0.497, 0.755].iter().enumerate() {
                        let t = (m.phase + off).fract();
                        let e = (-t * 15.0).exp();
                        p += e * (t * TAU * (6.0 + size * 1.5)).sin() * [1.0, 0.86, 0.95, 0.8].at(k);
                    }
                    let hum = (m.phase * TAU * 4.0).sin() * 0.24 + (m.phase * TAU * 2.0).sin() * 0.2 + (m.phase * TAU * 8.0).sin() * 0.07;
                    let n = noise1(&mut self.rng);
                    m.noise += (n - m.noise) * 0.22;
                    let raw = p * (0.5 + m.load * 0.55) + hum + m.noise * (0.05 + m.load * 0.1 * p.abs());
                    let cut = 0.05 + m.load * 0.16 + m.rpm / 7000.0 * 0.12;
                    m.lp += (raw.clamp(-1.6, 1.6) - m.lp) * cut * bright;
                    x = m.lp * (0.3 + m.load * 0.42 + m.rpm / 7000.0 * 0.16);
                    x += m.noise * (m.e.speed / 40.0).min(1.0).powi(2) * 0.22;
                }
                let hg = f32::from(m.e.horn && m.live);
                m.horn_gain += (hg - m.horn_gain) * 0.004;
                if m.horn_gain > 0.002 {
                    let [a, b] = &mut m.horn;
                    *a = (*a + (392.0 - size * 60.0) / RATE).fract();
                    *b = (*b + (494.0 - size * 70.0) / RATE).fract();
                    x += ((*a * TAU).sin() * 2.6).tanh() * 0.2 * m.horn_gain + ((*b * TAU).sin() * 2.6).tanh() * 0.18 * m.horn_gain;
                }
                let sg = f32::from(m.e.siren && m.live);
                m.siren_gain += (sg - m.siren_gain) * 0.0008;
                if m.siren_gain > 0.002 {
                    m.siren = (m.siren + 1.0 / (RATE * 3.4)).fract();
                    let sweep = 0.5 - 0.5 * (m.siren * TAU).cos();
                    m.siren_phase = (m.siren_phase + lerp(560.0, 1240.0, sweep) / RATE).fract();
                    x += ((m.siren_phase * TAU).sin() * 1.8).tanh() * 0.55 * m.siren_gain * bright;
                }
                let x = x * m.gain * fx;
                let [ol, or] = o;
                *ol += x * l;
                *or += x * r;
                *s += x * (l + r) * 0.16;
            }
            if !m.live && m.gain < 0.001 {
                m.gain = 0.0;
            }
        }
        for (i, (c, at, g)) in self.loops.iter_mut().enumerate() {
            let goal = self.frame.loops.at(i) * fx;
            if c.is_empty() || (goal < 0.0005 && *g < 0.0005) {
                continue;
            }
            let half = c.len() / 2;
            for o in out.as_chunks_mut::<2>().0 {
                *g += (goal - *g) * 0.00015;
                let a = c.at(*at) * *g;
                let b = c.at((*at + half) % c.len()) * *g;
                *at = (*at + 1) % c.len();
                let [ol, or] = o;
                *ol += a;
                *or += b;
            }
        }
        let quiet = if self.voices.iter().any(|v| v.speech) { 0.4 } else { 1.0 };
        self.hush += (quiet - self.hush) * 0.06;
        let music = music * self.hush;
        self.play_radio(out, music);
        self.play_score(out, music);
        let wet = 0.1 + inside * 0.16;
        for (o, s) in out.as_chunks_mut::<2>().0.iter_mut().zip(&send) {
            let (l, r) = self.reverb.run(*s);
            self.duck *= 0.99996;
            let [ol, or] = o;
            let (a, b) = ((*ol * (1.0 - self.duck * 0.25) + l * wet) * master, (*or * (1.0 - self.duck * 0.25) + r * wet) * master);
            let peak = a.abs().max(b.abs());
            self.limit = if peak * self.limit > 0.92 { 0.92 / peak } else { (self.limit + 0.00002).min(1.0) };
            *ol = a * self.limit;
            *or = b * self.limit;
        }
    }
}
impl Mixer {
    /// The song on the air, or hiss while the station is still being found.
    fn play_radio(&mut self, out: &mut [f32], music: f32) {
        let r = self.frame.radio;
        let (key, clip, at) = &mut self.song;
        let tuned = r.on.is_some_and(|a| key.is_some_and(|k| k.same(a)));
        if let Some(on) = r.on.filter(|_| tuned) {
            let now = (on.at * RATE) as usize;
            if at.abs_diff(now) > RATE as usize / 2 {
                *at = now;
            }
        }
        let goal = if r.on.is_some() || r.news { r.gain * music } else { 0.0 };
        let s = &mut self.speaker;
        if goal < 0.0005 && s.gain < 0.0005 {
            LEVEL.store(0, Ordering::Relaxed);
            self.flash.0 = Arc::default();
            return;
        }
        // A pocket set has no bass and little treble; a car's four speakers have more of both.
        let (lo, hi) = (lerp(0.004, 0.05, r.thin), lerp(lerp(0.75, 0.3, r.thin), 0.05, r.dull));
        // Heard from one place in the room, the nearer ear gets more of it.
        let side = r.from.map_or([1.0; 2], |p| {
            let (l, r, _) = Self::place(&self.frame.ear, p, 9.0);
            let k = 1.414 / l.hypot(r).max(1e-6);
            [l * k, r * k]
        });
        let mut loud = 0.0f32;
        let frames = out.len() / 2;
        for o in out.as_chunks_mut::<2>().0 {
            s.gain += (goal - s.gain) * 0.0004;
            let (read, t) = &mut self.flash;
            let live = *t < read.len() as f32 / voice::RATE;
            let k = t.max(0.0) * voice::RATE;
            let say = if live && *t >= 0.0 { lerp(read.at(k as usize), read.at(k as usize + 1), k.fract()) * 0.8 } else { 0.0 };
            *t += 1.0 / RATE;
            let x = if r.news {
                [0.0; 2]
            } else if tuned {
                let x = clip.get(*at).copied().unwrap_or_default().map(|v| f32::from(v) / 32768.0);
                *at = at.saturating_add(1);
                x
            } else {
                [if r.on.is_some_and(|o| o.station == crate::radio::LOFI) { 0.0 } else { noise1(&mut self.rng) * 0.07 }; 2]
            };
            let x = x.map(|v| v * if live { 0.2 } else { 1.0 } + say);
            for ((((x, low), high), o), k) in x.into_iter().zip(&mut s.low).zip(&mut s.high).zip(o).zip(side) {
                *low += (x - *low) * lo;
                *high += (x - *low - *high) * hi;
                loud += high.abs();
                *o += *high * s.gain * k;
            }
        }
        LEVEL.store((loud / frames.max(1) as f32 * 0.5).to_bits(), Ordering::Relaxed);
    }
}
impl Reverb {
    fn new() -> Self {
        let c = |n: usize| (vec![0.0; n], 0, 0.0);
        Self { comb: [c(1687), c(1931), c(2203), c(2473), c(2741), c(3011)], pass: [(vec![0.0; 347], 0), (vec![0.0; 113], 0), (vec![0.0; 389], 0), (vec![0.0; 127], 0)] }
    }
    fn run(&mut self, x: f32) -> (f32, f32) {
        let mut out = [0.0f32; 2];
        for (k, (b, i, lp)) in self.comb.iter_mut().enumerate() {
            let y = b.at(*i);
            *lp += (y - *lp) * 0.42;
            put(b, *i, x + *lp * 0.83);
            *i = (*i + 1) % b.len();
            if let Some(o) = out.get_mut(k % 2) {
                *o += y * 0.33;
            }
        }
        for (k, (b, i)) in self.pass.iter_mut().enumerate() {
            if let Some(o) = out.get_mut(k / 2) {
                let y = b.at(*i);
                let v = *o + y * 0.55;
                put(b, *i, v);
                *o = y - v * 0.55;
                *i = (*i + 1) % b.len();
            }
        }
        (out[0], out[1])
    }
}

extern "C" fn device(ptr: *mut f32, frames: u32) {
    if ptr.is_null() || frames == 0 {
        return;
    }
    // SAFETY: the platform layer passes its own interleaved stereo buffer of `frames` frames.
    let out = unsafe { ffi::audio_slice(ptr, frames) };
    match MIXER.try_lock() {
        Ok(mut g) => match g.as_mut() {
            Some(m) => {
                m.fill(out);
                #[cfg(feature = "probe")]
                if let Ok(mut t) = TAP.lock()
                    && t.len() < 48000 * 2 * 30
                {
                    t.extend_from_slice(out);
                }
            }
            None => out.fill(0.0),
        },
        Err(_) => out.fill(0.0),
    }
}

fn synth(len: f32, f: impl FnMut(f32) -> f32) -> Vec<f32> {
    let n = (len * RATE) as usize;
    let mut f = f;
    (0..n).map(|i| f(i as f32 / RATE)).collect()
}
struct Tone {
    r: u32,
    a: f32,
    b: f32,
}
impl Tone {
    fn new(seed: u32) -> Self {
        Self { r: hash(seed) | 1, a: 0.0, b: 0.0 }
    }
    fn white(&mut self) -> f32 {
        noise1(&mut self.r)
    }
    /// Noise band between two one-pole corners.
    fn band(&mut self, lo: f32, hi: f32) -> f32 {
        let x = self.white();
        self.a += (x - self.a) * (hi * TAU / RATE).min(1.0);
        self.b += (self.a - self.b) * (lo * TAU / RATE).min(1.0);
        self.a - self.b
    }
}
fn hit(t: f32, at: f32, decay: f32) -> f32 {
    if t < at { 0.0 } else { (-(t - at) * decay).exp() * ((t - at) * 1500.0).min(1.0) }
}
fn ring(t: f32, at: f32, modes: &[(f32, f32, f32)]) -> f32 {
    if t < at { 0.0 } else { modes.iter().map(|(f, a, d)| ((t - at) * f * TAU).sin() * a * (-(t - at) * d).exp()).sum() }
}

/// Air bubbles closing: short tones that rise in pitch.
fn drops(t: f32, seed: u32, count: u32, span: f32) -> f32 {
    let one = |i: u32| {
        let u = |k: u32| unit(hash(seed * 1000 + i * 7 + k));
        let x = t - u(0) * span;
        let f = 320.0 + 900.0 * u(1) * u(1);
        if x < 0.0 { 0.0 } else { (x * f * (1.0 + x * 5.0) * TAU).sin() * (x * 400.0).min(1.0) * (-x * (24.0 + 40.0 * u(2))).exp() * (0.1 + 0.25 * u(3)) }
    };
    (0..count).map(one).sum()
}

/// An animal's voice: a rough buzz at pitch `f` shaped by the resonances of its throat.
fn throat(len: f32, seed: u32, air: f32, throat: [(f32, f32, f32); 3], mut f: impl FnMut(f32) -> f32, mut open: impl FnMut(f32) -> f32) -> Vec<f32> {
    let mut n = Tone::new(seed);
    let (mut w, mut s) = (0.0f32, [[0.0f32; 2]; 3]);
    synth(len, move |t| {
        w = (w + f(t) * (1.0 + 0.012 * noise(t * 60.0, 0.5, seed, 0)) / RATE).fract();
        let buzz = (1.0 - w * 2.0) * (1.0 - air) * 0.5 + n.white() * air * 0.5;
        let mut out = 0.0;
        for (s, (at, wide, gain)) in s.iter_mut().zip(throat) {
            let r = (-PI * wide / RATE).exp();
            let y = buzz * (1.0 - r) + 2.0 * r * (TAU * at / RATE).cos() * s[0] - r * r * s[1];
            *s = [y, s[0]];
            out += y * gain;
        }
        (out * open(t)).tanh()
    })
}

fn clips() -> Vec<Clip> {
    let mut out: Vec<Clip> = Vec::new();
    let own = std::fs::read("mods/shots.bin").ok();
    let mut b = own.as_deref().unwrap_or(SHOTS).get(4..).unwrap_or_default();
    for _ in 0..6 {
        let Some((head, rest)) = b.split_first_chunk::<4>() else { break };
        let n = u32::from_le_bytes(*head) as usize * 2;
        let (data, next) = rest.split_at_checked(n).unwrap_or((rest, &[]));
        out.push(Arc::new(data.as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0).collect()));
        b = next;
    }
    out.resize(6, Arc::default());
    let step = |lo: f32, hi: f32, thump: f32, body: f32, grit: f32| {
        let mut n = Tone::new((lo + hi) as u32);
        let mut g = Tone::new(9);
        synth(0.26, move |t| {
            let heel = n.band(lo, hi) * (hit(t, 0.0, 60.0) + 0.6 * hit(t, 0.055, 42.0));
            let grains = if g.white().abs() > 0.985 { grit } else { 0.0 } * hit(t, 0.01, 16.0);
            heel * body + (t * 88.0 * TAU).sin() * hit(t, 0.0, 55.0) * thump + grains
        })
    };
    let metal = [(312.0, 0.5, 16.0), (527.0, 0.4, 19.0), (893.0, 0.35, 22.0), (1430.0, 0.22, 28.0), (2210.0, 0.16, 34.0)];
    let door = |f: f32, late: f32| {
        let mut n = Tone::new(f as u32);
        synth(0.4, move |t| n.band(80.0, 900.0) * (hit(t, 0.0, 45.0) + 1.4 * hit(t, late, 30.0)) * 1.6 + (t * f * TAU).sin() * hit(t, late, 26.0) * 0.6)
    };
    let list: Vec<Vec<f32>> = vec![
        step(240.0, 2600.0, 0.3, 1.5, 0.0),
        step(120.0, 900.0, 0.32, 1.7, 0.1),
        step(160.0, 1500.0, 0.6, 1.4, 0.0),
        step(500.0, 5200.0, 0.18, 0.9, 0.5),
        {
            let mut n = Tone::new(21);
            synth(0.6, move |t| ring(t, 0.0, &metal) * 0.6 + n.band(300.0, 4200.0) * hit(t, 0.0, 34.0) * 1.2)
        },
        {
            let mut n = Tone::new(22);
            let mut m = Tone::new(23);
            synth(1.3, move |t| {
                let crunch = n.band(120.0, 1900.0) * (hit(t, 0.0, 9.0) + 0.7 * hit(t, 0.07, 12.0) + 0.5 * hit(t, 0.16, 10.0)) * 2.2;
                let debris = if m.white() > 0.996 { m.white() } else { 0.0 } * hit(t, 0.1, 4.0);
                (crunch + (t * 52.0 * TAU).sin() * hit(t, 0.0, 12.0) + ring(t, 0.015, &metal) * 0.4 + debris * 0.8).tanh()
            })
        },
        {
            let mut m = Tone::new(24);
            let mut hits: Vec<(f32, f32, f32)> = Vec::new();
            for i in 0..46 {
                let u = unit(hash(i + 400));
                hits.push((u * u * 0.6, 2400.0 + 5200.0 * unit(hash(i + 900)), 0.24 * unit(hash(i + 77))));
            }
            synth(0.9, move |t| m.band(1800.0, 9000.0) * hit(t, 0.0, 22.0) * 1.2 + hits.iter().map(|(at, f, a)| ring(t, *at, &[(*f, *a, 38.0), (*f * 1.51, *a * 0.6, 50.0)])).sum::<f32>())
        },
        {
            let mut n = Tone::new(25);
            synth(0.3, move |t| (n.band(90.0, 1300.0) * hit(t, 0.0, 40.0) * 2.0 + (t * (110.0 - t * 160.0) * TAU).sin() * hit(t, 0.0, 26.0)).tanh())
        },
        door(74.0, 0.03),
        door(128.0, 0.13),
        synth(0.05, |t| (t * 1900.0 * TAU).sin() * hit(t, 0.0, 130.0) * 0.4),
        synth(0.03, |t| (t * 980.0 * TAU).sin() * hit(t, 0.0, 190.0) * 0.4),
        synth(0.55, |t| ring(t, 0.0, &[(2093.0, 0.24, 9.0), (4186.0, 0.1, 14.0)]) + ring(t, 0.09, &[(2637.0, 0.28, 7.0), (5274.0, 0.1, 12.0)])),
        {
            let mut n = Tone::new(26);
            synth(1.1, move |t| {
                n.band(900.0, 5200.0) * (hit(t, 0.0, 60.0) + 1.3 * hit(t, 0.46, 55.0) + hit(t, 0.86, 48.0) + 0.9 * hit(t, 0.95, 60.0)) * 1.1
                    + ring(t, 0.46, &[(1240.0, 0.2, 40.0)])
                    + ring(t, 0.95, &[(1710.0, 0.2, 45.0)])
            })
        },
        {
            let mut n = Tone::new(27);
            synth(0.1, move |t| n.band(1500.0, 6000.0) * hit(t, 0.0, 95.0) + ring(t, 0.0, &[(2300.0, 0.25, 70.0)]))
        },
        {
            let mut n = Tone::new(28);
            let mut m = Tone::new(29);
            synth(2.8, move |t| (n.band(20.0, 420.0) * hit(t, 0.0, 2.2) * 6.0 + m.band(200.0, 3000.0) * hit(t, 0.0, 9.0) * 1.5 + (t * (58.0 - t * 9.0) * TAU).sin() * hit(t, 0.0, 3.0) * 1.2).tanh())
        },
        {
            let mut n = Tone::new(30);
            synth(0.5, move |t| ((t * (3300.0 - t * 2600.0)) * TAU).sin() * hit(t, 0.004, 8.0) * 0.2 + n.band(1200.0, 7000.0) * hit(t, 0.0, 70.0))
        },
        {
            let mut n = Tone::new(31);
            synth(4.0, move |t| n.band(180.0, 1500.0 + 900.0 * (t * 9.0).sin()) * smooth(0.0, 0.25, t) * (1.0 - smooth(2.4, 4.0, t)) * 1.3)
        },
        {
            let mut n = Tone::new(32);
            synth(2.4, move |t| ((t * 96.0 * TAU).sin() * 0.25 + n.band(60.0, 420.0)) * smooth(0.0, 0.4, t) * (1.0 - smooth(1.9, 2.2, t)) + ring(t, 2.0, &[(1318.0, 0.25, 7.0)]))
        },
        {
            let mut n = Tone::new(33);
            synth(5.5, move |t| (n.band(18.0, 160.0 + 260.0 * (-t).exp()) * (hit(t, 0.05, 0.8) + 0.7 * hit(t, 0.9, 1.1) + 0.5 * hit(t, 1.8, 0.9)) * 6.0).tanh())
        },
        {
            let mut n = Tone::new(34);
            synth(0.5, move |t| n.band(500.0, 2400.0) * (smooth(0.0, 0.09, t) * (1.0 - smooth(0.12, 0.45, t))) * 0.5)
        },
        {
            let mut n = Tone::new(35);
            synth(0.06, move |t| n.band(900.0, 4200.0) * hit(t, 0.0, 120.0) * 1.2)
        },
        {
            let mut n = Tone::new(36);
            let mut m = Tone::new(37);
            synth(1.5, move |t| (n.band(110.0, 900.0) * hit(t, 0.0, 7.0) * 2.6 + m.band(900.0, 5200.0) * smooth(0.0, 0.06, t) * (-t * 3.6).exp() * 0.8 + drops(t, 50, 26, 1.1) * 0.5).tanh())
        },
        {
            let mut n = Tone::new(38);
            synth(0.75, move |t| n.band(260.0, 2100.0) * smooth(0.0, 0.1, t) * (1.0 - smooth(0.14, 0.7, t)) * 0.9 + drops(t, 90, 12, 0.6) * 0.4)
        },
        synth(0.9, |t| drops(t, 130, 15, 0.7)),
        synth(1.3, |t| {
            let modes = [(2380.0, 0.3, 4.2), (2391.0, 0.24, 3.8), (4710.0, 0.14, 7.0), (7120.0, 0.06, 12.0)];
            ring(t, 0.0, &modes) + ring(t, 0.13, &modes) * 0.9
        }),
        {
            // Blades sliding shut, then the click of the shanks.
            let mut n = Tone::new(52);
            synth(0.2, move |t| {
                n.band(2600.0, 9000.0) * smooth(0.0, 0.05, t) * (1.0 - smooth(0.06, 0.1, t)) * 0.55
                    + n.band(1800.0, 7000.0) * hit(t, 0.085, 90.0) * 0.8
                    + ring(t, 0.085, &[(3350.0, 0.16, 45.0), (5120.0, 0.1, 60.0)])
            })
        },
        {
            let mut n = Tone::new(53);
            synth(1.35, move |t| {
                let hum = (1..6).map(|k| (t * 100.0 * k as f32 * TAU).sin() * [0.0, 0.3, 0.22, 0.12, 0.1, 0.05].at(k)).sum::<f32>();
                let bite = 0.7 + 0.3 * (t * 7.0).sin();
                (hum * bite + n.band(1500.0, 6000.0) * 0.22 * bite) * smooth(0.0, 0.06, t) * (1.0 - smooth(1.22, 1.35, t)) * 0.8
            })
        },
        {
            // A flock clapping up: many beats, each bird a little off the others.
            let mut n = Tone::new(54);
            synth(1.6, move |t| {
                let beat: f32 = (0..5).map(|k| ((t * (6.1 + k as f32 * 0.37) + k as f32 * 0.21).fract() * -9.0).exp()).sum();
                n.band(420.0, 3600.0) * beat * 0.7 * smooth(0.0, 0.05, t) * (-t * 1.9).exp()
            })
        },
        {
            let mut n = Tone::new(55);
            synth(3.2, move |t| {
                // In and out breaths sound slightly different.
                let (breath, rate) = ((t * 0.72).fract(), if (t * 0.72).fract() < 0.5 { 26.0 } else { 23.0 });
                let shape = smooth(0.0, 0.08, breath) * (1.0 - smooth(0.92, 1.0, breath)) * (1.0 - 0.5 * hit((breath - 0.5).abs(), 0.0, 40.0));
                let pulse = ((t * rate).fract() * -7.0).exp();
                (n.band(60.0, 480.0) * pulse * 3.2 + (t * rate * 2.0 * TAU).sin() * 0.05) * shape * smooth(0.0, 0.2, t) * (1.0 - smooth(2.8, 3.2, t))
            })
        },
        {
            // A blade through dry stalks, then the handful falling.
            let mut n = Tone::new(56);
            let mut g = Tone::new(57);
            synth(0.62, move |t| {
                let cut = smooth(0.0, 0.09, t) * (1.0 - smooth(0.13, 0.24, t));
                let snap = if g.white().abs() > 0.988 { 0.7 } else { 0.0 } * hit(t, 0.05, 9.0);
                n.band(1400.0, 7600.0) * cut * 0.75 + g.band(900.0, 5200.0) * snap * 1.6 + n.band(500.0, 2600.0) * hit(t, 0.27, 12.0) * 0.35
            })
        },
        {
            // Hot water filling a cup: the note climbs as the air column shortens.
            let mut n = Tone::new(58);
            let mut w = 0.0f32;
            synth(2.6, move |t| {
                w = (w + (520.0 + 620.0 * (t / 2.6).powi(2)) / RATE).fract();
                let on = smooth(0.0, 0.12, t) * (1.0 - smooth(2.35, 2.6, t));
                (n.band(700.0, 4200.0) * 0.26 + (w * TAU).sin() * 0.035 * (0.5 + noise(t * 31.0, 0.5, 58, 0)) + drops(t, 58, 90, 2.4) * 0.5) * on
            })
        },
        {
            // Hot tea taken with a little air, then the swallow.
            let mut n = Tone::new(59);
            synth(0.95, move |t| {
                let draw = smooth(0.0, 0.12, t) * (1.0 - smooth(0.34, 0.44, t));
                let flutter = 0.65 + 0.35 * (t * 47.0 * TAU).sin();
                n.band(1100.0, 4600.0) * draw * flutter * 0.34 + drops(t, 59, 9, 0.36) * 0.3 + ring(t, 0.62, &[(135.0, 0.3, 26.0), (210.0, 0.14, 34.0)])
            })
        },
        // Glass set down on its saucer.
        synth(0.7, |t| {
            ring(t, 0.0, &[(2730.0, 0.2, 13.0), (4180.0, 0.12, 18.0), (6350.0, 0.06, 26.0)]) + ring(t, 0.07, &[(2730.0, 0.08, 15.0), (5020.0, 0.05, 22.0)]) + ring(t, 0.0, &[(310.0, 0.12, 60.0)])
        }),
        // The tune of an old phone through its own small speaker.
        synth(2.4, |t| {
            [0.0, 0.16, 0.32, 0.64, 1.2, 1.36, 1.52, 1.84]
                .iter()
                .zip([659.0, 784.0, 988.0, 880.0, 659.0, 784.0, 988.0, 1175.0])
                .map(|(at, f)| ring(t, *at, &[(f, 0.22, 7.0), (f * 2.0, 0.1, 10.0), (f * 4.0, 0.05, 22.0)]))
                .sum()
        }),
        throat(
            2.1,
            61,
            0.1,
            [(270.0, 70.0, 5.0), (640.0, 110.0, 3.0), (1700.0, 260.0, 0.8)],
            |t| 92.0 + 58.0 * smooth(0.1, 0.9, t) - 34.0 * smooth(1.3, 2.1, t),
            |t| smooth(0.0, 0.25, t) * (1.0 - smooth(1.55, 2.1, t)) * (0.5 + 0.5 * smooth(0.3, 0.8, t)),
        ),
        throat(
            1.0,
            62,
            0.16,
            [(620.0, 120.0, 3.0), (1450.0, 200.0, 2.4), (2700.0, 320.0, 1.2)],
            |t| 235.0 - 30.0 * t + 16.0 * (t * 8.5 * TAU).sin(),
            |t| smooth(0.0, 0.07, t) * (1.0 - smooth(0.7, 1.0, t)) * (0.62 + 0.38 * (t * 8.5 * TAU).sin()),
        ),
        throat(
            1.15,
            63,
            0.3,
            [(900.0, 180.0, 2.6), (1750.0, 260.0, 2.2), (3300.0, 420.0, 0.9)],
            |t| 390.0 + 160.0 * smooth(0.72, 0.86, t),
            |t| [0.0, 0.2, 0.37, 0.52].iter().map(|a| smooth(*a, *a + 0.012, t) * (1.0 - smooth(*a + 0.03, *a + 0.075, t)) * 0.8).sum::<f32>() + smooth(0.7, 0.75, t) * (1.0 - smooth(0.9, 1.12, t)),
        ),
        throat(
            0.85,
            64,
            0.42,
            [(480.0, 130.0, 4.2), (1050.0, 200.0, 2.8), (2300.0, 380.0, 1.0)],
            |t| 205.0 - 330.0 * ((t % 0.42) - 0.05).abs(),
            |t| [0.0, 0.42].iter().map(|a| smooth(*a, *a + 0.018, t) * (1.0 - smooth(*a + 0.08, *a + 0.2, t))).sum::<f32>() * 1.5,
        ),
        {
            // Two thin jets by turns into a pail that already holds some milk.
            let mut n = Tone::new(65);
            synth(1.7, move |t| {
                let k = (t * 2.35).fract();
                let jet = smooth(0.0, 0.05, k) * (1.0 - smooth(0.3, 0.62, k));
                n.band(1500.0 + 900.0 * k, 6200.0) * jet * 0.4 * (1.0 - smooth(1.55, 1.7, t)) + ring((t * 2.35).fract() / 2.35, 0.0, &[(620.0, 0.05, 30.0), (1240.0, 0.03, 34.0)])
            })
        },
        // One long groan that opens and sinks, then two short grunts.
        throat(
            3.4,
            66,
            0.24,
            [(430.0, 120.0, 4.4), (880.0, 180.0, 3.0), (2050.0, 380.0, 0.8)],
            |t| 92.0 + 46.0 * smooth(0.0, 0.5, t) - 38.0 * smooth(0.9, 2.1, t) + 5.0 * (t * 5.3 * TAU).sin(),
            |t| smooth(0.0, 0.22, t) * (1.0 - smooth(1.6, 2.15, t)) + [2.45, 2.9].iter().map(|a| smooth(*a, *a + 0.05, t) * (1.0 - smooth(*a + 0.12, *a + 0.32, t)) * 0.7).sum::<f32>(),
        ),
        // Three hoarse, high barks.
        throat(
            1.5,
            67,
            0.5,
            [(820.0, 170.0, 3.2), (1700.0, 260.0, 2.6), (3100.0, 420.0, 1.0)],
            |t| 520.0 - 900.0 * ((t % 0.46) - 0.06).abs(),
            |t| [0.0, 0.46, 0.92].iter().map(|a| smooth(*a, *a + 0.02, t) * (1.0 - smooth(*a + 0.1, *a + 0.24, t))).sum::<f32>() * 1.3,
        ),
        {
            let mut n = Tone::new(68);
            synth(0.22, move |t| {
                (t * (128.0 - 190.0 * t) * TAU).sin() * hit(t, 0.0, 30.0) * 0.8 + n.band(300.0, 2400.0) * hit(t, 0.0, 95.0) * 0.8 + ring(t, 0.0, &[(410.0, 0.2, 60.0), (690.0, 0.1, 80.0)])
            })
        },
        pea(0.75, &[(0.0, 0.5)]),
        pea(2.9, &[(0.0, 0.35), (0.55, 0.9), (1.1, 2.6)]),
        // Everybody at once, then slowly fewer.
        stand(5.6, 70, |t| smooth(0.0, 0.22, t) * (1.0 - smooth(1.8, 5.5, t)), |t| 1.0 + 0.12 * smooth(0.0, 0.4, t)),
        // The breath of a near miss, falling in pitch.
        stand(1.7, 71, |t| smooth(0.0, 0.18, t) * (1.0 - smooth(0.45, 1.6, t)) * 0.7, |t| 1.0 - 0.28 * smooth(0.2, 1.2, t)),
        {
            // Sixteen wooden rings sliding, clicking as they bunch up.
            let (mut n, mut m) = (Tone::new(73), Tone::new(74));
            synth(1.5, move |t| {
                let run = smooth(0.0, 0.12, t) * (1.0 - smooth(1.1, 1.45, t));
                let clicks: f32 = (0..16).map(|k| 0.05 + 1.25 * (k as f32 / 16.0).powf(0.8) + 0.03 * unit(hash(k + 730))).map(|at| ring(t, at, &[(1460.0, 0.05, 90.0), (2380.0, 0.035, 120.0)])).sum();
                n.band(700.0, 3400.0) * run * (0.13 + 0.05 * (t * 23.0 * TAU).sin()) + m.band(150.0, 1100.0) * run * 0.3 + clicks
            })
        },
        {
            let mut n = Tone::new(75);
            synth(1.2, move |t| n.band(260.0, 2600.0) * smooth(0.0, 0.2, t) * (1.0 - smooth(0.5, 1.2, t)) * (0.26 + 0.1 * (t * 7.0 * TAU).sin()))
        },
        {
            let mut n = Tone::new(76);
            synth(1.5, move |t| {
                let k = (t * 19.0).fract() / 19.0;
                let on = smooth(0.0, 0.05, t) * (1.0 - smooth(1.35, 1.5, t));
                (ring(k, 0.0, &[(3150.0, 0.07, 220.0), (4900.0, 0.05, 260.0)]) + n.band(300.0, 1500.0) * 0.12) * on
            })
        },
        {
            // Thin metal slats landing on one another.
            let mut n = Tone::new(77);
            synth(1.5, move |t| {
                let taps: f32 = (0..30)
                    .map(|k| (0.04 * k as f32 + 0.02 * unit(hash(k + 770)), 1.0 - k as f32 * 0.02))
                    .map(|(at, a)| ring(t, at, &[(2050.0, 0.05 * a, 60.0), (3420.0, 0.04 * a, 75.0), (5230.0, 0.025 * a, 90.0)]))
                    .sum();
                taps + n.band(1600.0, 6400.0) * smooth(0.0, 0.05, t) * (1.0 - smooth(1.0, 1.4, t)) * 0.07
            })
        },
        {
            // A valve opens with a thump, then the air runs out.
            let (mut n, mut m) = (Tone::new(78), Tone::new(79));
            synth(1.1, move |t| {
                n.band(1900.0, 8200.0) * smooth(0.0, 0.015, t) * (-t * 5.2).exp() * 0.8 + m.band(300.0, 1200.0) * (-t * 16.0).exp() * 0.5 + (t * 88.0 * TAU).sin() * (-t * 40.0).exp() * 0.35
            })
        },
        {
            // The pin strikes the plate and the jaw closes behind it.
            let mut n = Tone::new(80);
            synth(1.3, move |t| {
                let low = [(74.0, 0.5, 11.0), (131.0, 0.3, 14.0), (412.0, 0.14, 13.0), (957.0, 0.07, 18.0)];
                let jaw = [(610.0, 0.16, 26.0), (1480.0, 0.12, 34.0), (2350.0, 0.07, 44.0)];
                ring(t, 0.0, &low) + ring(t, 0.17, &jaw) + n.band(90.0, 700.0) * (-t * 24.0).exp() * 0.7
            })
        },
    ];
    out.extend(list.into_iter().map(Arc::new));
    out
}

/// A referee's whistle: two close tones and a pea that flutters between them.
fn pea(len: f32, blows: &[(f32, f32)]) -> Vec<f32> {
    let mut n = Tone::new(69);
    synth(len, move |t| {
        let open: f32 = blows.iter().map(|(a, b)| smooth(*a, *a + 0.02, t) * (1.0 - smooth(*b - 0.05, *b, t))).sum();
        let roll = 0.62 + 0.38 * (t * 41.0 * TAU).sin();
        ((t * 2790.0 * TAU).sin() * 0.3 + (t * 2610.0 * TAU).sin() * 0.24 + n.band(2200.0, 4200.0) * 0.5) * roll * open
    })
}
/// Many throats on one open vowel, each with its own pitch; `lift` bends them all.
fn stand(len: f32, seed: u32, open: impl Fn(f32) -> f32, lift: impl Fn(f32) -> f32) -> Vec<f32> {
    let u = |i: u32, k: u32| unit(hash(seed * 977 + i * 5 + k));
    let mut men: Vec<(f32, f32, f32)> = (0..26).map(|i| (u(i, 0), 150.0 + 210.0 * u(i, 1), u(i, 2))).collect();
    let mut low = [[0.0f32; 2]; 3];
    let mut n = Tone::new(seed);
    synth(len, move |t| {
        let up = lift(t) / RATE;
        let mut x = 0.0;
        for (w, f, o) in &mut men {
            *w = (*w + *f * up * (1.0 + 0.03 * ((t * (4.0 + *o * 3.0) + *o) * TAU).sin())).fract();
            x += (1.0 - *w * 2.0) * (0.6 + 0.4 * ((t * (0.7 + *o) + *o) * TAU).sin());
        }
        x = x * 0.05 + n.white() * 0.42;
        let mut out = 0.0;
        for (s, (at, wide, gain)) in low.iter_mut().zip([(720.0f32, 190.0f32, 1.0f32), (1180.0, 230.0, 0.7), (2600.0, 480.0, 0.32)]) {
            let r = (-PI * wide / RATE).exp();
            let y = x * (1.0 - r) + 2.0 * r * (at * TAU / RATE).cos() * s[0] - r * r * s[1];
            *s = [y, s[0]];
            out += y * gain;
        }
        (out * 0.9).tanh() * open(t)
    })
}

/// Crossfades the ends so a clip repeats without a seam.
fn seamless(mut v: Vec<f32>) -> Vec<f32> {
    let n = (v.len() / 8).min(24000);
    let len = v.len() - n;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let x = v.at(i) * k.sqrt() + v.at(len + i) * (1.0 - k).sqrt();
        put(&mut v, i, x);
    }
    v.truncate(len);
    v
}

fn beds() -> Vec<Clip> {
    let slow = |t: f32, f: f32, s: u32| noise(t * f, 0.5, s, 0);
    let mut n = [41u32, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56].map(Tone::new);
    let [wind, city, sea, rain, insects, skid, tap, stove, fire, extra, tyre, blades, drum, winch, crowd, cold] = &mut n;
    let mut hum = 0.0f32;
    let mut grit = 0.0f32;
    vec![
        seamless(synth(9.0, |t| wind.band(70.0, 260.0 + 520.0 * slow(t, 0.7, 1)) * (0.4 + slow(t, 0.5, 2)) * 1.6)),
        seamless(synth(11.0, |t| {
            hum = (hum + (52.0 + 14.0 * slow(t, 0.3, 3)) / RATE).fract();
            city.band(90.0, 420.0) * (0.6 + 0.6 * slow(t, 0.4, 4)) + (hum * TAU).sin() * 0.05 + extra.band(300.0, 1100.0) * smooth(0.6, 0.95, slow(t, 0.55, 5)) * 0.3
        })),
        seamless(synth(12.0, |t| {
            let s = (t / 6.0).fract();
            let e = smooth(0.0, 0.35, s) * (1.0 - smooth(0.4, 0.95, s));
            sea.band(90.0, 500.0 + 1700.0 * e) * (0.22 + e * 0.9)
        })),
        seamless(synth(6.0, |_| rain.band(700.0, 7000.0) * 0.5)),
        seamless(synth(5.0, |t| {
            let chirp = |f: f32, rate: f32, o: f32| (t * f * TAU).sin() * smooth(0.55, 0.9, ((t * rate + o) * TAU).sin()) * smooth(0.3, 0.6, slow(t, 0.9, (f * 0.1) as u32));
            chirp(4180.0, 17.0, 0.0) * 0.12 + chirp(3790.0, 13.0, 0.3) * 0.1 + insects.band(3000.0, 7000.0) * 0.03
        })),
        seamless(synth(2.0, |t| {
            let f = 830.0 + 90.0 * slow(t, 14.0, 6);
            (skid.band(500.0, 2200.0) * 0.9 + ((t * f * TAU).sin() * 2.0).tanh() * 0.22) * (0.7 + 0.3 * slow(t, 30.0, 7))
        })),
        seamless(synth(3.0, |t| tap.band(900.0, 5200.0) * (0.5 + 0.35 * slow(t, 40.0, 8)))),
        seamless(synth(3.0, |t| stove.band(240.0, 1300.0) * (0.5 + 0.2 * slow(t, 22.0, 9)))),
        seamless(synth(4.0, |_| {
            grit = if fire.white() > 0.9992 { 1.0 } else { grit * 0.985 };
            fire.band(60.0, 700.0) * 0.9 + grit * fire.white() * 0.7
        })),
        // Pawls of a coasting bicycle hub.
        seamless(synth(2.0, |t| {
            let k = (t * 31.0).fract() / 31.0;
            (-k * 900.0).exp() * ((k * 5200.0 * TAU).sin() * 0.5 + (k * 3100.0 * TAU).sin() * 0.35) + tyre.band(200.0, 900.0) * 0.12
        })),
        seamless(synth(4.0, |t| blades.band(140.0, 1500.0) * (0.55 + 0.1 * (t * 9.0 * TAU).sin()) + (t * 100.0 * TAU).sin() * 0.02)),
        // Wet cloth falling once a turn over the hum of the motor.
        seamless(synth(4.4, |t| {
            let k = (t / 1.1).fract();
            drum.band(80.0, 700.0) * (0.12 + 0.8 * smooth(0.0, 0.06, k) * (1.0 - smooth(0.1, 0.5, k))) + (t * 50.0 * TAU).sin() * 0.05 + (t * 150.0 * TAU).sin() * 0.015
        })),
        seamless(synth(4.0, |t| {
            let mains: f32 = [(50.0, 0.2), (100.0, 0.16), (150.0, 0.05), (300.0, 0.025)].iter().map(|(f, a)| (t * f * TAU).sin() * a).sum();
            mains * (0.9 + 0.1 * (t * 3.5 * TAU).sin()) + winch.band(110.0, 620.0) * (0.22 + 0.06 * slow(t, 5.0, 10))
        })),
        seamless(stand(9.0, 72, |t| 0.34 + 0.2 * slow(t, 0.9, 11), |t| 0.72 + 0.1 * slow(t, 0.6, 12)).into_iter().map(|x| x * 0.8 + crowd.band(120.0, 900.0) * 0.12).collect()),
        // A small diesel turning evenly under the rush of a fan.
        seamless(synth(4.0, |t| {
            let k = (t * 47.5).fract() / 47.5;
            let knock = (-k * 260.0).exp() * ((k * 190.0 * TAU).sin() * 0.5 + (k * 520.0 * TAU).sin() * 0.2);
            knock * (0.85 + 0.15 * (t * 23.75 * TAU).sin()) + cold.band(180.0, 1900.0) * 0.3
        })),
    ]
    .into_iter()
    .map(Arc::new)
    .collect()
}

/// Composes what the radio asks for, then the song after it so that programmes run on without a gap.
fn booth(asked: &mpsc::Receiver<(OnAir, bool)>, out: &mpsc::Sender<Msg>) {
    let mut ready: Option<(OnAir, music::Clip)> = None;
    while let Ok(mut ask) = asked.recv() {
        while let Ok(later) = asked.try_recv() {
            // Something to be heard now goes before something for later.
            if later.1 || !ask.1 {
                ask = later;
            }
        }
        let (on, now) = ask;
        if !now {
            if !ready.as_ref().is_some_and(|r| r.0.same(on)) {
                ready = on.render(1).map(|c| (on, c));
            }
            continue;
        }
        let clip = ready.take().filter(|r| r.0.same(on)).map(|r| r.1).or_else(|| on.render(4));
        if let Some(mut c) = clip {
            voice::announce(&mut c, on.station, on.song);
            let _ = out.send(Msg::Song(on, c));
        }
        if on.song().is_some() {
            ready = on.next().render(1).map(|c| (on.next(), c));
        }
    }
}

pub fn start() -> bool {
    let (tx, rx) = mpsc::channel();
    let (clips, beds) = std::thread::scope(|s| {
        let a = s.spawn(clips);
        let b = s.spawn(beds);
        (a.join().unwrap_or_default(), b.join().unwrap_or_default())
    });
    let mut loops: Vec<(Clip, usize, f32)> = beds.into_iter().map(|c| (c, 0, 0.0)).collect();
    loops.resize_with(Loop::Count as usize, || (Arc::default(), 0, 0.0));
    let mixer = Mixer {
        rx,
        clips,
        loops,
        voices: Vec::new(),
        song: (None, Arc::default(), 0),
        speaker: Speaker::default(),
        flash: (Arc::default(), 0.0),
        hush: 1.0,
        score: vec![(Arc::default(), 0, 0.0); Track::Count as usize],
        sting: None,
        motors: (0..8).map(|_| Motor::default()).collect(),
        frame: Frame::default(),
        reverb: Reverb::new(),
        rng: 0x1234_5677,
        duck: 0.0,
        limit: 1.0,
    };
    if let Ok(mut m) = MIXER.lock() {
        *m = Some(mixer);
    }
    let _ = LINK.set(tx.clone());
    let score = tx.clone();
    std::thread::spawn(move || {
        music::compose(|t, c| {
            let _ = score.send(Msg::Score(t, c));
        });
    });
    let (ask, asked) = mpsc::channel();
    let _ = BOOTH.set(ask);
    std::thread::spawn(move || booth(&asked, &tx));
    ffi::audio_open(device)
}
pub fn stop() {
    ffi::audio_close();
}
