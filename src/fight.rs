//! Fighting without weapons: strikes, throws, guarding and slipping, and a balance that breaks before anybody is badly hurt.
use crate::agents::{Mind, Person};
use crate::audio::{self, Snd};
use crate::config::{self, Act, Input, Settings};
use crate::game::Game;
use crate::math::*;
use crate::people::{Dress, Hold, Stance};
use crate::phys;
use crate::skill::Skill;
use crate::ui::{Font, INK, MOSS, OXIDE, PAPER, Ui, fade, tr};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    Boxing,
    Wrestling,
    Judo,
    Taekwondo,
}
pub const ARTS: [(Art, [&str; 2]); 4] = [(Art::Boxing, ["Boks", "Boxing"]), (Art::Wrestling, ["Güreş", "Wrestling"]), (Art::Judo, ["Judo", "Judo"]), (Art::Taekwondo, ["Tekvando", "Taekwondo"])];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blow {
    Jab,
    Swing,
    Shove,
    Cross,
    Hook,
    Upper,
    Slip,
    Dive,
    Trip,
    Sweep,
    Hip,
    Front,
    Side,
    Round,
}
pub const BLOWS: usize = 14;
/// One technique. Whoever has no `art` to thank for it was born with it.
pub struct Tech {
    pub blow: Blow,
    pub art: Option<Art>,
    pub name: [&'static str; 2],
    /// Seconds from start to finish, and the share of them after which it lands.
    secs: f32,
    at: f32,
    /// How far off it can start, and how close the two then stand.
    reach: f32,
    gap: f32,
    /// What it takes from the health and from the balance.
    harm: f32,
    poise: f32,
    /// Height at which it lands.
    high: f32,
}
const BASE: Tech = Tech { blow: Blow::Jab, art: None, name: ["Kısa yumruk", "Jab"], secs: 0.42, at: 0.42, reach: 1.45, gap: 0.8, harm: 3.0, poise: 0.1, high: 1.58 };
pub const TECHS: [Tech; BLOWS] = [
    BASE,
    Tech { blow: Blow::Swing, name: ["Savurma", "Wild swing"], secs: 0.8, at: 0.52, reach: 1.5, harm: 6.0, poise: 0.2, ..BASE },
    Tech { blow: Blow::Shove, name: ["İtme", "Shove"], secs: 0.6, at: 0.42, reach: 1.3, gap: 0.68, harm: 0.0, poise: 0.16, high: 1.3, ..BASE },
    Tech { blow: Blow::Cross, art: Some(Art::Boxing), name: ["Direkt", "Cross"], secs: 0.5, at: 0.44, reach: 1.6, harm: 5.0, poise: 0.17, ..BASE },
    Tech { blow: Blow::Hook, art: Some(Art::Boxing), name: ["Kroşe", "Hook"], secs: 0.62, at: 0.48, reach: 1.4, gap: 0.72, harm: 7.0, poise: 0.27, ..BASE },
    Tech { blow: Blow::Upper, art: Some(Art::Boxing), name: ["Aparkat", "Uppercut"], secs: 0.68, at: 0.5, reach: 1.3, gap: 0.62, harm: 8.0, poise: 0.32, high: 1.5 },
    Tech { blow: Blow::Slip, art: Some(Art::Boxing), name: ["Eskiv", "Slip"], secs: 0.5, harm: 0.0, poise: 0.0, ..BASE },
    Tech { blow: Blow::Dive, art: Some(Art::Wrestling), name: ["Dalış", "Double leg"], secs: 1.5, at: 0.25, reach: 2.1, gap: 0.55, harm: 6.0, poise: 0.55, high: 0.65 },
    Tech { blow: Blow::Trip, art: Some(Art::Wrestling), name: ["Yere indirme", "Takedown"], secs: 1.6, at: 0.25, reach: 1.45, gap: 0.5, harm: 5.0, poise: 0.5, high: 1.05 },
    Tech { blow: Blow::Sweep, art: Some(Art::Judo), name: ["Süpürme", "Foot sweep"], secs: 1.3, at: 0.25, reach: 1.4, gap: 0.52, harm: 5.0, poise: 0.5, high: 1.35 },
    Tech { blow: Blow::Hip, art: Some(Art::Judo), name: ["Kalça atışı", "Hip throw"], secs: 1.7, at: 0.22, reach: 1.4, gap: 0.5, harm: 8.0, poise: 0.7, high: 1.35 },
    Tech { blow: Blow::Front, art: Some(Art::Taekwondo), name: ["Ön tekme", "Front kick"], secs: 0.74, at: 0.48, reach: 2.0, gap: 0.98, harm: 6.0, poise: 0.24, high: 1.12 },
    Tech { blow: Blow::Side, art: Some(Art::Taekwondo), name: ["Yan tekme", "Side kick"], secs: 0.9, at: 0.5, reach: 2.2, gap: 1.05, harm: 8.0, poise: 0.33, high: 1.12 },
    Tech { blow: Blow::Round, art: Some(Art::Taekwondo), name: ["Dönerek tekme", "Spinning kick"], secs: 1.05, at: 0.58, reach: 2.0, gap: 1.0, harm: 10.0, poise: 0.42, high: 1.2 },
];
pub fn tech(b: Blow) -> &'static Tech {
    TECHS.get(b as usize).unwrap_or(&TECHS[0])
}
impl Blow {
    pub fn throws(self) -> bool {
        matches!(self, Self::Dive | Self::Trip | Self::Sweep | Self::Hip)
    }
    fn kicks(self) -> bool {
        matches!(self, Self::Front | Self::Side | Self::Round)
    }
    pub fn bit(self) -> u32 {
        1 << self as u32
    }
    /// The turn of the whole body, in radians, by the time it is over.
    fn turned(self) -> f32 {
        match self {
            Self::Hip => PI,
            Self::Round => -TAU,
            _ => 0.0,
        }
    }
}

