//! What the phone shop and the computer shop sell, and what each thing changes once Selim owns it.
use crate::audio::{self, Snd};
use crate::game::{Buy, Game, Item};
use crate::math::*;
use crate::props;
use crate::rig::{GEAR, Good};
use std::collections::BTreeMap;
use std::rc::Rc;

pub struct Handset {
    pub name: &'static str,
    about: [&'static str; 2],
    price: i64,
    /// Battery used and taken in, against the phone Selim starts with.
    drain: f32,
    fill: f32,
    pub shell: [u8; 4],
}
pub const HANDSETS: [Handset; 4] = [
    Handset { name: "Lodos 7", about: ["", ""], price: 0, drain: 1.0, fill: 1.0, shell: [33, 43, 51, 204] },
    Handset { name: "Lodos 8 Mini", about: ["pil bir buçuk kat gider", "lasts half as long again"], price: 420, drain: 0.66, fill: 1.0, shell: [198, 204, 208, 210] },
    Handset { name: "Lodos 9", about: ["pil iki kat gider, çabuk dolar", "lasts twice as long"], price: 780, drain: 0.5, fill: 1.5, shell: [52, 82, 74, 210] },
    Handset { name: "Lodos 9 Uzun", about: ["pil üç kat gider", "lasts three times as long"], price: 1250, drain: 0.33, fill: 2.0, shell: [116, 62, 50, 210] },
];
pub const CASES: [([&str; 2], [u8; 4]); 4] =
    [(["Kiremit", "Brick"], [176, 78, 52, 60]), (["Zeytin", "Olive"], [104, 116, 62, 60]), (["Lacivert", "Navy"], [42, 60, 104, 60]), (["Hardal", "Mustard"], [206, 158, 56, 60])];
const QUICK: i64 = 60;
const BANK: i64 = 90;
const FILL: i64 = 8;
const CASE: i64 = 25;

/// Parts that go into the computers and the house.
pub const DISK: usize = 0;
pub const CARD: usize = 1;
pub const REPEATER: usize = 2;
pub const PARTS: [Good; 3] = [
    Good {
        name: "Karayel S1",
        kind: ["Hızlı disk", "Fast drive"],
        about: ["Laptop iki kat çabuk açılır, programlar üç kat çabuk kurulur", "Boots twice as fast, installs three times as fast"],
        price: 160,
    },
    Good { name: "Karayel Ağ 6", kind: ["Kablosuz ağ kartı", "Wireless card"], about: ["İnternet laptopta yüzde 25 hızlanır", "Internet on the laptop is 25 percent faster"], price: 110 },
    Good { name: "Kıyı Menzil", kind: ["Kablosuz ağ güçlendirici", "Wi-Fi repeater"], about: ["Evin her köşesinde tam çeker", "Full signal in every corner of the house"], price: 95 },
];

/// A phone's share in a pocket battery and the pace it charges at.
const POCKET: f32 = 1.0 / 150.0;

/// Things from the phone shop that stay with the phone.
#[derive(Default)]
pub struct Pocket {
    pub model: usize,
    /// Cover counted from one.
    pub case: usize,
    pub quick: bool,
    /// Charge left in the pocket battery, if he has one.
    pub bank: Option<f32>,
    feeding: bool,
}

impl Game {
    pub fn my_phone(&self) -> &'static Handset {
        HANDSETS.get(self.pocket.model).unwrap_or(&HANDSETS[0])
    }
    /// Colour of the phone's edge: the cover's, or its own.
    pub fn shell(&self) -> [u8; 4] {
        self.pocket.case.checked_sub(1).and_then(|k| CASES.get(k)).map_or(self.my_phone().shell, |c| c.1)
    }
    fn reshell(&mut self) {
        let m = Rc::new(props::handset(self.shell()).upload());
        if let Some(h) = self.handset.get_mut(2) {
            *h = m;
        }
    }
    pub fn phone_goods(&self) -> Vec<Item> {
        let p = &self.pocket;
        let phones = HANDSETS.iter().enumerate().skip(p.model + 1).map(|(k, h)| Item {
            name: [format!("{}, {}", h.name, h.about[0]), format!("{}, {}", h.name, h.about[1])],
            price: h.price,
            act: Buy::Handset(k),
        });
        let item = |tr: &str, en: &str, price: i64, act: Buy| Item { name: [tr.into(), en.into()], price, act };
        let cases = CASES.iter().enumerate().filter(|(k, _)| p.case != k + 1).map(|(k, c)| Item {
            name: [format!("Kılıf, {}", c.0[0].to_lowercase()), format!("Cover, {}", c.0[1].to_lowercase())],
            price: CASE,
            act: Buy::Cover(k + 1),
        });
        phones
            .chain((!p.quick).then(|| item("Hızlı şarj aleti", "Fast charger", QUICK, Buy::Quick)))
            .chain(p.bank.is_none().then(|| item("Taşınabilir şarj", "Pocket battery", BANK, Buy::Bank)))
            .chain([item("Telefonu burada doldur", "Charge the phone here", FILL, Buy::Fill)])
            .chain(cases)
            .collect()
    }
    pub fn computer_goods(&self) -> Vec<Item> {
        let row = |g: &Good, act: Buy| Item { name: [format!("{}, {}", g.name, g.kind[0].to_lowercase()), format!("{}, {}", g.name, g.kind[1].to_lowercase())], price: g.price, act };
        let coming = |k: usize| self.rig.owned.at(k) || self.rig.orders.iter().any(|o| o.0 == k);
        let parts = PARTS.iter().enumerate().filter(|(k, _)| !self.rig.parts.at(*k)).map(|(k, g)| row(g, Buy::Fitting(k)));
        parts.chain(GEAR.iter().enumerate().filter(|(k, _)| !coming(*k)).map(|(k, g)| row(g, Buy::Gear(k)))).collect()
    }
    /// Hands over what was bought; false when there is no use for it.
    pub fn take_gadget(&mut self, act: Buy) -> bool {
        let p = &mut self.pocket;
        match act {
            Buy::Handset(k) => {
                // The old one's cover does not fit the new phone.
                (p.model, p.case) = (k, 0);
                self.cell.charge = 1.0;
                self.reshell();
            }
            Buy::Cover(k) => {
                p.case = k;
                self.reshell();
            }
            Buy::Quick => p.quick = true,
            Buy::Bank => p.bank = Some(1.0),
            Buy::Fill => {
                if self.cell.charge > 0.97 {
                    return false;
                }
                self.cell.charge = 1.0;
            }
            Buy::Gear(k) => put(&mut self.rig.owned, k, true),
            Buy::Fitting(k) => put(&mut self.rig.parts, k, true),
            _ => return false,
        }
        true
    }
    /// Battery the phone gains in a second from a wall or a car, and loses otherwise.
    pub fn run_battery(&mut self, gain: f32, drain: f32, dt: f32) {
        let h = self.my_phone();
        let quick = if self.pocket.quick && self.cell.plug.is_some() { 2.0 } else { 1.0 };
        let was = self.cell.charge;
        let mut now = was + dt * if gain > 0.0 { gain * h.fill * quick } else { -drain * h.drain };
        let p = &mut self.pocket;
        if let Some(b) = &mut p.bank {
            if gain > 0.0 {
                // A full phone passes the current on.
                if now >= 1.0 {
                    *b = (*b + dt * gain * h.fill * quick).min(1.0);
                }
                p.feeding = false;
            } else {
                p.feeding = *b > 0.0 && now < if p.feeding { 0.8 } else { 0.2 };
                if p.feeding {
                    let step = (POCKET * dt).min(*b);
                    now += step;
                    *b -= step;
                }
            }
        }
        self.cell.charge = now.clamp(0.0, 1.0);
        if was > 0.2 && self.cell.charge <= 0.2 && self.pocket.bank.is_none_or(|b| b <= 0.0) && !self.cell.silent {
            audio::ui(Snd::Tick);
        }
    }
    pub fn save_gadgets(&self, m: &mut BTreeMap<String, String>) {
        let p = &self.pocket;
        let parts = self.rig.parts.map(|b| u8::from(b).to_string()).join(" ");
        m.insert("gadgets".into(), format!("{} {} {} {} {parts}", p.model, p.case, u8::from(p.quick), p.bank.unwrap_or(-1.0)));
    }
    pub fn load_gadgets(&mut self, m: &BTreeMap<String, String>) {
        self.pocket = Pocket::default();
        self.rig.parts = Default::default();
        if let [model, case, quick, bank, a, b, c] = crate::config::list(m, "gadgets")[..] {
            self.pocket =
                Pocket { model: (model as usize).min(HANDSETS.len() - 1), case: (case as usize).min(CASES.len()), quick: quick > 0.5, bank: (bank >= 0.0).then_some(bank.min(1.0)), feeding: false };
            self.rig.parts = [a, b, c].map(|v| v > 0.5);
        }
        self.reshell();
    }
}
