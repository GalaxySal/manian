//! Starts the game and holds the choices worth making before it opens.
#![windows_subsystem = "windows"]
use shell::paint::{BODY, HEAD, INK, Image, NAME, OXIDE, PAPER, fade, theme};
use shell::window::{self, App, Do, Page};
use shell::{GAME, VERSION, here, read_map, system, write_map};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Instant;

const SIZE: [f32; 2] = [1020.0, 600.0];
const SIDE: f32 = 372.0;
const PLAY: u32 = 100;
const FOLDERS: u32 = 200;

/// Shadows, filtering, smoothing, bloom, view distance and crowd, as the game's own quality levels set them.
const QUALITY: [[&str; 6]; 4] = [["1", "0", "0", "0", "0.7", "0.5"], ["1", "1", "1", "1", "0.9", "0.75"], ["2", "1", "1", "1", "1", "1"], ["3", "2", "1", "1", "1.3", "1.25"]];
const FIELDS: [&str; 6] = ["shadow", "filter", "smooth", "bloom", "reach", "crowd"];

struct Launcher {
    root: PathBuf,
    set: BTreeMap<String, String>,
    slot: BTreeMap<String, String>,
    street: Option<Image>,
    game: Option<(Child, Instant)>,
    said: Option<[&'static str; 2]>,
    /// The way the last arrow pointed.
    way: f32,
    away: bool,
}
impl Launcher {
    fn new(root: PathBuf) -> Self {
        let mut l = Self { root, set: BTreeMap::new(), slot: BTreeMap::new(), street: None, game: None, said: None, way: 1.0, away: false };
        l.refresh();
        l
    }
    fn refresh(&mut self) {
        self.set = read_map(&self.root.join("save/settings.txt"));
        self.slot = read_map(&self.root.join("save/slot.txt"));
        if !self.set.contains_key("lang") {
            self.set.insert("lang".into(), if system::turkish() { "0" } else { "1" }.into());
        }
    }
    fn number(&self, k: &str, or: usize) -> usize {
        self.set.get(k).and_then(|v| v.parse::<f32>().ok()).map_or(or, |v| v as usize)
    }
    fn tr(&self, [t, e]: [&'static str; 2]) -> &'static str {
        if self.number("lang", 0) == 1 { e } else { t }
    }
    fn quality(&self) -> Option<usize> {
        let near = |k: &str, want: &str| {
            let want: f32 = want.parse().unwrap_or(0.0);
            // A key that is missing stands for the third level, the game's own default.
            let i = FIELDS.iter().position(|f| *f == k).unwrap_or(0);
            let usual = QUALITY[2].get(i).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            (self.set.get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(usual) - want).abs() < 0.01
        };
        QUALITY.iter().position(|q| FIELDS.iter().zip(q).all(|(k, v)| near(k, v)))
    }
    fn rows(&self) -> [([&'static str; 2], String); 5] {
        let quality = self.quality().and_then(|q| [["Düşük", "Low"], ["Orta", "Medium"], ["Yüksek", "High"], ["Çok yüksek", "Very high"]].get(q).copied()).unwrap_or(["Özel", "Custom"]);
        let driver = [["Otomatik", "Automatic"], ["Direct3D 10", "Direct3D 10"], ["OpenGL 3.3", "OpenGL 3.3"], ["Direct3D 9", "Direct3D 9"]];
        [
            (["Dil", "Language"], self.tr(["Türkçe", "English"]).into()),
            (["Görüntü", "Display"], self.tr(if self.number("full", 1) == 1 { ["Tam ekran", "Full screen"] } else { ["Pencere", "Window"] }).into()),
            (["Kalite", "Quality"], self.tr(quality).into()),
            (["Sürücü", "Renderer"], self.tr(driver.get(self.number("backend", 0)).copied().unwrap_or(driver[0])).into()),
            (["Tema", "Theme"], self.tr(if self.dark() { ["Karanlık", "Dark"] } else { ["Açık", "Light"] }).into()),
        ]
    }
    fn turn(&mut self, row: u32, by: usize) {
        let step = |v: usize, n: usize| ((v + by) % n).to_string();
        match row {
            0 => drop(self.set.insert("lang".into(), step(self.number("lang", 0), 2))),
            1 => drop(self.set.insert("full".into(), step(self.number("full", 1), 2))),
            2 => {
                let q = self.quality().map_or(2, |q| (q + by) % 4);
                for (k, v) in FIELDS.iter().zip(QUALITY.get(q).unwrap_or(&QUALITY[2])) {
                    self.set.insert((*k).into(), (*v).into());
                }
            }
            3 => drop(self.set.insert("backend".into(), step(self.number("backend", 0), 4))),
            _ => drop(self.set.insert("dark".into(), step(self.number("dark", 1), 2))),
        }
        self.keep();
    }
    fn keep(&mut self) {
        if write_map(&self.root.join("save/settings.txt"), &self.set).is_err() {
            self.said = Some(["Ayarlar kaydedilemedi: klasöre yazılamıyor.", "Settings were not saved: the folder is read-only."]);
        }
    }
    fn play(&mut self) -> Do {
        self.said = None;
        self.keep();
        match Command::new(self.root.join(GAME)).current_dir(&self.root).spawn() {
            Ok(c) => {
                self.game = Some((c, Instant::now()));
                // The street comes closer while the game opens; tick() hides the window.
                Do::Repaint
            }
            Err(_) => {
                self.said = Some(["manian.exe bulunamadı. Kurucuyu yeniden çalıştır.", "manian.exe is missing. Run the installer again."]);
                Do::Repaint
            }
        }
    }
}
impl App for Launcher {
    fn draw(&mut self, p: &mut Page) {
        let [w, h] = SIZE;
        let left = w - SIDE;
        if self.street.is_none() {
            self.street = Image::decode(include_bytes!("../../../../assets/shell/street.jpg"));
        }
        if let Some(i) = &self.street {
            let near = p.glide(PLAY, f32::from(u8::from(self.game.is_some())), 600.0);
            p.c.picture(i, [0.0, 0.0, left, h], 1.0 + near * 0.07);
        }
        p.c.blend([0.0, h * 0.5, left, h * 0.5], ([0.0, h * 0.5 - 1.0], fade(INK, 0.0)), ([0.0, h], fade(INK, 0.92)));
        p.c.text(NAME, 74.0, false, [34.0, h - 172.0], "Manian", PAPER);
        let list = |k: &str| self.slot.get(k).map(|v| v.split(' ').filter_map(|x| x.parse::<f32>().ok()).collect::<Vec<_>>()).unwrap_or_default();
        let (time, stats) = (list("time"), list("stats"));
        match (time.as_slice(), self.slot.get("money")) {
            ([day, hour, ..], Some(money)) => {
                let done = self.slot.get("done").map_or(0, |d| d.split_whitespace().count());
                let clock = format!("{:02}:{:02}", *hour as u32, (hour.fract() * 60.0) as u32);
                let facts = [
                    (self.tr(["Gün", "Day"]), format!("{day:.0}, {clock}")),
                    (self.tr(["Para", "Money"]), format!("₺{money}")),
                    (self.tr(["Görev", "Missions"]), done.to_string()),
                    (self.tr(["Yol", "Driven"]), format!("{:.0} km", stats.first().copied().unwrap_or(0.0))),
                ];
                let mut x = 38.0;
                for (k, v) in facts {
                    let a = p.c.text(BODY, 12.5, false, [x, h - 80.0], k, fade(PAPER, 0.7));
                    let b = p.c.text(HEAD, 20.0, false, [x, h - 62.0], &v, PAPER);
                    x += a.max(b) + 36.0;
                }
            }
            _ => {
                p.c.text(BODY, 15.0, false, [38.0, h - 60.0], self.tr(["Kayıt yok. Hikâye baştan başlayacak.", "No saved game. The story starts from the beginning."]), fade(PAPER, 0.85));
            }
        }
        p.c.text(BODY, 10.5, false, [38.0, h - 21.0], self.tr(shell::OWN), fade(PAPER, 0.6));
        let t = theme(false).mix(theme(true), p.glide(0, f32::from(u8::from(self.dark())), 180.0));
        p.panel([left, 0.0, SIDE, h], t.back);
        let x = left + 34.0;
        for (i, (name, value)) in self.rows().into_iter().enumerate() {
            let y = 74.0 + i as f32 * 62.0;
            p.c.text(BODY, 12.5, false, [x, y], self.tr(name), fade(t.ink, 0.62));
            p.turning(i as u32, (HEAD, 20.0, false), [x, y + 17.0], &value, t.ink, self.way);
            for (k, dir) in [(0u32, -1.0f32), (1, 1.0)] {
                let r = [w - 34.0 - 72.0 + k as f32 * 38.0, y + 8.0, 34.0, 34.0];
                let over = p.warmth(r, i as u32 * 2 + k);
                p.c.round(r, 3.0, fade(t.ink, 0.08 + over * 0.12));
                let (cx, cy) = (r[0] + 17.0, r[1] + 17.0);
                p.c.shape(&[[cx + dir * 5.0, cy], [cx - dir * 3.5, cy - 6.0], [cx - dir * 3.5, cy + 6.0]], t.ink);
            }
            p.c.rect([x, y + 51.0, SIDE - 68.0, 1.0], fade(t.ink, 0.14));
        }
        p.button([x, 392.0, SIDE - 68.0, 58.0], self.tr(["Oyna", "Play"]), OXIDE, PAPER, Some(PLAY));
        if let Some(s) = self.said {
            p.c.block(13.0, [x, 462.0], SIDE - 68.0, self.tr(s), t.alert);
        }
        let mut at = x;
        for (i, s) in [["Fotoğraflar", "Photos"], ["Modlar", "Mods"], ["Kayıtlar", "Saves"]].into_iter().enumerate() {
            at += p.link([at, h - 74.0], self.tr(s), t.ink, FOLDERS + i as u32) + 22.0;
        }
        p.c.text(BODY, 12.0, false, [x, h - 36.0], &format!("{} {VERSION}", self.tr(["Sürüm", "Version"])), fade(t.ink, 0.5));
        p.frame(w, t.ink);
    }
    fn tap(&mut self, id: u32) -> Do {
        match id {
            PLAY if self.game.is_some() => return Do::Nothing,
            PLAY => return self.play(),
            FOLDERS.. => {
                let dir = self.root.join(["save/photos", "mods", "save"].get((id - FOLDERS) as usize).copied().unwrap_or("save"));
                if std::fs::create_dir_all(&dir).is_err() || !system::open(&dir) {
                    self.said = Some(["Klasör açılamadı.", "The folder could not be opened."]);
                }
            }
            _ => {
                self.way = if id.is_multiple_of(2) { -1.0 } else { 1.0 };
                self.turn(id / 2, if id.is_multiple_of(2) { 3 } else { 1 });
            }
        }
        Do::Repaint
    }
    fn dark(&self) -> bool {
        self.number("dark", 1) == 1
    }
    /// Comes back once the game has ended.
    fn tick(&mut self) -> Do {
        let Some((c, since)) = &mut self.game else { return Do::Nothing };
        let Ok(Some(code)) = c.try_wait() else {
            let hide = !self.away && since.elapsed().as_millis() > 500;
            self.away |= hide;
            return if hide { Do::Hide } else { Do::Nothing };
        };
        if !code.success() && since.elapsed().as_secs() < 30 {
            self.said = Some(["Oyun açılırken kapandı. Başka bir sürücü seçip yeniden dene.", "The game closed while starting. Pick another renderer and try again."]);
        }
        (self.game, self.away) = (None, false);
        self.refresh();
        Do::Show
    }
}

fn main() {
    let app = Launcher::new(here());
    #[cfg(feature = "probe")]
    if let [_, root, path] = std::env::args().collect::<Vec<_>>().as_slice() {
        window::shot(&mut Launcher::new(root.into()), SIZE, path);
        return;
    }
    if !window::run("Manian", SIZE, Box::new(app)) {
        system::tell("Manian: pencere açılamadı.");
    }
}
