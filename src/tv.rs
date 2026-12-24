//! Yelken TV: the set's own system with a home screen, live channels, videos, music, photographs and settings.
use crate::audio::{self, Snd};
use crate::city::Use;
use crate::config::{Act, Input, Settings};
use crate::ffi;
use crate::game::{Game, building_name_of};
use crate::interior::Fit;
use crate::math::*;
use crate::onair::{self, Relay};
use crate::photo::Album;
use crate::radio::{STATIONS, on_air};
use crate::reel::{COUNT, Reel, Studio, VIDEOS};
use crate::render::{Renderer, Scene};
use crate::ui::{Col, Font, INK, MOSS, MUSTARD, OXIDE, PAPER, SEA, Ui, fade, icon, tr, upper};
use std::collections::BTreeMap;

pub const PICTURE: [u32; 2] = [1280, 720];
const W: f32 = 1280.0;
const H: f32 = 720.0;
const THUMB: [u32; 2] = [320, 180];
const WHITE: Col = [255, 255, 255, 255];
const DIM: Col = [168, 176, 190, 255];
const BACK: Col = [17, 19, 27, 255];
const CARD: Col = [36, 40, 53, 255];
/// Side of the picture while somebody sits in front of it.
const FOV: f32 = 0.8;
const CHANNELS: [[&str; 2]; 6] =
    [["Akşam Postası", "Evening Post"], ["Hava 24", "Weather 24"], ["Şehir Kamerası", "City Camera"], ["Çarşı TV", "Market TV"], ["Nota", "Nota"], ["Körfez Spor", "Gulf Sport"]];
const NEWS: usize = 0;
const CAMERA: usize = 2;
const MUSIC: usize = 4;
const SPORT: usize = 5;
/// The station whose programme the music channel relays.
const RELAY: usize = 1;
const TIMERS: [u32; 4] = [0, 30, 60, 120];
const SOUNDS: [[&str; 2]; 3] = [["Sinema", "Cinema"], ["Müzik", "Music"], ["Gece", "Night"]];
const LOOKS: [([&str; 2], Col); 3] = [(["Canlı", "Vivid"], WHITE), (["Doğal", "Natural"], [232, 232, 230, 255]), (["Film", "Film"], [246, 228, 200, 255])];

#[derive(Clone, Copy, PartialEq)]
enum App {
    Live,
    Videos,
    Music,
    Weather,
    Photos,
    Setup,
}
const APPS: [(App, [&str; 2], char, Col); 6] = [
    (App::Live, ["Canlı TV", "Live TV"], icon::PANEL, [186, 62, 40, 255]),
    (App::Videos, ["Vizör", "Vizör"], icon::PLAY, [226, 178, 52, 255]),
    (App::Music, ["Radyolar", "Radio"], icon::MUSIC, [52, 128, 116, 255]),
    (App::Weather, ["Hava", "Weather"], icon::SUN, [66, 118, 172, 255]),
    (App::Photos, ["Fotoğraflar", "Photos"], icon::PHOTO, [132, 88, 148, 255]),
    (App::Setup, ["Ayarlar", "Settings"], icon::GEAR, [88, 96, 112, 255]),
];
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    In(App),
    Play(usize),
    Photo(usize),
}

/// What the set does to the rest of the game, and what it remembers.
pub struct Telly {
    /// Somebody holds the remote; `ease` moves the eye to the screen.
    pub on: bool,
    pub ease: f32,
    pub volume: f32,
    sound: usize,
    look: usize,
    timer: usize,
    /// Game hours left before the set turns itself off.
    left: f32,
    channel: usize,
    seen: [u32; COUNT],
    /// Heard now: a station, the newsreader, an engine.
    pub tune: Option<usize>,
    pub news: bool,
    pub motor: Option<[f32; 3]>,
    /// The ground whose match is on the screen, the one last chosen on a match day, and the outside broadcast.
    pub cast: Option<usize>,
    chosen: Option<(u32, usize)>,
    pub relay: Relay,
}
impl Default for Telly {
    fn default() -> Self {
        Self {
            on: false,
            ease: 0.0,
            volume: 12.0,
            sound: 0,
            look: 0,
            timer: 0,
            left: 0.0,
            channel: NEWS,
            seen: [0; COUNT],
            tune: None,
            news: false,
            motor: None,
            cast: None,
            chosen: None,
            relay: Relay::default(),
        }
    }
}
impl Telly {
    /// How small the speaker sounds and how loud it plays, by the sound bar's mode.
    pub fn speaker(&self) -> [f32; 2] {
        let [thin, gain] = [[0.12, 1.0], [0.05, 1.1], [0.4, 0.55]].at(self.sound);
        [thin, gain * self.volume / 12.0]
    }
}

pub struct Tv {
    page: Page,
    at: [usize; 2],
    /// Where the bright frame is on its way to.
    frame: [f32; 4],
    goal: [f32; 4],
    watch: f32,
    paused: bool,
    /// Seconds the bars over a picture stay up.
    bars: f32,
    loud: f32,
    slide: f32,
    studio: Studio,
    film: u32,
    shelf: Vec<u32>,
    shot: usize,
    wave: Vec<f32>,
    wait: f32,
    lit: bool,
    /// The picture from the ground has arrived.
    linked: bool,
}
impl Default for Tv {
    fn default() -> Self {
        Self {
            page: Page::Home,
            at: [1, 0],
            frame: [0.0, 0.0, W, H],
            goal: [0.0, 0.0, W, H],
            watch: 0.0,
            paused: false,
            bars: 0.0,
            loud: 0.0,
            slide: 0.0,
            studio: Studio::default(),
            film: 0,
            shelf: Vec::new(),
            shot: 0,
            wave: Vec::new(),
            wait: 0.0,
            lit: false,
            linked: false,
        }
    }
}

