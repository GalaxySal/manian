//! What keeps the player's homes running: gas, power and water, heating and cooling, and the laundry.
use crate::audio::{self, Snd};
use crate::game::Game;
use crate::interior::{Fit, Fixture};
use crate::math::*;
use crate::ui::tr;
use std::collections::BTreeMap;

/// Game hours one load takes in either machine.
const CYCLE: f32 = 0.75;
/// Price of a kilowatt hour and of a cubic metre of gas and water.
const PRICE: [f32; 3] = [2.6, 8.5, 32.0];
/// Unpaid bills beyond this get the gas sealed.
const SEAL: f32 = 1500.0;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Load {
    #[default]
    Empty,
    Washing(f32),
    Wet,
    Drying(f32),
    Dry,
}
pub struct Utility {
    pub warmth: f32,
    /// How dirty the clothes are, 0..1.
    pub grime: f32,
    pub load: Load,
    /// The home where the laundry is, and the one whose warmth is felt.
    laundry: u32,
    here: u32,
    used: [f32; 3],
    debt: f32,
}
impl Default for Utility {
    fn default() -> Self {
        Self { warmth: 21.0, grime: 0.0, load: Load::Empty, laundry: 0, here: 0, used: [0.0; 3], debt: 0.0 }
    }
}
impl Utility {
    fn sealed(&self) -> bool {
        self.debt > SEAL
    }
    /// Sleep does more good in a room that is neither stuffy nor cold.
    pub fn rest(&self) -> f32 {
        if (17.0..26.0).contains(&self.warmth) { 1.0 } else { 0.7 }
    }
}
/// Runs on electricity, so it stops with the fuse.
fn wired(k: Fit) -> bool {
    matches!(k, Fit::Light | Fit::Tv | Fit::Radio | Fit::Modem | Fit::Cooler | Fit::Fan | Fit::Washer | Fit::Dryer)
}
/// Kilowatts, and cubic metres of gas and water an hour.
fn draw(k: Fit) -> [f32; 3] {
    match k {
        Fit::Light => [0.02, 0.0, 0.0],
        Fit::Tv => [0.12, 0.0, 0.0],
        Fit::Radio | Fit::Modem => [0.01, 0.0, 0.0],
        Fit::Cooler => [1.0, 0.0, 0.0],
        Fit::Fan => [0.05, 0.0, 0.0],
        Fit::Washer => [0.9, 0.0, 0.07],
        Fit::Dryer => [1.5, 0.0, 0.0],
        Fit::Boiler => [0.05, 0.9, 0.0],
        Fit::Stove => [0.0, 0.25, 0.0],
        Fit::Tap => [0.0, 0.05, 0.3],
        Fit::Shower => [0.0, 0.7, 0.5],
        _ => [0.0; 3],
    }
}

