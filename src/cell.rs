//! What the phone knows: messages, the bank ledger, calls, charge and the services at the other end.
use crate::agents::Role;
use crate::audio::{self, RATE, Snd};
use crate::cargo::{FIRMS, Record};
use crate::city::Use;
use crate::game::{After, Game};
use crate::interior::Fit;
use crate::math::*;
use crate::ui::tr;
use crate::voice;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

pub type Pair = [String; 2];
const KEEP: usize = 14;

pub struct Text {
    pub who: Pair,
    pub body: Pair,
    pub stamp: String,
    pub read: bool,
    pub at: Option<V2>,
}
pub struct Entry {
    pub why: Pair,
    pub sum: i64,
    pub stamp: String,
}
/// A call being placed: who, seconds so far, and the answer once somebody picks up.
pub struct Call {
    pub who: usize,
    pub time: f32,
    pub answer: Option<[&'static str; 2]>,
}
pub const SERVICES: [[&str; 2]; 3] = [["Kordon Taksi", "Kordon Cabs"], ["Yol Yardım", "Roadside Help"], ["112 Acil", "112 Emergency"]];
const TOW: i64 = 180;
const MEDIC: i64 = 120;
/// Seconds of ringing before an answer.
const RING: f32 = 2.6;

/// Defne's place in the contacts, after every service and firm.
pub const HER: usize = SERVICES.len() + FIRMS.len();

pub fn contact(i: usize) -> &'static str {
    match SERVICES.get(i) {
        Some([a, b]) => tr(a, b),
        None => FIRMS.get(i - SERVICES.len()).map_or(crate::spouse::NAME, |f| f.name),
    }
}

pub struct Cell {
    /// The screen is up.
    pub on: bool,
    /// The camera is running, looking through the player's eyes.
    pub lens: Option<f32>,
    pub inbox: VecDeque<Text>,
    pub ledger: VecDeque<Entry>,
    pub calls: VecDeque<(usize, String)>,
    pub call: Option<Call>,
    /// Station playing on the phone's own speaker, counted from one.
    pub tune: usize,
    pub charge: f32,
    /// The charger fixture the phone lies on.
    pub plug: Option<usize>,
    pub silent: bool,
    pub dark: bool,
    pub wall: usize,
    /// Name of the photograph behind the apps; empty for a painted one.
    pub photo: String,
    pub firms: [Record; 4],
    /// What the next change of the balance is for.
    pub why: Option<Pair>,
    /// Seconds a new message stays on screen while the phone is away.
    pub banner: f32,
    last: i64,
    told: String,
    delay: f32,
    pub cab: Option<V2>,
}
impl Default for Cell {
    fn default() -> Self {
        Self {
            on: false,
            lens: None,
            inbox: VecDeque::new(),
            ledger: VecDeque::new(),
            calls: VecDeque::new(),
            call: None,
            tune: 0,
            charge: 0.86,
            plug: None,
            silent: false,
            dark: false,
            wall: 0,
            photo: String::new(),
            firms: Default::default(),
            why: None,
            banner: 0.0,
            last: 0,
            told: String::new(),
            delay: 9.0,
            cab: None,
        }
    }
}

/// Notes of (hertz, start, length) mixed into a clip.
fn melody(notes: &[(f32, f32, f32)], soft: f32) -> audio::Clip {
    let end = notes.iter().map(|n| n.1 + n.2).fold(0.0, f32::max);
    let out = (0..(end * RATE) as usize).map(|i| {
        let t = i as f32 / RATE;
        notes
            .iter()
            .filter(|n| t >= n.1 && t < n.1 + n.2)
            .map(|(hz, from, len)| {
                let k = (t - from) / len;
                let shape = (k * 60.0).min(1.0) * (-k * soft).exp() * ((1.0 - k) * 12.0).min(1.0);
                ((t * hz * TAU).sin() + (t * hz * 2.0 * TAU).sin() * 0.18) * shape * 0.3
            })
            .sum()
    });
    Arc::new(out.collect())
}

