use crate::assets::{AssetLibrary, MatKey};
use crate::audio::AudioSystem;
use crate::core::math::{Mat4, Quat, Vec3, vec3};
use crate::core::png;
use crate::game::Game;
use crate::gfx::{Backend, Gfx, MeshId};
use crate::input_map::{Action, Actions};
use crate::platform::{Input, Platform};
use crate::procgen::Lod;
use crate::procgen::human::{self, AnimKind, AnimState, Outfit};
use crate::procgen::mesh::{MeshData, Surf};
use crate::procgen::vehicle::{self, VehicleKind};
use crate::render::{Camera, FrameEnv, Layer, RenderList, Style};
use crate::settings::Settings;
use crate::ui::Ui;
use crate::ui::draw::Align;
use crate::ui::i18n;
use crate::world::Map;
use crate::world::stream::WorldStreamer;
use crate::{log_info, log_warn};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Smoke,
    World,
    Game,
}

#[derive(Clone, Debug)]
pub struct Args {
    pub backend: Option<Backend>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fullscreen: Option<bool>,
    pub capture: Option<String>,
    pub frames: Option<u32>,
    pub scene: Scene,
    pub seed: u64,
    pub pos: Option<Vec3>,
    pub look: Option<(f32, f32)>,
    pub hour: Option<f32>,
    pub quality: Option<u32>,
    pub dump_map: Option<String>,
}

impl Default for Args {
    fn default() -> Self {
        Args {
            backend: None,
            width: None,
            height: None,
            fullscreen: None,
            capture: None,
            frames: None,
            scene: Scene::Game,
            seed: 0x4d41_4e49_414e,
            pos: None,
            look: None,
            hour: None,
            quality: None,
            dump_map: None,
        }
    }
}

fn parse_vec3(s: &str) -> Option<Vec3> {
    let mut it = s.split(',').map(|p| p.trim().parse::<f32>());
    match (it.next(), it.next(), it.next()) {
        (Some(Ok(x)), Some(Ok(y)), Some(Ok(z))) => Some(vec3(x, y, z)),
        _ => None,
    }
}

impl Args {
    pub fn parse() -> Args {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(flag) = it.next() {
            let mut val = || it.next().unwrap_or_default();
            match flag.as_str() {
                "--backend" => a.backend = Backend::parse(&val()),
                "--width" => a.width = val().parse().ok(),
                "--height" => a.height = val().parse().ok(),
                "--fullscreen" => a.fullscreen = Some(true),
                "--windowed" => a.fullscreen = Some(false),
                "--capture" => a.capture = Some(val()),
                "--frames" => a.frames = val().parse().ok(),
                "--scene" => {
                    a.scene = match val().as_str() {
                        "smoke" => Scene::Smoke,
                        "world" => Scene::World,
                        _ => Scene::Game,
                    }
                }
                "--seed" => a.seed = val().parse().unwrap_or(a.seed),
                "--pos" => a.pos = parse_vec3(&val()),
                "--look" => {
                    let v = val();
                    let mut p = v.split(',').map(|x| x.trim().parse::<f32>().ok());
                    if let (Some(Some(y)), Some(Some(pi))) = (p.next(), p.next()) {
                        a.look = Some((y.to_radians(), pi.to_radians()));
                    }
                }
                "--hour" => a.hour = val().parse().ok(),
                "--quality" => a.quality = val().parse().ok(),
                "--dump-map" => a.dump_map = Some(val()),
                _ => log_warn!("unknown argument {flag}"),
            }
        }
        a
    }
}

pub struct Engine {
    pub settings: Settings,
    pub gfx: Gfx,
    pub assets: AssetLibrary,
    pub ui: Ui,
    pub audio: AudioSystem,
    pub list: RenderList,
    pub input: Input,
    pub actions: Actions,
    pub width: u32,
    pub height: u32,
    pub time: f64,
    pub dt: f32,
    pub frame: u64,
    pub quit: bool,
    pub mouse_captured: bool,
    pub platform: Platform,
}

impl Engine {
    pub fn set_mouse_capture(&mut self, on: bool) {
        if on != self.mouse_captured {
            self.platform.set_mouse_capture(on);
            self.mouse_captured = on;
        }
    }
}

struct FlyCam {
    pos: Vec3,
    yaw: f32,
    pitch: f32,
}

