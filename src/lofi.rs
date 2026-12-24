//! Quiet pieces for the games room: worn electric piano, a warm bass, drums that drag a little, and a record's dust.
use crate::audio;
use crate::game::Game;
use crate::interior::Fit;
use crate::math::*;
use crate::music::{Clip, Drum, Tape};
use crate::radio::{LOFI, OnAir};
use crate::ui::tr;
use std::collections::{BTreeMap, VecDeque};

/// Beats and scale degree, seven to an octave; `None` rests.
type Tune = &'static [(f32, Option<i32>)];
pub struct Piece {
    pub title: &'static str,
    bpm: f32,
    root: f32,
    mode: [i32; 7],
    /// Scale degrees of the chords, a bar each.
    first: [i32; 4],
    second: [i32; 4],
    /// Four bars for the first part and four for the second.
    tune: Tune,
    answer: Tune,
    /// How far off-beat quavers are pushed, and how dull the record sounds.
    swing: f32,
    dull: f32,
    lead: Lead,
    /// Second kick of even and odd bars.
    kicks: [f32; 2],
    /// Suits the small hours, or a wet window.
    night: bool,
    rain: bool,
}
#[derive(Clone, Copy)]
enum Lead {
    Keys,
    Saz,
    Ney,
}
const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
pub static PIECES: [Piece; 8] = [
    Piece {
        title: "Masa Lambası",
        bpm: 76.0,
        root: 57.0,
        mode: DORIAN,
        first: [0, 3, 6, 2],
        second: [3, 4, 0, 6],
        tune: &[
            (0.5, None),
            (0.5, Some(4)),
            (1.0, Some(6)),
            (1.5, Some(8)),
            (0.5, Some(7)),
            (1.0, Some(5)),
            (3.0, None),
            (0.5, None),
            (0.5, Some(3)),
            (1.0, Some(5)),
            (0.5, Some(6)),
            (1.5, Some(4)),
            (2.0, Some(2)),
            (2.0, None),
        ],
        answer: &[
            (1.0, None),
            (1.5, Some(9)),
            (0.5, Some(8)),
            (1.0, Some(7)),
            (2.0, Some(8)),
            (2.0, None),
            (0.5, Some(4)),
            (0.5, Some(6)),
            (1.5, Some(7)),
            (0.5, Some(6)),
            (1.0, Some(4)),
            (4.0, Some(1)),
        ],
        swing: 0.11,
        dull: 8600.0,
        lead: Lead::Keys,
        kicks: [2.5, 1.5],
        night: false,
        rain: false,
    },
    Piece {
        title: "Camdaki Damlalar",
        bpm: 66.0,
        root: 62.0,
        mode: MINOR,
        first: [5, 6, 0, 0],
        second: [3, 2, 1, 4],
        tune: &[(1.5, Some(2)), (0.5, Some(4)), (2.0, Some(6)), (1.0, None), (1.0, Some(5)), (2.0, Some(3)), (1.5, None), (0.5, Some(4)), (1.0, Some(2)), (1.0, Some(1)), (4.0, Some(0))],
        answer: &[(2.0, None), (0.5, Some(5)), (0.5, Some(7)), (1.0, Some(5)), (3.0, Some(4)), (1.0, None), (1.0, Some(3)), (1.0, Some(1)), (2.0, Some(3)), (2.0, Some(1)), (2.0, None)],
        swing: 0.07,
        dull: 6200.0,
        lead: Lead::Keys,
        kicks: [2.5, 1.5],
        night: false,
        rain: true,
    },
    Piece {
        title: "Boş Bardak",
        bpm: 82.0,
        root: 60.0,
        mode: MAJOR,
        first: [1, 4, 0, 5],
        second: [3, 2, 1, 4],
        tune: &[
            (1.0, None),
            (1.0, Some(5)),
            (1.0, Some(7)),
            (1.0, Some(5)),
            (1.5, Some(6)),
            (0.5, Some(5)),
            (2.0, Some(4)),
            (1.0, None),
            (1.0, Some(2)),
            (0.5, Some(4)),
            (1.5, Some(6)),
            (2.0, Some(5)),
            (2.0, None),
        ],
        answer: &[
            (1.5, Some(9)),
            (0.5, Some(8)),
            (2.0, Some(7)),
            (1.0, None),
            (1.0, Some(6)),
            (2.0, Some(4)),
            (0.5, None),
            (0.5, Some(5)),
            (1.0, Some(7)),
            (2.0, Some(5)),
            (3.0, Some(4)),
            (1.0, None),
        ],
        swing: 0.12,
        dull: 8200.0,
        lead: Lead::Keys,
        kicks: [2.5, 1.5],
        night: false,
        rain: false,
    },
    Piece {
        title: "İkinci Tur",
        bpm: 86.0,
        root: 55.0,
        mode: DORIAN,
        first: [0, 6, 3, 0],
        second: [2, 3, 4, 0],
        tune: &[
            (1.0, Some(4)),
            (0.5, Some(6)),
            (1.5, Some(7)),
            (1.0, None),
            (0.5, None),
            (0.5, Some(5)),
            (1.0, Some(6)),
            (1.0, Some(3)),
            (1.0, Some(1)),
            (1.5, Some(3)),
            (0.5, Some(5)),
            (1.0, Some(7)),
            (1.0, Some(5)),
            (3.0, Some(4)),
            (1.0, None),
        ],
        answer: &[
            (1.0, None),
            (1.0, Some(6)),
            (1.0, Some(8)),
            (1.0, Some(6)),
            (1.5, Some(7)),
            (0.5, Some(5)),
            (2.0, Some(3)),
            (0.5, None),
            (0.5, Some(6)),
            (1.0, Some(8)),
            (2.0, Some(6)),
            (2.0, Some(4)),
            (2.0, None),
        ],
        swing: 0.1,
        dull: 8600.0,
        lead: Lead::Saz,
        kicks: [1.5, 2.5],
        night: false,
        rain: false,
    },
    Piece {
        title: "Gece Vapuru",
        bpm: 62.0,
        root: 57.0,
        mode: MINOR,
        first: [0, 5, 3, 4],
        second: [5, 2, 3, 4],
        tune: &[(2.0, Some(4)), (2.0, Some(2)), (1.5, None), (0.5, Some(4)), (2.0, Some(5)), (1.0, None), (1.0, Some(5)), (1.0, Some(3)), (1.0, Some(2)), (3.0, Some(1)), (1.0, None)],
        answer: &[(3.0, Some(7)), (1.0, Some(5)), (1.0, Some(6)), (3.0, Some(4)), (1.0, None), (1.0, Some(3)), (1.0, Some(5)), (1.0, Some(7)), (3.0, Some(6)), (1.0, None)],
        swing: 0.06,
        dull: 6800.0,
        lead: Lead::Ney,
        kicks: [2.5, 2.5],
        night: true,
        rain: false,
    },
    Piece {
        title: "Kapalı Perde",
        bpm: 70.0,
        root: 64.0,
        mode: MINOR,
        first: [0, 0, 5, 6],
        second: [3, 0, 5, 6],
        tune: &[(1.0, Some(2)), (1.0, Some(1)), (2.0, Some(0)), (2.0, None), (1.0, Some(2)), (1.0, Some(4)), (2.0, Some(5)), (1.0, Some(4)), (1.0, Some(2)), (3.0, Some(3)), (1.0, None)],
        answer: &[(1.0, Some(5)), (1.0, Some(7)), (2.0, Some(5)), (1.0, None), (1.0, Some(4)), (2.0, Some(2)), (1.0, Some(4)), (1.0, Some(5)), (2.0, Some(2)), (2.0, Some(1)), (2.0, None)],
        swing: 0.09,
        dull: 5800.0,
        lead: Lead::Keys,
        kicks: [2.5, 3.5],
        night: false,
        rain: true,
    },
    Piece {
        title: "Uzun Kordon",
        bpm: 88.0,
        root: 58.0,
        mode: DORIAN,
        first: [0, 3, 0, 3],
        second: [6, 2, 3, 0],
        tune: &[
            (0.5, None),
            (0.5, Some(4)),
            (0.5, Some(6)),
            (1.0, Some(7)),
            (1.5, Some(4)),
            (0.5, None),
            (0.5, Some(3)),
            (1.0, Some(5)),
            (2.0, Some(3)),
            (0.5, None),
            (0.5, Some(4)),
            (0.5, Some(6)),
            (1.0, Some(8)),
            (1.5, Some(7)),
            (1.0, Some(5)),
            (1.0, Some(3)),
            (2.0, None),
        ],
        answer: &[(1.5, Some(8)), (0.5, Some(6)), (2.0, Some(5)), (1.0, None), (1.0, Some(4)), (2.0, Some(6)), (1.0, Some(5)), (1.0, Some(7)), (2.0, Some(5)), (2.0, Some(4)), (2.0, None)],
        swing: 0.12,
        dull: 8800.0,
        lead: Lead::Saz,
        kicks: [2.5, 1.5],
        night: false,
        rain: false,
    },
    Piece {
        title: "Sabah Olmadan",
        bpm: 60.0,
        root: 62.0,
        mode: DORIAN,
        first: [3, 0, 3, 0],
        second: [2, 6, 3, 4],
        tune: &[(1.0, None), (2.0, Some(5)), (1.0, Some(4)), (3.0, Some(2)), (1.0, None), (1.0, None), (1.0, Some(3)), (1.0, Some(5)), (1.0, Some(7)), (3.0, Some(6)), (1.0, None)],
        answer: &[(2.0, Some(8)), (2.0, Some(6)), (1.0, None), (1.0, Some(5)), (2.0, Some(3)), (1.5, Some(5)), (0.5, Some(4)), (2.0, Some(3)), (2.0, Some(1)), (2.0, None)],
        swing: 0.05,
        dull: 6400.0,
        lead: Lead::Keys,
        kicks: [2.5, 2.5],
        night: true,
        rain: false,
    },
];
const BARS: usize = 36;

