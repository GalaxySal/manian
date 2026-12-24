//! The phone: a touch screen over the running game, with every app reading and changing the live world.
use crate::audio::{self, Snd};
use crate::cargo::FIRMS;
use crate::cell::{HER, SERVICES, contact};
use crate::city::Use;
use crate::config::{Act, Input, MOUSE, Settings};
use crate::ffi;
use crate::game::{Game, JobKind};
use crate::hud::Atlas;
use crate::mall::{Deal, KERVAN, Leaf, MANDAL, RIHTIM, front};
use crate::math::*;
use crate::photo::{self, Picture};
use crate::radio::{STATIONS, on_air};
use crate::tv::sky_name;
use crate::ui::{Col, Font, Ui, fade, icon, tr};

pub const W: f32 = 318.0;
const H: f32 = 668.0;
const EDGE: f32 = 8.0;
/// Page area inside the glass, below the status bar and above the gesture bar.
const TOP: f32 = 40.0;
const LOW: f32 = H - 34.0;
const ACCENT: Col = [18, 122, 138, 255];
pub const WHITE: Col = [255, 255, 255, 255];
const GOOD: Col = [46, 140, 92, 255];
const BAD: Col = [196, 62, 48, 255];
const WALLS: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum App {
    Home,
    Map,
    Cargo,
    Firm(usize),
    Taxi,
    Inbox,
    Letter(usize),
    Bank,
    Weather,
    News,
    Music,
    Camera,
    Gallery,
    Picture(usize),
    Calls,
    Settings,
    Power,
    /// What he has got better at.
    Skills,
    /// One of the three shops, open at a page.
    Mall(usize, Leaf),
}
#[derive(Clone, Copy, Debug)]
pub enum Tap {
    Open(App),
    Back,
    Home,
    Nearest(Use),
    Bills,
    Standing,
    House,
    Way(V2),
    Unmark,
    SignOn(usize),
    Quit,
    Cab(V2),
    Dial(usize),
    HangUp,
    Tune(usize),
    Dark,
    Silent,
    Saver,
    Wall(usize),
    Paper(usize),
    Drop(usize),
    Shutter,
    Deal(Deal),
}

#[derive(Default)]
pub struct Phone {
    rise: f32,
    app: Option<App>,
    trail: Vec<App>,
    finger: V2,
    /// Seconds since the last touch, for the ripple.
    touch: f32,
    scroll: f32,
    aim: f32,
    limit: f32,
    fresh: f32,
    hits: Vec<([f32; 4], Tap)>,
    pub album: photo::Album,
    snap: bool,
    blink: f32,
    said: Option<([&'static str; 2], f32)>,
}

/// Lays out one page from top to bottom and records what can be touched.
pub struct Sheet<'a> {
    pub u: &'a mut Ui,
    hits: &'a mut Vec<([f32; 4], Tap)>,
    pub o: V2,
    pub y: f32,
    dark: bool,
    finger: V2,
}
impl Sheet<'_> {
    pub fn ink(&self) -> Col {
        if self.dark { [240, 241, 243, 255] } else { [22, 25, 30, 255] }
    }
    pub fn dim(&self) -> Col {
        if self.dark { [152, 158, 168, 255] } else { [104, 110, 120, 255] }
    }
    pub fn card(&self) -> Col {
        if self.dark { [32, 36, 43, 255] } else { [255, 255, 255, 255] }
    }
    /// Registers an area in phone coordinates, cut to the page.
    pub fn tap(&mut self, [x, y, w, h]: [f32; 4], t: Tap) -> bool {
        let (a, b) = (y.max(TOP), (y + h).min(LOW));
        if b - a > 6.0 {
            self.hits.push(([x, a, w, b - a], t));
        }
        let f = self.finger;
        f.x >= x && f.x <= x + w && f.y >= a && f.y <= b
    }
    pub fn heading(&mut self, s: &str) {
        let c = self.ink();
        self.u.text(Font::Head, self.o.x + 22.0, self.o.y + self.y + 2.0, s, c);
        self.y += 46.0;
    }
    pub fn label(&mut self, s: &str) {
        let c = self.dim();
        self.u.text(Font::Small, self.o.x + 24.0, self.o.y + self.y + 6.0, s, c);
        self.y += 28.0;
    }
    pub fn text(&mut self, f: Font, s: &str, c: Col) {
        for l in self.u.wrap(f, s, W - 48.0) {
            self.u.text(f, self.o.x + 24.0, self.o.y + self.y, &l, c);
            self.y += self.u.line_height(f);
        }
        self.y += 6.0;
    }
    /// Badge, title, second line and a value at the right.
    pub fn row(&mut self, badge: (char, Col), title: &str, sub: &str, end: (&str, Col), tap: Option<Tap>) {
        let h = 60.0;
        let r = [12.0, self.y, W - 24.0, h];
        let over = tap.is_some_and(|t| self.tap(r, t));
        let card = self.card();
        let (x, y) = (self.o.x + r[0], self.o.y + r[1]);
        self.u.round([x, y, r[2], h], 14.0, card);
        if over {
            let c = fade(self.ink(), 0.07);
            self.u.round([x, y, r[2], h], 14.0, c);
        }
        self.u.round([x + 10.0, y + 11.0, 38.0, 38.0], 11.0, badge.1);
        self.u.icon(v2(x + 29.0, y + 30.0), badge.0, 0.82, WHITE);
        let room = r[2] - 58.0 - 14.0 - self.u.measure(Font::Label, end.0) - 6.0;
        let (ink, dim) = (self.ink(), self.dim());
        let cut = |u: &Ui, f: Font, s: &str| {
            let mut s = s.to_string();
            if u.measure(f, &s) > room {
                while u.measure(f, &s) > room - 10.0 && s.pop().is_some() {}
                s = format!("{}…", s.trim_end());
            }
            s
        };
        let title = cut(self.u, Font::Label, title);
        self.u.text(Font::Label, x + 58.0, y + if sub.is_empty() { 19.0 } else { 9.0 }, &title, ink);
        let sub = cut(self.u, Font::Small, sub);
        self.u.text(Font::Small, x + 58.0, y + 31.0, &sub, dim);
        let w = self.u.measure(Font::Label, end.0);
        self.u.text(Font::Label, x + r[2] - 14.0 - w, y + 19.0, end.0, end.1);
        self.y += h + 6.0;
    }
    pub fn button(&mut self, s: &str, col: Col, tap: Option<Tap>) {
        let r = [16.0, self.y + 4.0, W - 32.0, 44.0];
        let over = tap.is_some_and(|t| self.tap(r, t));
        let (x, y) = (self.o.x + r[0], self.o.y + r[1]);
        self.u.round([x, y, r[2], r[3]], 22.0, if tap.is_some() { col } else { fade(self.dim(), 0.35) });
        if over {
            self.u.round([x, y, r[2], r[3]], 22.0, fade(WHITE, 0.14));
        }
        self.u.mid(Font::Label, x + r[2] * 0.5, y + 11.0, s, WHITE);
        self.y += 56.0;
    }
    pub fn switch(&mut self, i: char, s: &str, on: bool, tap: Tap) {
        self.row((i, if on { ACCENT } else { [122, 128, 138, 255] }), s, "", ("", WHITE), Some(tap));
        let (x, y) = (self.o.x + W - 74.0, self.o.y + self.y - 66.0 + 18.0);
        self.u.round([x, y, 44.0, 24.0], 12.0, if on { ACCENT } else { fade(self.dim(), 0.5) });
        self.u.round([x + if on { 22.0 } else { 2.0 }, y + 2.0, 20.0, 20.0], 10.0, WHITE);
    }
}

