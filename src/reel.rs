//! Vizör's videos: short films shot live with the game's own models while somebody watches.
use crate::audio;
use crate::cars::{self, SPECS};
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::phys::Car;
use crate::props;
use crate::race::{Eye, Race};
use crate::render::{Env, Object, Renderer, Scene};
use crate::stock;
use crate::tex;
use crate::ui::tr;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub enum Reel {
    Race(Eye),
    Car(usize, u32),
    Meadow,
    Herd,
    City,
}
pub struct Video {
    pub title: [&'static str; 2],
    pub by: &'static str,
    /// Seconds; a live stream has no end.
    pub length: f32,
    pub reel: Reel,
}
const fn video(title: [&'static str; 2], by: &'static str, length: f32, reel: Reel) -> Video {
    Video { title, by, length, reel }
}
pub const COUNT: usize = 12;
pub static VIDEOS: [Video; COUNT] = [
    video(["Tepe Pisti, yarışın tamamı", "Hill Circuit, the full race"], "Kıyı Ligi", 170.0, Reel::Race(Eye::Trackside)),
    video(["Doruk Ege: her gün binilir mi?", "Doruk Ege: good every day?"], "Direksiyon", 44.0, Reel::Car(cars::SEDAN, 0x9A_A3AB)),
    video(["Çiftlikte kim kimdir", "Who's who on the farm"], "Köy Günlüğü", 48.0, Reel::Herd),
    video(["Bir çayırın yirmi dört saati", "Twenty-four hours of a meadow"], "Açık Hava", 72.0, Reel::Meadow),
    video(["Pilotun gözünden bir tur", "A lap through the driver's eyes"], "Kıyı Ligi", 75.0, Reel::Race(Eye::Hood)),
    video(["Kupa mı, keyif mi? Hızlı coupe", "Trophies or fun? The quick coupé"], "Direksiyon", 44.0, Reel::Car(cars::COUPE, 0xB0_2A22)),
    video(["Yakındaki kavşak, canlı yayın", "The junction nearby, live"], "Şehir Kamerası", 0.0, Reel::City),
    video(["Eski kasa, yeni ömür", "Old body, new life"], "Direksiyon", 44.0, Reel::Car(cars::CLASSIC, 0x3E_6B5A)),
    video(["Takip kamerası: virajlarda ne oluyor?", "Chase camera: what happens in the bends"], "Kıyı Ligi", 90.0, Reel::Race(Eye::Chase)),
    video(["İki teker üstünde ilk gün", "First day on two wheels"], "Direksiyon", 44.0, Reel::Car(cars::MOTO, 0x20_242A)),
    video(["Dağ yolu için hangisi?", "Which one for the mountain road?"], "Direksiyon", 44.0, Reel::Car(cars::SUV, 0xD8_D5CC)),
    video(["Tarladan kasabaya: kamyonet", "From field to town: the pickup"], "Direksiyon", 44.0, Reel::Car(cars::PICKUP, 0x6E_4A2C)),
];
/// Seconds given to each animal of the farm film.
const TURN: f32 = 8.0;

/// A hillside with trees, a fence and nothing else to do.
struct Meadow {
    land: Shared,
    near: Shared,
}
fn rise(p: V2) -> f32 {
    let far = smooth(14.0, 120.0, p.len());
    (fbm(p.x * 0.02 + 30.0, p.y * 0.02 + 30.0, 5, 4, 0) - 0.5) * lerp(0.7, 34.0, far) + far * 7.0
}
impl Meadow {
    fn new() -> Self {
        const N: i32 = 80;
        let mut land = Mesh::default();
        let at = |i: i32, j: i32| {
            // Fine near the middle, wide towards the horizon.
            let s = |k: i32| {
                let t = k as f32 / N as f32 * 2.0 - 1.0;
                t * 30.0 + t * t * t * 300.0
            };
            let p = v2(s(i), s(j));
            p.at(rise(p))
        };
        for j in 0..=N {
            for i in 0..=N {
                let p = at(i, j);
                let n = (at(i, j + 1) - at(i, j - 1)).cross(at(i + 1, j) - at(i - 1, j)).norm();
                let dry = noise(p.x * 0.06, p.z * 0.06, 8, 0);
                land.vert(p, n, [p.x / 5.0, p.z / 5.0], [lerp(120.0, 172.0, dry) as u8, lerp(146.0, 166.0, dry) as u8, 92, 8], 1.0);
            }
        }
        for j in 0..N {
            for i in 0..N {
                let a = (j * (N + 1) + i) as u32;
                let b = a + N as u32 + 1;
                land.tri(tex::GRASS, [a, b, b + 1]);
                land.tri(tex::GRASS, [a, b + 1, a + 1]);
            }
        }
        let mut near = Mesh::default();
        let mut r = Rng::new(21);
        let kinds = [props::PLANE, props::PINE, props::OLIVE, props::BUSH].map(|k| props::build(k, false));
        for k in 0..46 {
            let a = k as f32 * 2.4;
            let p = v2(a.sin(), a.cos()) * (15.0 + k as f32 * 1.7);
            let s = r.range(0.75, 1.2);
            if let Some(t) = kinds.get(r.below(kinds.len())) {
                near.append(t, Xf::yaw(r.range(0.0, TAU), p.at(rise(p) - 0.05)).scaled(v3(s, s, s)), None);
            }
        }
        let tuft = props::build(props::TUFT, false);
        for _ in 0..420 {
            let p = heading(r.range(0.0, TAU)).xz() * (2.2 + 22.0 * r.f() * r.f().sqrt());
            near.append(&tuft, Xf::yaw(r.range(0.0, TAU), p.at(rise(p) - 0.02)), None);
        }
        let wood = [126, 100, 72, 30];
        for k in -9..9 {
            let post = |k: i32| {
                let p = v2(k as f32 * 2.6, -6.5 + (k as f32 * 0.7).sin() * 0.25);
                p.at(rise(p))
            };
            let (a, b) = (post(k), post(k + 1));
            near.tube(tex::WOOD, &[(a - UP * 0.3, 0.07), (a + UP * 1.15, 0.06)], 7, wood, true);
            for y in [0.5, 0.95] {
                near.tube(tex::WOOD, &[(a + UP * y, 0.04), (b + UP * (y - 0.03), 0.035)], 6, wood, true);
            }
        }
        Self { land: Rc::new(land.upload()), near: Rc::new(near.upload()) }
    }
    fn place(&self, s: &mut Scene) {
        for (m, shadow) in [(&self.land, false), (&self.near, true)] {
            s.objects.push(Object { mesh: m.clone(), xf: Xf::ID, tint: [1.0; 4], shadow, emissive: 0.0 });
        }
    }
}

pub struct Studio {
    race: Race,
    /// Where the race film stands, so that it only ever moves on.
    raced: f32,
    meadow: Option<Meadow>,
    animal: usize,
}
impl Default for Studio {
    fn default() -> Self {
        Self { race: Race::default(), raced: f32::MAX, meadow: None, animal: usize::MAX }
    }
}
fn hour_of(t: f32, length: f32) -> f32 {
    (5.0 + 24.0 * t / length).rem_euclid(24.0)
}

impl Studio {
    /// Engine heard in the film: speed, load, road speed.
    pub fn motor(&self, reel: Reel, t: f32) -> Option<[f32; 3]> {
        match reel {
            Reel::Race(_) => Some(self.race.motor()),
            Reel::Car(k, _) if (22.0..34.0).contains(&t) => {
                let blip = ((t - 22.0) * 0.9).sin().max(0.0);
                Some([lerp(850.0, if k == cars::MOTO { 8200.0 } else { 5200.0 }, blip), blip, 0.0])
            }
            _ => None,
        }
    }
    /// Words shown along the bottom of the picture.
    pub fn caption(&self, v: &Video, t: f32) -> String {
        match v.reel {
            Reel::Car(k, _) => {
                let Some(s) = SPECS.get(k) else { return String::new() };
                match t {
                    t if t < 9.0 => s.name.to_owned(),
                    t if t < 15.5 => format!("{:.0} {}, {:.0} kg", s.power * 1.36, tr("beygir", "horsepower"), s.mass),
                    t if t < 22.0 => format!("{} {:.2} m, {} {:.2} m", tr("Uzunluk", "Length"), s.l, tr("yükseklik", "height"), s.h),
                    t if t < 34.0 => tr("Motorun sesini dinleyelim", "Let's hear the engine").to_owned(),
                    t if t < 39.0 => format!("{} {:.0} km/h", tr("Son hız", "Top speed"), s.top * 3.6),
                    _ => format!("{} ₺{}", tr("Sıfır fiyatı", "New from"), s.price),
                }
            }
            Reel::Herd => {
                let list = [
                    ["İnek. Günde bir kez sağılır.", "Cow. Milked once a day."],
                    ["Buzağı. Annesinden uzaklaşmaz.", "Calf. Never far from its mother."],
                    ["Koyun. Sesten ürker, sakin yaklaş.", "Sheep. Noise scares it, so walk up slowly."],
                    ["Tavuk. Geceyi kümeste geçirir.", "Hen. Spends the night in the coop."],
                    ["Horoz. Gün doğarken öter.", "Cock. Crows at sunrise."],
                    ["Köpek. Sevdiğinle peşinden gelir.", "Dog. Pet it and it follows you."],
                ];
                let [a, b] = list.at((t / TURN) as usize % list.len());
                tr(a, b).to_owned()
            }
            Reel::Meadow => {
                let h = hour_of(t, v.length);
                format!("{:02}:{:02}", h as u32, (h.fract() * 6.0) as u32 * 10)
            }
            Reel::Race(_) => format!("{} {}/{}", tr("Tur", "Lap"), self.race.round(), crate::race::LAPS),
            Reel::City => String::new(),
        }
    }
    /// Brings the race to the moment `t` of its film.
    fn follow(&mut self, t: f32) {
        if t < self.raced {
            self.race = Race::film();
            self.raced = 0.0;
        }
        while self.raced < t {
            let dt = (t - self.raced).min(0.045);
            self.race.demo(dt);
            self.raced += dt.max(0.0005);
        }
    }
    /// Films one moment of a video into `target`.
    pub fn shoot(&mut self, v: &Video, t: f32, sound: bool, g: &mut Game, r: &mut Renderer, target: u32, size: [u32; 2]) {
        let shade = if r.shadows() { 45.0 } else { 0.0 };
        match v.reel {
            Reel::Race(eye) => {
                self.follow(t + 3.0);
                let s = self.race.scene(&g.models, g.age, eye);
                r.view(&s, target, size, shade);
            }
            Reel::City => {
                let mut s = Scene::default();
                g.draw_junction(&mut s);
                r.view(&s, target, size, 0.0);
            }
            Reel::Car(kind, colour) => {
                let mut s = g.portrait(kind, colour);
                let l = SPECS.get(kind).map_or(4.0, |s| s.l);
                let h = SPECS.get(kind).map_or(1.4, |s| s.h);
                // A slow circle, a low walk along the side, a look at the front, and out again.
                let (yaw, pitch, far, up) = match t {
                    t if t < 9.0 => (PI - 0.9 + t * 0.09, -0.16, l * 1.45, 0.42),
                    t if t < 15.5 => (PI * 0.5 + 0.35 - (t - 9.0) * 0.1, -0.06, l * 1.0, 0.45),
                    t if t < 22.0 => (-0.5 + (t - 15.5) * 0.1, -0.2, l * 1.15, 0.45),
                    t if t < 34.0 => (PI + 0.45 - (t - 22.0) * 0.05, -0.05, l * 0.92, 0.5),
                    _ => (PI - 0.4 - (t - 34.0) * 0.07, -0.3, l * 1.7, 0.4),
                };
                let c = Xf::from_yp(yaw, pitch, V3::default());
                s.cam = Xf { t: v3(0.0, h * up, 0.0) + c.z * (far + 1.1), ..c };
                s.fov = 0.62;
                s.env.time = g.age;
                r.view(&s, target, size, 0.0);
            }
            Reel::Meadow | Reel::Herd => {
                let field = self.meadow.get_or_insert_with(Meadow::new);
                let herd = v.reel == Reel::Herd;
                let hour = if herd { 9.6 } else { hour_of(t, v.length) };
                let mut s = Scene { env: Env::at(hour, if herd { 0.2 } else { 0.35 + 0.25 * (t * 0.16).sin() }, 0.0, 0.0, g.age), ..Scene::default() };
                field.place(&mut s);
                if herd {
                    let k = (t / TURN) as usize % stock::SHOWN.len();
                    let u = t % TURN;
                    let Some(&(kind, call)) = stock::SHOWN.get(k) else { return };
                    let yaw = 1.15 + (u * 0.35).sin() * 0.3;
                    let ground = V3::default().xz().at(rise(V2::default()));
                    for (mesh, xf) in g.stock.pose(kind, Xf::yaw(yaw, ground), g.age, u) {
                        s.objects.push(Object { mesh, xf, tint: [1.0; 4], shadow: true, emissive: 0.0 });
                    }
                    let tall = kind.tall();
                    let c = Xf::from_yp(0.16 - u * 0.03, -0.08, V3::default());
                    s.cam = Xf { t: ground + UP * (tall * 0.62) + c.z * (tall * 2.3 + 0.35), ..c };
                    s.fov = 0.72;
                    if sound && std::mem::replace(&mut self.animal, k) != k {
                        audio::ui(call);
                    }
                } else {
                    let c = Xf::from_yp(0.25 - t * 0.004, -0.02, v3(0.0, rise(v2(0.0, 6.0)) + 1.7, 6.0));
                    s.cam = c;
                    s.fov = 0.95;
                }
                r.view(&s, target, size, shade);
            }
        }
    }
}
impl Game {
    /// The car alone on a round stage.
    pub fn portrait(&self, kind: usize, colour: u32) -> Scene {
        let mut s = self.studio();
        let Some(m) = self.models.get(kind) else { return s };
        let tint = [(colour >> 16 & 255) as f32 / 255.0, (colour >> 8 & 255) as f32 / 255.0, (colour & 255) as f32 / 255.0, 0.86];
        let mut add = |mesh: &Shared, xf: Xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint, shadow: false, emissive: 0.0 });
        add(&self.kit.stage, Xf::ID.scaled(v3(9.0, 9.0, 9.0)));
        add(&m.body[0], Xf::ID);
        m.wheels(&Car { kind, crank: 1.2, ..Default::default() }, Xf::ID, false, &mut add);
        s.glass.push(Object { mesh: m.glass.clone(), xf: Xf::ID, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        s
    }
}
