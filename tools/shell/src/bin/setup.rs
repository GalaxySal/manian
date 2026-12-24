//! Installs the game from the package it carries; without a package it is the uninstaller.
//!
//! Without a window: `--silent [--dir <folder>] [--portable]` installs, `--silent [--purge]` removes.
//! `--portable` makes no shortcuts and no entry in the list of installed programs.
#![windows_subsystem = "windows"]
use shell::paint::{BODY, Col, HEAD, INK, Image, NAME, OXIDE, PAPER, fade, theme};
use shell::window::{self, App, Do, Page};
use shell::{LAUNCHER, VERSION, here, pack, read_map, system, write_map};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, OnceLock};

const SIZE: [f32; 2] = [820.0, 500.0];
const LEFT: f32 = 270.0;

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Ask,
    Work,
    Done,
}
#[derive(Clone)]
struct Plan {
    dir: PathBuf,
    desktop: bool,
    menu: bool,
    listed: bool,
    english: bool,
}
type Words = [String; 2];
fn words(t: &str, e: &str) -> Words {
    [t.into(), e.into()]
}

fn install(exe: &[u8], plan: &Plan, step: &dyn Fn(f32)) -> Result<(), Words> {
    let files = pack::unpack(exe).ok_or_else(|| words("Kurulum dosyası bozuk. Yeniden indir.", "The installer is damaged. Download it again."))?;
    std::fs::create_dir_all(&plan.dir).map_err(|e| words(&format!("Klasör oluşturulamadı: {e}"), &format!("The folder could not be made: {e}")))?;
    pack::install(&plan.dir, &files, step).map_err(|e| match e.raw_os_error() {
        Some(5) => words("Bu klasöre yazma izni yok. Başka bir klasör seç.", "This folder cannot be written to. Choose another one."),
        Some(32 | 1224) => words("Manian açık. Oyunu kapatıp yeniden dene.", "Manian is running. Close it and try again."),
        Some(112) => words("Diskte yeterli yer yok.", "There is not enough room on the disk."),
        _ => words(&format!("Kurulum tamamlanamadı: {e}"), &format!("Installation failed: {e}")),
    })?;
    let stub = pack::find(exe).and_then(|(n, _)| exe.get(..n)).unwrap_or_default();
    let kept = std::fs::write(plan.dir.join("uninstall.exe"), stub).and_then(|()| std::fs::create_dir_all(plan.dir.join("mods")));
    kept.map_err(|e| words(&format!("Kurulum tamamlanamadı: {e}"), &format!("Installation failed: {e}")))?;
    let chosen = plan.dir.join("save/settings.txt");
    if !chosen.exists() {
        let _ = write_map(&chosen, &BTreeMap::from([("lang".to_string(), u8::from(plan.english).to_string())]));
    }
    let size = files.iter().map(|f| f.data.len() as u64).sum::<u64>() + stub.len() as u64;
    let target = plan.dir.join(LAUNCHER);
    let mut whole = true;
    for (want, link) in [plan.desktop, plan.menu].into_iter().zip(system::shortcut_paths()) {
        whole &= !want || link.is_some_and(|l| system::shortcut(&l, &target, "Manian"));
    }
    whole &= !plan.listed || system::register(&plan.dir, size);
    if whole { Ok(()) } else { Err(words("Oyun kuruldu, fakat kısayollar oluşturulamadı.", "The game is installed, but the shortcuts could not be made.")) }
}

/// Undoes an installation; shortcuts and the program entry go only when they belong to this folder.
fn remove(dir: &Path, saves: bool) -> Result<(), Words> {
    pack::remove(dir, saves).map_err(|e| match e.raw_os_error() {
        Some(5 | 32) => words("Manian açık. Oyunu kapatıp yeniden dene.", "Manian is running. Close it and try again."),
        _ => words(&format!("Kaldırılamadı: {e}"), &format!("Removal failed: {e}")),
    })?;
    if system::registered().is_some_and(|d| d == dir) {
        system::unregister();
        for l in system::shortcut_paths().into_iter().flatten() {
            let _ = std::fs::remove_file(l);
        }
    }
    let _ = std::fs::remove_file(dir.join("uninstall.exe"));
    let _ = std::fs::remove_dir(dir.join("mods"));
    let _ = std::fs::remove_dir(dir);
    Ok(())
}

