//! Liman, the laptop's system: a desktop with windows over the running game. Its programs live in `suite`.
use crate::apps::{Calc, Field, Mines, Snake};
use crate::audio::{self, Snd};
use crate::config::{Input, MOUSE, Settings};
use crate::frost::{Frost, Look};
use crate::game::Game;
use crate::hud::Atlas;
use crate::math::*;
use crate::photo::Album;
use crate::pusula::Web;
use crate::race::{Hands, Race};
use crate::rig::{self, HEADSET, KEYBOARD};
use crate::ui::{Col, Font, Ui, fade, icon, tr, upper};
use std::collections::VecDeque;
use std::path::PathBuf;

pub const W: f32 = 1152.0;
pub const H: f32 = 720.0;
pub const BAR: f32 = 46.0;
pub const HEAD: f32 = 34.0;
pub const WHITE: Col = [255, 255, 255, 255];
pub const RED: Col = [196, 43, 52, 255];
pub const TONES: [Col; 6] = [[0, 118, 138, 255], [44, 98, 196, 255], [124, 74, 184, 255], [190, 66, 104, 255], [198, 96, 24, 255], [52, 128, 74, 255]];
pub const WALLS: usize = 4;
const DAYS: [[&str; 2]; 7] = [["Pazartesi", "Monday"], ["Salı", "Tuesday"], ["Çarşamba", "Wednesday"], ["Perşembe", "Thursday"], ["Cuma", "Friday"], ["Cumartesi", "Saturday"], ["Pazar", "Sunday"]];
const MONTHS: [([&str; 2], u32); 12] = [
    (["Ocak", "January"], 31),
    (["Şubat", "February"], 28),
    (["Mart", "March"], 31),
    (["Nisan", "April"], 30),
    (["Mayıs", "May"], 31),
    (["Haziran", "June"], 30),
    (["Temmuz", "July"], 31),
    (["Ağustos", "August"], 31),
    (["Eylül", "September"], 30),
    (["Ekim", "October"], 31),
    (["Kasım", "November"], 30),
    (["Aralık", "December"], 31),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum App {
    Files,
    Web,
    Mail,
    Notes,
    Music,
    Maps,
    Lights,
    Settings,
    Calc,
    Prompt,
    Mines,
    Snake,
    Race,
    Monitor,
    Programs,
}
pub const APPS: [(App, [&str; 2], char, Col, V2); 15] = [
    (App::Files, ["Dosyalar", "Files"], icon::FOLDER, [222, 164, 40, 255], v2(760.0, 470.0)),
    (App::Web, ["Pusula", "Pusula"], icon::GLOBE, [22, 128, 172, 255], v2(980.0, 600.0)),
    (App::Mail, ["Posta", "Mail"], icon::MAIL, [38, 104, 196, 255], v2(780.0, 480.0)),
    (App::Notes, ["Not Defteri", "Notes"], icon::NOTE, [92, 108, 172, 255], v2(740.0, 480.0)),
    (App::Music, ["Radyo", "Radio"], icon::MUSIC, [176, 58, 110, 255], v2(600.0, 450.0)),
    (App::Maps, ["Haritalar", "Maps"], icon::PIN, [52, 140, 88, 255], v2(800.0, 520.0)),
    (App::Lights, ["Işık Stüdyosu", "Light Studio"], icon::BULB, [122, 74, 196, 255], v2(720.0, 520.0)),
    (App::Settings, ["Ayarlar", "Settings"], icon::GEAR, [96, 106, 118, 255], v2(780.0, 500.0)),
    (App::Calc, ["Hesap Makinesi", "Calculator"], icon::CALC, [58, 70, 84, 255], v2(316.0, 470.0)),
    (App::Prompt, ["Komut Satırı", "Command Line"], icon::PROMPT, [28, 32, 38, 255], v2(700.0, 420.0)),
    (App::Mines, ["Mayın Tarlası", "Minefield"], icon::MINE, [170, 62, 52, 255], v2(452.0, 456.0)),
    (App::Snake, ["Yılan", "Snake"], icon::GAME, [70, 146, 62, 255], v2(600.0, 480.0)),
    (App::Race, ["Kıyı Ligi", "Coast League"], icon::CAR, [190, 34, 26, 255], v2(1000.0, 620.0)),
    (App::Monitor, ["Görev Yöneticisi", "Task Manager"], icon::CHART, [34, 122, 120, 255], v2(960.0, 600.0)),
    (App::Programs, ["Programlar", "Programs"], icon::PARCEL, [150, 104, 62, 255], v2(780.0, 520.0)),
];
/// Programs kept on the bar even when closed.
const PINNED: [App; 7] = [App::Files, App::Web, App::Mail, App::Notes, App::Music, App::Lights, App::Settings];

pub fn about(a: App) -> (&'static str, char, Col, V2) {
    APPS.iter().find(|x| x.0 == a).map_or(("", icon::GEAR, WHITE, V2::default()), |x| (tr(x.1[0], x.1[1]), x.2, x.3, x.4))
}
/// Weekday, day, month and first weekday of the month for a day of the game, which opens on Monday the first of September.
pub fn date(day: u32) -> (usize, u32, usize, usize) {
    let (mut d, mut m) = (day.max(1) - 1, 8);
    loop {
        let n = MONTHS.at(m).1;
        if d < n {
            break;
        }
        d -= n;
        m = (m + 1) % 12;
    }
    let week = weekday(day);
    (week, d + 1, m, (week + 35 - d as usize) % 7)
}
/// Days since Monday.
pub fn weekday(day: u32) -> usize {
    (day.max(1) as usize - 1) % 7
}
pub fn date_line(day: u32) -> String {
    let (w, d, m, _) = date(day);
    let ([dt, de], ([mt, me], _)) = (DAYS.at(w), MONTHS.at(m));
    if tr("t", "e") == "t" { format!("{d} {mt} {dt}") } else { format!("{de}, {d} {me}") }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slide {
    Hue,
    Pace,
    Level,
    Volume,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Site {
    #[default]
    Start,
    Post,
    Store,
    Cars,
    Bank,
    Sky,
    Fiber,
    Modem,
    Guide,
    Farm,
    League,
    Kervan,
    Mandal,
    Lost,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tap {
    Solid,
    /// Anywhere outside an open menu.
    Away,
    Front(App),
    Move(App),
    Stretch(App, bool, bool),
    Least(App),
    Most(App),
    Close(App),
    Bar(App),
    Launch(App),
    Start,
    Quick,
    Calendar,
    Unlock,
    Lock,
    Sleep,
    Halt,
    Slide(Slide),
    Dark,
    Theme(usize),
    /// The laptop's battery saver.
    Saver,
    Glass,
    Tone(usize),
    Wall(usize),
    Wear,
    // Files
    Folder(usize),
    Photo(usize),
    Unphoto,
    Paper(usize),
    DropPhoto(usize),
    // Notes
    Note(usize),
    NewNote,
    DropNote(usize),
    Page,
    // Browser
    Go(Site),
    Back,
    Ahead,
    Reload,
    Address,
    NewTab,
    Jump(Site),
    Show(u32),
    Shoo(u32),
    Clear,
    Essential(usize),
    Space(usize),
    Split,
    Compact,
    Palette,
    Tint(usize),
    Unpeek,
    /// The peeked page becomes a tab, beside the live one if true.
    Expand(bool),
    Order(usize),
    Deal(crate::mall::Deal),
    Subscribe(usize),
    Update(usize),
    Renew,
    Measure,
    // The modem's page: a line to change, a device to pause, the stranger to throw out
    Edit(usize),
    Cancel,
    Keep,
    Device(usize),
    /// Throws out whoever guessed the password.
    Shut,
    Night,
    Leds,
    First,
    Reboot,
    // Programs
    Remove(App),
    Install(App),
    Auto(App),
    // Mail and maps
    Letter(usize),
    Way(V2),
    /// Follow a football club.
    Club(usize),
    Unmark,
    Chart,
    Here,
    // The rest
    Tune(usize),
    /// A piece for the games room.
    Piece(usize),
    // The task manager: a page, a part of the computer, a column to order by and a process
    Leaf(usize),
    Part(usize),
    Column(usize),
    Proc(usize),
    Key(char),
    Plot(usize),
    Again,
    /// A circuit of the racing game.
    Track(usize),
    Glow(usize),
    /// What the ring behind the monitor follows.
    Ring(usize),
    Lit,
    /// A line of the main board's settings; one past the last saves them.
    Board(usize),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Power {
    Off,
    Boot(f32),
    /// The main board's own settings.
    Board,
    Locked,
    /// The PIN is being typed.
    Pin(f32),
    Up,
    Down(f32),
}
#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Move(App, V2),
    Stretch(App, bool, bool),
    Slide(Slide),
    Chart,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Fly {
    #[default]
    None,
    Start,
    Quick,
    Calendar,
}
pub struct Win {
    pub app: App,
    pub r: [f32; 4],
    /// Where to go back to after filling the screen or a half of it.
    was: Option<[f32; 4]>,
    least: bool,
    age: f32,
    pub scroll: f32,
    pub aim: f32,
    pub limit: f32,
    /// Milliseconds its last pictures took to lay out, and the shapes in them.
    pub cost: (f32, usize),
}

impl Win {
    /// Opened a moment ago, so it is still being read.
    pub fn fresh(&self) -> bool {
        self.age < 0.5
    }
    pub fn shown(&self) -> bool {
        !self.least
    }
}

pub struct Desk {
    pub power: Power,
    /// Power, programs and first sign-in of the machine nobody sits at.
    pub away: (Power, Vec<Win>, bool),
    /// The big computer is the one in `power`.
    pub here: bool,
    /// A key was pressed to get through the start-up faster.
    pub hurry: bool,
    /// Chosen line of the board's settings.
    pub aim: usize,
    /// Colours round the edge of the picture, and when they were last looked at.
    pub halo: crate::halo::Halo,
    pub watched: f32,
    pub wins: Vec<Win>,
    pub pointer: V2,
    drag: Option<Drag>,
    fly: Fly,
    pub query: Field,
    hits: Vec<([f32; 4], Tap)>,
    /// Time and place of the last press, for double clicks.
    last: (f32, V2),
    rep: (i32, f32),
    pub time: f32,
    pub said: Option<([&'static str; 2], f32)>,
    was_on: bool,
    /// Bounds of sliders on screen, so a held slider keeps following.
    pub rails: Vec<(Slide, [f32; 4])>,
    pub folder: usize,
    pub photo: Option<usize>,
    pub notes: Vec<PathBuf>,
    pub note: Option<usize>,
    pub page: Field,
    /// Rows of the page as laid out, as character ranges.
    pub rows: Vec<(usize, usize)>,
    pub place: Option<V2>,
    dirty: f32,
    pub web: Web,
    pub frost: Frost,
    pub letter: Option<usize>,
    pub calc: Calc,
    pub lines: VecDeque<(String, bool)>,
    pub prompt: Field,
    pub history: Vec<String>,
    pub recall: usize,
    pub mines: Mines,
    pub snake: Snake,
    pub race: Race,
    pub chart: (V2, f32),
    /// Frame times in milliseconds, newest last.
    pub laps: VecDeque<f32>,
    pub load: (u32, u32, u32, f32),
    /// Loudness heard over the last seconds.
    pub loud: VecDeque<f32>,
    pub shots: Vec<u32>,
    pub shot_day: u32,
    pub taken: usize,
    /// The button that starts a race was pressed.
    pub restart: bool,
    pub turn: usize,
    /// The line being changed on the modem's page.
    pub form: Option<crate::modem::Form>,
    /// A program coming down from the net.
    pub fetch: Option<crate::programs::Fetch>,
    /// How hard the laptop and the big computer work.
    pub pulse: [crate::vitals::Vitals; 2],
    pub panel: crate::manager::Panel,
    /// Signing in for the first time since it was switched on.
    pub fresh: bool,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            power: Power::Off,
            away: (Power::Off, Vec::new(), true),
            here: false,
            hurry: false,
            aim: 0,
            halo: Default::default(),
            watched: 0.0,
            wins: Vec::new(),
            pointer: v2(W * 0.5, H * 0.5),
            drag: None,
            fly: Fly::None,
            query: Field::default(),
            hits: Vec::new(),
            last: (0.0, V2::default()),
            rep: (0, 0.0),
            time: 9.0,
            said: None,
            was_on: false,
            rails: Vec::new(),
            folder: 0,
            photo: None,
            notes: Vec::new(),
            note: None,
            page: Field::default(),
            rows: Vec::new(),
            place: None,
            dirty: 0.0,
            web: Web::default(),
            frost: Frost::default(),
            letter: None,
            calc: Calc::default(),
            lines: VecDeque::new(),
            prompt: Field::default(),
            history: Vec::new(),
            recall: 0,
            mines: Mines::fresh(),
            snake: Snake::fresh(1),
            race: Race::default(),
            chart: (V2::default(), 0.25),
            laps: VecDeque::new(),
            load: (0, 0, 0, 1.0),
            loud: VecDeque::new(),
            shots: Vec::new(),
            shot_day: 0,
            taken: 0,
            restart: false,
            turn: 0,
            form: None,
            fetch: None,
            pulse: Default::default(),
            panel: Default::default(),
            fresh: true,
        }
    }
}

/// Draws one surface and records what can be clicked on it.
pub struct Pen<'a> {
    pub u: &'a mut Ui,
    hits: &'a mut Vec<([f32; 4], Tap)>,
    rails: &'a mut Vec<(Slide, [f32; 4])>,
    pub look: Look,
    pub pointer: V2,
    /// Visible part of the surface; nothing outside it shows or reacts.
    pub area: [f32; 4],
    pub y: f32,
}
pub fn within(p: V2, [x, y, w, h]: [f32; 4]) -> bool {
    p.x >= x && p.x < x + w && p.y >= y && p.y < y + h
}
impl Pen<'_> {
    pub fn left(&self) -> f32 {
        self.area[0]
    }
    pub fn wide(&self) -> f32 {
        self.area[2]
    }
    pub fn view(&mut self, r: [f32; 4]) {
        let [x, y, w, h] = r;
        let (x1, y1) = ((x + w).min(W), (y + h).min(H));
        let (x, y) = (x.max(0.0), y.max(0.0));
        self.area = r;
        self.u.clip(Some([x, y, x1 - x, y1 - y]));
    }
    pub fn tap(&mut self, r: [f32; 4], t: Tap) -> bool {
        let [x, y, w, h] = self.area;
        let (x0, y0) = (r[0].max(x), r[1].max(y));
        let (x1, y1) = ((r[0] + r[2]).min(x + w), (r[1] + r[3]).min(y + h));
        if x1 <= x0 || y1 <= y0 {
            return false;
        }
        let cut = [x0, y0, x1 - x0, y1 - y0];
        self.hits.push((cut, t));
        within(self.pointer, cut)
    }
    /// Shortens text with an ellipsis until it fits.
    pub fn cut(&self, f: Font, s: &str, room: f32) -> String {
        if self.u.measure(f, s) <= room {
            return s.into();
        }
        let mut s = s.to_string();
        while self.u.measure(f, &s) > room - 9.0 && s.pop().is_some() {}
        format!("{}…", s.trim_end())
    }
    pub fn heading(&mut self, s: &str) {
        let c = self.look.ink;
        self.u.text(Font::Head, self.left() + 22.0, self.y + 6.0, s, c);
        self.y += 48.0;
    }
    pub fn label(&mut self, s: &str) {
        let c = self.look.dim;
        self.u.text(Font::Small, self.left() + 24.0, self.y + 4.0, s, c);
        self.y += 26.0;
    }
    pub fn text(&mut self, f: Font, x: f32, w: f32, s: &str, c: Col) {
        for l in self.u.wrap(f, s, w) {
            self.u.text(f, x, self.y, &l, c);
            self.y += self.u.line_height(f);
        }
    }
    pub fn card(&mut self, r: [f32; 4]) {
        let (c, l) = (self.look.card, self.look.line);
        let [x, y, w, h] = r;
        self.u.round([x - 1.0, y - 1.0, w + 2.0, h + 2.0], 9.0, l);
        self.u.round(r, 8.0, c);
    }
    pub fn row(&mut self, badge: (char, Col), title: &str, sub: &str, end: (&str, Col), tap: Option<Tap>) {
        let r = [self.left() + 18.0, self.y, self.wide() - 36.0, 54.0];
        let over = tap.is_some_and(|t| self.tap(r, t));
        self.card(r);
        let [x, y, w, h] = r;
        let Look { ink, dim, .. } = self.look;
        if over {
            self.u.round(r, 8.0, fade(ink, 0.06));
        }
        self.u.round([x + 10.0, y + 10.0, 34.0, 34.0], 8.0, badge.1);
        self.u.icon(v2(x + 27.0, y + 27.0), badge.0, 0.74, WHITE);
        let e = self.u.measure(Font::Label, end.0);
        let room = w - 54.0 - e - 24.0;
        let (title, sub) = (self.cut(Font::Label, title, room), self.cut(Font::Small, sub, room));
        self.u.text(Font::Label, x + 54.0, y + if sub.is_empty() { 16.0 } else { 7.0 }, &title, ink);
        self.u.text(Font::Small, x + 54.0, y + 28.0, &sub, dim);
        self.u.text(Font::Label, x + w - 14.0 - e, y + 16.0, end.0, end.1);
        self.y += h + 7.0;
    }
    pub fn button(&mut self, r: [f32; 4], s: &str, main: bool, tap: Option<Tap>) {
        let over = tap.is_some_and(|t| self.tap(r, t));
        let [x, y, w, h] = r;
        let Look { ink, tone, .. } = self.look;
        let col = match (main, tap.is_some()) {
            (_, false) => fade(ink, 0.14),
            (true, _) => tone,
            _ => fade(ink, 0.09),
        };
        self.u.round(r, 5.0, col);
        if over {
            self.u.round(r, 5.0, fade(if main { WHITE } else { ink }, 0.12));
        }
        let c = if main && tap.is_some() && !self.look.dark {
            WHITE
        } else if main && tap.is_some() {
            [14, 16, 18, 255]
        } else {
            ink
        };
        let s = self.cut(Font::Label, s, w - 10.0);
        self.u.mid(Font::Label, x + w * 0.5, y + h * 0.5 - 11.0, &s, if tap.is_some() { c } else { fade(c, 0.5) });
    }
    pub fn slider(&mut self, [x, y, w]: [f32; 3], v: f32, s: Slide) {
        self.tap([x - 8.0, y - 13.0, w + 16.0, 26.0], Tap::Slide(s));
        self.rails.push((s, [x, y, w, 0.0]));
        let Look { ink, tone, card, .. } = self.look;
        if s == Slide::Hue {
            let n = 48;
            for i in 0..n {
                let c = rig::spectrum(i as f32 / n as f32) * 255.0;
                self.u.rect(x + w * i as f32 / n as f32, y - 3.0, w / n as f32 + 0.5, 6.0, [c.x as u8, c.y as u8, c.z as u8, 255]);
            }
        } else {
            self.u.round([x, y - 2.0, w, 4.0], 2.0, fade(ink, 0.3));
            self.u.round([x, y - 2.0, (w * v).max(4.0), 4.0], 2.0, tone);
        }
        let k = x + w * v;
        self.u.round([k - 10.0, y - 10.0, 20.0, 20.0], 10.0, fade(ink, 0.22));
        self.u.round([k - 9.0, y - 9.0, 18.0, 18.0], 9.0, card);
        self.u.round([k - 5.5, y - 5.5, 11.0, 11.0], 5.5, tone);
    }
    pub fn switch(&mut self, badge: char, title: &str, sub: &str, on: bool, t: Tap) {
        let tone = self.look.tone;
        self.row((badge, if on { TONES[0] } else { [120, 126, 136, 255] }), title, sub, ("", WHITE), Some(t));
        let (x, y) = (self.left() + self.wide() - 78.0, self.y - 61.0 + 17.0);
        self.u.round([x, y, 40.0, 20.0], 10.0, if on { tone } else { fade(self.look.dim, 0.7) });
        self.u.round([x + if on { 23.0 } else { 4.0 }, y + 4.0, 12.0, 12.0], 6.0, if on { self.look.card } else { WHITE });
    }
    /// A floating sheet of glass that nothing behind it can be reached through.
    pub fn panel(&mut self, r: [f32; 4]) {
        let [x, y, w, h] = r;
        for k in 0..5 {
            let s = k as f32 * 4.0;
            self.u.round([x - s, y - s + 5.0, w + s * 2.0, h + s * 2.0], 10.0 + s, [0, 0, 0, 14]);
        }
        let (dark, glass) = (self.look.dark, self.look.acrylic);
        self.u.round([x - 1.0, y - 1.0, w + 2.0, h + 2.0], 10.0, if dark { [84, 88, 94, 255] } else { [196, 201, 208, 255] });
        self.u.pane(r, 9.0, glass, self.look.veil(glass, if dark { [40, 43, 48, 255] } else { [246, 247, 249, 255] }, if dark { 172 } else { 164 }));
        self.tap(r, Tap::Solid);
    }
    /// One line of editable text with its caret.
    pub fn field(&mut self, r: [f32; 4], f: &Field, hint: &str, live: bool, time: f32) {
        let [x, y, w, h] = r;
        let Look { ink, dim, tone, card, line, .. } = self.look;
        self.u.round([x - 1.0, y - 1.0, w + 2.0, h + 2.0], 5.0, if live { tone } else { line });
        self.u.round(r, 4.0, card);
        let ty = y + h * 0.5 - 11.0;
        if f.text.is_empty() {
            self.u.text(Font::Label, x + 12.0, ty, hint, fade(dim, 0.8));
        }
        let mut s = f.text.as_str();
        while self.u.measure(Font::Label, s) > w - 24.0 {
            s = s.get(s.chars().next().map_or(1, char::len_utf8)..).unwrap_or("");
        }
        self.u.text(Font::Label, x + 12.0, ty, s, ink);
        if live && (time * 1.8).fract() < 0.55 {
            let hidden = f.count() - s.chars().count();
            let left: String = s.chars().take(f.caret.saturating_sub(hidden)).collect();
            let k = self.u.measure(Font::Label, &left);
            self.u.rect(x + 12.0 + k, y + 7.0, 1.4, h - 14.0, ink);
        }
    }
}

impl Desk {
    fn win(&mut self, a: App) -> Option<&mut Win> {
        self.wins.iter_mut().find(|w| w.app == a)
    }
    /// The window that has the keyboard.
    pub fn top(&self) -> Option<App> {
        self.wins.iter().rev().find(|w| !w.least).map(|w| w.app)
    }
    fn front(&mut self, a: App) {
        if let Some(i) = self.wins.iter().position(|w| w.app == a) {
            let mut w = self.wins.remove(i);
            w.least = false;
            self.wins.push(w);
        }
    }
    pub fn launch(&mut self, a: App, g: &Game) {
        self.fly = Fly::None;
        // Asked for a program that has been removed, the system shows where to get it back.
        let a = if g.rig.shelf.has(a) { a } else { App::Programs };
        self.opened(a, g);
        if self.wins.iter().any(|w| w.app == a) {
            self.front(a);
            return;
        }
        let size = about(a).3;
        let n = self.wins.len() as f32;
        let at = v2(((W - size.x) * 0.5 + (n % 5.0 - 1.0) * 34.0).max(8.0), ((H - BAR - size.y) * 0.5 + (n % 4.0 - 1.0) * 26.0).max(6.0));
        let r = [at.x, at.y, size.x, size.y];
        // The racing game takes the whole screen where it runs.
        let (r, was) = if a == App::Race && g.at_tower() { ([0.0, 0.0, W, H - BAR], Some(r)) } else { (r, None) };
        self.wins.push(Win { app: a, r, was, least: false, age: 0.0, scroll: 0.0, aim: 0.0, limit: 0.0, cost: (0.0, 0) });
    }
    pub fn close(&mut self, a: App) {
        if a == App::Notes {
            self.keep_note();
        }
        self.wins.retain(|w| w.app != a);
    }
    pub fn top_of_page(&mut self, a: App) {
        if let Some(w) = self.win(a) {
            (w.scroll, w.aim) = (0.0, 0.0);
        }
    }
    pub fn touch_note(&mut self) {
        self.dirty = 1.5;
    }
    /// True on the first press and then steadily while the key stays down.
    fn struck(&mut self, input: &Input, k: i32, dt: f32) -> bool {
        if input.key(k) {
            self.rep = (k, 0.42);
            return true;
        }
        if self.rep.0 != k || !input.holding(k) {
            return false;
        }
        self.rep.1 -= dt;
        if self.rep.1 < 0.0 {
            self.rep.1 = 0.035;
            return true;
        }
        false
    }
    fn typing(&mut self) -> Option<(&mut Field, usize)> {
        if self.fly == Fly::Start {
            return Some((&mut self.query, 40));
        }
        match self.top()? {
            App::Notes if self.note.is_some() => Some((&mut self.page, 4000)),
            App::Web if self.web.asking() => self.web.typing().map(|a| (a, 60)),
            App::Web => self.form.as_mut().map(|f| (&mut f.text, 24)),
            App::Prompt => Some((&mut self.prompt, 90)),
            _ => None,
        }
    }

    /// Takes the buttons while somebody sits at the laptop.
    pub fn update(&mut self, g: &mut Game, input: &mut Input, set: &mut Settings, album: &mut Album, dt: f32) {
        self.time += dt;
        if let Some(s) = &mut self.said {
            s.1 -= dt;
        }
        self.said.take_if(|s| s.1 <= 0.0);
        if self.dirty > 0.0 {
            self.dirty -= dt;
            if self.dirty <= 0.0 {
                self.keep_note();
            }
        }
        self.change_seat(g.rig.tower);
        if self.was_on && !g.rig.on {
            self.keep_note();
            self.drag = None;
            self.fly = Fly::None;
        }
        if g.rig.on && !self.was_on {
            album.load();
            if self.power == Power::Off && !self.starved(g) {
                self.switch_on();
            }
        }
        self.was_on = g.rig.on;
        g.rig.motor = None;
        self.run_supply(g, dt);
        self.run_power(g, dt);
        self.run_vitals(g, dt);
        self.follow_picture(g, dt);
        if !g.rig.on {
            return;
        }
        self.run_fetch(g, dt);
        Self::follow_sun(g);
        self.browse(dt, g.rig.compact);
        for w in &mut self.wins {
            w.age += dt;
            w.aim = w.aim.clamp(0.0, w.limit.max(0.0));
            w.scroll = damp(w.scroll, w.aim, 18.0, dt);
        }
        self.keep_time(g, dt);
        if g.rig.ease < 1.0 {
            input.sleep(false);
            return;
        }
        let (mouse, pad) = input.steer();
        self.pointer += mouse * 0.85 + v2(pad.x, -pad.y) * (640.0 * dt);
        self.pointer = v2(self.pointer.x.clamp(1.0, W - 2.0), self.pointer.y.clamp(1.0, H - 2.0));
        if input.key(0x1B) || input.pad_key(0x2000) {
            self.escape(g);
        } else if self.power == Power::Locked && (input.key(0x0D) || input.key(0x20)) {
            self.act(g, set, album, Tap::Unlock);
        } else if self.power == Power::Up {
            self.keys(g, set, input, dt);
        } else {
            self.early_keys(g, input);
        }
        self.mouse(g, set, album, input);
        self.league(g, input, dt);
        input.sleep(false);
    }
    /// Whether the racing game is in front and the machine can run it.
    pub fn racing(&self, g: &Game) -> bool {
        g.at_tower() && self.power == Power::Up && self.fly == Fly::None && self.top() == Some(App::Race)
    }
    fn league(&mut self, g: &mut Game, input: &Input, dt: f32) {
        if !self.racing(g) {
            return;
        }
        let key = |a: i32, b: i32| f32::from(input.holding(a) || input.holding(b));
        let (lt, rt) = input.triggers().unwrap_or_default();
        let stick = input.pad.map_or(0.0, |p| f32::from(p.lx) / 32767.0);
        let h = Hands {
            gas: key(0x57, 0x26).max(rt),
            brake: key(0x53, 0x28).max(key(0x20, 0x20)).max(lt),
            steer: (key(0x44, 0x27) - key(0x41, 0x25) + if stick.abs() > 0.15 { stick } else { 0.0 }).clamp(-1.0, 1.0),
            start: input.key(0x0D) || self.restart,
            again: input.key(0x52),
            view: input.key(0x43),
        };
        self.restart = false;
        if self.race.step(h, dt) {
            g.rig.wins += u32::from(self.race.place() == 1);
            if let Some(lap) = g.rig.lap.get_mut(self.race.track) {
                *lap = if *lap > 0.0 { lap.min(self.race.best) } else { self.race.best };
            }
        }
        g.rig.motor = Some(self.race.motor());
    }
    fn escape(&mut self, g: &mut Game) {
        if self.fly != Fly::None {
            self.fly = Fly::None;
        } else if self.power != Power::Up || self.top() != Some(App::Web) || !(self.web.back_out() || self.form.take().is_some()) {
            g.rig.on = false;
        }
    }
    fn mouse(&mut self, g: &mut Game, set: &mut Settings, album: &mut Album, input: &Input) {
        let p = self.pointer;
        if input.wheel != 0 && self.power == Power::Up {
            let step = input.wheel as f32;
            if let Some(w) = self.wins.iter_mut().rev().find(|w| !w.least && within(p, w.r)) {
                if w.app == App::Maps {
                    self.chart.1 = (self.chart.1 * 1.25f32.powf(step)).clamp(0.02, 1.6);
                } else if w.app == App::Web {
                    self.web.wheel(p, step);
                } else {
                    w.aim = (w.aim - step * 84.0).clamp(0.0, w.limit.max(0.0));
                }
            }
        }
        let press = input.key(MOUSE) || input.pad_key(0x1000);
        let under = self.hits.iter().rev().find(|h| within(p, h.0)).map(|h| h.1);
        if press {
            let twice = self.time - self.last.0 < 0.4 && (p - self.last.1).len() < 6.0;
            self.last = if twice { (0.0, p) } else { (self.time, p) };
            // A press inside a window brings it forward before doing anything else.
            if let Some(a) = self.wins.iter().rev().find(|w| !w.least && within(p, w.r)).map(|w| w.app)
                && self.fly == Fly::None
                && p.y < H - BAR
                && self.power == Power::Up
            {
                self.front(a);
            }
            if self.fly == Fly::None && self.top() == Some(App::Web) {
                self.web.press(p, under);
            }
            match under {
                Some(Tap::Move(a)) if twice => self.act(g, set, album, Tap::Most(a)),
                Some(Tap::Move(a)) => {
                    if let Some(w) = self.win(a) {
                        let mut off = p - v2(w.r[0], w.r[1]);
                        if let Some(old) = w.was.take() {
                            off.x = off.x / w.r[2] * old[2];
                            w.r = [p.x - off.x, p.y - off.y, old[2], old[3]];
                        }
                        self.drag = Some(Drag::Move(a, off));
                    }
                }
                Some(Tap::Stretch(a, x, y)) => self.drag = Some(Drag::Stretch(a, x, y)),
                Some(Tap::Slide(s)) => self.drag = Some(Drag::Slide(s)),
                Some(Tap::Chart) => self.drag = Some(Drag::Chart),
                Some(t) => {
                    if !matches!(t, Tap::Front(_) | Tap::Solid | Tap::Page) {
                        audio::ui(Snd::Tick);
                    }
                    self.act(g, set, album, t);
                }
                None => self.fly = Fly::None,
            }
        }
        if input.key(MOUSE + 1) {
            match under {
                Some(Tap::Plot(k)) => self.mines.flag(k),
                Some(Tap::Chart) => self.mark_chart(g),
                Some(Tap::Go(s) | Tap::Jump(s)) if self.top() == Some(App::Web) => self.web.look_at(s),
                _ => {}
            }
        }
        let held = input.holding(MOUSE);
        match self.drag {
            Some(Drag::Move(a, off)) => {
                if let Some(w) = self.win(a) {
                    w.r[0] = (p.x - off.x).clamp(60.0 - w.r[2], W - 60.0);
                    w.r[1] = (p.y - off.y).clamp(0.0, H - BAR - HEAD);
                    if !held {
                        let snap = if p.y < 4.0 {
                            Some([0.0, 0.0, W, H - BAR])
                        } else if p.x < 4.0 {
                            Some([0.0, 0.0, W * 0.5, H - BAR])
                        } else if p.x > W - 5.0 {
                            Some([W * 0.5, 0.0, W * 0.5, H - BAR])
                        } else {
                            None
                        };
                        if let Some(to) = snap {
                            let r = w.r;
                            w.was = Some([r[0].clamp(8.0, W - 120.0), r[1].max(20.0), r[2], r[3]]);
                            w.r = to;
                        }
                    }
                }
            }
            Some(Drag::Stretch(a, x, y)) => {
                if let Some(w) = self.win(a) {
                    if x {
                        w.r[2] = (p.x - w.r[0]).max(300.0);
                    }
                    if y {
                        w.r[3] = (p.y - w.r[1]).clamp(240.0, H - BAR - w.r[1]);
                    }
                    w.was = None;
                }
            }
            Some(Drag::Slide(s)) => {
                if let Some((_, r)) = self.rails.iter().rev().find(|r| r.0 == s) {
                    let v = ((p.x - r[0]) / r[2]).clamp(0.0, 1.0);
                    match s {
                        Slide::Hue => g.rig.hue = v,
                        Slide::Pace => g.rig.pace = v,
                        Slide::Level => g.rig.level = v,
                        Slide::Volume => set.volume[0] = v,
                    }
                }
            }
            Some(Drag::Chart) => {
                let (mouse, _) = input.steer();
                self.chart.0 -= mouse * (0.85 / self.chart.1);
            }
            None => {}
        }
        if !held {
            self.drag = None;
        }
    }
    fn keys(&mut self, g: &mut Game, set: &mut Settings, input: &Input, dt: f32) {
        if self.fly == Fly::None && self.top() == Some(App::Race) {
            return;
        }
        let loud = g.has_gear(KEYBOARD);
        if !input.typed.is_empty() {
            audio::ui(if loud { Snd::Click } else { Snd::Tick });
            input.typed.chars().for_each(|c| g.rig.strike(c));
        }
        let struck = [0x08, 0x2E, 0x25, 0x27, 0x26, 0x28].map(|k| self.struck(input, k, dt));
        let [back, del, left, right, up, down] = struck;
        let enter = input.key(0x0D);
        if back || enter {
            g.rig.strike(' ');
        }
        if self.fly == Fly::None && self.top() == Some(App::Web) && input.holding(0x11) {
            for k in [0x54, 0x57, 0x4C, 0x53, 0x52, 0x09, 0x31, 0x32, 0x33] {
                if input.key(k) {
                    self.web.chord(g, k);
                }
            }
            return;
        }
        let page = self.fly != Fly::Start && self.top() == Some(App::Notes);
        if let Some((f, limit)) = self.typing() {
            f.insert(&input.typed, limit);
            if back || del {
                f.erase(back);
            }
            f.step(i32::from(right) - i32::from(left));
            if input.key(0x24) {
                f.caret = 0;
            }
            if input.key(0x23) {
                f.caret = f.count();
            }
            if page {
                if enter {
                    f.insert("\n", limit);
                }
                if up || down {
                    self.climb(if up { -1 } else { 1 });
                }
                if !input.typed.is_empty() || back || del || enter {
                    self.touch_note();
                }
                return;
            }
        }
        if self.fly == Fly::Start {
            if enter && let Some(a) = self.found(g).first().copied() {
                self.query = Field::default();
                self.launch(a, g);
            }
            return;
        }
        match self.top() {
            Some(App::Web) if enter && self.form.is_some() && !self.web.asking() => self.modem_act(g, Tap::Keep),
            Some(App::Web) if enter => self.web.answer(),
            Some(App::Web) if up || down => self.web.choose(up),
            Some(App::Prompt) => {
                if enter {
                    self.command(g, set);
                } else if up || down {
                    self.recollect(up);
                }
            }
            Some(App::Calc) => {
                for c in input.typed.chars() {
                    self.calc.press(match c {
                        '*' | 'x' => '×',
                        '/' => '÷',
                        '.' => ',',
                        'c' => 'C',
                        c => c,
                    });
                }
                if back {
                    self.calc.press('←');
                }
                if enter {
                    self.calc.press('=');
                }
            }
            Some(App::Snake) => {
                for (on, d) in [(up || input.key(0x57), (0, -1)), (down || input.key(0x53), (0, 1)), (left || input.key(0x41), (-1, 0)), (right || input.key(0x44), (1, 0))] {
                    if on {
                        self.snake.steer(d);
                    }
                }
                if enter && self.snake.dead {
                    self.snake = Snake::fresh(g.tick);
                }
            }
            _ => {}
        }
    }
    /// Programs matching what was typed in the start menu.
    fn found(&self, g: &Game) -> Vec<App> {
        let q = upper(self.query.text.trim());
        APPS.iter().filter(|a| g.rig.shelf.has(a.0)).filter(|a| q.is_empty() || upper(tr(a.1[0], a.1[1])).contains(&q)).map(|a| a.0).collect()
    }

    fn act(&mut self, g: &mut Game, set: &mut Settings, album: &mut Album, t: Tap) {
        let toggle = |now: Fly, f: Fly| if now == f { Fly::None } else { f };
        if !matches!(t, Tap::Solid | Tap::Start | Tap::Quick | Tap::Calendar | Tap::Dark | Tap::Theme(_) | Tap::Glass | Tap::Wear | Tap::Lit | Tap::Tune(_)) {
            self.fly = Fly::None;
        }
        match t {
            Tap::Solid | Tap::Away | Tap::Front(_) | Tap::Move(_) | Tap::Stretch(..) | Tap::Slide(_) | Tap::Chart => {}
            Tap::Least(a) => {
                if let Some(w) = self.win(a) {
                    w.least = true;
                }
            }
            Tap::Most(a) => {
                if let Some(w) = self.win(a) {
                    match w.was.take() {
                        Some(r) => w.r = r,
                        None => {
                            w.was = Some(w.r);
                            w.r = [0.0, 0.0, W, H - BAR];
                        }
                    }
                }
            }
            Tap::Close(a) => self.close(a),
            Tap::Bar(a) => {
                let shown = self.top() == Some(a);
                match self.win(a) {
                    Some(w) if shown => w.least = true,
                    Some(_) => self.front(a),
                    None => self.launch(a, g),
                }
            }
            Tap::Launch(a) => self.launch(a, g),
            Tap::Start => {
                self.query = Field::default();
                self.fly = toggle(self.fly, Fly::Start);
            }
            Tap::Quick => self.fly = toggle(self.fly, Fly::Quick),
            Tap::Calendar => self.fly = toggle(self.fly, Fly::Calendar),
            Tap::Saver => g.mains.laptop.saver = !g.mains.laptop.saver,
            Tap::Unlock => self.power = Power::Pin(0.0),
            Tap::Board(k) => self.board_act(g, k),
            Tap::Lock => self.power = Power::Locked,
            Tap::Sleep => {
                self.power = Power::Locked;
                g.rig.on = false;
            }
            Tap::Halt => {
                self.keep_note();
                self.wins.clear();
                (self.power, self.fresh) = (Power::Down(0.0), true);
            }
            Tap::Dark => g.rig.theme = usize::from(!g.rig.dark),
            Tap::Theme(k) => g.rig.theme = k,
            Tap::Glass => g.rig.glass = !g.rig.glass,
            Tap::Tone(k) => g.rig.tone = k,
            Tap::Wall(k) => {
                g.rig.wall = k;
                g.rig.photo.clear();
            }
            Tap::Paper(i) => g.rig.photo = album.list.get(i).map(crate::photo::Shot::name).unwrap_or_default(),
            Tap::DropPhoto(i) => {
                if let Some(n) = album.remove(i) {
                    for p in [&mut g.rig.photo, &mut g.cell.photo] {
                        if *p == n {
                            p.clear();
                        }
                    }
                }
                self.photo = None;
            }
            Tap::Wear => g.rig.worn = !g.rig.worn && g.rig.owned.at(HEADSET),
            t => self.work(g, set, t),
        }
    }

    /// Shows the desktop, with the programs that start by themselves if the machine was off.
    pub fn enter(&mut self, g: &Game) {
        self.power = Power::Up;
        if std::mem::take(&mut self.fresh) {
            let list: Vec<App> = g.rig.shelf.starts().collect();
            list.into_iter().for_each(|a| self.launch(a, g));
        }
        audio::ui(Snd::Switch);
    }

    #[cfg(feature = "probe")]
    pub fn probe_press(&mut self, g: &mut Game, set: &mut Settings, album: &mut Album, what: &str) {
        match self.hits.iter().rev().map(|h| h.1).find(|t| format!("{t:?}") == what) {
            Some(t) => self.act(g, set, album, t),
            None => println!("  nothing to press: {what}"),
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe(&mut self, g: &Game, page: usize, site: usize) {
        self.power = Power::Up;
        self.wins.clear();
        self.fly = [Fly::Start, Fly::Quick, Fly::Calendar].get(page.wrapping_sub(20)).copied().unwrap_or_default();
        if let Some(a) = APPS.get(page) {
            self.launch(a.0, g);
        }
        self.web.visit(
            [Site::Start, Site::Post, Site::Store, Site::Cars, Site::Bank, Site::Sky, Site::Fiber, Site::Guide, Site::Farm, Site::Lost, Site::Modem, Site::League, Site::Kervan, Site::Mandal]
                .get(site)
                .copied()
                .unwrap_or(Site::Start),
        );
    }

    pub fn draw(&mut self, u: &mut Ui, g: &Game, set: &Settings, atlas: &Atlas, album: &Album) {
        let mut hits = std::mem::take(&mut self.hits);
        let mut rails = std::mem::take(&mut self.rails);
        hits.clear();
        rails.clear();
        let look = Look::of(g, &self.frost);
        let from = u.batch.verts.len();
        let mut p = Pen { u, hits: &mut hits, rails: &mut rails, look, pointer: self.pointer, area: [0.0, 0.0, W, H], y: 0.0 };
        let all = [0.0, 0.0, W, H];
        p.view(all);
        match self.power {
            Power::Off | Power::Boot(_) | Power::Board | Power::Down(_) => self.draw_power(&mut p, g),
            Power::Locked | Power::Pin(_) => {
                wallpaper(p.u, g, album);
                p.u.rect(0.0, 0.0, W, H, [6, 10, 16, 70]);
                p.u.mid(Font::Clock, W * 0.5, 104.0, &g.stamp(), WHITE);
                p.u.mid(Font::Text, W * 0.5, 178.0, &date_line(g.day), WHITE);
                p.u.round([W * 0.5 - 40.0, 424.0, 80.0, 80.0], 40.0, [255, 255, 255, 44]);
                p.u.icon(v2(W * 0.5, 464.0), icon::PERSON, 1.5, WHITE);
                p.u.mid(Font::Head, W * 0.5, 514.0, "Selim", WHITE);
                let r = [W * 0.5 - 86.0, 562.0, 172.0, 36.0];
                if let Power::Pin(t) = self.power {
                    for k in 0..4 {
                        let c = v2(W * 0.5 + (k as f32 - 1.5) * 24.0, 580.0);
                        p.u.disc(c, 6.0, if t > 0.08 + k as f32 * 0.14 { WHITE } else { [255, 255, 255, 70] });
                    }
                } else {
                    let over = p.tap(r, Tap::Unlock);
                    p.u.round(r, 6.0, [255, 255, 255, if over { 84 } else { 52 }]);
                    p.u.mid(Font::Label, W * 0.5, 569.0, tr("Oturum aç", "Sign in"), WHITE);
                }
            }
            Power::Up => {
                self.lower(&mut p, g, set, atlas, album);
                p.view(all);
                if self.fly != Fly::None {
                    p.tap(all, Tap::Away);
                }
                self.bar(&mut p, g);
                match self.fly {
                    Fly::Start => self.start(&mut p, g, album),
                    Fly::Quick => {
                        let words = (!self.here).then(|| self.cell_words(g));
                        quick(&mut p, g, set, words.as_deref());
                    }
                    Fly::Calendar => calendar(&mut p, g),
                    Fly::None => {}
                }
                self.notices(&mut p, g);
            }
        }
        p.view(all);
        self.watch(u, from, g, album);
        let mut p = Pen { u, hits: &mut hits, rails: &mut rails, look, pointer: self.pointer, area: all, y: 0.0 };
        p.view(all);
        if g.rig.on && !matches!(self.power, Power::Off | Power::Boot(_) | Power::Down(_)) {
            arrow(p.u, self.pointer);
        }
        u.clip(None);
        self.hits = hits;
        self.rails = rails;
    }

    /// The desktop and its windows, without what lies over them.
    fn lower(&mut self, p: &mut Pen, g: &Game, set: &Settings, atlas: &Atlas, album: &Album) {
        wallpaper(p.u, g, album);
        self.icons(p, g);
        for i in 0..self.wins.len() {
            self.window(p, i, g, set, atlas, album);
        }
    }
    /// The same for the blurred picture, where nothing can be pressed.
    pub fn under(&mut self, u: &mut Ui, g: &Game, set: &Settings, atlas: &Atlas, album: &Album) {
        let look = Look::of(g, &self.frost);
        let (mut hits, mut rails) = (Vec::new(), Vec::new());
        let mut p = Pen { u, hits: &mut hits, rails: &mut rails, look, pointer: self.pointer, area: [0.0, 0.0, W, H], y: 0.0 };
        p.view([0.0, 0.0, W, H]);
        self.lower(&mut p, g, set, atlas, album);
        u.clip(None);
    }
    /// Whether one of the shops is open in the browser.
    pub fn shopping(&self, g: &Game) -> bool {
        g.rig.on && self.wins.iter().any(|w| w.app == App::Web) && [Site::Kervan, Site::Mandal, Site::Cars].into_iter().any(|s| self.web.shows(s))
    }
    pub fn running(&self) -> bool {
        self.power == Power::Up
    }

    fn icons(&self, p: &mut Pen, g: &Game) {
        for (i, a) in [App::Files, App::Web, App::Mail, App::Mines, App::Snake, App::Race].into_iter().filter(|a| g.rig.shelf.has(*a)).enumerate() {
            let (name, sign, col, _) = about(a);
            let r = [14.0, 14.0 + i as f32 * 92.0, 86.0, 84.0];
            if p.tap(r, Tap::Launch(a)) {
                p.u.round(r, 5.0, [255, 255, 255, 40]);
            }
            badge(p.u, v2(r[0] + 43.0, r[1] + 32.0), 40.0, sign, col);
            if g.rig.dark || !g.rig.photo.is_empty() {
                p.u.center(Font::Small, r[0] + 43.0, r[1] + 59.0, name, WHITE);
            } else {
                p.u.mid(Font::Small, r[0] + 43.0, r[1] + 59.0, name, p.look.ink);
            }
            if a == App::Mail && g.unread() > 0 {
                bubble(p.u, v2(r[0] + 62.0, r[1] + 14.0), g.unread());
            }
        }
    }

    fn window(&mut self, p: &mut Pen, i: usize, g: &Game, set: &Settings, atlas: &Atlas, album: &Album) {
        let top = self.top();
        let Some(w) = self.wins.get(i).filter(|w| !w.least) else { return };
        let (a, age, scroll, full) = (w.app, w.age, w.scroll, w.was.is_some());
        let mut r = w.r;
        r[1] += (1.0 - (age * 6.0).min(1.0)).powi(3) * 26.0;
        let [x, y, ww, h] = r;
        let live = top == Some(a);
        let Look { ink, dim, page, dark, .. } = p.look;
        p.view([0.0, 0.0, W, H - BAR]);
        for k in 0..5 {
            let s = k as f32 * 4.0;
            p.u.round([x - s, y - s + 5.0, ww + s * 2.0, h + s * 2.0], 9.0 + s, [0, 0, 0, if live { 15 } else { 8 }]);
        }
        let edge = if full { 0.5 } else { 9.0 };
        p.u.round([x - 1.0, y - 1.0, ww + 2.0, h + 2.0], edge + 1.0, if dark { [84, 88, 94, 255] } else { [176, 182, 190, 255] });
        if a == App::Web {
            self.browser_ground(p.u, g, r, edge, p.look);
        } else {
            p.u.pane(r, edge, p.look.mica, p.look.veil(p.look.mica, page, if dark { 178 } else { 170 }));
        }
        p.tap(r, Tap::Front(a));
        if !full {
            p.tap([x + ww - 5.0, y + HEAD, 10.0, h - HEAD], Tap::Stretch(a, true, false));
            p.tap([x, y + h - 5.0, ww, 10.0], Tap::Stretch(a, false, true));
            p.tap([x + ww - 14.0, y + h - 14.0, 20.0, 20.0], Tap::Stretch(a, true, true));
        }
        p.tap([x, y, ww, HEAD], Tap::Move(a));
        // The browser fills its head with its own buttons.
        if a != App::Web {
            let (name, sign, col, _) = about(a);
            badge(p.u, v2(x + 20.0, y + HEAD * 0.5), 18.0, sign, col);
            p.u.text(Font::Small, x + 37.0, y + 8.0, name, if live { ink } else { dim });
        }
        for (k, (s, t)) in [(icon::LEAST, Tap::Least(a)), (if full { icon::LESS } else { icon::MOST }, Tap::Most(a)), (icon::CROSS, Tap::Close(a))].into_iter().enumerate() {
            let b = [x + ww - 138.0 + k as f32 * 46.0, y, 46.0, HEAD];
            let over = p.tap(b, t);
            if over {
                p.u.round([b[0] + 1.0, b[1] + 1.0, b[2] - 2.0, b[3] - 2.0], if k == 2 { edge - 1.0 } else { 2.0 }, if k == 2 { RED } else { fade(ink, 0.1) });
            }
            p.u.icon(v2(b[0] + 23.0, y + HEAD * 0.5), s, 0.42, if over && k == 2 { WHITE } else { ink });
        }
        let inner = [x + 1.0, y + HEAD, ww - 2.0, h - HEAD - if full { 0.0 } else { 4.0 }];
        p.view([inner[0], inner[1], inner[2], inner[3].min(H - BAR - inner[1])]);
        p.area = inner;
        p.y = inner[1] - scroll;
        let (from, start) = (p.u.batch.verts.len(), std::time::Instant::now());
        self.contents(p, a, inner, g, set, atlas, album);
        let spent = (start.elapsed().as_secs_f32() * 1000.0, (p.u.batch.verts.len() - from) / 4);
        let [_, py, _, ph] = p.area;
        let limit = (p.y + scroll + 14.0 - py - ph).max(0.0);
        if limit > 1.0 {
            let tall = ph * ph / (ph + limit);
            p.u.round([p.area[0] + p.area[2] - 7.0, py + (ph - tall) * (scroll / limit).min(1.0), 4.0, tall], 2.0, fade(ink, 0.3));
        }
        p.view([0.0, 0.0, W, H]);
        if let Some(w) = self.wins.get_mut(i) {
            w.limit = limit;
            w.cost = (lerp(w.cost.0, spent.0, 0.08), spent.1);
        }
    }

    fn bar(&self, p: &mut Pen, g: &Game) {
        let y = H - BAR;
        let Look { ink, dark, tone, .. } = p.look;
        let (glass, plain) = (p.look.acrylic, if dark { [28, 31, 36, 244] } else { [238, 241, 245, 244] });
        p.u.pane([0.0, y, W, BAR], 0.0, glass, p.look.veil(glass, plain, if dark { 168 } else { 158 }));
        p.u.rect(0.0, y, W, 1.0, fade(ink, 0.12));
        p.tap([0.0, y, W, BAR], Tap::Solid);
        let extra: Vec<App> = APPS.iter().map(|a| a.0).filter(|a| !PINNED.contains(a) && self.wins.iter().any(|w| w.app == *a)).collect();
        let pinned: Vec<App> = PINNED.into_iter().filter(|a| g.rig.shelf.has(*a)).collect();
        let n = pinned.len() + extra.len() + 1;
        let search = 150.0;
        let mut x = (W - n as f32 * 44.0 - search) * 0.5;
        let box_at = |p: &mut Pen, x: f32, t: Tap, on: bool| {
            let r = [x + 2.0, y + 4.0, 40.0, 38.0];
            let over = p.tap(r, t);
            if on || over {
                let c = if dark { [255, 255, 255, if on { 28 } else { 16 }] } else { [255, 255, 255, if on { 215 } else { 130 }] };
                p.u.round(r, 5.0, c);
            }
        };
        box_at(p, x, Tap::Start, self.fly == Fly::Start);
        sail(p.u, v2(x + 22.0, y + 23.0), 12.0, tone, fade(tone, 0.6));
        x += 44.0;
        let r = [x + 4.0, y + 8.0, search - 10.0, 30.0];
        p.tap(r, Tap::Start);
        p.u.round(r, 15.0, if dark { [255, 255, 255, 26] } else { [255, 255, 255, 190] });
        p.u.icon(v2(r[0] + 18.0, y + 23.0), icon::SEARCH, 0.5, ink);
        p.u.text(Font::Small, r[0] + 34.0, y + 14.0, tr("Ara", "Search"), p.look.dim);
        x += search;
        for a in pinned.into_iter().chain(extra) {
            let open = self.wins.iter().any(|w| w.app == a);
            let live = self.top() == Some(a);
            box_at(p, x, Tap::Bar(a), live);
            let (_, sign, col, _) = about(a);
            badge(p.u, v2(x + 22.0, y + 21.0), 25.0, sign, col);
            if open {
                let w = if live { 16.0 } else { 6.0 };
                p.u.round([x + 22.0 - w * 0.5, y + 38.0, w, 3.0], 1.5, if live { tone } else { p.look.dim });
            }
            if a == App::Mail && g.unread() > 0 {
                bubble(p.u, v2(x + 34.0, y + 12.0), g.unread());
            }
            x += 44.0;
        }
        let r = [W - 212.0, y + 4.0, 92.0, 38.0];
        if p.tap(r, Tap::Quick) || self.fly == Fly::Quick {
            p.u.round(r, 5.0, fade(ink, 0.07));
        }
        for (i, s) in [icon::WIFI, if g.rig.worn { icon::HEADSET } else { icon::VOLUME }].into_iter().enumerate() {
            p.u.icon(v2(r[0] + 18.0 + i as f32 * 27.0, y + 23.0), s, 0.6, if i == 0 && !g.online() { fade(ink, 0.3) } else { ink });
        }
        self.draw_cell(p, g, r[0] + 60.0, y + 22.5);
        let r = [W - 116.0, y + 4.0, 110.0, 38.0];
        if p.tap(r, Tap::Calendar) || self.fly == Fly::Calendar {
            p.u.round(r, 5.0, fade(ink, 0.07));
        }
        let (_, d, m, _) = date(g.day);
        for (k, s) in [g.stamp(), format!("{d:02}.{:02}", m + 1)].iter().enumerate() {
            let w = p.u.measure(Font::Small, s);
            p.u.text(Font::Small, W - 16.0 - w, y + 4.0 + k as f32 * 17.0, s, ink);
        }
    }

    fn start(&self, p: &mut Pen, g: &Game, album: &Album) {
        let (w, h) = (560.0, 528.0);
        let r = [(W - w) * 0.5, H - BAR - h - 10.0, w, h];
        let [x, y, ..] = r;
        p.panel(r);
        let Look { ink, dim, line, .. } = p.look;
        p.field([x + 28.0, y + 22.0, w - 56.0, 36.0], &self.query, tr("Program ara", "Search programs"), true, self.time);
        let found = self.found(g);
        let typed = !self.query.text.trim().is_empty();
        p.u.text(Font::Label, x + 32.0, y + 74.0, if typed { tr("Sonuçlar", "Results") } else { tr("Programlar", "Programs") }, ink);
        for (i, a) in found.iter().enumerate() {
            let (name, sign, col, _) = about(*a);
            let (cx, cy) = (x + 28.0 + (i % 5) as f32 * 101.0, y + 104.0 + (i / 5) as f32 * 88.0);
            let c = [cx, cy, 98.0, 84.0];
            if p.tap(c, Tap::Launch(*a)) || typed && i == 0 {
                p.u.round(c, 5.0, fade(ink, 0.07));
            }
            badge(p.u, v2(cx + 49.0, cy + 30.0), 36.0, sign, col);
            let name = p.cut(Font::Small, name, 94.0);
            p.u.mid(Font::Small, cx + 49.0, cy + 57.0, &name, ink);
        }
        if found.is_empty() {
            p.u.text(Font::Label, x + 32.0, y + 116.0, tr("Eşleşen program yok.", "No matching program."), dim);
        }
        if !typed {
            p.u.text(Font::Label, x + 32.0, y + 378.0, tr("Son fotoğraflar", "Recent photos"), ink);
            for (i, s) in album.list.iter().take(4).enumerate() {
                let c = [x + 32.0 + i as f32 * 125.0, y + 404.0, 117.0, 56.0];
                p.u.image(c[0], c[1], c[2], c[3], s.texture, s.cover(c[2], c[3]), WHITE);
                p.tap(c, Tap::Photo(i));
            }
            if album.list.is_empty() {
                p.u.text(Font::Small, x + 32.0, y + 408.0, tr("Telefonun kamerasıyla çektiklerin burada görünür.", "Pictures from your phone's camera show up here."), dim);
            }
        }
        p.u.rect(x + 1.0, y + h - 54.0, w - 2.0, 1.0, line);
        p.u.round([x + 30.0, y + h - 42.0, 30.0, 30.0], 15.0, p.look.tone);
        p.u.icon(v2(x + 45.0, y + h - 27.0), icon::PERSON, 0.6, WHITE);
        p.u.text(Font::Label, x + 70.0, y + h - 38.0, "Selim Karaca", ink);
        for (k, (s, t)) in [(icon::LOCK, Tap::Lock), (icon::MOON, Tap::Sleep), (icon::POWER, Tap::Halt)].into_iter().enumerate() {
            let c = [x + w - 150.0 + k as f32 * 42.0, y + h - 46.0, 38.0, 38.0];
            if p.tap(c, t) {
                p.u.round(c, 5.0, fade(ink, 0.08));
                let hint = [tr("Kilitle", "Lock"), tr("Uyku", "Sleep"), tr("Kapat", "Shut down")].at(k);
                let w = p.u.measure(Font::Small, hint);
                p.u.text(Font::Small, x + 396.0 - w, y + h - 36.0, hint, dim);
            }
            p.u.icon(v2(c[0] + 19.0, c[1] + 19.0), s, 0.66, ink);
        }
    }

    fn notices(&self, p: &mut Pen, g: &Game) {
        let mut y = H - BAR - 16.0;
        let mut card = |p: &mut Pen, sign: char, title: &str, body: &str, a: f32| {
            let lines = p.u.wrap(Font::Small, body, 262.0);
            let h = 46.0 + lines.len().min(4) as f32 * 18.0;
            y -= h;
            let x = W - 348.0 + (1.0 - a) * 60.0;
            p.panel([x, y, 334.0, h]);
            badge(p.u, v2(x + 30.0, y + 30.0), 32.0, sign, p.look.tone);
            p.u.text(Font::Label, x + 58.0, y + 10.0, title, p.look.ink);
            for (i, l) in lines.iter().take(4).enumerate() {
                p.u.text(Font::Small, x + 58.0, y + 33.0 + i as f32 * 18.0, l, p.look.dim);
            }
            y -= 10.0;
        };
        if let Some((s, left)) = &self.said {
            card(p, icon::GLOBE, tr("Pusula", "Pusula"), tr(s[0], s[1]), (left * 4.0).min(1.0));
        }
        if g.cell.banner > 0.0
            && let Some(m) = g.cell.inbox.front()
        {
            card(p, icon::MAIL, tr(&m.who[0], &m.who[1]), tr(&m.body[0], &m.body[1]), (g.cell.banner * 3.0).min(1.0));
        }
    }
}

/// The maker's mark: two sails side by side.
pub fn sail(u: &mut Ui, c: V2, r: f32, a: Col, b: Col) {
    let n = 10;
    let edge = |s: f32, i: i32| {
        let t = i as f32 / n as f32;
        c + v2(s * r * (0.1 + 0.95 * (t * 0.5 * PI).sin().powf(1.3)), -r + t * r * 1.72)
    };
    for (s, col) in [(1.0, a), (-0.72, b)] {
        for i in 0..n {
            let (p, q) = (edge(s, i), edge(s, i + 1));
            let x = c.x + s * r * 0.1;
            u.shape([v2(x, p.y), p, q, v2(x, q.y)], col);
        }
    }
    u.shape([c + v2(-r * 0.92, r * 0.84), c + v2(r * 1.05, r * 0.84), c + v2(r * 0.72, r * 1.08), c + v2(-r * 0.6, r * 1.08)], a);
}
pub fn badge(u: &mut Ui, c: V2, s: f32, sign: char, col: Col) {
    let [r, g, b, a] = col;
    let low = [r, g, b].map(|v| (f32::from(v) * 0.78) as u8);
    u.round([c.x - s * 0.5, c.y - s * 0.5 + s * 0.03, s, s], s * 0.24, [low[0], low[1], low[2], a]);
    u.round([c.x - s * 0.5, c.y - s * 0.5, s, s * 0.96], s * 0.24, col);
    u.icon(c, sign, s / 42.0, WHITE);
}
fn bubble(u: &mut Ui, c: V2, n: usize) {
    u.round([c.x - 8.0, c.y - 8.0, 16.0, 16.0], 8.0, RED);
    u.mid(Font::Small, c.x, c.y - 9.0, &n.min(9).to_string(), WHITE);
}
fn quick(p: &mut Pen, g: &Game, set: &Settings, cell: Option<&str>) {
    let (w, h) = (330.0, if cell.is_some() { 298.0 } else { 262.0 });
    let r = [W - w - 12.0, H - BAR - h - 10.0, w, h];
    let [x, y, ..] = r;
    p.panel(r);
    let Look { ink, dim, tone, dark, .. } = p.look;
    let gear = g.has_gear(KEYBOARD) || g.rig.owned.iter().any(|o| *o);
    let tiles = [
        (icon::MOON, tr("Koyu", "Dark"), g.rig.dark, Some(Tap::Dark)),
        (icon::BULB, tr("Işıklar", "Lights"), g.rig.lit && gear, gear.then_some(Tap::Lit)),
        (icon::HEADSET, tr("Kulaklık", "Headset"), g.rig.worn, g.rig.owned.at(HEADSET).then_some(Tap::Wear)),
    ];
    for (i, (s, name, on, t)) in tiles.into_iter().enumerate() {
        let b = [x + 20.0 + i as f32 * 99.0, y + 20.0, 92.0, 46.0];
        let over = t.is_some_and(|t| p.tap(b, t));
        p.u.round(b, 5.0, if on { tone } else { fade(ink, if over { 0.13 } else { 0.08 }) });
        let c = if on { if dark { [14, 16, 18, 255] } else { WHITE } } else { ink };
        p.u.icon(v2(b[0] + 46.0, b[1] + 23.0), s, 0.72, if t.is_some() { c } else { fade(c, 0.35) });
        p.u.mid(Font::Small, b[0] + 46.0, b[1] + 50.0, name, if t.is_some() { ink } else { dim });
    }
    p.u.icon(v2(x + 32.0, y + 126.0), icon::VOLUME, 0.7, ink);
    p.slider([x + 58.0, y + 126.0, w - 88.0], set.volume[0].clamp(0.0, 1.0), Slide::Volume);
    p.u.icon(v2(x + 32.0, y + 166.0), icon::BULB, 0.7, ink);
    p.slider([x + 58.0, y + 166.0, w - 88.0], g.rig.level, Slide::Level);
    p.u.rect(x + 1.0, y + h - 54.0, w - 2.0, 1.0, p.look.line);
    if let Some(s) = cell {
        p.u.icon(v2(x + 32.0, y + 206.0), icon::POWER, 0.6, ink);
        p.u.text(Font::Small, x + 58.0, y + 196.0, s, ink);
    }
    let net = if g.online() { format!("{}   {:.0} Mbit/s", g.net.air.name, g.speed()) } else { tr("İnternet yok", "No internet").into() };
    p.u.text(Font::Small, x + 20.0, y + h - 36.0, &net, dim);
    p.button([x + w - 112.0, y + h - 43.0, 92.0, 30.0], tr("Ayarlar", "Settings"), false, Some(Tap::Launch(App::Settings)));
}
fn calendar(p: &mut Pen, g: &Game) {
    let (w, h) = (330.0, 344.0);
    let r = [W - w - 12.0, H - BAR - h - 10.0, w, h];
    let [x, y, ..] = r;
    p.panel(r);
    let Look { ink, dim, tone, dark, .. } = p.look;
    let (_, d, m, first) = date(g.day);
    p.u.text(Font::Label, x + 22.0, y + 16.0, &date_line(g.day), ink);
    p.u.rect(x + 1.0, y + 50.0, w - 2.0, 1.0, p.look.line);
    let ([mt, me], n) = MONTHS.at(m);
    p.u.text(Font::Label, x + 22.0, y + 62.0, tr(mt, me), ink);
    for (i, [a, b]) in DAYS.iter().enumerate() {
        let s: String = tr(a, b).chars().take(2).collect();
        p.u.mid(Font::Small, x + 39.0 + i as f32 * 42.0, y + 94.0, &s, dim);
    }
    for k in 1..=n {
        let i = first + k as usize - 1;
        let c = v2(x + 39.0 + (i % 7) as f32 * 42.0, y + 134.0 + (i / 7) as f32 * 34.0);
        let today = k == d;
        if today {
            p.u.round([c.x - 15.0, c.y - 15.0, 30.0, 30.0], 15.0, tone);
        }
        p.u.mid(
            Font::Small,
            c.x,
            c.y - 9.0,
            &k.to_string(),
            if today && !dark {
                WHITE
            } else if today {
                [14, 16, 18, 255]
            } else {
                ink
            },
        );
    }
}
fn arrow(u: &mut Ui, p: V2) {
    for (grow, c) in [(1.0, [16, 18, 22, 255]), (0.0, WHITE)] {
        let g = grow * 1.3;
        let q = |x: f32, y: f32| p + v2(x, y);
        u.shape([q(-g, -g * 2.2), q(11.5 + g * 1.6, 11.6 + g * 0.6), q(5.0, 11.6 + g * 0.6), q(-g, 16.4 + g * 1.8)], c);
        u.shape([q(3.6 - g, 10.0), q(6.2 + g, 9.0), q(9.0 + g, 16.4 + g), q(6.2 - g, 17.6 + g)], c);
    }
}

/// Painted backgrounds built from overlapping sails, or one of the player's photographs.
pub fn wallpaper(u: &mut Ui, g: &Game, album: &Album) {
    if let Some(s) = album.find(&g.rig.photo) {
        u.image(0.0, 0.0, W, H, s.texture, s.cover(W, H), WHITE);
        return;
    }
    scenery(u, [0.0, 0.0, W, H], g.rig.wall, g.rig.dark);
}
pub fn scenery(u: &mut Ui, [x, y, w, h]: [f32; 4], wall: usize, dark: bool) {
    // Sky above, sky below, then the sail from its foot to its tip.
    let kinds: [[Col; 4]; WALLS] = [
        [[196, 224, 230, 255], [236, 240, 234, 255], [8, 74, 104, 255], [92, 214, 212, 255]],
        [[250, 220, 196, 255], [252, 238, 222, 255], [150, 34, 52, 255], [255, 168, 96, 255]],
        [[208, 210, 236, 255], [236, 232, 244, 255], [58, 40, 140, 255], [198, 150, 244, 255]],
        [[212, 226, 206, 255], [238, 240, 224, 255], [22, 82, 62, 255], [190, 214, 104, 255]],
    ];
    let dim = |c: Col, k: f32| -> Col { [0, 1, 2, 3].map(|i: usize| if i == 3 { c.at(3) } else { (f32::from(c.at(i)) * k) as u8 }) };
    let mix = |a: Col, b: Col, t: f32| -> Col { [0, 1, 2, 3].map(|i: usize| lerp(f32::from(a.at(i)), f32::from(b.at(i)), t.clamp(0.0, 1.0)) as u8) };
    let [top, low, foot, tip] = kinds.at(wall % WALLS);
    let (top, low) = if dark { (dim(top, 0.1), dim(low, 0.17)) } else { (top, low) };
    u.blend([v2(x, y), v2(x + w, y), v2(x + w, y + h), v2(x, y + h)], [top, top, low, low]);
    let k = h / H;
    let base = v2(x + w * 0.5, y + h * 1.06);
    let (n, across) = (18, 6);
    // Outer sails first, so the middle ones lie on top.
    for (order, lean) in [-3.0f32, 3.0, -2.0, 2.0, -1.0, 1.0, 0.0].into_iter().enumerate() {
        let long = (640.0 - lean.abs() * 62.0) * k;
        let half = (0.5 - lean.abs() * 0.03) * 172.0 * k;
        let at = |i: i32, j: i32| {
            let (t, s) = (i as f32 / n as f32, j as f32 / across as f32 * 2.0 - 1.0);
            let bend = lean * (0.24 + 0.2 * t) + 0.1 * (t * 2.2).sin();
            let dir = v2(bend.sin(), -bend.cos());
            let width = half * (t * PI * 0.961 + 0.12).sin().max(0.0).powf(0.72) * (1.0 + 0.5 * t);
            base + dir * (long * t) + v2(-dir.y, dir.x) * (width * (s + 0.32 * (t * 2.6).sin()))
        };
        let shade = |i: i32, j: i32| {
            let (t, s) = (i as f32 / n as f32, j as f32 / across as f32 * 2.0 - 1.0);
            let fold = 0.5 + 0.5 * (s * 1.7 + lean * 0.5 + 0.5).sin();
            let c = mix(foot, tip, t * 0.62 + fold * 0.5 - 0.14);
            let lit = 0.66 + 0.42 * fold + order as f32 * 0.01;
            let c = dim(c, if dark { lit * 0.86 } else { lit }.min(1.0));
            mix(c, WHITE, (fold - 0.86).max(0.0) * 1.6)
        };
        for i in 0..n {
            for j in 0..across {
                u.blend([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1), at(i, j)], [shade(i + 1, j), shade(i + 1, j + 1), shade(i, j + 1), shade(i, j)]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_runs_through_the_year() {
        assert_eq!(date(1), (0, 1, 8, 0));
        assert_eq!(date(8), (0, 8, 8, 0));
        assert_eq!(date(31), (2, 1, 9, 2));
        assert_eq!(date(366).1, 1);
        for d in 1..800 {
            let (w, n, _, first) = date(d);
            assert_eq!((first + n as usize - 1) % 7, w);
        }
    }
}