impl Game {
    pub fn stamp(&self) -> String {
        format!("{:02}:{:02}", self.hour as u32, (self.hour.fract() * 60.0) as u32)
    }
    pub fn unread(&self) -> usize {
        self.cell.inbox.iter().filter(|t| !t.read).count()
    }
    /// Network strength in bars, by distance to the nearest settlement.
    pub fn bars(&self) -> usize {
        let p = self.me.pos.xz();
        let near = self.world.places.iter().map(|q| (self.world.node(crate::world::ni(q.node.0, q.node.1)) - p).len() - q.radius).fold(f32::MAX, f32::min);
        if self.me.under {
            0
        } else if near < 0.0 {
            4
        } else {
            [900.0, 2600.0].iter().filter(|d| near < **d).count() + 1
        }
    }
    pub fn receive(&mut self, who: Pair, body: Pair, at: Option<V2>) {
        let stamp = self.stamp();
        self.cell.inbox.push_front(Text { who, body, stamp, read: false, at });
        self.cell.inbox.truncate(KEEP);
        self.cell.banner = 6.0;
        if !self.cell.silent {
            audio::tone(melody(&[(880.0, 0.0, 0.16), (1318.5, 0.09, 0.5)], 5.0));
        }
    }
    pub fn dial(&mut self, who: usize) {
        if self.cell.call.is_none() {
            let stamp = self.stamp();
            self.cell.calls.push_front((who, stamp));
            self.cell.calls.truncate(KEEP);
            self.cell.call = Some(Call { who, time: 0.0, answer: None });
            audio::tone(melody(&[(425.0, 0.15, 1.0)], 0.0));
        }
    }
    pub fn hang_up(&mut self) {
        self.cell.call = None;
        audio::speak(None);
    }
    pub fn fare(&self, to: V2) -> i64 {
        18 + ((to - self.me.pos.xz()).len() * 0.035) as i64
    }
    /// Sends a cab for the player; the answer is the dispatcher's.
    pub fn book_cab(&mut self, to: V2) -> [&'static str; 2] {
        let fare = self.fare(to);
        if self.wanted > 0 {
            return ["Bulunduğunuz sokak polis tarafından kapatılmış.", "The police have closed off your street."];
        }
        if self.riding.is_some() || self.me.swim || self.job.is_some() || self.script.as_ref().is_some_and(|s| s.timer.is_some()) {
            return ["Sizi alabileceğimiz bir yerde değilsiniz.", "You're not somewhere we can pick you up."];
        }
        if self.me.money < fare {
            return ["Kartınızda yeterli bakiye yok.", "There isn't enough money on your card."];
        }
        self.me.money -= fare;
        self.cell.why = Some(SERVICES[0].map(String::from));
        self.cell.cab = Some(to);
        self.after = Some(After::Cab);
        ["Aracınız kapıda.", "Your cab is outside."]
    }
    pub fn cab_ride(&mut self) {
        let Some(to) = self.cell.cab.take() else { return };
        let far = (to - self.me.pos.xz()).len();
        let (kerb, yaw) = self.kerb(if self.world.edges_near(to).is_empty() { self.world.node(crate::agents::road_node(&self.world, to)) } else { to });
        let side = heading(yaw).xz().perp() * 2.6;
        self.me.pos = (kerb + side).at(self.world.ground(kerb + side).0);
        self.me.vel = V3::default();
        self.me.look.x = yaw;
        self.room = None;
        self.people.retain(|p| !p.inside);
        // An hour of the game lasts two minutes.
        self.hour += far * 1.25 / 13.0 / 120.0;
        self.way = None;
        self.focus = self.me.pos;
        audio::play(Snd::CarDoor, self.me.pos, 0.9);
    }
    fn answer(&mut self, who: usize) -> [&'static str; 2] {
        if self.bars() == 0 {
            return ["Şebeke yok.", "No signal."];
        }
        match who {
            0 => match self.way {
                Some(to) => self.book_cab(to),
                None => ["Haritada gideceğiniz yeri işaretleyip tekrar arayın.", "Mark where you're going on the map and call again."],
            },
            1 => self.tow(),
            2 => {
                if self.me.hp >= 95.0 {
                    return ["Durumunuz acil görünmüyor.", "This doesn't sound like an emergency."];
                }
                if self.me.money < MEDIC {
                    return ["Kartınızda yeterli bakiye yok.", "There isn't enough money on your card."];
                }
                self.me.money -= MEDIC;
                self.cell.why = Some(SERVICES[2].map(String::from));
                self.me.hp = 100.0;
                self.blackout = 1.0;
                ["Ekibimiz sizi yerinde tedavi etti.", "Our crew has treated you on the spot."]
            }
            HER => self.ring_mate(),
            k => self.sign_on(k - SERVICES.len()),
        }
    }
    /// Brings the last car driven to the nearest kerb, repaired.
    fn tow(&mut self) -> [&'static str; 2] {
        if self.riding.is_some() || self.room.is_some() || self.wanted > 0 {
            return ["Yanınıza yaklaşamıyoruz, sokağa çıkıp tekrar arayın.", "We can't get to you. Step outside and call again."];
        }
        let (id, near) = (self.last_car, self.me.pos.xz());
        if !self.cars.iter().any(|c| c.car.id == id) {
            return ["Üzerinize kayıtlı bir araç bulamadık.", "We have no vehicle on file for you."];
        }
        if self.me.money < TOW {
            return ["Kartınızda yeterli bakiye yok.", "There isn't enough money on your card."];
        }
        let (p, yaw) = self.kerb(near);
        let y = self.world.height(p);
        self.cars.retain(|c| c.car.id == id || c.role == Role::Player || (c.car.pos.xz() - p).len() > 5.5);
        if let Some(u) = self.cars.iter_mut().find(|c| c.car.id == id) {
            let c = &mut u.car;
            (c.pos, c.yaw, c.vel, c.spin) = (p.at(y), yaw, V3::default(), 0.0);
            (c.health, c.burning, c.damage, c.fuel_out) = (100.0, 0.0, None, false);
            u.role = Role::Loose;
        }
        self.me.money -= TOW;
        self.cell.why = Some(SERVICES[1].map(String::from));
        ["Aracınız onarıldı, yolun kenarında.", "Your car is repaired and waiting at the kerb."]
    }