struct Setup {
    exe: Arc<Vec<u8>>,
    /// Room the installed files take, the uninstaller among them; nothing when removing.
    size: Option<u64>,
    plan: Plan,
    earlier: bool,
    purge: bool,
    dark: bool,
    /// The theme was picked here, not only read.
    chosen: bool,
    step: Step,
    part: Arc<AtomicU32>,
    end: Option<Receiver<Result<(), Words>>>,
    error: Option<Words>,
    art: Option<Image>,
}
impl Setup {
    fn new(exe: Vec<u8>, dir: Option<PathBuf>) -> Self {
        let size = pack::find(&exe).map(|(own, files)| (own + files) as u64);
        let old = system::registered();
        let usual = system::local().unwrap_or_else(here).join("Programs").join("Manian");
        let earlier = size.is_some() && dir.is_none() && old.as_ref().is_some_and(|d| d.join(LAUNCHER).exists());
        let plan = Plan { dir: dir.or(old).unwrap_or(usual), desktop: true, menu: true, listed: true, english: !system::turkish() };
        let dark = read_map(&plan.dir.join(SETTINGS)).get("dark").is_none_or(|v| v != "0");
        Self { exe: Arc::new(exe), size, plan, earlier, purge: false, dark, chosen: false, step: Step::Ask, part: Arc::default(), end: None, error: None, art: None }
    }
    fn tr<'a>(&self, t: &'a str, e: &'a str) -> &'a str {
        if self.plan.english { e } else { t }
    }
    fn begin(&mut self) {
        let (tx, rx) = channel();
        let (exe, plan, part, purge, installs) = (self.exe.clone(), self.plan.clone(), self.part.clone(), self.purge, self.size.is_some());
        part.store(0, Ordering::Relaxed);
        std::thread::spawn(move || {
            let end = if installs { install(&exe, &plan, &|k| part.store((k * 1000.0) as u32, Ordering::Relaxed)) } else { remove(&plan.dir, purge) };
            let _ = tx.send(end);
        });
        (self.step, self.end, self.error) = (Step::Work, Some(rx), None);
    }
    fn title(&self) -> &str {
        match (self.step, self.size.is_some(), self.earlier) {
            (Step::Ask, true, false) => self.tr("Kurulum", "Install"),
            (Step::Ask, true, true) => self.tr("Güncelleme", "Update"),
            (Step::Work, true, _) => self.tr("Kuruluyor", "Installing"),
            (Step::Done, true, _) => self.tr("Hazır", "Ready"),
            (Step::Ask, false, _) => self.tr("Kaldır", "Uninstall"),
            (Step::Work, false, _) => self.tr("Kaldırılıyor", "Removing"),
            (Step::Done, false, _) => self.tr("Kaldırıldı", "Removed"),
        }
    }
}
fn megabytes(v: u64) -> String {
    if v > 10_000_000_000 { format!("{:.0} GB", v as f32 / 1e9) } else { format!("{:.0} MB", v as f32 / 1e6) }
}
const SETTINGS: &str = "save/settings.txt";
const GO: u32 = 1;
const CHOOSE: u32 = 2;
const DESK: u32 = 3;
const MENU: u32 = 4;
const TONGUE: u32 = 5;
const START: u32 = 6;
const END: u32 = 7;
const PURGE: u32 = 8;
const THEME: u32 = 9;

