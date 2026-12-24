//! A match as it is played on the grass, and what a visitor does at the ground.
use crate::arena::{self, BAR, BOOTH, Crowd, GATE, PITCH, POST, RAIL, Stage, WALL};
use crate::audio::{self, Snd};
use crate::config::{self, Act, Input, Settings};
use crate::game::Game;
use crate::league::{self, CLUBS, Card, Change, Goal, Phase, STYLES, Style, clock, crest, fixture, goals, kickoff, on_day, phase, player};
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::mike::{SHOUT, Talk, words};
use crate::people::{self, Anim, Dress};
use crate::render::{Lamp, Object, Scene, Trees};
use crate::tally::{self, Sheet, Tally};
use crate::ui::{Font, INK, PAPER, Ui, fade, tr};
use crate::wear::{badge, sign};
use std::rc::Rc;

/// Body in the pack that wears a football kit.
const KIT: usize = 29;
/// Half the game's minutes pass in a second.
pub const PER_MINUTE: f32 = 2.0;
/// The gates open this many minutes before kick-off and close this many after the end.
const DOORS: [f32; 2] = [60.0, 12.0];
const ENTRY: i64 = 60;
const SHIRT_PRICE: i64 = 240;
/// First of the club shirts in the catalogue of clothes, in the order of the clubs.
pub const SHIRTS: usize = 47;
const REF: usize = 22;
/// The referee and the two who run the touchlines with a flag.
const OFFICIALS: usize = 3;
/// Places in the side: how far up the pitch and how far across, for a team that attacks towards +x.
const FORM: [V2; 11] =
    [v2(-0.97, 0.0), v2(-0.58, -0.62), v2(-0.66, -0.22), v2(-0.66, 0.22), v2(-0.58, 0.62), v2(-0.14, -0.62), v2(-0.24, -0.2), v2(-0.22, 0.2), v2(-0.14, 0.62), v2(0.24, -0.2), v2(0.28, 0.2)];

/// Behind the counter of the booth.
const CLERK: V3 = v3(0.0, 0.0, -49.85);
fn clerk_seed(place: usize) -> u32 {
    hash2(place as i32, 3, 611)
}

