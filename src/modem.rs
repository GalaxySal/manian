//! The modem's own pages, reached from the browser and written for somebody who never opened one before.
use crate::apps::Field;
use crate::audio::{self, Snd};
use crate::desk::{Desk, Pen, Tap, WHITE};
use crate::frost::Look;
use crate::game::Game;
use crate::interior::Fit;
use crate::math::*;
use crate::ui::{Col, Font, fade, icon, tr};
use std::collections::BTreeMap;

pub const LAPTOP: usize = 0;
pub const TOWER: usize = 1;
pub const PHONE: usize = 2;
pub const TELLY: usize = 3;
pub const HERS: usize = 4;
pub const NAME: usize = 0;
pub const PASS: usize = 1;
/// What a neighbour's phone takes from the line, and every device at home that is in use.
const STOLEN: f32 = 0.25;
const SHARE: f32 = 0.08;
/// Seconds everybody needs to come back after a new name or password.
const REJOIN: f32 = 4.0;
/// Seconds without internet before Defne asks about it.
const PATIENCE: f32 = 45.0;
const SEA: Col = [18, 76, 92, 255];
const GOOD: Col = [34, 134, 82, 255];
const WARN: Col = [196, 124, 24, 255];
const BAD: Col = [186, 62, 40, 255];

/// Settings kept inside the modem.
pub struct Wireless {
    pub name: String,
    pass: String,
    paused: [bool; 5],
    /// Wireless off between one and seven.
    pub night: bool,
    pub lights: bool,
    /// The computer in use goes first.
    first: bool,
    /// Day until which the stranger stays out.
    shut: u32,
    asked: f32,
}
impl Default for Wireless {
    fn default() -> Self {
        Self { name: "KIYI-47".into(), pass: "kiyi1234".into(), paused: [false; 5], night: false, lights: true, first: false, shut: 0, asked: 0.0 }
    }
}
/// How hard a password is to guess, 0 to 2.
fn strength(s: &str) -> usize {
    let has = |f: fn(char) -> bool| usize::from(s.chars().any(f));
    let kinds = has(|c| c.is_ascii_digit()) + has(char::is_lowercase) + has(char::is_uppercase) + has(|c| !c.is_alphanumeric());
    let same = s.chars().collect::<std::collections::BTreeSet<_>>().len();
    match s.chars().count() {
        n if n < 8 || kinds < 2 || same < 5 || s.to_lowercase().contains("1234") => 0,
        n if n >= 11 && kinds >= 2 || kinds >= 3 => 2,
        _ => 1,
    }
}