impl FlyCam {
    fn update(&mut self, a: &Actions, fast: bool, dt: f32) {
        self.yaw -= a.look_x;
        self.pitch = (self.pitch - a.look_y).clamp(-1.5, 1.5);
        let rot = self.rot();
        let speed = if fast { 180.0 } else { 25.0 };
        let mut d = rot.forward() * a.move_y + rot.right() * a.move_x;
        if a.down(Action::Jump) {
            d.y += 1.0;
        }
        if a.down(Action::Crouch) {
            d.y -= 1.0;
        }
        self.pos += d * speed * dt;
    }
    fn rot(&self) -> Quat {
        Quat::from_yaw(self.yaw) * Quat::from_axis_angle(Vec3::X, -self.pitch)
    }
}

struct SmokeScene {
    cube: MeshId,
    sphere: MeshId,
    ground: MeshId,
    car_body: Vec<(MatKey, MeshId)>,
    human: Vec<(MatKey, MeshId)>,
    skeleton: human::Skeleton,
    bones: Vec<Mat4>,
}

impl SmokeScene {
    fn new(e: &mut Engine) -> SmokeScene {
        let mut cube = MeshData::default();
        cube.add_box(Vec3::ZERO, Vec3::splat(0.5), Quat::IDENTITY, 1.0, &Surf::color(0.9, 0.3, 0.2).rough(0.4));
        let mut sphere = MeshData::default();
        sphere.add_sphere(Vec3::ZERO, Vec3::splat(0.6), 16, 24, &Surf::color(0.85, 0.85, 0.9).rough(0.2).metal(1.0));
        let mut ground = MeshData::default();
        let g = 60.0;
        ground.quad_auto_uv([vec3(-g, 0.0, g), vec3(g, 0.0, g), vec3(g, 0.0, -g), vec3(-g, 0.0, -g)], 0.25, &Surf::default());
        let car = vehicle::build(VehicleKind::Sedan, Lod::High);
        let car_body = car.body.parts.iter().map(|(k, m)| (*k, AssetLibrary::upload_mesh(&mut e.gfx, m))).collect();
        let look = human::random_look(7, Outfit::Protagonist);
        let hm = human::build(&look, Lod::High);
        let human_parts = hm.parts.iter().map(|(k, m)| (*k, AssetLibrary::upload_skinned(&mut e.gfx, m))).collect();
        SmokeScene {
            cube: AssetLibrary::upload_mesh(&mut e.gfx, &cube),
            sphere: AssetLibrary::upload_mesh(&mut e.gfx, &sphere),
            ground: AssetLibrary::upload_mesh(&mut e.gfx, &ground),
            car_body,
            human: human_parts,
            skeleton: hm.skeleton,
            bones: Vec::new(),
        }
    }

    fn draw(&mut self, e: &mut Engine, t: f32) {
        let a = &e.assets;
        e.list.push(self.ground, a.material(MatKey::Asphalt), Layer::Opaque, &Mat4::IDENTITY, Style::DEFAULT.shadow(false));
        for i in 0..5 {
            let m = Mat4::from_trs(vec3(i as f32 * 1.6 - 3.2, 0.5, -4.0), Quat::from_yaw(t + i as f32), Vec3::ONE);
            e.list.push(self.cube, a.material(MatKey::Painted), Layer::Opaque, &m, Style::tint([200, 60, 40, 255]));
        }
        e.list.push(self.sphere, a.material(MatKey::Metal), Layer::Opaque, &Mat4::translation(vec3(3.0, 0.6, -1.0)), Style::DEFAULT);
        let car_m = Mat4::from_trs(vec3(-3.0, 0.0, 0.0), Quat::from_yaw(0.6), Vec3::ONE);
        for (k, mesh) in &self.car_body {
            let layer = if k.is_transparent() { Layer::Transparent } else { Layer::Opaque };
            e.list.push(*mesh, a.material(*k), layer, &car_m, Style::tint([40, 70, 140, 255]).shadow(k.casts_shadow()));
        }
        let anim = AnimState { kind: AnimKind::Walk, phase: t * 1.4 % 1.0, speed: 1.4, ..AnimState::default() };
        human::pose(&self.skeleton, &anim, &Mat4::from_trs(vec3(0.5, 0.0, 0.5), Quat::from_yaw(t * 0.3), Vec3::ONE), &mut self.bones);
        for (k, mesh) in &self.human {
            e.list.push_skinned(*mesh, a.skinned_material(*k), &self.bones, true);
        }
        e.list.push_light(vec3(0.0, 2.0, 1.0), 8.0, vec3(1.0, 0.6, 0.3));
    }
}

