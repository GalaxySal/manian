//! Radio stations: what is on the air, and the songs they play.
use crate::math::*;
use crate::music::{Clip, Drum, Tape};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    Pop,
    Folk,
    Jazz,
    Dance,
}
type Mode = [u8; 7];
const MINOR: Mode = [0, 2, 3, 5, 7, 8, 10];
const DORIAN: Mode = [0, 2, 3, 5, 7, 9, 10];
const HICAZ: Mode = [0, 1, 4, 5, 7, 8, 10];
const PHRYGIAN: Mode = [0, 1, 3, 5, 7, 8, 10];
const MAJOR: Mode = [0, 2, 4, 5, 7, 9, 11];

pub struct Song {
    pub title: &'static str,
    pub band: &'static str,
    style: Style,
    bpm: f32,
    root: u8,
    mode: Mode,
    /// Scale degrees of the chords under the verse and the chorus.
    verse: [i32; 4],
    chorus: [i32; 4],
}
pub struct Station {
    pub name: &'static str,
    pub dial: &'static str,
    pub songs: [Song; 4],
}
#[allow(clippy::too_many_arguments)]
const fn song(title: &'static str, band: &'static str, style: Style, bpm: f32, root: u8, mode: Mode, verse: [i32; 4], chorus: [i32; 4]) -> Song {
    Song { title, band, style, bpm, root, mode, verse, chorus }
}
pub static STATIONS: [Station; 4] = [
    Station {
        name: "Körfez FM",
        dial: "92.4",
        songs: [
            song("Son Vapur", "Mavi Yaka", Style::Pop, 104.0, 57, MINOR, [0, 5, 2, 6], [5, 6, 0, 0]),
            song("Balkonda Işık", "Derya Aksu", Style::Pop, 92.0, 62, MINOR, [0, 3, 6, 2], [5, 2, 6, 0]),
            song("Tuzlu Rüzgâr", "Yaz Kasedi", Style::Pop, 116.0, 60, MAJOR, [0, 4, 5, 3], [3, 4, 0, 5]),
            song("Numaranı Sildim", "Mavi Yaka", Style::Pop, 98.0, 59, PHRYGIAN, [0, 1, 0, 6], [5, 6, 1, 0]),
        ],
    },
    Station {
        name: "Radyo Hisar",
        dial: "97.1",
        songs: [
            song("Yayla Dumanı", "Hisar Saz Evi", Style::Folk, 200.0, 57, DORIAN, [0, 6, 3, 0], [3, 0, 6, 0]),
            song("Kara Köprü", "Veli Tunagöz", Style::Folk, 172.0, 55, HICAZ, [0, 1, 0, 6], [3, 1, 6, 0]),
            song("Harman Sonu", "Hisar Saz Evi", Style::Folk, 224.0, 62, MINOR, [0, 0, 6, 0], [2, 6, 3, 0]),
            song("Mektup Gelmez", "Zehra Ayaz", Style::Folk, 150.0, 57, PHRYGIAN, [0, 1, 6, 0], [5, 6, 1, 0]),
        ],
    },
    Station {
        name: "Gece Hattı",
        dial: "101.6",
        songs: [
            song("Camda Yağmur", "Rıhtım Üçlüsü", Style::Jazz, 76.0, 60, DORIAN, [0, 3, 1, 4], [3, 6, 2, 4]),
            song("Üçüncü Kahve", "Rıhtım Üçlüsü", Style::Jazz, 96.0, 58, MAJOR, [0, 5, 1, 4], [3, 2, 1, 4]),
            song("Boş Tramvay", "Nadir Elçin", Style::Jazz, 66.0, 62, MINOR, [0, 5, 3, 4], [5, 2, 3, 4]),
            song("Fener Altı", "Nadir Elçin", Style::Jazz, 88.0, 57, DORIAN, [0, 6, 5, 4], [2, 6, 3, 4]),
        ],
    },
    Station {
        name: "Radyo Demir",
        dial: "104.9",
        songs: [
            song("Vardiya", "Çelik Hat", Style::Dance, 126.0, 57, MINOR, [0, 0, 5, 6], [5, 6, 0, 2]),
            song("Kırmızı Işık", "Sinyal", Style::Dance, 122.0, 62, PHRYGIAN, [0, 0, 1, 0], [5, 6, 1, 0]),
            song("Çevre Yolu", "Çelik Hat", Style::Dance, 132.0, 55, DORIAN, [0, 6, 3, 0], [3, 6, 0, 0]),
            song("Asma Kat", "Sinyal", Style::Dance, 118.0, 60, HICAZ, [0, 1, 0, 1], [3, 1, 6, 0]),
        ],
    },
];