/// How a fist, a foot or a hold moves; `aim` is what it lands on, in the frame of whoever does it.
fn moves(b: Blow, t: f32, aim: V3) -> Stance {
    let at = tech(b).at;
    let sure = smooth(0.0, at * 0.5, t) * (1.0 - smooth(at + 0.12, 0.96, t));
    let go = smooth(at - 0.24, at, t);
    let ext = go * (1.0 - smooth(at + 0.08, 0.9, t));
    let wind = smooth(0.0, at - 0.2, t) * (1.0 - go);
    let hand = |from: V3, to: V3| (from.lerp(to, go), sure);
    let wrist = aim + v3(0.0, 0.0, 0.1);
    let mut s = Stance { guard: 1.0, ..Stance::default() };
    match b {
        Blow::Jab => {
            s.hands[0] = hand(v3(-0.1, 1.42, -0.32), wrist);
            (s.twist, s.bow) = (ext * 0.38, ext * 0.06);
        }
        Blow::Cross => {
            s.hands[1] = hand(v3(0.14, 1.42, -0.2), wrist);
            (s.twist, s.bow) = (wind * 0.2 - ext * 0.62, ext * 0.1);
        }
        Blow::Swing => {
            let bulge = v3((go * PI).sin() * 0.3, 0.0, 0.0);
            let (p, w) = hand(v3(0.46, 1.3, 0.1), wrist);
            s.hands[1] = (p + bulge, w);
            (s.twist, s.bow) = (wind * 0.5 - ext * 0.75, ext * 0.16);
        }
        Blow::Hook => {
            let (p, w) = hand(v3(-0.44, 1.48, -0.16), aim + v3(-0.09, 0.0, 0.05));
            s.hands[0] = (p + v3((go * PI).sin() * -0.2, 0.0, 0.0), w);
            (s.twist, s.tip) = (-wind * 0.4 + ext * 0.75, ext * -0.05);
        }
        Blow::Upper => {
            s.hands[1] = hand(v3(0.2, 0.92, -0.18), aim + v3(0.0, -0.1, 0.03));
            (s.twist, s.drop, s.bow) = (wind * 0.3 - ext * 0.45, wind * 0.16, wind * 0.2 - ext * 0.1);
        }
        Blow::Shove => {
            s.open = 1.0;
            for (h, x) in s.hands.iter_mut().zip([-0.13, 0.13]) {
                *h = hand(v3(x, 1.3, -0.22), wrist + v3(x, 0.0, 0.0));
            }
            s.bow = ext * 0.24;
        }
        Blow::Slip => {}
        Blow::Front => {
            s.feet[1] = (v3(0.1, 0.72, -0.28).lerp(aim + v3(0.0, -0.03, 0.12), go), sure);
            s.bow = -ext * 0.24;
        }
        Blow::Side | Blow::Round => {
            s.spin = if b == Blow::Side { 1.4 * smooth(0.0, at * 0.8, t) * (1.0 - smooth(at + 0.12, 0.95, t)) } else { lerp(-4.88 * smooth(0.0, at, t), -TAU, smooth(at + 0.05, 0.95, t)) };
            let p = Xf::axis(UP, -s.spin).dir(aim + v3(0.0, 0.0, 0.12));
            s.feet[1] = (v3(0.22, 0.74, -0.06).lerp(p, go), sure);
            s.tip = ext * 0.42;
        }
        Blow::Dive => {
            let (down, hold) = (smooth(0.0, 0.24, t) * (1.0 - smooth(0.72, 1.0, t)), smooth(0.1, 0.26, t) * (1.0 - smooth(0.66, 0.8, t)));
            (s.drop, s.bow, s.open) = (down * 0.4, down * 0.95, 1.0);
            for (h, x) in s.hands.iter_mut().zip([-0.15, 0.15]) {
                *h = (v3(x, 0.62, -0.5), hold);
            }
        }
        Blow::Trip => {
            let hold = smooth(0.08, 0.26, t) * (1.0 - smooth(0.7, 0.84, t));
            let hook = smooth(0.3, 0.45, t) * (1.0 - smooth(0.62, 0.8, t));
            (s.drop, s.bow, s.open) = (hold * 0.12, hold * 0.3 + smooth(0.5, 0.7, t) * (1.0 - smooth(0.76, 0.98, t)) * 0.45, 1.0);
            for (h, x) in s.hands.iter_mut().zip([-0.12, 0.12]) {
                *h = (v3(x, 1.05, -0.48), hold);
            }
            s.feet[1] = (v3(0.12, 0.12, -0.56), hook);
        }
        Blow::Sweep => {
            let hold = smooth(0.06, 0.24, t) * (1.0 - smooth(0.74, 0.9, t));
            let swing = smooth(0.34, 0.6, t);
            (s.open, s.twist, s.bow) = (0.0, swing * hold * 0.5, hold * 0.1);
            s.hands = [(v3(-0.2, 1.24 - swing * 0.3, -0.42), hold), (v3(0.14, 1.4 - swing * 0.35, -0.42), hold)];
            s.feet[1] = (v3(0.34, 0.1, -0.12).lerp(v3(-0.2, 0.16, -0.46), swing), smooth(0.28, 0.36, t) * (1.0 - smooth(0.66, 0.86, t)));
        }
        Blow::Hip => {
            let hold = smooth(0.04, 0.2, t) * (1.0 - smooth(0.74, 0.9, t));
            let load = smooth(0.3, 0.44, t) * (1.0 - smooth(0.78, 1.0, t));
            s.spin = PI * smooth(0.2, 0.44, t);
            let near = smooth(0.24, 0.44, t);
            s.hands = [(v3(-0.16, 1.3, -0.42).lerp(v3(-0.05, 1.05, -0.4), near), hold), (v3(0.14, 1.38, -0.42).lerp(v3(0.2, 1.2, -0.34), near), hold)];
            (s.drop, s.bow) = (load * 0.14, load * 0.8);
        }
    }
    s
}
/// Where the one being thrown is, ahead and to the right of whoever throws, and how they fly.
fn flight(b: Blow, t: f32) -> (V2, Stance) {
    let mut s = Stance::default();
    let (from, to) = match b {
        Blow::Dive => (0.38, 0.66),
        Blow::Trip => (0.46, 0.76),
        Blow::Sweep => (0.42, 0.72),
        _ => (0.42, 0.74),
    };
    let k = ((t - from) / (to - from)).clamp(0.0, 1.0);
    let k = k * k * (2.0 - k);
    let arc = (k * PI).sin();
    let at = match b {
        Blow::Dive => v2(0.0, lerp(0.56, 1.45, k)),
        Blow::Trip => v2(0.0, lerp(0.5, 1.25, k)),
        Blow::Sweep => v2(lerp(0.0, 0.3, k), lerp(0.52, 1.15, k)),
        _ => v2(0.0, lerp(0.44, -1.2, smooth(0.0, 0.85, k))),
    };
    if b == Blow::Hip {
        // Over the hip and round, heels last.
        (s.tumble, s.low, s.lift) = (-1.5 * PI * k, smooth(0.68, 1.0, k), arc * 0.52);
    } else {
        (s.tumble, s.low, s.lift) = (PI * 0.5 * k, k * k, arc * if b == Blow::Sweep { 0.22 } else { 0.1 });
    }
    (at, s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// Out to win.
    #[default]
    Fight,
    /// Only shaken; goes back to what they were doing, or runs.
    Leave,
    /// Holds the pads and cannot be hurt.
    Coach,
    /// In the ring, by the rules.
    Match,
}
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub blow: Blow,
    t: f32,
    done: bool,
    target: Option<u32>,
    /// Hold has been taken; where the thrower then stood.
    base: Option<(V3, f32)>,
    /// Where the other one stood when taken hold of.
    from: V3,
}
#[derive(Default)]
pub struct Fighter {
    pub mode: Mode,
    pub poise: f32,
    pub guard: bool,
    up: f32,
    raise: f32,
    pub act: Option<Move>,
    stun: f32,
    pub down: f32,
    dodge: f32,
    side: f32,
    reel: f32,
    calm: f32,
    pub cool: f32,
    /// In the hands of a thrower.
    pub held: bool,
    pub skill: f32,
    pub known: u32,
    /// Came at Selim of their own accord.
    pub began: bool,
    pub yields: bool,
    struck: bool,
    /// Has made up their mind about the blow that is coming.
    judged: bool,
    falls: u32,
    was: Mind,
    away: f32,
}
impl Fighter {
    pub fn new(mode: Mode, skill: f32) -> Self {
        Self { mode, skill, poise: 1.0, cool: 1.2, ..Self::default() }
    }
    pub fn knowing(self, known: u32) -> Self {
        Self { known, ..self }
    }
    pub fn falls(&self) -> u32 {
        self.falls
    }
    pub fn free(&self) -> bool {
        self.act.is_none() && self.stun <= 0.0 && self.down <= 0.0 && !self.held
    }
    fn tick(&mut self, dt: f32) {
        for v in [&mut self.stun, &mut self.dodge, &mut self.down, &mut self.cool] {
            *v = (*v - dt).max(0.0);
        }
        self.reel = damp(self.reel, 0.0, 7.0, dt);
        self.calm += dt;
        self.up = if self.guard { self.up + dt } else { 0.0 };
        if self.calm > 1.4 && self.down <= 0.0 {
            self.poise = (self.poise + dt * 0.14).min(1.0);
        }
    }
    fn stance(&self, up: bool, aim: V3) -> Stance {
        let mut s = match self.act {
            Some(m) => moves(m.blow, m.t, aim),
            None => Stance { guard: self.raise, ..Stance::default() },
        };
        if self.guard && self.act.is_none() {
            (s.bow, s.drop) = (0.12, 0.03);
        }
        if !up {
            s.guard = s.guard.min(self.raise);
        }
        let dip = (self.dodge / 0.45).clamp(0.0, 1.0);
        let dip = (dip * PI).sin();
        s.drop += dip * 0.16;
        s.tip -= dip * 0.34 * self.side;
        s.bow += dip * 0.2 - self.reel * 0.22;
        s.reel = self.reel;
        if self.down > 0.0 {
            // Flat on the back, and up again at the end.
            let k = smooth(0.0, 0.75, self.down);
            (s.tumble, s.low, s.drop, s.guard) = (PI * 0.5 * k, k, s.drop + (k * PI).sin() * 0.3, 0.0);
        }
        s
    }
}
/// The bag he works on: where it hangs, how far it has swung and how fast it swings.
#[derive(Clone, Copy)]
pub struct Bag {
    pub at: V3,
    pub swing: V2,
    vel: V2,
}
#[derive(Default)]
pub struct Duel {
    pub me: Fighter,
    pub foes: BTreeMap<u32, Fighter>,
    pub bag: Option<Bag>,
    /// Seconds the button has been down, and since the last jab.
    press: Option<f32>,
    chain: f32,
    /// Pressed again before the last blow was over.
    again: bool,
    /// What a lesson lets him try before he knows it.
    pub trial: u32,
    /// The last technique he finished, and whether it came off; read by the club.
    pub last: Option<(Blow, bool)>,
    /// Clean hits of both sides, in the ring.
    pub score: [u32; 2],
    /// Blows he has slipped.
    pub slipped: u32,
    /// Hours at which somebody last demanded his wallet.
    robbed: f32,
    wait: f32,
}
impl Duel {
    pub fn fresh(known: u32) -> Self {
        Self { me: Fighter::new(Mode::Fight, 0.0).knowing(known), ..Self::default() }
    }
}
pub const ME: u32 = u32::MAX;
const BAG: u32 = u32::MAX - 1;
const HEAVY: f32 = 0.2;
/// What somebody asks for in a dark street.
const WALLET: i64 = 150;