fn metres(d: f32) -> String {
    if d < 1000.0 { format!("{:.0} m", (d / 10.0).round() * 10.0) } else { format!("{:.1} km", d / 1000.0) }
}
fn deeper(c: Col, k: f32) -> Col {
    let [r, g, b, a] = c;
    [r, g, b].map(|v| (f32::from(v) * k) as u8).into_iter().chain([a]).collect::<Vec<_>>().try_into().unwrap_or(c)
}

impl Phone {
    fn app(&self) -> App {
        self.app.unwrap_or(App::Home)
    }
    fn go(&mut self, a: App) {
        if a == App::Home {
            self.trail.clear();
        } else {
            self.trail.push(self.app());
        }
        self.show(a);
    }
    fn show(&mut self, a: App) {
        self.app = Some(a);
        (self.scroll, self.aim, self.fresh, self.said) = (0.0, 0.0, 0.0, None);
        self.hits.clear();
    }
    fn put_away(&mut self, g: &mut Game) {
        g.cell.on = false;
        g.cell.lens = None;
        if self.app() == App::Camera {
            self.show(App::Home);
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe(&mut self, g: &mut Game, page: usize) {
        let pages = [
            App::Home,
            App::Map,
            App::Cargo,
            App::Firm(0),
            App::Taxi,
            App::Inbox,
            App::Letter(0),
            App::Bank,
            App::Weather,
            App::News,
            App::Music,
            App::Camera,
            App::Gallery,
            App::Picture(0),
            App::Calls,
            App::Settings,
            App::Power,
            App::Skills,
            App::Mall(KERVAN, Leaf::Aisle(0)),
            App::Mall(MANDAL, Leaf::Aisle(0)),
            App::Mall(RIHTIM, Leaf::Cars),
            App::Mall(RIHTIM, Leaf::Finds),
            App::Mall(RIHTIM, Leaf::Mine),
            App::Mall(KERVAN, Leaf::Basket),
            App::Mall(KERVAN, Leaf::Orders),
            App::Mall(MANDAL, Leaf::Ware(31)),
        ];
        g.cell.on = true;
        self.touch = 9.0;
        if let Some(a) = pages.get(page) {
            self.act(g, Tap::Open(*a));
        }
    }

    /// Takes the buttons while the screen is up; walking and driving go on underneath.
    pub fn update(&mut self, g: &mut Game, input: &mut Input, set: &Settings, dt: f32) {
        (self.touch, self.fresh) = (self.touch + dt, self.fresh + dt);
        self.blink = (self.blink - dt * 4.0).max(0.0);
        if let Some(s) = &mut self.said {
            s.1 -= dt;
            if s.1 <= 0.0 {
                self.said = None;
            }
        }
        let free = g.me.hp > 0.0 && g.after.is_none() && g.shop.is_none() && g.mirror.is_none() && !g.sleep.on && !g.me.swim && !g.folk.talking();
        // On the pad the horn and the phone share a button; behind the wheel it is the horn.
        let own = set.keys.get(Act::Phone as usize).is_some_and(|k| input.key(*k));
        let asked = if g.riding.is_some() { own } else { input.pressed(set, Act::Phone) };
        if g.cell.on && !free {
            self.put_away(g);
        } else if asked && (free || g.cell.on) {
            g.cell.on = !g.cell.on;
            audio::ui(Snd::Tick);
            if g.cell.on {
                (self.finger, self.touch) = (v2(W * 0.5, H * 0.55), 9.0);
                if g.cell.banner > 0.0 {
                    self.go(App::Home);
                    self.go(App::Inbox);
                }
            } else {
                self.put_away(g);
            }
            input.sleep(false);
        }
        if g.cell.on && !g.cell.photo.is_empty() {
            self.album.load();
        }
        self.rise = approach(self.rise, f32::from(g.cell.on), dt * 5.0);
        if !g.cell.on {
            return;
        }
        let dead = g.mains.phone.charge <= 0.0;
        // The best phone sees wider and further, and its screen follows the finger more closely.
        let best = g.pocket.model == crate::gadgets::FLAGSHIP;
        let camera = self.app() == App::Camera && !dead;
        g.cell.lens = camera.then(|| g.cell.lens.unwrap_or(1.0));
        if input.key(0x1B) {
            self.put_away(g);
        } else if input.key(MOUSE + 1) || input.key(0x08) || input.pad_key(0x2000) {
            self.act(g, Tap::Back);
        } else if camera {
            if let Some(z) = &mut g.cell.lens {
                let [near, far] = if best { [0.6, 10.0] } else { [1.0, 6.0] };
                *z = (*z * 1.18f32.powi(input.wheel)).clamp(near, far);
            }
            if input.key(MOUSE) || input.key(0x0D) || input.pad_key(0x1000) {
                self.act(g, Tap::Shutter);
            }
        } else if !dead {
            let (mouse, pad) = input.steer();
            self.finger += mouse * 0.62 + v2(pad.x, -pad.y) * (520.0 * dt);
            self.finger = v2(self.finger.x.clamp(EDGE, W - EDGE), self.finger.y.clamp(EDGE, H - EDGE));
            for (key, bit, d) in [(0x25, 4, v2(-1.0, 0.0)), (0x27, 8, v2(1.0, 0.0)), (0x26, 1, v2(0.0, -1.0)), (0x28, 2, v2(0.0, 1.0))] {
                if input.key(key) || input.pad_key(bit) {
                    self.step(d);
                }
            }
            self.aim = (self.aim - input.wheel as f32 * 70.0).clamp(0.0, self.limit);
            if input.key(MOUSE) || input.key(0x0D) || input.pad_key(0x1000) {
                self.touch = 0.0;
                let f = self.finger;
                let hit = self.hits.iter().rev().find(|(r, _)| f.x >= r[0] && f.x <= r[0] + r[2] && f.y >= r[1] && f.y <= r[1] + r[3]).map(|h| h.1);
                if let Some(t) = hit {
                    self.act(g, t);
                }
            }
        }
        self.scroll = damp(self.scroll, self.aim, if best { 30.0 } else { 16.0 }, dt);
        input.sleep(camera);
    }
    /// Moves the finger to the closest thing to touch in one direction.
    fn step(&mut self, d: V2) {
        let f = self.finger;
        let next = self.hits.iter().map(|(r, _)| v2(r[0] + r[2] * 0.5, r[1] + r[3] * 0.5)).filter(|c| (*c - f).dot(d) > 6.0).min_by(|a, b| {
            let far = |c: V2| (c - f).dot(d) + (c - f).dot(d.perp()).abs() * 2.2;
            far(*a).total_cmp(&far(*b))
        });
        match next {
            Some(c) => self.finger = c,
            None => self.aim = (self.aim + d.y * 90.0).clamp(0.0, self.limit),
        }
    }

    fn act(&mut self, g: &mut Game, t: Tap) {
        audio::ui(if matches!(t, Tap::Shutter) { Snd::Click } else { Snd::Tick });
        match t {
            Tap::Open(a) => {
                if let App::Letter(i) = a
                    && let Some(m) = g.cell.inbox.get_mut(i)
                {
                    m.read = true;
                }
                if matches!(a, App::Gallery | App::Settings | App::Picture(_)) {
                    self.album.load();
                }
                self.go(a);
            }
            Tap::Back => match self.trail.pop() {
                Some(a) => self.show(a),
                None => self.put_away(g),
            },
            Tap::Home => self.go(App::Home),
            Tap::Saver => g.mains.phone.saver = !g.mains.phone.saver,
            Tap::Bills => g.pay_bills(),
            Tap::Standing => g.toggle_standing(),
            Tap::Nearest(u) => match g.nearest_of(u) {
                Some(b) => self.mark(g, b.door_pos().xz()),
                None => self.said = Some((["Yakında yok.", "None nearby."], 3.0)),
            },
            Tap::House => {
                let home = g.front_door();
                self.mark(g, home);
            }
            Tap::Way(p) => {
                self.mark(g, p);
                self.go(App::Map);
            }
            Tap::Unmark => {
                g.way = None;
                g.reroute();
            }
            Tap::SignOn(k) => {
                let s = g.sign_on(k);
                self.said = Some((s, 5.0));
            }
            Tap::Quit => g.fail(["", ""]),
            Tap::Cab(p) => {
                let s = g.book_cab(p);
                self.said = Some((s, 5.0));
            }
            Tap::Dial(k) => g.dial(k),
            Tap::HangUp => g.hang_up(),
            Tap::Tune(k) => g.cell.tune = if g.cell.tune == k { 0 } else { k },
            Tap::Dark => g.cell.dark = !g.cell.dark,
            Tap::Silent => g.cell.silent = !g.cell.silent,
            Tap::Wall(k) => {
                g.cell.wall = k;
                g.cell.photo.clear();
            }
            Tap::Paper(i) => {
                g.cell.photo = self.album.list.get(i).map(photo::Shot::name).unwrap_or_default();
                self.go(App::Home);
            }
            Tap::Drop(i) => {
                if self.album.remove(i).is_some_and(|n| n == g.cell.photo) {
                    g.cell.photo.clear();
                }
                self.act(g, Tap::Back);
            }
            Tap::Shutter => self.snap = true,
            Tap::Deal(d) => {
                let said = g.trade(d);
                match d {
                    Deal::Pay(s) if g.mall.in_basket(s).next().is_none() => self.show(App::Mall(s, Leaf::Orders)),
                    Deal::Post(lot, _) if g.mall.ads.iter().any(|a| a.lot == lot) => self.show(App::Mall(RIHTIM, Leaf::Mine)),
                    _ => {}
                }
                self.said = said.map(|s| (s, 4.0));
            }
        }
    }
    fn mark(&mut self, g: &mut Game, p: V2) {
        g.way = Some(p);
        g.reroute();
    }
    /// Whether one of the shops is on the screen.
    pub fn shopping(&self, g: &Game) -> bool {
        g.cell.on && matches!(self.app(), App::Mall(..))
    }
    /// Keeps the frame just drawn if the shutter was pressed; call before anything is drawn over it.
    pub fn expose(&mut self, g: &mut Game, size: [u32; 2]) {
        if !std::mem::take(&mut self.snap) {
            return;
        }
        let mut rgba = vec![0u8; (size[0] * size[1] * 4) as usize];
        self.album.load();
        let kept = ffi::readback(&mut rgba).then(|| photo::shrink(Picture { size, rgba }, 1920)).and_then(|p| photo::store(&p).map(|path| (path, p)));
        match kept {
            Some((path, p)) => {
                self.album.add(path, p);
                self.blink = 1.0;
            }
            None => g.note(tr("Fotoğraf kaydedilemedi.", "The photo could not be saved.")),
        }
    }

    pub fn draw(&mut self, u: &mut Ui, g: &Game, atlas: &Atlas) {
        let away = !g.cell.on;
        if g.cell.lens.is_some() && self.app() == App::Camera {
            self.finder(u, g);
            return;
        }
        if away && g.cell.banner > 0.0 && self.rise <= 0.0 && !g.cell.silent {
            Self::banner(u, g);
        }
        if self.rise <= 0.0 {
            return;
        }
        let k = 1.0 - (1.0 - self.rise).powi(3);
        let o = v2(u.w - 30.0 - W, u.h - (H + 24.0) * k);
        u.round([o.x - 3.0, o.y + 3.0, W + 8.0, H + 8.0], 48.0, [0, 0, 0, 70]);
        u.round([o.x - 2.0, o.y + 150.0, 6.0, 54.0], 2.0, [70, 78, 84, 255]);
        u.round([o.x + W - 4.0, o.y + 170.0, 6.0, 78.0], 2.0, [70, 78, 84, 255]);
        let [r, g1, b, _] = g.shell();
        let edge = [r, g1, b].map(|c| c.saturating_add(46));
        u.round([o.x, o.y, W, H], 46.0, [edge[0], edge[1], edge[2], 255]);
        u.round([o.x + 1.5, o.y + 1.5, W - 3.0, H - 3.0], 44.5, [r, g1, b, 255]);
        u.round([o.x + 4.0, o.y + 4.0, W - 8.0, H - 8.0], 42.0, [6, 7, 9, 255]);
        let glass = [o.x + EDGE, o.y + EDGE, W - EDGE * 2.0, H - EDGE * 2.0];
        self.hits.clear();
        if g.mains.phone.charge <= 0.0 {
            u.mid(Font::Label, o.x + W * 0.5, o.y + H * 0.44, tr("Pil bitti", "Battery empty"), [190, 194, 200, 255]);
            u.mid(
                Font::Small,
                o.x + W * 0.5,
                o.y + H * 0.44 + 28.0,
                if g.phone_source().is_some() { tr("Şarj oluyor, birazdan açılır", "Charging, back in a moment") } else { tr("Arabada veya evinde şarj olur", "Charges in a car or at home") },
                [130, 136, 144, 255],
            );
            return;
        }
        let dark = g.cell.dark;
        let home = self.app() == App::Home && g.cell.call.is_none();
        if home {
            self.wallpaper(u, glass, g);
        } else {
            u.round(glass, 38.0, if dark { [15, 17, 21, 255] } else { [239, 240, 243, 255] });
        }
        let mut hits = std::mem::take(&mut self.hits);
        let slide = (1.0 - (self.fresh * 7.0).min(1.0)).powi(3) * 18.0;
        let clip = [o.x + EDGE, o.y + TOP, W - EDGE * 2.0, LOW - TOP];
        let mut s = Sheet { u, hits: &mut hits, o: o + v2(0.0, slide), y: TOP + 6.0 - self.scroll, dark, finger: self.finger };
        if g.cell.call.is_some() {
            Self::calling(&mut s, g);
        } else if home {
            Self::home(&mut s, g);
        } else {
            s.u.clip(Some(clip));
            self.page(&mut s, g, atlas);
            self.limit = (s.y + self.scroll - LOW + 12.0).max(0.0);
            s.u.clip(None);
        }
        if let Some((t, left)) = &self.said {
            let a = (left * 3.0).min(1.0);
            let lines = s.u.wrap(Font::Small, tr(t[0], t[1]), W - 76.0);
            let h = lines.len() as f32 * 19.0 + 18.0;
            s.u.round([o.x + 20.0, o.y + LOW - h - 8.0, W - 40.0, h], 14.0, fade([28, 32, 38, 255], a * 0.96));
            for (i, l) in lines.iter().enumerate() {
                s.u.mid(Font::Small, o.x + W * 0.5, o.y + LOW - h + i as f32 * 19.0, l, fade(WHITE, a));
            }
        }
        let bar = if home || dark { WHITE } else { [22, 25, 30, 255] };
        Self::status(u, o, g, bar);
        u.round([o.x + W * 0.5 - 52.0, o.y + H - 19.0, 104.0, 4.5], 2.2, fade(bar, 0.8));
        hits.push(([W * 0.5 - 70.0, H - 32.0, 140.0, 24.0], Tap::Home));
        self.hits = hits;
        // Ordinary glass washes out in the sun.
        let glare = g.glare();
        if glare > 0.01 {
            u.round(glass, 38.0, fade([226, 232, 236, 255], glare * 0.24));
        }
        if g.cell.on {
            let f = o + self.finger;
            let k = (self.touch * 4.0).min(1.0);
            if k < 1.0 {
                let r = lerp(10.0, 26.0, k);
                u.round([f.x - r, f.y - r, r * 2.0, r * 2.0], r, fade(ACCENT, 0.4 * (1.0 - k)));
            }
            u.round([f.x - 10.0, f.y - 10.0, 20.0, 20.0], 10.0, [20, 24, 28, 90]);
            u.round([f.x - 8.5, f.y - 8.5, 17.0, 17.0], 8.5, [255, 255, 255, 170]);
        }
    }

    fn banner(u: &mut Ui, g: &Game) {
        let Some(m) = g.cell.inbox.front() else { return };
        let a = g.cell.banner.min(1.0) * ((6.0 - g.cell.banner) * 4.0).clamp(0.0, 1.0);
        let (w, h) = (330.0, 74.0);
        let (x, y) = (u.w - 28.0 - w, 108.0);
        u.round([x, y, w, h], 18.0, fade([28, 32, 38, 255], a * 0.94));
        u.round([x + 12.0, y + 14.0, 40.0, 40.0], 12.0, fade(ACCENT, a));
        u.icon(v2(x + 32.0, y + 34.0), icon::CHAT, 0.85, fade(WHITE, a));
        u.text(Font::Label, x + 64.0, y + 8.0, tr(&m.who[0], &m.who[1]), fade(WHITE, a));
        for (i, l) in u.wrap(Font::Small, tr(&m.body[0], &m.body[1]), w - 82.0).iter().take(2).enumerate() {
            u.text(Font::Small, x + 64.0, y + 30.0 + i as f32 * 18.0, l, fade([206, 210, 216, 255], a));
        }
    }

    fn status(u: &mut Ui, o: V2, g: &Game, c: Col) {
        let y = o.y + 17.0;
        u.text(Font::Label, o.x + 34.0, y - 2.0, &g.stamp(), c);
        u.round([o.x + W * 0.5 - 7.0, y + 1.0, 14.0, 14.0], 7.0, [4, 5, 6, 255]);
        let n = g.bars();
        let home = g.online();
        for i in 0..4 {
            let h = 4.0 + i as f32 * 2.6;
            u.round([o.x + W - 98.0 + i as f32 * 5.0, y + 14.0 - h, 3.4, h], 1.2, fade(c, if i < n { 1.0 } else { 0.3 }));
        }
        if home {
            u.icon(v2(o.x + W - 60.0, y + 8.0), icon::WIFI, 0.5, c);
        } else {
            u.text(Font::Small, o.x + W - 74.0, y - 1.0, "4.5G", c);
        }
        let x = o.x + W - 44.0;
        u.round([x, y + 3.0, 21.0, 11.0], 3.2, fade(c, 0.35));
        let col = if g.phone_source().is_some() {
            GOOD
        } else if g.mains.phone.charge < 0.15 {
            BAD
        } else {
            c
        };
        u.round([x + 1.5, y + 4.5, (18.0 * g.mains.phone.charge).max(3.0), 8.0], 2.0, col);
        u.round([x + 22.0, y + 6.5, 2.0, 4.0], 1.0, fade(c, 0.5));
        if g.cell.silent {
            u.icon(v2(o.x + 88.0, y + 8.0), icon::MUTE, 0.5, c);
        }
    }

    /// Four painted backgrounds, or one of the player's own photographs.
    fn wallpaper(&self, u: &mut Ui, r: [f32; 4], g: &Game) {
        if let Some(photo::Shot { texture, size, .. }) = self.album.find(&g.cell.photo) {
            u.round(r, 38.0, [8, 9, 11, 255]);
            let part = (r[2] / r[3]) / (size[0] as f32 / size[1] as f32);
            // Rounded corners: three strips narrower at the top and bottom.
            for i in 0..38 {
                let y = i as f32;
                let cut = 38.0 - (38.0f32.powi(2) - (38.0 - y - 0.5).powi(2)).max(0.0).sqrt();
                for flip in [false, true] {
                    let t = if flip { r[3] - y - 1.0 } else { y };
                    let (a, b) = (cut / r[2], t / r[3]);
                    let across = |k: f32| 0.5 + (k - 0.5) * part;
                    u.image(r[0] + cut, r[1] + t, r[2] - cut * 2.0, 1.02, *texture, [across(a), b, across(1.0 - a), b + 1.0 / r[3]], [215, 215, 215, 255]);
                }
            }
            u.image(r[0], r[1] + 38.0, r[2], r[3] - 76.0, *texture, [0.5 - part * 0.5, 38.0 / r[3], 0.5 + part * 0.5, 1.0 - 38.0 / r[3]], [215, 215, 215, 255]);
            return;
        }
        let skies: [[Col; 3]; WALLS] = [
            [[36, 62, 92, 255], [226, 138, 96, 255], [40, 44, 64, 255]],
            [[20, 78, 88, 255], [130, 190, 178, 255], [16, 52, 60, 255]],
            [[96, 44, 52, 255], [236, 178, 116, 255], [58, 30, 42, 255]],
            [[14, 18, 34, 255], [66, 82, 128, 255], [8, 10, 20, 255]],
        ];
        let [top, low, hill] = skies.at(g.cell.wall % WALLS);
        let mix = |k: f32| -> Col { [0, 1, 2, 3].map(|i| lerp(f32::from(top.at(i)), f32::from(low.at(i)), k) as u8) };
        u.round(r, 38.0, mix(0.0));
        let n = 44;
        let (from, to) = (r[1] + 38.0, r[1] + r[3] * 0.74);
        for i in 0..n {
            let (a, b) = (lerp(from, to, i as f32 / n as f32), lerp(from, to, (i + 1) as f32 / n as f32));
            u.rect(r[0], a, r[2], b - a + 0.6, mix((i as f32 / n as f32).powf(1.4)));
        }
        let sun = v2(r[0] + r[2] * 0.68, r[1] + r[3] * 0.55);
        for (k, a) in [(74.0, 0.1), (52.0, 0.16), (32.0, 0.9)] {
            u.round([sun.x - k, sun.y - k, k * 2.0, k * 2.0], k, fade([255, 240, 214, 255], a));
        }
        u.round([r[0], r[1] + r[3] * 0.86, r[2], r[3] * 0.14], 38.0, deeper(hill, 0.62));
        for (layer, (base, tall)) in [(0.66, 0.1), (0.74, 0.08), (0.83, 0.06)].into_iter().enumerate() {
            let c = deeper(hill, 1.25 - layer as f32 * 0.3);
            let ridge = |i: i32| {
                let t = i as f32 / 36.0;
                let v = (t * 5.0 + layer as f32 * 2.1).sin() * 0.5 + (t * 13.0 + layer as f32 * 4.0).sin() * 0.24;
                v2(r[0] + r[2] * t, r[1] + r[3] * (base + 0.02 - tall * (0.5 + v * 0.6)))
            };
            let floor = r[1] + r[3] * if layer == 2 { 0.93 } else { 0.86 };
            for i in 0..36 {
                let (a, b) = (ridge(i), ridge(i + 1));
                u.shape([a, b, v2(b.x, floor), v2(a.x, floor)], c);
            }
        }
    }

    fn home(s: &mut Sheet, g: &Game) {
        let o = s.o;
        s.u.mid(Font::Clock, o.x + W * 0.5, o.y + 62.0, &g.stamp(), WHITE);
        let sky = format!("{}  ·  {:.0}°  {}", if tr("a", "b") == "a" { format!("{}. gün", g.day) } else { format!("Day {}", g.day) }, g.temperature(), sky_name(g.weather.cloud, g.weather.rain));
        s.u.mid(Font::Label, o.x + W * 0.5, o.y + 130.0, &sky, fade(WHITE, 0.92));
        let shop = |k: usize, l: Leaf| {
            let f = front(k);
            (App::Mall(k, l), f.sign, f.color, tr(f.name[0], f.name[1]))
        };
        let tiles: [(App, char, Col, &str); 16] = [
            (App::Map, icon::PIN, [38, 140, 96, 255], tr("Harita", "Map")),
            (App::Cargo, icon::PARCEL, [206, 122, 34, 255], tr("Kargo", "Cargo")),
            (App::Taxi, icon::CAR, [214, 160, 24, 255], tr("Taksi", "Cab")),
            (App::Bank, icon::CARD, [34, 78, 132, 255], tr("Banka", "Bank")),
            (App::Weather, icon::CLOUD, [70, 142, 186, 255], tr("Hava", "Weather")),
            (App::News, icon::PAPER, [176, 56, 44, 255], tr("Haberler", "News")),
            (App::Music, icon::MUSIC, [142, 58, 104, 255], tr("Radyo", "Radio")),
            (App::Gallery, icon::PHOTO, [96, 88, 156, 255], tr("Galeri", "Gallery")),
            shop(KERVAN, Leaf::Aisle(0)),
            shop(MANDAL, Leaf::Aisle(0)),
            shop(RIHTIM, Leaf::Cars),
            (App::Skills, icon::CLIMB, [52, 116, 122, 255], tr("Beceriler", "Skills")),
            (App::Calls, icon::CALL, [46, 150, 84, 255], tr("Telefon", "Phone")),
            (App::Inbox, icon::CHAT, ACCENT, tr("Mesajlar", "Messages")),
            (App::Camera, icon::CAMERA, [84, 92, 104, 255], tr("Kamera", "Camera")),
            (App::Settings, icon::GEAR, [110, 118, 130, 255], tr("Ayarlar", "Settings")),
        ];
        s.u.round([o.x + 18.0, o.y + H - 124.0, W - 36.0, 84.0], 28.0, [255, 255, 255, 46]);
        for (i, (app, sign, col, name)) in tiles.into_iter().enumerate() {
            let dock = i >= 12;
            let x = 28.0 + if dock { i - 12 } else { i % 4 } as f32 * 69.0;
            let y = if dock { H - 111.0 } else { 236.0 + (i / 4) as f32 * 96.0 };
            let over = s.tap([x - 4.0, y - 4.0, 64.0, 78.0], Tap::Open(app));
            let grow = if over { 2.0 } else { 0.0 };
            s.u.round([o.x + x - grow, o.y + y - grow, 56.0 + grow * 2.0, 56.0 + grow * 2.0], 17.0, col);
            s.u.icon(o + v2(x + 28.0, y + 28.0), sign, 1.12, WHITE);
            if !dock {
                s.u.mid(Font::Small, o.x + x + 28.0, o.y + y + 60.0, name, WHITE);
            }
            let n = g.unread();
            if app == App::Inbox && n > 0 {
                s.u.round([o.x + x + 42.0, o.y + y - 6.0, 21.0, 21.0], 10.5, BAD);
                s.u.mid(Font::Small, o.x + x + 52.5, o.y + y - 4.5, &n.to_string(), WHITE);
            }
        }
    }

    fn calling(s: &mut Sheet, g: &Game) {
        let Some(c) = &g.cell.call else { return };
        let (o, ink, dim) = (s.o, s.ink(), s.dim());
        let mid = o.x + W * 0.5;
        let pulse = if c.answer.is_none() { (g.age * 4.0).sin() * 4.0 } else { 0.0 };
        s.u.round([mid - 52.0 - pulse, o.y + 130.0 - pulse, 104.0 + pulse * 2.0, 104.0 + pulse * 2.0], 60.0, fade(ACCENT, 0.25));
        s.u.round([mid - 44.0, o.y + 138.0, 88.0, 88.0], 44.0, ACCENT);
        let sign = match c.who {
            0 => icon::CAR,
            1 => icon::WRENCH,
            2 => icon::HEART,
            _ => icon::PARCEL,
        };
        s.u.icon(v2(mid, o.y + 182.0), sign, 1.7, WHITE);
        s.u.mid(Font::Head, mid, o.y + 252.0, contact(c.who), ink);
        match c.answer {
            None => s.u.mid(Font::Label, mid, o.y + 292.0, tr("Çalıyor", "Ringing"), dim),
            Some([a, b]) => {
                for (i, l) in s.u.wrap(Font::Label, tr(a, b), W - 70.0).iter().enumerate() {
                    s.u.mid(Font::Label, mid, o.y + 300.0 + i as f32 * 24.0, l, ink);
                }
            }
        }
        s.tap([W * 0.5 - 36.0, H - 156.0, 72.0, 72.0], Tap::HangUp);
        s.u.round([mid - 32.0, o.y + H - 152.0, 64.0, 64.0], 32.0, BAD);
        s.u.icon(v2(mid, o.y + H - 120.0), icon::HANG, 1.1, WHITE);
    }

    fn page(&self, s: &mut Sheet, g: &Game, atlas: &Atlas) {
        let here = g.me.pos.xz();
        let next = |t: Tap| Some(t);
        let none = ("", WHITE);
        match self.app() {
            App::Map => {
                let o = s.o;
                let r = [o.x + EDGE, o.y + TOP, W - EDGE * 2.0, 296.0];
                let far = g.way.or(g.goal_mark().map(|m| m.pos)).map_or(0.0, |p| (p - here).len());
                let scale = (150.0 / far.max(1.0)).clamp(0.11, 0.62);
                s.u.clip(None);
                atlas.chart(s.u, g, r, here, (scale, 0.0), 0.5);
                s.u.clip(Some([r[0], o.y + TOP + 296.0, r[2], LOW - TOP - 296.0]));
                s.y = TOP + 304.0;
                if let Some(w) = g.way {
                    let road: f32 = g.path.windows(2).map(|p| (p.at(1) - p.at(0)).len()).sum();
                    let d = road.max((w - here).len());
                    let about = format!("{}  ·  {} {}", metres(d), (d / 11.0 / 60.0).ceil(), tr("dk araçla", "min by car"));
                    s.row((icon::GO, ACCENT), g.world.district(w), &about, (tr("Kaldır", "Clear"), BAD), next(Tap::Unmark));
                }
                let places = [
                    (icon::HOME, tr("Ev", "Home"), Tap::House),
                    (icon::HEART, tr("Dispanser", "Clinic"), Tap::Nearest(Use::Clinic)),
                    (icon::WRENCH, tr("Sanayi", "Garage"), Tap::Nearest(Use::Garage)),
                    (icon::TAG, tr("Bakkal", "Grocer"), Tap::Nearest(Use::Market)),
                    (icon::HEART, tr("Köfte & Burger", "Grill"), Tap::Nearest(Use::Grill)),
                    (icon::STAR, tr("Tatlıcı", "Pastry shop"), Tap::Nearest(Use::Sweets)),
                    (icon::PERSON, tr("Muhtarlık", "Headman"), Tap::Nearest(Use::Headman)),
                    (icon::MAIL, tr("Postane", "Post office"), Tap::Nearest(Use::Post)),
                    (icon::NOTE, tr("Okul", "School"), Tap::Nearest(Use::School)),
                    (icon::LAPTOP, tr("Lodos Yazılım", "Lodos Software"), Tap::Nearest(Use::Studio)),
                    (icon::CALL, tr("Telefoncu", "Phone shop"), Tap::Nearest(Use::Phones)),
                    (icon::GAME, tr("Bilgisayarcı", "Computers"), Tap::Nearest(Use::Computers)),
                    (icon::PARCEL, "Kervansepet", Tap::Nearest(Use::Kervan)),
                    (icon::TAG, "Mandallı", Tap::Nearest(Use::Mandal)),
                    (icon::CAR, tr("Rıhtım İlan", "Rıhtım Listings"), Tap::Nearest(Use::Rihtim)),
                    (icon::PERSON, tr("Terzi", "Tailor"), Tap::Nearest(Use::Clothes)),
                    (icon::SCISSORS, tr("Berber", "Barber"), Tap::Nearest(Use::Barber)),
                    (icon::BELL, tr("Kıraathane", "Café"), Tap::Nearest(Use::Cafe)),
                    (icon::STAR, tr("Av Bayii", "Gun shop"), Tap::Nearest(Use::Arms)),
                    (icon::MOON, tr("Karakol", "Police"), Tap::Nearest(Use::Police)),
                    (icon::FIST, tr("Spor kulübü", "Sports club"), Tap::Nearest(Use::Club)),
                ];
                let top = s.y;
                for (i, (sign, name, t)) in places.iter().copied().enumerate() {
                    let (x, y) = (14.0 + (i % 2) as f32 * 147.0, top + (i / 2) as f32 * 50.0);
                    let over = s.tap([x, y, 142.0, 44.0], t);
                    let (card, ink) = (s.card(), s.ink());
                    s.u.round([o.x + x, o.y + y, 142.0, 44.0], 14.0, card);
                    if over {
                        s.u.round([o.x + x, o.y + y, 142.0, 44.0], 14.0, fade(ink, 0.07));
                    }
                    s.u.icon(o + v2(x + 22.0, y + 22.0), sign, 0.72, ACCENT);
                    s.u.text(Font::Label, o.x + x + 42.0, o.y + y + 11.0, name, ink);
                }
                s.y = top + places.len().div_ceil(2) as f32 * 50.0 + 4.0;
            }
            App::Cargo => {
                s.heading(tr("Kargo", "Cargo"));
                if let Some(j) = g.job.as_ref().filter(|j| matches!(j.kind, JobKind::Cargo(_) | JobKind::Course)) {
                    s.label(tr("Sürdüğün vardiya", "Current shift"));
                    let goal = g.job_goal();
                    let ink = s.ink();
                    s.text(Font::Label, &goal, ink);
                    let dim = s.dim();
                    let about = format!("{} %{:.0}   ·   ₺{}   ·   {}", tr("Yük durumu", "Goods"), j.load.goods * 100.0, j.reward, metres((j.target - here).len()));
                    s.text(Font::Small, &about, dim);
                    s.button(tr("Vardiyayı bırak", "Leave the shift"), BAD, next(Tap::Quit));
                }
                s.label(tr("Firmalar", "Firms"));
                for (i, f) in FIRMS.iter().enumerate() {
                    let r = g.cell.firms.get(i).copied().unwrap_or_default();
                    let shut = g.deliveries() < f.after;
                    let end = if r.done > 0 { format!("{:.1}", r.stars) } else { String::new() };
                    let sub = if shut { format!("{} {}", f.after, tr("teslimattan sonra", "drops needed")) } else { tr(f.line[0], f.line[1]).into() };
                    s.row((icon::PARCEL, if shut { fade(f.color, 0.45) } else { f.color }), f.name, &sub, (&end, [204, 146, 30, 255]), next(Tap::Open(App::Firm(i))));
                }
                s.label(&format!("{}: {}", tr("Toplam teslimat", "Drops so far"), g.deliveries()));
            }
            App::Firm(i) => {
                let Some(f) = FIRMS.get(i) else { return };
                let r = g.cell.firms.get(i).copied().unwrap_or_default();
                let o = s.o + v2(0.0, s.y);
                s.u.round([o.x + 14.0, o.y, W - 28.0, 96.0], 20.0, f.color);
                s.u.text(Font::Head, o.x + 32.0, o.y + 16.0, f.name, f.ink);
                s.u.text(Font::Small, o.x + 32.0, o.y + 56.0, tr(f.line[0], f.line[1]), f.ink);
                s.y += 108.0;
                let rows = [
                    (icon::STAR, tr("Puanın", "Your rating"), if r.done > 0 { format!("{:.1} / 5", r.stars) } else { tr("henüz yok", "none yet").into() }),
                    (icon::PARCEL, tr("Teslimat", "Drops"), r.done.to_string()),
                    (icon::CARD, tr("Ek ödeme", "Bonus"), format!("%{}", r.bonus())),
                    (icon::CAR, tr("Firma aracı", "Firm vehicle"), f.vehicle().to_string()),
                    (icon::PIN, tr("Vardiya", "Shift"), if f.drops > 1 { format!("{} {}", f.drops, tr("kapı", "doors")) } else { tr("tek teslimat", "one drop").into() }),
                ];
                for (sign, name, v) in rows {
                    let ink = s.ink();
                    s.row((sign, deeper(f.color, 0.9)), name, "", (&v, ink), None);
                }
                let busy = g.job.is_some();
                let open = g.deliveries() >= f.after && !busy;
                s.button(if busy { tr("Önce elindeki işi bitir", "Finish your current job") } else { tr("Vardiya al", "Take a shift") }, ACCENT, open.then_some(Tap::SignOn(i)));
            }
            App::Taxi => {
                s.heading(tr("Taksi", "Cab"));
                let dim = s.dim();
                s.text(Font::Small, tr("Gideceğin yeri seç, araç seni oraya bıraksın.", "Pick a place and the cab drops you there."), dim);
                let mut list: Vec<(char, String, V2)> = Vec::new();
                if let Some(w) = g.way {
                    list.push((icon::GO, format!("{} · {}", tr("İşaret", "Marker"), g.world.district(w)), w));
                }
                list.push((icon::HOME, tr("Ev", "Home").into(), g.front_door()));
                if let Some(m) = g.next_story().and_then(|i| g.missions.get(i)) {
                    list.push((icon::STAR, tr(&m.title[0], &m.title[1]).into(), m.at));
                }
                let mut towns: Vec<_> = g.world.places.iter().map(|p| (p.name, g.world.node(crate::world::ni(p.node.0, p.node.1)))).filter(|p| (p.1 - here).len() > 400.0).collect();
                towns.sort_by(|a, b| (a.1 - here).len2().total_cmp(&(b.1 - here).len2()));
                list.extend(towns.into_iter().take(8).map(|(n, p)| (icon::PIN, n.to_string(), p)));
                list.retain(|l| (l.2 - here).len() > 60.0);
                for (sign, name, p) in list {
                    let fare = g.fare(p);
                    let col = if fare > g.me.money { BAD } else { s.ink() };
                    s.row((sign, [214, 160, 24, 255]), &name, &metres((p - here).len()), (&format!("₺{fare}"), col), next(Tap::Cab(p)));
                }
            }
            App::Inbox => {
                s.heading(tr("Mesajlar", "Messages"));
                for (i, m) in g.cell.inbox.iter().enumerate() {
                    let c = if m.read { [122, 128, 138, 255] } else { ACCENT };
                    let dim = s.dim();
                    s.row((icon::CHAT, c), tr(&m.who[0], &m.who[1]), tr(&m.body[0], &m.body[1]), (&m.stamp, dim), next(Tap::Open(App::Letter(i))));
                }
                if g.cell.inbox.is_empty() {
                    s.label(tr("Mesaj yok.", "No messages."));
                }
            }
            App::Letter(i) => {
                let Some(m) = g.cell.inbox.get(i) else { return };
                s.heading(tr(&m.who[0], &m.who[1]));
                s.label(&m.stamp);
                let lines = s.u.wrap(Font::Label, tr(&m.body[0], &m.body[1]), W - 84.0);
                let h = lines.len() as f32 * 23.0 + 24.0;
                let (o, card, ink) = (s.o + v2(0.0, s.y), s.card(), s.ink());
                s.u.round([o.x + 16.0, o.y, W - 52.0, h], 18.0, card);
                for (k, l) in lines.iter().enumerate() {
                    s.u.text(Font::Label, o.x + 32.0, o.y + 11.0 + k as f32 * 23.0, l, ink);
                }
                s.y += h + 14.0;
                if let Some(p) = m.at {
                    s.button(tr("Haritada göster", "Show on the map"), ACCENT, next(Tap::Way(p)));
                }
            }
            App::Bank => {
                let o = s.o + v2(0.0, s.y);
                s.u.round([o.x + 14.0, o.y, W - 28.0, 148.0], 22.0, [28, 66, 112, 255]);
                s.u.round([o.x + W - 118.0, o.y + 20.0, 84.0, 84.0], 42.0, [255, 255, 255, 16]);
                s.u.text(Font::Label, o.x + 34.0, o.y + 18.0, "Körfez Bank", WHITE);
                s.u.text(Font::Small, o.x + 34.0, o.y + 52.0, tr("Kullanılabilir bakiye", "Available balance"), [190, 206, 226, 255]);
                s.u.text(Font::Figure, o.x + 32.0, o.y + 66.0, &format!("₺{}", g.me.money), WHITE);
                s.u.text(Font::Small, o.x + 34.0, o.y + 120.0, &format!("Selim Karaca   ·   {} ₺{}", tr("toplam kazanç", "earned"), g.stats.earned), [190, 206, 226, 255]);
                s.y += 158.0;
                let bills = g.bills();
                s.row((icon::BULB, [196, 142, 44, 255]), tr("Ev faturaları", "Household bills"), tr("Elektrik, gaz, su", "Power, gas, water"), (&format!("₺{bills}"), s.ink()), None);
                if bills > 0 {
                    s.button(tr("Faturaları öde", "Pay the bills"), ACCENT, Some(Tap::Bills));
                }
                s.switch(icon::MAIL, tr("Otomatik ödeme", "Pay automatically"), g.mail.standing, Tap::Standing);
                s.label(tr("Hareketler", "Activity"));
                for e in &g.cell.ledger {
                    let (c, sum) = if e.sum > 0 { (GOOD, format!("+₺{}", e.sum)) } else { (s.ink(), format!("-₺{}", -e.sum)) };
                    s.row((icon::CARD, if e.sum > 0 { GOOD } else { [122, 128, 138, 255] }), tr(&e.why[0], &e.why[1]), &e.stamp, (&sum, c), None);
                }
                if g.cell.ledger.is_empty() {
                    s.label(tr("Henüz hareket yok.", "No activity yet."));
                }
            }
            App::Weather => {
                let o = s.o + v2(0.0, s.y);
                let night = g.hour > 20.5 || g.hour < 6.0;
                s.u.round([o.x + 14.0, o.y, W - 28.0, 196.0], 24.0, if night { [30, 38, 66, 255] } else { [70, 134, 176, 255] });
                let wet = g.weather.cloud > 0.45;
                s.u.icon(
                    v2(o.x + W - 74.0, o.y + 66.0),
                    if wet {
                        icon::CLOUD
                    } else if night {
                        icon::MOON
                    } else {
                        icon::SUN
                    },
                    2.2,
                    [255, 255, 255, 225],
                );
                s.u.text(Font::Label, o.x + 34.0, o.y + 20.0, g.world.district(here), WHITE);
                s.u.text(Font::Clock, o.x + 32.0, o.y + 46.0, &format!("{:.0}°", g.temperature()), WHITE);
                s.u.text(Font::Label, o.x + 34.0, o.y + 124.0, sky_name(g.weather.cloud, g.weather.rain), WHITE);
                s.u.text(Font::Small, o.x + 34.0, o.y + 152.0, &format!("{} %{:.0}    {} {:.0} m", tr("Bulut", "Cloud"), g.weather.cloud * 100.0, tr("Rakım", "Altitude"), g.me.pos.y.max(0.0)), WHITE);
                s.y += 208.0;
                s.label(tr("Sıradaki hava", "Coming up"));
                for (i, (cloud, rain)) in g.weather.next.iter().enumerate().skip(1) {
                    let at = (g.hour + g.weather.until(i) / 120.0).rem_euclid(24.0);
                    let sign = if *cloud > 0.45 { icon::CLOUD } else { icon::SUN };
                    let end = if *rain > 0.0 { format!("%{:.0}", rain * 100.0) } else { String::new() };
                    s.row((sign, [70, 142, 186, 255]), sky_name(*cloud, *rain), &format!("{:02}:{:02}", at as u32, (at.fract() * 60.0) as u32), (&end, [70, 142, 186, 255]), None);
                }
            }
            App::News => {
                s.heading(tr("Akşam Postası", "Evening Post"));
                for (t, [a, b]) in &g.news {
                    let (ink, dim) = (s.ink(), s.dim());
                    s.text(Font::Small, t, dim);
                    s.text(Font::Label, tr(a, b), ink);
                    s.u.rect(s.o.x + 24.0, s.o.y + s.y + 4.0, W - 48.0, 1.0, fade(ink, 0.14));
                    s.y += 14.0;
                }
                if g.news.is_empty() {
                    s.label(tr("Bugün bildirilen bir olay yok.", "No incidents reported today."));
                }
            }
            App::Music => {
                s.heading(tr("Radyo", "Radio"));
                let driving = g.riding.is_some();
                for (i, x) in STATIONS.iter().enumerate() {
                    let on = g.cell.tune == i + 1;
                    let song = on_air(i, g.air).song().map_or(String::new(), |t| format!("{} · {}", t.band, t.title));
                    s.row((if on { icon::PAUSE } else { icon::PLAY }, if on { ACCENT } else { [142, 58, 104, 255] }), x.name, &song, (x.dial, s.dim()), next(Tap::Tune(i + 1)));
                }
                let dim = s.dim();
                if driving && g.cell.tune > 0 {
                    s.text(Font::Small, tr("Araçtayken arabanın radyosu çalar.", "In a car, the car's own radio plays."), dim);
                }
            }
            App::Gallery => {
                s.heading(tr("Galeri", "Gallery"));
                for (i, shot) in self.album.list.iter().enumerate() {
                    let (w, h) = (146.0, 96.0);
                    let (x, y) = (10.0 + (i % 2) as f32 * (w + 6.0), s.y + (i / 2) as f32 * (h + 6.0));
                    s.tap([x, y, w, h], Tap::Open(App::Picture(i)));
                    s.u.image(s.o.x + x, s.o.y + y, w, h, shot.texture, shot.cover(w, h), WHITE);
                }
                s.y += self.album.list.len().div_ceil(2) as f32 * 102.0;
                if self.album.list.is_empty() {
                    s.label(tr("Fotoğraf yok. Kamerayla çekebilirsin.", "No photos yet. Take some with the camera."));
                }
            }
            App::Picture(i) => {
                let Some(photo::Shot { path, texture, size, .. }) = self.album.list.get(i) else { return };
                let w = W - EDGE * 2.0;
                let h = w * size[1] as f32 / size[0] as f32;
                s.y += 70.0;
                s.u.image(s.o.x + EDGE, s.o.y + s.y, w, h, *texture, [0.0, 0.0, 1.0, 1.0], WHITE);
                s.y += h + 14.0;
                s.label(&path.display().to_string().replace('\\', "/"));
                s.button(tr("Duvar kâğıdı yap", "Use as wallpaper"), ACCENT, next(Tap::Paper(i)));
                s.button(tr("Sil", "Delete"), BAD, next(Tap::Drop(i)));
            }
            App::Calls => {
                s.heading(tr("Telefon", "Phone"));
                s.label(tr("Rehber", "Contacts"));
                let bond = if g.married() { tr("Eşin", "Your wife") } else { tr("Eşin, nöbette", "Your wife, on shift") };
                s.row((icon::HEART, BAD), contact(HER), bond, none, next(Tap::Dial(HER)));
                let about = [
                    (icon::CAR, tr("İşaretlediğin yere araç gönderir", "Sends a cab to your marker")),
                    (icon::WRENCH, tr("Arabanı onarıp yanına getirir, ₺180", "Repairs and delivers your car, ₺180")),
                    (icon::HEART, tr("Yerinde sağlık ekibi, ₺120", "Medics on the spot, ₺120")),
                    (icon::STAR, tr("Ağır vasıta belgesi, ₺1500", "Heavy goods licence, ₺1500")),
                ];
                for (i, (sign, sub)) in about.into_iter().enumerate() {
                    s.row((sign, GOOD), contact(i), sub, none, next(Tap::Dial(i)));
                }
                for (i, f) in FIRMS.iter().enumerate() {
                    s.row((icon::PARCEL, f.color), f.name, tr("Vardiya hattı", "Shift desk"), none, next(Tap::Dial(SERVICES.len() + i)));
                }
                if !g.cell.calls.is_empty() {
                    s.label(tr("Son aramalar", "Recent"));
                }
                for (k, t) in &g.cell.calls {
                    let dim = s.dim();
                    s.row((icon::CALL, [122, 128, 138, 255]), contact(*k), "", (t, dim), next(Tap::Dial(*k)));
                }
            }
            App::Settings => {
                s.heading(tr("Ayarlar", "Settings"));
                s.switch(icon::MOON, tr("Koyu görünüm", "Dark look"), g.cell.dark, Tap::Dark);
                s.switch(icon::MUTE, tr("Sessiz", "Silent"), g.cell.silent, Tap::Silent);
                s.label(tr("Duvar kâğıdı", "Wallpaper"));
                let o = s.o + v2(0.0, s.y);
                let tones: [Col; WALLS] = [[226, 138, 96, 255], [70, 150, 146, 255], [186, 96, 84, 255], [40, 50, 88, 255]];
                for (i, c) in tones.into_iter().enumerate() {
                    let x = 20.0 + i as f32 * 71.0;
                    let y = s.y;
                    s.tap([x, y, 62.0, 96.0], Tap::Wall(i));
                    if g.cell.wall % WALLS == i && g.cell.photo.is_empty() {
                        s.u.round([o.x + x - 3.0, o.y - 3.0, 68.0, 102.0], 17.0, ACCENT);
                    }
                    s.u.round([o.x + x, o.y, 62.0, 96.0], 14.0, c);
                    s.u.round([o.x + x, o.y + 60.0, 62.0, 36.0], 14.0, deeper(c, 0.55));
                }
                s.y += 110.0;
                s.label(tr("Telefon hakkında", "About"));
                let ink = s.ink();
                s.row((icon::GEAR, [110, 118, 130, 255]), g.my_phone().name, tr("Hat: Mobil Kıyı", "Carrier: Kıyı Mobile"), ("", ink), None);
                s.row((icon::POWER, GOOD), tr("Pil", "Battery"), &g.phone_words(), (&format!("%{:.0}", (g.mains.phone.charge * 100.0).ceil()), ink), next(Tap::Open(App::Power)));
                if let Some(b) = g.pocket.bank {
                    s.row((icon::POWER, GOOD), tr("Taşınabilir şarj", "Pocket battery"), tr("Pil %20'ye inince devreye girer", "Steps in at 20%"), (&format!("%{:.0}", b * 100.0), ink), None);
                }
            }
            App::Power => s.battery(g),
            App::Skills => s.skills(g),
            App::Mall(k, leaf) => s.mall(g, k, leaf),
            App::Home | App::Camera => {}
        }
    }

    /// The camera fills the screen: a phone turned on its side.
    fn finder(&self, u: &mut Ui, g: &Game) {
        let (w, h) = (u.w, u.h);
        let c = fade(WHITE, 0.4);
        for k in [1.0, 2.0] {
            u.rect(w * k / 3.0, 0.0, 1.0, h, c);
            u.rect(0.0, h * k / 3.0, w, 1.0, c);
        }
        u.rect(w - 116.0, 0.0, 116.0, h, [8, 9, 11, 200]);
        let m = v2(w - 58.0, h * 0.5);
        u.round([m.x - 36.0, m.y - 36.0, 72.0, 72.0], 36.0, WHITE);
        u.round([m.x - 32.0, m.y - 32.0, 64.0, 64.0], 32.0, [18, 20, 24, 255]);
        u.round([m.x - 28.0, m.y - 28.0, 56.0, 56.0], 28.0, WHITE);
        if let Some(shot) = self.album.list.first() {
            u.image(m.x - 28.0, h - 96.0, 56.0, 56.0, shot.texture, shot.cover(1.0, 1.0), WHITE);
        }
        u.round([m.x - 26.0, m.y - 104.0, 52.0, 30.0], 15.0, [255, 255, 255, 40]);
        u.mid(Font::Label, m.x, m.y - 100.0, &format!("{:.1}×", g.cell.lens.unwrap_or(1.0)), WHITE);
        if g.night_eye() > 1.0 {
            u.round([28.0, 26.0, 92.0, 30.0], 15.0, [255, 255, 255, 40]);
            u.icon(v2(46.0, 41.0), icon::MOON, 0.55, WHITE);
            u.text(Font::Label, 62.0, 30.0, tr("Gece", "Night"), WHITE);
        }
        let help = tr("Sol tık: çek    Tekerlek: yakınlaştır    Sağ tık: geri", "Left click: shoot    Wheel: zoom    Right click: back");
        u.center(Font::Text, (w - 116.0) * 0.5, h - 46.0, help, WHITE);
        if self.blink > 0.0 {
            u.rect(0.0, 0.0, w, h, fade(WHITE, self.blink * 0.8));
        }
    }
}
