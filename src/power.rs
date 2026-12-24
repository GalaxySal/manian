//! Batteries of the phone and the laptop: how long they last, what fills them and the leads that carry the current.
use crate::audio::{self, Snd};
use crate::cars::BIKE;
use crate::desk::{Desk, Pen, Power};
use crate::frost::Look;
use crate::game::Game;
use crate::interior::{Fit, soft};
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared, rgb};
use crate::phone::{Sheet, Tap};
use crate::render::{Object, Scene};
use crate::rig::GEAR;
use crate::tex;
use crate::ui::{Font, fade, icon, tr};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Seconds of play in an hour of the game.
pub const HOUR: f32 = 120.0;
/// How far a phone in the hand can be carried from the socket.
const REACH: f32 = 1.7;
/// Hours a car takes, and what a pocket battery gives in one.
const CAR: f32 = 2.5;
const POCKET: f32 = 0.8;
/// A quick charger hurries this far and takes three fifths of the time for it.
const BRISK: f32 = 0.8;
const SHARE: f32 = 0.6;
/// The saver leaves this much of the use.
const SPARED: f32 = 0.68;
/// Health lost by one full charge, and where it stops.
const WEAR: f32 = 0.0003;
const WORST: f32 = 0.8;
pub const LAMP: [[f32; 3]; 2] = [[1.0, 0.45, 0.08], [0.9, 0.95, 1.0]];

/// Hours a device runs in use and asleep, and hours to fill it by lead, by a quick charger and on the disc.
pub struct Spec {
    pub used: f32,
    pub idle: f32,
    pub fill: f32,
    pub quick: Option<f32>,
    pub disc: Option<f32>,
}
const fn spec(used: f32, days: f32, fill: f32, quick: Option<f32>, disc: Option<f32>) -> Spec {
    Spec { used, idle: days * 24.0, fill, quick, disc }
}
pub const PHONES: [Spec; 5] = [
    spec(10.0, 2.0, 2.0, None, None),
    spec(15.0, 3.0, 2.0, None, None),
    spec(20.0, 4.0, 4.0 / 3.0, Some(2.0 / 3.0), None),
    spec(30.0, 6.0, 1.0, Some(0.5), None),
    spec(26.0, 5.0, 1.0, Some(5.0 / 12.0), Some(0.75)),
];
pub const LAPTOP: Spec = spec(8.0, 5.0, 2.0, Some(1.0), None);

