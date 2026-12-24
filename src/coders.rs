//! What stands on the screens of an office: letters being written, and the developers' code with its slips, builds and fixes.
use crate::math::*;
use crate::ui::{Col, Font, Ui, fade, tr};
use std::collections::VecDeque;

const JOBS: &str = include_str!("../assets/coders.mn");
/// The letters clerks write: notices and reports of this country.
const LETTERS: [[&str; 2]; 8] = [
    ["Eksik imza", "Sayın yetkili,\nDün gönderdiğiniz belgeler elimize ulaştı. Eksik olan imza sayfasını hafta sonuna kadar bekliyoruz.\nİyi çalışmalar dileriz."],
    ["Toplantı", "Toplantı yarın saat onda, ikinci kattaki odada yapılacak. Geçen ayın sonuçlarını ve yeni bütçeyi konuşacağız.\nLütfen notlarınızı yanınızda getirin."],
    ["Kira sözleşmesi", "Kira sözleşmesi iki taraf arasında bir yıl için yapılmıştır. Taraflar koşulları okumuş ve kabul etmiştir."],
    ["Depo sayımı", "Depodaki sayım bitti. Raflardaki kutuların çoğu listeyle aynı, yalnız üç koli eksik çıktı.\nNakliye firmasına yazdım, cevap bekliyorum."],
    ["Teslim günü", "Müşterimiz teslim gününü öne almak istiyor. Araç boşsa perşembe sabahı yola çıkabiliriz, değilse cuma öğleden sonra uygun."],
    ["Tadilat izni", "Belediyeye verdiğimiz dilekçe kabul edildi. Tadilat için gereken izin bu hafta içinde çıkacak, ustalara haber verelim."],
    ["Elektrik gideri", "Bu ayki elektrik gideri geçen aya göre biraz düştü. Akşamları açık kalan ışıkları kapatmamız işe yaramış görünüyor."],
    ["Hoş geldin", "Yeni gelen arkadaşımıza hoş geldin diyoruz. Masası pencerenin yanında hazır, ilk hafta ona Levent Bey yardım edecek."],
];

