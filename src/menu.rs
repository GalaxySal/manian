//! Title, pause, settings and key binding pages.
use crate::audio::{self, Snd};
use crate::config::{self, ACTS, Act, Input, Settings};
use crate::game::Game;
use crate::math::*;
use crate::ui::{Font, INK, OXIDE, PAPER, Ui, fade, set_lang, tr};

const DRIVERS: [&str; 4] = ["-", "Direct3D 10", "OpenGL 3.3", "Direct3D 9"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Main,
    Graphics,
    Settings,
    Keys,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Resume,
    New,
    Load,
    Save,
    Title,
    Quit,
}
#[derive(Default)]
pub struct Menu {
    pub page: Page,
    cursor: usize,
    binding: bool,
    last: V2,
    slide: f32,
}
const RESTART: [&str; 2] = ["Yeniden başlatınca geçerli olur", "Applies after a restart"];

impl Menu {
    pub fn open(&mut self) {
        *self = Self::default();
    }

    /// Draws the sheet and reports the chosen entry. `playing` separates the pause menu from the title.
    pub fn update(&mut self, u: &mut Ui, input: &Input, set: &mut Settings, g: &Game, playing: bool, saved: bool, dt: f32) -> Option<Pick> {
        let (paper, ink) = if set.dark { ([24, 28, 32, 255], [232, 226, 211, 255]) } else { (PAPER, INK) };
        self.slide = damp(self.slide, 1.0, 9.0, dt);
        let wide = if self.page == Page::Main { 430.0 } else { 700.0 };
        let left = (self.slide - 1.0) * wide;
        u.rect(left, 0.0, wide, u.h, paper);
        u.rect(left + wide, 0.0, 5.0, u.h, OXIDE);
        let x = left + 62.0;
        if self.page == Page::Main {
            u.text(Font::Title, x - 5.0, 96.0, "Manian", ink);
        } else {
            let t = match self.page {
                Page::Graphics => tr("Grafik", "Graphics"),
                Page::Settings => tr("Ayarlar", "Settings"),
                _ => tr("Tuşlar", "Controls"),
            };
            u.text(Font::Name, x, 52.0, t, ink);
        }
        let cur = input.cursor * (1.0 / u.k);
        let moved = (cur - self.last).len() > 1.0;
        self.last = cur;
        let click = input.key(config::MOUSE);
        let go = input.key(0x0D) || input.pad_key(0x1000);
        let back = input.key(0x1B) || input.pad_key(0x2000);
        let up = input.key(0x26) || input.key(0x57) || input.pad_key(1);
        let down = input.key(0x28) || input.key(0x53) || input.pad_key(2);
        let side = i32::from(input.key(0x27) || input.key(0x44) || input.pad_key(8)) - i32::from(input.key(0x25) || input.key(0x41) || input.pad_key(4));

        if self.binding
            && let Some(k) = input.hit.first().copied()
        {
            if k != 0x1B
                && let Some(old) = set.keys.get(self.cursor).copied()
            {
                for s in &mut set.keys {
                    if *s == k {
                        *s = old;
                    }
                }
                put(&mut set.keys, self.cursor, k);
                set.save();
            }
            self.binding = false;
            audio::ui(Snd::Click);
        }
        let pages = [(Err(Page::Graphics), tr("Grafik", "Graphics")), (Err(Page::Settings), tr("Ayarlar", "Settings")), (Err(Page::Keys), tr("Tuşlar", "Controls"))];
        let mut main: Vec<(Result<Pick, Page>, &str)> = if playing {
            vec![(Ok(Pick::Resume), tr("Devam et", "Resume")), (Ok(Pick::Save), tr("Kaydet", "Save")), (Ok(Pick::Load), tr("Son kaydı yükle", "Load last save"))]
        } else {
            let mut v = vec![(Ok(Pick::New), tr("Yeni oyun", "New game"))];
            if saved {
                v.insert(0, (Ok(Pick::Load), tr("Kaldığın yerden", "Continue")));
            }
            v
        };
        main.extend(pages);
        main.push(if playing { (Ok(Pick::Title), tr("Ana menü", "Main menu")) } else { (Ok(Pick::Quit), tr("Çıkış", "Quit")) });
        let rows: Vec<(String, String)> = match self.page {
            Page::Main => main.iter().map(|m| (m.1.to_string(), String::new())).collect(),
            Page::Graphics => Self::graphics(set),
            Page::Settings => Self::settings(set),
            Page::Keys => ACTS.iter().zip(set.keys).map(|(a, k)| (tr(a.1[0], a.1[1]).to_string(), config::key_name(k))).collect(),
        };
        let (top, row) = match self.page {
            Page::Main => (290.0, 46.0),
            Page::Graphics => (112.0, 43.0),
            Page::Settings => (122.0, 42.0),
            Page::Keys => (112.0, 35.0),
        };
        let font = if self.page == Page::Main { Font::Head } else { Font::Text };
        let n = rows.len();
        if !self.binding {
            if up || down {
                self.cursor = (self.cursor + if up { n - 1 } else { 1 }) % n.max(1);
                audio::ui(Snd::Tick);
            }
            if moved && cur.x < wide {
                let i = ((cur.y - top) / row).floor();
                if i >= 0.0 && (i as usize) < n && i as usize != self.cursor {
                    self.cursor = i as usize;
                    audio::ui(Snd::Tick);
                }
            }
        }
        for (i, (a, b)) in rows.iter().enumerate() {
            let y = top + i as f32 * row;
            let on = i == self.cursor;
            if on {
                u.rect(left, y, wide, row, ink);
            }
            let c = if on { paper } else { ink };
            let ty = y + (row - u.line_height(font)) * 0.5;
            u.text(font, x, ty, a, c);
            if !b.is_empty() {
                let b = if on && self.binding { "…" } else { b };
                let t = u.measure(font, b);
                u.text(font, left + wide - 62.0 - t, ty, b, c);
            }
            if !on && self.page != Page::Main {
                u.rect(x, y + row - 1.0, wide - 124.0, 1.0, fade(ink, 0.14));
            }
        }
        let over = cur.x < wide && cur.y >= top && cur.y < top + row * n as f32;
        let hit = go || click && over;
        if self.page == Page::Main {
            if playing {
                let s = &g.stats;
                let lines = [
                    format!("{} {}    ₺{}", tr("Gün", "Day"), g.day, g.me.money),
                    format!("{} {:.1} km", tr("Sürülen yol", "Distance driven"), s.km),
                    format!("{} {}    {} {}", tr("İş", "Jobs"), s.jobs, tr("Gözaltı", "Arrests"), s.arrests),
                ];
                for (i, l) in lines.iter().enumerate() {
                    u.text(Font::Text, x, u.h - 120.0 + i as f32 * 26.0, l, ink);
                }
            } else {
                let own = tr(
                    "Bağımsız, özgün bir oyun. Rockstar Games, Take-Two veya başka bir şirketle bağlantısı ya da onayı yoktur.",
                    "An independent, original game. Not affiliated with or endorsed by Rockstar Games, Take-Two or any other company.",
                );
                let lines = u.wrap(Font::Tiny, own, wide - 100.0);
                for (i, l) in lines.iter().enumerate() {
                    u.text(Font::Tiny, x, u.h - 28.0 - (lines.len() - i) as f32 * 18.0, l, [ink[0], ink[1], ink[2], 170]);
                }
                let foot = u.h - 64.0 - lines.len() as f32 * 18.0;
                for (i, l) in ["Harmankent · Çamdoruk · Mirasol · Valdara", "Kordelya · Taşhisar · Demirkent"].into_iter().enumerate() {
                    u.text(Font::Text, x, foot - i as f32 * 26.0, l, ink);
                }
            }
        } else {
            let t = match self.page {
                Page::Keys if self.binding => tr("Yeni tuşa bas. Esc vazgeçer.", "Press the new key. Esc cancels."),
                Page::Keys => tr("Enter ile değiştir. Esc geri döner.", "Enter to rebind. Esc goes back."),
                _ => tr("Sol ve sağ ile değiştir. Esc geri döner.", "Left and right to change. Esc goes back."),
            };
            u.text(Font::Tiny, x, u.h - 44.0, t, ink);
        }
        if self.binding {
            return None;
        }
        match self.page {
            Page::Main => {
                if hit && let Some((p, _)) = main.get(self.cursor) {
                    audio::ui(Snd::Click);
                    match p {
                        Ok(p) => return Some(*p),
                        Err(page) => (self.page, self.cursor) = (*page, 0),
                    }
                    return None;
                }
                if back && playing {
                    return Some(Pick::Resume);
                }
            }
            Page::Graphics | Page::Settings => {
                let d = if hit { 1 } else { side };
                if d != 0 {
                    if self.page == Page::Graphics {
                        Self::tune(set, self.cursor, d)
                    } else {
                        Self::change(set, self.cursor, d)
                    }
                    set_lang(set.lang);
                    set.save();
                    audio::ui(Snd::Click);
                }
            }
            Page::Keys if hit => {
                self.binding = true;
                audio::ui(Snd::Click);
            }
            Page::Keys => {}
        }
        if back && self.page != Page::Main {
            self.page = Page::Main;
            self.cursor = 0;
        }
        None
    }

