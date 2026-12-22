//! The working parts behind the laptop's small programs, free of any drawing.
use crate::math::*;
use std::collections::VecDeque;

/// A line or page of editable text with a caret counted in characters.
#[derive(Default, Clone)]
pub struct Field {
    pub text: String,
    pub caret: usize,
}
impl Field {
    pub fn new(text: &str) -> Self {
        Self { text: text.into(), caret: text.chars().count() }
    }
    pub fn count(&self) -> usize {
        self.text.chars().count()
    }
    fn byte(&self, at: usize) -> usize {
        self.text.char_indices().nth(at).map_or(self.text.len(), |c| c.0)
    }
    pub fn insert(&mut self, s: &str, limit: usize) {
        for c in s.chars() {
            if self.count() < limit {
                let b = self.byte(self.caret);
                self.text.insert(b, c);
                self.caret += 1;
            }
        }
    }
    /// Removes the character before (`back`) or after the caret.
    pub fn erase(&mut self, back: bool) {
        let at = if back { self.caret.checked_sub(1) } else { (self.caret < self.count()).then_some(self.caret) };
        if let Some(i) = at {
            let b = self.byte(i);
            self.text.remove(b);
            self.caret = i;
        }
    }
    pub fn step(&mut self, by: i32) {
        self.caret = self.caret.saturating_add_signed(by as isize).min(self.count());
    }
}

/// Pocket calculator: works left to right like the real thing.
pub struct Calc {
    pub show: String,
    pub tape: String,
    held: f64,
    op: Option<char>,
    fresh: bool,
}
impl Default for Calc {
    fn default() -> Self {
        Self { show: "0".into(), tape: String::new(), held: 0.0, op: None, fresh: true }
    }
}
fn number(v: f64) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    if v.abs() >= 1e12 {
        return format!("{v:e}").chars().take(14).collect();
    }
    let s = format!("{v:.8}");
    let s = s.trim_end_matches('0').trim_end_matches('.').replace('.', ",");
    if s == "-0" { "0".into() } else { s }
}
impl Calc {
    fn value(&self) -> f64 {
        self.show.replace(',', ".").parse().unwrap_or(0.0)
    }
    pub fn press(&mut self, k: char) {
        match k {
            '0'..='9' | ',' => {
                if std::mem::take(&mut self.fresh) {
                    self.show = if k == ',' { "0".into() } else { String::new() };
                }
                if self.show == "0" && k != ',' {
                    self.show.clear();
                }
                if self.show.chars().count() < 13 && !(k == ',' && self.show.contains(',')) {
                    self.show.push(k);
                }
            }
            '+' | '-' | '×' | '÷' => {
                if !self.fresh || self.op.is_none() {
                    self.settle();
                }
                (self.held, self.op, self.fresh) = (self.value(), Some(k), true);
                self.tape = format!("{} {k}", self.show);
            }
            '=' => {
                if let Some(o) = self.op {
                    self.tape = format!("{} {o} {} =", number(self.held), self.show);
                }
                self.settle();
                (self.op, self.fresh) = (None, true);
            }
            '%' => (self.show, self.fresh) = (number(self.value() / 100.0 * if self.op.is_some_and(|o| o == '+' || o == '-') { self.held } else { 1.0 }), true),
            '±' => self.show = number(-self.value()),
            '√' => (self.show, self.fresh) = (number(self.value().sqrt()), true),
            '←' => {
                self.show.pop();
                if self.show.is_empty() || self.show == "-" {
                    self.show = "0".into();
                }
            }
            'C' => *self = Self::default(),
            _ => {}
        }
    }
    fn settle(&mut self) {
        let (a, b) = (self.held, self.value());
        let v = match self.op {
            Some('+') => a + b,
            Some('-') => a - b,
            Some('×') => a * b,
            Some('÷') => a / b,
            _ => b,
        };
        self.show = number(v);
    }
    /// Works out a whole line such as `12*3+4`.
    pub fn line(s: &str) -> String {
        let mut c = Self::default();
        for k in s.chars() {
            c.press(match k {
                '*' | 'x' => '×',
                '/' => '÷',
                '.' => ',',
                k => k,
            });
        }
        c.press('=');
        c.show
    }
}