/// How somebody works; it stays with the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Way {
    #[default]
    Clerk,
    /// Every line by hand.
    Hand,
    /// Reads the assistant's pale suggestions and takes or drops them.
    Hints,
    /// Tells the assistant what is wanted and goes through its changes.
    Tasks,
}
pub struct Job {
    pub product: usize,
    pub step: usize,
    file: &'static str,
    pub tell: [&'static str; 2],
    ask: [&'static str; 2],
    keep: Vec<&'static str>,
    /// Each line, and for one of them how it is first got wrong.
    new: Vec<(&'static str, Option<&'static str>)>,
    fail: [&'static str; 2],
    good: [&'static str; 2],
    tail: Vec<&'static str>,
}
pub fn jobs() -> Vec<Job> {
    let two = |s: &'static str| s.split_once('|').map_or([s, s], |(a, b)| [a.trim(), b.trim()]);
    let mut out: Vec<Job> = Vec::new();
    let mut part = "";
    for l in JOBS.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        if let Some(rest) = l.strip_prefix("job ") {
            let mut w = rest.split(' ');
            let mut n = || w.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let (product, step) = (n(), n());
            out.push(Job { product, step, file: w.next().unwrap_or(""), tell: [""; 2], ask: [""; 2], keep: Vec::new(), new: Vec::new(), fail: [""; 2], good: [""; 2], tail: Vec::new() });
            continue;
        }
        let Some(j) = out.last_mut() else { continue };
        // Code is indented by two on top of its own indentation.
        let code = l.strip_prefix("  ");
        match (part, code, l.split_once(' ')) {
            (_, None, Some(("tell", r))) => j.tell = two(r),
            (_, None, Some(("ask", r))) => j.ask = two(r),
            (_, None, Some(("fail", r))) => j.fail = two(r),
            (_, None, Some(("good", r))) => j.good = two(r),
            (_, None, Some(("!", r))) => {
                if let Some((bad, right)) = r.split_once(" => ") {
                    j.new.push((right.strip_prefix("  ").unwrap_or(right), Some(bad)));
                }
            }
            (_, None, _) => part = l.trim(),
            ("keep", Some(c), _) => j.keep.push(c),
            ("new", Some(c), _) => j.new.push((c, None)),
            (_, Some(c), _) => j.tail.push(c),
        }
    }
    out
}

/// One thing the hands or the machine do next.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Type(char),
    /// Into the assistant's panel instead of the code.
    Ask(char),
    Enter,
    Send,
    Back,
    /// Takes the pale suggestion.
    Take,
    Wait(f32),
    Hint(String),
    Go(usize, usize),
    /// A line put in by the assistant, and those lines accepted.
    Put(usize, String),
    Reply(String),
    Keep,
    Say(Tone, String),
    Fresh(usize),
}
impl Act {
    /// The key it takes, where it takes one.
    pub fn key(&self) -> Option<char> {
        match self {
            Self::Type(c) | Self::Ask(c) => Some(*c),
            Self::Enter | Self::Send => Some('\n'),
            Self::Back => Some('\u{8}'),
            Self::Take => Some('\t'),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Plain,
    Bad,
    Good,
}

/// A screen: the text, the cursor and what else shows.
#[derive(Clone, Default)]
pub struct Sheet {
    title: String,
    lines: Vec<String>,
    /// Lines the assistant has put in and nobody has accepted yet.
    fresh: Vec<usize>,
    at: (usize, usize),
    hint: String,
    said: VecDeque<(u8, String)>,
    asked: String,
    reply: String,
    panel: bool,
    code: bool,
    pale: bool,
}
impl Sheet {
    pub fn play(&mut self, a: Act) {
        let (y, x) = self.at;
        match a {
            Act::Type(c) => {
                self.hint.clear();
                if let Some(l) = self.lines.get_mut(y) {
                    let i = byte(l, x);
                    l.insert(i, c);
                    self.at.1 += 1;
                }
            }
            Act::Back => {
                self.hint.clear();
                if let Some(l) = self.lines.get_mut(y).filter(|_| x > 0) {
                    let i = byte(l, x - 1);
                    l.remove(i);
                    self.at.1 -= 1;
                }
            }
            Act::Enter => {
                self.lines.insert((y + 1).min(self.lines.len()), String::new());
                self.at = (y + 1, 0);
            }
            Act::Take => {
                let hint = std::mem::take(&mut self.hint);
                if let Some(l) = self.lines.get_mut(y) {
                    l.push_str(&hint);
                    self.at.1 = l.chars().count();
                }
            }
            Act::Hint(h) => self.hint = h,
            Act::Go(l, c) => self.at = (l, c),
            Act::Put(i, l) => {
                self.lines.insert(i.min(self.lines.len()), l);
                self.fresh.push(i);
                self.at = (i, 0);
            }
            Act::Keep => self.fresh.clear(),
            Act::Ask(c) => self.asked.push(c),
            Act::Send => self.reply = tr("Bakıyorum…", "Looking…").into(),
            Act::Reply(r) => self.reply = r,
            Act::Say(tone, s) => {
                self.said.push_back((tone as u8, s));
                if self.said.len() > 3 {
                    self.said.pop_front();
                }
            }
            Act::Wait(_) | Act::Fresh(_) => {}
        }
    }
}
fn byte(l: &str, x: usize) -> usize {
    l.char_indices().nth(x).map_or(l.len(), |c| c.0)
}

/// A new page and everything done on it, for a clerk or for a developer on job `k`.
pub fn plan(jobs: &[Job], k: usize, way: Way, r: &mut Rng) -> (Sheet, VecDeque<Act>) {
    let mut acts = VecDeque::new();
    let mut sheet = Sheet { pale: r.chance(0.4), ..Sheet::default() };
    let Some(j) = jobs.get(k).filter(|_| way != Way::Clerk) else {
        let [title, text] = LETTERS.at(k % LETTERS.len());
        (sheet.title, sheet.lines) = (title.into(), vec![String::new()]);
        for (i, c) in text.chars().enumerate() {
            if c.is_alphabetic() && i > 4 && r.chance(0.02) {
                acts.extend([Act::Type(near(c)), Act::Wait(r.range(0.2, 0.5)), Act::Back]);
            }
            acts.push_back(if c == '\n' { Act::Enter } else { Act::Type(c) });
            if matches!(c, '.' | ',' | '\n') || c == ' ' && r.chance(0.07) {
                acts.push_back(Act::Wait(r.range(0.3, 1.8)));
            }
        }
        acts.extend([Act::Wait(r.range(6.0, 14.0)), Act::Fresh(r.below(LETTERS.len()))]);
        return (sheet, acts);
    };
    let from = j.keep.len();
    sheet.title = j.file.into();
    (sheet.code, sheet.panel) = (true, way == Way::Tasks);
    sheet.lines = j.keep.iter().map(|l| (*l).to_owned()).collect();
    if way != Way::Tasks {
        sheet.lines.push(String::new());
    }
    sheet.lines.push(String::new());
    sheet.lines.extend(j.tail.iter().map(|l| (*l).to_owned()));
    sheet.at = (from, 0);
    acts.push_back(Act::Wait(r.range(1.0, 3.0)));
    let first = |l: &(&'static str, Option<&'static str>)| l.1.unwrap_or(l.0);
    if way == Way::Tasks {
        acts.extend(tr(j.ask[0], j.ask[1]).chars().map(Act::Ask));
        acts.extend([
            Act::Send,
            Act::Wait(r.range(2.0, 3.5)),
            Act::Reply(format!("{} {}", j.new.len(), tr("satır ekledim. Gözden geçirip dener misin?", "lines added. Will you look them over and try?"))),
        ]);
        for (i, l) in j.new.iter().enumerate() {
            acts.extend([Act::Put(from + i, first(l).to_owned()), Act::Wait(0.25)]);
        }
        // Read line by line before anything is run.
        for (i, l) in j.new.iter().enumerate() {
            acts.extend([Act::Go(from + i, 0), Act::Wait(0.35 + first(l).len() as f32 * 0.03)]);
        }
    } else {
        let stray = r.below(j.new.len().max(2) - 1);
        for (i, l) in j.new.iter().enumerate() {
            let line = first(l);
            let lead = line.chars().count() - line.trim_start().chars().count();
            let all: Vec<char> = line.chars().collect();
            let own = if way == Way::Hints && all.len() > lead + 9 { lead + 3 + r.below(4) } else { all.len() };
            for (x, c) in all.iter().enumerate().take(own) {
                if way == Way::Hand && c.is_alphabetic() && r.chance(0.025) {
                    acts.extend([Act::Type(near(*c)), Act::Wait(r.range(0.2, 0.6)), Act::Back]);
                }
                acts.push_back(Act::Type(*c));
                if x + 1 == lead || *c == ' ' && x > lead && r.chance(0.1) {
                    acts.push_back(Act::Wait(r.range(0.3, 1.6)));
                }
            }
            if own < all.len() {
                if i == stray
                    && let Some((other, _)) = j.new.get(i + 1)
                {
                    // A suggestion that doesn't fit: read, passed over, and typed by hand.
                    acts.extend([Act::Hint(other.trim_start().into()), Act::Wait(r.range(1.2, 2.2))]);
                    acts.extend(all.iter().skip(own).map(|c| Act::Type(*c)));
                } else {
                    acts.extend([Act::Wait(0.3), Act::Hint(all.iter().skip(own).collect()), Act::Wait(r.range(0.7, 1.8)), Act::Take]);
                }
            }
            if i + 1 < j.new.len() {
                acts.push_back(Act::Enter);
            }
            if r.chance(0.3) {
                acts.push_back(Act::Wait(r.range(0.8, 3.0)));
            }
        }
    }
    let run = |acts: &mut VecDeque<Act>, tone: Tone, s: String| {
        acts.extend([Act::Wait(0.8), Act::Say(Tone::Plain, format!("{} {}", tr("derleniyor:", "building:"), j.file)), Act::Wait(1.8), Act::Say(tone, s)]);
    };
    if let Some((i, right, bad)) = j.new.iter().enumerate().find_map(|(i, l)| Some((i, l.0, l.1?))) {
        run(&mut acts, Tone::Bad, format!("{}:{}  {}", j.file, from + i + 1, tr(j.fail[0], j.fail[1])));
        let same = right.chars().zip(bad.chars()).take_while(|(a, b)| a == b).count();
        let end = bad.chars().count();
        acts.extend([Act::Wait(r.range(2.5, 4.5)), Act::Go(from + i, end), Act::Wait(r.range(0.8, 1.6))]);
        acts.extend((same..end).map(|_| Act::Back));
        acts.push_back(Act::Wait(0.6));
        acts.extend(right.chars().skip(same).map(Act::Type));
    }
    run(&mut acts, Tone::Good, tr(j.good[0], j.good[1]).into());
    acts.extend([Act::Keep, Act::Wait(r.range(9.0, 16.0)), Act::Fresh(k)]);
    (sheet, acts)
}
/// The letter a slipping finger finds beside the right one.
fn near(c: char) -> char {
    let row = ["fgğıodrnhpqw", "uieaütkmlyşx", "jövcçzsb"].into_iter().find(|r| r.contains(c));
    let Some(row) = row else { return 'e' };
    let i = row.chars().position(|x| x == c).unwrap_or(0);
    row.chars().nth(if i == 0 { 1 } else { i - 1 }).unwrap_or('e')
}

/// The size a screen is laid out in.
pub const WIDE: V2 = v2(560.0, 332.5);
const WORDS: [&str; 17] = ["iş", "ver", "eğer", "her", "içinde", "sabit", "tür", "sürece", "birlikte", "arkada", "yeni", "ve", "ya", "da", "yok", "geç", "eş"];
fn paint_code(u: &mut Ui, x: f32, y: f32, l: &str, pale: bool, a: f32) -> f32 {
    let ink: [Col; 5] = if pale {
        [[44, 48, 52, 255], [150, 60, 32, 255], [40, 110, 72, 255], [88, 82, 70, 255], [52, 88, 142, 255]]
    } else {
        [[222, 218, 206, 255], [236, 160, 104, 255], [156, 200, 142, 255], [126, 136, 134, 255], [136, 186, 214, 255]]
    };
    let tint = |k: usize| fade(ink.at(k), a);
    if l.trim_start().starts_with("--") {
        return u.text(Font::Mono, x, y, l, tint(3));
    }
    let (mut x, mut word, mut quoted) = (x, String::new(), false);
    let flush = |u: &mut Ui, x: f32, w: &mut String, k: Option<usize>| {
        let kind = k.unwrap_or(if WORDS.contains(&w.as_str()) {
            1
        } else if w.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            4
        } else {
            0
        });
        let end = x + u.measure(Font::Mono, w);
        u.text(Font::Mono, x, y, w, tint(kind));
        w.clear();
        end
    };
    for c in l.chars() {
        if c == '"' {
            if !quoted {
                x = flush(u, x, &mut word, None);
            }
            word.push(c);
            if quoted {
                x = flush(u, x, &mut word, Some(2));
            }
            quoted = !quoted;
        } else if quoted || c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            x = flush(u, x, &mut word, None);
            word.push(c);
            x = flush(u, x, &mut word, Some(0));
        }
    }
    flush(u, x, &mut word, quoted.then_some(2))
}
/// Draws a screen with its corner at the origin.
pub fn paint(u: &mut Ui, s: &Sheet, blink: bool) {
    let (w, h) = (WIDE.x, WIDE.y);
    let caret = |u: &mut Ui, x: f32, y: f32, c: Col| {
        if blink {
            u.rect(x, y + 2.0, 1.8, 16.0, c);
        }
    };
    if !s.code {
        u.rect(0.0, 0.0, w, h, [110, 122, 124, 255]);
        u.rect(0.0, 0.0, w, 26.0, [46, 60, 66, 255]);
        u.text(Font::Small, 12.0, 4.0, &format!("{}  ·  {}", s.title, tr("Yazı", "Letter")), [232, 230, 222, 255]);
        u.rect(52.0, 44.0, w - 104.0, h, [196, 193, 184, 255]);
        let mut y = 72.0;
        for (i, l) in s.lines.iter().enumerate() {
            let rows = u.wrap(Font::Text, l, w - 170.0);
            for (n, row) in rows.iter().enumerate() {
                u.text(Font::Text, 85.0, y, row, [40, 42, 46, 255]);
                if i == s.at.0 && n + 1 == rows.len() {
                    let x = 86.0 + u.measure(Font::Text, row);
                    caret(u, x, y + 2.0, [40, 42, 46, 255]);
                }
                y += 24.0;
            }
        }
        return;
    }
    let (ground, strip, ink, dim): (Col, Col, Col, Col) =
        if s.pale { ([178, 172, 156, 255], [158, 152, 136, 255], [44, 48, 52, 255], [84, 78, 66, 255]) } else { ([30, 38, 42, 255], [22, 28, 31, 255], [222, 218, 206, 255], [104, 116, 118, 255]) };
    let code = if s.panel { w - 168.0 } else { w };
    u.rect(0.0, 0.0, w, h, ground);
    let top = 14.0;
    let shown = 12usize;
    let first = (s.at.0 + 4).saturating_sub(shown);
    for (n, (i, l)) in s.lines.iter().enumerate().skip(first).take(shown).enumerate() {
        let y = top + n as f32 * 18.6;
        if s.fresh.contains(&i) {
            u.rect(34.0, y - 1.0, code - 34.0, 18.6, if s.pale { [150, 178, 138, 255] } else { [32, 54, 48, 255] });
        }
        if i == s.at.0 {
            u.rect(28.0, y - 1.0, 3.0, 18.6, [214, 132, 62, 255]);
        }
        u.right(Font::Mono, 24.0, y, &(i + 1).to_string(), dim);
        paint_code(u, 40.0, y, l, s.pale, 1.0);
        if i == s.at.0 {
            let before: String = l.chars().take(s.at.1).collect();
            let x = 40.0 + u.measure(Font::Mono, &before);
            if !s.hint.is_empty() {
                u.text(Font::Mono, x, y, &s.hint, fade(ink, 0.36));
            }
            caret(u, x, y, ink);
        }
    }
    let low = h - 88.0;
    u.rect(0.0, low, code, h - low, strip);
    for (n, (tone, l)) in s.said.iter().enumerate() {
        let c = match (tone, s.pale) {
            (1, false) => [238, 128, 108, 255],
            (1, true) => [172, 44, 30, 255],
            (2, false) => [158, 206, 142, 255],
            (2, true) => [36, 112, 62, 255],
            _ => dim,
        };
        u.text(Font::Small, 12.0, low + 6.0 + n as f32 * 18.0, l, c);
    }
    u.text(Font::Small, 12.0, h - 23.0, "Çapa", [214, 132, 62, 255]);
    u.text(Font::Small, 50.0, h - 23.0, &format!("{}   {} {}", s.title, tr("satır", "line"), s.at.0 + 1), dim);
    if s.panel {
        u.rect(code, 0.0, w - code, h, strip);
        u.text(Font::Label, code + 12.0, 10.0, "Yakamoz", [118, 176, 190, 255]);
        let mut y = 38.0;
        let asked = u.wrap(Font::Small, &s.asked, w - code - 24.0);
        for (i, l) in asked.iter().enumerate() {
            u.text(Font::Small, code + 12.0, y, l, ink);
            if s.reply.is_empty() && i + 1 == asked.len() {
                let x = code + 13.0 + u.measure(Font::Small, l);
                caret(u, x, y, ink);
            }
            y += 18.0;
        }
        y += 8.0;
        for l in u.wrap(Font::Small, &s.reply, w - code - 24.0) {
            u.text(Font::Small, code + 12.0, y, &l, dim);
            y += 18.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_the_way_of_working_the_same_right_code_comes_out() {
        let jobs = jobs();
        assert_eq!(jobs.len(), 12);
        for (k, j) in jobs.iter().enumerate() {
            assert_eq!((j.product, j.step), (k / 3, k % 3));
            assert_eq!(j.new.iter().filter(|l| l.1.is_some()).count(), 1, "{}", j.file);
            assert!([j.tell, j.ask, j.fail, j.good].iter().flatten().all(|s| s.len() > 8), "{}", j.file);
            assert!(j.keep.iter().chain(j.new.iter().map(|l| &l.0)).chain(&j.tail).all(|l| l.chars().count() <= 50 && l.contains(char::is_alphabetic)), "{}", j.file);
            let want: Vec<&str> = j.keep.iter().copied().chain(j.new.iter().map(|l| l.0)).chain(std::iter::once("")).chain(j.tail.iter().copied()).collect();
            for way in [Way::Hand, Way::Hints, Way::Tasks] {
                for seed in 0..12 {
                    let (mut s, acts) = plan(&jobs, k, way, &mut Rng::new(seed));
                    let (mut failed, mut passed) = (false, false);
                    for a in acts {
                        failed |= matches!(a, Act::Say(Tone::Bad, _));
                        passed |= matches!(a, Act::Say(Tone::Good, _));
                        s.play(a);
                    }
                    assert!(failed && passed);
                    assert_eq!(s.lines, want, "{} {way:?} {seed}", j.file);
                }
            }
        }
        for (k, letter) in LETTERS.iter().enumerate() {
            let (mut s, acts) = plan(&jobs, k, Way::Clerk, &mut Rng::new(k as u32));
            acts.into_iter().for_each(|a| s.play(a));
            assert_eq!(s.lines.join("\n"), letter.at(1));
        }
    }
}
