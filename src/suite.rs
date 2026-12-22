//! The laptop's programs: what each window shows and what its buttons do.
use crate::apps::{Calc, FIELD, Field, Mines, Snake, YARD};
use crate::audio::{self, Snd};
use crate::cars::{self, SPECS};
use crate::config::Settings;
use crate::desk::{APPS, App, Desk, H, Pen, RED, Site, Slide, TONES, Tap, WALLS, WHITE, about, badge, date_line, sail, scenery};
use crate::ffi;
use crate::frost::{Look, THEMES, theme_name};
use crate::gadgets::PARTS;
use crate::game::Game;
use crate::hud::Atlas;
use crate::math::*;
use crate::mesh::Shared;
use crate::photo::{Album, Shot};
use crate::radio::{STATIONS, on_air};
use crate::render::{Env, Object, Renderer, Scene};
use crate::rig::{CELLS, GEAR, GLOWS, Glow, HEADSET};
use crate::tv::sky_name;
use crate::ui::{Col, Font, fade, icon, tr, upper};
use crate::weapons::ALL;
use std::path::Path;

const NOTES: &str = "save/notes";
const GOOD: Col = [34, 134, 82, 255];
const SHOT: [u32; 2] = [320, 180];
const OFFERS: usize = 8;
/// Address, name and look of a site, with the weight of its page in megabytes.
pub type Entry = (Site, &'static str, [&'static str; 2], char, Col, f32);
pub const SITES: [Entry; 10] = [
    (Site::Post, "aksampostasi.kiyi", ["Akşam Postası", "Evening Post"], icon::NOTE, [170, 48, 40, 255], 3.0),
    (Site::Store, "lodos.kiyi/magaza", ["Lodos Mağaza", "Lodos Store"], icon::CART, [20, 104, 130, 255], 7.0),
    (Site::Cars, "rihtimilan.kiyi", ["Rıhtım İlan", "Rıhtım Listings"], icon::CAR, [214, 128, 28, 255], 9.0),
    (Site::Bank, "korfezbank.kiyi", ["Körfez Bank", "Körfez Bank"], icon::CARD, [28, 66, 112, 255], 2.0),
    (Site::Sky, "havadurumu.kiyi", ["Hava Durumu", "Weather"], icon::SUN, [58, 138, 190, 255], 2.5),
    (Site::Guide, "korfezrehberi.kiyi", ["Körfez Rehberi", "Gulf Guide"], icon::PIN, [128, 98, 58, 255], 5.0),
    (Site::Farm, "toprakbirligi.kiyi", ["Toprak Birliği", "Growers' Union"], icon::SUN, [66, 92, 44, 255], 2.0),
    (Site::League, "korfezligi.kiyi", ["Körfez Ligi", "Gulf League"], icon::GAME, [38, 98, 76, 255], 3.0),
    (Site::Fiber, "kiyifiber.kiyi", ["Kıyı Fiber", "Kıyı Fibre"], icon::WIFI, [24, 92, 96, 255], 1.5),
    (Site::Modem, "modem.kiyi", ["Modemim", "My modem"], icon::GEAR, [18, 76, 92, 255], 0.4),
];
pub fn entry(s: Site) -> Option<&'static Entry> {
    SITES.iter().find(|e| e.0 == s)
}
pub struct Offer {
    pub kind: usize,
    pub colour: usize,
    pub price: i64,
    pub km: u32,
}
/// Vehicles for sale today; the list changes every morning.
pub fn offers(day: u32) -> Vec<Offer> {
    let mut r = Rng::new(day.wrapping_mul(7919) ^ 0x51AB);
    let kinds = cars::on_sale();
    (0..OFFERS)
        .map(|i| {
            let kind = kinds.at((i * 3 + day as usize * 3) % kinds.len().max(1));
            let worn = r.range(0.0, 1.0);
            let price = SPECS.get(kind).map_or(0.0, |s| s.price as f32) * lerp(0.98, 0.52, worn);
            Offer {
                kind,
                colour: r.below(cars::COLORS.len()),
                price: (price / 50.0).round() as i64 * 50,
                km: (worn * if kind == cars::BIKE { 9.0 } else { 190.0 }) as u32 * 1000 + r.below(900) as u32,
            }
        })
        .collect()
}
pub fn money(v: i64) -> String {
    let s = v.abs().to_string();
    let n = s.len();
    let grouped: String = s.chars().enumerate().flat_map(|(i, c)| (i > 0 && (n - i).is_multiple_of(3)).then_some('.').into_iter().chain([c])).collect();
    format!("{}₺{grouped}", if v < 0 { "-" } else { "" })
}
fn first_line(p: &Path) -> String {
    let s = std::fs::read_to_string(p).unwrap_or_default();
    let l = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
    if l.is_empty() { tr("Boş not", "Empty note").into() } else { l }
}
/// Files and bytes below a folder.
fn weigh(dir: &Path) -> (usize, u64) {
    std::fs::read_dir(dir).into_iter().flatten().flatten().fold((0, 0), |(n, b), e| match e.metadata() {
        Ok(m) if m.is_dir() => {
            let (x, y) = weigh(&e.path());
            (n + x, b + y)
        }
        Ok(m) => (n + 1, b + m.len()),
        Err(_) => (n, b),
    })
}
fn bytes(b: u64) -> String {
    if b < 1024 * 1024 { format!("{:.1} KB", b as f32 / 1024.0) } else { format!("{:.1} MB", b as f32 / 1_048_576.0) }
}

impl Desk {
    /// Runs when a program's window opens.
    pub fn opened(&mut self, a: App, g: &Game) {
        match a {
            App::Notes | App::Files => self.list_notes(),
            App::Maps => self.chart.0 = g.me.pos.xz(),
            App::Prompt if self.lines.is_empty() => {
                self.lines.push_back((tr("Liman 3 komut satırı. Komutlar için: yardım", "Liman 3 command line. For a list of commands: help").into(), false));
            }
            _ => {}
        }
        if a == App::Notes && self.note.is_none() {
            if self.notes.is_empty() {
                self.new_note();
            } else {
                self.open_note(0);
            }
        }
    }
    fn list_notes(&mut self) {
        let open = self.note.and_then(|i| self.notes.get(i)).cloned();
        self.notes = std::fs::read_dir(NOTES).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
        self.notes.sort_by(|a, b| b.cmp(a));
        self.note = open.and_then(|o| self.notes.iter().position(|n| *n == o));
    }
    fn open_note(&mut self, i: usize) {
        self.keep_note();
        if let Some(p) = self.notes.get(i) {
            self.page = Field::new(&std::fs::read_to_string(p).unwrap_or_default().replace('\r', ""));
            self.note = Some(i);
            self.top_of_page(App::Notes);
        }
    }
    fn new_note(&mut self) {
        self.keep_note();
        let last = self.notes.first().and_then(|p| p.file_stem()?.to_str()?.parse::<u32>().ok()).unwrap_or(0);
        self.notes.insert(0, Path::new(NOTES).join(format!("{:04}.txt", last + 1)));
        (self.note, self.page) = (Some(0), Field::default());
    }
    /// Writes the open note to its file; a note that was never typed in leaves none behind.
    pub fn keep_note(&mut self) {
        let Some(p) = self.note.and_then(|i| self.notes.get(i)) else { return };
        if self.page.text.is_empty() && !p.exists() {
            return;
        }
        let _ = std::fs::create_dir_all(NOTES);
        let _ = std::fs::write(p, &self.page.text);
    }
    /// Moves the caret a row up or down, keeping its column.
    pub fn climb(&mut self, by: i32) {
        let c = self.page.caret;
        let Some(k) = self.rows.iter().rposition(|r| r.0 <= c) else { return };
        let column = c - self.rows.get(k).map_or(0, |r| r.0);
        if let Some(r) = k.checked_add_signed(by as isize).and_then(|k| self.rows.get(k)) {
            self.page.caret = (r.0 + column).min(r.1);
        }
    }
    /// Samples what the task manager and the radio draw.
    pub fn keep_time(&mut self, g: &mut Game, dt: f32) {
        self.web.step(g, dt);
        if !self.web.shows(Site::Modem) {
            self.form = None;
        }
        self.loud.push_back(audio::level());
        while self.loud.len() > 90 {
            self.loud.pop_front();
        }
        if self.mines.running() && self.top() == Some(App::Mines) {
            self.mines.time += dt;
        }
        if self.top() == Some(App::Snake) && self.snake.step(dt) {
            audio::ui(Snd::Click);
            g.rig.best[1] = g.rig.best[1].max(self.snake.score());
        }
    }
    pub fn feed(&mut self, ms: f32, r: &Renderer) {
        self.laps.push_back(ms);
        while self.laps.len() > 120 {
            self.laps.pop_front();
        }
        self.load = (r.draws, r.triangles, r.backend, r.scale);
    }
    pub fn recollect(&mut self, up: bool) {
        let n = self.history.len();
        self.recall = if up { (self.recall + 1).min(n) } else { self.recall.saturating_sub(1) };
        self.prompt = Field::new(n.checked_sub(self.recall).and_then(|i| self.history.get(i)).map_or("", |s| s));
    }
    pub fn command(&mut self, g: &mut Game, set: &mut Settings) {
        let line = std::mem::take(&mut self.prompt).text;
        let line = line.trim();
        self.lines.push_back((format!("selim@liman > {line}"), true));
        self.recall = 0;
        if !line.is_empty() {
            self.history.push(line.into());
        }
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut say = |s: String| self.lines.push_back((s, false));
        match word.to_lowercase().as_str() {
            "" => {}
            "yardım" | "yardim" | "help" => {
                for (k, t, e) in [
                    ("saat | time", "oyun saati ve tarihi", "clock and date"),
                    ("hava | weather", "şu anki hava", "current weather"),
                    ("bakiye | money", "banka bakiyesi", "bank balance"),
                    ("konum | where", "bulunduğun yer", "where you are"),
                    ("silahlar | guns", "üzerindeki silahlar", "weapons you carry"),
                    ("hesap | calc 12*3", "satırdan hesap", "arithmetic"),
                    ("aç | open <ad>", "program açar", "opens a program"),
                    ("ışık | light <0-5>", "ışık efekti", "light effect"),
                    ("ses | volume <0-100>", "ses düzeyi", "volume"),
                    ("ağ | net", "bağlantı durumu", "connection status"),
                    ("temizle | clear", "ekranı boşaltır", "empties the screen"),
                    ("çıkış | exit", "pencereyi kapatır", "closes the window"),
                ] {
                    say(format!("  {k:<22}{}", tr(t, e)));
                }
            }
            "saat" | "time" => say(format!("{}  {}", g.stamp(), date_line(g.day))),
            "hava" | "weather" => say(format!("{}, {:.0}°", sky_name(g.weather.cloud, g.weather.rain), g.temperature())),
            "bakiye" | "money" => say(money(g.me.money)),
            "konum" | "where" => {
                let p = g.me.pos;
                say(format!("{}  {:.0} {:.0}  {} {:.0} m", g.world.district(p.xz()), p.x, p.z, tr("rakım", "altitude"), p.y.max(0.0)));
            }
            "silahlar" | "guns" => {
                let mine: Vec<String> =
                    ALL.iter().enumerate().skip(1).filter(|(i, _)| g.me.owned.at(*i)).map(|(i, w)| format!("{} ({})", tr(w.name[0], w.name[1]), g.me.clip.at(i) + g.me.ammo.at(i))).collect();
                say(if mine.is_empty() { tr("Silah yok.", "No weapons.").into() } else { mine.join(", ") });
            }
            "hesap" | "calc" => say(Calc::line(&rest.replace(' ', ""))),
            "aç" | "ac" | "open" => {
                let q = upper(rest);
                match APPS.iter().find(|a| !q.is_empty() && (upper(a.1[0]).contains(&q) || upper(a.1[1]).contains(&q))) {
                    Some(a) => self.launch(a.0, g),
                    None => say(tr("Böyle bir program yok.", "No such program.").into()),
                }
            }
            "ışık" | "isik" | "light" => match rest.trim().parse::<usize>().ok().and_then(|k| GLOWS.get(k).map(|x| (k, x))) {
                Some((k, x)) => {
                    (g.rig.glow, g.rig.lit) = (k, true);
                    say(tr(x.1[0], x.1[1]).into());
                }
                None => say(GLOWS.iter().enumerate().map(|(i, x)| format!("{i} {}", tr(x.1[0], x.1[1]))).collect::<Vec<_>>().join("   ")),
            },
            "ses" | "volume" => {
                if let Ok(v) = rest.trim().parse::<f32>() {
                    set.volume[0] = (v / 100.0).clamp(0.0, 1.0);
                }
                say(format!("%{:.0}", set.volume[0] * 100.0));
            }
            "ağ" | "ag" | "net" => say(if g.online() { format!("{}  {}/4  {:.0} Mbit/s", g.net.air.name, g.wifi(), g.speed()) } else { tr("İnternet yok", "No internet").into() }),
            "temizle" | "clear" => self.lines.clear(),
            "çıkış" | "cikis" | "exit" => self.close(App::Prompt),
            _ => say(format!("{}: {word}", tr("Bilinmeyen komut", "Unknown command"))),
        }
        while self.lines.len() > 60 {
            self.lines.pop_front();
        }
        self.scroll_down(App::Prompt);
    }
    fn scroll_down(&mut self, a: App) {
        if let Some(w) = self.wins.iter_mut().find(|w| w.app == a) {
            w.aim = f32::MAX;
        }
    }
    /// Sets the route marker where the pointer is on the map.
    pub fn mark_chart(&self, g: &mut Game) {
        if let Some(w) = self.wins.iter().find(|w| w.app == App::Maps) {
            let c = v2(w.r[0] + w.r[2] * 0.5, chart_mid(w.r));
            g.way = Some(self.chart.0 + (self.pointer - c) * (1.0 / self.chart.1));
            g.reroute();
        }
    }