struct Man {
    pos: V2,
    vel: V2,
    yaw: f32,
    /// Off the ground, for a keeper's dive.
    up: f32,
    anim: Anim,
    /// Seconds before the ball can be won again.
    rest: f32,
    palette: [[f32; 4]; 16],
    /// Number on the back, counted from none.
    shirt: usize,
    /// Sent off; seconds left on the ground; and the shirt that comes on in his place.
    gone: bool,
    down: f32,
    swap: Option<usize>,
}
impl Man {
    fn out(&self) -> bool {
        self.gone || self.down > 0.0 || self.swap.is_some()
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Shot {
    None,
    /// Drawn wide or at the keeper.
    Vain,
    /// The goal the result calls for.
    True,
}
/// The ball lies still until somebody reaches it.
struct Dead {
    wait: f32,
    at: V2,
    taker: usize,
    centre: bool,
    /// A free kick, which the other side has to keep away from.
    free: bool,
}
enum Heard {
    Kick(V2, f32),
    Whistle(usize),
    Cheer(usize),
    Sigh,
    /// Something for the commentator: what, which side, whose shirt.
    Say(Talk, usize, usize),
}
pub struct Live {
    pub n: u32,
    pub ground: usize,
    /// Minutes since kick-off that have been played, the break included.
    pub clock: f32,
    /// What each side has done in either half.
    pub sheet: Sheet,
    /// Side whose pass is on its way and whether it is a cross; seconds since the ball changed sides.
    sent: Option<(usize, bool)>,
    turn: f32,
    /// A cross is in the air.
    high: bool,
    men: Vec<Man>,
    pub ball: V3,
    vel: V3,
    owner: Option<usize>,
    /// Who last touched it, and who it was played to.
    last: usize,
    mate: Option<usize>,
    held: f32,
    shot: Shot,
    dead: Option<Dead>,
    list: Vec<Goal>,
    next: usize,
    pub shown: [u32; 2],
    /// Seconds of celebration left, and whose.
    joy: (f32, usize),
    /// How loud either end of the crowd is.
    noise: [f32; 2],
    stage: u32,
    cards: Vec<Card>,
    changes: Vec<Change>,
    /// The card held up: seconds left, for whom, and whether it is red.
    card: (f32, usize, bool),
    /// Whoever was offside when the ball was played to him, and for how long the flag stays up.
    early: Option<(usize, f32)>,
    flag: f32,
    /// Seconds of play since anybody said anything about it.
    quiet: f32,
    /// The last shot came off a forehead.
    pub headed: bool,
    r: Rng,
}
fn keeps(i: usize) -> bool {
    i < REF && i.is_multiple_of(11)
}
fn side(i: usize) -> usize {
    i / 11
}
/// Seed and colours of whoever stands in a place with a shirt on.
fn kit(club: usize, i: usize, shirt: usize) -> (u32, [[f32; 4]; 16]) {
    let c = |h: u32, g: f32| [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, g];
    let seed = hash2(club as i32, if i < REF { shirt as i32 } else { i as i32 - 22 }, if i >= REF { 91 } else { 77 });
    let mut palette = people::palette(Dress::Civil, seed);
    let own = CLUBS.get(club).map_or([0; 4], |c| [c.shirt, c.trim, c.shorts, c.socks]);
    let [shirt, trim, shorts, socks] = match (i, side(i)) {
        (REF.., _) => [0x22_2326, 0xd8_c24a, 0x1c_1d20, 0x1c_1d20],
        // Keepers stand out from both sides.
        (0, _) => [0xc9_c23f, 0x2a_2a2e, 0x2a_2a2e, 0xc9_c23f],
        (11, _) => [0x54_a0b8, 0x22_303a, 0x22_303a, 0x54_a0b8],
        _ => own,
    };
    for (k, v) in [(1, c(shirt, 0.18)), (2, c(shorts, 0.14)), (3, c(socks, 0.14)), (9, c(trim, 0.16)), (10, c(trim, 0.16))] {
        put(&mut palette, k, v);
    }
    (seed, palette)
}
fn stage(p: Phase) -> u32 {
    match p {
        Phase::Before(_) => 0,
        Phase::Play(m) if m < 45.0 => 1,
        Phase::Break => 2,
        Phase::Play(_) => 3,
        Phase::Over(_) => 4,
    }
}
impl Live {
    /// A match before kick-off; `follow` plays it up to the minute.
    fn new(n: u32, ground: usize) -> Self {
        let (home, away) = fixture(n, ground);
        let men: Vec<Man> = (0..REF + OFFICIALS)
            .map(|i| {
                let (seed, palette) = kit(if side(i) == 0 { home } else { away }, i, i % 11);
                let at = FORM.get(i % 11).copied().unwrap_or_default();
                let turn = if side(i) == 0 { 1.0 } else { -1.0 };
                Man {
                    pos: v2(at.x * turn * PITCH.x * 0.6, at.y * PITCH.y),
                    vel: V2::default(),
                    yaw: 0.0,
                    up: 0.0,
                    anim: Anim::new(seed),
                    rest: 0.0,
                    palette,
                    shirt: i % 11,
                    gone: false,
                    down: 0.0,
                    swap: None,
                }
            })
            .collect();
        let list = goals(n, ground);
        Self {
            n,
            ground,
            clock: -DOORS[0],
            sheet: Sheet::default(),
            sent: None,
            turn: 9.0,
            high: false,
            men,
            ball: v3(0.0, 0.11, 0.0),
            vel: V3::default(),
            owner: None,
            last: 0,
            mate: None,
            held: 0.0,
            shot: Shot::None,
            dead: None,
            list,
            next: 0,
            shown: [0; 2],
            joy: (0.0, 0),
            noise: [0.3; 2],
            stage: 0,
            cards: league::cards(n, ground),
            changes: league::changes(n, ground),
            card: (0.0, 0, false),
            early: None,
            flag: 0.0,
            quiet: 0.0,
            headed: false,
            r: Rng::new(hash2(n as i32, ground as i32, 5) ^ 0x51),
        }
    }
    pub fn phase(&self) -> Phase {
        phase(self.n, league::day_of(self.n), kickoff(self.n) + self.clock / 60.0)
    }
    /// Plays on to `goal` minutes after kick-off. Whatever nobody saw is played through at speed, so that the figures are those of a real match.
    fn follow(&mut self, goal: f32, dt: f32) -> Vec<Heard> {
        const STEP: f32 = 1.0 / 30.0;
        if self.clock < -1.0 && goal > self.clock + 1.0 {
            self.clock = goal.min(-1.0);
        }
        if goal - self.clock < 0.6 {
            self.clock = goal;
            // The clock runs a little unevenly under load; the players do not.
            return self.step(self.phase(), dt.min(0.05));
        }
        for _ in 0..90 {
            if self.clock >= goal {
                break;
            }
            self.clock += STEP / PER_MINUTE;
            if (47.0..56.0).contains(&self.clock) {
                self.clock = goal.min(56.0);
            }
            self.step(self.phase(), STEP);
        }
        Vec::new()
    }
    /// Whoever deserves a camera of his own: a scorer, a man who is being booked.
    pub fn closeup(&self) -> Option<usize> {
        if (1.0..6.2).contains(&self.joy.0) {
            return Some(self.last);
        }
        (self.card.0 > 0.4).then_some(REF)
    }
    pub fn place(&self, i: usize) -> Option<V2> {
        self.men.get(i).map(|m| m.pos)
    }
    pub fn behind(&self, goal: f32) -> bool {
        goal - self.clock > 0.6
    }
    pub fn clubs(&self) -> [usize; 2] {
        let (home, away) = fixture(self.n, self.ground);
        [home, away]
    }
    fn style(&self, s: usize) -> &'static Style {
        STYLES.get(self.clubs().at(s)).unwrap_or(&STYLES[0])
    }
    fn count(&mut self, s: usize, f: impl FnOnce(&mut Tally)) {
        if let Some(t) = self.sheet.get_mut(usize::from(self.stage >= 3)).and_then(|h| h.get_mut(s)) {
            f(t);
        }
    }
    /// Which way a side plays; they change ends at half-time.
    fn way(&self, s: usize) -> f32 {
        if (s == 0) == (self.stage < 3) { 1.0 } else { -1.0 }
    }
    fn at(&self, i: usize) -> V2 {
        self.men.get(i).map_or(V2::default(), |m| m.pos)
    }
    fn busy(&self, i: usize) -> bool {
        self.men.get(i).is_none_or(Man::out)
    }
    /// Cards and changes that happened before anybody came to watch.
    fn catch_up(&mut self, now: Phase) {
        let m = match now {
            Phase::Before(_) => 0.0,
            Phase::Play(m) => m,
            Phase::Break => 45.0,
            Phase::Over(_) => 95.0,
        };
        for c in self.cards.extract_if(.., |c| (c.minute as f32) < m).collect::<Vec<_>>() {
            self.punish(c);
        }
        for c in self.changes.extract_if(.., |c| (c.minute as f32) < m).collect::<Vec<_>>() {
            self.replace(c.side * 11 + c.off, c.on);
        }
    }
    fn punish(&mut self, c: Card) {
        self.count(c.side, |t| if c.red { t.red += 1 } else { t.yellow += 1 });
        if let Some(m) = self.men.get_mut(c.side * 11 + c.shirt).filter(|_| c.red) {
            m.gone = true;
        }
    }
    fn replace(&mut self, i: usize, on: usize) {
        let (home, away) = fixture(self.n, self.ground);
        let (seed, palette) = kit(if side(i) == 0 { home } else { away }, i, on);
        if let Some(m) = self.men.get_mut(i) {
            (m.anim, m.palette, m.shirt, m.swap) = (Anim::new(seed), palette, on, None);
        }
    }
    /// How far up the pitch a side may stand: level with the last defender but one, or with the ball.
    fn line(&self, s: usize) -> f32 {
        let way = self.way(s);
        let o = (1 - s) * 11;
        let mut deep: Vec<f32> = (o..o + 11).filter(|i| self.men.get(*i).is_some_and(|m| !m.gone)).map(|i| self.at(i).x * way).collect();
        deep.sort_by(|a, b| b.total_cmp(a));
        deep.at(1).max(self.ball.x * way).max(0.0)
    }
    fn nearest(&self, p: V2, s: usize) -> (usize, f32) {
        (s * 11 + 1..s * 11 + 11).filter(|i| !self.busy(*i)).map(|i| (i, (self.at(i) - p).len())).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((s * 11 + 1, 99.0))
    }
    fn strike(&mut self, who: usize, vel: V3, out: &mut Vec<Heard>) {
        self.vel = vel;
        self.owner = None;
        self.last = who;
        (self.held, self.headed, self.high) = (0.0, false, false);
        let at = self.ball.xz();
        if let Some(m) = self.men.get_mut(who) {
            m.rest = 0.7;
            m.anim.kick = 1.0;
            if vel.len() > 1.0 {
                m.yaw = yaw_of(vel.xz().at(0.0));
            }
        }
        out.push(Heard::Kick(at, (vel.len() / 26.0).clamp(0.25, 1.0)));
    }
    /// Sends the ball so that it comes down, or runs on, at a point after `t` seconds.
    fn arc(&self, to: V3, t: f32) -> V3 {
        let d = (to - self.ball) * (1.0 / t);
        v3(d.x, d.y + 4.9 * t, d.z)
    }
    fn pass(&mut self, who: usize, urgent: bool, out: &mut Vec<Heard>) {
        let s = side(who);
        let (way, from) = (self.way(s), self.at(who));
        let line = self.line(s);
        let st = self.style(s);
        let gap = PITCH.x - from.x * way;
        let corner = gap < 2.0 && from.y.abs() > PITCH.y - 1.5;
        let wide = gap < if st.cross > 0.5 { 38.0 } else { 32.0 } && from.y.abs() > PITCH.y * 0.46;
        if !urgent
            && wide
            && (corner || self.r.chance(st.cross))
            && let Some(to) = self.target(who, line)
        {
            return self.cross(who, to, line, out);
        }
        // Won a moment ago, the ball goes forward at once if that is their game.
        let gain = st.gain * if self.turn < 4.0 { 1.0 - st.line.min(0.0) * 0.08 } else { 1.0 };
        let most = if st.reach > 25.0 { 52.0 } else { 42.0 };
        let mut best = (f32::MIN, who);
        for i in s * 11 + 1..s * 11 + 11 {
            let p = self.at(i);
            let far = (p - from).len();
            if i == who || self.busy(i) || !(5.0..most).contains(&far) {
                continue;
            }
            // Now and then somebody plays it to a man who has gone too early.
            let ahead = p.x * way > line + 0.3;
            if ahead && (urgent || self.held < 0.4 || !self.r.chance(0.6)) {
                continue;
            }
            let free = self.nearest(p, 1 - s).1.min(9.0);
            let on = (p.x - from.x) * way;
            let wing = p.y.abs() / PITCH.y * (st.cross - 0.3).max(0.0) * 12.0;
            let v = on * if urgent { 0.5 } else { gain } + free * 0.7 - (far - st.reach).abs() * 0.14 + wing + self.r.f() * 4.0 + if urgent && self.scorer() == Some(i) { 14.0 } else { 0.0 };
            if v > best.0 {
                best = (v, i);
            }
        }
        let to = best.1;
        if to == who {
            return;
        }
        let lead = self.at(to) + self.men.get(to).map_or(V2::default(), |m| m.vel) * 0.6 + v2(way * 1.5, 0.0);
        let lead = v2(lead.x.clamp(-PITCH.x + 1.5, PITCH.x - 1.5), lead.y.clamp(-PITCH.y + 1.5, PITCH.y - 1.5));
        let far = (lead - from).len();
        self.early = (self.at(to).x * way > line + 0.3).then_some((to, 0.9));
        // Near the goal a long ball comes in at head height.
        let high = if urgent && PITCH.x - lead.x * way < 15.0 { 1.95 } else { 0.3 };
        let vel = if far > if high > 1.0 { 15.0 } else { 24.0 } { self.arc(lead.at(high), 0.75 + far * 0.022) } else { ((lead - from).norm() * (6.5 + far * 0.62)).at(0.4) };
        self.mate = Some(to);
        self.strike(who, vel, out);
        let swung = high > 1.0 && from.y.abs() > PITCH.y * 0.4;
        self.count(s, |t| {
            t.passes += 1;
            t.crosses += u32::from(swung);
        });
        self.sent = Some((s, swung));
    }
    /// Who waits in the middle for a cross.
    fn target(&mut self, who: usize, line: f32) -> Option<usize> {
        let s = side(who);
        let way = self.way(s);
        let mut best = None;
        for i in s * 11 + 1..s * 11 + 11 {
            let p = self.at(i);
            if i == who || self.busy(i) || p.y.abs() > 15.0 || PITCH.x - p.x * way > 26.0 || p.x * way > line + 0.3 {
                continue;
            }
            let v = self.nearest(p, 1 - s).1.min(5.0) + self.r.f() * 4.0;
            if best.is_none_or(|(b, _)| v > b) {
                best = Some((v, i));
            }
        }
        best.map(|b| b.1)
    }
    fn cross(&mut self, who: usize, to: usize, line: f32, out: &mut Vec<Heard>) {
        let (s, from) = (side(who), self.at(who));
        let way = self.way(s);
        let t = 0.75 + (self.at(to) - from).len() * 0.024;
        let p = self.at(to) + self.men.get(to).map_or(V2::default(), |m| m.vel) * (t * 0.6) + v2(self.r.range(-1.2, 1.2), self.r.range(-1.2, 1.2));
        let p = v2(p.x.clamp(-PITCH.x + 3.0, PITCH.x - 3.0), p.y.clamp(-16.0, 16.0));
        self.early = (self.at(to).x * way > line + 0.3).then_some((to, 0.9));
        self.mate = Some(to);
        let vel = self.arc(p.at(1.9), t);
        self.strike(who, vel, out);
        self.high = true;
        self.sent = Some((s, true));
        self.count(s, |t| {
            t.passes += 1;
            t.crosses += 1;
        });
        if self.quiet > 2.0 {
            self.quiet = 0.0;
            out.push(Heard::Say(Talk::Cross, s, self.men.get(who).map_or(0, |m| m.shirt)));
        }
    }
    /// Whoever gets his head to a cross first: at goal, or out of danger.
    fn aloft(&mut self, out: &mut Vec<Heard>) -> bool {
        let b = self.ball;
        let Some((by, _)) = self.sent else { return false };
        let first = (0..REF).filter(|i| !self.busy(*i)).map(|i| (i, (self.at(i) - b.xz()).len())).filter(|x| x.1 < if keeps(x.0) { 1.3 } else { 0.95 }).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = first else { return false };
        let s = side(i);
        let way = self.way(s);
        if keeps(i) {
            out.push(Heard::Kick(b.xz(), 0.3));
            (self.owner, self.held, self.last, self.mate, self.sent, self.high, self.turn) = (Some(i), 0.0, i, None, None, false, 0.0);
            return true;
        }
        if s == by {
            self.count(s, |t| {
                t.met += 1;
                t.good += 1;
            });
            self.shoot(i, false, out);
            self.headed = true;
            out.push(Heard::Say(Talk::Nod, s, self.men.get(i).map_or(0, |m| m.shirt)));
        } else {
            let k = if b.z < 0.0 { -1.0 } else { 1.0 };
            let behind = PITCH.x + b.x * way < 14.0 && self.r.chance(0.65);
            let vel = if behind { v3(-way * 9.0, 4.0, k * self.r.range(3.0, 7.0)) } else { v3(way * self.r.range(7.0, 13.0), 4.5, k * self.r.range(1.0, 7.0)) };
            self.mate = None;
            self.strike(i, vel, out);
            self.sent = None;
            self.turn = 0.0;
        }
        if let Some(m) = self.men.get_mut(i) {
            (m.anim.kick, m.up) = (0.0, 0.45);
        }
        true
    }
    /// Whose goal is coming.
    fn scorer(&self) -> Option<usize> {
        self.list.get(self.next).map(|g| g.side * 11 + g.shirt)
    }
    fn shoot(&mut self, who: usize, truly: bool, out: &mut Vec<Heard>) {
        let s = side(who);
        let way = self.way(s);
        let gap = (PITCH.x - self.ball.x * way).max(2.0);
        let t = (gap / 23.0).max(0.3);
        let k = if self.r.chance(0.5) { 1.0 } else { -1.0 };
        let aim = if truly {
            v3(way * (PITCH.x + 0.5), self.r.range(0.4, 1.9), k * self.r.range(1.6, 3.1))
        } else if self.r.chance(0.55) {
            v3(way * PITCH.x, self.r.range(0.5, 1.5), k * self.r.range(0.2, 1.9))
        } else if self.r.chance(0.5) {
            v3(way * PITCH.x, self.r.range(0.4, 2.0), k * self.r.range(4.8, 8.0))
        } else {
            v3(way * PITCH.x, self.r.range(3.2, 5.6), k * self.r.range(0.0, 4.0))
        };
        (self.mate, self.sent) = (None, None);
        self.count(s, |t| t.shots += 1);
        self.shot = if truly { Shot::True } else { Shot::Vain };
        let vel = self.arc(aim, t);
        self.strike(who, vel, out);
    }
    fn foul(&mut self, victim: usize, by: usize, out: &mut Vec<Heard>) {
        let (at, s) = (self.at(victim), side(victim));
        self.count(side(by), |t| t.fouls += 1);
        if let Some(m) = self.men.get_mut(victim) {
            m.down = 2.0;
        }
        out.push(Heard::Whistle(0));
        self.free(at, s, 1.9);
        self.noise = self.noise.map(|n| n.max(0.55));
        out.push(Heard::Say(Talk::Foul, if self.r.chance(0.5) { side(by) } else { s }, self.men.get(by).map_or(0, |m| m.shirt)));
    }
    fn free(&mut self, at: V2, s: usize, wait: f32) {
        let taker = self.nearest(at, s).0;
        self.stop(at, taker, wait, false);
        if let Some(d) = &mut self.dead {
            d.free = true;
        }
    }
    /// The referee's book and the bench, as the minutes come up.
    fn officiate(&mut self, m: f32, push: bool, out: &mut Vec<Heard>) {
        if let Some(c) = self.cards.first().copied().filter(|c| m >= c.minute as f32 && !push) {
            let i = c.side * 11 + c.shirt;
            let near = self.owner.filter(|o| side(*o) != c.side && !keeps(*o) && (self.at(*o) - self.at(i)).len() < 1.7 && !self.boxed(self.at(*o), c.side));
            let late = m - c.minute as f32;
            // If the tackle never comes, words with the referee will do.
            if near.is_some() || late > 3.5 && self.dead.is_none() && self.owner != Some(i) {
                self.cards.remove(0);
                if let Some(o) = near {
                    self.foul(o, i, out);
                    if let Some(Heard::Say(_, s, shirt)) = out.last_mut() {
                        (*s, *shirt) = (c.side, self.men.get(i).map_or(0, |m| m.shirt));
                    }
                } else {
                    out.push(Heard::Whistle(0));
                    self.free(self.ball.xz(), 1 - c.side, 1.9);
                }
                if let Some(d) = &mut self.dead {
                    d.wait = 3.2;
                }
                self.card = (3.6, i, c.red);
                self.punish(c);
                out.push(Heard::Say(if c.red { Talk::Red } else { Talk::Yellow }, c.side, c.shirt));
            }
        }
        if let Some(c) = self.changes.first().copied().filter(|c| m >= c.minute as f32) {
            let i = c.side * 11 + c.off;
            if self.owner != Some(i) && self.dead.as_ref().is_none_or(|d| d.taker != i) && !self.busy(i) {
                self.changes.remove(0);
                if let Some(m) = self.men.get_mut(i) {
                    m.swap = Some(c.on);
                }
                out.push(Heard::Say(Talk::Change(c.off), c.side, c.on));
            }
        }
    }
    /// Inside the penalty area that a side defends.
    fn boxed(&self, p: V2, s: usize) -> bool {
        -p.x * self.way(s) > PITCH.x - 15.5 && p.y.abs() < 18.5
    }
    fn stop(&mut self, at: V2, taker: usize, wait: f32, centre: bool) {
        let taker = if self.busy(taker) { self.nearest(at, side(taker)).0 } else { taker };
        self.early = None;
        self.dead = Some(Dead { wait, at, taker, centre, free: false });
        self.vel = V3::default();
        self.owner = None;
        (self.mate, self.sent, self.high) = (None, None, false);
        self.shot = Shot::None;
    }
    fn step(&mut self, now: Phase, dt: f32) -> Vec<Heard> {
        let mut out = Vec::new();
        for x in &mut self.noise {
            *x = damp(*x, 0.3, 0.35, dt);
        }
        self.joy.0 = (self.joy.0 - dt).max(0.0);
        let to = stage(now);
        if to != self.stage {
            self.stage = to;
            match to {
                1 | 3 => {
                    self.stop(V2::default(), if to == 1 { 9 } else { 20 }, 0.0, true);
                    out.push(Heard::Whistle(0));
                }
                2 | 4 => {
                    self.owner = None;
                    self.dead = None;
                    self.vel = V3::default();
                    out.push(Heard::Whistle(if to == 2 { 1 } else { 2 }));
                    self.noise = [0.9; 2];
                }
                _ => {}
            }
            let kind = [Talk::Start, Talk::Start, Talk::Half, Talk::Second, Talk::End].at(to as usize);
            out.push(Heard::Say(kind, 0, 0));
            self.catch_up(now);
            // Whatever the clock ran past has been scored.
            self.shown = league::score(self.n, self.ground, now);
            self.next = (self.shown[0] + self.shown[1]) as usize;
        }
        let mut drive = None;
        if let Phase::Play(m) = now {
            if let Some(g) = self.list.get(self.next).copied() {
                // The whistle for the break or the end must not come before the shot.
                let due = (g.minute as f32).min(if g.minute <= 45 { 41.0 } else { 86.0 });
                let left = (due - m) * PER_MINUTE;
                if left < -14.0 {
                    self.next += 1;
                    let n = self.shown.at(g.side) + 1;
                    put(&mut self.shown, g.side, n);
                } else if left < 15.0 {
                    drive = Some((g, left));
                }
            }
            self.officiate(m, drive.is_some(), &mut out);
            self.play(drive, dt, &mut out);
        }
        self.card.0 = (self.card.0 - dt).max(0.0);
        self.flag = (self.flag - dt).max(0.0);
        self.run(now, drive.map(|d| d.0.side), dt);
        out
    }
    fn play(&mut self, drive: Option<(Goal, f32)>, dt: f32, out: &mut Vec<Heard>) {
        let push = drive.map(|d| d.0.side);
        if let Some(d) = &mut self.dead {
            d.wait -= dt;
            let (wait, at, taker, centre, free) = (d.wait, d.at, d.taker, d.centre, d.free);
            if self.busy(taker) {
                let next = self.nearest(at, side(taker)).0;
                if let Some(d) = &mut self.dead {
                    d.taker = next;
                }
            }
            self.ball = at.at(0.11);
            // Whoever must score next takes no break; the clock will not wait.
            if (self.at(taker) - at).len() < 0.9 && wait <= 0.0 {
                self.dead = None;
                if centre {
                    out.push(Heard::Whistle(0));
                }
                self.owner = Some(taker);
                self.held = 0.0;
                let gap = PITCH.x - at.x * self.way(side(taker));
                let ours = push == Some(side(taker));
                if free && gap < 27.0 && at.y.abs() < 20.0 && push.is_none() {
                    self.shoot(taker, false, out);
                } else if !ours || drive.is_some_and(|d| d.1 > -3.0) {
                    self.pass(taker, ours, out);
                }
            }
            return;
        }
        self.turn += dt;
        self.count(side(self.owner.unwrap_or(self.last)), |t| t.ball += dt);
        if let Some(o) = self.owner {
            let (s, p) = (side(o), self.at(o));
            let way = self.way(s);
            let st = self.style(s);
            self.held += dt;
            self.quiet += dt;
            let shirt = self.men.get(o).map_or(0, |m| m.shirt);
            if self.quiet > 7.0 && self.held > 0.3 {
                self.quiet = 0.0;
                out.push(Heard::Say(Talk::Run, s, shirt));
            }
            let (yaw, v) = self.men.get(o).map_or((0.0, 0.0), |m| (m.yaw, m.vel.len()));
            // The ball runs just ahead of the feet, pushed on with every other step.
            let ahead = 0.42 + 0.3 * (self.held * 5.2).sin().abs() * smooth(1.0, 4.5, v);
            let at = (p + heading(yaw).xz() * ahead).at(0.11);
            self.vel = (at - self.ball) * (1.0 / dt.max(0.004));
            self.ball = at;
            let gap = PITCH.x - p.x * way;
            let keeper = keeps(o);
            let (_, near) = self.nearest(p, 1 - s);
            if let Some((_, left)) = drive.filter(|d| d.0.side == s) {
                let his = self.scorer() == Some(o);
                if left <= 0.0 && (gap < 34.0 || left < -4.0) && (his || left < -3.0) {
                    return self.shoot(o, true, out);
                }
                if keeper || !his && self.held > 0.6 && (left < 6.0 || gap > 52.0) || self.held > 1.8 && left > 4.0 {
                    return self.pass(o, true, out);
                }
            } else {
                if gap < st.range && p.y.abs() < 17.0 && self.held > 0.4 && self.r.chance(dt * 1.7) {
                    return self.shoot(o, false, out);
                }
                let patience = if keeper { 1.2 } else { (1.3 + (o % 4) as f32 * 0.6) * st.hold };
                // A winger with room ahead runs at the byline first.
                let patience = if st.cross > 0.5 && p.y.abs() > PITCH.y * 0.45 && gap > 20.0 { patience * 1.8 } else { patience };
                let ready = gap < 21.0 && p.y.abs() > PITCH.y * 0.5 && st.cross > 0.5;
                if near < 2.2 / st.hold.max(1.0) && self.held > 0.45 * st.hold || self.held > patience || ready && self.held > 0.5 || gap < 5.0 {
                    return self.pass(o, false, out);
                }
            }
            let (foe, d) = self.nearest(self.ball.xz(), 1 - s);
            let luck = match push {
                Some(x) if x == s => 0.0,
                Some(_) => 7.0,
                None => 0.9 * if self.style(1 - s).press > 1 { 1.5 } else { 1.0 },
            };
            if d < 1.15 && !keeper && self.men.get(foe).is_some_and(|m| m.rest <= 0.0) && self.r.chance(dt * luck) {
                if push.is_none() && self.r.chance(0.4) && !self.boxed(p, 1 - s) {
                    return self.foul(o, foe, out);
                }
                if self.quiet > 4.0 && self.r.chance(0.5) {
                    self.quiet = 0.0;
                    out.push(Heard::Say(Talk::Steal, 1 - s, self.men.get(foe).map_or(0, |m| m.shirt)));
                }
                for i in [o, foe] {
                    if let Some(m) = self.men.get_mut(i) {
                        m.rest = if i == o { 1.2 } else { 0.0 };
                    }
                }
                (self.owner, self.held, self.last, self.turn) = (Some(foe), 0.0, foe, 0.0);
                self.count(1 - s, |t| t.wins += 1);
                out.push(Heard::Kick(p, 0.3));
            }
            return;
        }
        if push.is_some() {
            self.early = None;
        }
        if let Some((i, t)) = &mut self.early {
            *t -= dt;
            let i = *i;
            if *t <= 0.0 || (self.at(i) - self.ball.xz()).len() < 0.9 {
                let (at, s) = (self.at(i), side(i));
                out.extend([Heard::Whistle(0), Heard::Say(Talk::Offside, s, self.men.get(i).map_or(0, |m| m.shirt))]);
                self.flag = 2.6;
                self.count(s, |t| t.offsides += 1);
                return self.free(at, 1 - s, 1.2);
            }
        }
        let before = self.ball;
        self.vel.y -= 9.8 * dt;
        self.ball += self.vel * dt;
        if self.ball.y < 0.11 {
            self.ball.y = 0.11;
            self.vel = v3(self.vel.x, if self.vel.y < -1.2 { -self.vel.y * 0.52 } else { 0.0 }, self.vel.z) * (1.0 - dt * 0.75);
        }
        let b = self.ball;
        if b.x.abs() >= PITCH.x {
            let end = b.x.signum();
            let by = side(self.last);
            let cross = before.lerp(b, ((PITCH.x - before.x.abs()) / (b.x.abs() - before.x.abs()).max(1e-3)).clamp(0.0, 1.0));
            let inside = cross.z.abs() < POST && cross.y < BAR;
            let guard = if self.way(0) == end { 1 } else { 0 };
            if self.shot == Shot::True {
                if self.joy.0 <= 0.0 {
                    let s = 1 - guard;
                    self.count(s, |t| t.on += 1);
                    self.next += 1;
                    let n = self.shown.at(s) + 1;
                    put(&mut self.shown, s, n);
                    self.joy = (7.0, s);
                    put(&mut self.noise, s, 1.6);
                    out.extend([Heard::Cheer(s), Heard::Whistle(0)]);
                }
                // It dies in the net.
                self.ball.x = b.x.clamp(-PITCH.x - 1.4, PITCH.x + 1.4);
                self.vel = v3(self.vel.x * (1.0 - 9.0 * dt).max(0.0), self.vel.y, self.vel.z * (1.0 - 6.0 * dt).max(0.0));
                if self.joy.0 < 3.0 {
                    self.stop(V2::default(), guard * 11 + 9, 2.0, true);
                }
                return;
            }
            if inside {
                // The keeper has it.
                self.ball.x = end * (PITCH.x - 0.4);
                let k = guard * 11;
                let shot = self.shot == Shot::Vain;
                if shot {
                    self.count(guard, |t| t.saves += 1);
                    self.count(1 - guard, |t| t.on += 1);
                }
                if let Some(m) = self.men.get_mut(k) {
                    m.pos = v2(end * (PITCH.x - 0.7), cross.z.clamp(-3.2, 3.2));
                }
                self.noise = self.noise.map(|n| n.max(0.8));
                out.extend([Heard::Kick(b.xz(), 0.5), Heard::Sigh, Heard::Say(Talk::Save, by, self.men.get(self.last).map_or(0, |m| m.shirt))]);
                if shot && push.is_none() && self.r.chance(0.6) {
                    // Fingertips turn it behind.
                    return self.corner(1 - guard, end, b.z, out);
                }
                (self.owner, self.held, self.last, self.shot, self.sent, self.turn) = (Some(k), 0.0, k, Shot::None, None, 0.0);
                return;
            }
            if self.shot == Shot::Vain {
                out.extend([Heard::Sigh, Heard::Say(Talk::Wide, by, self.men.get(self.last).map_or(0, |m| m.shirt))]);
                self.noise = self.noise.map(|n| n.max(0.7));
            }
            out.push(Heard::Whistle(0));
            if by == guard {
                self.corner(1 - guard, end, b.z, out);
            } else {
                self.stop(v2(end * (PITCH.x - 5.0), 3.0 * b.z.signum()), guard * 11, 1.0, false);
            }
            return;
        }
        if b.z.abs() >= PITCH.y {
            let s = push.unwrap_or(1 - side(self.last));
            let at = v2(b.x, (PITCH.y - 0.2) * b.z.signum());
            let taker = self.nearest(at, s).0;
            return self.stop(at, taker, 0.8, false);
        }
        if let Some((g, _)) = drive.filter(|d| d.1 <= 2.0 && self.shot != Shot::True && (1.45..2.35).contains(&b.y) && self.vel.y < 0.0) {
            let way = self.way(g.side);
            let up = self.scorer().filter(|i| !self.busy(*i) && (self.at(*i) - b.xz()).len() < 1.0 && PITCH.x - b.x * way < 16.0);
            if let Some(i) = up {
                self.shoot(i, true, out);
                if let Some(m) = self.men.get_mut(i) {
                    (m.anim.kick, m.up) = (0.0, 0.45);
                }
                self.headed = true;
                return;
            }
        }
        if self.high && push.is_none() && (1.3..2.3).contains(&b.y) && self.vel.y < 0.0 && self.aloft(out) {
            return;
        }
        if self.shot == Shot::True || b.y > 1.6 {
            return;
        }
        if self.shot == Shot::Vain && self.vel.len() < 9.0 {
            self.shot = Shot::None;
        }
        // The first to reach a loose ball keeps it.
        let hot = self.shot == Shot::Vain;
        let won = self
            .men
            .iter()
            .take(REF)
            .enumerate()
            .filter(|(i, m)| m.rest <= 0.0 && !m.out() && !hot && push.is_none_or(|s| side(*i) == s))
            .map(|(i, m)| (i, (m.pos - b.xz()).len()))
            .filter(|x| x.1 < 0.85)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = won {
            let s = side(i);
            match self.sent.take() {
                Some((by, swung)) if by == s => self.count(s, |t| {
                    t.good += 1;
                    t.met += u32::from(swung);
                }),
                Some(_) => self.count(s, |t| t.wins += 1),
                None => {}
            }
            if s != side(self.last) {
                self.turn = 0.0;
            }
            (self.owner, self.held, self.last, self.mate, self.high) = (Some(i), 0.0, i, None, false);
        }
    }
    fn corner(&mut self, s: usize, end: f32, z: f32, out: &mut Vec<Heard>) {
        let at = v2(end * (PITCH.x - 0.3), (PITCH.y - 0.3) * if z < 0.0 { -1.0 } else { 1.0 });
        let taker = self.nearest(at, s).0;
        self.count(s, |t| t.corners += 1);
        out.push(Heard::Say(Talk::Corner, s, 0));
        // Long enough for the others to come up.
        self.stop(at, taker, 2.6, false);
    }
    /// Everybody's legs.
    fn run(&mut self, now: Phase, push: Option<usize>, dt: f32) {
        let ball = self.ball.xz();
        let poss = self.owner.or(self.mate).or(self.dead.as_ref().map(|d| d.taker)).map(side);
        let [ours, theirs] = [self.style(0), self.style(1)];
        let live = matches!(now, Phase::Play(_)) && self.joy.0 <= 0.0;
        let ahead = ball + self.vel.xz() * if self.owner.is_none() { 0.45 } else { 0.0 };
        let hunt = [0, 1].map(|s| self.nearest(ahead, s).0);
        // Where they press, a second man comes along.
        let help = [0, 1].map(|s| {
            let (first, crowd) = (hunt.at(s), self.style(s).press > 1);
            let near = |i: &usize| (self.at(*i) - ahead).len();
            (s * 11 + 1..s * 11 + 11).filter(|i| crowd && *i != first && !self.busy(*i)).min_by(|a, b| near(a).total_cmp(&near(b)))
        });
        let ways = [self.way(0), self.way(1)];
        let scorer = self.last;
        let taker = self.dead.as_ref().map(|d| (d.taker, d.at, d.centre));
        let wall = self.dead.as_ref().filter(|d| d.free).map(|d| (side(d.taker), d.at));
        let lines = [self.line(0), self.line(1)];
        let minute = if let Phase::Play(m) = now { m } else { 0.0 };
        let angry = self.cards.first().filter(|c| minute >= c.minute as f32 && push.is_none()).map(|c| c.side * 11 + c.shirt);
        let (shown, booked, _) = self.card;
        let all: Vec<V2> = self.men.iter().map(|m| m.pos).collect();
        let foes: Vec<V2> = all.iter().take(REF).copied().collect();
        for i in 0..self.men.len() {
            let s = side(i);
            let way = ways.at(s.min(1));
            let from = all.at(i);
            let st = if s == 0 { ours } else { theirs };
            let mut form = FORM.get(i % 11).copied().unwrap_or_default();
            form.x += match i % 11 {
                5..=8 => st.mids,
                9.. => st.tops,
                _ => 0.0,
            };
            let mut to: V2;
            let (mut pace, mut look): (f32, Option<V2>) = (3.4, None);
            if i > REF {
                // Each keeps level with the last defenders of one half.
                let half = if i == REF + 1 { 1.0 } else { -1.0 };
                let s = usize::from(self.way(0) != half);
                to = v2((lines.at(s) * half).clamp(-PITCH.x, PITCH.x), half * (PITCH.y + 0.9));
                (pace, look) = (6.2, Some(ball));
            } else if i == REF && shown > 0.0 {
                let q = all.at(booked);
                (to, pace, look) = (q + (from - q).norm() * 1.5, 6.4, Some(q));
            } else if i == REF {
                to = v2(ball.x - 5.0, ball.y + if ball.y > 0.0 { -7.0 } else { 7.0 });
                look = Some(ball);
                if !matches!(now, Phase::Play(_)) {
                    to = v2(0.0, -2.0);
                }
            } else if self.men.get(i).is_some_and(|m| m.gone) {
                // One hard look at the referee, then the long way to the side.
                to = if shown > 1.6 && booked == i { from } else { v2(-GATE - 10.0, -PITCH.y - 2.2) };
                (pace, look) = (2.4, Some(if shown > 1.6 { all.at(REF) } else { V2::default() }));
            } else if self.men.get(i).is_some_and(|m| m.down > 0.0) {
                to = from;
            } else if self.men.get(i).is_some_and(|m| m.swap.is_some()) {
                (to, pace) = (v2(-3.0, -PITCH.y - 1.2), 6.0);
            } else if !matches!(now, Phase::Play(_)) {
                // In at the break and off at the end by the way on the left; out again a little before time.
                let ready = matches!(now, Phase::Before(m) if m < 14.0);
                let base = v2(form.x.min(-0.05) * way * PITCH.x * 0.72, form.y * PITCH.y * 0.9);
                to = if ready { base } else { v2(-GATE + (i % 11) as f32 * 1.1 - 5.5, -PITCH.y - 1.6 - s as f32 * 0.8) };
                pace = 1.7;
                look = Some(if ready { V2::default() } else { v2(to.x, 0.0) });
            } else if self.joy.0 > 0.0 {
                let mine = s == self.joy.1;
                if mine && !keeps(i) {
                    let c = v2(way * (PITCH.x - 5.0), (PITCH.y - 5.0) * if ball.y < 0.0 { -1.0 } else { 1.0 });
                    let (sn, cs) = (i as f32 * 1.7).sin_cos();
                    let near = (c - from).len() < 34.0;
                    to = if i == scorer {
                        c
                    } else if near {
                        c + v2(sn, cs) * 1.7
                    } else {
                        from
                    };
                    pace = 5.6;
                    look = Some(c);
                } else {
                    to = v2(form.x.min(-0.05) * way * PITCH.x * 0.72, form.y * PITCH.y * 0.9);
                    pace = 1.6;
                }
            } else if let Some((_, at, _)) = taker.filter(|t| t.0 == i) {
                (to, pace) = (at, 5.2);
                look = Some(V2::default());
            } else if self.owner == Some(i) {
                let near =
                    foes.iter().enumerate().filter(|(j, _)| side(*j) != s).map(|(_, p)| *p).filter(|p| (p.x - from.x) * way > -1.0).min_by(|a, b| (*a - from).len2().total_cmp(&(*b - from).len2()));
                // Wingers go for the byline where crosses are the plan; everybody else cuts in.
                let hug = if st.cross > 0.5 && from.y.abs() > PITCH.y * 0.4 { 1.12 } else { 0.5 };
                let mut d = (v2(way * (PITCH.x - 6.0), (from.y * hug).clamp(-PITCH.y + 3.0, PITCH.y - 3.0)) - from).norm();
                if let Some(p) = near.filter(|p| (*p - from).len() < 6.0) {
                    let off = from - p;
                    let turn = if off.y.abs() < 0.4 { v2(0.0, if form.y < 0.0 { -1.0 } else { 1.0 }) } else { v2(0.0, off.y.signum()) };
                    d = (d + turn * (1.2 - (p - from).len() * 0.18).max(0.0)).norm();
                }
                to = from + d * 6.0;
                pace = if keeps(i) {
                    1.0
                } else if push == Some(s) {
                    5.9
                } else if hug > 1.0 {
                    5.5
                } else {
                    4.4
                };
            } else if keeps(i) {
                let line = -way * (PITCH.x - 1.3);
                let shot = self.shot != Shot::None && (self.vel.x * -way) > 4.0;
                to = v2(line, (ball.y * 0.13).clamp(-2.4, 2.4));
                if shot {
                    let t = ((line - ball.x) / self.vel.x).clamp(0.0, 2.0);
                    let z = (ball.y + self.vel.z * t).clamp(-3.4, 3.4);
                    // A goal beats the keeper by a yard.
                    to = v2(line, if self.shot == Shot::True { z - z.signum() * 1.5 } else { z });
                    pace = 6.4;
                }
                look = Some(ball);
            } else {
                let mine = poss == Some(s);
                let shift = ball.x * 0.52 + if mine { 9.0 } else { st.line - 7.0 } * way;
                let wave = v2((self.held * 0.5 + i as f32 * 1.3).sin() * 1.6, (i as f32 * 2.1 + ball.x * 0.08).sin() * 2.2);
                to = v2(form.x * way * PITCH.x * 0.8 + shift, form.y * PITCH.y * 0.92 * st.width + ball.y * 0.24) + wave;
                let wide = mine && ball.y.abs() > PITCH.y * 0.45 && PITCH.x - ball.x * way < 33.0;
                let far = if ball.y < 0.0 { 1.0 } else { -1.0 };
                match i % 11 {
                    // Two in the middle and one at the far post when the ball is out wide.
                    9 if wide => to = v2(way * (PITCH.x - 6.5), far * -2.5) + wave * 0.7,
                    10 if wide => to = v2(way * (PITCH.x - 9.5), far * 2.5) + wave * 0.7,
                    k @ (5 | 8) if wide && (form.y > 0.0) == (far > 0.0) && k > 0 => to = v2(way * (PITCH.x - 8.0), far * 8.5) + wave * 0.7,
                    7 if wide => to = v2(way * (PITCH.x - 17.0), far * 1.0) + wave,
                    // Counter-attackers leave the forwards up the pitch.
                    9.. if !mine && st.line < -5.0 => to.x += way * 12.0,
                    _ => {}
                }
                to = v2(to.x.clamp(-PITCH.x + 6.0, PITCH.x - 6.0), to.y.clamp(-PITCH.y + 1.5, PITCH.y - 1.5));
                if taker.is_some_and(|t| t.2) {
                    to = v2(form.x.min(-0.05) * way * PITCH.x * 0.72, form.y * PITCH.y * 0.9);
                }
                if mine {
                    // Forwards hang on the shoulder of the last defender, and sometimes a step beyond.
                    to.x = way * (to.x * way).min(lines.at(s) - 0.2 + wave.x * 0.8);
                }
                if let Some((_, at)) = wall.filter(|w| w.0 != s && (to - w.1).len() < 8.5) {
                    to = at + (to - at + v2(-way * 2.0, 0.0)).norm() * 8.5;
                }
                look = Some(ball);
                if angry == Some(i) && taker.is_none() {
                    (to, pace, look) = (ahead, 6.6, None);
                } else if self.mate == Some(i) || live && taker.is_none() && hunt.at(s) == i && !mine {
                    (to, pace, look) = (ahead, 6.3, None);
                } else if live && taker.is_none() && !mine && help.at(s) == Some(i) {
                    (to, pace) = (ahead, 6.1);
                } else if self.mate.is_none() && self.owner.is_none() && hunt.at(s) == i && taker.is_none() {
                    (to, pace) = (ahead, 6.0);
                }
            }
            let Some(m) = self.men.get_mut(i) else { continue };
            m.rest -= dt;
            m.down = (m.down - dt).max(0.0);
            m.anim.fall = damp(m.anim.fall, f32::from(m.down > 0.7), if m.down > 0.7 { 9.0 } else { 4.0 }, dt);
            let raise = i == REF && shown > 0.6 && shown < 2.9 || i > REF && self.flag > 0.0;
            m.anim.raise = damp(m.anim.raise, f32::from(raise), 8.0, dt);
            let d = to - from;
            let far = d.len();
            let brisk = pace + smooth(7.0, 18.0, far) * (6.2 - pace).max(0.0) * f32::from(live);
            let mut want = d.norm() * brisk.min(far * 1.9);
            for p in &all {
                let gap = from - *p;
                let l = gap.len();
                if l > 0.01 && l < 1.0 {
                    want += gap * ((1.0 - l) * 3.0 / l);
                }
            }
            m.vel = m.vel.lerp(want, 1.0 - (-dt * if keeps(i) { 8.0 } else { 4.2 }).exp());
            m.pos += m.vel * dt;
            let v = m.vel.len();
            let face = if v > 2.4 || look.is_none() && v > 0.4 { Some(m.vel) } else { look.map(|l| l - m.pos).filter(|l| l.len() > 0.5) };
            if let Some(f) = face {
                m.yaw = wrap_angle(m.yaw + wrap_angle(yaw_of(f.at(0.0)) - m.yaw) * (1.0 - (-dt * 7.0).exp()));
            }
            let (f, r) = (heading(m.yaw), v3(m.yaw.cos(), 0.0, m.yaw.sin()));
            let v = m.vel.at(0.0);
            m.anim.step(v2(v.dot(r), v.dot(f)), dt);
            let dive = if keeps(i) && self.shot != Shot::None && m.vel.len() > 2.2 { v.dot(r).signum() } else { 0.0 };
            m.anim.lean = damp(m.anim.lean, -dive * 1.05, 7.0, dt);
            m.up = damp(m.up, dive.abs() * 0.28, 7.0, dt);
            let cheer = f32::from(self.joy.0 > 0.0 && s == self.joy.1 && i < REF && v.len() < 3.0);
            let ready = m.swap.filter(|_| m.pos.y < -PITCH.y - 0.4);
            m.anim.joy = damp(m.anim.joy, cheer.max(f32::from(i == scorer && self.joy.0 > 0.0)), 5.0, dt);
            if let Some(on) = ready {
                self.replace(i, on);
            }
        }
    }
}

/// Meshes that every ground shares, made on the first visit.
struct Kit {
    ball: Shared,
    fans: [Shared; 2],
    digits: Vec<Shared>,
    dash: Shared,
    codes: Vec<Shared>,
    numbers: Vec<Shared>,
    card: Shared,
    flag: Shared,
    mike: Shared,
    shutter: Shared,
}
#[derive(Default)]
pub struct Arena {
    stages: Vec<Rc<Stage>>,
    kit: Option<Kit>,
    /// The ground close by, in its own frame.
    pub near: Option<(usize, Xf)>,
    pub live: Option<Live>,
    /// Matches of the day that were watched for a while and may be returned to.
    bench: Vec<Live>,
    crowd: Option<Crowd>,
    /// A ball left on the empty pitch: where, how fast, and how long since it went in.
    loose: Option<(V3, V3, f32)>,
    /// Where he last stood outside the walls, and off the grass.
    kerb: V3,
    step: V3,
    pub lift: f32,
    /// What the commentator is saying, for how long yet, and how much it matters.
    pub call: (String, f32, u32),
    /// What follows the shout once it is over.
    then: Option<String>,
    /// Whoever sells the tickets, the way they face, and seconds before they greet him again.
    clerk: Option<(Anim, f32)>,
    greet: f32,
}
impl Arena {
    pub fn microphone(&self) -> Option<Shared> {
        self.kit.as_ref().map(|k| k.mike.clone())
    }
}
pub const CLERK_NAMES: [&str; 2] = ["Biletçi", "Ticket clerk"];
pub fn clerk_name() -> &'static str {
    tr(CLERK_NAMES[0], CLERK_NAMES[1])
}
/// What the clerk says: ticket in order, no match today, ticket sold, shirt sold.
pub const CLERK_LINES: [[&str; 2]; 4] = [
    ["Biletiniz tamam. Kapılar iki yanımda, iyi seyirler.", "Your ticket's fine. The gates are on either side of me, enjoy it."],
    ["Hoş geldiniz. Bugün maç yok ama forma satıyoruz.", "Welcome. No match today, but we have shirts."],
    ["Buyurun biletiniz. İstediğiniz yere geçebilirsiniz.", "Here's your ticket. Stand wherever you like."],
    ["Güle güle giyin, yakıştı.", "Wear it well, it suits you."],
];
/// The greeting on a match day.
pub fn match_day(club: usize, late: bool) -> [String; 2] {
    let name = CLUBS.get(club).map_or("", |c| c.name);
    let (a, b) = if late { ("20.00", "eight") } else { ("17.00", "five") };
    [format!("Hoş geldiniz. Bugün {name} evinde oynuyor, maç saat {a}'de."), format!("Welcome. {name} are at home today, kick-off at {b}.")]
}