fn clock(g: &Game) -> String {
    format!("{:02}:{:02}", g.hour as u32, (g.hour.fract() * 60.0) as u32)
}
pub fn sky_name(cloud: f32, rain: f32) -> &'static str {
    if rain > 0.6 {
        tr("Sağanak", "Downpour")
    } else if rain > 0.1 {
        tr("Yağmurlu", "Rain")
    } else if cloud > 0.75 {
        tr("Kapalı", "Overcast")
    } else if cloud > 0.45 {
        tr("Parçalı bulutlu", "Broken cloud")
    } else {
        tr("Açık", "Clear")
    }
}
fn span(t: f32) -> String {
    format!("{}:{:02}", (t / 60.0) as u32, t as u32 % 60)
}
/// Sun, or moon at night, behind as much cloud as there is, with rain under it.
fn sky_sign(u: &mut Ui, c: V2, s: f32, hour: f32, [cloud, rain]: [f32; 2]) {
    if (6.0..19.5).contains(&hour) {
        u.arc(c, 26.0 * s, 0.0, TAU, 26.0 * s, [246, 196, 74, 255]);
    } else {
        // A crescent: rings of the lit edge, thinner towards its tips.
        for i in 0..28 {
            let a = (i as f32 + 0.5) / 28.0 * PI;
            let half = PI / 56.0 + 0.004;
            u.arc(c, 24.0 * s, a - half, a + half, (a.sin() * 17.0 + 0.6) * s, [226, 230, 240, 255]);
        }
    }
    let k = smooth(0.2, 0.8, cloud);
    if k > 0.4 {
        let grey = [lerp(238.0, 150.0, rain) as u8, lerp(240.0, 158.0, rain) as u8, lerp(244.0, 172.0, rain) as u8, 255];
        for (dx, dy, r) in [(-14.0, 14.0, 15.0), (6.0, 8.0, 20.0), (26.0, 15.0, 14.0)] {
            u.disc(c + v2(dx, dy) * s, r * s * k, grey);
        }
        u.rect(c.x - 14.0 * s, c.y + 14.0 * s, 40.0 * s, 15.0 * s * k, grey);
    }
    if rain > 0.1 {
        for i in 0..4 {
            let p = c + v2(-12.0 + i as f32 * 12.0, 34.0) * s;
            u.line(p, p + v2(-4.0, 12.0) * s, 2.5 * s, [120, 176, 232, 255]);
        }
    }
}

impl Tv {
    fn go(&mut self, p: Page) {
        self.at = match (p, self.page) {
            (Page::Home, Page::In(a)) => [1, APPS.iter().position(|x| x.0 == a).unwrap_or(0)],
            (Page::In(App::Videos), Page::Play(k)) => [k / 4, k % 4],
            (Page::In(App::Photos), Page::Photo(k)) => [k / 5, k % 5],
            (Page::Home, _) => [1, 0],
            _ => [0, 0],
        };
        if matches!(p, Page::Play(_)) {
            (self.watch, self.paused) = (0.0, false);
        }
        self.page = p;
        self.bars = 4.0;
        self.slide = 0.0;
    }
    /// How many things stand in each row of the page.
    fn rows(&self, album: &Album) -> Vec<usize> {
        let grid = |n: usize, w: usize| (0..n.div_ceil(w)).map(|r| (n - r * w).min(w)).collect();
        match self.page {
            Page::Home => vec![1, APPS.len(), COUNT],
            Page::In(App::Videos) => grid(COUNT, 4),
            Page::In(App::Music) => vec![1; STATIONS.len()],
            Page::In(App::Photos) => grid(album.list.len(), 5),
            Page::In(App::Setup) => vec![1; 4],
            _ => Vec::new(),
        }
    }
    /// Reads the remote.
    pub fn update(&mut self, g: &mut Game, input: &mut Input, set: &Settings, album: &mut Album, dt: f32) {
        if !g.telly.on {
            return;
        }
        let steer = |a: Act, k: i32, bit: u32| input.pressed(set, a) || input.key(k) || input.pad_key(bit);
        let (left, right) = (steer(Act::Left, 0x25, 4), steer(Act::Right, 0x27, 8));
        let (up, down) = (steer(Act::Forward, 0x26, 1), steer(Act::Back, 0x28, 2));
        let ok = input.pressed(set, Act::Use) || input.key(0x0D) || input.key(0x20) || input.pad_key(0x1000);
        let back = input.key(0x1B) || input.key(0x08) || input.pad_key(0x2000) || input.pressed(set, Act::Pause);
        let louder = i32::from(input.key(0xBB) || input.key(0x6B) || input.wheel > 0) - i32::from(input.key(0xBD) || input.key(0x6D) || input.wheel < 0);
        let off = input.key(0x51) || input.pad_key(0x8000);
        input.sleep(false);
        self.loud = (self.loud - dt).max(0.0);
        if louder != 0 {
            g.telly.volume = (g.telly.volume + louder as f32).clamp(0.0, 20.0);
            self.loud = 1.8;
        }
        if off {
            g.telly.on = false;
            return g.switch_tv(false);
        }
        if left || right || up || down || ok || back {
            audio::ui(Snd::Tick);
            self.bars = 4.0;
        }
        let side = i32::from(right) - i32::from(left);
        let line = i32::from(down) - i32::from(up);
        if back {
            match self.page {
                Page::Home => g.telly.on = false,
                Page::In(_) => self.go(Page::Home),
                Page::Play(_) => self.go(Page::In(App::Videos)),
                Page::Photo(_) => self.go(Page::In(App::Photos)),
            }
            return;
        }
        match self.page {
            Page::In(App::Live) => {
                let step = side - line;
                if ok && let Some((n, k)) = g.telly.chosen.filter(|_| g.telly.channel == SPORT) {
                    g.telly.chosen = Some((n, (k + 1) % crate::league::GROUNDS.len()));
                }
                if step != 0 {
                    g.telly.channel = (g.telly.channel as i32 + step).rem_euclid(CHANNELS.len() as i32) as usize;
                }
                return;
            }
            Page::Play(k) => {
                let v = VIDEOS.get(k);
                let length = v.map_or(0.0, |v| v.length);
                if ok {
                    self.paused = !self.paused;
                }
                if side != 0 && length > 0.0 {
                    self.watch = (self.watch + side as f32 * 10.0).clamp(0.0, length - 1.0);
                }
                if line != 0 {
                    self.start((k as i32 + line).rem_euclid(COUNT as i32) as usize, g);
                }
                return;
            }
            Page::Photo(k) => {
                let n = album.list.len().max(1) as i32;
                if side != 0 {
                    self.page = Page::Photo((k as i32 + side).rem_euclid(n) as usize);
                }
                return;
            }
            Page::In(App::Setup) if side != 0 => {
                let t = &mut g.telly;
                match self.at[0] {
                    0 => t.volume = (t.volume + side as f32).clamp(0.0, 20.0),
                    1 => t.sound = (t.sound as i32 + side).rem_euclid(3) as usize,
                    2 => t.look = (t.look as i32 + side).rem_euclid(3) as usize,
                    _ => {
                        t.timer = (t.timer as i32 + side).rem_euclid(TIMERS.len() as i32) as usize;
                        t.left = TIMERS.at(t.timer) as f32 / 60.0;
                    }
                }
                return;
            }
            _ => {}
        }
        let rows = self.rows(album);
        if rows.is_empty() {
            return;
        }
        let [r, c] = self.at;
        let r2 = (r as i32 + line).clamp(0, rows.len() as i32 - 1) as usize;
        let c = if self.page == Page::Home && r2 != r { 0 } else { c };
        self.at = [r2, (c as i32 + side).clamp(0, rows.at(r2) as i32 - 1) as usize];
        if !ok {
            return;
        }
        let [r, c] = self.at;
        match self.page {
            Page::Home if r == 0 => self.start(Self::pick(g), g),
            Page::Home if r == 1 => {
                let Some(&(a, ..)) = APPS.get(c) else { return };
                if a == App::Photos {
                    album.load();
                }
                self.go(Page::In(a));
            }
            Page::Home => self.start(c, g),
            Page::In(App::Videos) => self.start(r * 4 + c, g),
            Page::In(App::Photos) => self.go(Page::Photo(r * 5 + c)),
            _ => {}
        }
    }
    fn start(&mut self, k: usize, g: &mut Game) {
        self.go(Page::Play(k));
        if let Some(n) = g.telly.seen.get_mut(k) {
            *n += 1;
        }
    }
    /// The video put forward on the home screen: the least watched one.
    fn pick(g: &Game) -> usize {
        g.telly.seen.iter().enumerate().min_by_key(|(k, n)| (**n, *k)).map_or(0, |x| x.0)
    }

