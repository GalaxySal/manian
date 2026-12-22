//! Home internet: the modem on the TV bench, its subscription, and the pages that depend on them.
use crate::audio::{self, Snd};
use crate::desk::{self, Desk, Pen, Site, Tap};
use crate::frost::Look;
use crate::gadgets::{CARD, REPEATER};
use crate::game::Game;
use crate::interior::Fit;
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared};
use crate::modem::{TELLY, Wireless};
use crate::render::{Object, Scene};
use crate::suite::money;
use crate::tex;
use crate::ui::{Col, Font, fade, icon, tr};
use crate::world::Kind;
use std::collections::BTreeMap;
use std::rc::Rc;

pub struct Plan {
    pub name: &'static str,
    /// Megabits a second and the price of a week.
    pub speed: f32,
    pub price: i64,
}
pub const PLANS: [Plan; 3] = [Plan { name: "Koy 24", speed: 24.0, price: 20 }, Plan { name: "Liman 100", speed: 100.0, price: 45 }, Plan { name: "Açık Deniz 500", speed: 500.0, price: 90 }];
const WEEK: f32 = 168.0;
/// Seconds the modem needs to find the line after being switched on.
const BOOT: f32 = 9.0;
const TEST: f32 = 5.0;
const FIRM: [&str; 2] = ["Kıyı Fiber", "Kıyı Fibre"];
const DEEP: Col = [24, 92, 96, 255];
const GOOD: Col = [34, 134, 82, 255];
const BAD: Col = [186, 62, 40, 255];

pub struct Net {
    /// Plan counted from one, and the hour since the start until which it is paid.
    pub plan: usize,
    until: f32,
    pub renew: bool,
    pub boot: f32,
    pub air: Wireless,
    /// Megabytes moved this week, and traffic of the last moment for the lights.
    pub used: f32,
    busy: f32,
    /// A running or finished line test: seconds left and what it measured.
    test: Option<(f32, f32)>,
    lamp: Shared,
}
impl Net {
    pub fn new() -> Self {
        let mut lamp = Mesh::default();
        lamp.boxed(tex::FLAT, Xf::ID, v3(0.0035, 0.0018, 0.0012), 1.0, PAINT);
        // Ozan paid for the first week.
        Self { plan: 1, until: 24.0 + 16.6 + WEEK, renew: true, boot: 0.0, air: Wireless::default(), used: 0.0, busy: 0.0, test: None, lamp: Rc::new(lamp.upload()) }
    }
    pub fn paid(&self) -> Option<&'static Plan> {
        self.plan.checked_sub(1).and_then(|k| PLANS.get(k))
    }
}

