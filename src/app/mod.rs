//! The game executable: window, renderer, loading screen, world streaming, fixed-step simulation
//! with interpolated rendering, pause overlay, screenshots and the developer overlay.

pub mod autotest;
pub mod chunks;
pub mod hud;
pub mod menu;

use crate::ffi::{self, Gfx, Platform};
use crate::game::{Controls, Game};
use crate::i18n;
use crate::input::{Action, Binding, Input, VK_F12, VK_MENU, VK_RETURN};
use crate::render::{Camera, Canvas, Environment, FrameStats, RenderConfig, Renderer};
use crate::settings::{Settings, data_dir};
use crate::world::World;
use autotest::Autotest;
use chunks::ChunkCache;
use menu::{MenuAction, PauseMenu};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const STEP: f32 = 1.0 / 60.0;
const MAX_STEPS: u32 = 5;
const VK_F3: u8 = 0x72;

#[derive(Clone, Debug, Default)]
pub struct Args {
    pub autotest: bool,
    pub backend: Option<u32>,
    pub seed: Option<u64>,
}

impl Args {
    pub fn parse() -> Args {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(s) = it.next() {
            match s.as_str() {
                "--autotest" => a.autotest = true,
                "--backend" => {
                    a.backend = it.next().map(|b| match b.as_str() {
                        "d3d10" => ffi::BACKEND_D3D10,
                        "gl33" | "gl" => ffi::BACKEND_GL33,
                        "d3d9" => ffi::BACKEND_D3D9,
                        _ => ffi::BACKEND_AUTO,
                    })
                }
                "--seed" => a.seed = it.next().and_then(|v| v.parse().ok()),
                _ => {}
            }
        }
        a
    }
}

fn backend_name(b: u32) -> &'static str {
    match b {
        ffi::BACKEND_D3D10 => "d3d10",
        ffi::BACKEND_GL33 => "gl33",
        ffi::BACKEND_D3D9 => "d3d9",
        _ => "auto",
    }
}

/// Encodes and writes a screenshot on a worker thread.
fn save_png(path: std::path::PathBuf, shot: Option<(u32, u32, Vec<u8>)>) {
    let Some((w, h, px)) = shot else { return };
    let _ = std::thread::Builder::new().name("screenshot".into()).spawn(move || {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Some(png) = crate::png::encode_rgba(w, h, &px)
            && std::fs::write(&path, png).is_ok()
        {
            println!("wrote {}", path.display());
        }
    });
}

struct Frame<'a> {
    platform: &'a Platform,
    gfx: &'a Gfx,
    renderer: Renderer,
    canvas: Canvas,
    input: Input,
    events: Vec<ffi::Event>,
    w: u32,
    h: u32,
    minimised: bool,
    quit: bool,
}

impl Frame<'_> {
    fn pump(&mut self) {
        self.input.begin_frame();
        self.platform.poll(&mut self.events);
        for e in &self.events {
            match e.kind {
                ffi::EV_CLOSE => self.quit = true,
                ffi::EV_RESIZE => {
                    self.minimised = e.a <= 0 || e.b <= 0;
                    if !self.minimised {
                        self.w = e.a as u32;
                        self.h = e.b as u32;
                        self.gfx.resize(self.w, self.h);
                    }
                }
                _ => {}
            }
            self.input.handle(e);
        }
        self.input.update_pad(self.platform.gamepad(0));
    }

    fn scale(&self) -> f32 {
        (self.h as f32 / 720.0).clamp(0.75, 2.5)
    }
}