    fn rows<const N: usize>(list: [([&str; 2], String); N]) -> Vec<(String, String)> {
        list.into_iter().map(|(l, v)| (tr(l[0], l[1]).to_string(), v)).collect()
    }
    fn graphics(s: &Settings) -> Vec<(String, String)> {
        let step = |i: usize| [tr("Düşük", "Low"), tr("Orta", "Medium"), tr("Yüksek", "High"), tr("Çok yüksek", "Very high")].get(i).copied().unwrap_or(tr("Özel", "Custom")).to_string();
        let mut rows = Self::rows([
            (["Kalite", "Quality"], step(s.preset().unwrap_or(9))),
            (["Çözünürlük ölçeği", "Resolution scale"], if s.scale > 0.0 { part(s.scale) } else { tr("Otomatik", "Automatic").into() }),
            (["Hedef kare hızı", "Target frame rate"], format!("{:.0}", s.target)),
            (["Gölgeler", "Shadows"], if s.shadow == 0 { yes(false) } else { step(s.shadow as usize - 1) }),
            (["Doku süzme", "Texture filtering"], step(s.filter as usize)),
            (["Kenar yumuşatma", "Edge smoothing"], yes(s.smooth)),
            (["Işık parlaması", "Bloom"], yes(s.bloom)),
            (["Görüş mesafesi", "View distance"], part(s.reach)),
            (["Kalabalık ve trafik", "Crowds and traffic"], part(s.crowd)),
            (["Keskinlik", "Sharpness"], part(s.sharpen)),
            (["Parlaklık", "Brightness"], part(s.gamma)),
            (["Görüş açısı", "Field of view"], format!("{:.0}°", s.fov)),
            (["Tam ekran", "Full screen"], yes(s.full)),
            (["Dikey eşitleme", "Vertical sync"], yes(s.vsync)),
            (["Kare hızını göster", "Show frame rate"], yes(s.meter)),
            (
                ["Görüntü sürücüsü", "Renderer"],
                match s.backend {
                    0 => format!("{} ({})", tr("Otomatik", "Automatic"), DRIVERS.at(s.active as usize)),
                    b => format!("{}{}", DRIVERS.at(b as usize), if b == s.active { "" } else { " *" }),
                },
            ),
        ]);
        if s.backend != 0 && s.backend != s.active {
            rows.push((format!("* {}", tr(RESTART[0], RESTART[1])), String::new()));
        }
        rows
    }
    fn tune(s: &mut Settings, row: usize, d: i32) {
        let k = d as f32;
        let level = |v: u8, n: i32| (i32::from(v) + d).rem_euclid(n) as u8;
        match row {
            0 => s.apply(d),
            1 => {
                // Automatic sits below the lowest fixed step.
                let i = (if s.scale > 0.0 { ((s.scale - 0.4) * 10.0).round() as i32 } else { 0 } + d).rem_euclid(7);
                s.scale = if i == 0 { 0.0 } else { 0.4 + i as f32 * 0.1 };
            }
            2 => s.target = if s.target + k * 15.0 > 240.0 { 30.0 } else { (s.target + k * 15.0).max(30.0) },
            3 => s.shadow = level(s.shadow, 4),
            4 => s.filter = level(s.filter, 3),
            5 => s.smooth = !s.smooth,
            6 => s.bloom = !s.bloom,
            7 => s.reach = (s.reach + k * 0.1).clamp(0.5, 1.5),
            8 => s.crowd = (s.crowd + k * 0.25).clamp(0.25, 1.5),
            9 => s.sharpen = turn(s.sharpen + k * 0.15),
            10 => s.gamma = (s.gamma + k * 0.05).clamp(0.7, 1.4),
            11 => s.fov = (s.fov + k * 4.0).clamp(50.0, 90.0),
            12 => s.full = !s.full,
            13 => s.vsync = !s.vsync,
            14 => s.meter = !s.meter,
            15 => s.backend = level(s.backend, 4),
            _ => {}
        }
    }

