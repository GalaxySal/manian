//! The Gulf League: six clubs, three grounds, two match days a week. Every result follows from the date alone.
use crate::desk::{Pen, Tap, WHITE, date_line};
use crate::game::Game;
use crate::math::*;
use crate::ui::{Col, Font, fade, icon, tr};
use crate::world::{Kind, ni};
use std::collections::BTreeMap;

pub struct Club {
    pub name: &'static str,
    pub code: &'static str,
    /// Shirt, trim, shorts and socks.
    pub shirt: u32,
    pub trim: u32,
    pub shorts: u32,
    pub socks: u32,
    force: f32,
}
const fn club(name: &'static str, code: &'static str, [shirt, trim, shorts, socks]: [u32; 4], force: f32) -> Club {
    Club { name, code, shirt, trim, shorts, socks, force }
}
/// Two clubs to a city, in the order of the cities.
pub const CLUBS: [Club; 6] = [
    club("Lodosspor", "LOD", [0x1f_7f86, 0xe8_e4d8, 0xe0_dccf, 0x1f_7f86], 0.16),
    club("Rıhtım Kordelya", "RIH", [0xd0_7a2c, 0x25_2a38, 0x25_2a38, 0xd0_7a2c], 0.02),
    club("Taşhisar Burçları", "BUR", [0x74_2634, 0xe2_d3b0, 0x74_2634, 0xe2_d3b0], 0.1),
    club("Bağyolu 1924", "BAĞ", [0x4d_7a3e, 0xe6_dfc8, 0xe6_dfc8, 0x4d_7a3e], -0.12),
    club("Demirkent Ocakspor", "OCK", [0x2b_2c31, 0xd2_4b28, 0x2b_2c31, 0xd2_4b28], 0.08),
    club("Köprübaşı Gençlik", "KÖP", [0x8d_83c4, 0xf0_ecf4, 0xf0_ecf4, 0x8d_83c4], -0.16),
];
/// How a club likes to play. The result is the fixture's business; how it comes about is this.
pub struct Style {
    pub name: [&'static str; 2],
    /// Worth of every metre gained by a pass, and the length of pass it likes best.
    pub gain: f32,
    pub reach: f32,
    /// How often a man out wide swings the ball in, and how far the side spreads.
    pub cross: f32,
    pub width: f32,
    /// Patience on the ball, and how far from goal it shoots.
    pub hold: f32,
    pub range: f32,
    /// How many close down the man on the ball, and metres it stands higher or deeper without it.
    pub press: usize,
    pub line: f32,
    /// How much further up midfield and forwards stand.
    pub mids: f32,
    pub tops: f32,
}
/// In the order of the clubs.
pub const STYLES: [Style; 6] = [
    Style {
        name: ["Kısa pas, topa sahip olma", "Short passing, keeps the ball"],
        gain: 0.03,
        reach: 11.0,
        cross: 0.12,
        width: 0.94,
        hold: 0.62,
        range: 17.0,
        press: 1,
        line: 0.0,
        mids: 0.04,
        tops: -0.04,
    },
    Style { name: ["Kanat oyunu, bol orta", "Wing play, plenty of crosses"], gain: 0.13, reach: 17.0, cross: 0.95, width: 1.1, hold: 0.95, range: 15.0, press: 1, line: 0.0, mids: 0.08, tops: 0.04 },
    Style {
        name: ["Kapanıp kontratağa çıkma", "Sits deep, hits on the break"],
        gain: 0.3,
        reach: 22.0,
        cross: 0.3,
        width: 0.92,
        hold: 1.0,
        range: 21.0,
        press: 1,
        line: -9.0,
        mids: -0.06,
        tops: 0.06,
    },
    Style { name: ["Uzun top", "Long ball"], gain: 0.24, reach: 33.0, cross: 0.4, width: 1.0, hold: 0.8, range: 21.0, press: 1, line: -3.0, mids: 0.0, tops: 0.14 },
    Style { name: ["Önde baskı", "High press"], gain: 0.14, reach: 15.0, cross: 0.3, width: 1.0, hold: 0.85, range: 20.0, press: 2, line: 8.0, mids: 0.08, tops: 0.05 },
    Style { name: ["Çalım ve uzaktan şut", "Dribbling and long shots"], gain: 0.1, reach: 14.0, cross: 0.15, width: 1.0, hold: 1.9, range: 29.0, press: 1, line: 0.0, mids: 0.05, tops: 0.0 },
];
pub const GROUNDS: [&str; 3] = ["Körfez Stadı", "Hisar Stadı", "Ocak Stadı"];
/// Match days in a season: everybody meets everybody four times.
pub const ROUNDS: u32 = 20;
/// Home and away for the five rounds of a leg. Clubs that share a ground are never both at home.
const LEG: [[(usize, usize); 3]; 5] = [[(0, 1), (2, 4), (5, 3)], [(2, 3), (0, 4), (5, 1)], [(4, 5), (0, 2), (3, 1)], [(2, 5), (4, 1), (0, 3)], [(3, 4), (5, 0), (1, 2)]];
const SURNAMES: [&str; 66] = [
    "Akıner",
    "Altay",
    "Arıcan",
    "Aslantaş",
    "Atmaca",
    "Aydoğdu",
    "Balkır",
    "Baran",
    "Bektaşlı",
    "Bozdağ",
    "Candan",
    "Cengiz",
    "Coşar",
    "Çakıroğlu",
    "Çelen",
    "Çobanlı",
    "Dağlıca",
    "Demircan",
    "Dervişoğlu",
    "Doğruyol",
    "Durukan",
    "Ekinci",
    "Elmas",
    "Eralp",
    "Erdinç",
    "Esmer",
    "Fındıklı",
    "Gökalp",
    "Gülener",
    "Günay",
    "Harmancı",
    "Ilgaz",
    "Işıklı",
    "İnceoğlu",
    "Kahraman",
    "Karabey",
    "Kaplan",
    "Kavaklı",
    "Keskin",
    "Kırlangıç",
    "Kocabaş",
    "Köksal",
    "Kunt",
    "Mutlu",
    "Narin",
    "Oğuzcan",
    "Okyay",
    "Onat",
    "Ödemiş",
    "Özgen",
    "Pınarcı",
    "Reisoğlu",
    "Sarıgül",
    "Sezer",
    "Soylu",
    "Şahinkaya",
    "Tandoğan",
    "Taşkıran",
    "Tekeli",
    "Topçu",
    "Uçar",
    "Uysal",
    "Ünsal",
    "Yalın",
    "Yurdakul",
    "Zeybek",
];

/// Those who start on the bench, seven to a club.
const RESERVES: [&str; 42] = [
    "Acarlı",
    "Ağaoğlu",
    "Akdağ",
    "Alkaya",
    "Aybar",
    "Babacan",
    "Barutçu",
    "Bilgili",
    "Boylu",
    "Canpolat",
    "Ceylan",
    "Çavuşoğlu",
    "Çınarlı",
    "Denizer",
    "Doğaner",
    "Duman",
    "Erkoç",
    "Ersöz",
    "Gedikli",
    "Gürsel",
    "Hızır",
    "İlhanlı",
    "Kalender",
    "Karaduman",
    "Kılınçer",
    "Koçyiğit",
    "Kurtuluş",
    "Limoncu",
    "Manav",
    "Orbay",
    "Özdal",
    "Pekcan",
    "Saygın",
    "Selvi",
    "Şentürk",
    "Tamer",
    "Tezcan",
    "Toprak",
    "Tuncel",
    "Uluğ",
    "Yavuzer",
    "Zorlu",
];
/// Shirts above eleven belong to the bench.
pub const SQUAD: usize = 18;

pub fn player(club: usize, shirt: usize) -> &'static str {
    if let Some(k) = shirt.checked_sub(11) {
        return RESERVES.at((club * 7 + k) * 5 % RESERVES.len());
    }
    SURNAMES.at((club * 11 + shirt) * 17 % SURNAMES.len())
}
/// Match days fall on Wednesday evening and Saturday afternoon.
pub fn day_of(n: u32) -> u32 {
    n / 2 * 7 + if n.is_multiple_of(2) { 3 } else { 6 }
}
pub fn kickoff(n: u32) -> f32 {
    if n.is_multiple_of(2) { 20.0 } else { 17.0 }
}
pub fn on_day(day: u32) -> Option<u32> {
    let week = day.saturating_sub(1) / 7 * 2;
    [week, week + 1].into_iter().find(|n| day_of(*n) == day)
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// Minutes until kick-off.
    Before(f32),
    Play(f32),
    Break,
    /// Minutes since the final whistle.
    Over(f32),
}
pub fn phase(n: u32, day: u32, hour: f32) -> Phase {
    let t = ((day as f32 - day_of(n) as f32) * 24.0 + hour - kickoff(n)) * 60.0;
    match t {
        t if t < 0.0 => Phase::Before(-t),
        t if t < 45.0 => Phase::Play(t),
        t if t < 60.0 => Phase::Break,
        t if t < 105.0 => Phase::Play(t - 15.0),
        t => Phase::Over(t - 105.0),
    }
}
/// The first match day that is not over yet.
pub fn current(day: u32, hour: f32) -> u32 {
    let from = day.saturating_sub(1) / 7 * 2;
    (from..from + 3).find(|n| !matches!(phase(*n, day, hour), Phase::Over(_))).unwrap_or(from + 2)
}
/// Home and away side at a ground.
pub fn fixture(n: u32, ground: usize) -> (usize, usize) {
    let r = n % ROUNDS;
    let flip = (r / 5) % 2 == 1;
    let list = LEG.at(r as usize % 5).map(|(a, b)| if flip { (b, a) } else { (a, b) });
    list.into_iter().find(|m| m.0 / 2 == ground).unwrap_or_default()
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Goal {
    pub minute: u32,
    /// 0 for the home side.
    pub side: usize,
    pub shirt: usize,
}
fn form(n: u32, club: usize) -> f32 {
    CLUBS.get(club).map_or(0.0, |c| c.force) + (unit(hash2((n / ROUNDS) as i32, club as i32, 407)) - 0.5) * 0.5
}
pub fn goals(n: u32, ground: usize) -> Vec<Goal> {
    let (home, away) = fixture(n, ground);
    let mut r = Rng::new(hash2(n as i32, ground as i32, 1924));
    let edge = form(n, home) - form(n, away);
    let share = [1.55 * (edge * 1.1).exp(), 1.1 * (-edge * 1.1).exp()].map(|g: f32| g / 80.0);
    let mut out: Vec<Goal> = Vec::new();
    for minute in 3..90 {
        let roll = r.f();
        let side = usize::from(roll >= share[0]);
        let gap = out.last().is_none_or(|g| minute - g.minute > 4);
        if roll < share[0] + share[1] && gap && !(43..50).contains(&minute) {
            // Mostly the forwards, now and then a midfielder.
            out.push(Goal { minute, side, shirt: r.pick(&[9, 10, 9, 10, 9, 10, 5, 6, 7, 8, 3]) });
        }
    }
    out
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Card {
    pub minute: u32,
    pub side: usize,
    pub shirt: usize,
    pub red: bool,
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Change {
    pub minute: u32,
    pub side: usize,
    pub off: usize,
    pub on: usize,
}
/// Substitutions; nobody goes off who still has a goal to score.
pub fn changes(n: u32, ground: usize) -> Vec<Change> {
    let list = goals(n, ground);
    let mut r = Rng::new(hash2(n as i32, ground as i32, 1812));
    let mut out: Vec<Change> = Vec::new();
    for side in 0..2 {
        for k in 0..2 + r.below(2) {
            let (minute, off) = (57 + k as u32 * 10 + r.below(8) as u32, 1 + r.below(10));
            let needed = list.iter().any(|g| g.side == side && g.shirt == off && g.minute + 2 > minute);
            if !needed && !out.iter().any(|c| c.side == side && c.off == off) {
                out.push(Change { minute, side, off, on: 11 + k });
            }
        }
    }
    out.sort_by_key(|c| c.minute);
    out
}
/// Bookings; a second yellow card is a red one.
pub fn cards(n: u32, ground: usize) -> Vec<Card> {
    let (list, subs) = (goals(n, ground), changes(n, ground));
    let mut r = Rng::new(hash2(n as i32, ground as i32, 1899));
    let mut out: Vec<Card> = Vec::new();
    for minute in 6..88 {
        if !r.chance(0.07) {
            continue;
        }
        let (side, shirt) = (r.below(2), r.pick(&[1usize, 2, 2, 3, 3, 4, 5, 6, 6, 7, 7, 8, 9, 10]));
        let own = |c: &&Card| c.side == side && c.shirt == shirt;
        let second = out.iter().any(|c| own(&c));
        let red = second || r.chance(0.05);
        let clear = list.iter().all(|g| minute > g.minute + 5 || minute + 12 < g.minute) && !(42..49).contains(&minute) && out.last().is_none_or(|c| minute > c.minute + 4);
        let gone = out.iter().any(|c| c.side == side && c.red && (red || c.shirt == shirt));
        let away = subs.iter().any(|c| c.side == side && c.off == shirt && (red || minute + 2 > c.minute));
        let needed = red && list.iter().any(|g| g.side == side && g.shirt == shirt && g.minute > minute);
        if clear && !gone && !away && !needed {
            out.push(Card { minute, side, shirt, red });
        }
    }
    out
}
pub fn score(n: u32, ground: usize, phase: Phase) -> [u32; 2] {
    let until = match phase {
        Phase::Before(_) => 0.0,
        Phase::Play(m) => m,
        Phase::Break => 45.0,
        Phase::Over(_) => 90.0,
    };
    let list = goals(n, ground);
    [0, 1].map(|s| list.iter().filter(|g| g.side == s && g.minute as f32 <= until).count() as u32)
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Row {
    pub club: usize,
    pub played: u32,
    pub won: u32,
    pub drawn: u32,
    pub scored: u32,
    pub let_in: u32,
}
impl Row {
    pub fn points(&self) -> u32 {
        self.won * 3 + self.drawn
    }
    fn margin(&self) -> i32 {
        self.scored as i32 - self.let_in as i32
    }
}
/// Standings after the match days from the start of a season up to, not including, `until`.
pub fn table(until: u32, season: u32) -> Vec<Row> {
    let mut rows: Vec<Row> = (0..CLUBS.len()).map(|club| Row { club, ..Row::default() }).collect();
    for n in season * ROUNDS..until.min((season + 1) * ROUNDS) {
        for ground in 0..GROUNDS.len() {
            let (home, away) = fixture(n, ground);
            let [a, b] = score(n, ground, Phase::Over(0.0));
            for (club, x, y) in [(home, a, b), (away, b, a)] {
                if let Some(r) = rows.get_mut(club) {
                    r.played += 1;
                    r.won += u32::from(x > y);
                    r.drawn += u32::from(x == y);
                    r.scored += x;
                    r.let_in += y;
                }
            }
        }
    }
    rows.sort_by_key(|r| (std::cmp::Reverse((r.points(), r.margin(), r.scored)), r.club));
    rows
}
fn ink(c: u32) -> Col {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
}
/// Shirt colour with a stripe of the trim.
pub fn crest(p: &mut crate::ui::Ui, [x, y]: [f32; 2], s: f32, club: usize) {
    if let Some(c) = CLUBS.get(club) {
        p.round([x, y, s, s], s * 0.24, ink(c.shirt));
        p.rect(x + s * 0.4, y, s * 0.2, s, ink(c.trim));
    }
}
pub fn clock(phase: Phase) -> String {
    match phase {
        Phase::Before(m) if m < 60.0 => format!("{:.0} {}", m.ceil(), tr("dk sonra", "min to go")),
        Phase::Before(_) => String::new(),
        Phase::Play(m) => format!("{:.0}'", m.floor() + 1.0),
        Phase::Break => tr("Devre arası", "Half-time").into(),
        Phase::Over(_) => tr("Bitti", "Full time").into(),
    }
}

#[derive(Default)]
pub struct Fan {
    /// The club Selim follows.
    pub club: Option<usize>,
    /// Match days announced and reported, counted from one.
    told: u32,
    reported: u32,
    /// Match day the ticket in his pocket is for, counted from one.
    pub ticket: u32,
    /// Balls he has put in the net himself.
    pub nets: u32,
}

impl Game {
    pub fn ground_at(&self, k: usize) -> Option<V2> {
        self.world.places.iter().filter(|p| p.kind == Kind::Stadium).nth(k).map(|p| self.world.node(ni(p.node.0, p.node.1)))
    }
    pub fn save_league(&self, m: &mut BTreeMap<String, String>) {
        let f = &self.fan;
        m.insert("league".into(), format!("{} {} {} {} {}", f.club.map_or(0, |c| c + 1), f.told, f.reported, f.ticket, f.nets));
    }
    pub fn load_league(&mut self, m: &BTreeMap<String, String>) {
        let v = crate::config::list(m, "league");
        let n = |k: usize| v.at(k) as u32;
        self.fan = Fan { club: (n(0) as usize).checked_sub(1).filter(|c| *c < CLUBS.len()), told: n(1), reported: n(2), ticket: n(3), nets: n(4) };
        if v.is_empty() {
            self.fan.reported = current(self.day, self.hour);
        }
    }
    /// Announces the matches of the club he follows, and puts every round in the paper.
    pub fn run_league(&mut self) {
        let now = current(self.day, self.hour);
        let mine = |n: u32, club: usize| (0..GROUNDS.len()).find(|g| fixture(n, *g).0 == club || fixture(n, *g).1 == club).unwrap_or(0);
        if let Some(c) = self.fan.club
            && self.fan.told <= now
            && day_of(now) == self.day
            && self.hour >= 9.0
        {
            self.fan.told = now + 1;
            let g = mine(now, c);
            let (a, b) = fixture(now, g);
            let (a, b) = (CLUBS.get(a).map_or("", |c| c.name), CLUBS.get(b).map_or("", |c| c.name));
            let at = kickoff(now) as u32;
            let place = GROUNDS.at(g);
            let who = CLUBS.get(c).map_or("", |c| c.name).to_string();
            self.receive(
                [who.clone(), who],
                [format!("Bugün maç var: {a} – {b}. {place}, saat {at}.00. Biletler gişede."), format!("Match today: {a} v {b}. {place}, {at}:00. Tickets at the booth.")],
                self.ground_at(g),
            );
        }
        if self.fan.reported >= now {
            return;
        }
        self.fan.reported = now;
        let n = now - 1;
        let line = |g: usize| {
            let ((a, b), [x, y]) = (fixture(n, g), score(n, g, Phase::Over(0.0)));
            format!("{} {x}–{y} {}", CLUBS.get(a).map_or("", |c| c.name), CLUBS.get(b).map_or("", |c| c.name))
        };
        let all = [0, 1, 2].map(line).join(", ");
        if now.is_multiple_of(ROUNDS) {
            let top = table(now, now / ROUNDS - 1).first().and_then(|r| CLUBS.get(r.club)).map_or("", |c| c.name);
            self.report(format!("Körfez Ligi'nde şampiyon {top}. Son hafta: {all}."), format!("{top} are champions of the Gulf League. Last round: {all}."), None);
        } else {
            self.report(format!("Körfez Ligi: {all}."), format!("Gulf League: {all}."), None);
        }
        if let Some(c) = self.fan.club {
            let g = mine(n, c);
            let who = CLUBS.get(c).map_or("", |c| c.name).to_string();
            let scorers = |home: usize, side: usize| goals(n, g).iter().filter(|x| x.side == side).map(|x| format!("{} {}'", player(home, x.shirt), x.minute)).collect::<Vec<_>>().join(", ");
            let (a, b) = fixture(n, g);
            let who_scored = [scorers(a, 0), scorers(b, 1)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            let sent = |home: usize, side: usize| cards(n, g).iter().filter(|c| c.red && c.side == side).map(|c| format!("{} {}'", player(home, c.shirt), c.minute)).collect::<Vec<_>>().join(", ");
            let off = [sent(a, 0), sent(b, 1)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
            let off = if off.is_empty() { String::new() } else { format!(" {} {off}.", tr("Kırmızı kart:", "Sent off:")) };
            let tail = if who_scored.is_empty() { off } else { format!(" {who_scored}.{off}") };
            self.receive([who.clone(), who], [format!("Maç sonucu: {}.{tail}", line(g)), format!("Full time: {}.{tail}", line(g))], None);
        }
    }
}

/// The league's own site.
pub fn page(p: &mut Pen, g: &Game) {
    let (x, w) = (p.left(), p.wide());
    let dim = p.look.dim;
    let body = p.look.ink;
    let now = current(g.day, g.hour);
    let season = now / ROUNDS;
    p.u.rect(x, p.y, w, 76.0, [24, 62, 50, 255]);
    p.u.text(Font::Head, x + 28.0, p.y + 12.0, tr("Körfez Ligi", "Gulf League"), WHITE);
    let sub = format!("{} {} · {} {}/{ROUNDS}", tr("Sezon", "Season"), season + 1, tr("Hafta", "Round"), now % ROUNDS + 1);
    p.u.text(Font::Small, x + 29.0, p.y + 46.0, &sub, [196, 222, 206, 255]);
    p.y += 88.0;
    let today = |n: u32| if day_of(n) == g.day { tr("Bugün", "Today").to_string() } else { date_line(day_of(n)) };
    for (title, n) in [(tr("Sıradaki maçlar", "Next matches"), Some(now)), (tr("Son sonuçlar", "Latest results"), now.checked_sub(1))] {
        let Some(n) = n else { continue };
        p.heading(title);
        p.label(&format!("{} · {}.00", today(n), kickoff(n) as u32));
        let t = phase(n, g.day, g.hour);
        for ground in 0..GROUNDS.len() {
            let (a, b) = fixture(n, ground);
            let [i, j] = score(n, ground, t);
            let (a, b) = (CLUBS.get(a).map_or("", |c| c.name), CLUBS.get(b).map_or("", |c| c.name));
            let end = if matches!(t, Phase::Before(_)) { tr("Yol tarifi", "Directions").to_string() } else { format!("{i} – {j}") };
            let live = matches!(t, Phase::Play(_) | Phase::Break);
            let sub = if live { format!("{} · {}", GROUNDS.at(ground), clock(t)) } else { GROUNDS.at(ground).to_string() };
            let tap = g.ground_at(ground).filter(|_| !matches!(t, Phase::Over(_))).map(Tap::Way);
            p.row((icon::MINE, if live { [186, 62, 40, 255] } else { [38, 98, 76, 255] }), &format!("{a} – {b}"), &sub, (&end, if live { [206, 72, 44, 255] } else { body }), tap);
        }
        p.y += 8.0;
    }
    p.heading(tr("Puan durumu", "Table"));
    let cols = [tr("O", "P"), tr("G", "W"), tr("B", "D"), tr("M", "L"), tr("Av", "GD"), tr("P", "Pts")];
    let at = |k: usize| x + w - 40.0 - (5 - k) as f32 * 38.0;
    for (k, c) in cols.iter().enumerate() {
        p.u.mid(Font::Small, at(k), p.y, c, dim);
    }
    p.y += 22.0;
    for (i, r) in table(now, season).iter().enumerate() {
        let Some(c) = CLUBS.get(r.club) else { continue };
        let own = g.fan.club == Some(r.club);
        let b = [x + 18.0, p.y, w - 36.0, 34.0];
        let over = p.tap(b, Tap::Club(r.club));
        if own || over {
            p.u.round(b, 6.0, fade(body, if own { 0.1 } else { 0.05 }));
        }
        p.u.text(Font::Small, x + 28.0, p.y + 8.0, &(i + 1).to_string(), dim);
        crest(p.u, [x + 48.0, p.y + 8.0], 18.0, r.club);
        let name = p.cut(Font::Label, c.name, w - 330.0);
        p.u.text(Font::Label, x + 76.0, p.y + 6.0, &name, body);
        for (k, v) in [r.played as i32, r.won as i32, r.drawn as i32, (r.played - r.won - r.drawn) as i32, r.margin(), r.points() as i32].into_iter().enumerate() {
            p.u.mid(if k == 5 { Font::Label } else { Font::Small }, at(k), p.y + if k == 5 { 6.0 } else { 8.0 }, &v.to_string(), if k == 5 { body } else { dim });
        }
        p.y += 37.0;
    }
    p.y += 6.0;
    let hint = g.fan.club.and_then(|c| CLUBS.get(c)).map_or_else(
        || tr("Takımını seçmek için adına tıkla. Maç günleri haber veririz.", "Click a club to follow it. We'll tell you on match days.").to_string(),
        |c| format!("{} {}", tr("Takımın:", "Your club:"), c.name),
    );
    p.label(&hint);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_season_is_fair_and_every_ground_has_a_match() {
        let mut met = [[0u32; 6]; 6];
        for n in 0..ROUNDS {
            let mut seen = [0; 6];
            for g in 0..3 {
                let (a, b) = fixture(n, g);
                assert_eq!(a / 2, g, "round {n} ground {g}");
                assert_ne!(a, b);
                for c in [a, b] {
                    let k = seen.at(c) + 1;
                    put(&mut seen, c, k);
                }
                let mut row = met.at(a);
                let k = row.at(b) + 1;
                put(&mut row, b, k);
                put(&mut met, a, row);
            }
            assert_eq!(seen, [1; 6], "round {n}");
        }
        for a in 0..6 {
            for b in 0..6 {
                assert_eq!(met.at(a).at(b), if a == b { 0 } else { 2 }, "{a} {b}");
            }
        }
    }
    #[test]
    fn results_are_steady_and_the_table_adds_up() {
        let mut total = 0;
        for n in 0..200 {
            for g in 0..3 {
                let list = goals(n, g);
                assert_eq!(list, goals(n, g));
                assert!(list.windows(2).all(|w| w.at(1).minute > w.at(0).minute + 4));
                total += list.len();
            }
        }
        let mean = total as f32 / 600.0;
        assert!((1.8..3.6).contains(&mean), "{mean} goals a match");
        let t = table(ROUNDS, 0);
        assert!(t.iter().all(|r| r.played == ROUNDS));
        assert_eq!(t.iter().map(|r| r.scored).sum::<u32>(), t.iter().map(|r| r.let_in).sum::<u32>());
        assert!(t.windows(2).all(|w| w.at(0).points() >= w.at(1).points()));
    }
    #[test]
    fn nobody_scores_from_the_bench() {
        let (mut yellow, mut red, mut subs) = (0, 0, 0);
        for (n, g) in (0..200).flat_map(|n| (0..3).map(move |g| (n, g))) {
            let (goals, cards, changes) = (goals(n, g), cards(n, g), changes(n, g));
            for c in &changes {
                assert!(!goals.iter().any(|x| x.side == c.side && x.shirt == c.off && x.minute >= c.minute), "{n} {g}");
                assert!((11..SQUAD).contains(&c.on));
            }
            for c in cards.iter().filter(|c| c.red) {
                assert!(!goals.iter().any(|x| x.side == c.side && x.shirt == c.shirt && x.minute >= c.minute));
                assert!(!cards.iter().any(|x| x.side == c.side && x.shirt == c.shirt && x.minute > c.minute));
            }
            red += cards.iter().filter(|c| c.red).count();
            yellow += cards.iter().filter(|c| !c.red).count();
            subs += changes.len();
        }
        println!("{:.2} yellow, {:.2} red, {:.2} changes a match", yellow as f32 / 600.0, red as f32 / 600.0, subs as f32 / 600.0);
        assert!((600..2400).contains(&yellow) && (20..200).contains(&red) && subs > 1200);
    }
    #[test]
    fn match_days_follow_the_calendar() {
        for n in 0..60 {
            assert_eq!(on_day(day_of(n)), Some(n));
            assert_eq!(crate::desk::weekday(day_of(n)), if n % 2 == 0 { 2 } else { 5 });
            assert_eq!(current(day_of(n), kickoff(n) + 1.0), n);
            assert_eq!(current(day_of(n), 23.0), n + 1);
        }
        assert_eq!(on_day(1), None);
        let names: std::collections::HashSet<_> = (0..6).flat_map(|c| (0..SQUAD).map(move |s| player(c, s))).collect();
        assert_eq!(names.len(), 6 * SQUAD);
    }
}