/// Where the current comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Lead,
    Quick,
    Disc,
    Car,
}
#[derive(Clone, Copy)]
pub struct Battery {
    pub charge: f32,
    /// Full charges taken so far.
    pub cycles: f32,
    pub saver: bool,
    /// Warmth from charging, 0 to 1.
    heat: f32,
    /// Share used in an hour, evened out.
    pace: f32,
}
impl Default for Battery {
    fn default() -> Self {
        Self { charge: 1.0, cycles: 0.0, saver: false, heat: 0.0, pace: 0.0 }
    }
}
impl Battery {
    pub fn health(&self) -> f32 {
        (1.0 - self.cycles * WEAR).max(WORST)
    }
    pub fn hot(&self) -> bool {
        self.heat > 0.75
    }
    /// Share gained in an hour when the whole takes `all` hours.
    fn gain(&self, all: f32, quick: bool) -> f32 {
        let slow = if self.hot() { 0.6 } else { 1.0 };
        slow * match (quick, self.charge < BRISK) {
            (false, _) => 1.0 / all,
            (true, true) => BRISK / (SHARE * all),
            (true, false) => (1.0 - BRISK) / ((1.0 - SHARE) * all),
        }
    }
    fn take(&mut self, hours: f32, all: f32, quick: bool) {
        // A step never runs over the point where a quick charger slows down.
        let mut left = hours;
        for end in [if quick { BRISK } else { 1.0 }, 1.0] {
            if self.charge < end && left > 0.0 {
                let g = self.gain(all, quick);
                let t = ((end - self.charge) / g).min(left);
                self.charge = if t < left { end } else { (self.charge + g * t).min(end) };
                self.cycles += g * t;
                left -= t;
            }
        }
    }
    fn lose(&mut self, hours: f32, share: f32) {
        self.charge = (self.charge - share / self.health() * hours).max(0.0);
        self.pace = if self.pace <= 0.0 { share } else { damp(self.pace, share, 3.0, hours.min(0.2)) };
    }
    /// Hours until full.
    pub fn until_full(&self, all: f32, quick: bool) -> f32 {
        let mut b = Self { heat: 0.0, ..*self };
        let mut t = 0.0;
        if quick && b.charge < BRISK {
            t += (BRISK - b.charge) / b.gain(all, true);
            b.charge = BRISK;
        }
        t + (1.0 - b.charge) / b.gain(all, quick)
    }
    /// Hours left at the present use.
    pub fn left(&self, share: f32) -> f32 {
        self.charge * self.health() / share.max(1e-4)
    }
}
/// A length of time as one would say it.
pub fn span(h: f32) -> String {
    let m = (h * 60.0).round().max(1.0) as u32;
    let (d, h, m) = (m / 1440, m / 60, m % 60);
    match (d, h, m) {
        (2.., ..) => format!("{d} {}", tr("gün", "days")),
        (_, 0, _) => format!("{m} {}", tr("dk", "min")),
        (_, _, 0) => format!("{h} {}", tr("saat", "h")),
        _ => format!("{h} {} {m} {}", tr("saat", "h"), tr("dk", "min")),
    }
}
pub type Use = ([&'static str; 2], f32);

/// What feeds the devices.
pub struct Mains {
    pub laptop: Battery,
    pub phone: Battery,
    /// The laptop's own adapter is in its side.
    pub lead: bool,
    /// He owns a magnetic disc, and the phone lies on it.
    pub disc: bool,
    pub on_disc: bool,
    /// Hours slept that the phone and the laptop have yet to live through.
    pub slept: [f32; 2],
    held: f32,
    kit: [Shared; 6],
}
const PLUG: usize = 0;
const LOOSE: usize = 1;
const CORD: usize = 2;
const TIP: usize = 3;
const DISC: usize = 4;
const DOT: usize = 5;
impl Mains {
    pub fn new() -> Self {
        let up = |m: &Mesh| Rc::new(m.upload());
        let mut dot = Mesh::default();
        dot.boxed(tex::FLAT, Xf::ID, v3(1.0, 1.0, 1.0), 1.0, PAINT);
        let mut cord = Mesh::default();
        cord.tube(tex::FLAT, &[(V3::default(), 1.0), (v3(0.0, 0.0, 1.0), 1.0)], 7, PALE, false);
        let mut tip = Mesh::default();
        soft(&mut tip, tex::FLAT, Xf::at(v3(0.0, 0.0, 0.0085)), v3(0.0052, 0.0033, 0.0085), 0.003, PALE);
        soft(&mut tip, tex::FLAT, Xf::at(v3(0.0, 0.0, -0.002)), v3(0.0042, 0.0013, 0.003), 0.0012, rgb(0.75, 0.76, 0.78, 0.9));
        Self {
            laptop: Battery::default(),
            phone: Battery { charge: 0.86, ..Battery::default() },
            lead: true,
            disc: false,
            on_disc: false,
            slept: [0.0; 2],
            held: 0.0,
            kit: [up(&adapter(true)), up(&adapter(false)), up(&cord), up(&tip), up(&disc()), up(&dot)],
        }
    }
}
const PALE: [u8; 4] = [236, 236, 233, 150];
/// The disc that takes hold of a phone from behind, with its lead running off the back.
pub fn disc() -> Mesh {
    let mut m = Mesh::default();
    let o = |y: f32| UP * y;
    m.tube(tex::FLAT, &[(o(0.0), 0.0), (o(0.0), 0.0285), (o(0.0052), 0.029), (o(0.006), 0.0282), (o(0.006), 0.0262)], 36, rgb(0.72, 0.7, 0.66, 0.85), false);
    m.tube(tex::FLAT, &[(o(0.006), 0.0262), (o(0.0063), 0.0258), (o(0.0063), 0.0)], 36, [238, 236, 230, 90], false);
    m.tube(tex::FLAT, &[(o(0.0065), 0.0118), (o(0.0065), 0.0098)], 28, rgb(0.55, 0.3, 0.22, 0.5), false);
    let lead: Vec<(V3, f32)> = (0..=10).map(|k| k as f32 / 10.0).map(|t| (v3(0.02 * (t * 5.0).sin() * t, 0.003, -0.028 - 0.1 * t), 0.0018)).collect();
    m.tube(tex::FLAT, &lead, 6, PALE, true);
    m
}
/// Plug, thick lead, box and thin lead of the laptop's adapter, in the laptop's own frame.
fn adapter(on: bool) -> Mesh {
    let mut m = Mesh::default();
    let (black, soot) = (rgb(0.05, 0.055, 0.06, 0.45), rgb(0.075, 0.08, 0.088, 0.3));
    soft(&mut m, tex::FLAT, Xf::at(v3(-0.496, 0.163, -0.179)), v3(0.019, 0.02, 0.015), 0.006, black);
    let run = |m: &mut Mesh, p: [V3; 4], r: f32| {
        let path: Vec<(V3, f32)> = (0..=18)
            .map(|k| {
                let t = k as f32 / 18.0;
                let [a, b, c, d] = p;
                let (x, y, z) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
                (x.lerp(y, t).lerp(y.lerp(z, t), t), r)
            })
            .collect();
        m.tube(tex::FLAT, &path, 8, black, true);
    };
    run(&mut m, [v3(-0.496, 0.145, -0.176), v3(-0.5, -0.02, -0.176), v3(-0.46, 0.006, -0.12), v3(-0.39, 0.011, -0.137)], 0.0034);
    soft(&mut m, tex::FLAT, Xf::at(v3(-0.34, 0.0135, -0.137)), v3(0.051, 0.013, 0.023), 0.007, soot);
    m.boxed(tex::FLAT, Xf::at(v3(-0.352, 0.0267, -0.137)), v3(0.02, 0.0002, 0.009), 1.0, rgb(0.2, 0.21, 0.23, 0.3));
    let end = if on { v3(-0.19, 0.008, -0.085) } else { v3(-0.206, 0.004, -0.139) };
    run(&mut m, [v3(-0.29, 0.011, -0.137), v3(-0.25, 0.001, -0.139), v3(-0.225, 0.003, -0.13), end], 0.0019);
    let f = Xf { t: end + v3(0.006, 0.0, 0.0), x: v3(0.0, 0.0, 1.0), y: UP, z: v3(-1.0, 0.0, 0.0) };
    soft(&mut m, tex::FLAT, f, v3(0.0052, 0.0034, 0.009), 0.003, black);
    m
}

impl Game {
    pub fn phone_spec(&self) -> &'static Spec {
        PHONES.get(self.pocket.model).unwrap_or(&PHONES[0])
    }
    /// Whether the sockets around him carry current.
    pub fn live(&self) -> bool {
        self.no_supply(Fit::Tower).is_none()
    }
    /// What fills the phone right now.
    pub fn phone_source(&self) -> Option<Source> {
        if self.cell.plug.is_some() {
            return self.live().then_some(match () {
                () if self.mains.on_disc => Source::Disc,
                () if self.pocket.quick && self.phone_spec().quick.is_some() => Source::Quick,
                () => Source::Lead,
            });
        }
        if self.docked() {
            return Some(Source::Disc);
        }
        self.riding_car().is_some_and(|c| c.car.kind != BIKE).then_some(Source::Car)
    }
    pub fn laptop_source(&self) -> Option<Source> {
        (self.mains.lead && self.live()).then_some(if self.pocket.quick { Source::Quick } else { Source::Lead })
    }
    /// What the phone spends in an hour, piece by piece.
    pub fn phone_uses(&self) -> Vec<Use> {
        let s = self.phone_spec();
        let k = (1.0 - 0.1 * self.runs(crate::rollout::PHONE)) * if self.mains.phone.saver { SPARED } else { 1.0 };
        let whole = 1.0 / s.used - 1.0 / s.idle;
        let (on, idle) = (self.cell.on, ["Bekleme ve bağlantı", "Standby and network"]);
        let mut v = vec![(idle, 1.0 / s.idle)];
        let mut add = |yes: bool, name: [&'static str; 2], part: f32| {
            if yes {
                v.push((name, whole * part));
            }
        };
        add(on, ["Ekran", "Screen"], 0.78);
        add(on, ["Uygulamalar", "Apps"], 0.22);
        add(self.cell.lens.is_some(), ["Kamera", "Camera"], 0.45);
        add(self.cell.tune > 0, ["Radyo", "Radio"], 0.4);
        add(self.cell.call.is_some(), ["Arama", "Call"], 0.3);
        add(self.way.is_some(), ["Yol tarifi", "Directions"], 0.12);
        v.iter().map(|(n, x)| (*n, x * k)).collect()
    }
    pub fn laptop_uses(&self, power: Power, cpu: f32) -> Vec<Use> {
        let whole = 1.0 / LAPTOP.used - 1.0 / LAPTOP.idle;
        let k = if self.mains.laptop.saver { SPARED } else { 1.0 };
        let mut v = Vec::new();
        if power != Power::Off {
            v.push((["Bekleme", "Standby"], 1.0 / LAPTOP.idle));
        }
        if self.rig.on && !self.rig.tower && power != Power::Off {
            v.push((["Ekran", "Screen"], whole * 0.6 * k));
            v.push((["İşlemci", "Processor"], whole * (0.36 + cpu * 0.02) * k));
        }
        let gear = self.rig.owned.iter().take(GEAR.len()).filter(|o| **o).count() as f32;
        if self.rig.lit && gear > 0.0 && power != Power::Off {
            v.push((["Işıklı donanım", "Lit gear"], 0.006 * gear * self.rig.level));
        }
        v
    }
    pub fn phone_words(&self) -> String {
        let (b, s) = (&self.mains.phone, self.phone_spec());
        let source = self.phone_source();
        if let Some(src) = source.filter(|_| b.charge < 1.0) {
            let (all, quick) = hours(s, src);
            return format!("{} {}", span(b.until_full(all, quick)), tr("sonra dolu", "until full"));
        }
        if source.is_some() {
            return tr("Dolu", "Full").into();
        }
        format!("{} {}", tr("yaklaşık", "about"), span(b.left(self.phone_uses().iter().map(|u| u.1).sum())))
    }
    pub fn laptop_words(&self, power: Power, cpu: f32) -> String {
        let b = &self.mains.laptop;
        match self.laptop_source() {
            Some(_) if b.charge >= 1.0 => tr("Dolu, prizde", "Full, plugged in").into(),
            Some(src) => {
                let (all, quick) = hours(&LAPTOP, src);
                format!("{} {}", span(b.until_full(all, quick)), tr("sonra dolu", "until full"))
            }
            None => format!("{} {}", tr("yaklaşık", "about"), span(b.left(self.laptop_uses(power, cpu).iter().map(|u| u.1).sum()))),
        }
    }
    /// Why the phone does not fill as fast as it might.
    pub fn slow_why(&self) -> Option<[&'static str; 2]> {
        let src = self.phone_source()?;
        let can = self.phone_spec().quick.is_some();
        match src {
            _ if self.mains.phone.hot() => Some(["Telefon ısındı, şarj yavaşladı", "The phone is warm, charging has slowed"]),
            Source::Lead if self.pocket.quick && !can => Some(["Bu telefon hızlı şarjı desteklemiyor", "This phone can't charge fast"]),
            Source::Lead if can => Some(["Hızlı şarj için hızlı şarj aleti gerekiyor", "Fast charging needs the fast charger"]),
            _ => None,
        }
    }

    /// Runs both batteries for a stretch of game time.
    pub fn run_mains(&mut self, h: f32) {
        // A phone in the hand stays on its lead as far as the lead goes; nobody leaves the house without it.
        if let Some(i) = self.cell.plug {
            let at = self.room.as_ref().and_then(|r| r.fixtures.get(i).filter(|f| matches!(f.kind, Fit::Charger | Fit::Socket)).map(|f| r.frame.point(f.pos)));
            // Another floor or another building is far whatever he holds.
            let gone = |p: V3| (p.y - self.me.pos.y).abs() > 2.2 || (p - self.me.pos).xz().len() > 16.0;
            let far = at.is_none_or(|p| gone(p) || self.cell.on && (self.mains.on_disc || (p - self.me.pos).xz().len() > REACH));
            if far {
                (self.cell.plug, self.mains.on_disc) = (None, false);
                if at.is_some() {
                    audio::ui(Snd::Click);
                }
            }
        }
        self.run_clips();
        let (spec, source) = (self.phone_spec(), self.phone_source());
        let warm = self.utility.warmth > 28.0 && self.room.is_some();
        let share: f32 = self.phone_uses().iter().map(|u| u.1).sum();
        let was = self.mains.phone.charge;
        let b = &mut self.mains.phone;
        let glow = match source {
            Some(s) if b.charge < 1.0 => f32::from(s != Source::Lead) * 0.3 + 0.3 + f32::from(self.cell.on) * 0.3 + f32::from(warm) * 0.2,
            _ => 0.0,
        };
        b.heat = damp(b.heat, glow, 4.0, h.min(0.5));
        match source {
            Some(s) => {
                let (all, quick) = hours(spec, s);
                b.take(h, all, quick);
                if b.charge >= 1.0
                    && let Some(k) = &mut self.pocket.bank
                {
                    // A full phone passes the current on.
                    *k = (*k + h * 0.5).min(1.0);
                }
                self.pocket.feeding = false;
            }
            None => {
                b.lose(h, share);
                if let Some(k) = &mut self.pocket.bank {
                    self.pocket.feeding = *k > 0.0 && b.charge < if self.pocket.feeding { 0.8 } else { 0.2 };
                    if self.pocket.feeding {
                        let step = (POCKET * h).min(*k);
                        b.charge = (b.charge + step).min(1.0);
                        *k -= step;
                    }
                }
            }
        }
        let now = b.charge;
        let helped = self.pocket.bank.is_some_and(|k| k > 0.0);
        for (at, said) in [(0.2, ["Telefonun pili %20'nin altında.", "Your phone is below 20 percent."]), (0.05, ["Telefonun pili bitiyor.", "Your phone is almost empty."])] {
            if was > at && now <= at && !helped && !self.cell.silent {
                audio::ui(Snd::Tick);
                self.note(tr(said[0], said[1]));
            }
        }
    }
    pub fn run_laptop(&mut self, h: f32, power: Power, cpu: f32) {
        let share = self.laptop_uses(power, cpu).iter().map(|u| u.1).sum();
        let source = self.laptop_source();
        let b = &mut self.mains.laptop;
        match source {
            Some(s) => {
                let (all, quick) = hours(&LAPTOP, s);
                b.take(h, all, quick);
            }
            None => b.lose(h, share),
        }
    }
    /// The lead at the laptop's side goes in or out.
    pub fn turn_lead(&mut self, at: V3) {
        self.reach_lead(at);
        self.mains.lead = !self.mains.lead;
        audio::ui(Snd::Click);
        if self.mains.lead && !self.live() {
            self.note(tr("Prizde elektrik yok.", "There is no power in the socket."));
        }
    }
    pub fn lead_label(&self) -> &'static str {
        if self.mains.lead { tr("Adaptörü çıkar", "Unplug the adapter") } else { tr("Adaptörü tak", "Plug the adapter in") }
    }
    /// Puts the phone on its lead or on the disc, or takes it off again.
    pub fn plug_phone(&mut self, i: usize, disc: bool, at: V3) {
        self.reach_lead(at);
        if self.cell.plug.take().is_some() {
            self.mains.on_disc = false;
            audio::play(Snd::Click, at, 0.5);
            return;
        }
        (self.cell.plug, self.mains.on_disc) = (Some(i), disc);
        audio::play(if disc { Snd::Switch } else { Snd::Click }, at, 0.7);
        let Some(src) = self.phone_source() else {
            self.note(tr("Prizde elektrik yok.", "There is no power in the socket."));
            return;
        };
        let how = match src {
            Source::Quick => tr("Hızlı şarj", "Fast charging"),
            Source::Disc => tr("Mıknatıslı şarj", "Magnetic charging"),
            _ => tr("Şarj oluyor", "Charging"),
        };
        let why = self.slow_why().map_or(String::new(), |w| format!(". {}", tr(w[0], w[1])));
        self.note(format!("{how}, {}{why}", self.phone_words()));
    }

    /// A lead sagging from the socket to wherever its end is.
    fn hang_lead(&self, out: &mut Vec<Object>, a: V3, b: V3, low: f32, into: V3) {
        const N: usize = 14;
        let end = b - into * 0.017;
        let (p, q) = (a - UP * 0.16, end - into * 0.09);
        let at = |t: f32| {
            let (x, y, z) = (a.lerp(p, t), p.lerp(q, t), q.lerp(end, t));
            let c = x.lerp(y, t).lerp(y.lerp(z, t), t);
            v3(c.x, c.y.max(low), c.z)
        };
        let mut push = |k: usize, xf: Xf| {
            if let Some(m) = self.mains.kit.get(k) {
                out.push(Object { mesh: m.clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
        };
        for k in 0..N {
            let (c, d) = (at(k as f32 / N as f32), at((k + 1) as f32 / N as f32));
            let z = (d - c).norm();
            let x = (if z.y.abs() > 0.95 { v3(1.0, 0.0, 0.0) } else { UP }).cross(z).norm();
            push(CORD, Xf { x: x * 0.0021, y: z.cross(x) * 0.0021, z: z * ((d - c).len() + 0.0006), t: c });
        }
        let z = into * -1.0;
        let x = (if z.y.abs() > 0.95 { v3(1.0, 0.0, 0.0) } else { UP }).cross(z).norm();
        push(TIP, Xf { x, y: z.cross(x), z, t: b });
    }
    /// The phone's lead in the player's hand, `port` being the foot of the phone and `into` the way in.
    pub fn draw_held_lead(&self, s: &mut Scene, port: V3, into: V3) {
        if let Some((a, _)) = self.cell.plug.filter(|_| self.cell.on).and_then(|i| self.lead_at(i)) {
            let low = self.me.pos.y + 0.012;
            self.hang_lead(&mut s.indoor, a, port, low, into);
        }
    }
    /// World places of a charger's plug and of the frame the phone lies in.
    fn lead_at(&self, i: usize) -> Option<(V3, Xf)> {
        let r = self.room.as_ref()?;
        let f = r.fixtures.get(i).filter(|f| matches!(f.kind, Fit::Charger | Fit::Socket))?;
        Some((r.frame.point(f.lamp), r.frame.then(Xf::yaw(f.yaw, f.pos))))
    }
    /// Leads, disc and the phone wherever there is a charger in the room.
    pub fn draw_chargers(&self, s: &mut Scene) {
        let Some(r) = &self.room else { return };
        for i in 0..r.fixtures.len() {
            let Some((a, flat)) = self.lead_at(i).filter(|p| (p.0 - self.cam.t).len() < 7.0) else { continue };
            let mine = self.cell.plug == Some(i);
            let away = r.fixtures.get(i).is_some_and(|f| f.kind == Fit::Socket);
            if away && !mine || self.clips.bag && self.desk_charger(i) {
                continue;
            }
            self.draw_head(&mut s.indoor, a);
            let stands = self.stands(i);
            let propped = mine && self.mains.on_disc && !self.cell.on;
            if stands {
                self.draw_stand(&mut s.indoor, Xf { t: flat.t - UP * 0.0035, ..flat }, propped);
            }
            let own = self.own_room() && self.mains.disc && !stands;
            let rise = if own && self.phone_spec().disc.is_some() { 0.0066 } else { 0.0 };
            if own && let Some(m) = self.mains.kit.get(DISC) {
                let f = flat.then(Xf::at(v3(0.0, -0.0035, -0.012)));
                s.indoor.push(Object { mesh: m.clone(), xf: f, tint: [1.0; 4], shadow: false, emissive: 0.0 });
            }
            if mine && !self.cell.on && !(stands && propped) {
                self.lay_phone(s, Xf { t: flat.t + UP * rise, ..flat });
            }
            if !(mine && self.cell.on) {
                // The lead runs into the phone's foot, or its end waits beside the disc.
                let (port, into) = if mine && !self.mains.on_disc { (v3(0.0, 0.003 + rise, 0.077), v3(0.0, 0.0, -1.0)) } else { (v3(0.052, 0.0, 0.05), v3(-0.35, 0.0, -0.94)) };
                self.hang_lead(&mut s.indoor, a, flat.point(port), flat.t.y, flat.dir(into));
            }
        }
    }
    /// Adapter and leads of the laptop with the little lamp at its tip.
    pub fn draw_adapter(&self, s: &mut Scene, f: Xf) {
        if let Some(m) = self.mains.kit.get(if self.mains.lead { PLUG } else { LOOSE }) {
            s.indoor.push(Object { mesh: m.clone(), xf: f, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
        if let Some(dot) = self.mains.kit.get(DOT).filter(|_| self.laptop_source().is_some()) {
            let [r, g, b] = LAMP.at(usize::from(self.mains.laptop.charge >= 0.995));
            let xf = f.then(Xf::at(v3(-0.186, 0.0117, -0.085))).scaled(v3(0.0014, 0.0008, 0.0028));
            s.indoor.push(Object { mesh: dot.clone(), xf, tint: [r, g, b, 1.0], shadow: false, emissive: 2.2 });
        }
    }

    /// A phone of the wanted model, both charges, and everything that fills them if asked.
    #[cfg(feature = "probe")]
    pub fn probe_power(&mut self, model: usize, charge: [f32; 2], all: bool) {
        self.take_gadget(crate::game::Buy::Handset(model));
        (self.mains.phone.charge, self.mains.laptop.charge) = (charge[0], charge[1]);
        (self.pocket.quick, self.mains.disc, self.mains.lead) = (all, all, false);
        self.pocket.bank = all.then_some(1.0);
    }
    #[cfg(feature = "probe")]
    pub fn probe_fuse(&mut self) {
        for f in self.room.iter_mut().flat_map(|r| &mut r.fixtures).filter(|f| f.kind == Fit::Fuse) {
            f.on = !f.on;
        }
    }
    /// Loads a save from before the batteries, with a fast charger bought for the first phone.
    #[cfg(feature = "probe")]
    pub fn probe_old_power(&mut self) {
        self.pocket = crate::gadgets::Pocket { quick: true, ..Default::default() };
        let (mut m, had) = (self.save(), self.me.money);
        m.remove("power");
        let ok = self.load(&m);
        println!("  old save {ok}: money {had} to {}, quick {}, laptop {}, lead {}", self.me.money, self.pocket.quick, self.mains.laptop.charge, self.mains.lead);
    }
    #[cfg(feature = "probe")]
    pub fn supply_note(&self) -> String {
        format!("{:?} {:?}", self.phone_source(), self.laptop_source())
    }
    pub fn save_mains(&self, m: &mut BTreeMap<String, String>) {
        let p = &self.mains;
        let bit = |b: bool| u8::from(b);
        m.insert("power".into(), format!("{} {} {} {} {} {} {}", p.phone.cycles, bit(p.phone.saver), p.laptop.charge, p.laptop.cycles, bit(p.laptop.saver), bit(p.lead), bit(p.disc)));
    }
    pub fn load_mains(&mut self, m: &BTreeMap<String, String>) {
        let p = &mut self.mains;
        (p.laptop, p.phone, p.lead, p.disc, p.on_disc) = (Battery::default(), Battery { charge: p.phone.charge, ..Battery::default() }, true, false, false);
        if let [worn, spare, charge, tired, save, lead, disc] = crate::config::list(m, "power")[..] {
            (p.phone.cycles, p.phone.saver) = (worn.max(0.0), spare > 0.5);
            (p.laptop.charge, p.laptop.cycles, p.laptop.saver) = (charge.clamp(0.0, 1.0), tired.max(0.0), save > 0.5);
            (p.lead, p.disc) = (lead > 0.5, disc > 0.5);
        } else if self.pocket.quick && self.phone_spec().quick.is_none() {
            // The fast charger once hurried every phone; whoever bought it for one it no longer suits gets the money back.
            self.pocket.quick = false;
            self.me.money += crate::gadgets::QUICK;
        }
    }
    /// The button beside a device: counts one press however long it is held.
    pub fn pressed_beside(&mut self, down: bool, dt: f32) -> bool {
        let first = down && self.mains.held <= 0.0;
        self.mains.held = if down { self.mains.held + dt.max(1e-3) } else { 0.0 };
        first
    }
}
/// Hours a full charge takes from a source, and whether it hurries at first.
fn hours(s: &Spec, src: Source) -> (f32, bool) {
    match src {
        Source::Lead => (s.fill, false),
        Source::Quick => (s.quick.unwrap_or(s.fill), s.quick.is_some()),
        Source::Disc => (s.disc.unwrap_or(s.fill), s.disc.is_some()),
        Source::Car => (CAR, false),
    }
}

impl Desk {
    fn laptop_power(&self) -> Power {
        if self.here { self.away.0 } else { self.power }
    }
    fn laptop_load(&self) -> f32 {
        let [a, _] = &self.pulse;
        a.now().cpu
    }
    /// Runs the laptop on its battery and cuts what has no current.
    pub fn run_supply(&mut self, g: &mut Game, dt: f32) {
        let was = g.mains.laptop.charge;
        let slept = std::mem::take(&mut g.mains.slept[1]);
        g.run_laptop(dt / HOUR + slept, self.laptop_power(), self.laptop_load());
        let now = g.mains.laptop.charge;
        if g.rig.on && !g.rig.tower && self.power == Power::Up {
            for (at, said) in [
                (0.2, ["Pil %20'nin altında. Adaptörü tak.", "Battery below 20 percent. Plug the adapter in."]),
                (0.05, ["Pil bitmek üzere. Açık işlerin saklanır.", "Battery almost empty. Your work will be kept."]),
            ] {
                if was > at && now <= at {
                    self.said = Some((said, 6.0));
                    audio::ui(Snd::Tick);
                }
            }
        }
        let dead = if self.here { !g.live() && g.at_tower() } else { now <= 0.0 && g.laptop_source().is_none() };
        if dead && self.power != Power::Off {
            self.keep_note();
            self.power = Power::Off;
            audio::ui(Snd::Switch);
            if self.here && g.rig.on {
                g.note(tr("Elektrik gitti, bilgisayar kapandı.", "The power went and the computer shut off."));
            }
        }
        if self.here && now <= 0.0 && g.laptop_source().is_none() {
            self.away.0 = Power::Off;
        }
    }
    /// Whether the machine he sits at has anything to run on.
    pub fn starved(&self, g: &Game) -> bool {
        if self.here { !g.live() } else { g.mains.laptop.charge <= 0.0 && g.laptop_source().is_none() }
    }
    pub fn no_current(&self, p: &mut Pen, g: &Game) {
        // A dead laptop still has a spark for its sign; a monitor without mains has nothing.
        if self.here || !self.starved(g) || !g.rig.on {
            return;
        }
        let (w, h) = (crate::desk::W, crate::desk::H);
        let red = [214, 92, 58, 255];
        p.u.round([w * 0.5 - 46.0, h * 0.4 - 23.0, 92.0, 46.0], 10.0, red);
        p.u.round([w * 0.5 - 42.0, h * 0.4 - 19.0, 84.0, 38.0], 7.0, [4, 5, 7, 255]);
        p.u.round([w * 0.5 + 48.0, h * 0.4 - 9.0, 6.0, 18.0], 2.0, red);
        p.u.round([w * 0.5 - 38.0, h * 0.4 - 15.0, 9.0, 30.0], 3.0, red);
        p.u.mid(Font::Text, w * 0.5, h * 0.5, tr("Pil bitti, adaptörü tak", "Battery empty, plug the adapter in"), [176, 186, 194, 255]);
    }
    /// The battery on the taskbar; the big computer has none.
    pub fn draw_cell(&self, p: &mut Pen, g: &Game, x: f32, y: f32) {
        if self.here {
            return;
        }
        let (ink, b) = (p.look.ink, &g.mains.laptop);
        let col = if g.laptop_source().is_some() {
            [66, 176, 104, 255]
        } else if b.charge < 0.2 {
            [214, 92, 58, 255]
        } else {
            ink
        };
        p.u.round([x, y - 5.0, 21.0, 11.0], 2.8, fade(ink, 0.35));
        p.u.round([x + 1.5, y - 3.5, (18.0 * b.charge).max(2.5), 8.0], 1.7, col);
        p.u.round([x + 22.0, y - 2.0, 2.0, 5.0], 1.0, fade(ink, 0.5));
    }
    pub fn cell_words(&self, g: &Game) -> String {
        format!("%{:.0}, {}", (g.mains.laptop.charge * 100.0).ceil(), g.laptop_words(self.laptop_power(), self.laptop_load()))
    }
    pub fn supply_line(&self, g: &Game) -> String {
        format!("{}   {} %{:.0}", self.cell_words(g), tr("sağlık", "health"), g.mains.laptop.health() * 100.0)
    }
    /// The settings' section on the battery.
    pub fn battery_page(&self, p: &mut Pen, g: &Game, tap: crate::desk::Tap) {
        if self.here {
            return;
        }
        let Look { ink, dim, .. } = p.look;
        let b = &g.mains.laptop;
        p.heading(tr("Pil", "Battery"));
        let quick = g.laptop_source() == Some(Source::Quick);
        let how = match (g.laptop_source(), g.mains.lead) {
            (Some(_), _) if quick => tr("Hızlı şarj aletinden", "From the fast charger"),
            (Some(_), _) => tr("Kendi adaptöründen", "From its own adapter"),
            (None, true) => tr("Prizde elektrik yok", "No power in the socket"),
            _ => tr("Pilden çalışıyor", "Running on the battery"),
        };
        p.row((icon::POWER, [66, 156, 96, 255]), &self.cell_words(g), how, (&format!("{} %{:.0}", tr("sağlık", "health"), b.health() * 100.0), dim), None);
        p.switch(icon::MOON, tr("Pil tasarrufu", "Battery saver"), &saving(b, LAPTOP.used), b.saver, tap);
        p.label(tr("Şu anki harcama", "Use right now"));
        let uses = g.laptop_uses(self.laptop_power(), self.laptop_load());
        let sum = uses.iter().map(|u| u.1).sum::<f32>().max(1e-5);
        for (n, v) in uses {
            let (x, w) = (p.left() + 24.0, p.wide() - 48.0);
            p.u.text(Font::Small, x, p.y, tr(n[0], n[1]), ink);
            p.u.round([x + 150.0, p.y + 7.0, (w - 220.0) * v / sum, 6.0], 3.0, p.look.tone);
            let part = format!("%{:.0}", v / sum * 100.0);
            let wide = p.u.measure(Font::Small, &part);
            p.u.text(Font::Small, x + w - wide, p.y, &part, dim);
            p.y += 26.0;
        }
        p.y += 10.0;
    }
}
impl Sheet<'_> {
    /// The phone's page on its battery: how much, how long, what takes it and how old it is.
    pub fn battery(&mut self, g: &Game) {
        let b = &g.mains.phone;
        let (ink, dim) = (self.ink(), self.dim());
        let source = g.phone_source();
        self.heading(tr("Pil", "Battery"));
        let c = self.o + v2(159.0, self.y + 74.0);
        let col = if source.is_some() {
            [66, 176, 104, 255]
        } else if b.charge < 0.2 {
            [214, 92, 58, 255]
        } else {
            [70, 150, 146, 255]
        };
        self.u.arc(c, 62.0, 0.0, TAU, 9.0, fade(ink, 0.1));
        self.u.arc(c, 62.0, 0.0, TAU * b.charge.max(0.01), 9.0, col);
        // The head letters have no percent sign that reads well at this size.
        let n = format!("{:.0}", (b.charge * 100.0).ceil());
        let (sign, wide) = (self.u.measure(Font::Label, "%"), self.u.measure(Font::Head, &n));
        let x = c.x - (sign + 3.0 + wide) * 0.5;
        self.u.text(Font::Label, x, c.y - 12.0, "%", dim);
        self.u.text(Font::Head, x + sign + 3.0, c.y - 22.0, &n, ink);
        let how = match source {
            Some(Source::Quick) => tr("Hızlı şarj", "Fast charge"),
            Some(Source::Disc) => tr("Mıknatıslı", "Magnetic"),
            Some(Source::Car) => tr("Araçta", "In the car"),
            Some(Source::Lead) => tr("Şarjda", "Charging"),
            None => tr("Pilde", "On battery"),
        };
        self.u.mid(Font::Small, c.x, c.y + 14.0, how, dim);
        self.y += 150.0;
        self.u.mid(Font::Label, c.x, self.o.y + self.y, &g.phone_words(), ink);
        self.y += 28.0;
        if let Some(w) = g.slow_why() {
            self.label(tr(w[0], w[1]));
        }
        self.switch(icon::MOON, tr("Pil tasarrufu", "Battery saver"), b.saver, Tap::Saver);
        self.label(&saving(b, g.phone_spec().used));
        let uses = g.phone_uses();
        let sum = uses.iter().map(|u| u.1).sum::<f32>().max(1e-5);
        self.label(tr("Şu anki harcama", "Use right now"));
        for (n, v) in uses {
            let o = self.o + v2(24.0, self.y);
            self.u.text(Font::Small, o.x, o.y, tr(n[0], n[1]), ink);
            let part = format!("%{:.0}", v / sum * 100.0);
            let w = self.u.measure(Font::Small, &part);
            self.u.text(Font::Small, o.x + 268.0 - w, o.y, &part, dim);
            self.u.round([o.x, o.y + 22.0, 268.0, 4.0], 2.0, fade(ink, 0.1));
            self.u.round([o.x, o.y + 22.0, (268.0 * v / sum).max(4.0), 4.0], 2.0, col);
            self.y += 36.0;
        }
        self.y += 8.0;
        let health = format!("%{:.0}", b.health() * 100.0);
        self.row((icon::LOVE, col), tr("Pil sağlığı", "Battery health"), &format!("{:.0} {}", b.cycles, tr("tam dolum", "full charges")), (&health, dim), None);
        if let Some(k) = g.pocket.bank {
            self.row((icon::POWER, [66, 156, 96, 255]), tr("Taşınabilir şarj", "Pocket battery"), tr("Pil %20'ye inince devreye girer", "Steps in at 20%"), (&format!("%{:.0}", k * 100.0), dim), None);
        }
    }
}
/// What the saver brings, in hours of use.
pub fn saving(b: &Battery, used: f32) -> String {
    let more = b.charge * b.health() * used * (1.0 / SPARED - 1.0);
    format!("{} {}", tr("Kullanırken kazandırdığı süre:", "Time it adds while in use:"), span(more))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(all: f32, quick: bool, step: f32) -> f32 {
        let (mut b, mut t) = (Battery { charge: 0.0, ..Battery::default() }, 0.0);
        while b.charge < 1.0 && t < 9.0 {
            b.take(step, all, quick);
            t += step;
        }
        t
    }
    #[test]
    fn batteries_keep_their_promises() {
        for s in PHONES.iter().chain([&LAPTOP]) {
            for (all, quick) in [(s.fill, false), (s.quick.unwrap_or(s.fill), s.quick.is_some())] {
                assert!((fill(all, quick, 0.002) - all).abs() < 0.01, "{all}");
                let b = Battery { charge: 0.0, ..Battery::default() };
                assert!((b.until_full(all, quick) - all).abs() < 0.001);
            }
            let (mut b, mut t) = (Battery::default(), 0.0);
            while b.charge > 0.0 {
                b.lose(0.01, 1.0 / s.used);
                t += 0.01;
            }
            assert!((t - s.used).abs() < 0.05, "{t} for {}", s.used);
        }
        // Most of a quick charge comes early.
        let mut b = Battery { charge: 0.0, ..Battery::default() };
        b.take(0.24, 0.4, true);
        assert!(b.charge > 0.79);
        // A night in one step ends full and no more than full.
        b.take(8.0, 0.4, true);
        assert_eq!(b.charge, 1.0);
    }
    #[test]
    fn wear_is_slow_and_stops() {
        let b = |cycles| Battery { cycles, ..Battery::default() }.health();
        assert!((b(100.0) - 0.97).abs() < 1e-4 && b(1e6) == WORST);
    }
}