impl App for Setup {
    fn draw(&mut self, p: &mut Page) {
        let [w, h] = SIZE;
        if self.art.is_none() {
            self.art = Image::decode(include_bytes!("../../../../assets/shell/street.jpg"));
        }
        let t = theme(false).mix(theme(true), p.glide(THEME, f32::from(u8::from(self.dark)), 180.0));
        p.panel([LEFT, 0.0, w - LEFT, h], t.back);
        if let Some(i) = &self.art {
            p.c.picture(i, [0.0, 0.0, LEFT, h], 1.0);
        }
        p.c.blend([0.0, h * 0.5, LEFT, h * 0.5], ([0.0, h * 0.5 - 1.0], fade(INK, 0.0)), ([0.0, h], fade(INK, 0.92)));
        p.c.text(NAME, 50.0, false, [24.0, h - 100.0], "Manian", PAPER);
        p.c.text(BODY, 12.5, false, [27.0, h - 38.0], &format!("{} {VERSION}", self.tr("Sürüm", "Version")), fade(PAPER, 0.75));
        let (x, wide) = (LEFT + 40.0, w - LEFT - 80.0);
        p.turning(GO, (HEAD, 34.0, true), [x, 60.0], self.title(), t.ink, 1.0);
        let note = |p: &mut Page, y: f32, s: &str, c: Col| p.c.block(14.0, [x, y], wide, s, c);
        match (self.step, self.size) {
            (Step::Ask, Some(size)) => {
                p.c.text(BODY, 12.5, false, [x, 126.0], self.tr("Klasör", "Folder"), fade(t.ink, 0.62));
                let r = [x, 146.0, wide, 40.0];
                p.c.round(r, 3.0, fade(t.ink, 0.08));
                p.c.clip(Some([x, 146.0, wide - 96.0, 40.0]));
                p.c.text(BODY, 14.0, false, [x + 12.0, 156.0], &self.plan.dir.display().to_string(), t.ink);
                p.c.clip(None);
                p.button([x + wide - 88.0, 150.0, 84.0, 32.0], self.tr("Değiştir", "Change"), t.ink, t.back, Some(CHOOSE));
                let free = system::free_space(&self.plan.dir);
                // New files are written beside the old ones first, so an update needs the same room again.
                let room = free.is_none_or(|f| f > size + size / 10);
                let text = format!("{} {}   ·   {} {}", self.tr("Gereken", "Needed"), megabytes(size), self.tr("boş", "free"), free.map_or("?".into(), megabytes));
                note(p, 194.0, &text, if room { fade(t.ink, 0.62) } else { t.alert });
                p.check([x, 236.0], self.tr("Masaüstüne kısayol", "Shortcut on the desktop"), self.plan.desktop, t, DESK);
                p.check([x, 268.0], self.tr("Başlat menüsüne kısayol", "Shortcut in the Start menu"), self.plan.menu, t, MENU);
                let go = if self.earlier { self.tr("Güncelle", "Update") } else { self.tr("Kur", "Install") };
                p.button([x, h - 100.0, 200.0, 52.0], go, OXIDE, PAPER, room.then_some(GO));
                p.link([x + 230.0, h - 86.0], if self.plan.english { "Türkçe" } else { "English" }, t.ink, TONGUE);
                p.link([x + 310.0, h - 86.0], if self.dark { self.tr("Açık tema", "Light theme") } else { self.tr("Karanlık tema", "Dark theme") }, t.ink, THEME);
                if let Some(e) = &self.error {
                    note(p, 316.0, self.tr(&e[0], &e[1]), t.alert);
                }
            }
            (Step::Ask, None) => {
                let used = note(p, 126.0, &format!("{} {}", self.plan.dir.display(), self.tr("klasöründeki oyun silinecek.", "will be removed.")), t.ink);
                p.check([x, 146.0 + used], self.tr("Kayıtlarımı ve fotoğraflarımı da sil", "Delete my saves and photos too"), self.purge, t, PURGE);
                p.button([x, h - 100.0, 200.0, 52.0], self.tr("Kaldır", "Uninstall"), OXIDE, PAPER, Some(GO));
                p.link([x + 230.0, h - 86.0], self.tr("Vazgeç", "Cancel"), t.ink, END);
                if let Some(e) = &self.error {
                    note(p, 200.0 + used, self.tr(&e[0], &e[1]), t.alert);
                }
            }
            (Step::Work, _) => {
                let k = self.part.load(Ordering::Relaxed) as f32 / 1000.0;
                p.c.round([x, 150.0, wide, 10.0], 5.0, fade(t.ink, 0.12));
                let shown = p.glide(END, k, 140.0);
                p.c.round([x, 150.0, (wide * shown).max(10.0), 10.0], 5.0, OXIDE);
                note(p, 174.0, &self.plan.dir.display().to_string(), fade(t.ink, 0.62));
            }
            (Step::Done, Some(_)) => {
                match &self.error {
                    Some(e) => note(p, 126.0, self.tr(&e[0], &e[1]), t.alert),
                    None => note(p, 126.0, self.tr("Kurulum bitti. İyi oyunlar.", "Installation finished. Enjoy the game."), t.fine),
                };
                p.button([x, h - 100.0, 200.0, 52.0], self.tr("Başlat", "Launch"), OXIDE, PAPER, Some(START));
                p.link([x + 230.0, h - 86.0], self.tr("Kapat", "Close"), t.ink, END);
            }
            (Step::Done, None) => {
                note(
                    p,
                    126.0,
                    if self.purge {
                        self.tr("Oyun ve kayıtlar silindi.", "The game and its saves are gone.")
                    } else {
                        self.tr("Oyun silindi, kayıtların duruyor.", "The game is gone, your saves are still there.")
                    },
                    t.ink,
                );
                p.button([x, h - 100.0, 200.0, 52.0], self.tr("Kapat", "Close"), t.ink, t.back, Some(END));
            }
        }
        if self.step == Step::Ask && self.size.is_some() {
            p.c.block(11.0, [x, h - 40.0], wide, self.tr(shell::OWN[0], shell::OWN[1]), fade(t.ink, 0.55));
        }
        p.frame(w, t.ink);
    }
    fn tap(&mut self, id: u32) -> Do {
        match id {
            GO => self.begin(),
            CHOOSE => {
                if let Some(d) = system::choose_folder(self.tr("Kurulacak klasör", "Folder to install into")) {
                    self.plan.dir = if d.ends_with("Manian") { d } else { d.join("Manian") };
                    (self.earlier, self.error) = (self.plan.dir.join(LAUNCHER).exists(), None);
                }
            }
            DESK => self.plan.desktop = !self.plan.desktop,
            MENU => self.plan.menu = !self.plan.menu,
            TONGUE => self.plan.english = !self.plan.english,
            PURGE => self.purge = !self.purge,
            THEME => (self.dark, self.chosen) = (!self.dark, true),
            START => {
                let _ = Command::new(self.plan.dir.join(LAUNCHER)).current_dir(&self.plan.dir).spawn();
                return Do::Close;
            }
            _ => return Do::Close,
        }
        Do::Repaint
    }
    fn tick(&mut self) -> Do {
        if self.step != Step::Work {
            return Do::Nothing;
        }
        if let Some(end) = self.end.as_ref().and_then(|r| r.try_recv().ok()) {
            self.error = end.err();
            let placed = self.size.is_some() && self.plan.dir.join("uninstall.exe").exists() && self.part.load(Ordering::Relaxed) == 1000;
            if placed && self.chosen {
                // The launcher and the game open in the same colours.
                let file = self.plan.dir.join(SETTINGS);
                let mut set = read_map(&file);
                set.insert("dark".into(), u8::from(self.dark).to_string());
                let _ = write_map(&file, &set);
            }
            self.step = if self.error.is_none() || placed { Step::Done } else { Step::Ask };
        }
        Do::Repaint
    }
    fn dark(&self) -> bool {
        self.dark
    }
    fn may_close(&self) -> bool {
        self.step != Step::Work
    }
}