fn capture(e: &mut Engine, path: &str) {
    match e.gfx.capture(e.width, e.height) {
        Some((w, h, rgba)) => match png::encode_rgba(w, h, &rgba) {
            Some(bytes) => {
                if std::fs::write(path, bytes).is_ok() {
                    log_info!("captured {w}x{h} to {path}");
                } else {
                    log_warn!("cannot write {path}");
                }
            }
            None => log_warn!("png encode failed"),
        },
        None => log_warn!("capture not supported by {}", e.gfx.backend().name()),
    }
}

fn env_for_hour(hour: f32, t: f32) -> FrameEnv {
    let mut env = FrameEnv { time: t, ..FrameEnv::default() };
    let ang = (hour / 24.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
    let sun = vec3(ang.cos() * 0.6, ang.sin(), 0.45).normalize_or(Vec3::Y);
    env.sun_dir = sun;
    let day = crate::core::math::smoothstep(-0.12, 0.2, sun.y);
    env.night = 1.0 - day;
    env.sun_intensity = 3.2 * day;
    env
}

fn dump_map(seed: u64, path: &str) -> Result<(), String> {
    let t0 = std::time::Instant::now();
    let map = Map::generate(seed);
    log_info!(
        "map generated in {:.2}s: {} buildings, {} props, {} road edges, {} pois",
        t0.elapsed().as_secs_f32(),
        map.buildings.len(),
        map.props.len(),
        map.roads.edges.len(),
        map.pois.len()
    );
    let size = 2048;
    let rgba = crate::world::debug::overview(&map, size);
    let bytes = png::encode_rgba(size, size, &rgba).ok_or("png encode failed")?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    log_info!("map overview written to {path}");
    Ok(())
}

pub fn run(args: Args) -> Result<(), String> {
    crate::core::log::init("manian.log");
    if let Some(path) = args.dump_map.as_deref() {
        return dump_map(args.seed, path);
    }
    let mut settings = Settings::load();
    if let Some(b) = args.backend {
        settings.backend = b;
    }
    if let Some(q) = args.quality {
        settings.quality_preset(q);
    }
    if let Some(w) = args.width {
        settings.width = w;
    }
    if let Some(h) = args.height {
        settings.height = h;
    }
    if let Some(f) = args.fullscreen {
        settings.fullscreen = f;
    }
    i18n::set_lang(settings.lang);

    let mut platform = Platform::init("Manian", settings.width, settings.height, settings.fullscreen)?;
    let mut input = Input::default();
    platform.poll(&mut input);
    let (w, h) = input.size();
    let (width, height) = (w.max(1), h.max(1));
    let gfx = match Gfx::init(platform.window_handle(), settings.backend, settings.gfx(width, height)) {
        Ok(g) => g,
        Err(e) if settings.backend != Backend::Auto => {
            log_warn!("{e}; falling back to auto");
            Gfx::init(platform.window_handle(), Backend::Auto, settings.gfx(width, height))?
        }
        Err(e) => return Err(e),
    };
    log_info!("backend {} on {}", gfx.backend().name(), gfx.adapter());
    platform.set_title(&format!("Manian [{}]", gfx.backend().name()));

    let mut gfx = gfx;
    let assets = AssetLibrary::new(&mut gfx);
    let ui = Ui::new(&mut gfx, assets.white());
    let mut audio = AudioSystem::new();
    audio.set_volumes(settings.master_volume, settings.sfx_volume, settings.ambience_volume);
    let mut e = Engine {
        settings,
        gfx,
        assets,
        ui,
        audio,
        list: RenderList::new(),
        input,
        actions: Actions::default(),
        width,
        height,
        time: 0.0,
        dt: 0.0,
        frame: 0,
        quit: false,
        mouse_captured: false,
        platform,
    };

    let mut smoke = (args.scene == Scene::Smoke).then(|| SmokeScene::new(&mut e));
    let mut world: Option<(Arc<Map>, WorldStreamer, FlyCam)> = None;
    let mut game: Option<Game> = None;
    match args.scene {
        Scene::Smoke => {}
        Scene::World => {
            let t0 = e.platform.time();
            let map = Arc::new(Map::generate(args.seed));
            log_info!("map generated in {:.2}s", e.platform.time() - t0);
            let start = args.pos.unwrap_or_else(|| {
                let p = map.pois.first().map(|p| p.pos).unwrap_or(Vec3::ZERO);
                p + vec3(0.0, 60.0, 0.0)
            });
            let (yaw, pitch) = args.look.unwrap_or((0.0, -0.3));
            let streamer = WorldStreamer::new(map.clone(), e.settings.view_distance);
            world = Some((map, streamer, FlyCam { pos: start, yaw, pitch }));
        }
        Scene::Game => game = Some(Game::new(&mut e, &args)),
    }

    let mut last = e.platform.time();
    let start_time = last;
    let mut camera = Camera::default();
    let mut fps_acc = (0.0f32, 0u32, 0.0f32);
    loop {
        if !e.platform.poll(&mut e.input) || e.quit {
            break;
        }
        let now = e.platform.time();
        e.dt = ((now - last) as f32).clamp(0.0, 0.1);
        last = now;
        e.time = now - start_time;
        let (iw, ih) = e.input.size();
        if e.input.resized() && iw > 0 && ih > 0 {
            e.width = iw;
            e.height = ih;
            e.gfx.resize(iw, ih);
        }
        if e.width == 0 || e.height == 0 || iw == 0 || ih == 0 {
            e.platform.sleep_ms(16);
            continue;
        }
        e.actions.update(&e.input, &e.settings.bindings, e.settings.mouse_sensitivity, e.settings.invert_y);
        fps_acc.0 += e.dt;
        fps_acc.1 += 1;
        if fps_acc.0 >= 0.5 {
            fps_acc.2 = fps_acc.1 as f32 / fps_acc.0;
            fps_acc = (0.0, 0, fps_acc.2);
        }

        camera.aspect = e.width as f32 / e.height.max(1) as f32;
        camera.fov_y = e.settings.fov_deg.to_radians() * 0.75;
        let t = e.time as f32;
        let mut env = env_for_hour(args.hour.unwrap_or(15.0), t);
        e.ui.begin(e.width, e.height);

        if let Some(g) = game.as_mut() {
            g.frame(&mut e, &mut camera, &mut env);
        } else {
            e.list.begin(&camera);
            if let Some(s) = smoke.as_mut() {
                camera.pos = vec3((t * 0.2).sin() * 9.0, 3.5, (t * 0.2).cos() * 9.0);
                camera.look_at(vec3(0.0, 0.8, 0.0));
                e.list.begin(&camera);
                s.draw(&mut e, t);
            }
            if let Some((_, streamer, cam)) = world.as_mut() {
                if !e.mouse_captured && e.input.focused() {
                    e.set_mouse_capture(true);
                }
                if e.actions.pressed(Action::Pause) {
                    e.quit = true;
                }
                cam.update(&e.actions, e.actions.down(Action::Sprint), e.dt);
                camera.pos = cam.pos;
                camera.rot = cam.rot();
                camera.far = e.settings.view_distance + 500.0;
                e.list.begin(&camera);
                streamer.update(&mut e.gfx, &e.assets, camera.pos);
                streamer.draw(&mut e.list, &camera, env.night);
                let st = streamer.stats();
                e.ui.text(
                    16.0,
                    40.0,
                    18.0,
                    [255, 255, 255, 230],
                    Align::Left,
                    &format!(
                        "{:.0},{:.0},{:.0}  chunks {} / {}  tris {}",
                        camera.pos.x, camera.pos.y, camera.pos.z, st.chunks_loaded, st.chunks_pending, st.triangles
                    ),
                );
            }
            let s = e.gfx.stats();
            e.ui.text(
                16.0,
                16.0,
                18.0,
                [255, 255, 255, 230],
                Align::Left,
                &format!("{} {:.0} fps  draws {}  tris {}", e.gfx.backend().name(), fps_acc.2, s.draw_calls, s.triangles),
            );
        }

        e.ui.end(&mut e.gfx, &mut e.list);
        let shadows = e.settings.shadows;
        let (sw, sh) = (e.width, e.height);
        e.list.submit(&mut e.gfx, &camera, &env, (sw, sh), shadows);
        e.audio.update(e.dt);
        e.frame += 1;
        let done = args.frames.is_some_and(|n| e.frame >= u64::from(n));
        if done && let Some(path) = args.capture.as_deref() {
            capture(&mut e, path);
        }
        e.gfx.end_frame();
        if done {
            break;
        }
    }
    if let Some(g) = game.as_mut() {
        g.shutdown(&mut e);
    }
    if let Some((_, mut streamer, _)) = world {
        streamer.release(&mut e.gfx);
    }
    e.set_mouse_capture(false);
    Ok(())
}