/// Stands after the stations: the pieces of the games room.
pub const LOFI: usize = STATIONS.len();

/// Something a receiver is tuned to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct OnAir {
    pub station: usize,
    pub song: usize,
    /// Seconds since the song began.
    pub at: f32,
}
impl OnAir {
    pub fn same(self, o: Self) -> bool {
        (self.station, self.song) == (o.station, o.song)
    }
    pub fn next(self) -> Self {
        Self { song: (self.song + 1) % 4, at: 0.0, ..self }
    }
    /// Composes what is on, by several hands at once.
    pub fn render(self, hands: usize) -> Option<Clip> {
        if self.station == LOFI { crate::lofi::PIECES.get(self.song).map(|p| p.render(hands)) } else { self.song().map(|s| s.render(hands)) }
    }
    pub fn song(self) -> Option<&'static Song> {
        STATIONS.get(self.station)?.songs.get(self.song)
    }
}
/// What a station plays once the game has run for `clock` seconds; stations go on while nobody listens.
pub fn on_air(station: usize, clock: f64) -> OnAir {
    let lengths = STATIONS.get(station).map_or([1.0; 4], |s| [0, 1, 2, 3].map(|k| s.songs.get(k).map_or(1.0, Song::length)));
    let mut at = ((clock + station as f64 * 83.0) % f64::from(lengths.iter().sum::<f32>())) as f32;
    for (song, l) in lengths.into_iter().enumerate() {
        if at < l {
            return OnAir { station, song, at };
        }
        at -= l;
    }
    OnAir { station, song: 0, at: 0.0 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Intro,
    Verse,
    Chorus,
    Solo,
    Outro,
}
const FORM: [(Part, usize); 7] = [(Part::Intro, 4), (Part::Verse, 8), (Part::Chorus, 8), (Part::Solo, 8), (Part::Verse, 8), (Part::Chorus, 8), (Part::Outro, 4)];
const BARS: usize = 48;

impl Song {
    fn meter(&self) -> f32 {
        if self.style == Style::Folk { 9.0 } else { 4.0 }
    }
    /// Beats, with a few left at the end for the last notes to ring.
    fn beats(&self) -> f32 {
        BARS as f32 * self.meter() + self.meter()
    }
    fn length(&self) -> f32 {
        self.beats() * 60.0 / self.bpm
    }
    fn note(&self, degree: i32) -> f32 {
        f32::from(self.root) + (degree.div_euclid(7) * 12) as f32 + f32::from(self.mode.at(degree.rem_euclid(7) as usize))
    }
    /// An eight-bar melody: a two-bar idea, its answer, the idea again and a close on the home note.
    fn melody(&self, chords: [i32; 4], seed: u32, high: i32) -> Vec<(f32, f32, i32)> {
        let mut r = Rng::new(seed);
        let rhythms: &[&[f32]] = match self.style {
            Style::Folk => &[&[0.0, 2.0, 4.0, 6.0, 7.0, 8.0, 9.0, 11.0, 13.0, 15.0], &[0.0, 2.0, 3.0, 4.0, 6.0, 9.0, 11.0, 13.0, 15.0, 17.0], &[0.0, 4.0, 6.0, 8.0, 9.0, 13.0, 15.0]],
            Style::Jazz => &[&[0.66, 1.0, 1.66, 3.0, 4.66, 5.66, 6.0], &[0.0, 1.66, 2.0, 2.66, 4.0, 5.66], &[1.0, 1.66, 2.0, 3.66, 5.0, 5.66, 6.66]],
            Style::Pop => &[&[0.0, 0.5, 1.0, 2.0, 2.5, 3.5, 4.5, 5.0, 6.0], &[0.5, 1.0, 1.5, 2.5, 3.0, 4.0, 5.5, 6.0], &[0.0, 1.0, 1.5, 2.0, 3.0, 3.5, 4.0, 5.0]],
            Style::Dance => &[&[0.0, 0.75, 1.5, 2.0, 2.75, 3.5, 4.0, 4.75, 5.5], &[0.0, 0.5, 1.5, 2.0, 3.0, 3.5, 4.0, 5.5, 6.0]],
        };
        let rhythm = rhythms.at(r.below(rhythms.len()));
        let steps: Vec<i32> = rhythm.iter().map(|_| [-1, 1, -1, 1, 2, -2, 0].at(r.below(7))).collect();
        let bar = self.meter();
        let mut out: Vec<(f32, f32, i32)> = Vec::new();
        for idea in 0..4usize {
            let start = idea as f32 * bar * 2.0;
            let mut d = high + [0, 1, 0, -1].at(idea);
            for (k, (q, step)) in rhythm.iter().zip(&steps).enumerate() {
                if idea == 3 && *q >= bar {
                    break;
                }
                let chord = chords.at((idea * 2 + usize::from(*q >= bar)) % 4);
                d += if idea % 2 == 1 && k > 3 { -step } else { *step };
                d = d.clamp(high - 4, high + 5);
                let strong = (*q / if self.style == Style::Folk { 2.0 } else { 1.0 }).fract() < 0.01;
                if strong && !matches!((d - chord).rem_euclid(7), 0 | 2 | 4) {
                    d += if (d + 1 - chord).rem_euclid(7) % 2 == 0 && (d + 1 - chord).rem_euclid(7) < 5 { 1 } else { -1 };
                }
                out.push((start + q, 0.0, d));
            }
        }
        let home = if high >= 7 { 7 } else { 0 };
        out.push((bar * 7.0, 0.0, home));
        let ends: Vec<f32> = out.iter().skip(1).map(|n| n.0).chain([bar * 8.0]).collect();
        for (n, e) in out.iter_mut().zip(ends) {
            n.1 = (e - n.0).min(bar * 0.8);
        }
        out
    }
    /// Plays the whole song; `hands` is how many threads share the work.
    pub fn render(&self, hands: usize) -> Clip {
        let hands = hands.max(1);
        let tapes: Vec<Tape> = std::thread::scope(|s| {
            let all: Vec<_> = (0..hands).map(|k| s.spawn(move || self.record(k, hands))).collect();
            all.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        let mut t = Tape::new(self.beats(), self.bpm, false);
        tapes.iter().for_each(|o| t.merge(o));
        t.print(0.12)
    }
    /// One player's share: every `of`-th bar, and the tune of every `of`-th part.
    fn record(&self, who: usize, of: usize) -> Tape {
        let mut t = Tape::new(self.beats(), self.bpm, false);
        let seed = self.title.bytes().fold(self.root.into(), |a: u32, b| hash(a ^ u32::from(b)));
        let bar = self.meter();
        let mut first = 0usize;
        for (n, (part, bars)) in FORM.into_iter().enumerate() {
            let chords = if matches!(part, Part::Chorus | Part::Solo) { self.chorus } else { self.verse };
            for b in (0..bars).filter(|b| (first + b) % of == who) {
                self.band(&mut t, part, (first + b) as f32 * bar, b, chords.at(b % 4), b + 1 == bars);
            }
            let tune = match part {
                Part::Verse => Some((seed, 4)),
                Part::Chorus => Some((seed ^ 77, 8)),
                Part::Solo => Some((seed ^ 501, 7)),
                Part::Intro | Part::Outro => None,
            };
            if let Some((seed, high)) = tune.filter(|_| n % of == who) {
                self.lead(&mut t, first as f32 * bar, &self.melody(chords, seed, high), part);
            }
            first += bars;
        }
        if who == 0 {
            let end = BARS as f32 * bar;
            for d in [0, 2, 4] {
                t.piano(end, bar, self.note(d), 0.35);
            }
            t.bass(end, bar, self.note(0) - 24.0, 0.6);
        }
        t
    }
    fn lead(&self, t: &mut Tape, base: f32, notes: &[(f32, f32, i32)], part: Part) {
        for (k, (at, len, d)) in notes.iter().enumerate() {
            let (at, len, n) = (base + at, *len, self.note(*d));
            let seconds = len * 60.0 / self.bpm;
            let v = if k % 3 == 0 { 0.62 } else { 0.52 };
            match (self.style, part) {
                (Style::Pop, Part::Solo) | (Style::Folk, Part::Chorus) => t.ney(at, len, n, 0.55),
                (Style::Pop, _) => {
                    t.saz(at, n, v, seconds * 0.8 + 0.5);
                    if part == Part::Chorus {
                        t.strings(at, len, n + 12.0, 0.22, 0.08);
                    }
                }
                (Style::Folk, _) => {
                    t.saz(at, n, v + 0.06, seconds + 0.6);
                    if len >= 3.0 {
                        for q in 1..len as usize {
                            t.saz(at + q as f32, n, 0.24, 0.4);
                        }
                    }
                }
                (Style::Jazz, Part::Solo) => t.ney(at, len, n - 12.0, 0.4),
                (Style::Jazz, _) => t.piano(at, len + 0.3, n, v - 0.06),
                (Style::Dance, Part::Solo) => t.saz(at, n, 0.62, seconds * 0.7 + 0.4),
                (Style::Dance, _) => t.brass(at, len * 0.7, n, 0.42),
            }
        }
    }
    /// One bar of everybody who is not carrying the tune.
    fn band(&self, t: &mut Tape, part: Part, at: f32, b: usize, chord: i32, last: bool) {
        let tones = [chord, chord + 2, chord + 4].map(|d| self.note(d.rem_euclid(7) + if d % 7 > 4 { -7 } else { 0 }));
        let low = self.note(chord) - 24.0;
        let low = if low < 33.0 { low + 12.0 } else { low };
        let full = !matches!(part, Part::Intro) || b >= 2;
        let lift = matches!(part, Part::Chorus | Part::Solo);
        match self.style {
            Style::Pop => {
                for (q, len, n, v) in [(0.0, 1.2, low, 0.8), (1.5, 0.4, low, 0.5), (2.0, 0.9, low + 7.0, 0.62), (3.5, 0.4, low + 12.0, 0.46)] {
                    t.bass(at + q, len, n, v);
                }
                for q in [0.5, 1.5, 2.5, 3.5] {
                    for n in tones {
                        t.piano(at + q, 0.35, n, 0.22);
                    }
                }
                if lift {
                    for n in tones {
                        t.strings(at, 4.0, n, 0.2, 0.4);
                    }
                }
                if full {
                    t.drum(Drum::Kick, at, 0.62);
                    t.drum(Drum::Kick, at + 2.5, 0.45);
                    t.drum(Drum::Snare, at + 1.0, 0.4);
                    t.drum(Drum::Snare, at + 3.0, 0.44);
                    for q in 0..8 {
                        t.drum(Drum::Hat, at + q as f32 * 0.5, if q % 2 == 0 { 0.16 } else { 0.26 });
                    }
                    for (q, d) in [(0.75, Drum::Tek), (1.75, Drum::Dum), (3.25, Drum::Tek)] {
                        t.drum(d, at + q, 0.3);
                    }
                }
            }
            Style::Folk => {
                t.bass(at, 3.5, low, 0.55);
                t.bass(at + 6.0, 2.5, low + 7.0, 0.42);
                for (k, q) in [0.0, 2.0, 4.0, 6.0, 7.0, 8.0].into_iter().enumerate() {
                    t.saz(at + q, tones.at(k % 3) - 12.0, if k == 0 { 0.36 } else { 0.22 }, 1.1);
                }
                if full {
                    for (q, d, v) in [(0.0, Drum::Dum, 0.64), (2.0, Drum::Tek, 0.32), (4.0, Drum::Dum, 0.44), (6.0, Drum::Tek, 0.46), (7.0, Drum::Tek, 0.2), (8.0, Drum::Tek, 0.34)] {
                        t.drum(d, at + q, v);
                    }
                }
                if lift {
                    t.strings(at, 9.0, self.note(chord), 0.18, 0.7);
                }
            }
            Style::Jazz => {
                let walk = [low, low + 3.0 + f32::from(b.is_multiple_of(2)), low + 7.0, low + if last { 11.0 } else { 9.0 }];
                for (q, n) in walk.into_iter().enumerate() {
                    t.bass(at + q as f32, 0.9, n, if q == 0 { 0.66 } else { 0.52 });
                }
                for (q, len) in if b.is_multiple_of(2) { [(0.0, 1.4), (2.66, 0.5)] } else { [(1.0, 0.4), (2.66, 1.0)] } {
                    for n in tones.into_iter().chain([self.note(chord + 6)]) {
                        t.piano(at + q, len, n, 0.2);
                    }
                }
                if full {
                    for (q, v) in [(0.0, 0.2), (1.0, 0.34), (1.66, 0.16), (2.0, 0.2), (3.0, 0.34), (3.66, 0.18)] {
                        t.drum(Drum::Shaker, at + q, v * 1.4);
                    }
                    t.drum(Drum::Hat, at + 1.0, 0.2);
                    t.drum(Drum::Hat, at + 3.0, 0.2);
                    if b % 4 == 3 {
                        t.drum(Drum::Snare, at + 3.66, 0.14);
                    }
                }
                if lift {
                    t.strings(at, 4.0, tones.at(1), 0.14, 0.9);
                }
            }
            Style::Dance => {
                for q in 0..8 {
                    let q = q as f32 * 0.5;
                    t.bass(at + q, 0.32, if q.fract() > 0.0 { low + 12.0 } else { low }, 0.72);
                }
                if full {
                    for q in 0..4 {
                        t.drum(Drum::Kick, at + q as f32, 0.78);
                        t.drum(Drum::Hat, at + q as f32 + 0.5, 0.36);
                    }
                    t.drum(Drum::Snare, at + 1.0, 0.42);
                    t.drum(Drum::Snare, at + 3.0, 0.42);
                }
                for (q, d) in [(0.75, Drum::Tek), (1.5, Drum::Dum), (2.25, Drum::Tek), (2.75, Drum::Tek), (3.5, Drum::Dum)] {
                    t.drum(d, at + q, 0.34);
                }
                for q in [0.75, 1.5, 2.75] {
                    for n in tones {
                        t.piano(at + q, 0.2, n + 12.0, 0.22);
                    }
                }
                if lift {
                    for n in tones {
                        t.strings(at, 4.0, n, 0.24, 0.15);
                    }
                }
            }
        }
        if last && full && self.style != Style::Jazz {
            for (k, v) in [0.26, 0.34, 0.44].into_iter().enumerate() {
                t.drum(Drum::Tom, at + bar_end(self.meter()) + k as f32 * self.meter() / 16.0, v);
            }
        }
    }
}
fn bar_end(meter: f32) -> f32 {
    meter * 13.0 / 16.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stations_never_stop() {
        for s in 0..STATIONS.len() {
            let mut last = on_air(s, 0.0);
            for k in 1..4000 {
                let now = on_air(s, f64::from(k) * 0.5);
                assert!(now.same(last) && now.at > last.at || now.same(last.next()) && now.at < 0.6);
                assert!(now.song().is_some_and(|x| now.at < x.length()));
                last = now;
            }
        }
    }
    #[test]
    fn songs_are_whole() {
        std::thread::scope(|scope| {
            for s in &STATIONS {
                scope.spawn(|| {
                    for x in &s.songs {
                        let c = x.render(2);
                        assert!((c.len() as f32 / 48000.0 - x.length()).abs() < 0.1, "{}", x.title);
                        let loud = |a: usize| c.iter().skip(a * 48000).take(48000).map(|v| f32::from(v[0]).abs()).sum::<f32>() / 48000.0;
                        assert!((2..x.length() as usize - 6).all(|a| loud(a) > 250.0), "{} has a hole", x.title);
                        if let Ok(dir) = std::env::var("MANIAN_SONGS") {
                            let raw: Vec<u8> = c.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
                            assert!(std::fs::write(format!("{dir}/{}.raw", x.title), raw).is_ok());
                        }
                    }
                });
            }
        });
    }
}