impl Game {
    /// The modem is on and has found the line; its pages answer then, paid or not.
    pub fn modem_up(&self) -> bool {
        self.modem_on() && self.net.boot <= 0.0
    }
    /// Which device Selim is on right now.
    fn device(&self) -> usize {
        match (self.rig.on, self.rig.tower) {
            (true, true) => TOWER,
            (true, _) => LAPTOP,
            _ => PHONE,
        }
    }
    pub fn allowed(&self, k: usize) -> bool {
        !self.net.air.paused.at(k)
    }
    pub fn here_allowed(&self) -> bool {
        self.allowed(self.device())
    }
    /// The wireless is asleep for the night.
    pub fn dozing(&self) -> bool {
        self.net.air.night && (1.0..7.0).contains(&self.hour)
    }
    /// Somebody from outside is using the network: only while its password is easy to guess.
    fn stranger(&self) -> bool {
        strength(&self.net.air.pass) == 0 && self.day >= self.net.air.shut && self.hour >= 9.0 && !self.dozing()
    }
    /// Devices of the household that are at home now.
    fn present(&self, k: usize) -> bool {
        let has = |f: Fit| self.room.as_ref().is_some_and(|r| r.fixtures.iter().any(|x| x.kind == f));
        match k {
            LAPTOP => has(Fit::Laptop),
            TOWER => has(Fit::Tower),
            PHONE => self.mains.phone.charge > 0.0,
            TELLY => has(Fit::Tv),
            _ => self.married() && self.at_home() && !self.mate.with,
        }
    }
    /// Devices that take their part of the line besides the one in use.
    fn busy_devices(&self) -> usize {
        let on = |k: usize| self.allowed(k) && self.present(k);
        let telly = on(TELLY) && self.room.as_ref().is_some_and(|r| r.fixtures.iter().any(|f| f.kind == Fit::Tv && f.on));
        usize::from(telly) + usize::from(on(HERS) && !self.mate.abed)
    }
    /// What others leave of the line.
    pub fn left_over(&self) -> f32 {
        let shared = if self.net.air.first { 1.0 } else { 1.0 - SHARE * self.busy_devices() as f32 };
        shared * if self.stranger() { 1.0 - STOLEN } else { 1.0 }
    }
    pub fn run_modem(&mut self, dt: f32) {
        let cut = self.married() && self.at_home() && !self.mate.abed && !self.mate.with && !self.allowed(HERS) && self.modem_up();
        let was = self.net.air.asked;
        self.net.air.asked = if self.allowed(HERS) { 0.0 } else { was + if cut { dt } else { 0.0 } };
        if was < PATIENCE && self.net.air.asked >= PATIENCE {
            let who = crate::spouse::NAME.to_string();
            self.receive([who.clone(), who], ["Telefonumda internet yok, modemde bir şeye mi dokundun?".into(), "My phone has no internet. Did you touch something on the modem?".into()], None);
        }
    }
    pub fn save_modem(&self, m: &mut BTreeMap<String, String>) {
        let a = &self.net.air;
        m.insert("net_name".into(), a.name.clone());
        m.insert("net_pass".into(), a.pass.clone());
        let bits = a.paused.iter().chain([&a.night, &a.lights, &a.first]).map(|b| u8::from(*b).to_string()).collect::<Vec<_>>();
        m.insert("net_air".into(), format!("{} {}", bits.join(" "), a.shut));
    }
    pub fn load_modem(&mut self, m: &BTreeMap<String, String>) {
        let mut a = Wireless::default();
        for (to, k, least) in [(&mut a.name, "net_name", 1), (&mut a.pass, "net_pass", 8)] {
            if let Some(v) = m.get(k).filter(|v| v.chars().count() >= least) {
                to.clone_from(v);
            }
        }
        let l = crate::config::list(m, "net_air");
        if l.len() == 9 {
            let on = |k: usize| l.at(k) > 0.5;
            a.paused = std::array::from_fn(on);
            (a.night, a.lights, a.first, a.shut) = (on(5), on(6), on(7), l.at(8) as u32);
        }
        self.net.air = a;
    }
}

/// The line being changed on the modem's page.
pub struct Form {
    what: usize,
    pub text: Field,
}
/// What one may type there: a name or a password stays on one line and in plain letters.
fn clean(s: &str, what: usize) -> String {
    s.trim().chars().filter(|c| c.is_alphanumeric() || "-_.!?*+#".contains(*c) || *c == ' ' && what == NAME).collect()
}