pub fn run() {
    let args = Args::parse();
    let mut settings = Settings::load();
    if let Some(b) = args.backend {
        settings.backend = b;
    }
    i18n::set_language(settings.language);
    let mode = if settings.borderless { ffi::WINDOW_BORDERLESS } else { ffi::WINDOW_WINDOWED };
    let Some(platform) = Platform::open("Manian", settings.width.max(640), settings.height.max(360), mode) else {
        eprintln!("could not open the window");
        return;
    };
    let (w, h) = platform.window_size();
    let vsync = settings.vsync && !args.autotest;
    let gfx = match Gfx::init(&platform, settings.backend, w, h, vsync) {
        Ok(g) => g,
        Err(e) => {
            platform.error_box(&e);
            return;
        }
    };
    let renderer = match Renderer::new(&gfx, RenderConfig::from_settings(&settings)) {
        Ok(r) => r,
        Err(e) => {
            platform.error_box(&e);
            return;
        }
    };
    let Some(canvas) = Canvas::new(&gfx) else {
        platform.error_box(&ffi::gfx_error());
        return;
    };
    println!("manian: backend {} on '{}'", backend_name(gfx.backend), gfx.caps.adapter_name());
    let mut input = Input::default();
    input.bindings = settings.bindings.clone();
    let mut f = Frame { platform: &platform, gfx: &gfx, renderer, canvas, input, events: Vec::new(), w, h, minimised: false, quit: false };
    let seed = args.seed.unwrap_or(1);
    let started = Instant::now();
    let first_person = settings.first_person_default;
    let job: std::io::Result<JoinHandle<(Arc<World>, Game)>> = std::thread::Builder::new().name("worldgen".into()).stack_size(16 << 20).spawn(move || {
        let world = Arc::new(World::generate(seed));
        let game = Game::new(world.clone(), first_person);
        (world, game)
    });
    let Ok(job) = job else {
        platform.error_box("could not start the world generator");
        return;
    };
    let mut shot_taken = !args.autotest;
    while !job.is_finished() {
        f.pump();
        if f.quit {
            return;
        }
        let shot = !shot_taken && started.elapsed().as_secs_f32() > 1.0;
        shot_taken |= shot;
        draw_loading(&mut f, i18n::t("loading.world"), None, started.elapsed().as_secs_f32(), shot);
    }
    let Ok((world, mut game)) = job.join() else {
        platform.error_box("world generation failed");
        return;
    };
    println!("world {} ms, game ready at {:.0} ms", world.timings.total_ms as u32, started.elapsed().as_secs_f32() * 1000.0);
    let mut chunks = ChunkCache::new(world.clone(), settings.view_distance);
    let load_start = Instant::now();
    loop {
        f.pump();
        if f.quit {
            break;
        }
        let focus = game.focus();
        chunks.update(focus, &mut f.renderer, &gfx, 14.0);
        let p = chunks.near_progress(focus, 300.0);
        draw_loading(&mut f, i18n::t("loading.streaming"), Some(p), started.elapsed().as_secs_f32(), false);
        if p >= 1.0 || load_start.elapsed().as_secs_f32() > 30.0 {
            break;
        }
    }
    println!("surroundings streamed in {:.0} ms ({} meshes)", load_start.elapsed().as_secs_f32() * 1000.0, chunks.resident_count());
    if !f.quit {
        play(&mut f, &mut settings, &args, &mut game, &mut chunks);
    }
    platform.set_cursor_mode(ffi::CURSOR_NORMAL);
    game.release(&mut f.renderer, &gfx);
    chunks.release(&mut f.renderer, &gfx);
    let Frame { renderer, canvas, .. } = f;
    canvas.destroy(&gfx, &platform);
    renderer.destroy(&gfx);
}

fn draw_loading(f: &mut Frame, status: &str, progress: Option<f32>, t: f32, shot: bool) {
    if f.minimised {
        std::thread::sleep(Duration::from_millis(50));
        return;
    }
    let cam = Camera::yaw_pitch(crate::math::Vec3::ZERO, 0.0, 0.0, 60.0);
    let env = Environment { time_of_day_hours: 0.0, ..Environment::default() };
    f.renderer.begin(&cam, &env.lighting(), t);
    if f.gfx.frame_begin() {
        hud::loading(&mut f.canvas, f.platform, f.w, f.h, status, progress, t);
        f.renderer.render(f.gfx, f.w, f.h, Some(&mut f.canvas));
        if shot {
            save_png(std::path::PathBuf::from("target/autotest-0-loading.png"), f.gfx.screenshot());
        }
        f.gfx.frame_end(true);
    }
}

struct Timing {
    fps: f32,
    frame_ms: f32,
    stats: FrameStats,
    place: String,
    place_at: f32,
}