    /// Runs the set: pictures, sound and the screen itself.
    pub fn run(&mut self, g: &mut Game, u: &mut Ui, album: &Album, r: &mut Renderer, dt: f32) {
        let on = g.room.as_ref().is_some_and(|r| r.fixtures.iter().any(|f| f.kind == Fit::Tv && f.on));
        (g.telly.tune, g.telly.news, g.telly.motor, g.telly.cast) = (None, false, None, None);
        if !on {
            g.telly.on = false;
            self.lit = false;
            return;
        }
        if !std::mem::replace(&mut self.lit, true) {
            self.go(Page::Home);
        }
        if g.telly.left > 0.0 {
            g.telly.left -= dt / 120.0;
            if g.telly.left <= 0.0 {
                g.telly.timer = 0;
                return g.switch_tv(false);
            }
        }
        self.bars = (self.bars - dt).max(0.0);
        self.slide += dt;
        let film = match self.page {
            Page::Play(k) => VIDEOS.get(k).map(|v| (k, v)),
            _ => None,
        };
        if let Some((k, v)) = film {
            if !self.paused {
                self.watch += dt;
                g.telly.motor = self.studio.motor(v.reel, self.watch);
            }
            if v.length > 0.0 && self.watch >= v.length {
                self.start((k + 1) % COUNT, g);
            }
        }
        let live = self.page == Page::In(App::Live);
        match self.page {
            Page::In(App::Live) if g.telly.channel == NEWS => g.telly.news = true,
            Page::In(App::Live) if g.telly.channel == MUSIC => g.telly.tune = Some(RELAY),
            Page::In(App::Live) if g.telly.channel == SPORT => {
                if let Some((n, _)) = g.gates_open() {
                    let k = g.telly.chosen.filter(|c| c.0 == n).map_or_else(|| onair::pick(g, n), |c| c.1);
                    (g.telly.chosen, g.telly.cast) = (Some((n, k)), Some(k));
                }
            }
            Page::In(App::Music) => g.telly.tune = g.telly_online().then_some(self.at[0]),
            _ => {}
        }
        let ease = 1.0 - (-14.0 * dt).exp();
        for (a, b) in self.frame.iter_mut().zip(self.goal) {
            *a = lerp(*a, b, ease);
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return;
        }
        let close = g.telly.ease > 0.5;
        let lap = std::mem::replace(&mut self.wait, if close { 0.03 } else { 0.12 });
        let lap = if close { 0.03 } else { 0.12 } - lap;
        self.linked = false;
        if self.film == 0 {
            self.film = ffi::target(PICTURE[0], PICTURE[1], 0);
        }
        if live && g.telly.channel == CAMERA {
            let mut s = Scene::default();
            g.draw_junction(&mut s);
            r.view(&s, self.film, PICTURE, 0.0);
        } else if live && g.telly.cast.is_some() {
            let mut s = Scene::default();
            self.linked = g.relay(&mut s, lap);
            if self.linked {
                r.view(&s, self.film, PICTURE, 0.0);
            }
        } else if let (Page::Play(k), false) = (self.page, self.paused) {
            if let Some(v) = VIDEOS.get(k) {
                self.studio.shoot(v, self.watch, true, g, r, self.film, PICTURE);
            }
        } else if self.shot < COUNT && matches!(self.page, Page::Home | Page::In(App::Videos)) {
            // One still from every video, taken the first time they are listed.
            let t = ffi::target(THUMB[0], THUMB[1], 0);
            if let Some(v) = VIDEOS.get(self.shot) {
                let when = match v.reel {
                    Reel::Meadow => 20.0,
                    Reel::Herd => 1.5,
                    Reel::Car(..) => 4.0,
                    _ => 9.0,
                };
                self.studio.shoot(v, when, false, g, r, t, THUMB);
            }
            self.shelf.push(t);
            self.shot += 1;
        }
        u.begin(PICTURE, H);
        self.paint(u, g, album);
        r.ui(r.tv, PICTURE.map(|v| v as f32), &u.batch, u.atlas);
    }

