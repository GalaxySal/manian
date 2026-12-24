#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agents;
mod apps;
mod arena;
mod audio;
mod bikes;
mod boot;
mod brew;
mod bridge;
mod bus;
mod cargo;
mod cars;
mod cell;
mod chat;
mod chunk;
mod city;
mod clips;
mod club;
mod coders;
mod config;
mod courier;
mod den;
mod derby;
mod desk;
mod doors;
mod drapes;
mod face;
mod farm;
mod fauna;
mod ferry;
mod ffi;
mod fight;
mod film;
mod flag;
mod flats;
mod folk;
mod frost;
mod gadgets;
mod game;
mod hair;
mod halo;
mod haul;
mod hud;
mod icons;
mod interior;
mod lands;
mod league;
mod lofi;
mod longhaul;
mod lorry;
mod mail;
mod mall;
mod manager;
mod math;
mod menu;
mod mesh;
mod mike;
mod mirror;
mod modem;
mod music;
mod neighbours;
mod net;
mod onair;
mod opinions;
mod patrol;
mod people;
mod phone;
mod photo;
mod phys;
mod plates;
mod plugin;
mod pocketshop;
mod power;
#[cfg(feature = "probe")]
mod probe;
mod programs;
mod props;
mod pusula;
mod race;
mod radio;
mod reel;
mod render;
mod rig;
mod roadbook;
mod rollout;
mod said;
mod school;
mod script;
mod semi;
mod shader;
mod shore;
mod showroom;
mod sites;
mod skill;
mod sleep;
mod spouse;
mod stairs;
mod stall;
mod stock;
mod suite;
mod tally;
mod tex;
mod town;
mod tractor;
mod tv;
mod typist;
mod ui;
mod utility;
mod vitals;
mod voice;
mod weapons;
mod wear;
mod wild;
mod world;

use config::{Act, Input, Settings};
use game::Game;
use math::*;
use menu::{Menu, Pick};
use render::{Quality, Renderer, Scene};
use std::sync::Arc;
use std::time::Instant;
use ui::{Font, INK, PAPER, Ui, tr};

#[cfg(not(feature = "probe"))]
const SLOT: &str = "save/slot.txt";
// Test runs keep their hands off the player's own game.
#[cfg(feature = "probe")]
const SLOT: &str = "save/probe.txt";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Title,
    Play,
    Pause,
    Map,
}

fn main() {
    if let Err(e) = run() {
        ffi::message_box(&e);
    }
}

#[cfg(feature = "probe")]
fn forced_backend() -> Option<u32> {
    let name = std::env::var("MANIAN_GFX").ok()?;
    let id = ["dx10", "gl", "dx9"].iter().position(|n| *n == name).map(|k| k as u32 + 1).or_else(|| name.parse().ok());
    if id.is_none() {
        println!("  unknown backend {name}");
        std::process::exit(2);
    }
    id
}
#[cfg(not(feature = "probe"))]
const fn forced_backend() -> Option<u32> {
    None
}

fn start_graphics(pref: u32) -> Result<Renderer, String> {
    let mut last = String::new();
    for p in [pref, 1, 2, 3].into_iter().filter(|p| *p > 0) {
        let id = ffi::gfx_init(p);
        if id == 0 {
            last = ffi::error();
            continue;
        }
        return Renderer::new(id, ffi::size());
    }
    Err(last)
}

/// Keeps the frame time near the target by resizing the 3D viewport.
struct Pace {
    sum: f32,
    count: u32,
    /// Average frame time in milliseconds over the last window.
    shown: f32,
}
impl Pace {
    fn step(&mut self, dt: f32, target: f32, scale: &mut f32) {
        self.sum += dt;
        self.count += 1;
        if self.count >= 15 {
            let ms = self.sum / self.count as f32;
            self.shown = ms * 1000.0;
            let goal = 1.0 / target;
            if ms > goal * 1.02 {
                *scale -= ((ms / goal - 1.0) * 0.35).clamp(0.01, 0.08);
            } else if ms < goal * 0.92 {
                *scale += 0.015;
            }
            *scale = scale.clamp(0.66, 1.0);
            (self.sum, self.count) = (0.0, 0);
        }
    }
}