impl Desk {
    pub fn modem_act(&mut self, g: &mut Game, t: Tap) {
        let say = |d: &mut Self, s: [&'static str; 2]| d.said = Some((s, 5.0));
        match t {
            Tap::Edit(k) => {
                let now = if k == NAME { g.net.air.name.as_str() } else { "" };
                self.form = Some(Form { what: k, text: Field::new(now) });
            }
            Tap::Cancel => self.form = None,
            Tap::Keep => {
                let Some(f) = &self.form else { return };
                let s = clean(&f.text.text, f.what);
                if f.what == NAME {
                    if s.is_empty() {
                        return say(self, ["Ağın bir adı olmalı.", "The network needs a name."]);
                    }
                    g.net.air.name = s;
                    say(self, ["Yeni ad kaydedildi. Cihazlar birkaç saniyede geri bağlanır.", "New name saved. Your devices reconnect in a few seconds."]);
                } else {
                    if s.chars().count() < 8 {
                        return say(self, ["Şifre en az 8 harf ya da rakam olsun.", "Use at least 8 letters or digits."]);
                    }
                    let stranger = g.stranger();
                    g.net.air.pass = s;
                    let out = stranger && !g.stranger();
                    say(
                        self,
                        if out {
                            ["Yeni şifre kaydedildi. Yabancı cihaz artık giremiyor.", "New password saved. The stranger can't get in any more."]
                        } else {
                            ["Yeni şifre kaydedildi. Cihazlar birkaç saniyede geri bağlanır.", "New password saved. Your devices reconnect in a few seconds."]
                        },
                    );
                }
                self.form = None;
                g.net.boot = g.net.boot.max(REJOIN);
                audio::ui(Snd::Switch);
            }
            Tap::Device(k) => {
                let now = g.net.air.paused.at(k);
                put(&mut g.net.air.paused, k, !now);
            }
            Tap::Shut => {
                g.net.air.shut = g.day + 2;
                say(self, ["Cihaz çıkarıldı. Şifreni değiştirmezsen iki güne kalmaz döner.", "The device is out. It will be back within two days unless you change the password."]);
            }
            Tap::Night => g.net.air.night = !g.net.air.night,
            Tap::Leds => g.net.air.lights = !g.net.air.lights,
            Tap::First => g.net.air.first = !g.net.air.first,
            Tap::Reboot => {
                g.net.boot = g.modem_start();
                audio::ui(Snd::Switch);
            }
            _ => {}
        }
    }
    /// The state of things in one sentence, its colour, and what to do about it.
    fn verdict(g: &Game) -> (Col, &'static str, String) {
        if g.net.boot > 0.0 {
            return (
                WARN,
                tr("Modem hazırlanıyor", "The modem is getting ready"),
                format!("{} {:.0} {}", tr("Yaklaşık", "About"), g.net.boot.ceil(), tr("saniye sürer. Bu sırada internet yok.", "seconds. There is no internet meanwhile.")),
            );
        }
        let Some(plan) = g.net.paid() else {
            return (
                BAD,
                tr("İnternet paketin bitmiş", "Your internet package has ended"),
                tr("Modem sağlam. Kıyı Fiber'den bir tarife seçince internet gelir.", "The modem is fine. Pick a plan at Kıyı Fibre and you're back online.").into(),
            );
        };
        if g.dozing() {
            return (
                WARN,
                tr("Kablosuz ağ gece uykusunda", "The wireless is asleep"),
                tr("Saat 07:00'de kendiliğinden açılır. Aşağıdan kapatabilirsin.", "It wakes by itself at 07:00. You can turn this off below.").into(),
            );
        }
        let speed = format!("{:.0} / {:.0} Mbit/s", g.speed(), plan.speed);
        let evening = (18.5..23.0).contains(&g.hour);
        let why = if !g.here_allowed() {
            tr("Bu bilgisayarın interneti durdurulmuş. Aşağıdaki listeden aç.", "This computer has been paused. Switch it on in the list below.").into()
        } else if g.stranger() {
            format!("{speed}. {}", tr("Yabancı bir cihaz hattının dörtte birini kullanıyor. Şifreni değiştir.", "A stranger's device takes a quarter of your line. Change the password."))
        } else if g.wifi() < 3 {
            format!(
                "{speed}. {}",
                tr("Seni yavaşlatan duvarlar. Modeme yaklaş ya da bilgisayarcıdan güçlendirici al.", "Walls slow you down. Move closer to the modem or get a repeater from the computer shop.")
            )
        } else if evening {
            format!("{speed}. {}", tr("Akşamları bütün mahalle bağlı olduğu için biraz yavaşlar.", "In the evening the whole neighbourhood is online, so it slows a little."))
        } else {
            format!("{speed}. {}", tr("Yapman gereken bir şey yok.", "There's nothing you need to do."))
        };
        let bad = g.stranger() || !g.here_allowed();
        (if bad { WARN } else { GOOD }, if bad { tr("Bir şeye bakman iyi olur", "Something needs a look") } else { tr("Her şey yolunda", "Everything is fine") }, why)
    }
    /// One setting that is a line of text: what it is now, or the box to change it.
    fn setting(&self, p: &mut Pen, what: usize, sign: char, title: &str, now: &str, sub: (&str, Col)) {
        let (x, w) = (p.left() + 18.0, p.wide() - 36.0);
        let Look { ink, tone, .. } = p.look;
        let form = self.form.as_ref().filter(|f| f.what == what);
        let c = [x, p.y, w, if form.is_some() { 102.0 } else { 62.0 }];
        p.card(c);
        p.u.round([x + 10.0, p.y + 14.0, 34.0, 34.0], 8.0, SEA);
        p.u.icon(v2(x + 27.0, p.y + 31.0), sign, 0.74, WHITE);
        p.u.text(Font::Label, x + 54.0, p.y + 10.0, title, ink);
        let (sub, col) = sub;
        let sub = p.cut(Font::Small, sub, w - 230.0 - 54.0);
        p.u.text(Font::Small, x + 54.0, p.y + 32.0, &sub, col);
        match form {
            Some(f) => {
                let hint = if what == NAME { tr("Ağın yeni adı", "New name") } else { tr("Yeni şifre, en az 8 karakter", "New password, at least 8 characters") };
                p.field([x + 54.0, p.y + 58.0, w - 54.0 - 196.0, 32.0], &f.text, hint, true, self.time);
                p.button([x + w - 186.0, p.y + 58.0, 86.0, 32.0], tr("Kaydet", "Save"), true, Some(Tap::Keep));
                p.button([x + w - 94.0, p.y + 58.0, 82.0, 32.0], tr("Vazgeç", "Cancel"), false, Some(Tap::Cancel));
            }
            None => {
                let e = p.u.measure(Font::Label, now);
                p.u.text(Font::Label, x + w - 116.0 - e, p.y + 20.0, now, tone);
                p.button([x + w - 102.0, p.y + 15.0, 90.0, 32.0], tr("Değiştir", "Change"), false, Some(Tap::Edit(what)));
            }
        }
        p.y += c[3] + 7.0;
    }
    pub fn modem(&self, p: &mut Pen, g: &Game) {
        let (x, w) = (p.left(), p.wide());
        let Look { ink, dim, dark, .. } = p.look;
        let (good, bad) = if dark { ([112, 206, 150, 255], [240, 134, 112, 255]) } else { (GOOD, BAD) };
        let a = &g.net.air;
        let (col, head, why) = Self::verdict(g);
        p.u.rect(x, p.y, w, 132.0, SEA);
        p.u.text(Font::Small, x + 28.0, p.y + 14.0, tr("Evindeki modem", "The modem in your home"), [170, 208, 216, 255]);
        p.u.round([x + 28.0, p.y + 45.0, 16.0, 16.0], 8.0, WHITE);
        p.u.round([x + 30.0, p.y + 47.0, 12.0, 12.0], 6.0, col);
        p.u.text(Font::Head, x + 54.0, p.y + 36.0, head, WHITE);
        let top = p.y;
        p.y += 74.0;
        p.text(Font::Label, x + 28.0, w - 230.0, &why, [214, 232, 236, 255]);
        p.y = top;
        let (r, ready) = ([x + w - 176.0, p.y + 48.0, 148.0, 34.0], g.net.boot <= 0.0);
        let over = ready && p.tap(r, Tap::Reboot);
        p.u.round(r, 5.0, fade(WHITE, if over { 0.3 } else { 0.17 }));
        p.u.mid(Font::Label, x + w - 102.0, p.y + 54.0, tr("Yeniden başlat", "Restart it"), if ready { WHITE } else { fade(WHITE, 0.5) });
        p.y += 144.0;

        p.heading(tr("Ağının adı ve şifresi", "Your network's name and password"));
        self.setting(p, NAME, icon::WIFI, tr("Ağın adı", "Name"), &a.name, (tr("Telefonlarda ve bilgisayarlarda görünen ad", "What phones and computers show"), dim));
        let level = strength(&a.pass);
        let judged = [(tr("Çok kolay tahmin edilir, değiştir", "Far too easy to guess, change it"), bad), (tr("İdare eder", "Good enough"), dim), (tr("Güçlü bir şifre", "A strong password"), good)];
        self.setting(p, PASS, icon::LOCK, tr("Şifre", "Password"), &a.pass, judged.at(level));

        let at = |k: usize| g.present(k);
        let names = [
            (icon::LAPTOP, tr("Laptopun", "Your laptop")),
            (icon::GAME, tr("Oyun bilgisayarın", "Your gaming computer")),
            (icon::CALL, tr("Telefonun", "Your phone")),
            (icon::PLAY, tr("Televizyon", "The television")),
            (icon::CALL, tr("Defne'nin telefonu", "Defne's phone")),
        ];
        let count = (0..names.len()).filter(|k| at(*k)).count() + usize::from(g.stranger());
        p.heading(&format!("{} ({count})", tr("Evde bağlı olanlar", "Connected at home")));
        p.label(tr("Anahtarı kapatırsan o cihaz internete giremez.", "Switch one off and it can't use the internet."));
        if g.stranger() {
            p.row(
                (icon::PERSON, WARN),
                tr("Tanımadığın bir cihaz", "A device you don't know"),
                tr("Şifreyi tahmin etmiş biri, büyük ihtimalle komşu", "Somebody guessed the password, most likely a neighbour"),
                (tr("Çıkar", "Remove"), bad),
                Some(Tap::Shut),
            );
        }
        let me = g.device();
        for (k, (sign, name)) in names.into_iter().enumerate().filter(|(k, _)| at(*k)) {
            let sub = match (g.allowed(k), k == me) {
                (false, _) => tr("Durduruldu", "Paused"),
                (_, true) => tr("Şu an bunu kullanıyorsun", "You're using this one now"),
                _ => tr("Bağlı", "Connected"),
            };
            p.switch(sign, name, sub, g.allowed(k), Tap::Device(k));
        }

        p.heading(tr("Kolaylıklar", "Handy things"));
        p.switch(icon::STAR, tr("Önce bu bilgisayar", "This computer first"), tr("Diğerleri bağlıyken de yavaşlamazsın", "You don't slow down while the others are online"), a.first, Tap::First);
        p.switch(icon::MOON, tr("Gece kapat", "Off at night"), tr("Kablosuz ağ 01:00 ile 07:00 arasında kapanır", "The wireless sleeps between 01:00 and 07:00"), a.night, Tap::Night);
        p.switch(icon::BULB, tr("Modemin ışıkları", "Lights on the modem"), tr("Kapatırsan modem çalışmaya devam eder", "The modem keeps working without them"), a.lights, Tap::Leds);

        p.heading(tr("Modemin yazılımı", "The modem's software"));
        crate::rollout::row(p, g, crate::rollout::MODEM, dim);
        p.row((icon::CARD, SEA), "Kıyı Fiber", tr("Tarifen, ücretin ve hız testi", "Your plan, its fee and the speed test"), (tr("Aç", "Open"), ink), Some(Tap::Go(crate::desk::Site::Fiber)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passwords_are_judged_the_way_people_guess_them() {
        for (s, k) in [("kiyi1234", 0), ("11111111", 0), ("denizkum", 0), ("aaaabbb1", 0), ("defne2019", 1), ("defne-ve-deniz", 2), ("Koy2kahve", 2)] {
            assert_eq!(strength(s), k, "{s}");
        }
        assert_eq!(clean(" Selim'in evi= ", NAME), "Selimin evi");
        assert_eq!(clean("a b|c\n1", PASS), "abc1");
    }
}