impl Piece {
    fn note(&self, degree: i32) -> f32 {
        self.root + (degree.div_euclid(7) * 12 + self.mode.at(degree.rem_euclid(7) as usize)) as f32
    }
    /// Third, fifth, seventh and ninth, each folded into the middle of the keyboard so that hands hardly move.
    fn chord(&self, d: i32) -> [f32; 4] {
        [(2, 55.0), (4, 50.0), (6, 55.0), (8, 59.0)].map(|(k, from)| self.pitch(d + k, from))
    }
    /// The note in the octave that starts at `from`.
    fn pitch(&self, degree: i32, from: f32) -> f32 {
        from + (self.note(degree) - from).rem_euclid(12.0)
    }
    pub fn mood(&self) -> &'static str {
        match (self.night, self.rain) {
            (_, true) => tr("yağmurlu günlere", "for rainy days"),
            (true, _) => tr("gecenin geç saatlerine", "for the small hours"),
            _ => tr("her saate", "for any hour"),
        }
    }
    pub fn length(&self) -> f32 {
        BARS as f32 * 240.0 / self.bpm
    }
    /// Plays the whole piece; `hands` is how many threads share the work.
    pub fn render(&self, hands: usize) -> Clip {
        let hands = hands.max(1);
        let tapes: Vec<Tape> = std::thread::scope(|s| {
            let all: Vec<_> = (0..hands).map(|k| s.spawn(move || self.record(k, hands))).collect();
            all.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        let mut t = Tape::new(BARS as f32 * 4.0, self.bpm, false);
        tapes.iter().for_each(|o| t.merge(o));
        t.worn(self.dull, self.bpm as u32);
        t.fade(1.6, 5.0);
        t.print(0.1)
    }
    /// One player's share: every `of`-th bar.
    fn record(&self, who: usize, of: usize) -> Tape {
        let mut t = Tape::new(BARS as f32 * 4.0, self.bpm, false);
        let seed = self.title.bytes().fold(7, |a: u32, b| hash(a ^ u32::from(b)));
        for bar in (0..BARS).filter(|b| b % of == who) {
            let r = &mut Rng::new(hash(seed ^ bar as u32));
            let at = bar as f32 * 4.0;
            // Opening, first, second, first again, and a close.
            let (second, drums, sung) = match bar {
                0..4 => (false, false, false),
                4..12 => (false, true, bar >= 8),
                12..20 => (true, true, true),
                20..28 => (false, true, true),
                28..32 => (true, true, false),
                _ => (false, false, true),
            };
            let d = if second { self.second } else { self.first }.at(bar % 4);
            let v = self.chord(d);
            // The hand rolls the chord a little and strikes it again after the third beat.
            for (k, n) in v.into_iter().enumerate() {
                t.keys(at + k as f32 * 0.03, 2.3, n, 0.36 + r.range(-0.03, 0.03));
                if bar % 2 == 0 || !drums {
                    t.keys(at + 2.5 + self.swing + k as f32 * 0.018, 1.3, n, 0.24);
                }
            }
            let low = self.pitch(d, 33.0);
            t.bass(at, 1.7, low, 0.62);
            t.bass(at + 2.5 + self.swing, 1.1, if bar % 4 == 3 { low + 7.0 } else { low }, 0.46);
            if drums {
                self.beat(&mut t, r, at, bar);
            }
            if sung && bar % 4 == 0 {
                let high = bar < 32 && self.root < 59.0 && !matches!(self.lead, Lead::Ney);
                self.sing(&mut t, if second { self.answer } else { self.tune }, at, if high { 12.0 } else { 0.0 });
            }
        }
        t
    }
    fn beat(&self, t: &mut Tape, r: &mut Rng, at: f32, bar: usize) {
        let late = 0.025;
        t.drum(Drum::Kick, at, 0.5);
        t.drum(Drum::Kick, at + self.kicks.at(bar % 2) + self.swing, 0.36);
        for q in [1.0, 3.0] {
            t.drum(Drum::Snare, at + q + late, 0.3 + r.range(-0.02, 0.02));
        }
        for k in 0..8 {
            let q = k as f32 * 0.5 + if k % 2 == 1 { self.swing } else { 0.0 };
            t.drum(Drum::Hat, at + q + late * 0.5, if k % 2 == 1 { 0.26 } else { 0.16 } * r.range(0.75, 1.2));
        }
        if bar % 4 == 3 {
            t.drum(Drum::Snare, at + 3.75, 0.1);
        }
    }
    fn sing(&self, t: &mut Tape, tune: Tune, from: f32, up: f32) {
        let mut at = from;
        for (len, d) in tune {
            if let Some(d) = d {
                let push = if at.fract() > 0.4 { self.swing } else { 0.0 };
                let (at, n) = (at + push + 0.02, self.note(*d) + up);
                match self.lead {
                    Lead::Keys => t.keys(at, len + 0.4, n, 0.44),
                    Lead::Saz => t.saz(at, n - 12.0, 0.42, len * 60.0 / self.bpm + 0.7),
                    Lead::Ney => t.ney(at, *len, n, 0.34),
                }
            }
            at += len;
        }
    }
}

/// What plays in the games room: on or off, the piece, the one after it and the few before.
#[derive(Default)]
pub struct Deck {
    pub on: bool,
    pub now: usize,
    next: usize,
    pub at: f32,
    past: VecDeque<usize>,
    /// Seconds the button has been held.
    held: f32,
}
/// Picks a piece that has not been heard lately; night and rain favour their own.
fn pick(past: &VecDeque<usize>, night: bool, rain: bool, r: &mut Rng) -> usize {
    let weigh = |k: usize| {
        let Some(p) = PIECES.get(k).filter(|_| !past.contains(&k)) else { return 0.0 };
        let fits = |own: bool, now: bool| {
            if own == now {
                1.0
            } else if own {
                0.15
            } else {
                0.5
            }
        };
        1.0f32 * fits(p.night, night) * fits(p.rain, rain)
    };
    let mut left = r.range(0.0, (0..PIECES.len()).map(weigh).sum());
    (0..PIECES.len())
        .find(|k| {
            left -= weigh(*k);
            weigh(*k) > 0.0 && left <= 0.0
        })
        .unwrap_or_else(|| (0..PIECES.len()).rfind(|k| !past.contains(k)).unwrap_or(0))
}

impl Game {
    pub fn play_piece(&mut self, k: usize) {
        self.deck.now = k.min(PIECES.len() - 1);
        (self.deck.on, self.deck.at, self.cell.tune) = (true, 0.0, 0);
        self.deck.past.push_back(self.deck.now);
        while self.deck.past.len() > 4 {
            self.deck.past.pop_front();
        }
        self.queue_piece();
    }
    fn queue_piece(&mut self) {
        let night = !(6.0..21.5).contains(&self.hour);
        self.deck.next = pick(&self.deck.past, night, self.weather.rain > 0.2, &mut self.rng);
    }
    pub fn skip_piece(&mut self) {
        self.play_piece(self.deck.next);
    }
    pub fn toggle_lofi(&mut self) {
        if self.deck.on {
            self.deck.on = false;
        } else if self.deck.past.is_empty() {
            self.queue_piece();
            self.skip_piece();
        } else {
            (self.deck.on, self.cell.tune) = (true, 0);
        }
        audio::ui(audio::Snd::Switch);
    }
    /// The button on the speakers: a tap starts the music or skips, holding it stops.
    pub fn press_speaker(&mut self, down: bool, dt: f32) {
        // A press that has already stopped the music does nothing more when let go.
        const SPENT: f32 = 1e3;
        let was = self.deck.held;
        self.deck.held = if down { was + dt } else { 0.0 };
        if self.deck.on && was < SPENT && self.deck.held >= 0.5 {
            self.toggle_lofi();
            self.deck.held = SPENT;
        } else if !down && was > 0.0 && was < SPENT {
            if self.deck.on {
                self.skip_piece();
                audio::ui(audio::Snd::Switch);
            } else {
                self.toggle_lofi();
            }
        }
    }
    /// The speakers on the big desk, if he is at home with them and they play.
    pub fn lofi(&self) -> Option<(OnAir, V3)> {
        let f = self.fixture_frame(Fit::Tower).filter(|_| self.deck.on && self.live())?;
        Some((OnAir { station: LOFI, song: self.deck.now, at: self.deck.at }, f.point(v3(-0.04, 0.12, -0.1))))
    }
    pub fn save_deck(&self, m: &mut BTreeMap<String, String>) {
        m.insert("lofi".into(), format!("{} {} {:.0}", u8::from(self.deck.on), self.deck.now, self.deck.at));
    }
    pub fn load_deck(&mut self, m: &BTreeMap<String, String>) {
        self.deck = Deck::default();
        if let [on, now, at] = crate::config::list(m, "lofi")[..] {
            self.play_piece(now as usize);
            (self.deck.on, self.deck.at) = (on > 0.5, at.max(0.0));
        }
    }
    pub fn run_deck(&mut self, dt: f32) {
        // The radio on a computer or the phone takes over.
        self.deck.on &= self.cell.tune == 0;
        let Some((on, _)) = self.lofi() else { return };
        // The piece waits until it has been composed.
        if audio::ready(on) {
            self.deck.at += dt;
            audio::warm(OnAir { song: self.deck.next, ..on });
        }
        if self.deck.at >= PIECES.get(self.deck.now).map_or(0.0, Piece::length) {
            self.skip_piece();
        }
    }
    /// How much of the music gets through to the ear, and how muffled it is.
    pub fn through(&self, from: V3) -> (f32, f32) {
        let ear = self.me.pos + UP * 1.5;
        let d = from - ear;
        let far = d.len();
        let open = self.room.as_ref().is_none_or(|r| r.ray(ear, d.norm(), far) > far - 0.5);
        let g = 1.0 / (1.0 + (far * far * 0.05));
        if open { (g, 0.0) } else { (g * 0.5, 0.85) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_play_through() {
        std::thread::scope(|scope| {
            for p in &PIECES {
                scope.spawn(|| {
                    for tune in [p.tune, p.answer] {
                        assert!((tune.iter().map(|n| n.0).sum::<f32>() - 16.0).abs() < 0.01, "{}", p.title);
                    }
                    let c = p.render(2);
                    let loud = |a: usize| c.iter().skip(a * 48000).take(48000).map(|v| f32::from(v[0]).abs()).sum::<f32>() / 48000.0;
                    assert!((2..p.length() as usize - 5).all(|a| loud(a) > 200.0), "{} has a hole", p.title);
                    if let Ok(dir) = std::env::var("MANIAN_SONGS") {
                        let raw: Vec<u8> = c.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
                        assert!(std::fs::write(format!("{dir}/{}.raw", p.title), raw).is_ok());
                    }
                });
            }
        });
    }
    #[test]
    fn the_same_piece_does_not_come_back_soon() {
        let (mut past, mut r, mut wet) = (VecDeque::new(), Rng::new(5), 0);
        for _ in 0..400 {
            let k = pick(&past, false, true, &mut r);
            assert!(!past.contains(&k));
            wet += usize::from(PIECES.get(k).is_some_and(|p| p.rain));
            past.push_back(k);
            if past.len() > 4 {
                past.pop_front();
            }
        }
        assert!(wet > 130, "rain brings its own: {wet}");
    }
}
