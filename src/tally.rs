//! What happened in a match in figures, and the sheet they are printed on.
use crate::league::{CLUBS, Phase, crest};
use crate::ui::{Col, Font, INK, PAPER, Ui, fade, tr, upper};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Tally {
    /// Seconds on the ball.
    pub ball: f32,
    pub shots: u32,
    pub on: u32,
    pub passes: u32,
    pub good: u32,
    pub crosses: u32,
    /// Crosses that found a man.
    pub met: u32,
    pub corners: u32,
    pub wins: u32,
    pub saves: u32,
    pub fouls: u32,
    pub offsides: u32,
    pub yellow: u32,
    pub red: u32,
}
impl Tally {
    fn plus(self, o: Self) -> Self {
        Self {
            ball: self.ball + o.ball,
            shots: self.shots + o.shots,
            on: self.on + o.on,
            passes: self.passes + o.passes,
            good: self.good + o.good,
            crosses: self.crosses + o.crosses,
            met: self.met + o.met,
            corners: self.corners + o.corners,
            wins: self.wins + o.wins,
            saves: self.saves + o.saves,
            fouls: self.fouls + o.fouls,
            offsides: self.offsides + o.offsides,
            yellow: self.yellow + o.yellow,
            red: self.red + o.red,
        }
    }
}
/// First and second half, home and away.
pub type Sheet = [[Tally; 2]; 2];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Span {
    First,
    Second,
    SoFar,
    Whole,
}
/// Which figures the moment calls for: the first half at the break, two looks during the second, both when it is over.
pub fn due(t: Phase) -> Option<Span> {
    match t {
        Phase::Break => Some(Span::First),
        Phase::Play(m) if (60.0..65.0).contains(&m) || (76.0..81.0).contains(&m) => Some(Span::SoFar),
        Phase::Over(m) if m > 0.5 => Some(if ((m / 4.0) as u32).is_multiple_of(2) { Span::Whole } else { Span::Second }),
        _ => None,
    }
}
pub fn sum(sheet: &Sheet, span: Span) -> [Tally; 2] {
    let [first, second] = *sheet;
    match span {
        Span::First => first,
        Span::Second => second,
        Span::SoFar | Span::Whole => [first[0].plus(second[0]), first[1].plus(second[1])],
    }
}
/// Share of the ball of the home side, in whole percent.
pub fn share(t: &[Tally; 2]) -> u32 {
    let all = t[0].ball + t[1].ball;
    if all < 0.01 { 50 } else { (t[0].ball / all * 100.0).round() as u32 }
}
pub fn percent(n: u32) -> String {
    let n = n.to_string();
    if tr("tr", "en") == "tr" { format!("%{n}") } else { format!("{n}%") }
}
fn rate(good: u32, of: u32) -> u32 {
    if of == 0 { 0 } else { (good as f32 / of as f32 * 100.0).round() as u32 }
}