pub const FIELD: [i32; 2] = [14, 11];
const BURIED: usize = 22;
#[derive(Clone, Copy, Default)]
pub struct Plot {
    pub mine: bool,
    pub open: bool,
    pub flag: bool,
    pub near: u8,
}
/// Minesweeper; mines are laid after the first dig, so that one is always safe.
#[derive(Default)]
pub struct Mines {
    pub plots: Vec<Plot>,
    pub time: f32,
    /// -1 lost, 0 playing, 1 won.
    pub end: i32,
    laid: bool,
}
fn around(i: i32, j: i32) -> impl Iterator<Item = usize> {
    (-1..=1)
        .flat_map(move |b| (-1..=1).map(move |a| (i + a, j + b)))
        .filter(move |c| *c != (i, j) && (0..FIELD[0]).contains(&c.0) && (0..FIELD[1]).contains(&c.1))
        .map(|(a, b)| (b * FIELD[0] + a) as usize)
}
impl Mines {
    pub fn fresh() -> Self {
        Self { plots: vec![Plot::default(); (FIELD[0] * FIELD[1]) as usize], ..Self::default() }
    }
    pub fn left(&self) -> i32 {
        BURIED as i32 - self.plots.iter().filter(|p| p.flag).count() as i32
    }
    pub fn running(&self) -> bool {
        self.laid && self.end == 0
    }
    fn lay(&mut self, k: usize, seed: u32) {
        let w = FIELD[0] as usize;
        let clear: Vec<usize> = around((k % w) as i32, (k / w) as i32).chain([k]).collect();
        let mut r = Rng::new(seed);
        let mut n = 0;
        while n < BURIED {
            let i = r.below(self.plots.len());
            if let Some(p) = self.plots.get_mut(i).filter(|p| !p.mine && !clear.contains(&i)) {
                p.mine = true;
                n += 1;
            }
        }
        for i in 0..self.plots.len() {
            let near = around((i % w) as i32, (i / w) as i32).filter(|j| self.plots.get(*j).is_some_and(|p| p.mine)).count() as u8;
            if let Some(p) = self.plots.get_mut(i) {
                p.near = near;
            }
        }
        self.laid = true;
    }
    pub fn dig(&mut self, k: usize, seed: u32) {
        if self.end != 0 || self.plots.get(k).is_none_or(|p| p.flag) {
            return;
        }
        if !self.laid {
            self.lay(k, seed);
        }
        let w = FIELD[0] as usize;
        let mut todo = vec![k];
        while let Some(i) = todo.pop() {
            let Some(p) = self.plots.get_mut(i).filter(|p| !p.open && !p.flag) else { continue };
            p.open = true;
            if p.mine {
                self.end = -1;
                self.plots.iter_mut().filter(|p| p.mine).for_each(|p| p.open = true);
                return;
            }
            if p.near == 0 {
                todo.extend(around((i % w) as i32, (i / w) as i32));
            }
        }
        if self.plots.iter().all(|p| p.open || p.mine) {
            self.end = 1;
        }
    }
    pub fn flag(&mut self, k: usize) {
        if let Some(p) = self.plots.get_mut(k).filter(|p| !p.open)
            && self.end == 0
        {
            p.flag = !p.flag;
        }
    }
}

pub const YARD: [i32; 2] = [26, 17];
pub struct Snake {
    pub body: VecDeque<(i32, i32)>,
    pub food: (i32, i32),
    pub dead: bool,
    pub going: bool,
    way: (i32, i32),
    turn: VecDeque<(i32, i32)>,
    wait: f32,
    r: Rng,
}
impl Snake {
    pub fn fresh(seed: u32) -> Self {
        let body = (0..4).map(|k| (8 - k, YARD[1] / 2)).collect();
        Self { body, food: (17, YARD[1] / 2), dead: false, going: false, way: (1, 0), turn: VecDeque::new(), wait: 0.0, r: Rng::new(seed) }
    }
    pub fn score(&self) -> u32 {
        self.body.len() as u32 - 4
    }
    pub fn steer(&mut self, d: (i32, i32)) {
        let last = self.turn.back().copied().unwrap_or(self.way);
        if self.turn.len() < 2 && (last.0 + d.0, last.1 + d.1) != (0, 0) && last != d {
            self.turn.push_back(d);
        }
        self.going = !self.dead;
    }
    /// Returns true when something was eaten.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.going || self.dead {
            return false;
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return false;
        }
        self.wait += (0.15 - self.score() as f32 * 0.003).max(0.065);
        if let Some(d) = self.turn.pop_front() {
            self.way = d;
        }
        let head = self.body.front().copied().unwrap_or_default();
        let next = (head.0 + self.way.0, head.1 + self.way.1);
        let ate = next == self.food;
        // The tail moves on, so its cell is free unless something was just eaten.
        let blocked = self.body.iter().take(self.body.len() - usize::from(!ate)).any(|b| *b == next);
        if !(0..YARD[0]).contains(&next.0) || !(0..YARD[1]).contains(&next.1) || blocked {
            (self.dead, self.going) = (true, false);
            return false;
        }
        if !ate {
            self.body.pop_back();
        }
        self.body.push_front(next);
        while ate && self.body.contains(&self.food) {
            self.food = (self.r.below(YARD[0] as usize) as i32, self.r.below(YARD[1] as usize) as i32);
        }
        ate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calculator_adds_up() {
        for (s, v) in [("12*3+4", "40"), ("1/8", "0,125"), ("0.1+0.2", "0,3"), ("7-9", "-2"), ("5", "5"), ("1/0", "—")] {
            assert_eq!(Calc::line(s), v, "{s}");
        }
        let mut c = Calc::default();
        "200+10%=".chars().for_each(|k| c.press(k));
        assert_eq!(c.show, "220");
    }
    #[test]
    fn text_edits_around_the_caret() {
        let mut f = Field::new("ığdır");
        f.step(-2);
        f.erase(true);
        f.insert("D", 99);
        f.erase(false);
        assert_eq!((f.text.as_str(), f.caret), ("ığDr", 3));
        f.step(-9);
        f.erase(true);
        assert_eq!(f.text, "ığDr");
    }
    #[test]
    fn the_first_dig_is_safe_and_the_field_can_be_cleared() {
        for seed in 0..40 {
            let mut m = Mines::fresh();
            m.dig(seed as usize * 3, seed);
            assert_eq!(m.end, 0);
            assert_eq!(m.plots.iter().filter(|p| p.mine).count(), BURIED);
            for k in 0..m.plots.len() {
                if m.plots.get(k).is_some_and(|p| !p.mine) {
                    m.dig(k, seed);
                }
            }
            assert_eq!(m.end, 1);
        }
    }
    #[test]
    fn the_snake_grows_and_hits_the_wall() {
        let mut s = Snake::fresh(3);
        s.steer((1, 0));
        s.going = true;
        let mut ate = 0;
        for _ in 0..4000 {
            ate += u32::from(s.step(0.01));
        }
        assert!(s.dead && ate >= 1 && s.score() == ate);
    }
}
