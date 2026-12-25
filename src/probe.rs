//! Scripted input and screenshots for automated checks; built only with the `probe` feature.
use crate::city::Use;
use crate::config::{Input, Settings};
use crate::ffi;
use crate::game::Game;
use crate::math::*;
use crate::render::Renderer;
use std::collections::VecDeque;

static MUTE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn mute(s: &mut crate::render::Scene) {
    match MUTE.lock().map(|m| m.clone()).unwrap_or_default().as_str() {
        "trees" => s.trees.clear(),
        "casters" => {
            s.casters.clear();
            s.shades.clear();
        }
        "statics" => s.statics.clear(),
        "terrain" => s.terrain.clear(),
        "objects" => s.objects.clear(),
        "skins" => s.skins.clear(),
        "water" => s.water.clear(),
        "all" => {
            (s.casters, s.shades, s.statics, s.terrain, s.objects, s.skins, s.trees, s.glass) = Default::default();
        }
        _ => {}
    }
}
pub struct Probe {
    lines: VecDeque<String>,
    wait: f32,
    held: Vec<i32>,
    shot: Option<String>,
    out: String,
    frames: u32,
    time: f32,
    worst: f32,
    started: bool,
    mark: std::time::Instant,
    cost: [f32; 3],
    orbit: [f32; 3],
    /// Vehicle whose plate the camera looks at: front or rear, distance, height and sideways shift.
    plate: Option<(u32, usize, V3)>,
    pub pin: f32,
    subject: Option<(V3, f32)>,
    pub press: Option<String>,
    /// Coarse copy of the last frame, its pixels and how many jumps were saved.
    spin: f32,
    eye: f32,
    lanes: (f32, [f32; 6]),
    ahead: f32,
    watch: Option<(Vec<[f32; 3]>, Vec<u8>, u32)>,
}
impl Probe {
    pub fn load() -> Self {
        let a: Vec<String> = std::env::args().collect();
        let text = a.get(1).map_or(Ok(String::new()), std::fs::read_to_string).unwrap_or_else(|e| {
            println!("  script not read: {e}");
            std::process::exit(2)
        });
        Self {
            lines: text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(String::from).collect(),
            wait: 0.0,
            held: Vec::new(),
            shot: None,
            out: a.get(2).cloned().unwrap_or_default(),
            frames: 0,
            time: 0.0,
            worst: 0.0,
            started: false,
            mark: std::time::Instant::now(),
            cost: [0.0; 3],
            orbit: [0.0; 3],
            plate: None,
            pin: 0.0,
            press: None,
            subject: None,
            spin: 0.0,
            eye: 0.0,
            lanes: (0.0, [0.0; 6]),
            ahead: 0.0,
            watch: None,
        }
    }
    pub fn lap(&mut self, i: usize) {
        let c = self.mark.elapsed().as_secs_f32() * 1000.0;
        self.mark = std::time::Instant::now();
        if let Some(v) = self.cost.get_mut(i) {
            *v = lerp(*v, c, 0.05);
        }
    }
    fn code(k: &str) -> i32 {
        match k {
            "space" => 0x20,
            "shift" => 0x10,
            "ctrl" => 0x11,
            "esc" => 0x1B,
            "enter" => 0x0D,
            "lmb" => 1000,
            "rmb" => 1001,
            "up" => 0x26,
            "down" => 0x28,
            "left" => 0x25,
            "right" => 0x27,
            "back" => 0x08,
            "del" => 0x2E,
            _ => k.bytes().next().map_or(0, |b| i32::from(b.to_ascii_uppercase())),
        }
    }
    /// Runs script lines; returns true when play should be forced on.
    pub fn step(&mut self, input: &mut Input, set: &Settings, g: &mut Game, phone: &mut crate::phone::Phone, desk: &mut crate::desk::Desk, r: &mut Renderer, dt: f32) -> bool {
        input.focus = true;
        input.cursor = v2(1430.0, 20.0);
        self.frames += 1;
        self.time += dt;
        self.worst = self.worst.max(dt);
        input.force(&self.held);
        g.me.look.x += self.spin * dt;
        // Traffic measurement runs the game several times faster than the screen.
        if self.lanes.0 > 0.0 {
            for _ in 0..8 {
                g.update(input, set, 1.0 / 60.0);
                g.probe_lanes(&mut self.lanes.1, 1.0 / 60.0);
                self.lanes.0 -= 1.0 / 60.0;
            }
            if self.lanes.0 <= 0.0 {
                let [run, wrong, off, still, hits, cross] = self.lanes.1;
                println!(
                    "  traffic: driving {run:.0}s, standing {still:.0}s, at junctions {cross:.0}s, wrong side {:.2}%, off road {:.2}%, crashes per 10 min {:.2}",
                    wrong / (run - cross).max(1.0) * 100.0,
                    off / (run - cross).max(1.0) * 100.0,
                    hits / (run + still).max(1.0) * 600.0
                );
                self.lanes.1 = [0.0; 6];
            }
            return false;
        }
        self.wait -= dt;
        let mut play = false;
        while self.wait <= 0.0 && self.shot.is_none() {
            let Some(l) = self.lines.pop_front() else {
                if self.started {
                    input.close = true;
                }
                return play;
            };
            self.started = true;
            let w: Vec<&str> = l.split_whitespace().collect();
            let s = |i: usize| w.get(i).copied().unwrap_or("");
            let n = |i: usize| s(i).parse::<f32>().unwrap_or(0.0);
            match s(0) {
                "play" => {
                    g.reset();
                    play = true;
                }
                "wait" => self.wait = n(1),
                "tap" => {
                    input.hit.push(Self::code(s(1)));
                    self.wait = 0.02;
                }
                "hold" => self.held.push(Self::code(s(1))),
                "free" => self.held.clear(),
                "look" => g.me.look = v2(n(1), n(2)),
                "auto" => {
                    if g.probe_auto() {
                        self.lines.push_front(l.clone());
                        self.wait = 0.05;
                    }
                }
                "flat" => g.probe_flat(s(1)),
                "view" => g.view = if s(1) == "first" { crate::game::View::First } else { crate::game::View::Third },
                "near" => println!("  near {} {}", s(1), g.probe_near(s(1))),
                "saveload" => {
                    let mut a = g.save();
                    if !s(1).is_empty() {
                        a.insert("version".into(), s(1).to_string());
                    }
                    let ok = g.load(&a);
                    let b = g.save();
                    for (k, v) in &a {
                        if b.get(k) != Some(v) {
                            println!("  differs {k}: {v} / {:?}", b.get(k));
                        }
                    }
                    println!("  save {} keys, loaded {ok}", a.len());
                }
                "backend" => println!("  backend {}", r.backend),
                "orbit" => self.orbit = [n(1), n(2), n(3)],
                "hour" => g.hour = n(1),
                "plate" => {
                    let id = g.probe_plate(n(1) as usize, n(6));
                    self.plate = Some((id, n(2) as usize, v3(n(5), n(4), n(3))));
                }
                "rain" => g.force_rain(n(1)),
                "wet" => {
                    g.weather.rain = n(1);
                    g.weather.cloud = n(1);
                    g.weather.wet = n(1);
                }
                "zone" => {
                    let k = s(1).to_string();
                    let found = crate::world::cells().find(|c| format!("{:?}", g.world.zone.at(crate::world::ci(c.0, c.1))).eq_ignore_ascii_case(&k));
                    println!("  zone {k} {found:?}");
                    if let Some((i, j)) = found {
                        self.lines.push_front(format!("go {} {}", i + 1, j + 1));
                    }
                }
                "crowd" => {
                    let near = g.people.iter().filter(|p| p.anim.speed > 0.8 && !p.inside).min_by(|a, b| (a.pos - g.me.pos).len2().total_cmp(&(b.pos - g.me.pos).len2()));
                    if let Some(p) = near {
                        g.me.pos = p.pos + UP * 0.0 + Xf::yaw(p.yaw, V3::default()).x * 0.9;
                        g.me.yaw = p.yaw;
                        println!("  walker {:.1} m/s", p.anim.speed);
                    }
                }
                "at" => {
                    let p = crate::math::v2(n(1), n(2));
                    g.me.pos = p.at(g.world.ground(p).0.max(-1.4));
                    println!("  ground {:.1}", g.world.ground(p).0);
                    g.age = 0.0;
                }
                "sight" => {
                    let w = &g.world;
                    if let Some(p) = w.places.iter().find(|p| p.name.starts_with(s(1))) {
                        let k = crate::world::ni(p.node.0, p.node.1);
                        let q = w.node(k) + w.away(k) * n(2);
                        println!("  at {}", p.name);
                        self.orbit = [yaw_of(w.away(k).at(0.0)) + n(3), n(4), n(5)];
                        g.me.pos = q.at(w.ground(q).0);
                        (g.riding, g.room, g.age) = (None, None, 0.0);
                    }
                }
                "go" => {
                    let p = g.spot(n(1) as i32, n(2) as i32);
                    g.me.pos = p.at(g.world.ground(p).0);
                    g.riding = None;
                    g.room = None;
                    g.age = 0.0;
                }
                "shop" => g.probe_shop(s(1)),
                "span" => {
                    let yaw = g.probe_span(s(1), n(2) as usize, n(3) as usize);
                    self.orbit = [yaw + n(4), n(5), n(6)];
                }
                "wheels" => g.probe_wheels(n(1) as usize, n(2)),
                "hop" => g.me.pos.y += n(1),
                "purse" => g.me.money = n(1) as i64,
                "ferry" => g.probe_ferry(s(1), n(2) as usize, n(3)),
                "break" => g.probe_break(n(1) as usize),
                "typist" => g.probe_typist(n(1) as usize, v2(n(2), n(3))),
                "list" => g.probe_list(s(1)),
                "flat2" => g.probe_landing(n(1) as u32, n(2) as usize, n(3) > 0.5, v3(n(4), n(5), n(6))),
                "moves" => g.probe_moves(),
                "fight" => g.probe_fight(s(1), n(2)),
                "patrol" => g.probe_patrol(s(1), n(2)),
                "lorry" => g.probe_lorry(s(1), n(2) as usize),
                "semi" => g.probe_semi(s(1), n(2) as usize),
                "club" => g.probe_club(s(1), n(2) as usize),
                "skill" => g.probe_skill(s(1), n(2)),
                "ask" => g.probe_ask(n(1) as usize),
                "folk" => g.probe_folk(n(1) as u32),
                "front" => g.probe_front(s(1)),
                "press" => self.press = l.split_once(' ').map(|x| x.1.into()),
                "ground" => g.probe_arena(n(1) as usize, n(2), n(3), n(4)),
                "stop" => g.probe_stop(g.me.pos.x, g.me.pos.z),
                "queue" => g.probe_stop(g.me.pos.x, -1e5),
                "bus" => g.probe_bus(),
                "match" => g.probe_score(),
                "goal" => g.probe_goal(),
                "man" => {
                    self.subject = g.probe_man(n(1) as usize);
                    if self.subject.is_none() {
                        self.lines.push_front(l.clone());
                        self.wait = 0.05;
                    }
                }
                "portrait" => {
                    self.subject = if n(1) > 0.0 {
                        g.people.clear();
                        g.me.yaw = g.me.look.x;
                        g.probe_lineup(n(1) as usize, 1);
                        println!("  hair {} triangles", g.waves.near.count / 3);
                        g.people.last().map(|p| (p.pos, p.yaw))
                    } else {
                        g.me.yaw = 0.0;
                        Some((g.me.pos, 0.0))
                    };
                }
                "clock" => g.probe_clock(n(1) as usize),
                "car" => g.probe_car(n(1) as usize),
                "gun" => g.give(n(1) as usize, 200),
                "phone" => phone.probe(g, n(1) as usize),
                "desk" => {
                    for k in s(1).chars().filter_map(|c| c.to_digit(10)) {
                        put(&mut g.rig.owned, k as usize, true);
                    }
                    g.probe_desk();
                    self.wait = 0.8;
                }
                "ring" => (g.rig.ring, g.rig.glow, g.rig.hue) = (n(1) as usize, n(2) as usize, n(3)),
                "unplug" => (desk.power, desk.fresh) = (crate::desk::Power::Off, true),
                "shore" => g.probe_shore(n(1) as usize, n(2)),
                "errands" => println!("  errands {} of {}", g.probe_errands(), g.world.offices.len()),
                "office" => g.probe_office(if s(1) == "post" { Use::Post } else { Use::Headman }),
                "mail" => g.probe_mail(),
                "mall" => g.probe_mall(),
                "drape" => g.probe_drape(n(1), n(2), n(3) as usize),
                "sunny" => g.probe_sunny(n(1) > 0.0),
                "facade" => g.probe_facade(n(1)),
                "window" => g.probe_window(n(1) as usize, [n(2), n(3), n(4), n(5)]),
                "parcels" => g.probe_parcels(),
                "courier" => g.probe_courier(s(1) == "in"),
                "visit" => g.probe_visit(),
                "doormat" => g.probe_doormat(),
                "school" => g.probe_school(n(1) as usize, n(2) as usize),
                "crew" => g.probe_crew(),
                "firm" => {
                    g.cell.firms.first_mut().iter_mut().for_each(|r| r.done = r.done.max(6));
                    println!("  {}", g.sign_on(n(1) as usize)[0]);
                }
                "door" => g.probe_door(),
                "foot" => {
                    if let Some(r) = &g.room
                        && let Some(w) = r.way.as_ref().map(|w| w.well)
                    {
                        g.me.pos = r.frame.point(v3(w.foot + 0.5, 0.0, w.z1 - 0.55));
                    }
                }
                "side" => {
                    if let Some(r) = &g.room {
                        let d = match s(1) {
                            "left" => v3(-1.0, 0.0, 0.0),
                            "right" => v3(1.0, 0.0, 0.0),
                            "back" => v3(0.0, 0.0, -1.0),
                            _ => v3(0.0, 0.0, 1.0),
                        };
                        g.me.look = v2(yaw_of(r.frame.dir(d)), n(2));
                    }
                }
                "sill" => {
                    if let Some(r) = &g.room
                        && let Some(f) = r.fixtures.iter().find(|f| f.kind == crate::interior::Fit::Lift)
                    {
                        g.me.pos = r.frame.point(v3(f.pos.x - 0.65, 0.0, f.pos.z + 0.45));
                    }
                }
                "where" => {
                    if let Some(r) = &g.room {
                        println!("  cam {:?}", r.frame.inv_point(g.cam.t));
                        println!("  floor {} y {:.2} local {:?} aboard {}", r.floor, g.me.pos.y - r.building.y, r.frame.inv_point(g.me.pos), r.aboard(g.me.pos));
                    }
                }
                "seek" => {
                    if let Some(p) = g.goal_at.or_else(|| g.mate_at().map(|p| p.xz())) {
                        g.me.look = v2(yaw_of((p - g.me.pos.xz()).at(0.0)), 0.0);
                    }
                    println!("  goal {:?} mate {:?} me {:?} line {}", g.goal_at, g.mate_at(), g.me.pos, g.line.is_some());
                }
                "round" => g.probe_round(),
                "studio" => g.answer_studio(crate::game::Buy::Round),
                "update" => g.fetch_update(n(1) as usize),
                "day" => g.day = n(1) as u32,
                "errand" => {
                    g.probe_errand(n(1) as usize);
                }
                "pole" => {
                    let p = g.world.flags.get(n(1) as usize).copied().unwrap_or_default();
                    println!("  pole {p:?}");
                    let q = (p + crate::math::v3(5.0, 0.0, 9.0)).xz();
                    g.me.pos = q.at(g.world.ground(q).0);
                    g.me.look = v2(yaw_of(p - g.me.pos), 0.12);
                    (g.riding, g.room, g.age) = (None, None, 0.0);
                }
                "bed" => g.probe_sleep(n(1) as usize),
                "settle" => g.probe_settle(n(1)),
                "wed" => {
                    g.done.insert("return".into());
                    g.family_flat();
                    g.mate.with = n(1) > 0.0;
                }
                "lineup" => g.probe_lineup(n(1) as usize, n(2) as usize),
                "den" => {
                    g.probe_desk();
                    g.probe_den();
                    self.wait = 0.8;
                }
                "prog" => desk.probe(g, n(1) as usize, n(2) as usize),
                "dark" => g.rig.theme = usize::from(n(1) > 0.0),
                "web" => desk.probe_web(g, n(1) as usize),
                "wear" => g.rig.worn = true,
                "power" => g.probe_power(n(1) as usize, [n(2), n(3)], n(4) > 0.0),
                "fuse" => g.probe_fuse(),
                "way" => {
                    g.way = Some(g.me.pos.xz() + v2(n(1), n(2)));
                    g.reroute();
                }
                "worn" => (g.mains.phone.cycles, g.mains.laptop.cycles) = (n(1), n(1)),
                "goods" => {
                    for i in g.phone_goods().into_iter().chain(g.computer_goods()).filter(|i| matches!(i.act, crate::game::Buy::Renew(_))) {
                        println!("  {} {}: {}, health {:.3} {:.3}", i.name[0], i.price, g.take_gadget(i.act), g.mains.phone.health(), g.mains.laptop.health());
                    }
                }
                "clips" => {
                    (g.clips.owned, g.mains.disc) = ([true; 3], true);
                    g.clips.bag = n(1) > 0.0;
                }
                "oldpower" => g.probe_old_power(),
                "battery" => println!("  phone {:.3} {} laptop {:.3} {}", g.mains.phone.charge, g.phone_words(), g.mains.laptop.charge, g.supply_note()),
                "farm" => g.probe_farm(n(1) as usize),
                "stock" => g.probe_stock(n(1) as usize),
                "tractor" => g.probe_tractor(),
                "boss" => g.probe_boss(),
                "beasts" => g.probe_beasts(),
                "grow" => g.me.groom.grow(n(1)),
                "dress" => l.split_whitespace().skip(1).filter_map(|k| k.parse().ok()).for_each(|k| g.me.closet.put_on(k)),
                "groom" => g.me.groom = g.me.groom.cut(n(1) as usize).0.trim(n(2) as usize).0,
                "type" => input.typed = l.split_once(' ').map_or(String::new(), |x| x.1.into()),
                "cash" => g.earn(n(1) as i64),
                "crime" => g.crime(n(1)),
                "heal" => g.me.hp = 100.0,
                "film" => {
                    g.reset();
                    g.open_film();
                    play = true;
                }
                "mission" => {
                    println!("mission {} done {}", s(1), g.done.len());
                    g.begin(n(1) as usize);
                }
                "mute" => {
                    if let Ok(mut m) = MUTE.lock() {
                        *m = s(1).into();
                    }
                }
                "tiles" => {
                    let eye = g.cam.t;
                    let mut sum = [[0u32; 3]; 4];
                    for (k, l) in &g.streamer.loaded {
                        let (Some(m), Some(t)) = (&l.fixed, sum.get_mut(k.0 as usize)) else { continue };
                        let c = crate::chunk::origin(*k) + m.center - eye;
                        t[0] += m.count / 3;
                        t[1] += 1;
                        if c.len() < 140.0 {
                            println!("  L{} at {:.0}m r {:.0}: {} tris {} parts", k.0, c.len(), m.radius, m.count / 3, m.parts.len());
                        }
                    }
                    println!("{sum:?}");
                }
                "cops" => {
                    for c in g.cars.iter().filter(|c| c.role == crate::agents::Role::Police) {
                        println!("  cop {:.0}m v {:.1} path {} wait {:.1} back {:.1}", (c.car.pos - g.me.pos).len(), c.car.speed(), c.path.len(), c.wait, c.back);
                    }
                    for p in g.people.iter().filter(|p| p.mind == crate::agents::Mind::Cop) {
                        println!("  officer {:.0}m sees {}", (p.pos - g.me.pos).len(), p.sees);
                    }
                }
                "ear" => {
                    if let Ok(mut t) = crate::audio::TAP.lock() {
                        let b: Vec<u8> = t.iter().flat_map(|v| v.to_le_bytes()).collect();
                        t.clear();
                        if !s(1).is_empty() {
                            let _ = std::fs::write(format!("{}/{}.f32", self.out, s(1)), b);
                        }
                    }
                }
                "score" => crate::music::compose(|t, c| {
                    let b: Vec<u8> = c.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
                    let _ = std::fs::write(format!("{}/{t:?}.pcm", self.out), b);
                    println!("  {t:?} {:.1}s", c.len() as f32 / 48000.0);
                }),
                "heat" => g.crime(n(1)),
                "eye" => (self.eye, self.ahead) = (n(1), n(2)),
                "face" => g.probe_face = Some(([n(1), n(2), n(3)], [n(4), n(5), n(6)])),
                "pain" => g.me.anim.face.pain = n(1),
                "bills" => g.probe_utility(),
                "climb" => g.probe_climb(s(1)),
                "track" => desk.race.choose(n(1) as usize),
                "wild" => g.probe_wild(),
                "passes" => println!("  overtaking now {}, begun {}", g.cars.iter().filter(|c| c.pass > 0.0).count(), g.passes),
                "lanes" => {
                    self.lanes.0 = n(1);
                    self.wait = 0.05;
                }
                "arm" => g.probe_arm(),
                "nudge" => input.mouse = crate::math::v2(n(1), n(2)),
                "wheel" => input.wheel = n(1) as i32,
                "job" => g.probe_job(),
                "boom" => g.probe_boom(),
                "sfx" => crate::audio::play(crate::audio::ALL.get(n(1) as usize).copied().unwrap_or(crate::audio::Snd::Door), g.cam.t - g.cam.z * 3.0, 1.0),
                "watch" => self.watch = Some((Vec::new(), Vec::new(), 0)),
                "turn" => self.spin = n(1),
                "pin" => self.pin = n(1),
                "scale" => r.scale = n(1),
                "shot" => self.shot = Some(s(1).into()),
                "fps" => {
                    self.frames = 0;
                    self.time = 0.0;
                    self.worst = 0.0;
                }
                "print" => {
                    let car = g.riding_car().map(|c| (c.car.speed() * 3.6, c.car.rpm, c.car.health, c.car.pos));
                    println!(
                        "{l} | pos {:?} hp {:.0} wanted {} cars {} people {} inside {} car {car:?} money {} | fps {:.0} worst {:.1}ms scale {:.2} draws {} tris {} target {} | wait {:.1} update {:.1} draw {:.1}",
                        g.me.pos,
                        g.me.hp,
                        g.wanted,
                        g.cars.len(),
                        g.people.len(),
                        g.room.is_some(),
                        g.me.money,
                        self.frames as f32 / self.time.max(1e-3),
                        self.worst * 1000.0,
                        r.scale,
                        r.draws,
                        r.triangles,
                        set.target,
                        self.cost[0],
                        self.cost[1],
                        self.cost[2]
                    );
                }
                _ => println!("? {l}"),
            }
        }
        play
    }
    /// Swings the camera round the player for a look from another side.
    pub fn orbit(&self, g: &mut Game) {
        if let Some((id, side, by)) = self.plate
            && let Some(c) = g.cars.iter().find(|c| c.car.id == id)
            && let Some(f) = g.models.get(c.car.kind).and_then(|m| m.mounts.at(side))
        {
            let f = c.car.xf().then(f);
            let eye = f.t + f.z * by.z + UP * by.y + f.x * by.x;
            let z = (eye - f.t).norm();
            let x = UP.cross(z).norm();
            g.cam = Xf { x, y: z.cross(x), z, t: eye };
            return;
        }
        if let [yaw, pitch, dist] = self.orbit
            && dist > 0.0
        {
            let (at, front) = self.subject.map_or((g.me.pos, g.me.yaw), |(p, y)| (p, y + std::f32::consts::PI));
            let o = at + UP * if self.eye > 0.0 { self.eye } else { 1.35 } + heading(g.me.yaw) * self.ahead;
            let c = Xf::from_yp(front + yaw, pitch, V3::default());
            g.cam = Xf { t: o + c.z * dist, ..c };
        }
    }
    pub fn after(&mut self, r: &mut Renderer) {
        if let Some((old, pixels, saved)) = &mut self.watch {
            let [w, h] = r.size.map(|v| v as usize);
            let mut b = vec![0u8; w * h * 4];
            ffi::readback(&mut b);
            let now: Vec<[f32; 3]> = (0..60 * 38)
                .map(|i| {
                    let at = ((i / 60 * h / 38 + 8) * w + i % 60 * w / 60 + 8) * 4;
                    [0, 1, 2].map(|k| f32::from(b.get(at + k).copied().unwrap_or(0)))
                })
                .collect();
            let off = now.iter().zip(old.iter()).filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| (x - y).abs() > 45.0)).count();
            if old.len() == now.len() && off > 700 && *saved < 14 {
                println!("  jump {saved}: {off} of 2280 cells at {:.2}s", self.time);
                let _ = std::fs::write(format!("{}/j{saved}a.{w}x{h}.rgba", self.out), &pixels);
                let _ = std::fs::write(format!("{}/j{saved}b.{w}x{h}.rgba", self.out), &b);
                *saved += 1;
            }
            (*old, *pixels) = (now, b);
        }
        if let Some(n) = self.shot.take() {
            let mut b = vec![0u8; (r.size[0] * r.size[1] * 4) as usize];
            ffi::readback(&mut b);
            let _ = std::fs::write(format!("{}/{n}.{}x{}.rgba", self.out, r.size[0], r.size[1]), &b);
        }
    }
}