    fn settings(s: &Settings) -> Vec<(String, String)> {
        Self::rows([
            (["Dil", "Language"], tr("Türkçe", "English").to_string()),
            (["Fare hassasiyeti", "Mouse sensitivity"], format!("{:.1}", s.mouse)),
            (["Dikey bakışı ters çevir", "Invert vertical look"], yes(s.invert)),
            (["Genel ses", "Master volume"], part(s.volume[0])),
            (["Efektler", "Effects"], part(s.volume[1])),
            (["Müzik", "Music"], part(s.volume[2])),
            (["Karanlık tema", "Dark theme"], yes(s.dark)),
            (["Geri manevra yardımı", "Help in reverse"], yes(s.assist)),
        ])
    }
    fn change(s: &mut Settings, row: usize, d: i32) {
        let k = d as f32;
        match row {
            0 => s.lang ^= 1,
            1 => s.mouse = (s.mouse + k * 0.1).clamp(0.2, 3.0),
            2 => s.invert = !s.invert,
            6 => s.dark = !s.dark,
            7 => s.assist = !s.assist,
            _ => {
                if let Some(v) = s.volume.get_mut(row - 3) {
                    *v = turn(*v + k * 0.1);
                }
            }
        }
    }
}
fn yes(b: bool) -> String {
    if b { tr("Açık", "On") } else { tr("Kapalı", "Off") }.to_string()
}
fn part(v: f32) -> String {
    format!("%{:.0}", v * 100.0)
}
/// Wraps a 0..1 slider past either end.
fn turn(v: f32) -> f32 {
    if v > 1.001 {
        0.0
    } else if v < -0.001 {
        1.0
    } else {
        v
    }
}
pub fn wants_pause(input: &Input, set: &Settings) -> bool {
    input.pressed(set, Act::Pause) || input.key(0x1B)
}