fn run() -> Result<(), String> {
    let mut set = Settings::load();
    ui::set_lang(set.lang);
    if !ffi::open(1280, 720, set.full) {
        return Err(tr("Pencere açılamadı.", "Could not open a window.").into());
    }
    let mut r = start_graphics(forced_backend().unwrap_or_else(|| set.backend.into()))?;
    set.active = r.backend as u8;
    let mut ui = Ui::new(ffi::size());
    let mut input = Input::default();
    input.focus = true;

    let loader = std::thread::spawn(|| {
        #[cfg(feature = "probe")]
        let clock = Instant::now();
        let w = Arc::new(world::World::opened());
        #[cfg(feature = "probe")]
        println!("  country in {:?}", clock.elapsed());
        w
    });
    let sound = std::thread::spawn(audio::start);
    let begun = Instant::now();
    while !loader.is_finished() || !sound.is_finished() {
        input.poll(0.016);
        if input.close {
            return Ok(());
        }
        r.resize(ffi::size());
        loading(&mut ui, &mut r, begun.elapsed().as_secs_f32());
        ffi::present(true);
    }
    let _ = sound.join();
    #[cfg(feature = "probe")]
    println!("  loaded in {:?}", begun.elapsed());
    let world = loader.join().map_err(|_| tr("Dünya kurulamadı.", "World generation failed."))?;
    // The map is painted on the other cores while this one sets the game up.
    let country = world.clone();
    let painter = std::thread::spawn(move || hud::paint_base(&country));
    let game = Game::new(world);
    let map = painter.join().map_err(|_| tr("Harita çizilemedi.", "The map could not be drawn."))?;
    let atlas = hud::Atlas::new(&game.world, &map);
    #[cfg(feature = "probe")]
    println!("  ready in {:?}", begun.elapsed());
    let plugins = plugin::Plugins::load();
    let app = App {
        r,
        ui,
        input,
        set,
        atlas,
        game,
        plugins,
        menu: Menu::default(),
        tv: tv::Tv::default(),
        phone: phone::Phone::default(),
        desk: desk::Desk::default(),
        desk_wait: 0.0,
        beat: 0,
        screen: Screen::Title,
        pace: Pace { sum: 0.0, count: 0, shown: 0.0 },
    };
    app.go();
    audio::stop();
    ffi::gfx_shutdown();
    Ok(())
}

fn loading(ui: &mut Ui, r: &mut Renderer, t: f32) {
    ui.begin(r.size, 900.0);
    let (w, h) = (ui.w, ui.h);
    ui.rect(0.0, 0.0, w, h, PAPER);
    ui.text(Font::Title, 57.0, 96.0, "Manian", INK);
    let k = 1.0 - (-t * 0.5).exp();
    ui.rect(62.0, h - 62.0, w - 124.0, 2.0, ui::fade(INK, 0.2));
    ui.rect(62.0, h - 63.0, (w - 124.0) * k, 4.0, ui::OXIDE);
    ui.text(Font::Text, 62.0, h - 96.0, tr("Yollar çiziliyor", "Drawing the roads"), INK);
    r.ui(0, r.size.map(|v| v as f32), &ui.batch, ui.atlas);
}

struct App {
    r: Renderer,
    ui: Ui,
    input: Input,
    set: Settings,
    atlas: hud::Atlas,
    game: Game,
    plugins: plugin::Plugins,
    menu: Menu,
    tv: tv::Tv,
    phone: phone::Phone,
    desk: desk::Desk,
    desk_wait: f32,
    beat: u32,
    screen: Screen,
    pace: Pace,
}