fn play(f: &mut Frame, settings: &mut Settings, args: &Args, game: &mut Game, chunks: &mut ChunkCache) {
    let gfx = f.gfx;
    let platform = f.platform;
    let mut menu = PauseMenu::default();
    let mut auto = args.autotest.then(Autotest::default);
    let mut pending = Controls::default();
    let mut acc = 0.0f32;
    let mut last = Instant::now();
    let mut dev = false;
    let mut focused = true;
    let mut captured = false;
    let mut timing = Timing { fps: 0.0, frame_ms: 0.0, stats: FrameStats::default(), place: String::new(), place_at: -1.0 };
    let vsync = settings.vsync && auto.is_none();
    let shot_dir = data_dir().join("screenshots");
    loop {
        let frame_start = Instant::now();
        f.pump();
        if f.quit {
            break;
        }
        for e in &f.events {
            if e.kind == ffi::EV_FOCUS {
                focused = e.a != 0;
                if !focused && auto.is_none() {
                    menu.show();
                }
            }
        }
        if f.minimised {
            std::thread::sleep(Duration::from_millis(50));
            last = Instant::now();
            continue;
        }
        let raw = f.input.pressed_raw;
        let mut screenshot = raw == Some(Binding::Key(VK_F12));
        if raw == Some(Binding::Key(VK_F3)) {
            dev = !dev;
        }
        if raw == Some(Binding::Key(VK_RETURN)) && f.input.key_down(VK_MENU) {
            settings.borderless = !settings.borderless;
            platform.set_window_mode(if settings.borderless { ffi::WINDOW_BORDERLESS } else { ffi::WINDOW_WINDOWED });
            let _ = settings.save();
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.25);
        last = now;

        if auto.is_none() {
            if f.input.pressed(Action::Pause) {
                if menu.open { menu.open = false } else { menu.show() }
            } else if let Some(a) = menu.update(&f.input, f.scale(), f.h) {
                match a {
                    MenuAction::Resume => menu.open = false,
                    MenuAction::Quit => break,
                    MenuAction::Custom(_) => {}
                }
            }
        }
        let want_capture = focused && !menu.open && auto.is_none();
        if want_capture != captured {
            platform.set_cursor_mode(if want_capture { ffi::CURSOR_CAPTURED } else { ffi::CURSOR_NORMAL });
            captured = want_capture;
        }

        let mut auto_shot = None;
        let mut c = match auto.as_mut() {
            Some(a) => {
                let (c, s) = a.controls(game, dt);
                auto_shot = s;
                c
            }
            None if menu.open || !focused => Controls::default(),
            None => Controls::from_input(&f.input, settings, dt),
        };
        c.carry_edges(&pending);
        pending = c;
        if !menu.open {
            acc += dt;
            let mut steps = 0;
            while acc >= STEP && steps < MAX_STEPS {
                game.step(&pending, STEP);
                pending.clear_edges();
                acc -= STEP;
                steps += 1;
            }
            if steps == MAX_STEPS {
                acc = acc.min(STEP);
            }
        }
        let alpha = (acc / STEP).clamp(0.0, 1.0);
        let look = if menu.open { Controls::default() } else { c };
        let cam = game.frame(&look, if menu.open { 0.0 } else { dt }, alpha, settings.fov);
        chunks.update(cam.pos, &mut f.renderer, gfx, 3.0);
        let env = game.environment();
        let light = env.lighting();
        f.renderer.begin(&cam, &light, game.time as f32);
        chunks.draw(&mut f.renderer, cam.pos, light.street_lights, env.wind);
        game.draw(&mut f.renderer, gfx, alpha, light.street_lights > 0.3);

        if !gfx.frame_begin() {
            continue;
        }
        if dev {
            let now_s = game.time as f32;
            let p = game.focus();
            if now_s - timing.place_at > 0.5 || timing.place_at < 0.0 {
                timing.place = game.world.place_name(p.x, p.z);
                timing.place_at = now_s;
            }
            let h = game.clock.hours();
            let mut lines = vec![
                ("fps", format!("{:.0}", timing.fps)),
                ("frame", format!("{:.2} ms", timing.frame_ms)),
                ("draws", format!("{} ({} shadow), {} k tris", timing.stats.draws, timing.stats.shadow_draws, timing.stats.triangles / 1000)),
                ("position", format!("{:.1} {:.1} {:.1}", p.x, p.y, p.z)),
                ("place", timing.place.clone()),
                ("stream", format!("{} pending, {} resident", chunks.pending(), chunks.resident_count())),
                ("time", format!("{:02}:{:02} {:?}", h as u32, ((h.fract()) * 60.0) as u32, game.weather.target)),
                ("backend", backend_name(gfx.backend).to_string()),
            ];
            if let Some(v) = game.player.driving().and_then(|i| game.vehicles.get(i)) {
                lines.push(("vehicle", format!("{:.0} km/h, gear {}, {:.0} rpm", v.body.kmh(), v.body.drivetrain.gear, v.body.drivetrain.rpm)));
            } else {
                lines.push(("player", format!("{:?} {:.1} m/s", game.player.ctrl.mode, game.player.speed)));
            }
            hud::dev(&mut f.canvas, platform, &lines);
        }
        let scale = f.scale();
        menu.draw(&mut f.canvas, platform, f.w, f.h, scale);
        timing.stats = f.renderer.render(gfx, f.w, f.h, Some(&mut f.canvas));
        let cpu_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        if let Some(name) = auto_shot {
            save_png(std::path::PathBuf::from(format!("target/{name}.png")), gfx.screenshot());
            screenshot = false;
        }
        if screenshot {
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            save_png(shot_dir.join(format!("manian-{stamp}.png")), gfx.screenshot());
        }
        gfx.frame_end(vsync);
        if settings.fps_limit > 0 && auto.is_none() {
            let target = Duration::from_secs_f32(1.0 / settings.fps_limit as f32);
            while frame_start.elapsed() < target {
                let left = target.saturating_sub(frame_start.elapsed());
                if left > Duration::from_millis(2) {
                    std::thread::sleep(left - Duration::from_millis(1));
                } else {
                    std::hint::spin_loop();
                }
            }
        }
        if !focused && auto.is_none() {
            std::thread::sleep(Duration::from_millis(30));
        }
        let ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        timing.frame_ms = timing.frame_ms * 0.9 + ms * 0.1;
        timing.fps = 1000.0 / timing.frame_ms.max(0.01);
        if let Some(a) = auto.as_mut() {
            a.record(ms, cpu_ms, game.player.driving().is_some(), &timing.stats);
            dev = a.show_dev();
            if a.done && !menu.open {
                menu.show();
                a.pause_shot = true;
            } else if a.done {
                std::thread::sleep(Duration::from_millis(300));
                println!("autotest ({}):\n{}", backend_name(gfx.backend), a.report());
                break;
            }
        }
    }
}