    fn picture(&self, u: &mut Ui, g: &Game) {
        let tone = LOOKS.at(g.telly.look).1;
        u.image(0.0, 0.0, W, H, ffi::target_texture(self.film), [0.0, 0.0, 1.0, 1.0], tone);
    }
    fn still(&self, u: &mut Ui, k: usize, [x, y, w, h]: [f32; 4]) {
        u.rect(x, y, w, h, CARD);
        if let Some(t) = self.shelf.get(k) {
            u.image(x, y, w, h, ffi::target_texture(*t), [0.0, 0.0, 1.0, 1.0], WHITE);
        }
        if let Some(v) = VIDEOS.get(k) {
            let s = if v.length > 0.0 { span(v.length) } else { tr("CANLI", "LIVE").to_owned() };
            let m = u.measure(Font::Small, &s) + 12.0;
            u.round([x + w - m - 8.0, y + h - 28.0, m, 20.0], 4.0, if v.length > 0.0 { [0, 0, 0, 200] } else { OXIDE });
            u.text(Font::Small, x + w - m - 2.0, y + h - 27.0, &s, WHITE);
        }
    }
    /// Title and channel under a still.
    fn label(&self, u: &mut Ui, g: &Game, k: usize, [x, y, w]: [f32; 3]) {
        let Some(v) = VIDEOS.get(k) else { return };
        let mut y = y;
        for l in u.wrap(Font::Label, tr(v.title[0], v.title[1]), w).iter().take(2) {
            u.text(Font::Label, x, y, l, WHITE);
            y += 21.0;
        }
        let n = g.telly.seen.at(k);
        let s = if n > 0 { format!("{}  ·  {n} {}", v.by, tr("kez izledin", if n == 1 { "view by you" } else { "views by you" })) } else { v.by.to_owned() };
        u.text(Font::Small, x, y + 1.0, &s, DIM);
    }
    fn paint(&mut self, u: &mut Ui, g: &Game, album: &Album) {
        u.rect(0.0, 0.0, W, H, BACK);
        self.goal = [0.0; 4];
        match self.page {
            Page::Home => self.home(u, g),
            Page::In(App::Live) => self.live(u, g),
            Page::In(App::Videos) => self.videos(u, g),
            Page::In(App::Music) => self.music(u, g),
            Page::In(App::Weather) => self.weather(u, g),
            Page::In(App::Photos) => self.photos(u, album),
            Page::In(App::Setup) => self.setup(u, g),
            Page::Play(k) => self.player(u, g, k),
            Page::Photo(k) => self.photo(u, album, k),
        }
        if self.goal[2] > 0.0 {
            if self.frame[2] <= 0.0 || self.frame[2] >= W {
                self.frame = self.goal;
            }
            // A bright frame moves between things rather than jumping.
            let [x, y, w, h] = self.frame;
            for [a, b, c, d] in [[x - 5.0, y - 5.0, w + 10.0, 4.0], [x - 5.0, y + h + 1.0, w + 10.0, 4.0], [x - 5.0, y - 5.0, 4.0, h + 10.0], [x + w + 1.0, y - 5.0, 4.0, h + 10.0]] {
                u.rect(a, b, c, d, WHITE);
            }
        }
        if self.loud > 0.0 {
            let k = self.loud.min(0.3) / 0.3;
            u.round([W - 92.0, 180.0, 52.0, 300.0], 12.0, fade([24, 27, 36, 236], k));
            u.rect(W - 69.0, 204.0, 6.0, 210.0, fade(WHITE, 0.2 * k));
            let h = 210.0 * g.telly.volume / 20.0;
            u.rect(W - 69.0, 414.0 - h, 6.0, h, fade(WHITE, k));
            u.mid(Font::Label, W - 66.0, 436.0, &format!("{:.0}", g.telly.volume), fade(WHITE, k));
        }
    }
    fn top(&self, u: &mut Ui, g: &Game, title: &str) {
        u.text(Font::Head, 56.0, 34.0, title, WHITE);
        u.right(Font::Head, W - 56.0, 34.0, &clock(g), WHITE);
        let s = format!("{}  {:.0}°", sky_name(g.weather.cloud, g.weather.rain), g.temperature());
        u.right(Font::Text, W - 150.0, 40.0, &s, DIM);
    }
    fn home(&mut self, u: &mut Ui, g: &Game) {
        let [r, c] = self.at;
        let k = Self::pick(g);
        let shift = if r == 2 { 236.0 } else { 0.0 };
        self.slide = self.slide.min(1.0);
        let top = -shift;
        // The picked film fills the upper part and melts into the page.
        if let Some(t) = self.shelf.get(k) {
            u.image(420.0, top, 860.0, 430.0, ffi::target_texture(*t), [0.0, 0.06, 1.0, 0.94], [206, 206, 206, 255]);
            u.blend([v2(420.0, top), v2(800.0, top), v2(800.0, top + 430.0), v2(420.0, top + 430.0)], [BACK, fade(BACK, 0.0), fade(BACK, 0.0), BACK]);
            u.blend([v2(420.0, top + 250.0), v2(W, top + 250.0), v2(W, top + 431.0), v2(420.0, top + 431.0)], [fade(BACK, 0.0), fade(BACK, 0.0), BACK, BACK]);
        }
        if r < 2 {
            self.top(u, g, "Yelken TV");
        }
        if let Some(v) = VIDEOS.get(k) {
            let mut y = top + 138.0;
            u.text(Font::Text, 56.0, y - 34.0, &format!("Vizör  ·  {}", v.by), MUSTARD);
            for l in u.wrap(Font::Name, tr(v.title[0], v.title[1]), 460.0) {
                u.text(Font::Name, 56.0, y, &l, WHITE);
                y += 42.0;
            }
            let b = [56.0, y + 16.0, 150.0, 46.0];
            let on = r == 0;
            u.round(b, 8.0, if on { WHITE } else { CARD });
            u.icon(v2(b[0] + 30.0, b[1] + 23.0), icon::PLAY, 0.8, if on { INK } else { WHITE });
            u.text(Font::Text, b[0] + 52.0, b[1] + 11.0, tr("İzle", "Watch"), if on { INK } else { WHITE });
        }
        let y = top + 440.0;
        for (i, (_, name, sign, col)) in APPS.iter().enumerate() {
            let x = 56.0 + i as f32 * 198.0;
            u.round([x, y, 178.0, 100.0], 8.0, *col);
            u.icon(v2(x + 89.0, y + 42.0), *sign, 1.45, WHITE);
            u.mid(Font::Label, x + 89.0, y + 70.0, tr(name[0], name[1]), WHITE);
            if r == 1 && c == i {
                self.goal = [x, y, 178.0, 100.0];
            }
        }
        let y = top + 584.0;
        u.text(Font::Text, 56.0, y - 6.0, tr("Vizör'den öneriler", "From Vizör"), WHITE);
        let first = if r == 2 { c.saturating_sub(3) } else { 0 };
        for i in 0..4 {
            let k = first + i;
            if k >= COUNT {
                break;
            }
            let x = 56.0 + i as f32 * 297.0;
            self.still(u, k, [x, y + 28.0, 277.0, 156.0]);
            self.label(u, g, k, [x, y + 194.0, 277.0]);
            if r == 2 && c == k {
                self.goal = [x, y + 28.0, 277.0, 156.0];
            }
        }
    }
    fn videos(&mut self, u: &mut Ui, g: &Game) {
        let [r, c] = self.at;
        let scroll = r.saturating_sub(1) as f32 * 262.0;
        for k in 0..COUNT {
            let (x, y) = (56.0 + (k % 4) as f32 * 297.0, 104.0 + (k / 4) as f32 * 262.0 - scroll);
            if !(-20.0..H).contains(&y) {
                continue;
            }
            self.still(u, k, [x, y, 277.0, 156.0]);
            self.label(u, g, k, [x, y + 166.0, 277.0]);
            if k == r * 4 + c {
                self.goal = [x, y, 277.0, 156.0];
            }
        }
        u.rect(0.0, 0.0, W, 88.0, BACK);
        u.round([56.0, 34.0, 44.0, 32.0], 7.0, MUSTARD);
        u.icon(v2(78.0, 50.0), icon::PLAY, 0.75, INK);
        u.text(Font::Head, 114.0, 34.0, "Vizör", WHITE);
        u.right(Font::Head, W - 56.0, 34.0, &clock(g), WHITE);
    }
    fn player(&mut self, u: &mut Ui, g: &Game, k: usize) {
        self.picture(u, g);
        let Some(v) = VIDEOS.get(k) else { return };
        let shown = if self.paused { 1.0 } else { self.bars.min(0.4) / 0.4 };
        let words = self.studio.caption(v, self.watch);
        if !words.is_empty() {
            let y = lerp(H - 74.0, H - 178.0, shown);
            let m = u.measure(Font::Head, &words);
            u.round([W * 0.5 - m * 0.5 - 16.0, y - 5.0, m + 32.0, 42.0], 6.0, [0, 0, 0, 150]);
            u.center(Font::Head, W * 0.5, y, &words, WHITE);
        }
        if shown <= 0.0 {
            return;
        }
        let dark: Col = [6, 8, 12, 225];
        u.blend([v2(0.0, H - 200.0), v2(W, H - 200.0), v2(W, H), v2(0.0, H)], [fade(dark, 0.0), fade(dark, 0.0), fade(dark, shown), fade(dark, shown)]);
        u.text(Font::Head, 56.0, H - 118.0, tr(v.title[0], v.title[1]), fade(WHITE, shown));
        u.right(Font::Text, W - 56.0, H - 112.0, v.by, fade(MUSTARD, shown));
        u.icon(v2(68.0, H - 48.0), if self.paused { icon::PLAY } else { icon::PAUSE }, 0.95, fade(WHITE, shown));
        if v.length > 0.0 {
            let (x, w) = (96.0, W - 292.0);
            u.rect(x, H - 50.0, w, 4.0, fade(WHITE, 0.28 * shown));
            u.rect(x, H - 50.0, w * self.watch / v.length, 4.0, fade(MUSTARD, shown));
            u.disc(v2(x + w * self.watch / v.length, H - 48.0), 8.0, fade(MUSTARD, shown));
            u.right(Font::Text, W - 56.0, H - 60.0, &format!("{} / {}", span(self.watch), span(v.length)), fade(WHITE, shown));
        } else {
            u.disc(v2(104.0, H - 48.0), 6.0, fade(OXIDE, shown));
            u.text(Font::Text, 118.0, H - 60.0, tr("Canlı", "Live"), fade(WHITE, shown));
        }
    }
    fn music(&mut self, u: &mut Ui, g: &Game) {
        self.top(u, g, tr("Radyolar", "Radio"));
        if !g.telly_online() {
            u.text(Font::Head, 56.0, 130.0, tr("Televizyon internete bağlı değil.", "The television is not online."), WHITE);
            u.text(
                Font::Text,
                56.0,
                176.0,
                tr("Modemin açık, paketinin ödenmiş ve televizyonun izinli olduğuna bak.", "Check that the modem is on, the package is paid and the television is allowed."),
                fade(WHITE, 0.75),
            );
            return;
        }
        let k = self.at[0];
        for (i, s) in STATIONS.iter().enumerate() {
            let y = 116.0 + i as f32 * 104.0;
            u.round([56.0, y, 390.0, 88.0], 8.0, if i == k { [52, 128, 116, 255] } else { CARD });
            u.text(Font::Head, 78.0, y + 14.0, s.name, WHITE);
            u.right(Font::Text, 424.0, y + 20.0, s.dial, fade(WHITE, 0.8));
            let song = on_air(i, g.air).song().map_or("", |s| s.title);
            u.text(Font::Text, 78.0, y + 50.0, song, fade(WHITE, 0.75));
            if i == k {
                self.goal = [56.0, y, 390.0, 88.0];
            }
        }
        if let Some(s) = on_air(k, g.air).song() {
            u.text(Font::Name, 520.0, 120.0, s.title, WHITE);
            u.text(Font::Head, 520.0, 164.0, s.band, MUSTARD);
        }
        self.bars_of(u, [520.0, 230.0, 704.0, 330.0]);
    }
    /// Loudness of the last moments as standing bars.
    fn bars_of(&mut self, u: &mut Ui, [x, y, w, h]: [f32; 4]) {
        self.wave.push(audio::level());
        if self.wave.len() > 72 {
            self.wave.remove(0);
        }
        let step = w / 72.0;
        for (i, v) in self.wave.iter().enumerate() {
            let a = (v * h * 2.4).min(h) + 3.0;
            u.rect(x + i as f32 * step, y + (h - a) * 0.5, step * 0.58, a, fade(if i % 9 == 0 { MUSTARD } else { SEA }, 0.35 + 0.65 * i as f32 / 72.0));
        }
    }
    fn weather(&self, u: &mut Ui, g: &Game) {
        let day = smooth(5.0, 8.0, g.hour) * (1.0 - smooth(18.0, 21.0, g.hour));
        let tone = |a: [f32; 3], b: [f32; 3]| -> Col { [lerp(a[0], b[0], day) as u8, lerp(a[1], b[1], day) as u8, lerp(a[2], b[2], day) as u8, 255] };
        let (hi, lo) = (tone([14.0, 20.0, 40.0], [58.0, 116.0, 178.0]), tone([32.0, 40.0, 66.0], [142.0, 178.0, 204.0]));
        u.blend([v2(0.0, 0.0), v2(W, 0.0), v2(W, H), v2(0.0, H)], [hi, hi, lo, lo]);
        self.top(u, g, g.world.district(g.me.pos.xz()));
        u.text(Font::Clock, 56.0, 150.0, &format!("{:.0}°", g.temperature()), WHITE);
        u.text(Font::Name, 56.0, 226.0, sky_name(g.weather.cloud, g.weather.rain), WHITE);
        sky_sign(u, v2(W - 220.0, 210.0), 2.6, g.hour, [g.weather.cloud, g.weather.rain]);
        for (i, (c, r)) in g.weather.next.iter().skip(1).take(4).enumerate() {
            let x = 56.0 + i as f32 * 396.0;
            u.round([x, 430.0, 376.0, 210.0], 10.0, [255, 255, 255, 34]);
            let t = (g.hour + 2.5 * (i as f32 + 1.0)).rem_euclid(24.0);
            u.text(Font::Head, x + 20.0, 446.0, &format!("{:02}:00", t as u32), WHITE);
            sky_sign(u, v2(x + 60.0, 530.0), 1.1, t, [*c, *r]);
            u.text(Font::Text, x + 20.0, 596.0, sky_name(*c, *r), WHITE);
        }
    }
    fn photos(&mut self, u: &mut Ui, album: &Album) {
        u.text(Font::Head, 56.0, 34.0, tr("Fotoğraflar", "Photos"), WHITE);
        if album.list.is_empty() {
            u.center(Font::Head, W * 0.5, 320.0, tr("Telefonunda henüz fotoğraf yok.", "There are no photos on your phone yet."), WHITE);
            u.center(Font::Text, W * 0.5, 362.0, tr("Çektiklerin burada görünür.", "The ones you take show up here."), DIM);
            return;
        }
        let [r, c] = self.at;
        let scroll = r.saturating_sub(2) as f32 * 160.0;
        for (k, s) in album.list.iter().enumerate() {
            let (x, y) = (56.0 + (k % 5) as f32 * 236.0, 104.0 + (k / 5) as f32 * 160.0 - scroll);
            if (80.0..H).contains(&y) {
                u.image(x, y, 224.0, 146.0, s.texture, cover(s.size, 224.0 / 146.0), WHITE);
            }
            if k == r * 5 + c {
                self.goal = [x, y, 224.0, 146.0];
            }
        }
    }
    fn photo(&self, u: &mut Ui, album: &Album, k: usize) {
        u.rect(0.0, 0.0, W, H, [0, 0, 0, 255]);
        let Some(s) = album.list.get(k) else { return };
        let ratio = s.size[0] as f32 / s.size[1].max(1) as f32;
        let (w, h) = if ratio > W / H { (W, W / ratio) } else { (H * ratio, H) };
        u.image((W - w) * 0.5, (H - h) * 0.5, w, h, s.texture, [0.0, 0.0, 1.0, 1.0], WHITE);
        if self.bars > 0.0 {
            u.center(Font::Text, W * 0.5, H - 44.0, &format!("{} / {}", k + 1, album.list.len()), fade(WHITE, self.bars));
        }
    }
    fn setup(&mut self, u: &mut Ui, g: &Game) {
        self.top(u, g, tr("Ayarlar", "Settings"));
        let t = &g.telly;
        let timer = match TIMERS.at(t.timer) {
            0 => tr("Kapalı", "Off").to_owned(),
            _ => format!("{:.0} {}", (t.left * 60.0).ceil(), tr("dk kaldı", "min left")),
        };
        let rows = [
            (icon::VOLUME, ["Ses düzeyi", "Volume"], format!("{:.0}", t.volume)),
            (icon::SPEAKER, ["Ses çubuğu modu", "Sound bar mode"], tr(SOUNDS.at(t.sound)[0], SOUNDS.at(t.sound)[1]).to_owned()),
            (icon::COLOUR, ["Görüntü", "Picture"], tr(LOOKS.at(t.look).0[0], LOOKS.at(t.look).0[1]).to_owned()),
            (icon::MOON, ["Uyku zamanlayıcısı", "Sleep timer"], timer),
        ];
        for (i, (sign, name, value)) in rows.into_iter().enumerate() {
            let y = 120.0 + i as f32 * 98.0;
            u.round([56.0, y, 1168.0, 80.0], 8.0, CARD);
            u.icon(v2(102.0, y + 40.0), sign, 1.0, WHITE);
            u.text(Font::Head, 144.0, y + 23.0, tr(name[0], name[1]), WHITE);
            u.icon(v2(880.0, y + 40.0), icon::BACK, 0.6, DIM);
            u.icon(v2(1190.0, y + 40.0), icon::NEXT, 0.6, DIM);
            if i == 0 {
                u.rect(930.0, y + 38.0, 170.0, 4.0, fade(WHITE, 0.25));
                u.rect(930.0, y + 38.0, 170.0 * t.volume / 20.0, 4.0, MUSTARD);
                u.right(Font::Head, 1160.0, y + 23.0, &value, WHITE);
            } else {
                u.mid(Font::Head, 1035.0, y + 23.0, &value, WHITE);
            }
            if i == self.at[0] {
                self.goal = [56.0, y, 1168.0, 80.0];
            }
        }
    }

