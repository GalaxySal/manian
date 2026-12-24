//! What buyers think: stars and words under every product, and the good name of those who sell second-hand.
use crate::game::Game;
use crate::mall::person;
use crate::math::*;
use crate::said::SAID;
use crate::ui::{Col, Font, Ui, icon, tr};

type Say = [&'static str; 2];
/// How long before the story the shops opened, and how far back opinions are counted.
const BEFORE: u32 = 90;
const SPAN: u32 = 120;
const GOLD: Col = [226, 158, 38, 255];
/// Codes of sellers follow those of the wares when stars are written down.
pub const SELLERS: usize = 1000;
/// Sellers below this post a day late.
const PROMPT: f32 = 4.2;

const WRITERS: [&str; 20] = [
    "Selin K.",
    "Murat D.",
    "Ayten B.",
    "Volkan T.",
    "Ece A.",
    "İlker S.",
    "Gülten Ö.",
    "Onur Y.",
    "Pınar C.",
    "Ferhat G.",
    "Derya U.",
    "Hakkı E.",
    "Melis N.",
    "Yavuz P.",
    "Sibel R.",
    "Tolga İ.",
    "Nalan V.",
    "Emrah Z.",
    "Leyla F.",
    "Cihan M.",
];

pub struct Opinion {
    pub who: &'static str,
    pub stars: u8,
    /// Days since it was written.
    pub ago: u32,
    pub text: Option<Say>,
}
/// Stars given on a day long or short ago, if somebody wrote that day.
fn given(day: u32, code: usize) -> Option<u8> {
    let h = hash2(day as i32, code as i32, 0x57A2);
    // Some products sell better, and some are better.
    let (sells, liked) = (5 + hash2(code as i32, 3, 0x57A2) % 9, 50 + hash2(code as i32, 4, 0x57A2) % 36);
    h.is_multiple_of(sells).then(|| {
        let luck = h / 97 % 100;
        if luck < liked {
            5
        } else if luck < liked + (100 - liked) * 3 / 5 {
            4
        } else {
            3
        }
    })
}
fn written(day: u32) -> std::ops::Range<u32> {
    let now = day + BEFORE;
    now.saturating_sub(SPAN)..now
}
/// Mean and number of stars, his own among them.
pub fn score(g: &Game, code: usize) -> (f32, u32) {
    let own = g.mall.rated.iter().find(|r| r.0 == code).map(|r| r.1);
    let (sum, n) = written(g.day).filter_map(|d| given(d, code)).chain(own).fold((0, 0), |(s, n), x| (s + u32::from(x), n + 1));
    (if n > 0 { sum as f32 / n as f32 } else { 0.0 }, n)
}
/// The latest opinions, newest first. Every third or so leaves stars without a word.
pub fn latest(day: u32, code: usize, most: usize) -> Vec<Opinion> {
    let all: Vec<_> = (0..day + BEFORE).filter_map(|d| given(d, code).map(|stars| (d, stars))).collect();
    let mut seen = [0usize; 2];
    let mut out: Vec<Opinion> = all
        .iter()
        .enumerate()
        .map(|(n, (d, stars))| {
            let kind = usize::from(*stars < 4);
            let k = seen.at(kind);
            put(&mut seen, kind, k + 1);
            // Five in a row never hold the same remark twice.
            let line = [[Some(0), Some(1), None, Some(2), None], [Some(3), None, None, None, None]].at(kind).at(k % 5);
            let text = line.and_then(|l| SAID.get(code.wrapping_sub(1))?.get(l)).copied();
            let who = WRITERS.at((hash2(code as i32, 5, 0x57A2) as usize % WRITERS.len() + n * 7) % WRITERS.len());
            Opinion { who, stars: *stars, ago: day + BEFORE - d, text }
        })
        .collect();
    out.reverse();
    out.truncate(most);
    out
}
/// Stars and sales of somebody who sells on the listings.
pub fn seller(g: &Game, who: usize) -> (f32, u32) {
    let h = hash2(who as i32, 8, 0x5E11);
    let (sales, mean) = (4 + h % 40 + g.day / 6, 3.4 + (h / 64 % 17) as f32 * 0.1);
    match g.mall.rated.iter().find(|r| r.0 == SELLERS + who) {
        Some(r) => ((mean * sales as f32 + f32::from(r.1)) / (sales + 1) as f32, sales + 1),
        None => (mean, sales),
    }
}
/// Whether a seller takes the parcel to the courier the same day.
pub fn prompt(g: &Game, who: usize) -> bool {
    seller(g, who).0 >= PROMPT
}
pub fn since(ago: u32) -> String {
    match ago {
        0 | 1 => tr("dün", "yesterday").into(),
        2..=13 => format!("{ago} {}", tr("gün önce", "days ago")),
        14..=59 => format!("{} {}", ago / 7, tr("hafta önce", "weeks ago")),
        _ => format!("{} {}", ago / 30, tr("ay önce", "months ago")),
    }
}
/// "4,6" the Turkish way, "4.6" the English.
pub fn mean(v: f32) -> String {
    let s = format!("{v:.1}");
    if tr("a", "b") == "a" { s.replace('.', ",") } else { s }
}
/// Five stars in a row with so many filled; the end of the row comes back.
pub fn stars(u: &mut Ui, x: f32, y: f32, step: f32, filled: u8, dim: Col) -> f32 {
    for k in 0..5u8 {
        let on = k < filled;
        u.icon(v2(x + step * (f32::from(k) + 0.5), y), if on { icon::STAR } else { icon::HOLLOW }, step / 26.0, if on { GOLD } else { dim });
    }
    x + step * 5.0
}
/// One star with the mean and how many gave it.
pub fn badge(u: &mut Ui, x: f32, y: f32, (v, n): (f32, u32), ink: Col, dim: Col) -> f32 {
    u.icon(v2(x + 7.0, y + 9.0), icon::STAR, 0.55, GOLD);
    let e = x + 18.0 + u.text(Font::Small, x + 18.0, y, &mean(v), ink);
    e + 5.0 + u.text(Font::Small, e + 5.0, y, &format!("({n})"), dim)
}
/// Somebody on the listings with their name.
pub fn known(u: &mut Ui, g: &Game, who: usize, x: f32, y: f32, ink: Col, dim: Col) -> f32 {
    let e = x + u.text(Font::Small, x, y, person(who), dim);
    badge(u, e + 8.0, y, seller(g, who), ink, dim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mall::WARES;
    #[test]
    fn opinions_grow_and_stay_as_written() {
        for c in 1..WARES {
            let (a, b) = (latest(20, c, 4), latest(21, c, 4));
            assert!(a.len() >= 2, "{c}");
            assert!(a.iter().all(|o| (1..=5).contains(&o.stars) && o.ago > 0));
            // Yesterday's newest is still there today, a day older, unless pushed down the list.
            let first = a.first().map(|o| (o.who, o.stars, o.ago + 1, o.text));
            assert!(b.iter().any(|o| Some((o.who, o.stars, o.ago, o.text)) == first), "{c}");
        }
    }
    #[test]
    fn no_two_buyers_say_the_same() {
        assert_eq!(SAID.len(), WARES - 1);
        for l in 0..2 {
            let mut all: Vec<&str> = SAID.iter().flatten().map(|t| t.at(l)).collect();
            all.sort_unstable();
            let twice = all.windows(2).find(|w| w.first() == w.last());
            assert!(twice.is_none(), "{twice:?}");
        }
        for d in 0..200 {
            for c in 1..WARES {
                let list = latest(d, c, 5);
                for (i, o) in list.iter().enumerate() {
                    assert!(list.iter().skip(i + 1).all(|p| p.who != o.who && (p.text.is_none() || p.text != o.text)), "{d} {c}");
                }
            }
        }
    }
    #[test]
    fn products_are_told_apart_by_their_stars() {
        let means: Vec<f32> = (1..WARES)
            .map(|c| {
                let l: Vec<f32> = written(30).filter_map(|d| given(d, c)).map(f32::from).collect();
                l.iter().sum::<f32>() / l.len() as f32
            })
            .collect();
        let (lo, hi) = means.iter().fold((5.0f32, 0.0f32), |(a, b), m| (a.min(*m), b.max(*m)));
        assert!(lo > 3.4 && hi <= 5.0 && hi - lo > 0.4, "{lo} {hi}");
    }
}
