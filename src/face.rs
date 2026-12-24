//! Expressions, speech shapes and hand grips; `people` turns them into bones.
use crate::math::*;

/// Joy, anger, fear.
pub type Mood = [f32; 3];
pub const CALM: Mood = [0.0; 3];
pub const GLAD: Mood = [1.0, 0.0, 0.0];
pub const ANGRY: Mood = [0.0, 1.0, 0.0];
pub const AFRAID: Mood = [0.0, 0.0, 1.0];

/// How far the lips open, stretch and round.
pub type Lips = [f32; 3];
const LETTER: f32 = 0.058;

/// Mouth shape for a written letter.
fn shape(c: char) -> Lips {
    match c.to_lowercase().next().unwrap_or(' ') {
        'a' | 'â' => [1.0, 0.25, 0.0],
        'e' => [0.7, 0.6, 0.0],
        'ı' | 'i' | 'î' | 'y' | '\u{307}' => [0.32, 0.85, 0.0],
        'o' | 'ö' => [0.62, 0.0, 0.85],
        'u' | 'ü' | 'û' | 'w' => [0.3, 0.0, 1.0],
        'b' | 'm' | 'p' => [-0.12, 0.1, 0.1],
        'f' | 'v' => [0.05, 0.35, 0.0],
        'ş' | 'ç' | 'c' | 'j' => [0.24, 0.0, 0.55],
        'r' | 'l' | 'n' | 't' | 'd' | 's' | 'z' => [0.26, 0.35, 0.05],
        'k' | 'g' | 'ğ' | 'h' | 'q' | 'x' => [0.4, 0.2, 0.1],
        '0'..='9' => [0.5, 0.4, 0.2],
        _ => [0.0; 3],
    }
}
pub fn line_time(text: &str) -> f32 {
    1.4 + text.chars().count() as f32 * LETTER
}
/// Lips for a line of dialogue `t` seconds after it appeared; still once the words run out.
pub fn read(text: &str, t: f32) -> Lips {
    let k = (t - 0.15) / LETTER;
    if k < 0.0 { [0.0; 3] } else { text.chars().nth(k as usize).map_or([0.0; 3], shape) }
}
/// Lips for a recording `k` (0..1) of the way through `text`, at loudness `level`.
pub fn follow(text: &str, k: f32, level: f32) -> Lips {
    if !(0.0..1.0).contains(&k) || level < 0.06 {
        return [0.0; 3];
    }
    let c = text.chars().nth((k * text.chars().count() as f32) as usize).filter(|c| c.is_alphanumeric()).unwrap_or('e');
    let [open, wide, round] = shape(c);
    [open * (0.35 + level * 0.8), wide, round]
}
/// Half of a phone call: bursts of syllables, then listening.
pub fn chat(t: f32, seed: f32) -> Lips {
    let turn = t * 0.23 + seed * 13.0;
    let s = (seed * 9000.0) as u32;
    if unit(hash(s ^ turn as u32)) < 0.45 || turn.fract() > 0.86 {
        return [0.0; 3];
    }
    let k = hash(s ^ (t * 8.5) as u32 ^ 0x5a5a);
    let part = |i: u32| unit(hash(k ^ i));
    if part(0) < 0.24 { [0.0; 3] } else { [0.2 + part(1) * 0.7, part(2) * 0.8, (part(3) - 0.55).max(0.0) * 2.0] }
}