    fn live(&mut self, u: &mut Ui, g: &Game) {
        let n = g.telly.channel;
        match n {
            NEWS => {
                u.rect(0.0, 0.0, W, H, [22, 38, 56, 255]);
                u.shape([v2(860.0, 0.0), v2(W, 0.0), v2(W, H), v2(640.0, H)], [28, 48, 70, 255]);
                u.rect(0.0, 0.0, W, 96.0, OXIDE);
                u.text(Font::Figure, 48.0, 22.0, tr("AKŞAM POSTASI", "EVENING POST"), PAPER);
                u.right(Font::Figure, W - 48.0, 22.0, &clock(g), PAPER);
                let mut y = 136.0;
                if g.news.is_empty() {
                    u.text(Font::Head, 48.0, y, tr("Bugün bildirilen bir olay yok.", "No incidents reported today."), PAPER);
                }
                for (i, (t, [a, b])) in g.news.iter().enumerate() {
                    u.text(Font::Head, 48.0, y, t, MUSTARD);
                    for l in u.wrap(Font::Head, tr(a, b), W - 240.0) {
                        u.text(Font::Head, 180.0, y, &l, fade(PAPER, 1.0 - i as f32 * 0.14));
                        y += 36.0;
                    }
                    y += 18.0;
                    if y > H - 130.0 {
                        break;
                    }
                }
                u.rect(0.0, H - 64.0, W, 64.0, PAPER);
                let (me, w) = (g.me.pos.xz(), &g.world);
                let far = |c: &crate::world::Place| (w.node(crate::world::ni(c.node.0, c.node.1)) - me).len2();
                let city = w.cities().min_by(|a, b| far(a).total_cmp(&far(b))).map_or("", |c| c.name);
                let line = format!("{city}  ·  {}  ·  {:.0}°", sky_name(g.weather.cloud, g.weather.rain), g.temperature());
                u.text(Font::Head, 48.0, H - 48.0, &line, INK);
            }
            CAMERA => {
                self.picture(u, g);
                let line = format!("{}  {}", upper(g.world.district(g.me.pos.xz())), clock(g));
                u.rect(40.0, H - 96.0, u.measure(Font::Head, &line) + 32.0, 50.0, fade(INK, 0.75));
                u.text(Font::Head, 56.0, H - 86.0, &line, PAPER);
                if g.age.fract() < 0.6 {
                    u.disc(v2(W - 60.0, 60.0), 13.0, OXIDE);
                }
            }
            3 => {
                let shops = [Use::Arms, Use::Cafe, Use::Garage, Use::Clothes, Use::Barber, Use::Market, Use::Grill, Use::Sweets, Use::Phones, Use::Computers];
                let turn = (g.age / 6.0) as usize;
                let shop = shops.at(turn % shops.len());
                let back: Col = [OXIDE, MOSS, INK, SEA, MUSTARD].at(turn % 5);
                u.rect(0.0, 0.0, W, H, back);
                u.shape([v2(W * 0.62, 0.0), v2(W, 0.0), v2(W, H), v2(W * 0.42, H)], PAPER);
                u.text(Font::Figure, 56.0, 64.0, building_name_of(shop), PAPER);
                let items = crate::mirror::prices(g, shop);
                if let Some((name, price)) = items.get(turn / shops.len() % items.len().max(1)) {
                    for (k, l) in u.wrap(Font::Name, tr(&name[0], &name[1]), W * 0.38).iter().enumerate() {
                        u.text(Font::Name, 56.0, 190.0 + k as f32 * 44.0, l, PAPER);
                    }
                    u.text(Font::Clock, W * 0.64, H * 0.42, &format!("₺{price}"), INK);
                }
            }
            MUSIC => {
                u.rect(0.0, 0.0, W, H, INK);
                self.bars_of(u, [56.0, 190.0, W - 112.0, 360.0]);
                if let Some(s) = on_air(RELAY, g.air).song() {
                    u.text(Font::Name, 56.0, 56.0, s.title, PAPER);
                    u.text(Font::Head, 56.0, 104.0, s.band, MUSTARD);
                }
            }
            SPORT if self.linked => {
                self.picture(u, g);
                onair::overlay(u, g);
            }
            SPORT => onair::programme(u, g),
            _ => self.weather(u, g),
        }
        if self.bars > 0.0 {
            let k = self.bars.min(0.4) / 0.4;
            u.round([W * 0.5 - 220.0, H - 178.0, 440.0, 74.0], 10.0, fade([14, 16, 22, 235], k));
            u.text(Font::Figure, W * 0.5 - 196.0, H - 170.0, &(n + 1).to_string(), fade(MUSTARD, k));
            let name = CHANNELS.at(n);
            u.text(Font::Head, W * 0.5 - 140.0, H - 157.0, tr(name[0], name[1]), fade(WHITE, k));
            if n == SPORT && g.telly.cast.is_some() {
                u.right(Font::Text, W * 0.5 + 200.0, H - 152.0, tr("E  diğer maç", "E  other match"), fade(DIM, k));
            }
        }
    }
}
/// Part of a picture that fills a frame of another shape.
fn cover([w, h]: [u32; 2], frame: f32) -> [f32; 4] {
    let ratio = w as f32 / h.max(1) as f32;
    let (cu, cv) = if ratio > frame { ((1.0 - frame / ratio) * 0.5, 0.0) } else { (0.0, (1.0 - ratio / frame) * 0.5) };
    [cu, cv, 1.0 - cu, 1.0 - cv]
}