/// Folder whose uninstaller this copy stands in for.
static STAND_IN: OnceLock<PathBuf> = OnceLock::new();

/// A program cannot delete itself while it runs, so the work is done by a copy in the temporary folder.
fn move_out(args: &[String]) -> bool {
    let copy = std::env::temp_dir().join(format!("manian-uninstall-{}.exe", std::process::id()));
    let made = std::env::current_exe().and_then(|me| std::fs::copy(me, &copy));
    made.is_ok() && Command::new(copy).arg("--remove").arg(here()).args(args).current_dir(std::env::temp_dir()).spawn().is_ok()
}
/// Has the command line delete the temporary copy once it has ended.
fn sweep() {
    use std::os::windows::process::CommandExt;
    if let (Some(_), Ok(me)) = (STAND_IN.get(), std::env::current_exe()) {
        let _ = Command::new("cmd").raw_arg(format!("/d /c ping -n 3 127.0.0.1 >nul & del \"{}\"", me.display())).creation_flags(0x0800_0000).spawn();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |k: &str| args.iter().any(|a| a == k);
    let after = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let exe = std::env::current_exe().and_then(std::fs::read).unwrap_or_default();
    let installs = pack::find(&exe).is_some();
    let removed = after("--remove");
    #[cfg(feature = "probe")]
    if let Some(path) = after("--shot") {
        // The figures on the page come from a real installer.
        let whole = after("--of").and_then(|p| std::fs::read(p).ok()).unwrap_or(exe);
        let mut s = Setup::new(whole, after("--dir"));
        s.dark = !has("--light");
        window::shot(&mut s, SIZE, &path.display().to_string());
        return;
    }
    if !installs && removed.is_none() {
        if !here().join("installed.txt").exists() || !move_out(&args) {
            system::tell("Bu klasörde kurulu bir Manian bulunamadı.\nNo installed Manian was found in this folder.");
        }
        return;
    }
    if let Some(d) = &removed {
        let _ = STAND_IN.set(d.clone());
    }
    let mut app = Setup::new(exe, removed.or_else(|| after("--dir")));
    if has("--portable") {
        (app.plan.desktop, app.plan.menu, app.plan.listed) = (false, false, false);
    }
    let failed = if has("--silent") {
        // The original uninstaller needs a moment to end before its file can go.
        let try_it = |app: &Setup| if installs { install(&app.exe, &app.plan, &|_| {}) } else { remove(&app.plan.dir, has("--purge")) };
        if !installs {
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
        try_it(&app).is_err()
    } else {
        !window::run("Manian", SIZE, Box::new(app))
    };
    sweep();
    if failed {
        std::process::exit(1);
    }
}