    pub fn run_cell(&mut self, dt: f32) {
        let there = |r: &crate::interior::Interior| self.cell.plug.and_then(|i| r.fixtures.get(i)).is_some_and(|f| f.kind == Fit::Charger);
        if self.cell.plug.is_some() && (self.cell.on || !self.room.as_ref().is_some_and(there)) {
            // Nobody leaves the house without the phone.
            self.cell.plug = None;
        }
        let gain = if self.cell.plug.is_some() {
            1.0 / 110.0
        } else if self.riding_car().is_some_and(|c| c.car.kind != crate::cars::BIKE) {
            1.0 / 300.0
        } else {
            0.0
        };
        let drain = 1.0 / 28_000.0 + if self.cell.on { 1.0 / 5_400.0 } else { 0.0 } + if self.cell.tune > 0 { 1.0 / 9_000.0 } else { 0.0 };
        self.run_battery(gain, drain * (1.0 - 0.1 * self.runs(crate::rollout::PHONE)), dt);
        if self.cell.charge <= 0.0 {
            self.cell.tune = 0;
            self.cell.lens = None;
        }
        self.cell.banner = (self.cell.banner - dt).max(0.0);
        let mut picked = None;
        if let Some(c) = &mut self.cell.call {
            let before = c.time;
            c.time += dt;
            if c.answer.is_none() && c.time >= RING {
                picked = Some(c.who);
            } else if before < 5.6 + RING && c.time >= 5.6 + RING {
                self.cell.call = None;
            }
        }
        if let Some(who) = picked {
            let said = self.answer(who);
            let clip = voice::find(voice::DESK, tr(said[0], said[1]));
            audio::speak(clip.map(|t| t.pcm));
            if let Some(c) = &mut self.cell.call {
                c.answer = Some(said);
            }
        }
        // The next chapter writes in once the last one has settled.
        let next = self.next_story().and_then(|i| self.missions.get(i)).filter(|m| m.id != self.cell.told);
        if let Some(m) = next.filter(|_| self.script.is_none() && self.blackout <= 0.0 && self.me.hp > 0.0) {
            let (id, letter, at) = (m.id.clone(), m.letter.clone(), m.at);
            self.cell.delay -= dt;
            if self.cell.delay <= 0.0 {
                self.cell.delay = 9.0;
                self.cell.told = id;
                if let Some([who, a, b]) = letter {
                    self.receive([who.clone(), who], [a, b], Some(at));
                }
            }
        }
        let moved = self.me.money - self.cell.last;
        if moved != 0 {
            self.cell.last = self.me.money;
            let why = self.cell.why.take().unwrap_or_else(|| self.reason(moved));
            let stamp = self.stamp();
            self.cell.ledger.push_front(Entry { why, sum: moved, stamp });
            self.cell.ledger.truncate(KEEP);
        }
    }
    fn reason(&self, moved: i64) -> Pair {
        if let Some(m) = &self.mirror {
            return crate::game::usage_name(if m.seated() { Use::Barber } else { Use::Clothes }).map(String::from);
        }
        if let Some(s) = &self.shop {
            return crate::game::usage_name(s.usage).map(String::from);
        }
        if self.job.is_some() && moved > 0 {
            return ["Taksi geliri".into(), "Cab fares".into()];
        }
        if self.room.is_some() && moved < 0 {
            return ["Konut alımı".into(), "Home purchase".into()];
        }
        if let Some(m) = self.script.as_ref().and_then(|s| self.missions.get(s.index)) {
            return m.title.clone();
        }
        if moved > 0 { ["Nakit yatırma".into(), "Cash deposit".into()] } else { ["Kesinti".into(), "Deduction".into()] }
    }
    /// Forgets the current balance change, for a fresh start or a loaded game.
    pub fn settle(&mut self) {
        self.cell.last = self.me.money;
    }