/// The screen seen from the sofa fills most of the window; what the remote does stands under it.
pub fn close_up(u: &mut Ui, picture: u32) {
    let (w, h) = (u.w, u.w * H / W);
    let y = ((u.h - h) * 0.5 - 8.0).max(0.0);
    u.rect(0.0, 0.0, u.w, u.h, [4, 4, 6, 255]);
    u.image(0.0, y, w, h, ffi::target_texture(picture), [0.0, 0.0, 1.0, 1.0], WHITE);
    let hint = tr("E  seç      Esc  geri      + -  ses      Q  televizyonu kapat", "E  select      Esc  back      + -  volume      Q  turn off");
    u.center(Font::Text, u.w * 0.5, u.h - 36.0, hint, fade(PAPER, 0.8));
}

impl Game {
    pub fn switch_tv(&mut self, on: bool) {
        let Some(r) = &mut self.room else { return };
        let me = self.me.pos;
        let near = (0..r.fixtures.len()).filter(|i| r.fixtures.get(*i).is_some_and(|f| f.kind == Fit::Tv)).min_by(|a, b| {
            let far = |i: usize| r.fixtures.get(i).map_or(0.0, |f| (r.frame.point(f.pos) - me).len2());
            far(*a).total_cmp(&far(*b))
        });
        let Some(i) = near else { return };
        if let Some(f) = r.fixtures.get_mut(i) {
            f.on = on;
        }
        if i < 64 {
            let [state, set] = self.fixtures.entry((r.building.id, r.switches(i))).or_default();
            *state = *state & !(1 << i) | u64::from(on) << i;
            *set |= 1 << i;
        }
        audio::ui(Snd::Switch);
    }
    /// Moves the eye to the screen and back.
    pub fn watch(&mut self, dt: f32) {
        if self.me.hp <= 0.0 || self.after.is_some() || self.fixture_frame(Fit::Tv).is_none() {
            self.telly.on = false;
        }
        self.telly.ease = approach(self.telly.ease, f32::from(self.telly.on), dt * 2.4 * (1.0 + 0.3 * self.runs(crate::rollout::TV)));
        let k = smooth(0.0, 1.0, self.telly.ease);
        let Some(f) = self.fixture_frame(Fit::Tv).filter(|_| k > 0.0) else { return };
        // The set faces its own −z.
        let far = 0.33 / 0.9 / (FOV * 0.5).tan();
        let (from, z) = (self.cam, -f.z);
        let z = from.z.lerp(z, k).norm();
        let x = UP.cross(z).norm();
        self.cam = Xf { x, y: z.cross(x), z, t: from.t.lerp(f.t - f.z * far, k) };
        self.fov = lerp(self.fov, FOV, k);
    }
    pub fn save_telly(&self, m: &mut BTreeMap<String, String>) {
        let t = &self.telly;
        let seen = t.seen.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        m.insert("telly".into(), format!("{} {} {} {}", t.volume, t.sound, t.look, t.channel));
        m.insert("telly_seen".into(), seen);
    }
    pub fn load_telly(&mut self, m: &BTreeMap<String, String>) {
        self.telly = Telly::default();
        if let [volume, sound, look, channel] = crate::config::list(m, "telly")[..] {
            let t = &mut self.telly;
            (t.volume, t.sound, t.look, t.channel) = (volume.clamp(0.0, 20.0), (sound as usize).min(2), (look as usize).min(2), (channel as usize).min(4));
        }
        for (a, b) in self.telly.seen.iter_mut().zip(crate::config::list(m, "telly_seen")) {
            *a = b as u32;
        }
    }
}
