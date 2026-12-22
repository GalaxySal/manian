//! The match on television: cameras in the ground, the man with the microphone and what is written over the picture.
use crate::arena::{self, PITCH};
use crate::derby::Live;
use crate::face;
use crate::game::Game;
use crate::league::{self, CLUBS, GROUNDS, Phase, ROUNDS, STYLES, clock, crest, fixture, kickoff};
use crate::math::*;
use crate::mesh::Mesh;
use crate::people::{self, Anim, Dress};
use crate::render::{Object, Scene};
use crate::tally::{self, Span, percent, share, sum};
use crate::tex;
use crate::tv::PICTURE;
use crate::ui::{Col, Font, INK, MUSTARD, OXIDE, PAPER, Ui, fade, tr, upper};

/// He exists only on the screen.
pub const HOST: &str = "Vedat Akarsel";
const SEED: u32 = 2024;
const BODY: usize = 3;
/// Where he stands: on the grass by the touchline, with his back to the pitch.
const MARK: V3 = v3(0.0, 0.0, -PITCH.y - 2.4);
/// Seconds one of his sentences stays up.
const LINE: f32 = 4.4;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Cut {
    #[default]
    Wide,
    Host,
    /// Close on one man.
    Man(usize),
}
#[derive(Default)]
pub struct Relay {
    pub cut: Cut,
    /// What the main camera follows.
    aim: V3,
    host: Option<Anim>,
    /// His sentence and how long he has been saying it.
    pub said: (String, f32),
}

fn cut(l: &Live) -> Cut {
    match l.phase() {
        Phase::Before(m) if m < 14.0 => Cut::Host,
        Phase::Break if l.clock < 53.5 => Cut::Host,
        Phase::Over(m) if m < 6.5 => Cut::Host,
        Phase::Play(_) => l.closeup().map_or(Cut::Wide, Cut::Man),
        _ => Cut::Wide,
    }
}
/// What he says before the match, at the break and afterwards; every figure is from the match itself.
fn speech(l: &Live) -> Vec<String> {
    let clubs = l.clubs();
    let [a, b] = clubs.map(|c| CLUBS.get(c).map_or("", |c| c.name));
    let [x, y] = l.shown;
    let ground = GROUNDS.at(l.ground);
    match l.phase() {
        Phase::Before(_) => {
            let how = |s: usize| STYLES.get(clubs.at(s)).map_or(String::new(), |s| tr(s.name[0], s.name[1]).to_lowercase());
            let rows = league::table(l.n, l.n / ROUNDS);
            let rank = |c: usize| rows.iter().position(|r| r.club == c).map_or(0, |k| k + 1);
            let [p, q] = clubs.map(rank);
            let mut out = vec![
                format!("{} {ground}, {}", tr("Herkese merhaba. Yayındayız:", "Hello everyone. We're live from"), tr("maç birazdan başlıyor.", "and the match is about to start.")),
                format!("{} {a} – {b}.", tr("Bugünkü karşılaşma:", "Today's fixture:")),
                format!("{a}: {}.", how(0)),
                format!("{b}: {}.", how(1)),
            ];
            if !l.n.is_multiple_of(ROUNDS) {
                out.push(match (tr("tr", "en"), p < q) {
                    ("tr", _) => format!("Puan durumunda {a} {p}., {b} {q}. sırada."),
                    (_, true) => format!("In the table {a} are number {p}, ahead of {b} at number {q}."),
                    _ => format!("In the table {a} are number {p}, behind {b} at number {q}."),
                });
            }
            out.push(tr("Takımlar sahada. Hakem saatine bakıyor.", "The teams are out. The referee checks his watch.").into());
            out
        }
        t => {
            let over = matches!(t, Phase::Over(_));
            let f = sum(&l.sheet, if over { Span::Whole } else { Span::First });
            let own = share(&f);
            let (lead, most) = if own >= 50 { (a, own) } else { (b, 100 - own) };
            vec![
                format!("{} {a} {x} – {y} {b}.", if over { tr("Maç bitti.", "It's all over.") } else { tr("İlk yarı tamamlandı.", "That's the first half.") }),
                format!("{} {lead} {} {}.", tr("Topa daha çok sahip olan taraf", "More of the ball for"), tr("oldu:", "with"), percent(most)),
                format!("{} {a} {}, {b} {}.", tr("Ceza sahasına gelen ortalar:", "Crosses into the box:"), f[0].crosses, f[1].crosses),
                format!("{} {a} {} ({}), {b} {} ({}).", tr("Şutlar ve isabetliler:", "Shots, and on target:"), f[0].shots, f[0].on, f[1].shots, f[1].on),
            ]
        }
    }
}
/// The sentence of the moment.
fn sentence(l: &Live) -> Option<String> {
    let since = match l.phase() {
        Phase::Before(m) => 14.0 - m,
        Phase::Break => l.clock - 45.0,
        Phase::Over(m) => m,
        Phase::Play(_) => return None,
    };
    let list = speech(l);
    let k = (since.max(0.0) * crate::derby::PER_MINUTE / LINE) as usize;
    list.get(k.min(list.len().saturating_sub(1))).cloned()
}
/// Foam ball, collar with the colours of the channel, and handle.
pub fn microphone() -> Mesh {
    let mut m = Mesh::default();
    let at = |y: f32| UP * y;
    m.tube(tex::FLAT, &[(at(-0.12), 0.013), (at(0.05), 0.016)], 10, [28, 29, 32, 90], true);
    m.boxed(tex::FLAT, Xf::at(at(0.045)), v3(0.026, 0.022, 0.026), 1.0, [200, 74, 40, 80]);
    m.tube(tex::FLAT, &[(at(0.062), 0.022), (at(0.08), 0.032), (at(0.105), 0.034), (at(0.128), 0.024), (at(0.138), 0.006)], 12, [40, 41, 46, 10], true);
    m
}