    pub fn save_cell(&self, m: &mut BTreeMap<String, String>) {
        let clean = |s: &str| s.replace(['|', '\u{1f}', '\n'], " ");
        let c = &self.cell;
        m.insert("cell".into(), format!("{} {} {} {} {}", c.charge, u8::from(c.silent), u8::from(c.dark), c.wall, c.tune));
        m.insert("cell_photo".into(), c.photo.clone());
        m.insert("cell_told".into(), c.told.clone());
        m.insert("cell_firms".into(), c.firms.iter().map(|r| format!("{} {}", r.done, r.stars)).collect::<Vec<_>>().join(" "));
        m.insert("cell_calls".into(), c.calls.iter().map(|(k, t)| format!("{k} {t}")).collect::<Vec<_>>().join("|"));
        let mail = c.inbox.iter().map(|t| {
            let at = t.at.map_or(String::new(), |p| format!("{} {}", p.x, p.y));
            [&t.who[0], &t.who[1], &t.body[0], &t.body[1], &t.stamp, &u8::from(t.read).to_string(), &at].map(|s| clean(s)).join("\u{1f}")
        });
        m.insert("cell_inbox".into(), mail.collect::<Vec<_>>().join("|"));
        let bank = c.ledger.iter().map(|e| [&e.why[0], &e.why[1], &e.sum.to_string(), &e.stamp].map(|s| clean(s)).join("\u{1f}"));
        m.insert("cell_ledger".into(), bank.collect::<Vec<_>>().join("|"));
    }
    pub fn load_cell(&mut self, m: &BTreeMap<String, String>) {
        let mut c = Cell::default();
        let base = crate::config::list(m, "cell");
        if let [charge, silent, dark, wall, tune] = base[..] {
            c.charge = charge.clamp(0.0, 1.0);
            (c.silent, c.dark) = (silent > 0.5, dark > 0.5);
            c.wall = wall as usize;
            c.tune = (tune as usize).min(crate::radio::STATIONS.len());
        }
        c.photo = m.get("cell_photo").cloned().unwrap_or_default();
        c.told = m.get("cell_told").cloned().unwrap_or_default();
        for (r, v) in c.firms.iter_mut().zip(crate::config::list(m, "cell_firms").as_chunks::<2>().0) {
            *r = Record { done: v[0] as u32, stars: v[1].clamp(0.0, 5.0) };
        }
        let rows = |k: &str| m.get(k).map(|v| v.split('|').filter(|s| !s.is_empty()).map(String::from).collect::<Vec<_>>()).unwrap_or_default();
        c.calls = rows("cell_calls")
            .iter()
            .filter_map(|r| r.split_once(' ').and_then(|(k, t)| Some((k.parse().ok()?, t.to_string()))))
            .filter(|r: &(usize, String)| r.0 < SERVICES.len() + FIRMS.len())
            .collect();
        for r in rows("cell_inbox") {
            if let [a, b, x, y, stamp, read, at] = r.split('\u{1f}').collect::<Vec<_>>()[..] {
                let at = at.split_once(' ').and_then(|(x, y)| Some(v2(x.parse().ok()?, y.parse().ok()?)));
                c.inbox.push_back(Text { who: [a.into(), b.into()], body: [x.into(), y.into()], stamp: stamp.into(), read: read == "1", at });
            }
        }
        for r in rows("cell_ledger") {
            if let [a, b, sum, stamp] = r.split('\u{1f}').collect::<Vec<_>>()[..] {
                c.ledger.push_back(Entry { why: [a.into(), b.into()], sum: sum.parse().unwrap_or(0), stamp: stamp.into() });
            }
        }
        self.cell = c;
        self.settle();
    }
}