impl App {
    fn go(mut self) {
        let mut last = Instant::now();
        let mut captured = false;
        let mut full = self.set.full;
        #[cfg(feature = "probe")]
        let mut probe = probe::Probe::load();
        loop {
            #[cfg(feature = "probe")]
            probe.lap(0);
            let real = last.elapsed().as_secs_f32();
            last = Instant::now();
            let dt = real.clamp(0.0005, 0.05);
            self.input.poll(dt);
            #[cfg(feature = "probe")]
            if probe.step(&mut self.input, &self.set, &mut self.game, &mut self.phone, &mut self.desk, &mut self.r, dt) {
                self.screen = Screen::Play;
            }
            #[cfg(feature = "probe")]
            if let Some(w) = probe.press.take() {
                self.desk.probe_press(&mut self.game, &mut self.set, &mut self.phone.album, &w);
            }
            if self.input.close {
                break;
            }
            if full != self.set.full {
                full = self.set.full;
                ffi::set_mode(1280, 720, full);
            }
            let size = ffi::size();
            if size[1] == 0 || size[0] == 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
                continue;
            }
            if size != self.r.size {
                self.r.resize(size);
                ffi::texture_free(self.ui.atlas);
                self.ui = Ui::new(size);
            }
            let want = self.screen == Screen::Play && self.input.focus;
            if want != captured {
                captured = want;
                ffi::capture(want);
            }
            if !self.input.focus && self.screen == Screen::Play && !cfg!(feature = "probe") {
                self.pause();
            }
            match self.screen {
                Screen::Title => self.game.idle(dt),
                Screen::Play => {
                    let open = self.game.shop.is_some() || self.game.mirror.is_some() || self.game.sleep.on || self.game.folk.talking();
                    if self.game.film.is_none() {
                        self.tv.update(&mut self.game, &mut self.input, &self.set, &mut self.phone.album, dt);
                        self.desk.update(&mut self.game, &mut self.input, &mut self.set, &mut self.phone.album, dt);
                        self.phone.update(&mut self.game, &mut self.input, &self.set, dt);
                    }
                    self.game.update(&self.input, &self.set, dt);
                    self.plugins.update(&mut self.game, dt);
                    if !open && menu::wants_pause(&self.input, &self.set) {
                        self.pause();
                    } else if self.input.pressed(&self.set, Act::Map) && self.game.film.is_none() && self.game.after.is_none() && self.game.mirror.is_none() && !self.game.sleep.on {
                        self.atlas.open(self.game.me.pos.xz());
                        self.screen = Screen::Map;
                        self.input.consume();
                    }
                    if std::mem::take(&mut self.game.save_now) {
                        self.save();
                    }
                }
                Screen::Pause | Screen::Map => {}
            }
            #[cfg(feature = "probe")]
            probe.lap(1);
            #[cfg(feature = "probe")]
            probe.orbit(&mut self.game);
            if !self.draw(dt) {
                break;
            }
            #[cfg(feature = "probe")]
            {
                probe.after(&mut self.r);
                probe.lap(2);
            }
            self.game.sound(self.set.volume, self.screen == Screen::Title || self.screen == Screen::Pause);
            ffi::present(self.set.vsync);
            // Nobody watches a paused game behind other windows.
            if !self.input.focus && self.screen != Screen::Play && !cfg!(feature = "probe") {
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            self.pace.step(real, self.set.target, &mut self.r.scale);
            if self.set.scale > 0.0 {
                self.r.scale = self.set.scale;
            }
            #[cfg(feature = "probe")]
            if probe.pin > 0.0 {
                self.r.scale = probe.pin;
            }
        }
        if self.screen != Screen::Title && self.game.me.hp > 0.0 {
            self.save();
        }
        self.set.save();
    }

    fn pause(&mut self) {
        self.menu.open();
        self.screen = Screen::Pause;
        self.input.consume();
    }
    fn save(&mut self) {
        if self.game.film.is_some() {
            return self.game.note(tr("Sahne bitmeden kayıt yapılamaz.", "You can save once the scene is over."));
        }
        let ok = config::write_map(SLOT, &self.game.save());
        self.game.note(if ok { tr("Oyun kaydedildi.", "Game saved.") } else { tr("Kayıt yazılamadı.", "Could not write the save.") });
    }