impl Game {
    /// Runs the broadcast and takes the picture; false while the line is still being set up.
    pub fn relay(&mut self, s: &mut Scene, dt: f32) -> bool {
        let w = self.world.clone();
        let spot = self.telly.cast.and_then(|k| arena::all(&w).nth(k).map(|p| (k, arena::frame(&w, p))));
        let (Some((k, f)), Some(goal)) = (spot, self.match_minute()) else { return false };
        let Some(l) = self.arena.live.as_ref().filter(|l| l.ground == k && !l.behind(goal)) else { return false };
        let (now, line) = (cut(l), sentence(l));
        let ball = l.ball;
        let man = if let Cut::Man(i) = now { l.place(i) } else { None };
        let t = &mut self.telly.relay;
        t.cut = now;
        let line = line.filter(|_| now == Cut::Host).unwrap_or_default();
        t.said = if t.said.0 == line { (line, t.said.1 + dt) } else { (line, 0.0) };
        t.aim = t.aim.lerp(v3(ball.x * 0.94, 0.4, ball.z * 0.5), 1.0 - (-2.6 * dt).exp());
        let host = t.host.get_or_insert_with(|| Anim::new(SEED));
        host.step(V2::default(), dt);
        (host.cup, host.sip) = (1.0, 0.72);
        host.face.mood = face::GLAD.map(|m| m * 0.45);
        host.face.say = face::read(&t.said.0, t.said.1);
        let (eye, at, fov) = match (now, man) {
            (Cut::Host, _) => (MARK + v3(0.62, 1.62, -2.3), MARK + UP * 1.5 + v3(0.16, 0.0, 0.0), 0.5),
            (_, Some(p)) => {
                let side = if p.y < 0.0 { 1.0 } else { -1.0 };
                (p.at(2.1) + v3(-p.x.signum() * 3.5, 0.0, side * 8.0), p.at(1.15), 0.42)
            }
            // Under the front edge of the roof on the far side.
            _ => (v3(t.aim.x * 0.42, 12.4, 35.6), t.aim, 0.6),
        };
        let d = f.dir(at - eye).norm();
        let keep = (self.cam, self.fov, self.room.take(), self.blackout, self.arena.near.replace((k, f)));
        self.cam = Xf::from_yp(yaw_of(d), d.y.asin(), f.point(eye));
        (self.fov, self.blackout, self.cctv) = (fov, 0.0, true);
        (s.cam, s.fov) = (self.cam, self.fov);
        s.env = self.env();
        let mut lamps = Vec::new();
        self.draw_arena(s, &mut lamps);
        if now == Cut::Host {
            self.draw_host(s, f);
        }
        lamps.truncate(6);
        s.lamps = lamps;
        self.cctv = false;
        (self.cam, self.fov, self.room, self.blackout, self.arena.near) = keep;
        true
    }
    fn draw_host(&self, s: &mut Scene, f: Xf) {
        let (Some(a), Some(b)) = (&self.telly.relay.host, self.bodies.get(BODY)) else { return };
        let mut p = people::palette(Dress::Civil, SEED);
        for (k, c) in [(1, [0.13, 0.16, 0.24, 0.16]), (2, [0.16, 0.17, 0.2, 0.14]), (4, [0.13, 0.1, 0.08, 0.1])] {
            put(&mut p, k, c);
        }
        let xf = f.then(Xf::yaw(-0.22, MARK));
        let pose = b.pose(a);
        if let Some(m) = self.arena.microphone() {
            s.objects.push(Object { mesh: m, xf: Xf { t: xf.point(pose.hand.t), ..xf.then(Xf::axis(v3(1.0, 0.0, 0.0), 0.5)) }, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
        s.skins.push(b.skin(xf, pose.bones, p, 1.0));
    }
}

const W: f32 = PICTURE[0] as f32;
const H: f32 = PICTURE[1] as f32;
const NIGHT: Col = [20, 26, 38, 255];

/// Everything written over the picture while the match is on.
pub fn overlay(u: &mut Ui, g: &Game) {
    let Some(l) = &g.arena.live else { return };
    let clubs = l.clubs();
    let (Some(a), Some(b)) = (CLUBS.get(clubs[0]), CLUBS.get(clubs[1])) else { return };
    let t = l.phase();
    u.rect(40.0, 32.0, 300.0, 42.0, fade(PAPER, 0.96));
    crest(u, [50.0, 44.0], 18.0, clubs[0]);
    u.text(Font::Label, 76.0, 42.0, a.code, INK);
    u.mid(Font::Head, 164.0, 36.0, &format!("{} – {}", l.shown[0], l.shown[1]), INK);
    let wide = u.measure(Font::Label, b.code);
    u.text(Font::Label, 250.0 - wide, 42.0, b.code, INK);
    crest(u, [258.0, 44.0], 18.0, clubs[1]);
    u.rect(284.0, 32.0, 56.0, 42.0, INK);
    let minute = match t {
        Phase::Play(_) => clock(t),
        Phase::Before(_) => format!("{:02}.00", kickoff(l.n) as u32),
        Phase::Break => tr("DA", "HT").into(),
        Phase::Over(_) => tr("MS", "FT").into(),
    };
    u.mid(Font::Label, 312.0, 42.0, &minute, PAPER);
    let live = tr("CANLI", "LIVE");
    let w = u.measure(Font::Label, live) + 24.0;
    u.rect(W - 40.0 - w, 32.0, w, 30.0, OXIDE);
    u.mid(Font::Label, W - 40.0 - w * 0.5, 36.0, live, PAPER);
    let relay = &g.telly.relay;
    if relay.cut == Cut::Wide
        && let Some(span) = tally::due(t)
    {
        let x = if matches!(t, Phase::Play(_)) { 40.0 } else { (W - tally::WIDE) * 0.5 };
        tally::print(u, [x, 98.0], clubs, l.shown, &l.sheet, span);
    }
    // The man with the microphone: his own words on camera, his commentary during play.
    let (text, left, _) = &g.arena.call;
    let (text, k) = if relay.cut == Cut::Host { (relay.said.0.as_str(), 1.0) } else { (text.as_str(), (left * 3.0).min(1.0)) };
    if k > 0.0 && !text.is_empty() {
        let lines = u.wrap(Font::Head, text, W - 360.0);
        let high = 20.0 + 32.0 * lines.len() as f32;
        let y = H - 60.0 - high;
        let wide = lines.iter().map(|l| u.measure(Font::Head, l)).fold(260.0, f32::max) + 40.0;
        u.rect(120.0, y, wide, high, fade(NIGHT, 0.88 * k));
        u.rect(120.0, y - 26.0, u.measure(Font::Small, HOST) + 28.0, 26.0, fade(MUSTARD, k));
        u.text(Font::Small, 134.0, y - 22.0, HOST, fade(INK, k));
        for (i, l) in lines.iter().enumerate() {
            u.text(Font::Head, 140.0, y + 8.0 + i as f32 * 32.0, l, fade(PAPER, k));
        }
    }
}
/// Between broadcasts: the coming match day, how the last one ended and the table.
pub fn programme(u: &mut Ui, g: &Game) {
    u.rect(0.0, 0.0, W, H, NIGHT);
    u.rect(0.0, 0.0, W, 96.0, MUSTARD);
    u.text(Font::Figure, 48.0, 22.0, tr("KÖRFEZ LİGİ", "THE GULF LEAGUE"), INK);
    if g.telly.cast.is_some() {
        return u.center(Font::Name, W * 0.5, H * 0.46, tr("Stada bağlanıyoruz…", "Going over to the ground…"), PAPER);
    }
    let n = league::current(g.day, g.hour);
    let day = league::day_of(n);
    let when = if day == g.day { tr("Bugün", "Today").to_string() } else { crate::desk::date_line(day) };
    u.text(Font::Head, 48.0, 126.0, &format!("{}  {when}, {:02}.00", tr("Sıradaki yayın", "Next broadcast"), kickoff(n) as u32), MUSTARD);
    let list = |u: &mut Ui, y: f32, n: u32, over: bool| {
        for k in 0..GROUNDS.len() {
            let (a, b) = fixture(n, k);
            let y = y + k as f32 * 44.0;
            crest(u, [48.0, y + 5.0], 22.0, a);
            u.text(Font::Head, 82.0, y, CLUBS.get(a).map_or("", |c| c.name), PAPER);
            let [x, z] = league::score(n, k, Phase::Over(0.0));
            u.mid(Font::Head, 356.0, y, &if over { format!("{x} – {z}") } else { "–".into() }, MUSTARD);
            crest(u, [404.0, y + 5.0], 22.0, b);
            u.text(Font::Head, 438.0, y, CLUBS.get(b).map_or("", |c| c.name), PAPER);
        }
    };
    list(u, 172.0, n, false);
    if let Some(last) = n.checked_sub(1) {
        u.text(Font::Head, 48.0, 346.0, tr("Son maçlar", "Last results"), MUSTARD);
        list(u, 392.0, last, true);
    }
    u.text(Font::Head, 760.0, 126.0, tr("Puan durumu", "Table"), MUSTARD);
    for (i, r) in league::table(n, n / ROUNDS).iter().enumerate() {
        let y = 172.0 + i as f32 * 44.0;
        u.right(Font::Head, 790.0, y, &(i + 1).to_string(), fade(PAPER, 0.6));
        crest(u, [808.0, y + 5.0], 22.0, r.club);
        u.text(Font::Head, 842.0, y, CLUBS.get(r.club).map_or("", |c| c.name), PAPER);
        u.right(Font::Head, 1150.0, y, &r.played.to_string(), fade(PAPER, 0.7));
        u.right(Font::Head, 1220.0, y, &r.points().to_string(), PAPER);
    }
    u.right(Font::Small, 1150.0, 134.0, &upper(tr("Maç", "Played")), fade(PAPER, 0.6));
    u.right(Font::Small, 1220.0, 134.0, &upper(tr("Puan", "Points")), fade(PAPER, 0.6));
}
/// The ground whose match is shown first: where the club he follows plays, otherwise the best placed one.
pub fn pick(g: &Game, n: u32) -> usize {
    let table = league::table(n, n / ROUNDS);
    let club = g.fan.club.or(table.first().map(|r| r.club)).unwrap_or(0);
    (0..GROUNDS.len()).find(|k| <[usize; 2]>::from(fixture(n, *k)).contains(&club)).unwrap_or(0)
}