    /// Buttons that belong to a program rather than to the desktop.
    pub fn work(&mut self, g: &mut Game, set: &mut Settings, t: Tap) {
        match t {
            Tap::Folder(k) => {
                self.folder = k;
                self.photo = None;
                self.list_notes();
                self.top_of_page(App::Files);
            }
            Tap::Photo(i) => {
                self.photo = Some(i);
                self.folder = 0;
                self.launch(App::Files, g);
            }
            Tap::Unphoto => self.photo = None,
            Tap::Update(k) => g.fetch_update(k),
            Tap::Note(i) => {
                self.open_note(i);
                self.launch(App::Notes, g);
            }
            Tap::NewNote => {
                self.new_note();
                self.launch(App::Notes, g);
            }
            Tap::DropNote(i) => {
                if i < self.notes.len() {
                    let _ = std::fs::remove_file(self.notes.remove(i));
                    (self.note, self.page) = (None, Field::default());
                    if !self.notes.is_empty() {
                        self.open_note(0);
                    }
                }
            }
            Tap::Page => self.place = Some(self.pointer),
            Tap::Go(_) => {
                self.launch(App::Web, g);
                self.web.act(g, t);
            }
            Tap::Back
            | Tap::Ahead
            | Tap::Reload
            | Tap::Address
            | Tap::NewTab
            | Tap::Jump(_)
            | Tap::Show(_)
            | Tap::Shoo(_)
            | Tap::Clear
            | Tap::Essential(_)
            | Tap::Space(_)
            | Tap::Split
            | Tap::Compact
            | Tap::Palette
            | Tap::Tint(_)
            | Tap::Unpeek
            | Tap::Expand(_) => self.web.act(g, t),
            Tap::Order(k) => self.said = Some((g.order(k), 4.0)),
            Tap::Ride(i) => {
                if let Some(o) = offers(g.day).get(i) {
                    let before = g.me.money;
                    self.said = Some((g.buy_car(o.kind, o.price, o.colour), 4.0));
                    if g.me.money < before {
                        self.sold.push((g.day, i));
                    }
                }
            }
            Tap::Subscribe(k) => self.said = Some((g.subscribe(k), 4.0)),
            Tap::Renew => g.net.renew = !g.net.renew,
            Tap::Measure => Self::measure(g),
            Tap::Edit(_) | Tap::Cancel | Tap::Keep | Tap::Device(_) | Tap::Shut | Tap::Night | Tap::Leds | Tap::First | Tap::Reboot => self.modem_act(g, t),
            Tap::Remove(_) | Tap::Install(_) | Tap::Auto(_) => self.program_act(g, t),
            Tap::Letter(i) => {
                self.letter = Some(i);
                if let Some(m) = g.cell.inbox.get_mut(i) {
                    m.read = true;
                }
            }
            Tap::Way(p) => {
                g.way = Some(p);
                g.reroute();
                self.launch(App::Maps, g);
                self.chart.0 = p;
            }
            Tap::Club(k) => g.fan.club = if g.fan.club == Some(k) { None } else { Some(k) },
            Tap::Unmark => {
                g.way = None;
                g.reroute();
            }
            Tap::Here => self.chart.0 = g.me.pos.xz(),
            Tap::Tune(k) => g.cell.tune = if g.cell.tune == k { 0 } else { k },
            Tap::Key(c) => self.calc.press(c),
            Tap::Plot(k) => {
                self.mines.dig(k, g.tick);
                if self.mines.end == 1 {
                    let t = (self.mines.time as u32).max(1);
                    g.rig.best[0] = if g.rig.best[0] == 0 { t } else { g.rig.best[0].min(t) };
                    audio::ui(Snd::Cash);
                }
            }
            Tap::Again if self.top() == Some(App::Race) => self.restart = true,
            Tap::Track(k) => self.race.choose(k),
            Tap::Again if self.top() == Some(App::Snake) => self.snake = Snake::fresh(g.tick),
            Tap::Again => self.mines = Mines::fresh(),
            Tap::Glow(k) => (g.rig.glow, g.rig.lit) = (k, true),
            Tap::Lit => g.rig.lit = !g.rig.lit,
            Tap::Slide(Slide::Volume) => set.volume[0] = set.volume[0].clamp(0.0, 1.0),
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn contents(&mut self, p: &mut Pen, a: App, r: [f32; 4], g: &Game, set: &Settings, atlas: &Atlas, album: &Album) {
        match a {
            App::Files => self.files(p, r, g, album),
            App::Notes => self.notebook(p, r),
            App::Web => self.web(p, r, g),
            App::Mail => self.mail(p, r, g),
            App::Music => self.music(p, r, g),
            App::Maps => self.maps(p, r, g, atlas),
            App::Lights => self.lights(p, r, g),
            App::Settings => self.settings(p, r, g, set, album),
            App::Calc => self.calculator(p, r),
            App::Prompt => self.console(p, r),
            App::Mines => self.minefield(p, r, g),
            App::Snake => self.yard(p, r, g),
            App::Race if g.at_tower() => self.race.draw(p, r, g.rig.lap.at(self.race.track), self.racing(g)),
            App::Race => {
                let mid = r[0] + r[2] * 0.5;
                p.u.icon(v2(mid, r[1] + r[3] * 0.5 - 40.0), icon::CHART, 1.6, p.look.dim);
                p.u.mid(Font::Label, mid, r[1] + r[3] * 0.5, tr("Bu bilgisayarın ekran kartı oyuna yetmiyor.", "This computer's graphics card can't run the game."), p.look.ink);
                p.u.mid(Font::Small, mid, r[1] + r[3] * 0.5 + 28.0, tr("Evdeki oyun odasındaki bilgisayarda aç.", "Open it on the computer in your games room."), p.look.dim);
            }
            App::Monitor => self.monitor(p, r),
            App::Programs => self.programs(p, g),
        }
    }

    /// Left column of a window; leaves the pen on the rest.
    fn side(p: &mut Pen, r: [f32; 4], w: f32, items: &[(char, String, Tap, bool)], scroll: f32) {
        let [x, y, ww, h] = r;
        let Look { ink, tone, card, line, .. } = p.look;
        p.u.rect(x, y, w, h, fade(ink, 0.03));
        for (i, (s, name, t, on)) in items.iter().enumerate() {
            let b = [x + 8.0, y + 10.0 + i as f32 * 38.0, w - 16.0, 34.0];
            let over = p.tap(b, *t);
            if *on || over {
                p.u.round(b, 5.0, if *on { card } else { fade(ink, 0.05) });
            }
            if *on {
                p.u.round([b[0], b[1] + 9.0, 3.0, 16.0], 1.5, tone);
            }
            p.u.icon(v2(b[0] + 20.0, b[1] + 17.0), *s, 0.6, if *on { tone } else { ink });
            let name = p.cut(Font::Label, name, w - 60.0);
            p.u.text(Font::Label, b[0] + 38.0, b[1] + 6.0, &name, ink);
        }
        p.u.rect(x + w, y, 1.0, h, line);
        p.view([x + w + 1.0, y, ww - w - 1.0, h.min(H - crate::desk::BAR - y)]);
        p.y = y - scroll;
    }

    fn files(&self, p: &mut Pen, r: [f32; 4], g: &Game, album: &Album) {
        let scroll = r[1] - p.y;
        let names = [(icon::PHOTO, tr("Fotoğraflar", "Photos")), (icon::NOTE, tr("Notlar", "Notes")), (icon::LAPTOP, tr("Bu Bilgisayar", "This PC"))];
        let items: Vec<_> = names.iter().enumerate().map(|(i, (s, n))| (*s, n.to_string(), Tap::Folder(i), self.folder == i)).collect();
        Self::side(p, r, 178.0, &items, scroll);
        let Look { ink, dim, .. } = p.look;
        let (x, w) = (p.left(), p.wide());
        match self.folder {
            0 => {
                if let Some((i, s)) = self.photo.and_then(|i| album.list.get(i).map(|s| (i, s))) {
                    let ratio = s.size[0] as f32 / s.size[1] as f32;
                    let pw = (w - 36.0).min((r[3] - 78.0) * ratio);
                    let y = r[1];
                    p.u.image(x + (w - pw) * 0.5, y + 14.0, pw, pw / ratio, s.texture, [0.0, 0.0, 1.0, 1.0], WHITE);
                    let y = y + r[3] - 46.0;
                    p.button([x + 18.0, y, 88.0, 32.0], tr("Geri", "Back"), false, Some(Tap::Unphoto));
                    let name = format!("{}.png", s.name());
                    p.u.mid(Font::Small, x + w * 0.5 - 60.0, y + 7.0, &name, dim);
                    p.button([x + w - 282.0, y, 170.0, 32.0], tr("Masaüstü arka planı", "Set as background"), true, Some(Tap::Paper(i)));
                    p.button([x + w - 104.0, y, 86.0, 32.0], tr("Sil", "Delete"), false, Some(Tap::DropPhoto(i)));
                    return;
                }
                p.heading(tr("Fotoğraflar", "Photos"));
                let n = ((w - 30.0) / 176.0).floor().max(1.0);
                let cw = (w - 36.0 - (n - 1.0) * 10.0) / n;
                let ch = cw * 0.625;
                let top = p.y;
                for (i, s) in album.list.iter().enumerate() {
                    let c = [x + 18.0 + (i as f32 % n) * (cw + 10.0), top + (i as f32 / n).floor() * (ch + 30.0), cw, ch];
                    p.u.image(c[0], c[1], cw, ch, s.texture, s.cover(cw, ch), WHITE);
                    if p.tap(c, Tap::Photo(i)) {
                        p.u.rect(c[0], c[1], cw, ch, [255, 255, 255, 40]);
                    }
                    p.u.text(Font::Small, c[0] + 2.0, c[1] + ch + 4.0, &format!("{}.png", s.name()), dim);
                }
                p.y = top + (album.list.len() as f32 / n).ceil() * (ch + 30.0);
                if album.list.is_empty() {
                    p.label(tr("Klasör boş. Telefonun kamerasıyla çektiğin fotoğraflar buraya düşer.", "This folder is empty. Photos taken with your phone land here."));
                }
            }
            1 => {
                p.heading(tr("Notlar", "Notes"));
                for (i, n) in self.notes.iter().enumerate() {
                    let size = std::fs::metadata(n).map_or(0, |m| m.len());
                    let file = n.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    p.row((icon::NOTE, about(App::Notes).2), &first_line(n), &file, (&bytes(size), dim), Some(Tap::Note(i)));
                }
                let y = p.y + 6.0;
                p.button([x + 18.0, y, 130.0, 32.0], tr("Yeni not", "New note"), true, Some(Tap::NewNote));
                p.y += 44.0;
            }
            _ => {
                p.heading("Lodos Defter 14");
                let all = weigh(Path::new("save"));
                let photos = weigh(Path::new(crate::photo::FOLDER));
                let notes = weigh(Path::new(NOTES));
                let count = |n: usize| format!("{n} {}", tr("dosya", "files"));
                p.row((icon::PHOTO, about(App::Files).2), tr("Fotoğraflar", "Photos"), &count(photos.0), (&bytes(photos.1), ink), Some(Tap::Folder(0)));
                p.row((icon::NOTE, about(App::Notes).2), tr("Notlar", "Notes"), &count(notes.0), (&bytes(notes.1), ink), Some(Tap::Folder(1)));
                p.row((icon::LAPTOP, about(App::Settings).2), tr("Kullanılan alan", "Space in use"), &count(all.0), (&bytes(all.1), ink), None);
                p.label(&format!("{}: Selim Karaca   ·   {}: {}", tr("Kullanıcı", "User"), tr("Teslimat", "Drops"), g.deliveries()));
            }
        }
    }

    fn notebook(&mut self, p: &mut Pen, r: [f32; 4]) {
        let scroll = r[1] - p.y;
        let items: Vec<_> = [(icon::PLUS, tr("Yeni not", "New note").to_string(), Tap::NewNote, false)]
            .into_iter()
            .chain(self.notes.iter().enumerate().map(|(i, n)| {
                let live = self.note == Some(i);
                let own = self.page.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
                (icon::NOTE, if live && !own.is_empty() { own.to_string() } else { first_line(n) }, Tap::Note(i), live)
            }))
            .take(((r[3] - 20.0) / 38.0) as usize)
            .collect();
        Self::side(p, r, 190.0, &items, scroll);
        let Look { ink, dim, .. } = p.look;
        let (x, w) = (p.left() + 24.0, p.wide() - 48.0);
        let Some(i) = self.note else {
            p.y += 20.0;
            p.label(tr("Soldan bir not seç ya da yenisini aç.", "Pick a note on the left or start a new one."));
            return;
        };
        p.view([p.left(), r[1], p.wide(), r[3] - 40.0]);
        p.tap(p.area, Tap::Page);
        // Break the text into rows, preferably at spaces.
        let chars: Vec<char> = self.page.text.chars().collect();
        let (mut rows, mut from, mut space, mut run, mut since) = (Vec::new(), 0, None, 0.0, 0.0);
        for (k, c) in chars.iter().enumerate() {
            if *c == '\n' {
                rows.push((from, k));
                (from, space, run, since) = (k + 1, None, 0.0, 0.0);
                continue;
            }
            let step = p.u.measure(Font::Label, c.encode_utf8(&mut [0; 4]));
            (run, since) = (run + step, since + step);
            if *c == ' ' {
                (space, since) = (Some(k + 1), 0.0);
            }
            if run > w {
                let cut = space.filter(|s| *s <= k).unwrap_or(k);
                rows.push((from, cut));
                run = if space.is_some_and(|s| s <= k) { since } else { step };
                (from, space) = (cut, None);
            }
        }
        rows.push((from, chars.len()));
        let tall = 24.0;
        let top = p.y + 16.0;
        if let Some(q) = self.place.take() {
            let k = (((q.y - top) / tall).max(0.0) as usize).min(rows.len() - 1);
            let (a, b) = rows.at(k);
            let mut at = a;
            let mut run = x;
            for c in chars.get(a..b).unwrap_or(&[]) {
                let step = p.u.measure(Font::Label, c.encode_utf8(&mut [0; 4]));
                if run + step * 0.5 > q.x {
                    break;
                }
                run += step;
                at += 1;
            }
            self.page.caret = at;
        }
        let caret = self.page.caret;
        let live = self.top() == Some(App::Notes) && (self.time * 1.8).fract() < 0.55;
        let on = rows.iter().rposition(|r| r.0 <= caret).unwrap_or(0);
        for (k, (a, b)) in rows.iter().enumerate() {
            let y = top + k as f32 * tall;
            if y > r[1] - tall && y < r[1] + r[3] {
                let s: String = chars.get(*a..*b).unwrap_or(&[]).iter().collect();
                p.u.text(Font::Label, x, y, &s, ink);
                if k == on && live {
                    let left: String = chars.get(*a..caret.min(*b)).unwrap_or(&[]).iter().collect();
                    let c = p.u.measure(Font::Label, &left);
                    p.u.rect(x + c, y + 2.0, 1.5, 19.0, ink);
                }
            }
        }
        if chars.is_empty() {
            p.u.text(Font::Label, x, top, tr("Yazmaya başla", "Start typing"), fade(dim, 0.7));
        }
        p.y = top + rows.len() as f32 * tall + 6.0;
        self.rows = rows;
        let body = p.area;
        p.view([body[0], r[1], body[2], r[3]]);
        let y = r[1] + r[3] - 34.0;
        p.u.rect(body[0], y - 6.0, body[2], 1.0, p.look.line);
        p.u.text(Font::Small, x, y + 4.0, &format!("{} {}", chars.len(), tr("karakter", "characters")), dim);
        p.button([body[0] + body[2] - 100.0, y - 1.0, 84.0, 28.0], tr("Sil", "Delete"), false, Some(Tap::DropNote(i)));
        p.view(body);
    }

    /// What a site shows, from the pen's height down.
    pub fn page(&self, p: &mut Pen, r: [f32; 4], g: &Game, site: Site) {
        let [x, _, w, _] = r;
        let Look { ink, dim, line, .. } = p.look;
        let mid = x + w * 0.5;
        let narrow = w < 560.0;
        match site {
            Site::Start => {
                sail(p.u, v2(mid, p.y + 84.0), 36.0, p.look.tone, fade(p.look.tone, 0.6));
                p.u.mid(Font::Head, mid, p.y + 138.0, "Pusula", ink);
                p.y += 196.0;
                let n = (((w - 16.0) / 132.0) as usize).clamp(1, 4);
                for (i, (s, url, [a, b], sign, col, _)) in SITES.into_iter().enumerate() {
                    let row = n.min(SITES.len() - i / n * n) as f32;
                    let c = [mid - row * 66.0 + (i % n) as f32 * 132.0, p.y + (i / n) as f32 * 132.0, 124.0, 124.0];
                    let over = p.tap(c, Tap::Go(s));
                    p.card(c);
                    if over {
                        p.u.round(c, 8.0, fade(ink, 0.05));
                    }
                    badge(p.u, v2(c[0] + 62.0, c[1] + 40.0), 44.0, sign, col);
                    p.u.mid(Font::Label, c[0] + 62.0, c[1] + 70.0, tr(a, b), ink);
                    let url = p.cut(Font::Small, url, 114.0);
                    p.u.mid(Font::Small, c[0] + 62.0, c[1] + 94.0, &url, dim);
                }
                p.y += SITES.len().div_ceil(n) as f32 * 132.0 + 8.0;
                for l in [
                    tr("Ctrl+T yeni sekme   ·   Ctrl+W kapat   ·   Ctrl+L adres   ·   Ctrl+Tab sonraki", "Ctrl+T new tab   ·   Ctrl+W close   ·   Ctrl+L address   ·   Ctrl+Tab next"),
                    tr("Ctrl+S kenar çubuğu   ·   Ctrl+1-3 alanlar   ·   Sağ tık: sayfaya göz at", "Ctrl+S sidebar   ·   Ctrl+1-3 spaces   ·   Right click: peek at a page"),
                ] {
                    if !narrow {
                        p.u.mid(Font::Small, mid, p.y, l, fade(dim, 0.8));
                    }
                    p.y += 20.0;
                }
            }
            Site::Fiber => Self::fiber(p, g),
            Site::Modem => self.modem(p, g),
            Site::Guide => Self::guide(p, g),
            Site::League => crate::league::page(p, g),
            Site::Farm => Self::union(p, g),
            Site::Post => {
                p.u.text(Font::Name, x + 34.0, p.y + 16.0, tr("Akşam Postası", "Evening Post"), ink);
                let d = date_line(g.day);
                let e = p.u.measure(Font::Small, &d);
                p.u.text(Font::Small, x + w - 34.0 - e, p.y + 34.0, &d, dim);
                p.u.rect(x + 34.0, p.y + 62.0, w - 68.0, 2.0, ink);
                p.y += 80.0;
                for (i, (t, [a, b])) in g.news.iter().enumerate() {
                    let f = if i == 0 { Font::Head } else { Font::Text };
                    p.u.text(Font::Label, x + 34.0, p.y + if i == 0 { 7.0 } else { 1.0 }, t, [186, 62, 40, 255]);
                    p.text(f, x + 96.0, w - 136.0, tr(a, b), ink);
                    p.y += 8.0;
                    p.u.rect(x + 34.0, p.y, w - 68.0, 1.0, line);
                    p.y += 12.0;
                }
                if g.news.is_empty() {
                    p.u.text(Font::Text, x + 34.0, p.y, tr("Bugün bildirilen bir olay yok.", "No incidents reported today."), dim);
                    p.y += 40.0;
                }
            }
            Site::Store => {
                p.u.rect(x, p.y, w, 76.0, [18, 34, 44, 255]);
                sail(p.u, v2(x + 46.0, p.y + 38.0), 18.0, WHITE, [110, 214, 224, 255]);
                p.u.text(Font::Head, x + 78.0, p.y + 13.0, "Lodos", WHITE);
                p.u.text(Font::Small, x + 79.0, p.y + 45.0, tr("Masana ışık kat", "Light up your desk"), [176, 204, 212, 255]);
                let purse = money(g.me.money);
                let e = p.u.measure(Font::Label, &purse);
                p.u.text(Font::Label, x + w - 30.0 - e, p.y + 27.0, &purse, WHITE);
                p.y += 92.0;
                let n = ((w - 30.0) / 250.0).floor().clamp(1.0, 4.0);
                let cw = (w - 40.0 - (n - 1.0) * 14.0) / n;
                let top = p.y;
                let tall = cw * 0.5625 + 128.0;
                for (k, good) in GEAR.iter().enumerate() {
                    let c = [x + 20.0 + (k as f32 % n) * (cw + 14.0), top + (k as f32 / n).floor() * (tall + 14.0), cw, tall];
                    p.card(c);
                    self.picture(p, OFFERS + k, [c[0], c[1] + 6.0, cw, cw * 0.5625]);
                    let y = c[1] + cw * 0.5625 + 12.0;
                    p.u.text(Font::Label, c[0] + 14.0, y, good.name, ink);
                    let price = money(good.price);
                    let e = p.u.measure(Font::Label, &price);
                    p.u.text(Font::Label, c[0] + cw - 14.0 - e, y, &price, ink);
                    p.u.text(Font::Small, c[0] + 14.0, y + 23.0, tr(good.kind[0], good.kind[1]), dim);
                    let about = p.cut(Font::Small, tr(good.about[0], good.about[1]), cw - 28.0);
                    p.u.text(Font::Small, c[0] + 14.0, y + 41.0, &about, dim);
                    let owned = g.rig.owned.at(k);
                    let way = g.rig.orders.iter().find(|o| o.0 == k);
                    let label = if owned {
                        tr("Masanda", "On your desk").to_string()
                    } else if let Some(o) = way {
                        format!("{} {:.0} {}", tr("Yolda,", "On its way,"), o.1.ceil(), tr("sn", "s"))
                    } else {
                        tr("Satın al", "Buy").into()
                    };
                    p.button([c[0] + 14.0, y + 68.0, cw - 28.0, 32.0], &label, true, (!owned && way.is_none()).then_some(Tap::Order(k)));
                }
                p.y = top + (GEAR.len() as f32 / n).ceil() * (tall + 14.0);
            }
            Site::Cars => {
                p.u.rect(x, p.y, w, 62.0, [214, 128, 28, 255]);
                p.u.text(Font::Head, x + 24.0, p.y + 14.0, tr("Rıhtım İlan", "Rıhtım Listings"), WHITE);
                let s = tr("Bugünün ilanları", "Today's listings");
                let e = p.u.measure(Font::Label, s);
                p.u.text(Font::Label, x + w - 26.0 - e, p.y + 21.0, s, WHITE);
                p.y += 76.0;
                for (i, o) in offers(g.day).iter().enumerate() {
                    let Some(spec) = SPECS.get(o.kind) else { continue };
                    let c = [x + 20.0, p.y, w - 40.0, 116.0];
                    p.card(c);
                    let pic = if narrow { [106.0, 60.0] } else { [178.0, 100.0] };
                    self.picture(p, i, [c[0] + 8.0, c[1] + 8.0, pic[0], pic[1]]);
                    let tx = c[0] + pic[0] + 26.0;
                    p.u.text(Font::Text, tx, c[1] + 12.0, spec.name, ink);
                    let km = money(i64::from(o.km));
                    let km = km.trim_start_matches('₺');
                    let about = if o.kind == cars::BIKE {
                        format!("{km} km   ·   {}", tr("Şehir bisikleti", "City bicycle"))
                    } else {
                        format!("{km} km   ·   {:.0} kW   ·   {:.0} km/h", spec.power, spec.top * 3.6)
                    };
                    let about = p.cut(Font::Small, &about, c[0] + c[2] - tx - 14.0);
                    p.u.text(Font::Small, tx, c[1] + 42.0, &about, dim);
                    p.u.text(Font::Small, tx, c[1] + 64.0, tr("Kapına teslim", "Delivered to your door"), GOOD);
                    let price = money(o.price);
                    let e = p.u.measure(Font::Head, &price);
                    let at = if narrow { v2(c[0] + 12.0, c[1] + 74.0) } else { v2(c[0] + c[2] - 20.0 - e, c[1] + 12.0) };
                    p.u.text(Font::Head, at.x, at.y, &price, ink);
                    let gone = self.sold.contains(&(g.day, i));
                    p.button(
                        [c[0] + c[2] - 140.0, c[1] + 66.0, 120.0, 34.0],
                        if gone { tr("Satıldı", "Sold") } else { tr("Satın al", "Buy") },
                        true,
                        (!gone && g.me.money >= o.price).then_some(Tap::Ride(i)),
                    );
                    p.y += 128.0;
                }
            }
            Site::Bank => {
                p.u.rect(x, p.y, w, 128.0, [28, 66, 112, 255]);
                p.u.text(Font::Label, x + 30.0, p.y + 18.0, "Körfez Bank", WHITE);
                p.u.text(Font::Figure, x + 28.0, p.y + 44.0, &money(g.me.money), WHITE);
                let s = format!("{} {}", tr("Toplam kazanç", "Earned so far"), money(g.stats.earned));
                let e = p.u.measure(Font::Label, &s);
                if !narrow {
                    p.u.text(Font::Label, x + w - 30.0 - e, p.y + 66.0, &s, [190, 206, 226, 255]);
                }
                p.y += 142.0;
                // Balance after each entry, worked back from today's.
                let mut b = g.me.money;
                let mut line_of: Vec<i64> = vec![b];
                for e in &g.cell.ledger {
                    b -= e.sum;
                    line_of.push(b);
                }
                line_of.reverse();
                if line_of.len() > 2 {
                    let c = [x + 20.0, p.y, w - 40.0, 120.0];
                    p.card(c);
                    p.u.text(Font::Small, c[0] + 14.0, c[1] + 8.0, tr("Bakiye", "Balance"), dim);
                    let (lo, hi) = (line_of.iter().min().copied().unwrap_or(0) as f32, line_of.iter().max().copied().unwrap_or(1) as f32);
                    let at = |i: usize, v: i64| v2(c[0] + 16.0 + (c[2] - 32.0) * i as f32 / (line_of.len() - 1) as f32, c[1] + 106.0 - 72.0 * (v as f32 - lo) / (hi - lo).max(1.0));
                    for (i, v) in line_of.windows(2).enumerate() {
                        let (a, b) = (at(i, v.at(0)), at(i + 1, v.at(1)));
                        p.u.shape([a, b, v2(b.x, c[1] + 110.0), v2(a.x, c[1] + 110.0)], [44, 98, 196, 40]);
                        p.u.line(a, b, 2.0, [44, 98, 196, 255]);
                    }
                    p.y += 134.0;
                }
                for e in &g.cell.ledger {
                    let up = e.sum > 0;
                    p.row(
                        (icon::CARD, if up { GOOD } else { [122, 128, 138, 255] }),
                        tr(&e.why[0], &e.why[1]),
                        &e.stamp,
                        (&format!("{}{}", if up { "+" } else { "" }, money(e.sum)), if up { GOOD } else { ink }),
                        None,
                    );
                }
                if g.cell.ledger.is_empty() {
                    p.label(tr("Henüz hareket yok.", "No activity yet."));
                }
            }
            Site::Sky => {
                let night = g.hour > 20.5 || g.hour < 6.0;
                p.u.rect(x, p.y, w, 190.0, if night { [30, 38, 66, 255] } else { [70, 134, 176, 255] });
                let sign = |cloud: f32, night: bool| {
                    if cloud > 0.45 {
                        icon::CLOUD
                    } else if night {
                        icon::MOON
                    } else {
                        icon::SUN
                    }
                };
                p.u.icon(v2(x + w - 120.0, p.y + 92.0), sign(g.weather.cloud, night), 3.6, [255, 255, 255, 225]);
                p.u.text(Font::Label, x + 34.0, p.y + 22.0, g.world.district(g.me.pos.xz()), WHITE);
                p.u.text(Font::Clock, x + 32.0, p.y + 48.0, &format!("{:.0}°", g.temperature()), WHITE);
                p.u.text(Font::Text, x + 34.0, p.y + 124.0, sky_name(g.weather.cloud, g.weather.rain), WHITE);
                p.y += 206.0;
                for (i, (cloud, rain)) in g.weather.next.iter().enumerate().skip(1) {
                    let at = (g.hour + g.weather.until(i) / 120.0).rem_euclid(24.0);
                    let end = if *rain > 0.0 { format!("%{:.0}", rain * 100.0) } else { String::new() };
                    p.row((sign(*cloud, false), [70, 142, 186, 255]), sky_name(*cloud, *rain), &format!("{:02}:{:02}", at as u32, (at.fract() * 60.0) as u32), (&end, [70, 142, 186, 255]), None);
                }
            }
            Site::Lost => {
                p.u.mid(Font::Head, mid, p.y + 120.0, tr("Sayfa bulunamadı", "Page not found"), ink);
                p.u.mid(Font::Label, mid, p.y + 160.0, tr("Adresi kontrol et ya da başlangıç sayfasına dön.", "Check the address or go back to the start page."), dim);
                p.button([mid - 80.0, p.y + 200.0, 160.0, 34.0], tr("Başlangıç sayfası", "Start page"), true, Some(Tap::Go(Site::Start)));
                p.y += 250.0;
            }
        }
    }
    fn picture(&self, p: &mut Pen, k: usize, [x, y, w, h]: [f32; 4]) {
        match self.shots.get(k) {
            Some(t) => p.u.image(x, y, w, h, ffi::target_texture(*t), [0.0, 0.0, 1.0, 1.0], WHITE),
            None => p.u.rect(x, y, w, h, fade(p.look.ink, 0.06)),
        }
    }

    fn mail(&self, p: &mut Pen, r: [f32; 4], g: &Game) {
        let scroll = r[1] - p.y;
        let [x, y, w, h] = r;
        let left = 290.0;
        let Look { ink, dim, tone, line, .. } = p.look;
        p.view([x, y, left, h.min(H - crate::desk::BAR - y)]);
        p.y = y + 10.0;
        for (i, m) in g.cell.inbox.iter().enumerate() {
            let b = [x + 8.0, p.y, left - 16.0, 62.0];
            let on = self.letter == Some(i);
            let over = p.tap(b, Tap::Letter(i));
            if on || over {
                p.u.round(b, 5.0, fade(ink, if on { 0.09 } else { 0.05 }));
            }
            if !m.read {
                p.u.round([b[0], b[1] + 8.0, 3.0, 46.0], 1.5, tone);
            }
            let e = p.u.measure(Font::Small, &m.stamp);
            let who = p.cut(Font::Label, tr(&m.who[0], &m.who[1]), left - 60.0 - e);
            p.u.text(Font::Label, b[0] + 14.0, b[1] + 8.0, &who, if m.read { ink } else { tone });
            p.u.text(Font::Small, b[0] + b[2] - 10.0 - e, b[1] + 10.0, &m.stamp, dim);
            let body = p.cut(Font::Small, tr(&m.body[0], &m.body[1]), left - 46.0);
            p.u.text(Font::Small, b[0] + 14.0, b[1] + 33.0, &body, dim);
            p.y += 65.0;
        }
        if g.cell.inbox.is_empty() {
            p.label(tr("Kutun boş.", "Your inbox is empty."));
        }
        p.view([x + left, y, w - left, h.min(H - crate::desk::BAR - y)]);
        p.u.rect(x + left, y, 1.0, h, line);
        p.y = y - scroll;
        let Some(m) = self.letter.and_then(|i| g.cell.inbox.get(i)) else {
            p.u.icon(v2(x + left + (w - left) * 0.5, y + h * 0.42), icon::MAIL, 2.4, fade(ink, 0.16));
            p.u.mid(Font::Label, x + left + (w - left) * 0.5, y + h * 0.42 + 40.0, tr("Okumak için bir ileti seç", "Pick a message to read"), dim);
            return;
        };
        p.heading(tr(&m.who[0], &m.who[1]));
        p.label(&format!("{}: Selim Karaca   ·   {}", tr("Kime", "To"), m.stamp));
        p.y += 8.0;
        let (tx, tw) = (p.left() + 24.0, p.wide() - 48.0);
        p.text(Font::Text, tx, tw, tr(&m.body[0], &m.body[1]), ink);
        if let Some(q) = m.at {
            p.y += 16.0;
            p.button([tx, p.y, 180.0, 34.0], tr("Haritada göster", "Show on the map"), true, Some(Tap::Way(q)));
            p.y += 40.0;
        }
    }

    fn music(&self, p: &mut Pen, r: [f32; 4], g: &Game) {
        let [x, y, w, _] = r;
        let scroll = r[1] - p.y;
        let col = about(App::Music).2;
        let now = g.cell.tune.checked_sub(1).and_then(|i| STATIONS.get(i).map(|s| (i, s)));
        p.u.rect(x, y, w, 132.0, [36, 22, 34, 255]);
        // The last seconds of real loudness, newest at the right.
        let n = self.loud.len().max(1);
        for (i, v) in self.loud.iter().enumerate() {
            let bar = if now.is_some() { (v * 420.0).min(104.0) } else { 0.0 } + 2.0;
            let k = w / 90.0;
            p.u.round([x + w - (n - i) as f32 * k, y + 116.0 - bar, k - 2.0, bar], 1.5, fade(col, 0.35 + 0.5 * i as f32 / n as f32));
        }
        match now {
            Some((i, s)) => {
                p.u.text(Font::Head, x + 26.0, y + 16.0, s.name, WHITE);
                let song = on_air(i, g.air).song().map_or(String::new(), |t| format!("{} · {}", t.title, t.band));
                p.u.text(Font::Label, x + 27.0, y + 52.0, &song, [232, 208, 222, 255]);
            }
            None => {
                p.u.text(Font::Head, x + 26.0, y + 16.0, tr("Sessiz", "Silent"), WHITE);
                p.u.text(Font::Label, x + 27.0, y + 52.0, tr("Dinlemek için bir istasyon seç", "Pick a station to listen"), [232, 208, 222, 255]);
            }
        }
        let out = if g.rig.worn {
            tr("Kulaklıktan çalıyor", "Playing through the headset")
        } else if g.has_gear(crate::rig::SPEAKERS) {
            tr("Hoparlörden çalıyor", "Playing through the speakers")
        } else {
            tr("Laptoptan çalıyor", "Playing through the laptop")
        };
        let e = p.u.measure(Font::Small, out);
        p.u.text(Font::Small, x + w - 24.0 - e, y + 20.0, out, [200, 176, 192, 255]);
        p.view([x, y + 132.0, w, r[3] - 132.0]);
        p.y = y + 144.0 - scroll;
        for (i, s) in STATIONS.iter().enumerate() {
            let on = g.cell.tune == i + 1;
            let song = on_air(i, g.air).song().map_or(String::new(), |t| format!("{} · {}", t.band, t.title));
            let dim = p.look.dim;
            p.row((if on { icon::PAUSE } else { icon::PLAY }, if on { p.look.tone } else { col }), s.name, &song, (s.dial, dim), Some(Tap::Tune(i + 1)));
        }
    }

    fn maps(&self, p: &mut Pen, r: [f32; 4], g: &Game, atlas: &Atlas) {
        let [x, y, w, h] = r;
        let area = p.area;
        atlas.chart(p.u, g, area, self.chart.0, (self.chart.1, 0.0), ((y + h * 0.5) - area[1]) / area[3].max(1.0));
        p.view(area);
        p.tap(area, Tap::Chart);
        let b = [x + 12.0, y + 12.0, 250.0, if g.way.is_some() { 84.0 } else { 40.0 }];
        p.card(b);
        p.tap(b, Tap::Solid);
        let Look { ink, dim, .. } = p.look;
        let place = g.world.district(self.chart.0);
        p.u.text(Font::Label, b[0] + 14.0, b[1] + 9.0, if place.is_empty() { tr("Kırsal", "Countryside") } else { place }, ink);
        if let Some(way) = g.way {
            let road: f32 = g.path.windows(2).map(|q| (q.at(1) - q.at(0)).len()).sum();
            let d = road.max((way - g.me.pos.xz()).len());
            p.u.text(Font::Small, b[0] + 14.0, b[1] + 48.0, &format!("{} {:.1} km", tr("Hedef", "Marker"), d / 1000.0), dim);
            p.button([b[0] + b[2] - 92.0, b[1] + 44.0, 80.0, 30.0], tr("Kaldır", "Clear"), false, Some(Tap::Unmark));
        }
        let c = [x + w - 52.0, y + h - 56.0, 40.0, 40.0];
        p.card(c);
        p.tap(c, Tap::Here);
        p.u.icon(v2(c[0] + 20.0, c[1] + 20.0), icon::GO, 0.7, p.look.tone);
        let hint = tr("Sağ tık: işaretle   Tekerlek: yakınlaştır", "Right click: mark   Wheel: zoom");
        let e = p.u.measure(Font::Small, hint);
        p.u.round([x + 12.0, y + h - 40.0, e + 24.0, 26.0], 13.0, fade(p.look.card, 0.92));
        p.u.text(Font::Small, x + 24.0, y + h - 36.0, hint, dim);
        p.y = y;
    }

    fn lights(&self, p: &mut Pen, r: [f32; 4], g: &Game) {
        let [x, y, w, _] = r;
        let scroll = r[1] - p.y;
        let Look { ink, dim, .. } = p.look;
        // The desk seen from above, lit exactly like the real one.
        let (dx, dy, dw, dh) = (x + 20.0, y + 16.0 - scroll, w - 40.0, 176.0);
        p.u.round([dx, dy, dw, dh], 10.0, [24, 25, 29, 255]);
        let col = |u: f32, j: usize| -> Col {
            let c = g.rig.light(((u * CELLS[0] as f32) as usize).min(CELLS[0] - 1), j.min(CELLS[1] - 1)) * 255.0;
            [c.x as u8, c.y as u8, c.z as u8, 255]
        };
        let own = |k: usize| g.has_gear(k);
        let at = |u: f32| dx + dw * u;
        let ghost: Col = [52, 54, 60, 255];
        for i in 0..48 {
            let u = (i as f32 + 0.5) / 48.0;
            p.u.rect(at(0.06 + 0.88 * (i as f32 / 48.0)), dy + 10.0, dw * 0.88 / 48.0 + 0.6, 4.0, if own(crate::rig::STRIP) { col(u, 0) } else { ghost });
        }
        let mat = [at(0.29), dy + 76.0, dw * 0.5, 88.0];
        if own(crate::rig::MAT) {
            for i in 0..32 {
                let u = i as f32 / 32.0;
                let c = col(0.27 + 0.5 * u, 0);
                p.u.rect(mat[0] + mat[2] * u, mat[1] - 2.0, mat[2] / 32.0 + 0.6, 2.5, c);
                p.u.rect(mat[0] + mat[2] * u, mat[1] + mat[3], mat[2] / 32.0 + 0.6, 2.5, col(0.27 + 0.5 * u, 3));
            }
            p.u.rect(mat[0] - 2.0, mat[1], 2.5, mat[3], col(0.27, 1));
            p.u.rect(mat[0] + mat[2], mat[1], 2.5, mat[3], col(0.77, 1));
        }
        p.u.round(mat, 4.0, [34, 35, 40, 255]);
        let key = v2(dw * 0.0142, 13.4);
        for j in 0..5 {
            for i in 0..15 {
                let u = 0.31 + i as f32 * 0.0148 * 1.35;
                let c = if own(crate::rig::KEYBOARD) { col(0.37 + i as f32 * 0.014, j * 3 / 4) } else { ghost };
                p.u.round([at(u), dy + 84.0 + j as f32 * 15.0, key.x * 1.28, key.y], 2.5, c);
                p.u.round([at(u) + 1.5, dy + 85.5 + j as f32 * 15.0, key.x * 1.28 - 3.0, key.y - 3.5], 2.0, [22, 23, 27, 200]);
            }
        }
        let m = [at(0.665), dy + 88.0, dw * 0.044, 62.0];
        p.u.round([m[0] - 2.0, m[1] - 2.0, m[2] + 4.0, m[3] + 4.0], 15.0, if own(crate::rig::MOUSE) { col(0.66, 1) } else { ghost });
        p.u.round(m, 13.0, [18, 19, 22, 255]);
        for (k, u) in [(crate::rig::SPEAKERS, 0.3), (crate::rig::SPEAKERS, 0.7), (HEADSET, 0.17)] {
            let c = v2(at(u), dy + if k == HEADSET { 60.0 } else { 44.0 });
            let q = if own(k) { col(u, 2) } else { ghost };
            if k == HEADSET {
                p.u.arc(c, 24.0, -2.0, 2.0, 5.0, [70, 72, 78, 255]);
                p.u.arc(c + v2(-23.0, 12.0), 11.0, 0.0, TAU, 3.0, q);
                p.u.arc(c + v2(23.0, 12.0), 11.0, 0.0, TAU, 3.0, q);
            } else {
                p.u.round([c.x - 14.0, c.y - 18.0, 28.0, 38.0], 5.0, q);
                p.u.round([c.x - 12.0, c.y - 16.0, 24.0, 34.0], 4.0, [20, 21, 25, 255]);
            }
        }
        p.y += 206.0;
        if !g.at_tower() && !g.rig.owned.iter().any(|o| *o) {
            p.label(tr("Henüz ışıklı bir ekipmanın yok.", "You don't own any lit gear yet."));
            p.button([x + 22.0, p.y + 4.0, 180.0, 34.0], tr("Mağazaya git", "Go to the store"), true, Some(Tap::Go(Site::Store)));
            p.y += 44.0;
            return;
        }
        p.label(tr("Efekt", "Effect"));
        for (i, (_, [a, b])) in GLOWS.iter().enumerate() {
            let cw = (w - 40.0 - 5.0 * 8.0) / 6.0;
            p.button([x + 20.0 + i as f32 * (cw + 8.0), p.y, cw, 34.0], tr(a, b), g.rig.glow == i && g.rig.lit, Some(Tap::Glow(i)));
        }
        p.y += 52.0;
        let mode = GLOWS.get(g.rig.glow).map(|m| m.0);
        for (name, v, s, on) in [
            (tr("Renk", "Colour"), g.rig.hue, Slide::Hue, mode != Some(Glow::Rainbow)),
            (tr("Hız", "Speed"), g.rig.pace, Slide::Pace, !matches!(mode, Some(Glow::Still | Glow::Ripple))),
            (tr("Parlaklık", "Brightness"), g.rig.level, Slide::Level, true),
        ] {
            p.u.text(Font::Label, x + 24.0, p.y, name, if on { ink } else { fade(dim, 0.5) });
            if on {
                p.slider([x + 150.0, p.y + 12.0, w - 190.0], v, s);
            }
            p.y += 38.0;
        }
        p.button([x + 20.0, p.y + 4.0, 150.0, 34.0], if g.rig.lit { tr("Işıkları kapat", "Lights off") } else { tr("Işıkları aç", "Lights on") }, false, Some(Tap::Lit));
        if own(HEADSET) {
            p.button([x + 180.0, p.y + 4.0, 170.0, 34.0], if g.rig.worn { tr("Kulaklığı çıkar", "Take headset off") } else { tr("Kulaklığı tak", "Put headset on") }, g.rig.worn, Some(Tap::Wear));
        }
        p.y += 48.0;
    }

    fn settings(&self, p: &mut Pen, r: [f32; 4], g: &Game, set: &Settings, album: &Album) {
        let [x, _, w, _] = r;
        let Look { ink, dim, .. } = p.look;
        p.heading(tr("Kişiselleştirme", "Personalisation"));
        p.label(tr("Tema", "Theme"));
        let tw = (w - 40.0 - 24.0) / THEMES as f32;
        for k in 0..THEMES {
            let c = [x + 20.0 + k as f32 * (tw + 12.0), p.y, tw, 92.0];
            let (over, on) = (p.tap(c, Tap::Theme(k)), g.rig.theme == k);
            p.card(c);
            // A small desktop in the colours of the theme; the automatic one is half and half.
            let s = [c[0] + 8.0, c[1] + 8.0, tw - 16.0, 50.0];
            for (from, dark) in [(0.0, k == 1), (0.5, k > 0)] {
                let (sx, sw) = (s[0] + s[2] * from, s[2] * 0.5);
                let [back, pane, bar]: [Col; 3] = if dark { [[22, 34, 46, 255], [52, 56, 62, 255], [32, 35, 40, 255]] } else { [[176, 212, 224, 255], [250, 251, 252, 255], [226, 231, 236, 255]] };
                p.u.rect(sx, s[1], sw, s[3], back);
                p.u.rect(s[0] + s[2] * if from > 0.0 { 0.5 } else { 0.2 }, s[1] + 9.0, s[2] * 0.3, 26.0, pane);
                p.u.rect(sx, s[1] + 42.0, sw, 8.0, bar);
            }
            if on || over {
                p.u.round([c[0] + 10.0, c[1] + 86.0, tw - 20.0, 3.0], 1.5, if on { p.look.tone } else { fade(ink, 0.25) });
            }
            p.u.mid(Font::Small, c[0] + tw * 0.5, c[1] + 63.0, theme_name(k), if on { ink } else { dim });
        }
        p.y += 104.0;
        p.switch(icon::PAIR, tr("Saydamlık", "Transparency"), tr("Görev çubuğu, menüler ve pencerelerde buzlu cam", "Frosted glass in the taskbar, menus and windows"), g.rig.glass, Tap::Glass);
        p.label(tr("Vurgu rengi", "Accent colour"));
        for (i, c) in TONES.into_iter().enumerate() {
            let q = v2(x + 40.0 + i as f32 * 48.0, p.y + 18.0);
            p.tap([q.x - 20.0, q.y - 20.0, 40.0, 40.0], Tap::Tone(i));
            if g.rig.tone % TONES.len() == i {
                p.u.round([q.x - 19.0, q.y - 19.0, 38.0, 38.0], 19.0, fade(ink, 0.8));
                p.u.round([q.x - 17.0, q.y - 17.0, 34.0, 34.0], 17.0, p.look.page);
            }
            p.u.round([q.x - 14.0, q.y - 14.0, 28.0, 28.0], 14.0, c);
        }
        p.y += 46.0;
        p.label(tr("Arka plan", "Background"));
        let cw = (w - 40.0 - 3.0 * 12.0) / 4.0;
        let ch = cw * 0.625;
        let top = p.y;
        for k in 0..WALLS + album.list.len().min(8) {
            let c = [x + 20.0 + (k % 4) as f32 * (cw + 12.0), top + (k / 4) as f32 * (ch + 12.0), cw, ch];
            let shot = k.checked_sub(WALLS).and_then(|i| album.list.get(i));
            let on = shot.map_or(g.rig.photo.is_empty() && g.rig.wall % WALLS == k, |s| s.name() == g.rig.photo);
            if on {
                p.u.rect(c[0] - 3.0, c[1] - 3.0, cw + 6.0, ch + 6.0, p.look.tone);
            }
            match shot {
                Some(s) => p.u.image(c[0], c[1], cw, ch, s.texture, Shot::cover(s, cw, ch), WHITE),
                None => {
                    // Sails reach past the little frame, so cut them to it.
                    let whole = p.area;
                    let (a, b) = (c[1].max(whole[1]), (c[1] + ch).min(whole[1] + whole[3]));
                    if b > a {
                        p.view([c[0], a, cw, b - a]);
                        scenery(p.u, c, k, g.rig.dark);
                        p.view(whole);
                    }
                }
            }
            p.tap(c, if shot.is_some() { Tap::Paper(k - WALLS) } else { Tap::Wall(k) });
        }
        p.y = top + ((WALLS + album.list.len().min(8)) as f32 / 4.0).ceil() * (ch + 12.0) + 6.0;
        p.label(tr("Ses", "Sound"));
        p.u.icon(v2(x + 38.0, p.y + 14.0), icon::VOLUME, 0.7, ink);
        p.slider([x + 66.0, p.y + 14.0, 300.0], set.volume[0].clamp(0.0, 1.0), Slide::Volume);
        p.y += 40.0;
        p.label(tr("Ağ", "Network"));
        let (state, status) = if g.online() { (format!("{:.0} Mbit/s", g.speed()), tr("Bağlı", "Connected")) } else { (String::new(), tr("İnternet yok", "No internet")) };
        p.row((icon::WIFI, [24, 92, 96, 255]), &g.net.air.name, status, (&state, dim), Some(Tap::Go(Site::Modem)));
        p.row(
            (icon::PARCEL, about(App::Programs).2),
            tr("Programlar", "Programs"),
            tr("Aç, kapat, kaldır, geri kur", "Open, close, remove, bring back"),
            (tr("Aç", "Open"), dim),
            Some(Tap::Launch(App::Programs)),
        );
        crate::rollout::page(p, g, dim);
        p.label(tr("Ekipman", "Gear"));
        for (k, good) in GEAR.iter().enumerate().filter(|(k, _)| g.rig.owned.at(*k)) {
            let sign = [icon::KEYS, icon::MOUSE, icon::LAPTOP, icon::HEADSET, icon::SPEAKER, icon::BULB].at(k);
            let state = if k == HEADSET && g.rig.worn { tr("Takılı", "Being worn") } else { tr("Bağlı", "Connected") };
            p.row((sign, about(App::Lights).2), good.name, tr(good.kind[0], good.kind[1]), (state, dim), None);
        }
        for (_, part) in PARTS.iter().enumerate().filter(|(k, _)| g.rig.parts.at(*k)) {
            p.row((icon::WRENCH, about(App::Settings).2), part.name, tr(part.about[0], part.about[1]), (tr("Takılı", "Fitted"), dim), None);
        }
        if !g.rig.owned.iter().chain(&g.rig.parts).any(|o| *o) {
            p.label(tr("Bağlı ekipman yok.", "No gear connected."));
        }
        p.label(tr("Hakkında", "About"));
        let driver = ["", "Direct3D 10", "OpenGL 3.3", "Direct3D 9"].at(self.load.2 as usize % 4);
        p.row((icon::LAPTOP, about(App::Settings).2), "Lodos Defter 14", &format!("{}   ·   {driver}", g.system_name(crate::rollout::LAPTOP)), ("Selim Karaca", dim), None);
    }

    fn calculator(&self, p: &mut Pen, r: [f32; 4]) {
        let [x, y, w, h] = r;
        let Look { ink, dim, .. } = p.look;
        let e = p.u.measure(Font::Small, &self.calc.tape);
        p.u.text(Font::Small, x + w - 22.0 - e, y + 14.0, &self.calc.tape, dim);
        let f = if self.calc.show.chars().count() > 9 { Font::Head } else { Font::Figure };
        let e = p.u.measure(f, &self.calc.show);
        p.u.text(f, x + w - 20.0 - e, y + if f == Font::Head { 48.0 } else { 34.0 }, &self.calc.show, ink);
        let keys = ['%', '√', 'C', '←', '7', '8', '9', '÷', '4', '5', '6', '×', '1', '2', '3', '-', '±', '0', ',', '='];
        let (cw, top) = ((w - 16.0) / 4.0, y + 100.0);
        let ch = (h - 108.0) / 5.0;
        for (i, k) in keys.into_iter().enumerate() {
            let c = [x + 8.0 + (i % 4) as f32 * cw + 1.5, top + (i / 4) as f32 * ch + 1.5, cw - 3.0, ch - 3.0];
            // The plus shares a cell with the minus, one above the other.
            if k == '-' {
                p.button([c[0], c[1], c[2], ch * 0.5 - 2.5], "+", false, Some(Tap::Key('+')));
                p.button([c[0], c[1] + ch * 0.5, c[2], ch * 0.5 - 2.5], "-", false, Some(Tap::Key('-')));
                continue;
            }
            if k.is_ascii_digit() {
                p.card(c);
                if p.tap(c, Tap::Key(k)) {
                    p.u.round(c, 6.0, fade(ink, 0.06));
                }
                p.u.mid(Font::Text, c[0] + c[2] * 0.5, c[1] + c[3] * 0.5 - 13.0, &k.to_string(), ink);
                continue;
            }
            let label = if k == '←' { "Sil".to_string() } else { k.to_string() };
            p.button(c, if k == '←' { tr(&label, "Del") } else { &label }, k == '=', Some(Tap::Key(k)));
        }
        p.y = y;
    }

    fn console(&self, p: &mut Pen, r: [f32; 4]) {
        let [x, y, w, h] = r;
        p.u.rect(x, y, w, h, [16, 18, 22, 255]);
        p.y += 12.0;
        for (l, own) in &self.lines {
            let c = if *own { [120, 214, 196, 255] } else { [214, 218, 222, 255] };
            p.u.text(Font::Mono, x + 16.0, p.y, l, c);
            p.y += 21.0;
        }
        let lead = "selim@liman > ";
        let e = p.u.text(Font::Mono, x + 16.0, p.y, lead, [120, 214, 196, 255]);
        p.u.text(Font::Mono, x + 16.0 + e, p.y, &self.prompt.text, WHITE);
        if self.top() == Some(App::Prompt) && (self.time * 1.8).fract() < 0.55 {
            let left: String = self.prompt.text.chars().take(self.prompt.caret).collect();
            let c = p.u.measure(Font::Mono, &left);
            p.u.rect(x + 16.0 + e + c, p.y + 2.0, 8.0, 16.0, [255, 255, 255, 170]);
        }
        p.y += 24.0;
    }

    fn minefield(&self, p: &mut Pen, r: [f32; 4], g: &Game) {
        let [x, y, w, h] = r;
        let Look { ink, dim, card, line, dark, tone, .. } = p.look;
        let s = ((w - 24.0) / FIELD[0] as f32).min((h - 66.0) / FIELD[1] as f32);
        let left = x + (w - s * FIELD[0] as f32) * 0.5;
        p.u.icon(v2(left + 10.0, y + 27.0), icon::MINE, 0.6, RED);
        p.u.text(Font::Text, left + 26.0, y + 14.0, &self.mines.left().to_string(), ink);
        let best =
            if g.rig.best[0] > 0 { format!("{:.0} {}   ·   {} {}", self.mines.time, tr("sn", "s"), tr("en iyi", "best"), g.rig.best[0]) } else { format!("{:.0} {}", self.mines.time, tr("sn", "s")) };
        let words = match self.mines.end {
            1 => tr("Tarla temiz!", "Field cleared!").to_string(),
            -1 => tr("Mayına bastın", "You hit a mine").to_string(),
            _ => best,
        };
        p.u.mid(Font::Label, x + w * 0.5 + 6.0, y + 17.0, &words, if self.mines.end < 0 { RED } else { dim });
        p.button([left + s * FIELD[0] as f32 - 74.0, y + 12.0, 74.0, 30.0], tr("Yeni", "New"), self.mines.end != 0, Some(Tap::Again));
        let hues: [Col; 5] = [[44, 98, 196, 255], [34, 134, 82, 255], [196, 62, 48, 255], [112, 58, 160, 255], [160, 92, 20, 255]];
        for (k, q) in self.mines.plots.iter().enumerate() {
            let (i, j) = (k as i32 % FIELD[0], k as i32 / FIELD[0]);
            let c = [left + i as f32 * s + 1.0, y + 54.0 + j as f32 * s + 1.0, s - 2.0, s - 2.0];
            let over = p.tap(c, Tap::Plot(k));
            let m = v2(c[0] + c[2] * 0.5, c[1] + c[3] * 0.5);
            if q.open {
                p.u.round(c, 3.0, if q.mine { RED } else { fade(line, 0.5) });
                if q.mine {
                    p.u.round([m.x - 5.0, m.y - 5.0, 10.0, 10.0], 5.0, [20, 20, 22, 255]);
                } else if q.near > 0 {
                    let col = hues.at((q.near as usize - 1).min(4));
                    p.u.mid(Font::Label, m.x, m.y - 11.0, &q.near.to_string(), if dark { fade(WHITE, 0.92) } else { col });
                }
            } else {
                p.u.round(c, 3.0, if dark { [70, 75, 82, 255] } else { [188, 202, 214, 255] });
                p.u.round(
                    [c[0], c[1], c[2], c[3] - 2.0],
                    3.0,
                    if over {
                        card
                    } else if dark {
                        [84, 90, 98, 255]
                    } else {
                        [214, 225, 234, 255]
                    },
                );
                if q.flag {
                    p.u.icon(m, icon::MINE, 0.52, tone);
                }
            }
        }
        p.y = y;
    }

    fn yard(&self, p: &mut Pen, r: [f32; 4], g: &Game) {
        let [x, y, w, h] = r;
        let Look { ink, dim, .. } = p.look;
        let s = ((w - 24.0) / YARD[0] as f32).min((h - 62.0) / YARD[1] as f32);
        let o = v2(x + (w - s * YARD[0] as f32) * 0.5, y + 50.0);
        p.u.text(Font::Text, o.x, y + 13.0, &format!("{} {}", tr("Puan", "Score"), self.snake.score()), ink);
        let best = format!("{} {}", tr("En iyi", "Best"), g.rig.best[1]);
        let e = p.u.measure(Font::Label, &best);
        p.u.text(Font::Label, o.x + s * YARD[0] as f32 - e, y + 16.0, &best, dim);
        for j in 0..YARD[1] {
            for i in 0..YARD[0] {
                p.u.rect(o.x + i as f32 * s, o.y + j as f32 * s, s + 0.4, s + 0.4, if (i + j) % 2 == 0 { [168, 206, 98, 255] } else { [160, 198, 90, 255] });
            }
        }
        let at = |c: (i32, i32)| o + v2((c.0 as f32 + 0.5) * s, (c.1 as f32 + 0.5) * s);
        let f = at(self.snake.food);
        p.u.round([f.x - s * 0.36, f.y - s * 0.32, s * 0.72, s * 0.7], s * 0.35, [206, 56, 44, 255]);
        p.u.line(f + v2(0.0, -s * 0.28), f + v2(s * 0.12, -s * 0.48), 2.0, [86, 58, 34, 255]);
        let skin: Col = [40, 92, 150, 255];
        for (a, b) in self.snake.body.iter().zip(self.snake.body.iter().skip(1)) {
            p.u.line(at(*a), at(*b), s * 0.74, skin);
        }
        for c in &self.snake.body {
            let q = at(*c);
            p.u.round([q.x - s * 0.37, q.y - s * 0.37, s * 0.74, s * 0.74], s * 0.37, skin);
        }
        if let (Some(a), Some(b)) = (self.snake.body.front(), self.snake.body.get(1)) {
            let (q, d) = (at(*a), v2((a.0 - b.0) as f32, (a.1 - b.1) as f32));
            for k in [-1.0, 1.0] {
                let e = q + d * (s * 0.12) + d.perp() * (s * 0.18 * k);
                p.u.round([e.x - s * 0.12, e.y - s * 0.12, s * 0.24, s * 0.24], s * 0.12, WHITE);
                let e = e + d * (s * 0.05);
                p.u.round([e.x - s * 0.06, e.y - s * 0.06, s * 0.12, s * 0.12], s * 0.06, [16, 18, 22, 255]);
            }
        }
        if !self.snake.going {
            let c = v2(o.x + s * YARD[0] as f32 * 0.5, o.y + s * YARD[1] as f32 * 0.5);
            p.u.round([c.x - 150.0, c.y - 44.0, 300.0, 88.0], 10.0, [14, 20, 26, 214]);
            let (a, b) = if self.snake.dead {
                (tr("Oyun bitti", "Game over"), tr("Enter: yeniden", "Enter: again"))
            } else {
                (tr("Yılan", "Snake"), tr("Ok tuşları ya da WASD ile başla", "Start with the arrows or WASD"))
            };
            p.u.mid(Font::Head, c.x, c.y - 34.0, a, WHITE);
            p.u.mid(Font::Label, c.x, c.y + 6.0, b, [206, 214, 222, 255]);
            if self.snake.dead {
                p.tap([c.x - 150.0, c.y - 44.0, 300.0, 88.0], Tap::Again);
            }
        }
        p.y = y;
    }

    fn monitor(&self, p: &mut Pen, r: [f32; 4]) {
        let [x, y, w, _] = r;
        let scroll = r[1] - p.y;
        let Look { ink, dim, tone, .. } = p.look;
        let n = self.laps.len().max(1);
        let mean = self.laps.iter().sum::<f32>() / n as f32;
        let worst = self.laps.iter().copied().fold(0.0, f32::max);
        let c = [x + 18.0, y + 16.0 - scroll, w - 36.0, 128.0];
        p.card(c);
        p.u.text(Font::Head, c[0] + 16.0, c[1] + 8.0, &format!("{:.0} fps", 1000.0 / mean.max(0.1)), ink);
        let s = format!("{} {mean:.1} ms   ·   {} {worst:.1} ms", tr("ortalama", "average"), tr("en uzun", "longest"));
        let e = p.u.measure(Font::Small, &s);
        p.u.text(Font::Small, c[0] + c[2] - 16.0 - e, c[1] + 16.0, &s, dim);
        let span = (worst * 1.15).max(12.0);
        let at = |i: usize, v: f32| v2(c[0] + 14.0 + (c[2] - 28.0) * i as f32 / 119.0, c[1] + 118.0 - 66.0 * v / span);
        for (i, (a, b)) in self.laps.iter().zip(self.laps.iter().skip(1)).enumerate() {
            let (a, b) = (at(i, *a), at(i + 1, *b));
            p.u.shape([a, b, v2(b.x, c[1] + 118.0), v2(a.x, c[1] + 118.0)], fade(tone, 0.16));
            p.u.line(a, b, 1.6, tone);
        }
        p.y += 158.0;
        let (draws, tris, _, scale) = self.load;
        let cw = (w - 36.0 - 20.0) / 3.0;
        for (i, (name, v)) in [
            (tr("Çizim çağrısı", "Draw calls"), draws.to_string()),
            (tr("Üçgen", "Triangles"), format!("{:.0}K", tris as f32 / 1000.0)),
            (tr("Çözünürlük", "Resolution"), format!("%{:.0}", scale * 100.0)),
        ]
        .into_iter()
        .enumerate()
        {
            let b = [x + 18.0 + i as f32 * (cw + 10.0), p.y, cw, 58.0];
            p.card(b);
            p.u.text(Font::Small, b[0] + 14.0, b[1] + 7.0, name, dim);
            p.u.text(Font::Text, b[0] + 14.0, b[1] + 26.0, &v, ink);
        }
        p.y += 72.0;
        p.label(tr("Açık programlar", "Open programs"));
        for w in &self.wins {
            let (name, sign, col, _) = about(w.app);
            p.row((sign, col), name, "", (tr("Sonlandır", "End"), RED), Some(Tap::Close(w.app)));
        }
    }

    /// Photographs what the open shop page sells, one item each frame.
    pub fn shoot(&mut self, g: &Game, r: &mut Renderer) {
        let shown = g.rig.on && self.wins.iter().any(|w| w.app == App::Web);
        let range = match [Site::Cars, Site::Store].into_iter().find(|s| self.web.shows(*s)) {
            Some(Site::Cars) if shown => 0..OFFERS,
            Some(Site::Store) if shown => OFFERS..OFFERS + GEAR.len(),
            _ => return,
        };
        while self.shots.len() < OFFERS + GEAR.len() {
            self.shots.push(ffi::target(SHOT[0], SHOT[1], 0));
            self.taken = 0;
        }
        if self.shot_day != g.day {
            (self.shot_day, self.taken) = (g.day, 0);
        }
        // Lights keep moving, so the gear is photographed over and over; a car only once.
        let (k, s) = if range.start == 0 {
            let k = self.taken;
            let list = offers(g.day);
            let Some(o) = list.get(k) else { return };
            self.taken += 1;
            (k, g.advert(o.kind, o.colour))
        } else {
            self.turn = (self.turn + 1) % GEAR.len();
            (OFFERS + self.turn, g.still_life(self.turn))
        };
        if let Some(t) = self.shots.get(k) {
            r.view(&s, *t, SHOT, 0.0);
        }
    }
}
/// Screen height of the map's centre for a window.
fn chart_mid(r: [f32; 4]) -> f32 {
    r[1] + crate::desk::HEAD + (r[3] - crate::desk::HEAD - 4.0) * 0.5
}

impl Game {
    pub fn studio(&self) -> Scene {
        let env = Env::at(11.0, 0.55, 0.0, 0.0, self.age);
        Scene { env, fov: 0.5, ..Scene::default() }
    }
    fn advert(&self, kind: usize, colour: usize) -> Scene {
        let mut s = self.portrait(kind, cars::COLORS.at(colour));
        let Some(m) = self.models.get(kind) else { return s };
        let c = Xf::from_yp(PI - 0.72, -0.17, V3::default());
        let far = m.spec.l * 1.32 + 1.3;
        s.cam = Xf { t: v3(0.0, m.spec.h * 0.42, 0.0) + c.z * far, ..c };
        s
    }
    fn still_life(&self, k: usize) -> Scene {
        let mut s = self.studio();
        s.env = Env::at(20.4, 0.7, 0.0, 0.0, self.age);
        s.env.ambient = v3(0.34, 0.36, 0.4);
        s.env.night = 1.0;
        let (at, far, pitch) = [
            (v3(-0.03, 0.01, 0.235), 0.62, -0.62),
            (v3(0.235, 0.015, 0.235), 0.28, -0.5),
            (v3(0.04, 0.0, 0.235), 1.25, -0.7),
            (v3(-0.42, 0.17, 0.02), 0.55, -0.12),
            (v3(0.0, 0.07, -0.05), 1.1, -0.2),
            (v3(0.0, 0.0, -0.17), 2.3, -0.35),
        ]
        .get(k)
        .copied()
        .unwrap_or((V3::default(), 1.0, -0.4));
        let mut add = |mesh: &Shared, xf: Xf, emissive: f32| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [0.2, 0.21, 0.24, 0.3], shadow: false, emissive });
        add(&self.kit.stage, Xf::at(v3(at.x, -0.001, at.z)).scaled(v3(1.6, 1.6, 1.6)), 0.0);
        if let (Some(m), Some(l)) = (self.kit.solid.get(k), self.kit.light.get(k)) {
            if m.count > 0 {
                add(m, Xf::ID, 0.0);
            }
            add(l, Xf::ID, crate::rig::SHOWS_LIGHT);
        }
        s.lamps.push(crate::render::Lamp { pos: at + v3(0.35, 0.7, 0.5), color: v3(0.9, 0.95, 1.05), range: 3.0, spot: None });
        let c = Xf::from_yp(0.35, pitch, V3::default());
        s.cam = Xf { t: at + c.z * far, ..c };
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listings_are_fair_and_change_daily() {
        for day in 1..30 {
            let list = offers(day);
            assert_eq!(list.len(), OFFERS);
            for o in &list {
                let full = SPECS.get(o.kind).map_or(0, |s| i64::from(s.price));
                assert!(o.price > 0 && o.price <= full && o.price * 2 >= full, "{} {full}", o.price);
            }
            assert!(list.iter().zip(offers(day + 1)).any(|(a, b)| a.price != b.price));
        }
    }
    #[test]
    fn sums_are_grouped() {
        assert_eq!((money(1_234_567), money(-950), money(1000)), ("₺1.234.567".into(), "-₺950".into(), "₺1.000".into()));
    }
}