/// Somebody working on their own: blows at the air, one after another.
pub fn shadow(time: f32, seed: f32) -> Stance {
    let list = [Blow::Jab, Blow::Jab, Blow::Cross, Blow::Hook, Blow::Front, Blow::Jab, Blow::Upper, Blow::Side];
    let beat = time / 1.35 + seed * 40.0;
    let k = tech(list.at_wrapped(beat as usize));
    moves(k.blow, (beat.fract() * 1.35 / k.secs).min(1.0), v3(0.0, k.high, -(k.gap - 0.1)))
}
trait Wrapped {
    fn at_wrapped(&self, i: usize) -> Blow;
}
impl Wrapped for [Blow; 8] {
    fn at_wrapped(&self, i: usize) -> Blow {
        self.get(i % self.len()).copied().unwrap_or(Blow::Jab)
    }
}

impl Game {
    fn fighter(&mut self, id: u32) -> Option<&mut Fighter> {
        if id == ME { Some(&mut self.duel.me) } else { self.duel.foes.get_mut(&id) }
    }
    fn spot_of(&self, id: u32) -> Option<(V3, f32)> {
        match id {
            ME => Some((self.me.pos, self.me.yaw)),
            BAG => self.duel.bag.map(|b| (b.at, 0.0)),
            _ => self.people.iter().find(|p| p.id == id).map(|p| (p.pos, p.yaw)),
        }
    }
    fn put_at(&mut self, id: u32, at: V3, yaw: f32) {
        let q = match &self.room {
            Some(r) => r.slide(at, 0.26).xz().at(at.y),
            None => phys::slide(&self.streamer, at, 0.28, 1.7),
        };
        if id == ME {
            (self.me.pos, self.me.yaw) = (q, yaw);
        } else if let Some(p) = self.people.iter_mut().find(|p| p.id == id) {
            (p.pos, p.yaw) = (q, yaw);
        }
    }
    /// Whoever Selim is up against, nearest first.
    fn rival(&self) -> Option<u32> {
        let me = self.me.pos;
        let near = |id: &u32| self.spot_of(*id).map_or(99.0, |p| (p.0 - me).len());
        self.duel.foes.iter().filter(|(_, f)| !f.yields && f.mode != Mode::Leave).map(|(id, _)| *id).filter(|id| near(id) < 5.0).min_by(|a, b| near(a).total_cmp(&near(b)))
    }
    /// Busy with his fists: he faces the other one and the feet follow.
    pub fn squared(&self) -> bool {
        self.me.weapon == 0 && (self.duel.me.guard || self.duel.me.act.is_some() || self.rival().is_some())
    }
    pub fn rooted(&self) -> bool {
        let m = &self.duel.me;
        m.act.is_some() || m.held || m.down > 0.0 || m.stun > 0.2
    }
    pub fn brawling(&self) -> bool {
        self.duel.foes.values().any(|f| f.mode == Mode::Fight && !f.yields)
    }
    /// The way he should face, if somebody is worth facing.
    pub fn facing(&self) -> Option<f32> {
        let m = &self.duel.me;
        if m.act.is_some() || m.held {
            return Some(self.me.yaw);
        }
        let at = self.rival().and_then(|id| self.spot_of(id)).map(|p| p.0).or_else(|| self.duel.bag.filter(|b| m.guard && (b.at - self.me.pos).xz().len() < 2.0).map(|b| b.at));
        self.squared().then(|| at.map_or(self.me.look.x, |p| yaw_of(p - self.me.pos)))
    }
    pub fn tied(&self, id: u32) -> bool {
        self.duel.me.held || self.duel.me.act.is_some_and(|m| m.target == Some(id)) || self.duel.foes.get(&id).is_some_and(|f| f.held)
    }
    /// The buttons, while his hands are empty.
    pub fn fists(&mut self, input: &Input, set: &Settings, dt: f32) {
        self.duel.chain += dt;
        let known = self.arsenal();
        let m = &mut self.duel.me;
        m.guard = input.held(set, Act::Aim) && m.down <= 0.0;
        self.duel.again |= m.act.is_some_and(|a| a.t > 0.2) && input.pressed(set, Act::Fire);
        if self.me.swim || self.me.daze > 0.0 || !m.free() {
            self.duel.press = None;
            self.duel.again &= self.duel.me.act.is_some();
            return;
        }
        let stick = input.walk(set);
        let knows = |b: Blow| known & b.bit() != 0;
        if m.guard && input.pressed(set, Act::Jump) {
            m.dodge = if knows(Blow::Slip) { 0.55 } else { 0.38 };
            m.side = if stick.x.abs() > 0.3 { stick.x.signum() } else { 1.0 };
            let (f, r) = (heading(self.me.look.x), v3(self.me.look.x.cos(), 0.0, self.me.look.x.sin()));
            let way = if stick.len() > 0.3 { (r * stick.x + f * stick.y).norm() } else { -f };
            self.me.vel = way * 4.4;
            self.duel.last = Some((Blow::Slip, true));
            audio::vary(Snd::Cloth, self.me.pos + UP, 0.4, 1.3);
            return;
        }
        let side = stick.x.abs() > 0.4 && stick.x.abs() > stick.y.abs();
        let mut blow = None;
        if std::mem::take(&mut self.duel.again) || input.pressed(set, Act::Fire) {
            self.duel.press = Some(0.0);
        }
        if let Some(p) = &mut self.duel.press {
            *p += dt;
            if !input.held(set, Act::Fire) {
                blow = Some(if self.duel.chain < 0.9 && knows(Blow::Cross) { Blow::Cross } else { Blow::Jab });
            } else if *p > HEAVY {
                blow = Some(match (side && knows(Blow::Hook), knows(Blow::Upper), knows(Blow::Hook)) {
                    (true, ..) => Blow::Hook,
                    (_, true, _) => Blow::Upper,
                    (_, _, true) => Blow::Hook,
                    _ => Blow::Swing,
                });
            }
        }
        if input.pressed(set, Act::Jump) && self.kicks() {
            let want = if side {
                Blow::Side
            } else if stick.y < -0.4 {
                Blow::Round
            } else {
                Blow::Front
            };
            blow = Some(if knows(want) { want } else { Blow::Front }).filter(|b| knows(*b));
        }
        if input.pressed(set, Act::Reload) {
            let want = if side {
                Blow::Sweep
            } else if stick.y < -0.4 {
                Blow::Hip
            } else if stick.y > 0.4 {
                Blow::Dive
            } else {
                Blow::Trip
            };
            blow = Some(if knows(want) { want } else { [Blow::Trip, Blow::Dive, Blow::Sweep, Blow::Hip].into_iter().find(|b| knows(*b)).unwrap_or(Blow::Shove) });
        }
        let Some(b) = blow else { return };
        self.duel.press = None;
        self.duel.chain = if b == Blow::Jab { 0.0 } else { 9.0 };
        let cost = if b.throws() { 0.12 } else { tech(b).poise * 0.2 };
        self.me.breath = (self.me.breath - cost / (1.0 + self.edge(Skill::Wind))).max(0.0);
        self.me.anim.crouch = 0.0;
        let target = self.in_front(tech(b).reach);
        self.throw_blow(ME, b, target);
    }
    fn arsenal(&self) -> u32 {
        self.duel.me.known | self.duel.trial
    }
    /// Space kicks only for those who can, and only when there is something to kick.
    pub fn kicks(&self) -> bool {
        let near = self.rival().is_some() || self.duel.me.guard || self.duel.bag.is_some_and(|b| (b.at - self.me.pos).xz().len() < 2.0);
        self.me.weapon == 0 && near && [Blow::Front, Blow::Side, Blow::Round].iter().any(|b| self.arsenal() & b.bit() != 0)
    }
    fn in_front(&self, reach: f32) -> Option<u32> {
        let (me, f) = (self.me.pos, heading(self.me.yaw));
        let indoor = self.room.is_some();
        let fair = |p: &&Person| {
            p.alive()
                && p.inside == indoor
                && !p.tenant
                && !matches!(p.dress, Dress::Wife | Dress::Pupil)
                && !matches!(p.mind, Mind::Bask | Mind::Bathe | Mind::Dead)
                && (p.mind != Mind::Act || self.duel.foes.contains_key(&p.id))
        };
        let up = |id: u32| self.duel.foes.get(&id).is_none_or(|f| f.down <= 0.0 && !f.held);
        let near = self.people.iter().filter(fair).filter(|p| up(p.id)).map(|p| (p.id, p.pos - me)).chain(self.duel.bag.map(|b| (BAG, b.at - me)));
        near.filter(|(_, d)| d.y.abs() < 1.0 && d.xz().len() < reach + 0.35 && d.xz().at(0.0).norm().dot(f) > 0.3).min_by(|a, b| a.1.len().total_cmp(&b.1.len())).map(|x| x.0)
    }
    pub fn throw_blow(&mut self, id: u32, blow: Blow, target: Option<u32>) {
        let Some((at, yaw)) = self.spot_of(id) else { return };
        let aim = target.and_then(|t| self.spot_of(t)).map(|p| yaw_of(p.0 - at));
        self.put_at(id, at, aim.unwrap_or(yaw));
        for f in self.duel.foes.values_mut() {
            f.judged = false;
        }
        if let Some(f) = self.fighter(id) {
            f.act = Some(Move { blow, t: 0.0, done: false, target, base: None, from: at });
            f.raise = 1.0;
        }
        audio::vary(Snd::Cloth, at + UP * 1.2, 0.3, if blow.kicks() { 0.9 } else { 1.25 });
    }
    /// Turns somebody in the street into a fighter once they have been struck.
    fn rouse(&mut self, id: u32) {
        if self.duel.foes.contains_key(&id) {
            return;
        }
        let Some(p) = self.people.iter_mut().find(|p| p.id == id) else { return };
        let female = self.bodies.get(p.body).is_some_and(|b| b.female);
        let bold = matches!(p.mind, Mind::Walk | Mind::Stand) && p.dress == Dress::Civil && !female && !p.inside && hash(p.soul ^ id ^ 0xF157) % 100 < 45;
        let mut f = Fighter::new(if bold { Mode::Fight } else { Mode::Leave }, 0.2 + unit(hash(id ^ 0x5C111)) * 0.45);
        f.was = p.mind;
        p.mind = Mind::Brawl;
        (p.anim.phone, p.anim.fear, p.anim.hold, p.anim.aim) = (0.0, 0.0, Hold::None, 0.0);
        self.duel.foes.insert(id, f);
    }
    /// A strike arrives.
    fn blow_lands(&mut self, by: u32, to: u32, b: Blow) -> bool {
        let k = tech(b);
        let (Some((a, _)), Some((p, yaw))) = (self.spot_of(by), self.spot_of(to)) else { return false };
        let d = (p - a).xz();
        let face = d.at(0.0).norm();
        if d.len() > k.gap + 0.45 {
            return false;
        }
        let mark = p + UP * k.high - face * 0.12;
        if to == BAG {
            if let Some(g) = &mut self.duel.bag {
                g.vel += d.norm() * (1.2 + k.poise * 7.0);
            }
            audio::vary(Snd::Punch, mark, 0.4 + k.poise, 0.7 + self.rng.f() * 0.1);
            self.learn(Skill::Fight, 0.25 + k.poise);
            self.shake = self.shake.max(k.poise * 0.25);
            return true;
        }
        if by == ME {
            self.rouse(to);
        }
        let force = if by == ME { 1.0 + self.edge(Skill::Fight) + self.edge(Skill::Power) * 0.5 } else { self.duel.foes.get(&by).map_or(1.0, |f| 0.6 + f.skill * 0.5) };
        let firm = if to == ME { 1.0 - self.edge(Skill::Fight) * 0.6 } else { 1.0 };
        let Some(f) = self.fighter(to) else { return false };
        if f.dodge > 0.08 || f.down > 0.0 || f.held {
            self.duel.slipped += u32::from(to == ME);
            return false;
        }
        let facing = heading(yaw).dot(-face) > 0.3;
        let (guard, sharp, coach) = (f.guard && facing, f.guard && f.up < 0.22 && facing, f.mode == Mode::Coach);
        f.calm = 0.0;
        f.reel = f.reel.max(if guard || coach { 0.25 } else { 0.5 + k.poise });
        if !guard {
            f.act = None;
            f.stun = f.stun.max(0.2 + k.poise * 0.5);
        }
        if !coach {
            f.poise -= k.poise
                * force
                * firm
                * if sharp {
                    0.0
                } else if guard {
                    0.35
                } else {
                    1.0
                };
        }
        audio::vary(if guard { Snd::StepSoft } else { Snd::Punch }, mark, if guard { 0.7 } else { 0.5 + k.poise }, 0.9 + self.rng.f() * 0.2);
        if sharp && let Some(f) = self.fighter(by) {
            // Caught at the last moment, it is the striker who is thrown off.
            (f.stun, f.poise, f.act) = (0.55, f.poise - 0.12, None);
        }
        if by == ME || to == ME {
            self.shake = self.shake.max(0.05 + k.poise * 0.3);
        }
        if by == ME {
            self.hit_mark = 0.16;
        }
        self.push(to, face * (1.0 + k.poise * 4.0) * if guard { 0.5 } else { 1.0 });
        self.suffer(by, to, if guard { 0.0 } else { k.harm * force }, face);
        if self.fighter(to).is_some_and(|f| f.poise <= 0.0 && f.mode != Mode::Coach) {
            self.floor(to, 2.6);
        }
        if !guard && self.duel.foes.values().any(|f| f.mode == Mode::Match) {
            self.point(by, 1 + u32::from(b.kicks()));
        }
        true
    }
    fn point(&mut self, by: u32, n: u32) {
        let who = usize::from(by != ME);
        let sum = self.duel.score.at(who) + n;
        put(&mut self.duel.score, who, sum);
    }
    fn push(&mut self, id: u32, v: V3) {
        if id == ME {
            self.me.vel += v;
        } else if let Some(p) = self.people.iter_mut().find(|p| p.id == id) {
            p.vel += v;
        }
    }
    fn floor(&mut self, id: u32, secs: f32) {
        if let Some(f) = self.fighter(id) {
            (f.down, f.act, f.held, f.stun, f.poise, f.guard) = (secs, None, false, 0.0, 0.65, false);
            f.falls += 1;
        }
        if id == ME {
            self.me.daze = secs;
        }
        if let Some((p, _)) = self.spot_of(id) {
            audio::vary(Snd::StepSoft, p, 1.0, 0.6);
            audio::vary(Snd::Breath, p + UP * 0.4, 0.6, 0.9);
        }
    }
    /// What a blow does to the body, to the mood, and to Selim's standing with the law.
    fn suffer(&mut self, by: u32, to: u32, harm: f32, face: V3) {
        if to == ME {
            let sport = self.duel.foes.get(&by).is_some_and(|f| matches!(f.mode, Mode::Match | Mode::Coach));
            if sport {
                return;
            }
            // Fists never kill: with too little left he is beaten and it is over.
            if self.me.hp - harm < 10.0 {
                self.beaten();
            } else {
                self.wound(harm);
            }
            return;
        }
        let hours = self.hours();
        let Some(f) = self.duel.foes.get_mut(&to) else { return };
        if matches!(f.mode, Mode::Match | Mode::Coach) {
            if let Some(p) = self.people.iter_mut().find(|p| p.id == to) {
                p.anim.face.pain = p.anim.face.pain.max(0.3);
            }
            return;
        }
        let (first, gone, cop) = (!std::mem::replace(&mut f.struck, true), f.yields, f.was == Mind::Cop);
        let blame = if gone {
            0.9
        } else if f.began || !first {
            0.0
        } else if cop {
            1.0
        } else {
            0.5
        };
        let Some(p) = self.people.iter_mut().find(|p| p.id == to) else { return };
        p.anim.face.pain = 1.0;
        p.hp = (p.hp - harm).max(p.hp.min(12.0));
        let (pos, soul, spent) = (p.pos, p.soul, p.hp < 34.0);
        if spent && !gone {
            f.poise = 0.0;
        }
        audio::vary(Snd::Breath, pos + face * 0.1, 0.6, 0.8 + unit(hash(to)) * 0.35);
        if by == ME {
            if first {
                self.folk.struck(soul, false, hours);
                self.alarm(pos, 16.0);
            }
            if blame > 0.0 {
                self.crime(blame);
            }
        }
    }
    /// Selim has lost a fight in the street. Nobody finishes him off.
    fn beaten(&mut self) {
        self.me.hp = self.me.hp.max(10.0);
        self.floor(ME, 3.4);
        let taker = self.duel.foes.values().any(|f| f.began && !f.yields);
        let lost = if taker { WALLET.min(self.me.money.max(0)) } else { 0 };
        self.me.money -= lost;
        for f in self.duel.foes.values_mut() {
            f.mode = Mode::Leave;
        }
        self.note(if lost > 0 {
            format!("{} ₺{lost}", tr("Yere serildin. Cüzdanından gitti:", "You were beaten. Gone from your wallet:"))
        } else {
            tr("Yere serildin. Karşındaki bıraktı.", "You were beaten. They left it at that.").to_string()
        });
    }
    /// Takes hold of somebody, or closes on thin air.
    fn seize(&mut self, by: u32, to: u32, b: Blow) -> bool {
        let k = tech(b);
        let (Some((a, _)), Some((p, _))) = (self.spot_of(by), self.spot_of(to)) else { return false };
        if to == BAG || (p - a).xz().len() > k.gap + 0.5 {
            return false;
        }
        if by == ME {
            self.rouse(to);
        }
        let Some(f) = self.fighter(to) else { return false };
        // A blow already on its way beats a grab.
        if f.dodge > 0.05 || f.down > 0.0 || f.held || f.act.is_some_and(|m| !m.done && m.t > tech(m.blow).at * 0.6) {
            return false;
        }
        (f.held, f.act, f.guard, f.stun) = (true, None, false, 0.0);
        audio::vary(Snd::Cloth, p + UP * 1.2, 0.8, 0.8);
        true
    }

