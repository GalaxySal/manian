//! Programs on the computer: which are installed, which open by themselves, and fetching one back.
use crate::audio::{self, Snd};
use crate::desk::{APPS, App, Desk, Pen, RED, Tap, about, badge};
use crate::frost::Look;
use crate::gadgets::DISK;
use crate::game::Game;
use crate::math::*;
use crate::ui::{Font, fade, icon, tr};
use std::collections::BTreeMap;

/// Seconds an installation takes once everything has come down.
const SETTLE: f32 = 6.0;

/// Which programs are off the computer and which open when it starts, a bit for each in the order of `APPS`.
#[derive(Default, Clone, Copy)]
pub struct Shelf {
    gone: u32,
    auto: u32,
}
/// A program on its way: megabytes left, then seconds.
pub struct Fetch {
    app: App,
    left: f32,
    settle: f32,
}
fn bit(a: App) -> u32 {
    APPS.iter().position(|x| x.0 == a).map_or(0, |i| 1 << i)
}
/// The system cannot do without these.
fn built_in(a: App) -> bool {
    matches!(a, App::Files | App::Web | App::Settings | App::Monitor | App::Programs | App::Prompt)
}
/// Megabytes on the disk.
pub fn weight(a: App) -> f32 {
    match a {
        App::Race => 1480.0,
        App::Maps => 410.0,
        App::Files | App::Settings => 60.0,
        App::Web => 260.0,
        App::Lights => 118.0,
        App::Music => 74.0,
        App::Mail => 52.0,
        App::Mines | App::Snake => 26.0,
        App::Notes | App::Calc | App::Prompt | App::Monitor | App::Programs => 12.0,
    }
}
fn purpose(a: App) -> [&'static str; 2] {
    match a {
        App::Files => ["Notların ve fotoğrafların", "Your notes and photos"],
        App::Web => ["İnternet sitelerini açar", "Opens websites"],
        App::Mail => ["Gelen mesajların", "Messages you receive"],
        App::Notes => ["Yazı yazıp saklarsın", "Write things down and keep them"],
        App::Music => ["Radyo dinlersin", "Listen to the radio"],
        App::Maps => ["Yol tarifi alırsın", "Find your way"],
        App::Lights => ["Klavyenin ve odanın ışıkları", "Lights of the keyboard and the room"],
        App::Settings => ["Renkler, ses, güncellemeler", "Colours, sound, updates"],
        App::Calc => ["Hesap yapar", "Does sums"],
        App::Prompt => ["Bilgisayara yazıyla komut verirsin", "Tell the computer what to do in writing"],
        App::Mines => ["Mayınlara basmadan tarlayı aç", "Clear the field without hitting a mine"],
        App::Snake => ["Yemi topla, duvara çarpma", "Eat, and mind the walls"],
        App::Race => ["Yarış oyunu, oyun bilgisayarında açılır", "Racing game for the gaming computer"],
        App::Monitor => ["Bilgisayarın ne kadar çalıştığı", "How hard the computer is working"],
        App::Programs => ["Bu liste", "This list"],
    }
}
impl Shelf {
    pub fn has(self, a: App) -> bool {
        self.gone & bit(a) == 0
    }
    pub fn starts(self) -> impl Iterator<Item = App> {
        APPS.iter().map(|x| x.0).filter(move |a| self.auto & bit(*a) != 0 && self.has(*a))
    }
}
impl Game {
    pub fn save_programs(&self, m: &mut BTreeMap<String, String>) {
        m.insert("programs".into(), format!("{} {}", self.rig.shelf.gone, self.rig.shelf.auto));
    }
    pub fn load_programs(&mut self, m: &BTreeMap<String, String>) {
        let keep = APPS.iter().filter(|a| !built_in(a.0)).map(|a| bit(a.0)).sum::<u32>();
        self.rig.shelf = match crate::config::list(m, "programs")[..] {
            [gone, auto] => Shelf { gone: gone as u32 & keep, auto: auto as u32 },
            _ => Shelf::default(),
        };
    }
}
impl Desk {
    pub fn program_act(&mut self, g: &mut Game, t: Tap) {
        match t {
            Tap::Remove(a) if !built_in(a) => {
                self.close(a);
                g.rig.shelf.gone |= bit(a);
                if a == App::Music {
                    g.cell.tune = 0;
                }
                audio::ui(Snd::Switch);
            }
            Tap::Install(a) if self.fetch.is_none() => {
                if !g.online() {
                    self.said = Some((["Kurmak için internet gerekiyor.", "Installing needs the internet."], 4.0));
                    return;
                }
                self.fetch = Some(Fetch { app: a, left: weight(a), settle: SETTLE });
            }
            Tap::Auto(a) => g.rig.shelf.auto ^= bit(a),
            _ => {}
        }
    }
    pub fn run_fetch(&mut self, g: &mut Game, dt: f32) {
        let Some(f) = &mut self.fetch else { return };
        if f.left > 0.0 {
            let got = (g.speed() / 8.0 * dt).min(f.left);
            f.left = if f.left - got < 0.01 { 0.0 } else { f.left - got };
            g.transfer(got);
            return;
        }
        f.settle -= dt * if g.rig.parts.at(DISK) { 3.0 } else { 1.0 };
        if f.settle <= 0.0 {
            g.rig.shelf.gone &= !bit(f.app);
            self.fetch = None;
            self.said = Some((["Program kuruldu, kullanabilirsin.", "The program is installed and ready."], 4.0));
            audio::ui(Snd::Click);
        }
    }
    /// Whether a program is coming down or, if not, being set up.
    pub fn fetching(&self) -> Option<bool> {
        self.fetch.as_ref().map(|f| f.left > 0.0)
    }
    pub fn programs(&self, p: &mut Pen, g: &Game) {
        let (x, w) = (p.left() + 18.0, p.wide() - 36.0);
        let Look { ink, dim, tone, dark, .. } = p.look;
        let red = if dark { [240, 134, 112, 255] } else { RED };
        p.heading(tr("Programlar", "Programs"));
        p.label(tr(
            "Hepsi yerli ve ekran kartıyla hızlandırılmıştır. Açılışta başlat dersen bilgisayar açılınca kendisi gelir.",
            "All native and drawn by the graphics card. Those set to open at start-up come by themselves.",
        ));
        let mut list: Vec<App> = APPS.iter().map(|a| a.0).filter(|a| *a != App::Programs).collect();
        list.sort_by_key(|a| (!g.rig.shelf.has(*a), built_in(*a)));
        for a in list {
            let (name, sign, col, _) = about(a);
            let (has, open) = (g.rig.shelf.has(a), self.wins.iter().any(|w| w.app == a));
            let load = self.fetch.as_ref().filter(|f| f.app == a);
            let c = [x, p.y, w, 62.0];
            p.card(c);
            badge(p.u, v2(x + 30.0, p.y + 31.0), 36.0, sign, if has { col } else { fade(col, 0.45) });
            p.u.text(Font::Label, x + 60.0, p.y + 10.0, name, ink);
            let [a1, a2] = purpose(a);
            let state = match load {
                Some(f) if f.left > 0.0 && !g.online() => tr("İnternet gelince sürer", "Resumes when you're online").to_string(),
                Some(f) if f.left > 0.0 => format!("{} {:.0} / {:.0} MB", tr("İndiriliyor", "Downloading"), weight(a) - f.left, weight(a)),
                Some(_) => tr("Kuruluyor", "Installing").into(),
                None if !has => format!("{}   ·   {:.0} MB", tr("Kaldırıldı", "Removed"), weight(a)),
                None if open => format!("{}   ·   {:.0} MB   ·   {}", tr("Açık", "Running"), weight(a), tr(a1, a2)),
                None => format!("{:.0} MB   ·   {}", weight(a), tr(a1, a2)),
            };
            let state = p.cut(Font::Small, &state, w - 60.0 - 356.0);
            p.u.text(Font::Small, x + 60.0, p.y + 32.0, &state, if open { tone } else { dim });
            let y = p.y + 15.0;
            if has {
                let auto = g.rig.shelf.auto & bit(a) != 0;
                let r = [x + w - 346.0, y, 150.0, 32.0];
                if p.tap(r, Tap::Auto(a)) {
                    p.u.round(r, 5.0, fade(ink, 0.05));
                }
                p.u.round([r[0] + 8.0, y + 8.0, 16.0, 16.0], 4.0, if auto { tone } else { fade(ink, 0.35) });
                if !auto {
                    p.u.round([r[0] + 9.5, y + 9.5, 13.0, 13.0], 3.0, p.look.card);
                } else {
                    let q = v2(r[0] + 16.0, y + 16.0);
                    p.u.line(q + v2(-4.0, 0.0), q + v2(-1.0, 3.5), 2.0, p.look.card);
                    p.u.line(q + v2(-1.0, 3.5), q + v2(4.5, -3.5), 2.0, p.look.card);
                }
                p.u.text(Font::Small, r[0] + 32.0, y + 7.0, tr("Açılışta başlat", "Open at start-up"), if auto { ink } else { dim });
                let (word, tap) = if open { (tr("Kapat", "Close"), Tap::Close(a)) } else { (tr("Aç", "Open"), Tap::Launch(a)) };
                p.button([x + w - 188.0, y, 84.0, 32.0], word, !open, Some(tap));
                if built_in(a) {
                    p.u.mid(Font::Small, x + w - 53.0, y + 7.0, tr("Sistemin", "System"), dim);
                } else {
                    let r = [x + w - 96.0, y, 84.0, 32.0];
                    let over = p.tap(r, Tap::Remove(a));
                    p.u.round(r, 5.0, fade(red, if over { 0.24 } else { 0.12 }));
                    p.u.mid(Font::Label, r[0] + 42.0, y + 5.0, tr("Kaldır", "Remove"), red);
                }
            } else {
                p.button([x + w - 96.0, y, 84.0, 32.0], if load.is_some() { "…" } else { tr("Kur", "Install") }, true, self.fetch.is_none().then_some(Tap::Install(a)));
            }
            if let Some(f) = load.filter(|f| f.left > 0.0) {
                p.u.rect(x + 6.0, p.y + 59.0, (w - 12.0) * (1.0 - f.left / weight(a)), 3.0, tone);
            }
            p.y += 69.0;
        }
        p.row(
            (icon::AGAIN, about(App::Settings).2),
            tr("Güncellemeler", "Updates"),
            tr("Yeni sürümler Ayarlar'da", "New releases are in Settings"),
            (tr("Aç", "Open"), dim),
            Some(Tap::Launch(App::Settings)),
        );
    }
}