pub const WIDE: f32 = 420.0;
pub const HIGH: f32 = 456.0;
/// The printed sheet: a bar under every line shows how the two sides compare.
pub fn print(u: &mut Ui, [x, y]: [f32; 2], clubs: [usize; 2], shown: [u32; 2], sheet: &Sheet, span: Span) {
    let t = sum(sheet, span);
    let (Some(a), Some(b)) = (CLUBS.get(clubs[0]), CLUBS.get(clubs[1])) else { return };
    let title = match span {
        Span::First => tr("İlk yarı", "First half"),
        Span::Second => tr("İkinci yarı", "Second half"),
        Span::SoFar => tr("Şu ana kadar", "The match so far"),
        Span::Whole => tr("Maç sonu", "Full time"),
    };
    u.rect(x, y, WIDE, HIGH, fade(PAPER, 0.97));
    u.rect(x, y, WIDE, 32.0, INK);
    u.mid(Font::Label, x + WIDE * 0.5, y + 6.0, &upper(title), PAPER);
    crest(u, [x + 18.0, y + 45.0], 24.0, clubs[0]);
    crest(u, [x + WIDE - 42.0, y + 45.0], 24.0, clubs[1]);
    u.text(Font::Head, x + 50.0, y + 42.0, a.code, INK);
    let w = u.measure(Font::Head, b.code);
    u.text(Font::Head, x + WIDE - 50.0 - w, y + 42.0, b.code, INK);
    u.mid(Font::Head, x + WIDE * 0.5, y + 42.0, &format!("{} – {}", shown[0], shown[1]), INK);
    let own = share(&t);
    let plain = |f: fn(&Tally) -> u32| ([f(&t[0]), f(&t[1])], false);
    let rows: [(&str, ([u32; 2], bool)); 14] = [
        (tr("Topla oynama", "Possession"), ([own, 100 - own], true)),
        (tr("Şut", "Shots"), plain(|t| t.shots)),
        (tr("İsabetli şut", "On target"), plain(|t| t.on)),
        (tr("Pas", "Passes"), plain(|t| t.passes)),
        (tr("Pas isabeti", "Pass accuracy"), ([rate(t[0].good, t[0].passes), rate(t[1].good, t[1].passes)], true)),
        (tr("Orta", "Crosses"), plain(|t| t.crosses)),
        (tr("Adrese giden orta", "Crosses completed"), plain(|t| t.met)),
        (tr("Korner", "Corners"), plain(|t| t.corners)),
        (tr("Top kazanma", "Balls won"), plain(|t| t.wins)),
        (tr("Kurtarış", "Saves"), plain(|t| t.saves)),
        (tr("Faul", "Fouls"), plain(|t| t.fouls)),
        (tr("Ofsayt", "Offsides"), plain(|t| t.offsides)),
        (tr("Sarı kart", "Yellow cards"), plain(|t| t.yellow)),
        (tr("Kırmızı kart", "Red cards"), plain(|t| t.red)),
    ];
    let hue = |c: u32| -> Col { [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255] };
    let mut y = y + 82.0;
    for (name, ([p, q], share)) in rows {
        let text = |n: u32| if share { percent(n) } else { n.to_string() };
        u.text(Font::Label, x + 18.0, y, &text(p), INK);
        let w = u.measure(Font::Label, &text(q));
        u.text(Font::Label, x + WIDE - 18.0 - w, y, &text(q), INK);
        u.mid(Font::Text, x + WIDE * 0.5, y - 3.5, name, fade(INK, 0.86));
        let (full, all) = (WIDE - 36.0, (p + q) as f32);
        u.rect(x + 18.0, y + 21.0, full, 2.0, fade(INK, 0.12));
        if all > 0.0 {
            let k = full * p as f32 / all;
            u.rect(x + 18.0, y + 21.0, (k - 1.0).max(0.0), 2.0, hue(a.shirt));
            u.rect(x + 19.0 + k, y + 21.0, (full - k - 1.0).max(0.0), 2.0, hue(b.shirt));
        }
        y += 26.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn halves_add_up() {
        let t = |ball, shots| Tally { ball, shots, ..Tally::default() };
        let s: Sheet = [[t(30.0, 2), t(10.0, 1)], [t(10.0, 0), t(30.0, 5)]];
        assert_eq!(share(&sum(&s, Span::First)), 75);
        assert_eq!(share(&sum(&s, Span::Whole)), 50);
        assert_eq!(sum(&s, Span::Whole)[1].shots, 6);
        assert_eq!(sum(&s, Span::Second)[0].shots, 0);
        assert_eq!(due(Phase::Break), Some(Span::First));
        assert_eq!(due(Phase::Play(20.0)), None);
        assert!(due(Phase::Play(62.0)).is_some() && due(Phase::Over(1.0)) == Some(Span::Whole) && due(Phase::Over(5.0)) == Some(Span::Second));
    }
}