    fn draw(&mut self, dt: f32) -> bool {
        let full_map = self.screen == Screen::Map;
        let size = self.r.size.map(|v| v as f32);
        if !full_map {
            self.tv.run(&mut self.game, &mut self.ui, &self.phone.album, &mut self.r, dt);
            self.laptop(dt);
            self.game.paint_office(&mut self.ui, &mut self.r, dt);
            if self.phone.shopping(&self.game) || self.desk.shopping(&self.game) {
                self.game.shoot_mall(&mut self.r);
            }
            // Behind the laptop's screen or a pause menu nothing moves much, so the view is redrawn less often.
            let still = match self.screen {
                Screen::Pause => 8,
                Screen::Play if self.game.telly.ease >= 1.0 => 12,
                Screen::Play if self.game.rig.ease >= 1.0 => {
                    if self.desk.racing(&self.game) {
                        12
                    } else {
                        4
                    }
                }
                _ => 1,
            };
            self.beat = (self.beat + 1) % still;
            let mut s = Scene::default();
            let fresh = self.beat == 0 || self.r.held.is_none();
            if fresh {
                self.game.draw(&mut s, self.set.reach);
                #[cfg(feature = "probe")]
                probe::mute(&mut s);
            }
            self.r.frame(
                fresh.then_some(&s),
                Quality {
                    shadow: self.set.shadow,
                    filter: self.set.filter,
                    smooth: self.set.smooth,
                    bloom: self.set.bloom,
                    gamma: self.set.gamma * self.game.night_eye(),
                    sharpen: if self.game.night_eye() > 1.0 { self.set.sharpen.max(0.5) } else { self.set.sharpen },
                },
            );
            self.phone.expose(&mut self.game, self.r.size);
        } else {
            ffi::pass(0, 1, [0.0; 4]);
        }
        self.ui.begin(self.r.size, 900.0);
        let mut alive = true;
        if self.set.meter {
            hud::meter(&mut self.ui, self.pace.shown, self.r.scale);
        }
        match self.screen {
            Screen::Play => {
                if let Some(f) = &self.game.film {
                    let line = self.game.line.as_ref().map(|l| (if l.who == voice::READER { tr("Radyo", "Radio") } else { voice::shown(&l.who) }, tr(&l.text[0], &l.text[1]).to_owned()));
                    film::draw(&mut self.ui, f, line, "Enter");
                } else if self.game.rig.ease > 0.0 {
                    if self.game.rig.ease >= 1.0 {
                        self.ui.origin = v2(((self.ui.w - desk::W) * 0.5).round(), 40.0);
                        self.desk.draw(&mut self.ui, &self.game, &self.set, &self.atlas, &self.phone.album);
                        self.ui.origin = V2::default();
                        let hint = tr("Esc  masadan kalk", "Esc  leave the desk");
                        self.ui.center(Font::Text, self.ui.w * 0.5, 848.0, hint, PAPER);
                    }
                } else if self.game.telly.ease >= 1.0 {
                    tv::close_up(&mut self.ui, self.r.tv);
                } else if self.game.telly.ease > 0.0 {
                    // Nothing covers the way to the screen.
                } else if self.game.sleep.on {
                    sleep::draw(&mut self.ui, &self.game);
                } else if let Some(t) = self.game.road.nap {
                    sleep::veil(&mut self.ui, self.game.hour, t);
                } else if self.game.mirror.is_some() {
                    mirror::draw(&mut self.ui, &self.game, &self.set);
                } else if self.game.cell.lens.is_none() {
                    hud::draw(&mut self.ui, &self.game, &self.set, &self.atlas);
                }
                if self.game.rig.ease <= 0.0 && self.game.telly.ease <= 0.0 && self.game.mirror.is_none() && !self.game.sleep.on && self.game.film.is_none() {
                    self.phone.draw(&mut self.ui, &self.game, &self.atlas);
                }
            }
            Screen::Map => {
                if self.atlas.screen(&mut self.ui, &mut self.game, &self.input, &self.set, dt) {
                    self.screen = Screen::Play;
                }
            }
            Screen::Title | Screen::Pause => {
                let playing = self.screen == Screen::Pause;
                let saved = std::path::Path::new(SLOT).exists();
                match self.menu.update(&mut self.ui, &self.input, &mut self.set, &self.game, playing, saved, dt) {
                    Some(Pick::Resume) => self.screen = Screen::Play,
                    Some(Pick::New) => {
                        self.game.reset();
                        self.game.open_film();
                        self.input.consume();
                        self.screen = Screen::Play;
                    }
                    Some(Pick::Load) => {
                        if self.game.load(&config::read_map(SLOT)) {
                            self.screen = Screen::Play;
                        } else {
                            self.game.note(tr("Kayıt bulunamadı.", "No save found."));
                        }
                    }
                    Some(Pick::Save) => {
                        self.save();
                        self.screen = Screen::Play;
                    }
                    Some(Pick::Title) => {
                        self.save();
                        self.menu.open();
                        self.screen = Screen::Title;
                    }
                    Some(Pick::Quit) => alive = false,
                    None => {}
                }
            }
        }
        self.r.ui(0, size, &self.ui.batch, self.ui.atlas);
        alive
    }

    /// Keeps the laptop's own screen and the light cells of the gear up to date.
    fn laptop(&mut self, dt: f32) {
        self.desk.feed(dt * 1000.0, &self.r);
        if self.game.rig.ease >= 1.0 && self.desk.racing(&self.game) {
            self.desk.race.shoot(&self.game.models, self.game.age, self.set.shadow > 0, &mut self.r);
        }
        self.desk_wait -= dt;
        if self.game.laptop().is_none() || self.desk_wait > 0.0 {
            return;
        }
        self.desk_wait = 0.03;
        self.desk.frost(&mut self.ui, &self.game, &self.atlas, &self.set, &self.phone.album, &mut self.r, 0.03);
        self.ui.begin(rig::TARGET, desk::H * rig::TARGET[1] as f32 / rig::SCREEN[1] as f32);
        // While somebody sits at it the picture is drawn at full size over the view.
        if self.game.rig.ease < 1.0 {
            self.desk.draw(&mut self.ui, &self.game, &self.set, &self.atlas, &self.phone.album);
        } else {
            self.ui.rect(0.0, 0.0, desk::W, desk::H, [6, 7, 9, 255]);
        }
        let cell = v2(desk::W / rig::CELLS[0] as f32, 8.0);
        for i in 0..rig::CELLS[0] {
            for j in 0..rig::CELLS[1] {
                let c = self.game.rig.light(i, j) * 255.0;
                self.ui.rect(i as f32 * cell.x, desk::H + j as f32 * cell.y, cell.x, cell.y, [c.x as u8, c.y as u8, c.z as u8, 255]);
            }
        }
        self.r.ui(self.r.desk, rig::TARGET.map(|v| v as f32), &self.ui.batch, self.ui.atlas);
        self.desk.shoot(&self.game, &mut self.r);
    }
}