#[derive(Clone, Copy, Default)]
pub struct Face {
    /// Where the owner wants the expression and lips to go.
    pub mood: Mood,
    pub say: Lips,
    /// Flash of pain, set by whoever hurts this person; fades by itself.
    pub pain: f32,
    /// Heavy breathing.
    pub effort: f32,
    now: Mood,
    lips: Lips,
    pub talk: f32,
    gaze: V2,
}
/// Offsets and turns in head space, metres and radians.
#[derive(Clone, Copy, Default)]
pub struct Pull {
    pub jaw: f32,
    pub brow: V2,
    pub brow_turn: f32,
    pub lid: f32,
    pub low: f32,
    pub gaze: V2,
    pub upper: V2,
    pub lower: V2,
    pub corner: V3,
    pub cheek: V2,
}
impl Face {
    pub fn step(&mut self, time: f32, seed: f32, dt: f32) {
        for (n, w) in self.now.iter_mut().zip(self.mood) {
            *n = damp(*n, w, 5.0, dt);
        }
        for (n, w) in self.lips.iter_mut().zip(self.say) {
            *n = damp(*n, w, 20.0, dt);
        }
        let busy = f32::from(self.say.iter().any(|v| *v != 0.0));
        self.talk = damp(self.talk, busy, if busy > self.talk { 9.0 } else { 1.6 }, dt);
        self.pain = damp(self.pain, 0.0, 1.3, dt);
        // Eyes hold a point, then jump to the next one.
        let k = time * 0.8 + seed * 50.0;
        let r = hash(k as u32 ^ (seed * 7000.0) as u32);
        let wide = if unit(hash(r)) < 0.3 { 0.3 } else { 0.1 };
        let goal = v2(unit(hash(r ^ 1)) - 0.5, (unit(hash(r ^ 2)) - 0.5) * 0.4) * (wide * 2.0 * (1.0 - self.now[1] * 0.7));
        self.gaze = self.gaze.lerp(goal, 1.0 - (-34.0 * dt).exp());
    }
    fn blink(time: f32, seed: f32) -> f32 {
        let t = time * 0.29 + seed * 23.0;
        let r = hash(t as u32 ^ (seed * 5000.0) as u32);
        let shut = |at: f32| {
            let s = (t.fract() - at) / 0.29;
            smooth(0.0, 0.07, s) * (1.0 - smooth(0.1, 0.24, s))
        };
        let at = unit(r) * 0.6;
        shut(at).max(if unit(hash(r)) < 0.22 { shut(at + 0.09) } else { 0.0 })
    }
    /// `slack` is 1 for someone unconscious, `under` for someone holding their breath.
    pub fn pull(&self, time: f32, seed: f32, slack: f32, under: f32, look: V2) -> Pull {
        let live = 1.0 - slack;
        let [joy, anger, fear] = self.now.map(|v| v * live);
        let pain = self.pain.min(1.0) * live;
        let [open, wide, round] = self.lips.map(|v| v * live * (1.0 - under));
        let pant = self.effort * live * (1.0 - under) * (0.6 + 0.4 * (time * 5.2).sin());
        let puff = under * live;
        let gaze = (self.gaze + v2(look.x * 0.3, look.y * 0.35)) * live;
        let calm = Self::blink(time, seed) * live;
        let droop = 0.05 + joy * 0.08 + anger * 0.16 + pain * 0.42 + puff * 0.18 + slack * 0.62 - fear * 0.24 - gaze.y * 0.5;
        // Brows accent stressed syllables.
        let accent = self.talk * live * (open.max(0.0) - 0.45).max(0.0) * 0.6;
        Pull {
            jaw: (open * 0.17 + pant * 0.09 + pain * 0.12 + fear * 0.09 + slack * 0.13 + joy * 0.015).max(-0.01),
            brow: v2(anger * 0.005 + pain * 0.004 - fear * 0.001, fear * 0.009 + accent * 0.009 + joy * 0.002 - anger * 0.0065 - pain * 0.005),
            brow_turn: anger * 0.34 + pain * 0.18 - fear * 0.32,
            lid: lerp(droop, 1.0, calm).clamp(-0.25, 1.0),
            low: (joy * 0.45 + anger * 0.3 + pain * 0.6 + calm * 0.25 - fear * 0.15).clamp(-0.2, 0.8),
            gaze,
            upper: v2(round * 0.006 + puff * 0.003, open.max(0.0) * 0.0022 + joy * 0.0012 + pain * 0.0025 + anger * 0.001),
            lower: v2(round * 0.0055 + puff * 0.003, 0.0014 * (1.0 - open.clamp(0.0, 1.0)) - open.max(0.0) * 0.0012 - fear * 0.0016),
            corner: v3(
                joy * 0.0085 + wide * 0.0038 + pain * 0.0035 + fear * 0.0025 - round * 0.0068 - puff * 0.003,
                joy * 0.0082 - anger * 0.0052 - fear * 0.005 - pain * 0.0015 - slack * 0.002,
                joy * 0.0022 - round * 0.0025,
            ),
            cheek: v2(joy * 0.003 + puff * 0.0065, joy * 0.0055 + pain * 0.003),
        }
    }
}

/// Thumb base and tip, index, middle, ring, little finger, spread.
pub type Grip = [f32; 7];
pub const LOOSE: Grip = [0.12, 0.2, 0.24, 0.34, 0.42, 0.48, 0.03];
pub const FIST: Grip = [0.62, 0.75, 1.32, 1.36, 1.36, 1.3, 0.0];
pub const JOG: Grip = [0.35, 0.45, 0.7, 0.85, 0.92, 0.95, 0.0];
pub const PADDLE: Grip = [0.22, 0.1, 0.05, 0.05, 0.07, 0.1, 0.0];
pub const SHIELD: Grip = [0.0, 0.15, 0.3, 0.36, 0.42, 0.45, 0.17];
pub const WHEEL: Grip = [0.42, 0.45, 1.0, 1.05, 1.1, 1.12, 0.0];
pub const PHONE: Grip = [0.3, 0.25, 0.62, 0.78, 0.9, 0.98, 0.02];
pub const GLASS: Grip = [0.4, 0.35, 0.66, 0.72, 0.8, 0.9, 0.02];
pub const HANDLE: Grip = [0.45, 0.4, 0.2, 1.12, 1.2, 1.22, 0.0];
pub const SUPPORT: Grip = [0.4, 0.3, 0.92, 1.0, 1.06, 1.1, 0.0];
pub const FOREND: Grip = [0.25, 0.3, 0.72, 0.8, 0.88, 0.92, 0.02];
pub const PINCH: Grip = [0.6, 0.5, 0.85, 1.0, 1.1, 1.15, 0.0];
/// Curved over a keyboard, before each finger finds its key.
pub const KEYS: Grip = [0.1, 0.2, 0.65, 0.7, 0.68, 0.6, 0.0];
pub const LIMP: Grip = [0.15, 0.25, 0.34, 0.44, 0.5, 0.52, 0.03];
pub const PALM_UP: Grip = [0.0, 0.1, 0.12, 0.2, 0.3, 0.36, 0.08];

pub fn blend(a: &mut Grip, b: Grip, k: f32) {
    for (x, y) in a.iter_mut().zip(b) {
        *x = lerp(*x, y, k.clamp(0.0, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lips_follow_the_words() {
        let at = |text: &str, i: usize| read(text, 0.15 + (i as f32 + 0.5) * LETTER);
        assert!(at("baba", 0)[0] < 0.0 && at("baba", 1)[0] > 0.9);
        assert!(at("su", 1)[2] > 0.9);
        assert_eq!(at("ev", 9), [0.0; 3]);
        let mut f = Face { say: shape('a'), ..Face::default() };
        for _ in 0..60 {
            f.step(1.0, 0.3, 0.016);
        }
        assert!(f.pull(1.0, 0.3, 0.0, 0.0, V2::default()).jaw > 0.15);
        assert!(f.pull(1.0, 0.3, 0.0, 1.0, V2::default()).jaw < 0.01);
    }
}
