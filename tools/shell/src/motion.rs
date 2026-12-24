//! Short, interruptible movements: every value slides from wherever it is to where it should be.
use std::collections::HashMap;
use std::time::Instant;

/// What moves: a kind of movement and the thing it belongs to.
pub type Key = (u8, u32);
struct Glide {
    from: f32,
    to: f32,
    since: Instant,
    length: f32,
}
impl Glide {
    fn part(&self) -> f32 {
        (self.since.elapsed().as_secs_f32() * 1000.0 / self.length).min(1.0)
    }
    fn now(&self) -> f32 {
        let k = 1.0 - (1.0 - self.part()).powi(3);
        self.from + (self.to - self.from) * k
    }
}
#[derive(Default)]
pub struct Motion {
    glides: HashMap<Key, Glide>,
    words: HashMap<Key, [String; 2]>,
    /// Something is still on its way, so another frame is due.
    pub moving: bool,
    /// Windows is set to show no animations.
    pub still: bool,
}
impl Motion {
    /// The value on its way to `to`, there after `length` milliseconds; the first call starts at the goal.
    pub fn glide(&mut self, key: Key, to: f32, length: f32) -> f32 {
        let length = if self.still { 0.001 } else { length };
        let g = self.glides.entry(key).or_insert_with(|| Glide { from: to, to, since: Instant::now(), length });
        if g.to != to {
            *g = Glide { from: g.now(), to, since: Instant::now(), length };
        }
        self.moving |= g.from != g.to && g.part() < 1.0;
        g.now()
    }
    /// Whether the words have changed: what stood there before and how far the new ones have come.
    pub fn turned(&mut self, key: Key, s: &str) -> Option<(String, f32)> {
        let held = self.words.entry(key).or_insert_with(|| [String::new(), s.to_string()]);
        if held[1] != s {
            *held = [std::mem::take(&mut held[1]), s.to_string()];
            self.glides.insert(key, Glide { from: 0.0, to: 1.0, since: Instant::now(), length: if self.still { 0.001 } else { 170.0 } });
        }
        let old = held[0].clone();
        let k = self.glides.get(&key).map(Glide::part)?;
        let come = self.glide(key, 1.0, 170.0);
        (k < 1.0).then_some((old, come))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_glide_starts_at_rest_and_arrives() {
        let mut m = Motion::default();
        assert!(m.glide((0, 1), 1.0, 20.0) == 1.0 && !m.moving);
        assert!(m.glide((0, 1), 0.0, 20.0) > 0.5 && m.moving);
        std::thread::sleep(std::time::Duration::from_millis(30));
        m.moving = false;
        assert!(m.glide((0, 1), 0.0, 20.0) == 0.0 && !m.moving);
        assert!(m.turned((1, 1), "a").is_none());
        assert!(m.turned((1, 1), "b").is_some_and(|t| t.0 == "a" && t.1 < 0.5));
    }
    #[test]
    fn nothing_moves_when_windows_says_so() {
        let mut m = Motion { still: true, ..Motion::default() };
        m.glide((0, 1), 0.0, 150.0);
        std::thread::sleep(std::time::Duration::from_millis(1));
        m.glide((0, 1), 1.0, 150.0);
        std::thread::sleep(std::time::Duration::from_millis(1));
        assert!(m.glide((0, 1), 1.0, 150.0) == 1.0);
    }
}