impl Game {
    /// The home of the player's own they are standing in.
    fn home_here(&self) -> Option<u32> {
        self.room.as_ref().map(|r| r.home).filter(|id| self.homes.contains(id))
    }
    fn has(&self, k: Fit) -> bool {
        self.room.as_ref().is_some_and(|r| r.fixtures.iter().any(|f| f.kind == k))
    }
    /// What the bills come to so far.
    pub fn bills(&self) -> i64 {
        self.utility.debt.ceil() as i64
    }
    pub fn pay_bills(&mut self) {
        let sum = self.bills();
        if sum > 0 && self.me.money >= sum {
            self.me.money -= sum;
            (self.utility.debt, self.utility.used) = (0.0, [0.0; 3]);
            audio::ui(Snd::Cash);
            self.note(tr("Faturalar ödendi.", "The bills are paid."));
        } else if sum > 0 {
            self.note(tr("Paran yetmiyor.", "Not enough money."));
        }
    }
    fn fuse_off(&self) -> bool {
        self.room.as_ref().is_some_and(|r| r.fixtures.iter().any(|f| f.kind == Fit::Fuse && !f.on))
    }
    /// Why something cannot be switched on just now.
    pub fn no_supply(&self, k: Fit) -> Option<&'static str> {
        if (wired(k) || k == Fit::Tower) && self.fuse_off() {
            return Some(tr("Sigorta kapalı. Elektrik kutusu mutfakta.", "The fuse is off. The fuse box is in the kitchen."));
        }
        (matches!(k, Fit::Stove | Fit::Boiler) && self.utility.sealed() && self.home_here().is_some())
            .then(|| tr("Gaz sayacı mühürlü. Önce faturaları öde.", "The gas meter is sealed. Pay the bills first."))
    }
    pub fn supply_label(&self, f: &Fixture) -> String {
        let u = &self.utility;
        let room = format!("{} {:.0}°", tr("oda", "room"), u.warmth);
        let state = |on: bool, a: [&'static str; 2], b: [&'static str; 2]| if on { tr(a[0], a[1]) } else { tr(b[0], b[1]) };
        let own = self.home_here();
        let (elsewhere, dryer) = (u.load != Load::Empty && own != Some(u.laundry), self.has(Fit::Dryer));
        match f.kind {
            Fit::Cooler => format!("{} · {room}", state(f.on, ["Klimayı kapat", "Switch the air conditioner off"], ["Klimayı aç", "Switch the air conditioner on"])),
            Fit::Fan => state(f.on, ["Vantilatörü kapat", "Switch the fan off"], ["Vantilatörü aç", "Switch the fan on"]).into(),
            Fit::Boiler => format!("{} · {room}", state(f.on, ["Kombiyi kapat", "Switch the boiler off"], ["Kombiyi yak", "Light the boiler"])),
            Fit::Fuse => state(f.on, ["Sigortayı indir", "Switch the fuse off"], ["Sigortayı kaldır", "Switch the fuse on"]).into(),
            Fit::Meter => {
                let [e, g, w] = u.used;
                let sums = format!("{} {e:.0} kWh · {} {g:.1} m³ · {} {w:.1} m³", tr("elektrik", "power"), tr("gaz", "gas"), tr("su", "water"));
                if u.debt >= 1.0 { format!("{} ₺{:.0} · {sums}", tr("Faturayı öde", "Pay the bill"), u.debt.ceil()) } else { format!("{} · {sums}", tr("Borç yok", "Nothing owed")) }
            }
            Fit::Washer => match u.load {
                _ if own.is_none() => tr("Çamaşır makinesi", "Washing machine").into(),
                _ if elsewhere => tr("Çamaşırın öbür evde", "Your laundry is at the other home").into(),
                Load::Washing(t) => format!("{} %{:.0}", tr("Yıkanıyor", "Washing"), t * 100.0),
                Load::Wet if dryer => tr("Islak çamaşırı kurutucuya at", "Move the wet clothes to the dryer").into(),
                Load::Wet => tr("Kurutma programını başlat", "Start the drying programme").into(),
                Load::Drying(t) if !dryer => format!("{} %{:.0}", tr("Kuruyor", "Drying"), t * 100.0),
                Load::Dry if !dryer => tr("Temiz çamaşırı al", "Take the clean clothes").into(),
                Load::Empty if u.grime < 0.15 => tr("Kıyafetlerin temiz", "Your clothes are clean").into(),
                Load::Empty => tr("Çamaşır yıka", "Wash your clothes").into(),
                _ => tr("Çamaşır kurutucuda", "The clothes are in the dryer").into(),
            },
            Fit::Dryer => match u.load {
                _ if elsewhere => tr("Kurutma makinesi boş", "The dryer is empty").into(),
                Load::Drying(t) => format!("{} %{:.0}", tr("Kuruyor", "Drying"), t * 100.0),
                Load::Dry => tr("Temiz çamaşırı al", "Take the clean clothes").into(),
                Load::Wet => tr("Islak çamaşırı kurut", "Dry the wet clothes").into(),
                _ => tr("Kurutma makinesi boş", "The dryer is empty").into(),
            },
            _ => String::new(),
        }
    }
    /// Uses a machine; returns whether its switch should be flipped.
    pub fn use_supply(&mut self, k: Fit, at: V3) -> bool {
        if let Some(why) = self.no_supply(k) {
            self.note(why);
            return false;
        }
        let (own, dryer) = (self.home_here(), self.has(Fit::Dryer));
        let u = &mut self.utility;
        match k {
            Fit::Cooler | Fit::Fan | Fit::Boiler | Fit::Fuse => {
                audio::play(Snd::Switch, at, 0.8);
                return true;
            }
            Fit::Meter => {
                self.pay_bills();
            }
            Fit::Washer | Fit::Dryer => {
                let Some(own) = own.filter(|id| u.load == Load::Empty || *id == u.laundry) else { return false };
                u.laundry = own;
                let next = match (k, u.load) {
                    (Fit::Washer, Load::Empty) if u.grime >= 0.15 => Load::Washing(0.0),
                    (_, Load::Wet) => Load::Drying(0.0),
                    (k, Load::Dry) if k == Fit::Dryer || !dryer => {
                        u.grime = 0.0;
                        self.utility.load = Load::Empty;
                        audio::play(Snd::StepSoft, at, 0.8);
                        self.note(tr("Temiz kıyafetler dolapta.", "The clean clothes are in the wardrobe."));
                        return false;
                    }
                    _ => return false,
                };
                self.start_load(next, at);
            }
            _ => {}
        }
        false
    }
    fn start_load(&mut self, next: Load, at: V3) {
        self.utility.load = next;
        audio::play(Snd::Door, at, 0.25);
        audio::play(Snd::Switch, at, 0.6);
    }
    pub fn run_utility(&mut self, dt: f32) {
        // A night in bed passes in seconds, so everything goes by the clock.
        let hours = self.hours() - self.utility_clock;
        self.utility_clock = self.hours();
        let h = if (0.0..24.0).contains(&hours) { hours } else { 0.0 };
        let outside = self.temperature();
        let sealed = self.utility.sealed();
        let own = self.home_here();
        let load = self.utility.load;
        let running = |t: f32| (t + h / CYCLE).min(1.0);
        let (off, dryer) = (self.fuse_off(), self.has(Fit::Dryer));
        let u = &mut self.utility;
        u.grime = (u.grime + h / 60.0 * if self.me.anim.swim > 0.0 { 0.0 } else { 1.0 }).min(1.0);
        if !off {
            u.load = match load {
                Load::Washing(t) if running(t) >= 1.0 => Load::Wet,
                Load::Washing(t) => Load::Washing(running(t)),
                Load::Drying(t) if running(t) >= 1.0 => Load::Dry,
                Load::Drying(t) => Load::Drying(running(t)),
                l => l,
            };
        }
        let done = u.load != load && matches!(u.load, Load::Wet | Load::Dry);
        let busy = u.load;
        let Some(own) = own else {
            // Closed up, a home drifts towards the weather outside.
            u.warmth += (outside + 2.0 - u.warmth) * (1.0 - (-h * 0.25).exp());
            return;
        };
        if u.here != own {
            (u.here, u.warmth) = (own, if u.here == 0 { u.warmth } else { outside + 2.0 });
        }
        let mine = u.laundry == own;
        let Some(r) = &mut self.room else { return };
        for f in &mut r.fixtures {
            match f.kind {
                Fit::Washer => f.on = mine && !off && (matches!(busy, Load::Washing(_)) || !dryer && matches!(busy, Load::Drying(_))),
                Fit::Dryer => f.on = mine && !off && matches!(busy, Load::Drying(_)),
                k if off && wired(k) => f.on = false,
                Fit::Stove | Fit::Boiler if sealed => f.on = false,
                _ => {}
            }
        }
        let on = |k: Fit| r.fixtures.iter().any(|f| f.kind == k && f.on);
        let mut want = outside + 2.0;
        if on(Fit::Boiler) {
            want = want.max(22.0);
        }
        if on(Fit::Cooler) {
            want = 23.0;
        }
        u.warmth = damp(u.warmth, want, if on(Fit::Cooler) { 0.03 } else { 0.018 }, dt.max(h * 120.0));
        for f in r.fixtures.iter().filter(|f| f.on) {
            // Once it is warm the burner only ticks over.
            let ease = if f.kind == Fit::Boiler && outside + 2.0 >= 22.0 { 0.1 } else { 1.0 };
            for ((sum, rate), price) in u.used.iter_mut().zip(draw(f.kind)).zip(PRICE) {
                *sum += rate * ease * h;
                u.debt += rate * ease * h * price;
            }
        }
        if done && mine {
            if let Some(f) = r.fixtures.iter().find(|f| f.kind == if busy == Load::Wet || !dryer { Fit::Washer } else { Fit::Dryer }) {
                audio::play(Snd::Bell, r.frame.point(f.pos), 0.5);
            }
            self.note(if busy == Load::Wet { tr("Çamaşır yıkandı.", "The wash is done.") } else { tr("Çamaşır kurudu.", "The clothes are dry.") });
        }
    }
    /// Defne sees to the laundry when she finds it waiting.
    pub fn mate_washes(&mut self, at: V3) {
        if self.no_supply(Fit::Washer).is_some() {
            return;
        }
        let Some(own) = self.home_here().filter(|id| self.utility.load == Load::Empty || *id == self.utility.laundry) else { return };
        self.utility.laundry = own;
        match self.utility.load {
            Load::Empty if self.utility.grime > 0.4 => self.start_load(Load::Washing(0.0), at),
            Load::Wet => self.start_load(Load::Drying(0.0), at),
            Load::Dry => (self.utility.load, self.utility.grime) = (Load::Empty, 0.0),
            _ => {}
        }
    }
    /// Runs a wash with the power cut half-way, a day of bills up to the seal, and pays them.
    #[cfg(feature = "probe")]
    pub fn probe_utility(&mut self) {
        let at = self.me.pos;
        let tell = |g: &Self, what: &str| {
            let u = &g.utility;
            println!("  {what}: {:?} grime {:.2} warmth {:.1} debt {:.0} used {:.1?} sealed {}", u.load, u.grime, u.warmth, u.debt, u.used, u.sealed());
        };
        let pass = |g: &mut Self, h: f32| {
            for _ in 0..(h * 20.0) as u32 {
                g.hour += 0.05;
                if g.hour >= 24.0 {
                    (g.hour, g.day) = (g.hour - 24.0, g.day + 1);
                }
                g.run_utility(0.016);
            }
        };
        let flip = |g: &mut Self, k: Fit, on: bool| g.room.iter_mut().flat_map(|r| &mut r.fixtures).filter(|f| f.kind == k).for_each(|f| f.on = on);
        flip(self, Fit::Fuse, true);
        self.utility.grime = 0.6;
        self.use_supply(Fit::Washer, at);
        pass(self, 0.4);
        tell(self, "washing");
        flip(self, Fit::Fuse, false);
        pass(self, 1.0);
        tell(self, "power cut");
        println!("  told: {:?}", self.no_supply(Fit::Tv));
        flip(self, Fit::Fuse, true);
        pass(self, 0.6);
        tell(self, "washed");
        self.use_supply(Fit::Washer, at);
        pass(self, 1.0);
        tell(self, "dried");
        let mut m = BTreeMap::new();
        self.save_utility(&mut m);
        self.utility = Utility::default();
        self.load_utility(&m);
        tell(self, "loaded");
        self.use_supply(Fit::Dryer, at);
        flip(self, Fit::Boiler, true);
        pass(self, 48.0);
        tell(self, "two days of heating");
        self.utility.debt = SEAL + 40.0;
        pass(self, 0.1);
        println!("  told: {:?}", self.no_supply(Fit::Boiler));
        self.me.money = 5000;
        self.use_supply(Fit::Meter, at);
        tell(self, "paid");
        println!("  money {} boiler free {}", self.me.money, self.no_supply(Fit::Boiler).is_none());
    }
    #[cfg(feature = "probe")]
    pub fn probe_debt(&mut self, sum: f32) {
        self.utility.debt = sum;
    }
    pub fn save_utility(&self, m: &mut BTreeMap<String, String>) {
        let u = &self.utility;
        let (k, t) = match u.load {
            Load::Empty => (0, 0.0),
            Load::Washing(t) => (1, t),
            Load::Wet => (2, 0.0),
            Load::Drying(t) => (3, t),
            Load::Dry => (4, 0.0),
        };
        let [e, g, w] = u.used;
        let place = |id: u32| self.homes.iter().position(|h| *h == id).map_or(0, |k| k + 1);
        m.insert("laundry".into(), format!("{} {}", place(u.laundry), place(u.here)));
        m.insert("flat".into(), format!("{} {} {k} {t} {e} {g} {w} {}", u.warmth, u.grime, u.debt));
    }
    pub fn load_utility(&mut self, m: &BTreeMap<String, String>) {
        let v = crate::config::list(m, "flat");
        self.utility_clock = self.hours();
        if v.len() < 8 {
            self.utility = Utility::default();
            return;
        }
        let t = v.at(3).clamp(0.0, 1.0);
        let load = match v.at(2) as u32 {
            1 => Load::Washing(t),
            2 => Load::Wet,
            3 => Load::Drying(t),
            4 => Load::Dry,
            _ => Load::Empty,
        };
        let used = [v.at(4), v.at(5), v.at(6)].map(|x| x.max(0.0));
        let place = crate::config::list(m, "laundry");
        // Saves from before there were several homes mean the first one.
        let home = |k: usize| (place.get(k).copied().unwrap_or(1.0).max(0.0) as usize).checked_sub(1).and_then(|k| self.homes.get(k)).copied().unwrap_or(0);
        let (laundry, here) = (home(0), home(1));
        self.utility = Utility { warmth: v.at(0).clamp(-20.0, 45.0), grime: v.at(1).clamp(0.0, 1.0), load, laundry, here, used, debt: v.at(7).max(0.0) };
    }
}
