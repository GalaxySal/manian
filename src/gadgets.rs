//! What the phone shop and the computer shop sell, and what each thing changes once Selim owns it.
use crate::game::{Buy, Game, Item};
use crate::math::*;
use crate::props;
use crate::rig::{GEAR, Good};
use std::collections::BTreeMap;
use std::rc::Rc;

pub struct Handset {
    pub name: &'static str,
    pub about: [&'static str; 2],
    pub price: i64,
    pub shell: [u8; 4],
}
pub const HANDSETS: [Handset; 5] = [
    Handset { name: "Lodos 7", about: ["", ""], price: 0, shell: [33, 43, 51, 204] },
    Handset { name: "Lodos 8 Mini", about: ["15 saat gider, 2 saatte dolar", "runs 15 hours, fills in 2"], price: 420, shell: [198, 204, 208, 210] },
    Handset { name: "Lodos 9", about: ["20 saat gider, hızlı şarjla 40 dakikada dolar", "runs 20 hours, fills in 40 minutes on fast charge"], price: 780, shell: [52, 82, 74, 210] },
    Handset { name: "Lodos 9 Uzun", about: ["30 saat gider, hızlı şarjla 30 dakikada dolar", "runs 30 hours, fills in 30 minutes on fast charge"], price: 1250, shell: [116, 62, 50, 210] },
    Handset {
        name: "Lodos 10 Zirve",
        about: ["26 saat gider, 25 dakikada dolar, mıknatıslı; gece çeker, on kat yakınlaşır", "runs 26 hours, fills in 25 minutes, magnetic; shoots at night, ten times closer"],
        price: 1450,
        shell: [74, 78, 92, 230],
    },
];
pub const FLAGSHIP: usize = 4;
pub const CASES: [([&str; 2], [u8; 4]); 6] = [
    (["Kiremit", "Brick"], [176, 78, 52, 60]),
    (["Zeytin", "Olive"], [104, 116, 62, 60]),
    (["Lacivert", "Navy"], [42, 60, 104, 60]),
    (["Hardal", "Mustard"], [206, 158, 56, 60]),
    (["Mıknatıslı çam", "Magnetic pine"], [38, 74, 62, 70]),
    (["Mıknatıslı kum", "Magnetic sand"], [204, 188, 160, 70]),
];
/// Covers with a ring of their own let the disc through.
pub const fn magnetic(cover: usize) -> bool {
    cover >= 4
}
pub fn cover_price(cover: usize) -> i64 {
    if magnetic(cover) { 45 } else { 25 }
}
pub const DISC: i64 = 110;
/// A new battery for the phone and for the laptop.
const RENEW: [i64; 2] = [70, 140];
pub const QUICK: i64 = 60;
pub const BANK: i64 = 90;
const FILL: i64 = 8;

/// Parts that go into the computers and the house.
pub const DISK: usize = 0;
pub const CARD: usize = 1;
pub const REPEATER: usize = 2;
pub const PARTS: [Good; 3] = [
    Good {
        name: "Karayel S1",
        kind: ["Hızlı disk", "Fast drive"],
        about: ["Bilgisayar iki kat çabuk açılır, programlar üç kat çabuk kurulur", "Boots twice as fast, installs three times as fast"],
        price: 160,
    },
    Good { name: "Karayel Ağ 6", kind: ["Kablosuz ağ kartı", "Wireless card"], about: ["İnternet laptopta yüzde 25 hızlanır", "Internet on the laptop is 25 percent faster"], price: 110 },
    Good { name: "Kıyı Menzil", kind: ["Kablosuz ağ güçlendirici", "Wi-Fi repeater"], about: ["Evin her köşesinde tam çeker", "Full signal in every corner of the house"], price: 95 },
];

/// Things from the phone shop that stay with the phone.
#[derive(Default)]
pub struct Pocket {
    pub model: usize,
    /// Cover counted from one.
    pub case: usize,
    pub quick: bool,
    /// Charge left in the pocket battery, if he has one.
    pub bank: Option<f32>,
    pub feeding: bool,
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
        let m = Rc::new(props::handset(self.shell(), self.pocket.model == FLAGSHIP).upload());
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
            price: cover_price(k),
            act: Buy::Cover(k + 1),
        });
        phones
            .chain((!p.quick).then(|| item("Hızlı şarj aleti", "Fast charger", QUICK, Buy::Quick)))
            .chain((!self.mains.disc).then(|| item("Mıknatıslı şarj diski, Lodos 10 Zirve için", "Magnetic charging disc, for the Lodos 10 Zirve", DISC, Buy::Disc)))
            .chain(crate::clips::CLIPS.iter().enumerate().filter(|(k, _)| !self.clips.owned.at(*k)).map(|(k, c)| Item {
                name: [format!("{}, Lodos 10 Zirve için", c.0[0]), format!("{}, for the Lodos 10 Zirve", c.0[1])],
                price: c.2,
                act: Buy::Clip(k),
            }))
            .chain((self.mains.phone.health() < 0.985).then(|| item("Telefonun pilini yenile", "New battery for the phone", RENEW[0], Buy::Renew(0))))
            .chain(p.bank.is_none().then(|| item("Taşınabilir şarj", "Pocket battery", BANK, Buy::Bank)))
            .chain([item("Telefonu burada doldur", "Charge the phone here", FILL, Buy::Fill)])
            .chain(cases)
            .collect()
    }
    pub fn computer_goods(&self) -> Vec<Item> {
        let row = |g: &Good, act: Buy| Item { name: [format!("{}, {}", g.name, g.kind[0].to_lowercase()), format!("{}, {}", g.name, g.kind[1].to_lowercase())], price: g.price, act };
        let coming = |k: usize| self.rig.owned.at(k) || self.rig.orders.iter().any(|o| o.0 == k);
        let parts = PARTS.iter().enumerate().filter(|(k, _)| !self.rig.parts.at(*k)).map(|(k, g)| row(g, Buy::Fitting(k)));
        let fresh = (self.mains.laptop.health() < 0.985).then(|| Item { name: ["Laptobun pilini yenile".into(), "New battery for the laptop".into()], price: RENEW[1], act: Buy::Renew(1) });
        fresh.into_iter().chain(parts).chain(GEAR.iter().enumerate().filter(|(k, _)| !coming(*k)).map(|(k, g)| row(g, Buy::Gear(k)))).collect()
    }
    /// Hands over what was bought; false when there is no use for it.
    pub fn take_gadget(&mut self, act: Buy) -> bool {
        let p = &mut self.pocket;
        match act {
            Buy::Handset(k) => {
                // The old one's cover does not fit the new phone.
                (p.model, p.case) = (k, 0);
                (self.mains.phone, self.mains.on_disc) = (crate::power::Battery::default(), false);
                self.reshell();
            }
            Buy::Cover(k) => {
                p.case = k;
                self.reshell();
            }
            Buy::Quick => p.quick = true,
            Buy::Bank => p.bank = Some(1.0),
            Buy::Fill => {
                if self.mains.phone.charge > 0.97 {
                    return false;
                }
                self.mains.phone.charge = 1.0;
            }
            Buy::Disc => self.mains.disc = true,
            Buy::Clip(k) => self.take_clip(k),
            Buy::Renew(k) => {
                let b = if k == 0 { &mut self.mains.phone } else { &mut self.mains.laptop };
                (b.charge, b.cycles) = (1.0, 0.0);
            }
            Buy::Gear(k) => put(&mut self.rig.owned, k, true),
            Buy::Fitting(k) => put(&mut self.rig.parts, k, true),
            _ => return false,
        }
        true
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