impl Game {
    /// Place of the running modem in the player's own room.
    fn modem(&self) -> Option<V3> {
        let r = self.room.as_ref().filter(|_| self.own_room())?;
        r.fixtures.iter().find(|f| f.kind == Fit::Modem && f.on).map(|f| r.frame.point(f.pos))
    }
    /// Strength of the home network where the player stands, 0 to 4; walls eat into it.
    pub fn wifi(&self) -> usize {
        let (Some(m), Some(r)) = (self.modem().filter(|_| self.net.boot <= 0.0 && !self.dozing()), &self.room) else { return 0 };
        if self.rig.parts.at(REPEATER) {
            return 4;
        }
        let d = m - (self.me.pos + UP * 1.2);
        let walls = usize::from(r.ray(self.me.pos + UP * 1.2, d.norm(), d.len()) < d.len() - 0.4);
        4 - walls - usize::from(d.len() > 7.0)
    }
    fn served(&self) -> bool {
        self.wifi() > 0 && self.net.paid().is_some()
    }
    /// Whether whatever Selim holds or sits at has internet.
    pub fn online(&self) -> bool {
        self.served() && self.here_allowed()
    }
    pub fn telly_online(&self) -> bool {
        self.served() && self.allowed(TELLY)
    }
    pub fn modem_on(&self) -> bool {
        self.modem().is_some()
    }
    /// Seconds from pressing the switch to a ready line.
    pub fn modem_start(&self) -> f32 {
        BOOT / (1.0 + 0.35 * self.runs(crate::rollout::MODEM))
    }
    /// Whether a page can be fetched now: the modem answers by itself, the provider also to those who have run out.
    pub fn reaches(&self, s: Site) -> bool {
        match s {
            Site::Modem => self.modem_up(),
            Site::Fiber => self.wifi() > 0 && self.here_allowed(),
            _ => self.online(),
        }
    }
    /// Megabits a second right now: the plan, thinned by walls and by the evening rush.
    pub fn speed(&self) -> f32 {
        let Some(p) = self.net.paid().filter(|_| self.online()) else { return 0.0 };
        let card = if self.rig.on && !self.rig.tower && self.rig.parts.at(CARD) { 1.25 } else { 1.0 };
        let rush = smooth(17.0, 20.5, self.hour) * (1.0 - smooth(22.0, 24.0, self.hour));
        p.speed * (1.0 + 0.03 * self.runs(crate::rollout::MODEM)) * [0.0, 0.35, 0.6, 0.85, 0.97].at(self.wifi()) * (1.0 - 0.3 * rush) * (1.0 + 0.04 * (self.age * 1.7).sin()) * self.left_over() * card
    }
    /// Counts traffic in megabytes.
    pub fn transfer(&mut self, mb: f32) {
        self.net.used += mb;
        self.net.busy = 1.0;
    }
    pub fn subscribe(&mut self, k: usize) -> [&'static str; 2] {
        let Some(p) = PLANS.get(k) else { return ["", ""] };
        if self.net.plan == k + 1 {
            return ["Bu tarifeyi zaten kullanıyorsun.", "You are already on this plan."];
        }
        if self.me.money < p.price {
            return ["Bakiyen yetmiyor.", "Your balance is too low."];
        }
        self.me.money -= p.price;
        self.cell.why = Some(FIRM.map(String::from));
        (self.net.plan, self.net.until, self.net.used, self.net.test) = (k + 1, self.hours() + WEEK, 0.0, None);
        audio::ui(Snd::Cash);
        ["Tarifen değişti, hattın hazır.", "Your plan has changed and the line is ready."]
    }
    pub fn run_net(&mut self, dt: f32) {
        if self.modem().is_none() {
            if self.own_room() {
                self.net.boot = self.modem_start();
                self.net.test = None;
            }
        } else {
            self.net.boot = (self.net.boot - dt).max(0.0);
        }
        self.net.busy = damp(self.net.busy, 0.0, 1.6, dt);
        // Listening on the laptop comes down the line as well.
        if self.rig.on && self.cell.tune > 0 && self.online() {
            self.net.used += dt * 0.024;
            self.net.busy = self.net.busy.max(0.35);
        }
        let now = self.speed();
        if let Some((left, got)) = self.net.test.filter(|t| t.0 > 0.0) {
            let k = 1.0 - left / TEST;
            self.net.test = Some(((left - dt).max(0.0), damp(got, now * smooth(0.0, 0.4, k), 3.0, dt)));
            self.transfer(now / 8.0 * dt);
        }
        if self.net.plan > 0 && self.hours() >= self.net.until {
            let price = self.net.paid().map_or(0, |p| p.price);
            if self.net.renew && self.me.money >= price {
                self.me.money -= price;
                self.cell.why = Some(FIRM.map(String::from));
                self.net.until += WEEK;
                self.net.used = 0.0;
                self.receive(FIRM.map(String::from), [format!("Haftalık internet ücretin ₺{price} hesabından alındı."), format!("Your weekly internet fee of ₺{price} has been collected.")], None);
            } else {
                self.net.plan = 0;
                self.receive(
                    FIRM.map(String::from),
                    [
                        "İnternet paketin sona erdi. Laptoptan kiyifiber.kiyi adresine girip yeni bir tarife seçebilirsin.".into(),
                        "Your internet package has ended. Pick a new plan at kiyifiber.kiyi on your laptop.".into(),
                    ],
                    None,
                );
            }
        }
    }
    /// Lights on the front of the modem: power, line, wireless.
    pub fn draw_net(&self, s: &mut Scene) {
        let Some(r) = &self.room else { return };
        for f in r.fixtures.iter().filter(|f| f.kind == Fit::Modem && f.on) {
            let at = r.frame.then(Xf::yaw(f.yaw + PI, f.pos));
            let mine = self.own_room();
            let ready = !mine || self.net.boot <= 0.0;
            let line = !mine || self.net.plan > 0;
            let blink = |hz: f32| (self.age * hz).fract() < 0.5;
            let work = self.net.busy > 0.08 || (self.age * 0.9).fract() < 0.1;
            for (k, (on, c)) in [
                (true, [0.2, 1.0, 0.45, 1.0]),
                (if ready { true } else { blink(2.2) }, if line { [0.2, 1.0, 0.45, 1.0] } else { [1.0, 0.16, 0.1, 1.0] }),
                (ready && !(work && blink(9.0)), [0.3, 0.65, 1.0, 1.0]),
            ]
            .into_iter()
            .enumerate()
            {
                if on && (!mine || self.net.air.lights) {
                    let xf = at.then(Xf::at(v3(k as f32 * 0.018 - 0.05, 0.012, 0.0572)));
                    s.indoor.push(Object { mesh: self.net.lamp.clone(), xf, tint: c, shadow: false, emissive: 2.4 });
                }
            }
        }
    }
    pub fn save_net(&self, m: &mut BTreeMap<String, String>) {
        let n = &self.net;
        m.insert("net".into(), format!("{} {} {} {}", n.plan, n.until, u8::from(n.renew), n.used));
    }
    pub fn load_net(&mut self, m: &BTreeMap<String, String>) {
        let mut n = Net::new();
        n.until = self.hours() + WEEK;
        if let [plan, until, renew, used] = crate::config::list(m, "net")[..] {
            (n.plan, n.until, n.renew, n.used) = ((plan as usize).min(PLANS.len()), until, renew > 0.5, used.max(0.0));
        }
        self.net = n;
    }
}