    /// Everybody with their fists up.
    pub fn run_duel(&mut self, input: &Input, set: &Settings, dt: f32) {
        let here: Vec<u32> = self.people.iter().filter(|p| p.alive()).map(|p| p.id).collect();
        self.duel.foes.retain(|id, _| here.contains(id));
        self.duel.me.tick(dt);
        self.duel.foes.values_mut().for_each(|f| f.tick(dt));
        if self.me.weapon != 0 || self.riding.is_some() || self.me.hp <= 0.0 {
            (self.duel.me.guard, self.duel.press) = (false, None);
        }
        let busy = self.squared();
        self.duel.me.raise = approach(self.duel.me.raise, f32::from(self.duel.me.guard || busy && self.duel.me.down <= 0.0), dt * 6.0);
        self.run_bag(dt);
        self.lurk(input, set, dt);
        let ids: Vec<u32> = self.duel.foes.keys().copied().collect();
        for id in &ids {
            self.spar_mind(*id, dt);
        }
        for id in ids.iter().copied().chain([ME]) {
            self.advance(id, dt);
        }
        // Somebody whose thrower is gone falls where they are.
        let holders: Vec<u32> = self.duel.foes.values().chain([&self.duel.me]).filter_map(|f| f.act.filter(|m| m.base.is_some()).and_then(|m| m.target)).collect();
        for id in ids.iter().copied().chain([ME]) {
            if self.fighter(id).is_some_and(|f| f.held) && !holders.contains(&id) {
                self.floor(id, 2.0);
            }
        }
        for id in ids.into_iter().chain([ME]) {
            self.pose_fighter(id);
        }
    }
    fn advance(&mut self, id: u32, dt: f32) {
        let slow = if id == ME { 1.0 } else { 1.35 - self.duel.foes.get(&id).map_or(0.0, |f| f.skill * 0.3) };
        let Some(mut m) = self.fighter(id).and_then(|f| f.act) else { return };
        let k = tech(m.blow);
        let was = m.t;
        m.t += dt / (k.secs * slow);
        let Some((at, _)) = self.spot_of(id) else { return };
        let other = m.target.and_then(|t| self.spot_of(t));
        if m.base.is_none()
            && m.t < k.at
            && let Some((p, _)) = other
        {
            // Steps in, so that the blow ends on the body and not in the air.
            let d = (p - at).xz();
            let left = (d.len() - k.gap).clamp(-0.25, k.reach);
            let step = left * (dt / (k.secs * slow) / (k.at - was).max(0.02)).min(1.0);
            self.put_at(id, at + d.norm().at(0.0) * step, yaw_of(d.at(0.0)));
        }
        if was < k.at && m.t >= k.at && !m.done {
            m.done = true;
            let hit = m.target.is_some_and(|t| if m.blow.throws() { self.seize(id, t, m.blow) } else { self.blow_lands(id, t, m.blow) });
            if hit && m.blow.throws() {
                m.base = self.spot_of(id);
                m.from = other.map_or(at, |p| p.0);
            } else if m.blow.throws() {
                // Nothing to hold on to.
                if let Some(f) = self.fighter(id) {
                    (f.act, f.stun) = (None, 0.45);
                }
                if id == ME {
                    self.duel.last = Some((m.blow, false));
                }
                return;
            }
            if id == ME {
                self.duel.last = Some((m.blow, hit));
            }
            // A sharp guard may have thrown the striker off already.
            if self.fighter(id).is_none_or(|f| f.act.is_none()) {
                return;
            }
        }
        if let (Some((base, way)), Some(t)) = (m.base, m.target) {
            let (off, s) = flight(m.blow, m.t);
            let (f, r) = (heading(way), v3(way.cos(), 0.0, way.sin()));
            let to = base + f * off.y + r * off.x;
            let to = m.from.lerp(to, smooth(k.at, k.at + 0.16, m.t)).xz().at(base.y);
            self.put_at(t, to, wrap_angle(way + PI));
            let ahead = if m.blow == Blow::Dive { 0.45 * smooth(0.34, 0.62, m.t) } else { 0.0 };
            self.put_at(id, base + f * ahead, way);
            let landed = s.low > 0.98;
            if landed && self.fighter(t).is_some_and(|f| f.held) {
                let force = if id == ME { 1.0 + self.edge(Skill::Fight) } else { 1.0 };
                let secs = if self.fighter(t).is_some_and(|f| f.mode == Mode::Coach) { 1.3 } else { 2.8 };
                let left = self.fighter(t).map_or(0.0, |f| f.poise - k.poise * force);
                self.floor(t, secs);
                if let Some(f) = self.fighter(t) {
                    f.poise = left.max(0.2);
                    f.calm = 0.0;
                }
                self.shake = self.shake.max(0.3);
                self.suffer(id, t, k.harm * force, f);
                if self.duel.foes.values().any(|f| f.mode == Mode::Match) {
                    self.point(id, 3);
                }
            }
        }
        let over = m.t >= 1.0;
        if over && m.blow.turned() != 0.0 && m.base.is_some() {
            let Some((p, y)) = self.spot_of(id) else { return };
            // The turn he has made becomes the way he faces; the frame turns the other way round.
            self.put_at(id, p, wrap_angle(y - m.blow.turned()));
        }
        if let Some(f) = self.fighter(id).filter(|f| f.act.is_some()) {
            f.act = (!over).then_some(m);
        }
    }
    fn spar_mind(&mut self, id: u32, dt: f32) {
        let me = self.me.pos;
        let menace = self.duel.me.act.filter(|m| m.target == Some(id) && !m.done).map(|m| m.t);
        let helpless = self.duel.me.down > 0.0 || self.duel.me.held;
        let (chance, pick, turn) = (self.rng.f(), self.rng.f(), self.rng.f());
        let Some(p) = self.people.iter_mut().find(|p| p.id == id) else { return };
        let Some(f) = self.duel.foes.get_mut(&id) else { return };
        let d = (me - p.pos).xz();
        let l = d.len();
        let mut go = V2::default();
        let mut blow = None;
        let mut leave = false;
        if f.free() {
            match f.mode {
                Mode::Leave => leave = true,
                Mode::Fight if f.falls >= 2 && !f.yields || f.falls >= 1 && p.hp < 40.0 && !f.yields => {
                    // Has had enough.
                    (f.yields, f.away) = (true, 0.0);
                }
                Mode::Fight if f.yields => {
                    f.away += dt;
                    go = d.norm() * -1.0;
                    leave = f.away > 2.6;
                }
                Mode::Fight | Mode::Match => {
                    f.away = if l > 13.0 { f.away + dt } else { 0.0 };
                    leave = f.mode == Mode::Fight && f.away > 3.0;
                    let sway = d.norm().perp() * ((self.age * 0.9 + p.anim.seed * 20.0).sin() * 0.7);
                    go = if l > 1.45 {
                        d.norm() * if l > 4.0 { 4.6 } else { 2.0 }
                    } else if l < 0.95 {
                        d.norm() * -1.2
                    } else {
                        sway
                    };
                    if helpless {
                        go = if l < 2.2 { d.norm() * -1.1 } else { sway * 0.5 };
                    } else if let Some(t) = menace.filter(|t| *t > 0.12) {
                        if !f.judged && t < 0.4 {
                            f.judged = true;
                            if chance < 0.12 + f.skill * 0.5 {
                                (f.guard, f.cool) = (true, f.cool.max(0.5));
                            } else if chance > 1.0 - f.skill * 0.22 {
                                (f.dodge, f.side) = (0.4, if turn > 0.5 { 1.0 } else { -1.0 });
                                p.vel -= d.norm().at(0.0) * 3.4;
                            }
                        }
                    } else if f.cool < 0.25 {
                        f.guard = false;
                    }
                    if f.cool <= 0.0 && l < 1.75 && !helpless && !f.guard {
                        let own: Vec<Blow> = TECHS.iter().map(|t| t.blow).filter(|b| f.known & b.bit() != 0 && *b != Blow::Slip).collect();
                        let b =
                            if own.is_empty() || pick < 0.4 { if turn < 0.65 { Blow::Jab } else { Blow::Swing } } else { own.get((turn * own.len() as f32) as usize).copied().unwrap_or(Blow::Jab) };
                        blow = Some(b);
                        f.cool = lerp(1.0, 2.1, chance) * (1.45 - f.skill * 0.7);
                    }
                }
                Mode::Coach => {}
            }
        } else if f.act.is_none() {
            f.guard = false;
        }
        let up = f.down <= 0.0 && !f.held && !f.yields && f.mode != Mode::Leave && !leave;
        f.raise = approach(
            f.raise,
            if !up {
                0.0
            } else if f.mode == Mode::Coach {
                0.75
            } else {
                1.0
            },
            dt * 5.0,
        );
        // Hands high: enough.
        p.anim.joy = approach(p.anim.joy, f32::from(f.yields && f.down <= 0.0), dt * 4.0);
        p.anim.face.mood = if f.mode == Mode::Coach {
            [0.4, 0.0, 0.0]
        } else if f.yields {
            crate::face::AFRAID
        } else {
            crate::face::ANGRY
        };
        if leave {
            let (mind, run) = match f.was {
                Mind::Walk | Mind::Stand | Mind::Queue | Mind::Reap | Mind::Crew | Mind::Courier | Mind::Warden | Mind::Loader | Mind::Brawl => (Mind::Flee, true),
                m => (m, false),
            };
            p.mind = mind;
            (p.anim.bout, p.anim.joy) = (Stance::default(), 0.0);
            if run {
                p.timer = 14.0;
                p.drop_tools(&self.world);
            }
            self.duel.foes.remove(&id);
            return;
        }
        if f.held || f.act.is_some_and(|m| m.base.is_some()) {
            p.vel = V3::default();
            return;
        }
        let free = f.free();
        p.vel = p.vel.lerp(if free { go.at(0.0) } else { V3::default() }, 1.0 - (-(if free { 7.0 } else { 4.0 }) * dt).exp());
        let want = yaw_of(d.at(0.0));
        if free {
            p.yaw = wrap_angle(p.yaw + wrap_angle(want - p.yaw) * (1.0 - (-10.0 * dt).exp()));
        }
        let mut q = p.pos + p.vel * dt;
        q = match &self.room {
            Some(r) => r.slide(q, 0.26).xz().at(p.pos.y),
            None => {
                let q = phys::slide(&self.streamer, q, 0.28, 1.7);
                q.xz().at(damp(p.pos.y, phys::tread(&self.streamer, q).unwrap_or(f32::MIN).max(self.world.ground(q.xz()).0), 14.0, dt))
            }
        };
        p.pos = q;
        let (h, r) = (heading(p.yaw), v3(p.yaw.cos(), 0.0, p.yaw.sin()));
        let local = v2(p.vel.dot(r), p.vel.dot(h));
        p.anim.step(local, dt);
        if let Some(b) = blow {
            self.throw_blow(id, b, Some(ME));
        }
    }
    fn pose_fighter(&mut self, id: u32) {
        let Some((at, yaw)) = self.spot_of(id) else { return };
        // Thrown: the pose belongs to whoever throws.
        let holder = self.duel.foes.values().chain([&self.duel.me]).filter_map(|f| f.act.filter(|m| m.base.is_some() && m.target == Some(id))).next();
        let mark = self.fighter(id).and_then(|f| f.act).map(|m| {
            let k = tech(m.blow);
            let p = m.target.and_then(|t| self.spot_of(t)).map_or(at + heading(yaw) * (k.gap + 0.05), |p| p.0);
            let toward = (at - p).xz().at(0.0).norm();
            Xf::yaw(yaw, at).inv_point(p + UP * k.high + toward * 0.13)
        });
        let Some(f) = self.fighter(id) else { return };
        let mut s = f.stance(true, mark.unwrap_or_default());
        let (held, down) = (f.held, f.down);
        if held && let Some(m) = holder {
            s = flight(m.blow, m.t).1;
        }
        let limp = if held { smooth(0.1, 0.8, s.low.max(s.lift * 2.0)) } else { smooth(0.2, 0.9, down) };
        if id == ME {
            self.me.anim.bout = s;
            if s.tumble != 0.0 {
                self.me.anim.fall = limp * 0.85;
            }
        } else if let Some(p) = self.people.iter_mut().find(|p| p.id == id) {
            p.anim.bout = s;
            p.anim.fall = limp * 0.85;
        }
    }
    fn run_bag(&mut self, dt: f32) {
        let me = self.me.pos;
        let near =
            self.room.as_ref().and_then(|r| r.gym.as_ref().map(|g| (r.frame, g))).and_then(|(f, g)| g.bags.iter().map(|b| f.point(*b)).min_by(|a, b| (*a - me).len().total_cmp(&(*b - me).len())));
        let Some(at) = near else {
            self.duel.bag = None;
            return;
        };
        let g = self.duel.bag.get_or_insert(Bag { at, swing: V2::default(), vel: V2::default() });
        if (g.at - at).len() > 0.1 {
            *g = Bag { at, swing: V2::default(), vel: V2::default() };
        }
        g.vel += (g.swing * -9.0 - g.vel * 0.9) * dt;
        g.swing += g.vel * dt;
        if g.swing.len() > 0.6 {
            g.swing = g.swing.norm() * 0.6;
        }
    }
    /// Late at night, in a dark quarter, somebody may want his wallet. It is rare, and paying ends it.
    fn lurk(&mut self, input: &Input, set: &Settings, dt: f32) {
        let threat = self.duel.foes.iter().find(|(_, f)| f.began && !f.yields && !f.struck && f.mode == Mode::Fight).map(|x| *x.0);
        if let Some(id) = threat {
            let near = self.spot_of(id).is_some_and(|p| (p.0 - self.me.pos).len() < 3.0);
            if near && self.me.money > 0 && self.duel.me.act.is_none() {
                let sum = WALLET.min(self.me.money);
                self.prompt = Some(format!("{}  {} ₺{sum}", config::key_name(set.key(Act::Use)), tr("Parayı ver", "Hand over")));
                if input.pressed(set, Act::Use) {
                    self.me.money -= sum;
                    audio::ui(Snd::Cash);
                    if let Some(f) = self.duel.foes.get_mut(&id) {
                        f.mode = Mode::Leave;
                    }
                    self.note(tr("Parayı alıp uzaklaştı. Sana dokunmadı.", "They took the money and left. You are unharmed."));
                }
            }
            return;
        }
        self.duel.wait -= dt;
        if self.duel.wait > 0.0 {
            return;
        }
        self.duel.wait = 20.0;
        let hours = self.hours();
        let quiet = self.room.is_none() && self.riding.is_none() && self.script.is_none() && self.job.is_none() && self.wanted == 0 && self.film.is_none() && !self.mate.with && !self.folk.talking();
        let dark = !(4.0..22.5).contains(&self.hour);
        if !quiet || !dark || hours - self.duel.robbed < 60.0 || self.me.hp < 50.0 || !self.rng.chance(0.12) {
            return;
        }
        let (i, j) = crate::world::World::cell_of(self.me.pos.xz());
        if !matches!(self.world.zone.at(crate::world::ci(i, j)), crate::world::Zone::Old | crate::world::Zone::Industry | crate::world::Zone::Port) {
            return;
        }
        self.accost_at_night(hours);
    }
    fn accost_at_night(&mut self, hours: f32) {
        let me = self.me.pos;
        let bodies = &self.bodies;
        let Some(p) = self
            .people
            .iter_mut()
            .filter(|p| p.mind == Mind::Walk && p.dress == Dress::Civil && !p.inside && !bodies.get(p.body).is_some_and(|b| b.female))
            .filter(|p| (3.0..24.0).contains(&(p.pos - me).len()))
            .min_by(|a, b| (a.pos - me).len().total_cmp(&(b.pos - me).len()))
        else {
            return;
        };
        let mut f = Fighter::new(Mode::Fight, 0.3);
        (f.began, f.was, f.cool) = (true, p.mind, 7.0);
        p.mind = Mind::Brawl;
        p.anim.phone = 0.0;
        let id = p.id;
        self.duel.foes.insert(id, f);
        self.duel.robbed = hours;
        self.speak_line(tr("Yabancı", "Stranger").into(), ["Cüzdanı çıkar, kimsenin canı yanmasın.".into(), "Get your wallet out and nobody gets hurt.".into()]);
    }
    #[cfg(feature = "probe")]
    pub fn probe_fight(&mut self, what: &str, k: f32) {
        match what {
            "all" => self.duel.me.known = u32::MAX,
            "rob" => self.accost_at_night(self.hours()),
            "foe" => {
                // Somebody right in front of him, ready or only standing there.
                let id = self.next_id();
                let mut p = Person::new(id, Dress::Civil, 8, self.me.pos + heading(self.me.look.x) * 1.5, self.bodies.len());
                (p.inside, p.mind, p.yaw) = (self.room.is_some(), Mind::Brawl, self.me.look.x + PI);
                let mut f = Fighter::new(if k > 0.0 { Mode::Fight } else { Mode::Coach }, k);
                (f.was, f.began) = (Mind::Walk, true);
                if k < 0.0 {
                    p.mind = Mind::Stand;
                    return self.people.push(p);
                }
                self.people.push(p);
                self.duel.foes.insert(id, f);
            }
            "do" => {
                let t = self.in_front(2.5);
                if let Some(b) = TECHS.get(k as usize) {
                    self.throw_blow(ME, b.blow, t);
                }
            }
            "take" => {
                let id = self.rival();
                if let (Some(b), Some(id)) = (TECHS.get(k as usize), id) {
                    self.throw_blow(id, b.blow, Some(ME));
                }
            }
            _ => {
                println!("  me poise {:.2} hp {:.0} down {:.1} wanted {} last {:?} score {:?}", self.duel.me.poise, self.me.hp, self.duel.me.down, self.wanted, self.duel.last, self.duel.score);
                println!(
                    "  me guard {} raise {:.2} act {:?} free {} weapon {} bout {:.2} squared {} rooted {}",
                    self.duel.me.guard,
                    self.duel.me.raise,
                    self.duel.me.act,
                    self.duel.me.free(),
                    self.me.weapon,
                    self.me.anim.bout.guard,
                    self.squared(),
                    self.rooted()
                );
                for (id, f) in &self.duel.foes {
                    println!("    raise {:.2} act {:?} stun {:.2} held {}", f.raise, f.act, f.stun, f.held);
                    println!(
                        "  {id}: {:?} hp {:.0} poise {:.2} falls {} yields {} at {:?}",
                        f.mode,
                        self.people.iter().find(|p| p.id == *id).map_or(0.0, |p| p.hp),
                        f.poise,
                        f.falls,
                        f.yields,
                        self.spot_of(*id).map(|p| (p.0 - self.me.pos).len())
                    );
                }
            }
        }
    }
}