impl Game {
    /// The match day whose crowd is on the stands now.
    pub fn gates_open(&self) -> Option<(u32, Phase)> {
        let n = on_day(self.day)?;
        let t = phase(n, self.day, self.hour);
        match t {
            Phase::Before(m) if m > DOORS[0] => None,
            Phase::Over(m) if m > DOORS[1] => None,
            _ => Some((n, t)),
        }
    }
    pub fn at_match(&self) -> bool {
        self.room.is_none() && self.arena.near.is_some_and(|(k, f)| self.arena.live.as_ref().is_some_and(|l| l.ground == k) && arena::out(f.inv_point(self.me.pos).xz()) < WALL)
    }
    /// Minutes since today's kick-off, while there is anything to see.
    pub fn match_minute(&self) -> Option<f32> {
        self.gates_open().map(|o| (self.hour - kickoff(o.0)) * 60.0)
    }
    pub fn run_arena(&mut self, input: &Input, set: &Settings, dt: f32) {
        let w = self.world.clone();
        let here = self.me.pos;
        let near =
            arena::all(&w).enumerate().map(|(k, p)| (k, arena::frame(&w, p))).filter(|x| (x.1.t - here).xz().len() < 1500.0).min_by(|a, b| (a.1.t - here).len2().total_cmp(&(b.1.t - here).len2()));
        let far = near.map_or(f32::MAX, |x| (x.1.t - here).xz().len());
        self.arena.near = near.filter(|_| far < 330.0);
        // On television a match goes on without him.
        let cast = self.telly.cast.filter(|_| self.room.is_some()).and_then(|k| arena::all(&w).nth(k).map(|p| (k, arena::frame(&w, p))));
        let Some((k, f)) = cast.or(self.arena.near) else {
            (self.arena.crowd, self.arena.loose) = (None, None);
            return;
        };
        if self.arena.kit.is_none() {
            let up = |m: Mesh| Rc::new(m.upload());
            let lit = [255, 214, 122, 40];
            self.arena.kit = Some(Kit {
                ball: up(arena::ball()),
                fans: [false, true].map(|far| up(arena::fan(far))),
                digits: (0..10).map(|d| up(sign(&d.to_string(), 1.5, lit))).collect(),
                dash: up(sign("-", 1.5, lit)),
                codes: CLUBS.iter().map(|c| up(sign(c.code, 0.95, [236, 236, 228, 40]))).collect(),
                numbers: (1..=league::SQUAD).map(|n| up(badge(&n.to_string(), self.bodies.get(KIT), false))).collect(),
                card: up(arena::card()),
                flag: up(arena::flag()),
                mike: up(crate::onair::microphone()),
                shutter: up(arena::shutter()),
            });
        }
        let open = self.gates_open();
        match open {
            Some((n, _)) => {
                self.arena.loose = None;
                let goal = self.match_minute().unwrap_or(0.0);
                if self.arena.live.as_ref().is_none_or(|l| l.n != n || l.ground != k || goal < l.clock - 1.0) {
                    let a = &mut self.arena;
                    a.bench.extend(a.live.take());
                    a.bench.retain(|l| l.n == n && goal > l.clock - 1.0);
                    let kept = a.bench.iter().position(|l| l.ground == k).map(|i| a.bench.swap_remove(i));
                    a.live = Some(kept.unwrap_or_else(|| Live::new(n, k)));
                    a.crowd = None;
                }
                if self.arena.crowd.is_none() {
                    let teams = fixture(n, k);
                    let fame = 0.36 + 0.3 * unit(hash2(n as i32, k as i32, 12)) - self.weather.rain * 0.1;
                    self.arena.crowd = Some(arena::crowd(f, hash2(n as i32, k as i32, 13), teams, fame * self.crowd.clamp(0.3, 1.0)));
                }
            }
            None => {
                (self.arena.live, self.arena.crowd) = (None, None);
                self.arena.bench.clear();
            }
        }
        if cast.is_none() {
            self.visit(k, f, input, set, dt);
        }
        self.arena.call.1 = (self.arena.call.1 - dt).max(0.0);
        if self.arena.call.1 <= 0.0
            && let Some(text) = self.arena.then.take()
        {
            self.arena.call = (text, 4.2, 3);
        }
        let goal = self.match_minute().unwrap_or(0.0);
        let heard = self.arena.live.as_mut().map(|l| l.follow(goal, dt)).unwrap_or_default();
        self.hear(heard, f, cast.is_some());
        if open.is_none() && cast.is_none() && arena::out(f.inv_point(self.me.pos).xz()) < WALL + 4.0 {
            self.kickabout(f, input.pressed(set, Act::Use), &config::key_name(set.key(Act::Use)), dt);
        }
    }
    /// Gates, tickets and the booth, for somebody who is there himself.
    fn visit(&mut self, k: usize, f: Xf, input: &Input, set: &Settings, dt: f32) {
        let here = self.me.pos;
        let open = self.gates_open();
        let local = f.inv_point(here);
        let off = arena::out(local.xz());
        let ticket = open.is_some_and(|o| self.fan.ticket == o.0 + 1);
        let bound = self.riding.is_none() && self.room.is_none();
        if off > WALL + 1.0 {
            self.arena.kerb = here;
        } else if open.is_some() && !ticket && bound && off < WALL + 0.6 {
            if (self.arena.kerb - here).xz().len() > 6.0 {
                let q = f.point(BOOTH - v3(0.0, 0.0, 1.2)).xz();
                self.arena.kerb = q.at(self.world.ground(q).0);
            }
            self.me.pos = self.arena.kerb;
            self.me.vel = V3::default();
        }
        let gate = [v2(-GATE, -47.5), v2(GATE, -47.5), v2(64.0, 0.0), v2(-64.0, 0.0)].iter().any(|g| (*g - local.xz()).len() < 3.4);
        if open.is_some() && !ticket && bound && gate {
            self.prompt = Some(tr("Maç günü biletsiz girilmez. Gişe iki kapının arasında.", "No entry without a ticket on a match day. The booth is between the two gates.").into());
        }
        if off > RAIL + 0.3 {
            self.arena.step = self.me.pos;
        } else if open.is_some() && ticket && bound {
            if (self.arena.step - here).xz().len() > 6.0 {
                let q = f.point(v3(GATE, 0.0, -PITCH.y - 5.2)).xz();
                self.arena.step = q.at(self.world.ground(q).0);
            }
            self.me.pos = self.arena.step;
            self.me.vel = V3::default();
        }
        if off < WALL && open.is_some() && self.me.weapon > 0 && bound {
            self.draw_weapon(0);
            self.note(tr("Tribünde silah taşınmaz.", "No weapons in the stands."));
        }
        self.attend(k, local, dt);
        if bound && self.prompt.is_none() && (local - BOOTH).xz().len() < 2.0 {
            self.at_booth(k, open, ticket, input.pressed(set, Act::Use), &config::key_name(set.key(Act::Use)));
        }
    }
    /// Somebody sits behind the counter by day, and until the end whenever a match is on.
    fn staffed(&self) -> bool {
        (9.0..19.0).contains(&self.hour) || self.gates_open().is_some_and(|o| !matches!(o.1, Phase::Over(_)))
    }
    fn attend(&mut self, k: usize, local: V3, dt: f32) {
        self.arena.greet = (self.arena.greet - dt).max(0.0);
        let d = local - CLERK;
        if !self.staffed() || d.xz().len() > 40.0 {
            self.arena.clerk = None;
            return;
        }
        let near = d.xz().len() < 4.0;
        let lips = self.lips_of(clerk_name());
        let (a, yaw) = self.arena.clerk.get_or_insert_with(|| (Anim::new(clerk_seed(k)), 0.0));
        a.step(V2::default(), dt);
        a.face.say = lips;
        a.face.mood = if near { crate::face::GLAD.map(|m| m * 0.4) } else { crate::face::CALM };
        // Turned to whoever stands at the counter, otherwise to the forecourt.
        let to = if near { yaw_of(d.xz().at(0.0)).clamp(-0.7, 0.7) } else { 0.25 * (self.age * 0.13).sin() };
        *yaw = damp(*yaw, to, 4.0, dt);
        if near && self.arena.greet <= 0.0 && self.line.is_none() && self.script.is_none() && self.riding.is_none() {
            self.arena.greet = 45.0;
            let today = on_day(self.day).map(|n| (n, fixture(n, k)));
            let text = match (self.gates_open(), today) {
                (Some((n, t)), _) if self.fan.ticket == n + 1 && !matches!(t, Phase::Over(_)) => CLERK_LINES[0].map(String::from),
                (_, Some((n, (home, _)))) if self.hour < kickoff(n) + 1.8 => match_day(home, kickoff(n) > 18.0),
                _ => CLERK_LINES[1].map(String::from),
            };
            self.speak_line(clerk_name().into(), text);
        }
    }
    /// What reaches the ear: from the pitch, or out of the television with somebody talking over it.
    fn hear(&mut self, heard: Vec<Heard>, f: Xf, cast: bool) {
        let set = self.fixture_frame(crate::interior::Fit::Tv).map(|t| t.t);
        let small = if cast { 0.3 * self.telly.speaker()[1] } else { 1.0 };
        let off = arena::out(f.inv_point(self.me.pos).xz());
        let ear = |p: V2| set.filter(|_| cast).unwrap_or_else(|| f.point(p.at(0.4)));
        let home = self.arena.live.as_ref().map(|l| fixture(l.n, l.ground));
        for h in heard {
            match h {
                Heard::Kick(p, g) => audio::vary(Snd::Kick, ear(p), g * 0.9 * small, 1.25 - g * 0.35),
                Heard::Whistle(k) => audio::vary(if k == 0 { Snd::Whistle } else { Snd::Whistles }, ear(V2::default()), 1.6 * small, if k == 1 { 1.04 } else { 1.0 }),
                Heard::Say(t, s, shirt) if cast => self.speak(t, s, shirt),
                Heard::Say(..) => {}
                Heard::Sigh => audio::play(Snd::Gasp, ear(V2::default()) + UP * 2.6, 1.4 * small),
                Heard::Cheer(s) => {
                    audio::play(Snd::Cheer, ear(V2::default()) + UP * 2.6, small * if s == 0 { 2.6 } else { 1.5 });
                    if let Some((l, (a, b))) = self.arena.live.as_ref().zip(home).filter(|_| cast || off < WALL + 30.0) {
                        let club = if s == 0 { a } else { b };
                        if let Some(g) = l.next.checked_sub(1).and_then(|k| l.list.get(k)) {
                            let text = format!("{} {}' {}  {} – {}", tr("Gol!", "Goal!"), g.minute, player(club, g.shirt), l.shown[0], l.shown[1]);
                            let (shirt, headed) = (g.shirt, l.headed);
                            if cast {
                                self.speak(if headed { Talk::Head } else { Talk::Goal }, s, shirt);
                                let shout = tr(SHOUT[0], SHOUT[1]);
                                let take = crate::voice::find(crate::onair::HOST, shout);
                                let now = (shout.into(), take.as_ref().map_or(1.8, |t| t.secs() + 0.2), 3);
                                self.arena.then = Some(std::mem::replace(&mut self.arena.call, now).0);
                                if let Some(t) = take {
                                    audio::voice_at(t.pcm, ear(V2::default()), 1.5 * self.telly.speaker()[1]);
                                }
                            } else {
                                self.note(text);
                            }
                        }
                    }
                }
            }
        }
    }
    fn speak(&mut self, t: Talk, s: usize, shirt: usize) {
        let Some(l) = &mut self.arena.live else { return };
        let (_, left, weight) = &self.arena.call;
        if (*left > 0.6 && t.weight() <= *weight || self.arena.then.is_some()) && t.weight() < 3 {
            return;
        }
        l.quiet = 0.0;
        self.arena.then = None;
        let (home, away) = fixture(l.n, l.ground);
        let text = words(t, if s == 0 { home } else { away }, shirt, l.r.u32());
        self.arena.call = (text, 4.2, t.weight());
    }
    fn at_booth(&mut self, ground: usize, open: Option<(u32, Phase)>, ticket: bool, hit: bool, key: &str) {
        if !self.staffed() {
            self.prompt = Some(tr("Gişe kapalı. Her gün 09.00 ile 19.00 arası, maç günleri maç boyunca açık.", "The booth is closed. Open from 9 to 19, and throughout every match.").into());
            return;
        }
        if let Some((n, _)) = open.filter(|o| !ticket && !matches!(o.1, Phase::Over(_))) {
            let heads = if self.mate.with { 2 } else { 1 };
            let price = ENTRY * heads;
            self.prompt = Some(format!("{key}  {} ₺{price}", if heads == 2 { tr("İki bilet al", "Buy two tickets") } else { tr("Bilet al", "Buy a ticket") }));
            if hit {
                if self.me.money < price {
                    return self.note(tr("Paran yetmiyor.", "You can't afford it."));
                }
                self.cell.why = Some(["Maç bileti".into(), "Match ticket".into()]);
                self.earn(-price);
                self.fan.ticket = n + 1;
                audio::ui(Snd::Cash);
                self.speak_line(clerk_name().into(), CLERK_LINES[2].map(String::from));
                self.arena.greet = 60.0;
            }
            return;
        }
        let Some(club) = [ground * 2, ground * 2 + 1].into_iter().find(|c| !self.me.closet.owned.at(SHIRTS + c)) else {
            self.prompt = on_day(self.day).filter(|_| open.is_none()).map_or_else(
                || Some(tr("Bilet maç günleri satılır.", "Tickets are sold on match days.").into()),
                |n| Some(format!("{} {}.00", tr("Bugün maç var, saat", "There is a match today at"), kickoff(n) as u32)),
            );
            return;
        };
        let name = CLUBS.get(club).map_or("", |c| c.name);
        self.prompt = Some(format!("{key}  {name} {} ₺{SHIRT_PRICE}", tr("forması al", "shirt")));
        if hit {
            if self.me.money < SHIRT_PRICE {
                return self.note(tr("Paran yetmiyor.", "You can't afford it."));
            }
            self.cell.why = Some(["Takım forması".into(), "Club shirt".into()]);
            self.earn(-SHIRT_PRICE);
            put(&mut self.me.closet.owned, SHIRTS + club, true);
            self.me.closet.put_on(SHIRTS + club);
            audio::ui(Snd::Cash);
            self.speak_line(clerk_name().into(), CLERK_LINES[3].map(String::from));
        }
    }
    /// The ball somebody left on the centre spot.
    fn kickabout(&mut self, f: Xf, hit: bool, key: &str, dt: f32) {
        let spot = v3(PITCH.x - 12.0, 0.11, 0.0);
        let (mut at, mut vel, mut since) = self.arena.loose.unwrap_or((spot, V3::default(), 0.0));
        let me = f.inv_point(self.me.pos);
        let go = f.inv_dir(self.me.vel);
        let free = self.riding.is_none() && self.room.is_none() && me.y.abs() < 0.8;
        let gap = (at - me).xz();
        if free && gap.len() < 1.35 && at.y < 0.8 && self.prompt.is_none() {
            self.prompt = Some(format!("{key}  {}", tr("Şut çek", "Shoot")));
            if hit {
                let d = f.inv_dir(heading(self.me.look.x));
                vel = (d.xz().norm() * 21.0).at(3.4 + self.me.look.y.clamp(-0.3, 0.5) * 9.0);
                self.me.anim.kick = 1.0;
                self.me.yaw = self.me.look.x;
                audio::play(Snd::Kick, f.point(at), 0.8);
            }
        }
        if free && gap.len() < 0.42 && at.y < 0.6 && vel.xz().len() < go.xz().len() + 0.5 && go.xz().len() > 0.4 {
            // Walking into it nudges it on.
            let d = (go.xz().norm() + gap.norm() * 0.5).norm();
            vel = (d * (go.xz().len() * 1.25 + 0.8)).at(0.3);
            audio::vary(Snd::Kick, f.point(at), 0.25, 1.2);
        }
        let before = at;
        vel.y -= 9.8 * dt;
        at += vel * dt;
        if at.y < 0.11 {
            at.y = 0.11;
            vel = v3(vel.x, if vel.y < -1.0 { -vel.y * 0.55 } else { 0.0 }, vel.z) * (1.0 - dt * 0.8);
        }
        if since <= 0.0 && before.x.abs() < PITCH.x && at.x.abs() >= PITCH.x && at.z.abs() < POST && at.y < BAR {
            since = 3.0;
            self.fan.nets += 1;
            self.note(format!("{} {}", tr("Ağlarda! Toplam:", "In the net! Total:"), self.fan.nets));
        }
        if since > 0.0 {
            since -= dt;
            at.x = at.x.clamp(-PITCH.x - 1.5, PITCH.x + 1.5);
            at.z = at.z.clamp(-POST, POST);
            vel = vel * (1.0 - 5.0 * dt).max(0.0);
            if since <= 0.0 {
                (at, vel) = (v3(spot.x * before.x.signum(), 0.11, 0.0), V3::default());
            }
        } else if arena::out(at.xz()) > RAIL - 0.15 {
            // Off the boards and back.
            let q = v2(at.x, at.z);
            let n = v2((q.x.abs() - 43.5).max(0.0) * q.x.signum(), (q.y.abs() - 26.5).max(0.0) * q.y.signum()).norm().at(0.0);
            if vel.dot(n) > 0.0 {
                vel -= n * (vel.dot(n) * 1.5);
            }
            at -= n * (arena::out(q) - RAIL + 0.15);
        }
        self.arena.loose = Some((at, vel, since));
    }
    /// How much higher the eye behind him rides in the stands, and the lowest it may be at a point.
    pub fn over_seats(&self, p: V3) -> Option<f32> {
        let (_, f) = self.arena.near?;
        let q = f.inv_point(p);
        arena::row(arena::out(q.xz())).filter(|h| q.y > h - 2.5).map(|h| f.t.y + h + 1.1)
    }
    /// Murmur of the crowd as heard from here.
    pub fn crowd_noise(&self) -> f32 {
        let Some(l) = &self.arena.live else { return 0.0 };
        if self.telly.cast == Some(l.ground) && self.room.is_some() {
            return (l.noise[0] * 0.75 + l.noise[1] * 0.25) * self.telly.speaker()[1];
        }
        let Some((_, f)) = self.arena.near.filter(|n| n.0 == l.ground) else { return 0.0 };
        let off = (arena::out(f.inv_point(self.cam.t).xz()) - WALL).max(0.0);
        (l.noise[0] * 0.75 + l.noise[1] * 0.25) * 0.7 / (1.0 + off * 0.03)
    }
    pub fn draw_arena(&mut self, s: &mut Scene, lamps: &mut Vec<Lamp>) {
        let eye = self.cam.t;
        let w = self.world.clone();
        let night = s.env.night;
        let plain = |mesh: &Shared, xf: Xf, shadow: bool, glow: f32| Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow, emissive: glow };
        for (k, p) in arena::all(&w).enumerate() {
            let c = w.node(crate::world::ni(p.node.0, p.node.1));
            let d = (c - eye.xz()).len();
            if d > 3200.0 {
                continue;
            }
            let stage = match self.arena.stages.iter().find(|x| x.place == k) {
                Some(x) => x.clone(),
                None => {
                    let x = Rc::new(Stage::new(k));
                    self.arena.stages.push(x.clone());
                    x
                }
            };
            let f = arena::frame(&w, p);
            let gap = arena::out(f.inv_point(eye).xz()) - WALL;
            if gap > 170.0 {
                // Coarse ground is drawn a little high from afar.
                s.objects.push(plain(&stage.far, Xf { t: f.t + UP * smooth(300.0, 1200.0, gap), ..f }, false, 0.0));
                continue;
            }
            s.objects.push(plain(&stage.near, f, true, 0.0));
            for (m, _) in &stage.seats {
                s.objects.push(plain(m, f, false, 0.0));
            }
            let lit = night > 0.15 && self.arena.near.is_some_and(|n| n.0 == k) && self.arena.live.as_ref().is_some_and(|l| l.ground == k);
            if lit {
                s.objects.push(plain(&stage.glow, f, false, 1.6));
                if gap < 0.0 {
                    // Inside the walls the floodlights drown out every street lamp.
                    lamps.clear();
                }
                for m in arena::MASTS {
                    lamps.push(Lamp { pos: f.point((m * 0.94).at(28.0)), color: v3(1.12, 1.14, 1.2) * night, range: 138.0, spot: None });
                }
            }
        }
        let (Some((place, f)), Some(kit)) = (self.arena.near, &self.arena.kit) else { return };
        self.draw_booth(s, lamps, place, f);
        let ball = |at: V3, vel: V3| Object { xf: f.then(Xf { t: at, ..Xf::axis(UP.cross(vel).norm(), (at.x + at.z) * 6.0) }), ..plain(&kit.ball, f, true, 0.0) };
        if let Some((at, vel, _)) = self.arena.loose {
            s.objects.push(ball(at, vel));
        }
        let Some(l) = self.arena.live.as_ref().filter(|l| l.ground == place) else { return };
        s.objects.push(ball(l.ball, l.vel));
        let ahead = -self.cam.z;
        if let Some(b) = self.bodies.get(KIT) {
            for (i, m) in l.men.iter().enumerate() {
                let at = f.point(m.pos.at(m.up));
                let d = (at - eye).len();
                if d > 190.0 || (at - eye).dot(ahead) < -1.5 {
                    continue;
                }
                let pose = b.pose(&m.anim);
                let xf = Xf::yaw(yaw_of(f.dir(heading(m.yaw))), at);
                if i > REF || i == REF && l.card.0 > 0.0 {
                    let tint = if i > REF {
                        [1.0; 4]
                    } else if l.card.2 {
                        [0.86, 0.1, 0.08, 1.0]
                    } else {
                        [0.95, 0.8, 0.1, 1.0]
                    };
                    let held = xf.then(pose.hand);
                    let held = Xf { t: held.t, ..xf.then(Xf::axis(v3(1.0, 0.0, 0.0), (1.0 - m.anim.raise) * -2.3)) };
                    if i > REF || m.anim.raise > 0.3 {
                        s.objects.push(Object { tint, ..plain(if i > REF { &kit.flag } else { &kit.card }, held, false, 0.0) });
                    }
                }
                if i < REF
                    && d < 46.0
                    && let Some(n) = kit.numbers.get(m.shirt)
                {
                    s.objects.push(Object { tint: m.palette.at(9).map(|c| c + 0.02), ..plain(n, xf.then(pose.chest), false, 0.0) });
                }
                s.skins.push(b.skin(xf, pose.bones, m.palette, d * 1.35));
            }
        }
        if let Some(c) = &self.arena.crowd {
            let [near, far] = &kit.fans;
            for (k, b) in c.blocks.iter().enumerate() {
                let d = (b.mid - eye).len();
                let glee = (l.noise.at(usize::from(b.away)) - 0.75).max(0.0);
                let hop = ((self.age * 7.4 + k as f32 * 1.9).sin().abs() * 0.34) * glee.min(1.0);
                let half = c.span * 0.5;
                let mesh = if d < 17.0 { near } else { far }.clone();
                s.trees.push((Trees { mesh, low: far.clone(), buffer: b.buffer.clone(), first: 0, count: b.count, span: c.span }, b.mid + UP * hop - v3(half, 0.0, half), false));
            }
        }
        // Letters on the scoreboard, which looks back along the pitch.
        let face = f.then(Xf { x: v3(0.0, 0.0, 1.0), y: UP, z: v3(-1.0, 0.0, 0.0), t: v3(43.5 + WALL + 0.83, 0.0, 0.0) });
        let mut put_up = |m: Option<&Shared>, x: f32, y: f32| {
            if let Some(m) = m {
                s.objects.push(plain(m, face.then(Xf::at(v3(x, y, 0.0))), false, 0.9));
            }
        };
        let (a, b) = fixture(l.n, l.ground);
        put_up(kit.codes.get(a), -4.2, 12.3);
        put_up(kit.codes.get(b), 4.2, 12.3);
        put_up(Some(&kit.dash), 0.0, 11.5);
        put_up(kit.digits.get(l.shown[0] as usize % 10), -4.2, 10.1);
        put_up(kit.digits.get(l.shown[1] as usize % 10), 4.2, 10.1);
        let minute = match self.gates_open().map(|o| o.1) {
            Some(Phase::Play(m)) => m as u32 + 1,
            Some(Phase::Break) => 45,
            Some(Phase::Over(_)) => 90,
            _ => 0,
        };
        put_up(kit.digits.get(minute as usize / 10), -0.62, 9.0);
        put_up(kit.digits.get(minute as usize % 10), 0.62, 9.0);
    }
    fn draw_booth(&self, s: &mut Scene, lamps: &mut Vec<Lamp>, place: usize, f: Xf) {
        let d = (f.point(CLERK) - self.cam.t).len();
        let Some(kit) = self.arena.kit.as_ref().filter(|_| d < 60.0) else { return };
        let Some((a, yaw)) = &self.arena.clerk else {
            s.objects.push(Object { mesh: kit.shutter.clone(), xf: f, tint: [1.0; 4], shadow: false, emissive: 0.0 });
            return;
        };
        let seed = clerk_seed(place);
        let Some(b) = self.bodies.get([7, 2, 9].at(place)) else { return };
        let mut palette = people::palette(Dress::Civil, seed);
        put(&mut palette, 0, [0.8, 0.63, 0.53, 0.26]);
        put(&mut palette, 4, [[0.2, 0.14, 0.1, 0.1], [0.12, 0.1, 0.09, 0.1], [0.3, 0.2, 0.13, 0.1]].at(place));
        // A shirt in the colour of the house.
        let c = CLUBS.get(place * 2).map_or(0, |c| c.shirt);
        put(&mut palette, 1, [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 0.16]);
        s.skins.push(b.skin(f.then(Xf::yaw(*yaw, CLERK)), b.pose(a).bones, palette, d));
        if d < 40.0 {
            lamps.push(Lamp { pos: f.point(v3(0.0, 2.85, -49.7)), color: v3(1.0, 0.9, 0.72) * lerp(0.55, 1.2, s.env.night), range: 5.5, spot: None });
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_arena(&mut self, k: usize, x: f32, z: f32, minute: f32) {
        let w = self.world.clone();
        let Some(p) = arena::all(&w).nth(k) else { return println!("  no ground") };
        let f = arena::frame(&w, p);
        if minute > -500.0 {
            let n = on_day(self.day).unwrap_or_else(|| league::current(self.day, self.hour));
            self.day = league::day_of(n);
            self.hour = kickoff(n) + (minute + if minute > 45.0 { 15.0 } else { 0.0 }) / 60.0;
            self.fan.ticket = n + 1;
            let (a, b) = fixture(n, k);
            println!("  {} {} v {}: {:?}", p.name, CLUBS.get(a).map_or("", |c| c.code), CLUBS.get(b).map_or("", |c| c.code), goals(n, k));
            println!("  {:?} {:?}", league::cards(n, k), league::changes(n, k));
        }
        let q = f.point(v3(x, 0.0, z)).xz();
        let up = crate::arena::out(v2(x, z)) - 9.8;
        self.me.pos = q.at(self.world.ground(q).0 + if up > 0.0 && up < 10.6 { 0.5 + (up / 0.8).floor() * 0.4 } else { 0.0 });
        self.me.look = v2(yaw_of((f.t.xz() - q).at(0.0)), -0.12);
        self.me.yaw = self.me.look.x;
        (self.riding, self.room, self.arena.step, self.arena.kerb) = (None, None, self.me.pos, self.me.pos);
    }
    /// Where a man stands and faces, once a card (22, the referee) or a flag (23, 24) is up.
    #[cfg(feature = "probe")]
    pub fn probe_man(&self, i: usize) -> Option<(V3, f32)> {
        let (f, l) = self.arena.near.map(|n| n.1).zip(self.arena.live.as_ref())?;
        let m = l.men.get(i)?;
        (m.anim.raise > 0.95).then(|| (f.point(m.pos.at(0.0)), yaw_of(f.dir(heading(m.yaw)))))
    }
    /// Winds the watched match on to just before its next goal.
    #[cfg(feature = "probe")]
    pub fn probe_goal(&mut self) {
        let Some((n, m)) = self.arena.live.as_ref().and_then(|l| l.list.get(l.next).map(|g| (l.n, g.minute as f32))) else { return println!("  no goal to come") };
        self.hour = kickoff(n) + (m - 3.0 + if m > 45.0 { 15.0 } else { 0.0 }) / 60.0;
        println!("  goal due in minute {m}");
    }
    #[cfg(feature = "probe")]
    pub fn probe_score(&self) {
        if let Some(l) = &self.arena.live {
            println!("  cards {:?} changes {:?} says {:?}", l.cards, l.changes, self.arena.call);
            println!("  {:?} {:?} next {} owner {:?} ball {:.1} {:.1} {:.1}", self.gates_open(), l.shown, l.next, l.owner, l.ball.x, l.ball.y, l.ball.z);
        }
        let n = self.arena.crowd.as_ref().map_or(0, |c| c.blocks.iter().map(|b| b.count).sum::<u32>());
        println!("  loose {:?}, in the net {}", self.arena.loose, self.fan.nets);
        println!("  {n} in the stands, {} notes, money {}, ticket {}", self.notes.len(), self.me.money, self.fan.ticket);
    }
}

/// Score and minute in the corner, for whoever is at the ground.
pub fn plate(u: &mut Ui, g: &Game) {
    let Some(l) = g.arena.live.as_ref().filter(|_| g.at_match()) else { return };
    let (a, b) = fixture(l.n, l.ground);
    let (Some(p), Some(q)) = (CLUBS.get(a), CLUBS.get(b)) else { return };
    let (x, y) = (u.w * 0.5 - 107.0, if g.script.is_some() || g.job.is_some() { 64.0 } else { 22.0 });
    u.rect(x, y, 214.0, 40.0, fade(PAPER, 0.95));
    crest(u, [x + 10.0, y + 11.0], 18.0, a);
    u.text(Font::Label, x + 34.0, y + 9.0, p.code, INK);
    u.mid(Font::Head, x + 107.0, y + 4.0, &format!("{} – {}", l.shown[0], l.shown[1]), INK);
    u.text(Font::Label, x + 180.0 - u.measure(Font::Label, q.code), y + 9.0, q.code, INK);
    crest(u, [x + 186.0, y + 11.0], 18.0, b);
    if let Some((_, t)) = g.gates_open() {
        let s = if matches!(t, Phase::Before(_)) { tr("Başlamak üzere", "About to start").to_string() } else { clock(t) };
        let w = u.measure(Font::Small, &s);
        u.rect(x + 97.0 - w * 0.5, y + 40.0, w + 20.0, 24.0, INK);
        u.mid(Font::Small, x + 107.0, y + 43.0, &s, PAPER);
    }
    if let Some(span) = tally::due(l.phase()) {
        // Below the place where messages from the phone come in.
        tally::print(u, [u.w - tally::WIDE - 28.0, 196.0], l.clubs(), l.shown, &l.sheet, span);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Plays whole matches and checks that what is seen on the grass is what the paper prints.
    #[test]
    fn the_match_ends_as_the_league_says() {
        let mut unseen = 0;
        for (n, ground) in (0..40).flat_map(|n| (0..3).map(move |g| (n, g))) {
            let dt = 1.0 / 60.0;
            let mut l = Live::new(n, ground);
            let at = |t: f32| phase(n, league::day_of(n), kickoff(n) + (t / PER_MINUTE - 5.0) / 60.0);
            let (mut nets, mut kicks, mut moved) = (0, 0, 0.0f32);
            let (mut own, mut heads, mut said) = (0, 0, std::collections::HashMap::<String, u32>::new());
            for i in 0..(116.0 * PER_MINUTE / dt) as u32 {
                let from = l.ball;
                for h in l.step(at(i as f32 * dt), dt) {
                    if let Heard::Cheer(_) = h {
                        nets += 1;
                        heads += u32::from(l.headed);
                        own += u32::from(l.list.get(l.next - 1).is_some_and(|g| g.side * 11 + g.shirt == l.last));
                    }
                    if let Heard::Say(t, ..) = h {
                        *said.entry(format!("{t:?}").split('(').next().unwrap_or_default().into()).or_default() += 1;
                    }
                    kicks += u32::from(matches!(h, Heard::Kick(..)));
                }
                moved += (l.ball - from).len().min(1.0);
                assert!(l.men.iter().all(|m| m.pos.x.abs() < 57.0 && m.pos.y.abs() < 40.0), "somebody left the ground");
                assert!(l.ball.x.is_finite() && l.ball.xz().len() < 90.0, "ball lost at {:?}", l.ball);
            }
            let want = league::score(n, ground, Phase::Over(0.0));
            println!("{n}/{ground}: {want:?}, {nets} seen, {own} by the right man, {heads} headed, {kicks} kicks, ball ran {moved:.0} m {said:?}");
            assert!(l.cards.is_empty() && l.changes.is_empty(), "{:?} {:?}", l.cards, l.changes);
            assert_eq!(l.men.iter().filter(|m| m.gone).count(), league::cards(n, ground).iter().filter(|c| c.red).count());
            assert_eq!(l.shown, want);
            unseen += want[0] + want[1] - nets;
            assert!(kicks > 45 && moved > 700.0, "a dull match");
            let t = tally::sum(&l.sheet, tally::Span::Whole);
            println!("    {t:?}");
            for s in 0..2 {
                let (t, g) = (t.at(s), want.at(s));
                assert!(t.on >= g && t.shots >= t.on && t.passes >= t.good && t.crosses >= t.met && t.passes >= t.crosses, "figures that cannot be: {t:?}");
                assert_eq!(t.on - g, tally::sum(&l.sheet, tally::Span::Whole).at(1 - s).saves, "every shot on target goes in or is saved");
                let c = league::cards(n, ground);
                assert_eq!([t.yellow, t.red], [false, true].map(|r| c.iter().filter(|c| c.side == s && c.red == r).count() as u32));
            }
        }
        assert_eq!(unseen, 0, "goals were counted without being seen");
    }
    /// Clubs are told apart by how they play, not only by their shirts.
    #[test]
    fn every_club_has_its_own_game() {
        let mut all = [Tally::default(); 6];
        for (n, ground) in (0..20).flat_map(|n| (0..3).map(move |g| (n, g))) {
            let mut l = Live::new(n, ground);
            while l.clock < 106.0 {
                l.follow(106.0, 0.0);
            }
            assert_eq!(l.shown, league::score(n, ground, Phase::Over(0.0)));
            let t = tally::sum(&l.sheet, tally::Span::Whole);
            let whole = t[0].ball + t[1].ball;
            for (s, c) in l.clubs().into_iter().enumerate() {
                let Some(a) = all.get_mut(c) else { continue };
                let t = t.at(s);
                a.ball += t.ball / whole;
                (a.shots, a.passes, a.good, a.crosses, a.met, a.corners) = (a.shots + t.shots, a.passes + t.passes, a.good + t.good, a.crosses + t.crosses, a.met + t.met, a.corners + t.corners);
                (a.wins, a.fouls, a.offsides) = (a.wins + t.wins, a.fouls + t.fouls, a.offsides + t.offsides);
            }
        }
        for (c, t) in all.iter().enumerate() {
            println!("seen, {}: {t:?}", CLUBS.get(c).map_or("", |c| c.code));
        }
        let [pass, wing, deep, far, press, solo] = all;
        for o in [pass, deep, far, press, solo] {
            assert!(wing.crosses as f32 > o.crosses as f32 * 1.7, "crosses are the wingers' game");
        }
        for o in [wing, deep, far, press, solo] {
            assert!(pass.passes as f32 > o.passes as f32 * 1.2, "passes are the passing side's game");
        }
        assert!(pass.ball > deep.ball && pass.ball > far.ball, "who passes keeps the ball");
        assert!(press.wins > deep.wins, "who presses wins the ball");
        assert!(solo.shots > pass.shots, "who shoots from far shoots more");
    }
}