impl Desk {
    /// What a page shows when it cannot be fetched, with the reason at hand.
    pub fn offline(p: &mut Pen, g: &Game, mid: f32) {
        let Look { ink, dim, .. } = p.look;
        p.u.icon(v2(mid, p.y + 92.0), icon::WIFI, 1.9, fade(ink, 0.28));
        p.u.mid(Font::Head, mid, p.y + 138.0, tr("İnternete bağlı değilsin", "You're not online"), ink);
        let why = if g.modem().is_none() {
            tr("Modem kapalı. Televizyon ünitesinin üstünde, açıp ışıkların yanmasını bekle.", "The modem is off. It sits on the TV bench; switch it on and wait for its lights.")
        } else if g.net.boot > 0.0 {
            tr("Modem hatta bağlanıyor, birkaç saniye bekle.", "The modem is finding the line, give it a few seconds.")
        } else if g.dozing() {
            tr("Kablosuz ağ gece kapalı. modem.kiyi yine de açılır, oradan değiştirebilirsin.", "The wireless is off at night. modem.kiyi still opens; you can change it there.")
        } else if !g.here_allowed() {
            tr("Bu bilgisayarın interneti durdurulmuş. modem.kiyi sayfasından açabilirsin.", "This computer has been paused. Switch it back on at modem.kiyi.")
        } else {
            tr("Aboneliğin sona ermiş. Kıyı Fiber sayfası abonelik olmadan da açılır.", "Your subscription has ended. The Kıyı Fibre page opens without one.")
        };
        p.u.mid(Font::Label, mid, p.y + 180.0, why, dim);
        p.y += 260.0;
    }
    pub fn fiber(p: &mut Pen, g: &Game) {
        let (x, w) = (p.left(), p.wide());
        let Look { ink, dim, line, .. } = p.look;
        p.u.rect(x, p.y, w, 122.0, DEEP);
        p.u.text(Font::Head, x + 28.0, p.y + 18.0, tr(FIRM[0], FIRM[1]), desk::WHITE);
        let state = match g.net.paid() {
            None => tr("Aboneliğin yok", "No subscription").to_string(),
            Some(q) => {
                let left = ((g.net.until - g.hours()) / 24.0).max(0.0);
                format!("{}   ·   {} {}", q.name, left.ceil(), tr("gün kaldı", "days left"))
            }
        };
        p.u.text(Font::Text, x + 28.0, p.y + 58.0, &state, desk::WHITE);
        let used = format!("{} {:.1} GB", tr("Bu hafta", "This week"), g.net.used / 1024.0);
        p.u.text(Font::Small, x + 28.0, p.y + 90.0, &used, [186, 222, 220, 255]);
        let (big, small) = match g.net.test {
            Some((_, v)) => (format!("{v:.0}"), "Mbit/s"),
            None => ("–".into(), "Mbit/s"),
        };
        let e = p.u.measure(Font::Figure, &big);
        p.u.text(Font::Figure, x + w - 220.0 - e, p.y + 40.0, &big, desk::WHITE);
        p.u.text(Font::Small, x + w - 212.0, p.y + 66.0, small, [186, 222, 220, 255]);
        let running = g.net.test.is_some_and(|t| t.0 > 0.0);
        p.button([x + w - 150.0, p.y + 44.0, 122.0, 34.0], if running { tr("Ölçülüyor", "Measuring") } else { tr("Hız testi", "Speed test") }, true, (!running && g.online()).then_some(Tap::Measure));
        if let Some((left, _)) = g.net.test.filter(|t| t.0 > 0.0) {
            p.u.rect(x, p.y + 119.0, w * (1.0 - left / TEST), 3.0, [120, 226, 210, 255]);
        }
        p.y += 138.0;
        let n = PLANS.len() as f32;
        let cw = (w - 40.0 - (n - 1.0) * 14.0) / n;
        for (k, q) in PLANS.iter().enumerate() {
            let c = [x + 20.0 + k as f32 * (cw + 14.0), p.y, cw, 150.0];
            p.card(c);
            let mine = g.net.plan == k + 1;
            if mine {
                p.u.rect(c[0] + 16.0, c[1], 34.0, 3.0, DEEP);
            }
            p.u.text(Font::Label, c[0] + 16.0, c[1] + 14.0, q.name, ink);
            let s = format!("{:.0}", q.speed);
            let e = p.u.measure(Font::Name, &s);
            p.u.text(Font::Name, c[0] + 15.0, c[1] + 36.0, &s, ink);
            p.u.text(Font::Small, c[0] + 21.0 + e, c[1] + 56.0, "Mbit/s", dim);
            p.u.text(Font::Small, c[0] + 16.0, c[1] + 80.0, &format!("{} / {}", money(q.price), tr("hafta", "week")), dim);
            p.button(
                [c[0] + 14.0, c[1] + 104.0, cw - 28.0, 32.0],
                if mine { tr("Kullanıyorsun", "Your plan") } else { tr("Bu tarifeye geç", "Switch to this") },
                !mine,
                (!mine).then_some(Tap::Subscribe(k)),
            );
        }
        p.y += 166.0;
        p.switch(icon::AGAIN, tr("Her hafta yenile", "Renew every week"), tr("Süre dolunca ücret bakiyenden alınır", "The fee is taken from your balance when the week ends"), g.net.renew, Tap::Renew);
        p.heading(tr("Hattın", "Your line"));
        let light = |on: bool, bad: bool| {
            if bad {
                (tr("Kırmızı", "Red"), BAD)
            } else if on {
                (tr("Yeşil", "Green"), GOOD)
            } else {
                (tr("Kapalı", "Off"), dim)
            }
        };
        let (on, ready) = (g.modem().is_some(), g.modem().is_some() && g.net.boot <= 0.0);
        for (sign, name, about, end) in [
            (icon::POWER, tr("Güç", "Power"), tr("Televizyon ünitesindeki cihaz", "The box on the TV bench"), light(on, false)),
            (
                icon::GLOBE,
                tr("Hat", "Line"),
                if g.net.boot > 0.0 && on { tr("Bağlanıyor", "Connecting") } else { tr("Kıyı Fiber santrali", "Kıyı Fibre exchange") },
                light(ready, ready && g.net.plan == 0),
            ),
        ] {
            p.row((sign, DEEP), name, about, end, None);
        }
        let bars = format!("{}/4", g.wifi());
        p.row((icon::WIFI, DEEP), &g.net.air.name, tr("Duvarlar ve uzaklık sinyali düşürür", "Walls and distance weaken the signal"), (&bars, ink), None);
        p.row(
            (icon::GEAR, DEEP),
            tr("Modem ayarları", "Modem settings"),
            tr("Şifre, bağlı cihazlar, gece kapatma", "Password, connected devices, off at night"),
            (tr("Aç", "Open"), ink),
            Some(Tap::Go(Site::Modem)),
        );
        p.u.rect(x + 20.0, p.y, w - 40.0, 1.0, line);
        p.y += 12.0;
    }
    /// Every settlement of the map with its height and distance; a click sets the route.
    pub fn guide(p: &mut Pen, g: &Game) {
        let (x, w) = (p.left(), p.wide());
        p.u.rect(x, p.y, w, 76.0, [92, 74, 48, 255]);
        p.u.text(Font::Head, x + 28.0, p.y + 12.0, tr("Körfez Rehberi", "Gulf Guide"), desk::WHITE);
        p.u.text(Font::Small, x + 29.0, p.y + 46.0, tr("Bir yere tıkla, rotası haritana düşsün", "Click a place to route to it"), [226, 212, 186, 255]);
        p.y += 88.0;
        let here = g.me.pos.xz();
        for (title, pick) in [(["Şehirler", "Cities"], 0), (["Kasabalar", "Towns"], 1), (["Köyler", "Villages"], 2), (["Görülecek yerler", "Places to see"], 3), (["Mola yerleri", "Rest stops"], 4)]
        {
            p.heading(tr(title[0], title[1]));
            let mut list: Vec<_> = g
                .world
                .places
                .iter()
                .filter(|q| match q.kind {
                    Kind::City => pick == 0,
                    Kind::Town => pick == 1,
                    Kind::Village => pick == 2,
                    Kind::Stop => pick == 4,
                    _ => pick == 3,
                })
                .map(|q| {
                    let at = g.world.node(crate::world::ni(q.node.0, q.node.1));
                    (q, at, (at - here).len())
                })
                .collect();
            list.sort_by(|a, b| a.2.total_cmp(&b.2));
            for (q, at, far) in list {
                let sign = match q.kind {
                    Kind::City => icon::GLOBE,
                    Kind::Village | Kind::Town => icon::HOME,
                    _ => icon::PIN,
                };
                let about = format!("{} {:.0} m", tr("Rakım", "Altitude"), g.world.height(at).max(0.0));
                p.row((sign, [128, 98, 58, 255]), q.name, &about, (&format!("{:.1} km", far / 1000.0), p.look.dim), Some(Tap::Way(at)));
            }
        }
    }
    pub fn measure(g: &mut Game) {
        g.net.test = Some((TEST, 0.0));
    }
}