/// Balance of both, small and low on the screen.
pub fn panel(u: &mut Ui, g: &Game, [w, h]: [f32; 2]) {
    let Some(id) = g.rival().filter(|_| g.me.weapon == 0) else { return };
    let Some(f) = g.duel.foes.get(&id).filter(|f| f.mode != Mode::Coach) else { return };
    let name = g.people.iter().find(|p| p.id == id).map(|p| g.called(p)).unwrap_or_default();
    let ring = f.mode == Mode::Match;
    let name = if ring { tr("Rakip", "Opponent").to_string() } else { name };
    let rows = [("Selim", g.duel.me.poise, 0usize), (name.as_str(), f.poise, 1)];
    let (x, y) = (w * 0.5 - 170.0, h - 204.0);
    for (i, (n, v, side)) in rows.into_iter().enumerate() {
        let x = x + i as f32 * 180.0;
        u.rect(x, y, 160.0, 36.0, fade(PAPER, 0.94));
        u.text(Font::Tiny, x + 10.0, y + 5.0, n, INK);
        if ring {
            u.right(Font::Label, x + 150.0, y + 2.0, &g.duel.score.at(side).to_string(), INK);
        }
        u.rect(x + 10.0, y + 25.0, 140.0, 5.0, fade(INK, 0.16));
        u.rect(x + 10.0, y + 25.0, 140.0 * v.clamp(0.0, 1.0), 5.0, if v < 0.35 { OXIDE } else { MOSS });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_follows_the_list() {
        for (i, t) in TECHS.iter().enumerate() {
            assert_eq!(t.blow as usize, i);
            assert!(t.at > 0.1 && t.at < 0.8 && t.gap < t.reach, "{:?}", t.blow);
        }
        for (a, _) in ARTS {
            assert!(TECHS.iter().filter(|t| t.art == Some(a)).count() >= 2, "{a:?}");
        }
    }
    #[test]
    fn blows_end_on_the_other_body() {
        for t in TECHS.iter().filter(|t| t.poise > 0.0 && !t.blow.throws()) {
            let aim = v3(0.0, t.high, -(t.gap - 0.13));
            let s = moves(t.blow, t.at, aim);
            let near = s.hands.iter().chain(&s.feet).filter(|h| h.1 > 0.9).map(|h| (Xf::axis(UP, s.spin).dir(h.0) - aim).len()).fold(9.0f32, f32::min);
            assert!(near < 0.2, "{:?} misses by {near}", t.blow);
            // Everybody is back in their stance at the end.
            let end = moves(t.blow, 1.0, aim);
            assert!(end.hands.iter().chain(&end.feet).all(|h| h.1 < 0.01) && end.twist.abs() < 0.05, "{:?}", t.blow);
        }
    }
    #[test]
    fn the_thrown_land_on_their_backs() {
        for t in TECHS.iter().filter(|t| t.blow.throws()) {
            let (at, s) = flight(t.blow, 1.0);
            assert!((wrap_angle(s.tumble) - PI * 0.5).abs() < 0.02 && s.low > 0.99 && s.lift.abs() < 0.01, "{:?} {s:?}", t.blow);
            assert!(at.len() > 0.5);
            let start = flight(t.blow, t.at).1;
            assert!(start.tumble.abs() < 0.01 && start.low < 0.01);
        }
    }
}
