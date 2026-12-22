//! Tea and coffee at home: brewing, pouring, and drinking it sip by sip, standing or in an armchair.
use crate::audio::{self, Snd};
use crate::bikes::{loft, rod};
use crate::cars::smooth_normals;
use crate::config::{self, Act, Input, Settings};
use crate::game::Game;
use crate::interior::{Fit, soft};
use crate::math::*;
use crate::mesh::{Mesh, Shared, shade};
use crate::render::{Object, Scene};
use crate::tex;
use crate::ui::tr;
use std::rc::Rc;

/// Sips in a full cup.
const SIPS: usize = 7;
const HEAT: [f32; 2] = [9.0, 7.0];
/// Game hours a pot stays warm, and how many cups it fills.
const WARM: f32 = 3.0;
const CUPS: [u32; 2] = [6, 2];
const TOP: f32 = 0.9;
/// From the centre of a held cup down to its foot.
const FOOT: [f32; 2] = [0.045, 0.03];
/// How high the hips are above the floor in a chair.
pub const SEAT: f32 = 0.5;
const CHINA: [u8; 4] = [244, 242, 236, 225];
const STEEL: [u8; 4] = [196, 198, 200, 235];
const BLACK: [u8; 4] = [28, 27, 27, 90];
const TEA: [u8; 4] = [168, 58, 22, 235];
const COFFEE: [u8; 4] = [46, 26, 16, 200];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drink {
    Tea,
    Coffee,
}
/// A kettle or a coffee pot: seconds left on the hob, when it was ready, cups left.
#[derive(Clone, Copy, Default)]
struct Pot {
    heat: f32,
    ready: f32,
    cups: u32,
}
#[derive(Clone, Copy)]
struct Cup {
    drink: Drink,
    left: usize,
    warm: f32,
}
#[derive(Clone, Copy)]
struct Chair {
    /// Seat on the floor, the way it faces, and where its user stands up to.
    at: V3,
    yaw: f32,
    from: V3,
    up: bool,
}
pub struct Brew {
    pots: [Pot; 2],
    cup: Option<Cup>,
    /// Pouring: which drink and for how long.
    pour: Option<(Drink, f32)>,
    sip: f32,
    chair: Option<Chair>,
    /// Glass on its way between a surface and the hand.
    from: Option<V3>,
    down: Option<V3>,
    /// Empties left on the table.
    left: Vec<(Drink, V3)>,
    meshes: [Vec<Shared>; 2],
    saucer: Shared,
    pot: [Shared; 2],
}

/// A thin wall seen from inside only, so that whatever stands in front of it stays visible.
fn far_wall(m: &mut Mesh, ring: &[(f32, f32)], sides: u32, col: [u8; 4]) {
    let path: Vec<(V3, f32)> = ring.iter().map(|(y, r)| (UP * *y, *r)).collect();
    let mut t = Mesh::default();
    t.tube(tex::FLAT, &path, sides, col, false);
    for (_, l) in &mut t.tris {
        l.reverse();
    }
    for v in &mut t.verts {
        let [x, y, z, w] = v.nrm;
        v.nrm = [255 - x, 255 - y, 255 - z, w];
    }
    m.append(&t, Xf::ID, None);
}
/// Radius of the waisted glass at height `y` from its foot.
fn waist(y: f32) -> f32 {
    let t = (y / 0.09).clamp(0.0, 1.0);
    0.0245 + 0.0042 * (t * 1.35).powi(3) - 0.0072 * (-(((t - 0.52) / 0.2).powi(2))).exp() + 0.0012 * (1.0 - t)
}
/// Waisted tea glass held at its middle, filled to `k`.
pub fn tea_glass(k: f32) -> Mesh {
    let mut m = Mesh::default();
    let at = |y: f32, r: f32| (UP * (y - FOOT[0]), r);
    let clear = [206, 214, 214, 245];
    let level = 0.012 + 0.066 * k;
    m.tube(tex::FLAT, &[at(0.0, 0.0), at(0.0, 0.022), at(0.004, 0.0255), at(0.012, waist(0.012))], 24, clear, false);
    if k > 0.0 {
        let n = 10;
        let mut ring: Vec<(V3, f32)> = (0..=n).map(|i| 0.012 + (level - 0.012) * i as f32 / n as f32).map(|y| at(y, waist(y))).collect();
        ring.push(at(level, 0.0));
        m.tube(tex::FLAT, &ring, 24, TEA, false);
    }
    let rim: Vec<(f32, f32)> = (0..=8).map(|i| level + (0.09 - level) * i as f32 / 8.0).map(|y| (y - FOOT[0], waist(y))).collect();
    far_wall(&mut m, &rim, 24, clear);
    let r = waist(0.09);
    m.tube(tex::FLAT, &[at(0.089, r - 0.0012), at(0.0895, r + 0.0006), at(0.091, r + 0.0004), at(0.0913, r - 0.0012)], 24, [236, 240, 240, 250], false);
    // Two bright streaks where the wall catches the window.
    for a in [0.6f32, 2.4] {
        let line: Vec<(V3, f32)> = (0..6).map(|i| level + (0.088 - level) * i as f32 / 5.0).map(|y| (v3(a.cos() * waist(y), y - FOOT[0], a.sin() * waist(y)), 0.0008)).collect();
        m.tube(tex::FLAT, &line, 4, [250, 252, 252, 250], false);
    }
    m
}
/// Small porcelain coffee cup with a handle on the right, filled to `k`.
fn coffee_cup(k: f32) -> Mesh {
    let mut m = Mesh::default();
    let at = |y: f32, r: f32| (UP * (y - FOOT[1]), r);
    m.tube(tex::FLAT, &[at(0.0, 0.0), at(0.0, 0.018), at(0.004, 0.019), at(0.012, 0.026), at(0.028, 0.032), at(0.05, 0.0345), at(0.056, 0.0352), at(0.0565, 0.0335)], 26, CHINA, false);
    far_wall(&mut m, &[(0.012, 0.022), (0.03, 0.03), (0.0565, 0.0335)].map(|(y, r)| (y - FOOT[1], r)), 26, CHINA);
    m.tube(tex::FLAT, &[at(0.011, 0.023), at(0.012, 0.0)], 26, CHINA, false);
    m.tube(tex::FLAT, &[at(0.044, 0.0349), at(0.047, 0.0352)], 26, [34, 66, 104, 200], false);
    if k > 0.0 {
        let y = 0.016 + 0.034 * k;
        let r = lerp(0.024, 0.0335, smooth(0.0, 1.0, k));
        m.tube(tex::FLAT, &[at(y, r), at(y + 0.0006, r - 0.004), at(y + 0.0004, 0.0)], 26, shade(COFFEE, 1.5), false);
        m.tube(tex::FLAT, &[at(y + 0.0008, r * 0.55), at(y + 0.0009, 0.0)], 20, COFFEE, false);
    } else {
        m.tube(tex::FLAT, &[at(0.0125, 0.02), at(0.014, 0.008), at(0.014, 0.0)], 18, [36, 20, 13, 20], false);
    }
    let ear: Vec<V3> = (0..=8).map(|i| i as f32 / 8.0 * PI).map(|a| v3(0.031 + a.sin() * 0.02, a.cos() * 0.013 + 0.001, 0.0)).collect();
    rod(&mut m, &ear, 0.0032, 8, CHINA);
    m
}
fn saucer() -> Mesh {
    let mut m = Mesh::default();
    let at = |y: f32, r: f32| (UP * y, r);
    m.tube(tex::FLAT, &[at(0.0, 0.0), at(0.0, 0.03), at(0.004, 0.045), at(0.011, 0.058), at(0.0125, 0.058), at(0.006, 0.044), at(0.003, 0.03), at(0.003, 0.0)], 28, CHINA, false);
    m.tube(tex::FLAT, &[at(0.0132, 0.0575), at(0.0112, 0.0545)], 28, [176, 44, 36, 200], false);
    m
}
/// The brewing pot that sits on the kettle: spout towards −x, handle towards +x, origin at its middle.
fn teapot() -> Mesh {
    let mut m = Mesh::default();
    let at = |y: f32, r: f32| (UP * y, r);
    m.tube(tex::FLAT, &[at(-0.06, 0.0), at(-0.06, 0.05), at(-0.055, 0.058), at(-0.02, 0.07), at(0.01, 0.068), at(0.045, 0.05), at(0.052, 0.05)], 30, STEEL, false);
    m.tube(tex::FLAT, &[at(0.052, 0.051), at(0.058, 0.046), at(0.066, 0.02), at(0.068, 0.006), at(0.076, 0.006), at(0.08, 0.012), at(0.09, 0.011), at(0.094, 0.0)], 24, STEEL, false);
    m.tube(tex::FLAT, &[(v3(-0.055, -0.025, 0.0), 0.019), (v3(-0.09, -0.005, 0.0), 0.014), (v3(-0.122, 0.036, 0.0), 0.009), (v3(-0.14, 0.05, 0.0), 0.0085)], 12, STEEL, true);
    m.tube(tex::FLAT, &[(v3(0.05, 0.034, 0.0), 0.006), (v3(0.105, 0.05, 0.0), 0.007), (v3(0.13, 0.036, 0.0), 0.011), (v3(0.132, -0.02, 0.0), 0.012), (v3(0.12, -0.045, 0.0), 0.007)], 10, BLACK, true);
    smooth_normals(&m, 0.75)
}
/// Copper coffee pot with a long handle towards +x and its lip towards −x.
fn cezve() -> Mesh {
    let mut m = Mesh::default();
    let copper = [186, 104, 62, 235];
    let at = |y: f32, r: f32| (UP * y, r);
    m.tube(tex::FLAT, &[at(-0.04, 0.0), at(-0.04, 0.042), at(-0.034, 0.047), at(0.0, 0.041), at(0.024, 0.032), at(0.04, 0.036), at(0.042, 0.034)], 28, copper, false);
    m.tube(tex::FLAT, &[at(0.042, 0.034), at(0.024, 0.03), at(0.015, 0.03), at(0.015, 0.0)], 28, shade(COFFEE, 1.3), false);
    loft(&mut m, &[(v3(-0.032, 0.036, 0.0), 0.012, 0.004, 2.0), (v3(-0.05, 0.044, 0.0), 0.004, 0.002, 2.0)], 10, copper);
    m.tube(tex::FLAT, &[(v3(0.034, 0.028, 0.0), 0.006), (v3(0.075, 0.046, 0.0), 0.006)], 8, copper, true);
    m.tube(tex::WOOD, &[(v3(0.07, 0.044, 0.0), 0.007), (v3(0.12, 0.06, 0.0), 0.009), (v3(0.175, 0.074, 0.0), 0.008), (v3(0.18, 0.075, 0.0), 0.0)], 10, [92, 58, 36, 110], true);
    smooth_normals(&m, 0.75)
}
/// Everything that stays on the counter: hobs, the kettle under the teapot, a tray of clean glasses, jars.
pub fn spread(m: &mut Mesh, f: Xf) {
    let mut k = Mesh::default();
    let at = |x: f32, y: f32, z: f32| v3(x, TOP + y, z);
    for (x, z) in [(0.6, 0.2), (-0.15, 0.2)] {
        soft(&mut k, tex::FLAT, Xf::at(at(x, 0.018, z)), v3(0.1, 0.016, 0.1), 0.012, BLACK);
        k.tube(tex::FLAT, &[(at(x, 0.034, z), 0.08), (at(x, 0.038, z), 0.078), (at(x, 0.0385, z), 0.0)], 24, [58, 56, 55, 150], false);
    }
    let o = at(0.6, 0.038, 0.2);
    let ring = |y: f32, r: f32| (o + UP * y, r);
    let mut kettle = Mesh::default();
    kettle.tube(tex::FLAT, &[ring(0.0, 0.0), ring(0.0, 0.08), ring(0.008, 0.092), ring(0.05, 0.1), ring(0.1, 0.088), ring(0.128, 0.06), ring(0.134, 0.06)], 32, STEEL, false);
    kettle.tube(tex::FLAT, &[(o + v3(-0.08, 0.04, 0.0), 0.022), (o + v3(-0.125, 0.07, 0.0), 0.015), (o + v3(-0.16, 0.118, 0.0), 0.01)], 12, STEEL, true);
    kettle.tube(tex::FLAT, &[(o + v3(0.08, 0.09, 0.0), 0.007), (o + v3(0.14, 0.1, 0.0), 0.009), (o + v3(0.16, 0.08, 0.0), 0.012), (o + v3(0.155, 0.03, 0.0), 0.012)], 10, BLACK, true);
    k.append(&smooth_normals(&kettle, 0.75), Xf::ID, None);
    // Tray of clean glasses upside down, sugar and coffee tins.
    let tray = at(0.02, 0.0, 0.12);
    k.tube(
        tex::FLAT,
        &[
            (tray + v3(-0.42, 0.004, 0.02), 0.0),
            (tray + v3(-0.42, 0.004, 0.02), 0.13),
            (tray + v3(-0.42, 0.016, 0.02), 0.138),
            (tray + v3(-0.42, 0.017, 0.02), 0.135),
            (tray + v3(-0.42, 0.007, 0.02), 0.128),
            (tray + v3(-0.42, 0.007, 0.02), 0.0),
        ],
        36,
        STEEL,
        false,
    );
    let glass = tea_glass(0.0);
    for i in 0..5 {
        let (s, c) = (i as f32 / 5.0 * TAU + 0.3).sin_cos();
        let p = tray + v3(-0.42 + c * 0.075, 0.007 + 0.091 - FOOT[0], 0.02 + s * 0.075);
        k.append(&glass, Xf { t: p, ..Xf::axis(v3(1.0, 0.0, 0.0), PI) }, None);
    }
    for (x, h, r, c) in [(0.18f32, 0.075f32, 0.045f32, [198, 60, 46, 170]), (0.29, 0.1, 0.04, [54, 84, 74, 170]), (0.38, 0.06, 0.035, CHINA)] {
        let p = at(x, 0.0, 0.1);
        k.tube(
            tex::FLAT,
            &[(p, r), (p + UP * h, r), (p + UP * h, r + 0.003), (p + UP * (h + 0.014), r + 0.003), (p + UP * (h + 0.015), 0.008), (p + UP * (h + 0.026), 0.009), (p + UP * (h + 0.028), 0.0)],
            22,
            c,
            false,
        );
    }
    m.append(&k, f, None);
}

fn slot(d: Drink) -> usize {
    d as usize
}
/// Where things are, seen from someone standing at the counter: the pot on its hob, and over the cup.
fn rest(d: Drink) -> V3 {
    match d {
        Drink::Tea => v3(0.3, TOP + 0.038 + 0.134 + 0.06, -0.55),
        Drink::Coffee => v3(0.3, TOP + 0.038 + 0.04, -0.55),
    }
}
const GLASS: V3 = v3(-0.06, TOP, -0.42);
fn over(d: Drink) -> V3 {
    match d {
        Drink::Tea => v3(0.08, TOP + 0.2, -0.42),
        Drink::Coffee => v3(-0.005, TOP + 0.14, -0.42),
    }
}
/// Handle and lip in the pot's own frame.
fn ends(d: Drink) -> [V3; 2] {
    match d {
        Drink::Tea => [v3(0.132, 0.01, 0.0), v3(-0.14, 0.05, 0.0)],
        Drink::Coffee => [v3(0.14, 0.066, 0.0), v3(-0.05, 0.044, 0.0)],
    }
}
/// Length of the pouring, and when the stream starts and stops.
const POUR: f32 = 5.2;
const RUN: [f32; 2] = [1.5, 3.4];
/// Pot in the frame of the person pouring at time `t`.
fn pot_at(d: Drink, t: f32) -> Xf {
    let lift = smooth(0.55, 1.25, t) * (1.0 - smooth(3.6, 4.2, t));
    let tip = smooth(1.2, 1.7, t) * (1.0 - smooth(3.2, 3.6, t)) * if d == Drink::Tea { 0.62 } else { 0.95 };
    let p = rest(d).lerp(over(d), lift) + UP * (0.09 * (lift * PI).sin());
    Xf { t: p, ..Xf::axis(v3(0.0, 0.0, 1.0), tip) }
}

impl Brew {
    pub fn new() -> Self {
        let up = |m: Mesh| Rc::new(m.upload());
        let set = |f: fn(f32) -> Mesh| (0..=SIPS).map(|i| up(f(i as f32 / SIPS as f32))).collect::<Vec<_>>();
        Self {
            pots: [Pot::default(); 2],
            cup: None,
            pour: None,
            sip: 0.0,
            chair: None,
            from: None,
            down: None,
            left: Vec::new(),
            meshes: [set(tea_glass), set(coffee_cup)],
            saucer: up(saucer()),
            pot: [up(teapot()), up(cezve())],
        }
    }
    /// The player cannot walk: pouring or sitting.
    pub fn still(&self) -> bool {
        self.pour.is_some() || self.chair.is_some()
    }
    pub fn holding(&self) -> bool {
        self.cup.is_some() || self.pour.is_some()
    }
    pub fn heating(&self) -> bool {
        self.pots.iter().any(|p| p.heat > 0.0)
    }
    /// Puts a full cup in the hand, as a café does.
    pub fn serve(&mut self, drink: Drink) {
        self.cup = Some(Cup { drink, left: SIPS, warm: 1.0 });
        (self.sip, self.from, self.down) = (0.0, None, None);
    }
    /// Clears hands and tables when a room is left behind.
    pub fn clear(&mut self) {
        (self.cup, self.pour, self.chair, self.from, self.down, self.sip) = (None, None, None, None, None, 0.0);
        self.left.clear();
        for p in &mut self.pots {
            p.heat = 0.0;
        }
    }
}
fn drink_of(f: Fit) -> Drink {
    if f == Fit::Coffee { Drink::Coffee } else { Drink::Tea }
}

impl Game {
    fn counter(&self) -> Option<Xf> {
        let r = self.room.as_ref()?;
        let f = r.fixtures.iter().find(|f| f.kind == Fit::Tea)?;
        // The fixture marks the teapot; the counter's own frame starts at the wall below it.
        let at = r.frame.then(Xf::yaw(f.yaw + PI, f.pos));
        Some(Xf { t: at.point(v3(-0.6, -f.pos.y, -0.2)), ..at })
    }
    /// Where someone stands to pour, facing the wall.
    fn stand(&self, d: Drink) -> Option<Xf> {
        let c = self.counter()?;
        let x = [0.3, -0.45].at(slot(d));
        Some(Xf { t: c.point(v3(x, 0.0, 0.75)), ..c })
    }
    pub fn brew_label(&self, f: Fit) -> Option<String> {
        if f == Fit::Seat {
            return Some(tr("Otur", "Sit down").into());
        }
        let d = drink_of(f);
        let p = self.brew.pots.at(slot(d));
        let tea = d == Drink::Tea;
        if self.brew.cup.is_some() {
            return Some(tr("Bardağı bırak", "Put the cup down").into());
        }
        let fresh = p.cups > 0 && self.hours() - p.ready < WARM;
        Some(if p.heat > 0.0 {
            let k = (1.0 - p.heat / HEAT.at(slot(d))) * 100.0;
            format!("{} %{k:.0}", if tea { tr("Çay demleniyor", "Tea is brewing") } else { tr("Kahve pişiyor", "Coffee is on") })
        } else if fresh {
            if tea { tr("Çay doldur", "Pour some tea") } else { tr("Kahve doldur", "Pour some coffee") }.into()
        } else {
            if tea { tr("Çay demle", "Brew tea") } else { tr("Kahve pişir", "Make coffee") }.into()
        })
    }
    pub fn use_brew(&mut self, f: Fit, at: V3, yaw: f32) {
        if f == Fit::Seat {
            let from = self.me.pos;
            self.brew.chair = Some(Chair { at: at.xz().at(from.y), yaw, from, up: false });
            return;
        }
        let d = drink_of(f);
        if let Some(c) = self.brew.cup {
            if let Some(s) = self.stand(c.drink) {
                self.brew.down = Some(s.point(GLASS));
            }
            return;
        }
        let now = self.hours();
        let Some(p) = self.brew.pots.get_mut(slot(d)) else { return };
        if p.heat > 0.0 {
            return;
        }
        if p.cups > 0 && now - p.ready < WARM {
            p.cups -= 1;
            self.brew.pour = Some((d, 0.0));
            self.brew.left.retain(|l| l.0 != d);
        } else {
            *p = Pot { heat: HEAT.at(slot(d)), ready: 0.0, cups: 0 };
            audio::play(Snd::Switch, at, 0.7);
        }
    }
    /// Input while pouring or sitting.
    pub fn at_table(&mut self, input: &Input, set: &Settings, dt: f32) {
        self.me.vel = V3::default();
        self.me.anim.step(V2::default(), dt);
        let look = self.me.look;
        if let Some((d, t)) = self.brew.pour {
            let Some(s) = self.stand(d) else {
                self.brew.pour = None;
                return;
            };
            self.me.pos = self.me.pos.lerp(s.t, 1.0 - (-7.0 * dt).exp());
            self.me.yaw = wrap_angle(self.me.yaw + wrap_angle(yaw_of(-s.z) - self.me.yaw) * (1.0 - (-8.0 * dt).exp()));
            self.pouring(d, t, s, dt);
        }
        if let Some(mut c) = self.brew.chair {
            let a = &mut self.me.anim;
            let near = (self.me.pos.xz() - c.at.xz()).len() < 0.12;
            let ready = wrap_angle(c.yaw - self.me.yaw).abs() < 0.3;
            a.sit = approach(a.sit, f32::from(!c.up && ready), dt * 1.5);
            a.lounge = 1.0;
            let k = smooth(0.0, 1.0, a.sit);
            if a.sit < 0.9 && !c.up {
                // The view turns round together with whoever sits down.
                self.me.look.x = wrap_angle(self.me.look.x + wrap_angle(c.yaw - self.me.look.x) * (1.0 - (-4.0 * dt).exp()));
            }
            let floor = c.from.y;
            let goal = if c.up && a.sit < 0.4 { c.from } else { c.at };
            let p = self.me.pos.xz().at(floor).lerp(goal, 1.0 - (-6.0 * dt).exp());
            self.me.pos = p + UP * (SEAT * k);
            self.me.yaw = wrap_angle(self.me.yaw + wrap_angle(c.yaw - self.me.yaw) * (1.0 - (-6.0 * dt).exp()));
            let free = self.brew.sip <= 0.0 && self.brew.down.is_none();
            let stand = input.pressed(set, Act::Enter) || input.pressed(set, Act::Jump) || input.walk(set).len() > 0.6 && a.sit > 0.99;
            let [take, leave] = [Act::Use, Act::Enter].map(|k| config::key_name(set.key(k)));
            let up = tr("Kalk", "Stand up");
            self.prompt = Some(match self.brew.cup {
                Some(q) if q.left > 0 => format!("{take}  {}      {leave}  {up}", tr("Yudum al", "Take a sip")),
                Some(_) => format!("{take}  {}      {leave}  {up}", tr("Bardağı bırak", "Put the cup down")),
                None => format!("{leave}  {up}"),
            });
            if a.sit > 0.95 && near && free {
                if stand {
                    c.up = true;
                } else if input.pressed(set, Act::Use) || input.pressed(set, Act::Fire) {
                    match self.brew.cup {
                        Some(q) if q.left > 0 => self.brew.sip = 0.001,
                        Some(_) => self.brew.down = Some(self.side_table(c.at, c.yaw)),
                        None => c.up = true,
                    }
                }
            }
            self.brew.chair = Some(c);
            if c.up && self.me.anim.sit <= 0.0 && (self.me.pos - c.from).xz().len() < 0.1 {
                self.brew.chair = None;
                self.me.anim.lounge = 0.0;
                self.me.pos.y = floor;
            }
        }
        let a = &mut self.me.anim;
        a.hold = crate::people::Hold::None;
        a.aim = 0.0;
        a.pitch = look.y;
        a.look = wrap_angle(look.x - self.me.yaw).clamp(-0.9, 0.9);
    }
    /// The nearest low table's top beside a chair.
    fn side_table(&self, at: V3, yaw: f32) -> V3 {
        let near = self.room.as_ref().and_then(|r| r.tables.iter().map(|t| r.frame.point(*t)).min_by(|a, b| (*a - at).len2().total_cmp(&(*b - at).len2())));
        let t = near.filter(|t| (*t - at).xz().len() < 2.2).unwrap_or(at + heading(yaw) * 0.6);
        t + (at - t).xz().norm().at(0.0) * 0.12 + v3(0.05, 0.0, 0.0) * self.brew.left.len() as f32
    }
    fn pouring(&mut self, d: Drink, t: f32, s: Xf, dt: f32) {
        let next = t + dt;
        let passed = |x: f32| t < x && next >= x;
        if passed(RUN[0]) {
            audio::play(Snd::Pour, s.point(GLASS), 0.8);
        }
        if passed(3.95) {
            audio::vary(Snd::Metal, s.point(rest(d)), 0.12, 1.7);
        }
        if (RUN[0]..RUN[1]).contains(&t) {
            // The stream is a chain of drops too close to tell apart.
            let lip = s.then(pot_at(d, t)).point(ends(d)[1]);
            let to = s.point(GLASS) + UP * 0.03;
            let col = if d == Drink::Tea { [0.5, 0.13, 0.04, 0.95] } else { [0.16, 0.09, 0.06, 0.95] };
            for i in 0..9 {
                let k = i as f32 / 8.0;
                let p = lip.lerp(to, k) - s.x * (0.012 * (1.0 - (1.0 - k).powi(3)));
                self.spark(p, V3::default(), 0.0042, 0.0, 0.02, col, false, 0.0);
            }
        }
        let a = &mut self.me.anim;
        a.pour = smooth(0.0, 0.5, t) * (1.0 - smooth(4.2, 4.6, t));
        a.reach = pot_at(d, t).point(ends(d)[0]);
        if t >= 4.3 && self.brew.cup.is_none() {
            self.brew.cup = Some(Cup { drink: d, left: SIPS, warm: 1.0 });
            self.brew.from = Some(s.point(GLASS));
        }
        self.brew.pour = (next < POUR).then_some((d, next));
        if self.brew.pour.is_none() {
            self.me.anim.pour = 0.0;
        }
    }
    /// Heat, steam, sipping and putting down; runs every frame.
    pub fn run_brew(&mut self, input: &Input, set: &Settings, dt: f32) {
        let now = self.hours();
        let counter = self.counter();
        for (i, d) in [Drink::Tea, Drink::Coffee].into_iter().enumerate() {
            let Some(p) = self.brew.pots.get_mut(i) else { continue };
            if p.heat > 0.0 {
                p.heat -= dt;
                if p.heat <= 0.0 {
                    *p = Pot { heat: 0.0, ready: now, cups: CUPS.at(i) };
                    if let Some(s) = self.stand(d) {
                        audio::vary(Snd::Bubble, s.point(rest(d)), 0.5, 0.8);
                    }
                }
            }
            let p = self.brew.pots.at(i);
            let boil = if p.heat > 0.0 { 1.0 - p.heat / HEAT.at(i) } else { 0.35 * f32::from(p.cups > 0 && now - p.ready < WARM) };
            if counter.is_some()
                && let Some(s) = self.stand(d)
                && self.rng.chance(boil * boil * dt * 26.0)
            {
                let v = v3(self.rng.range(-0.03, 0.03), 0.22, self.rng.range(-0.03, 0.03));
                self.spark(s.point(rest(d) + v3(-0.1, 0.05, 0.0)), v, 0.018, 0.06, 1.3, [0.95, 0.96, 0.98, 0.1], false, 0.0);
            }
        }
        if self.room.is_none() && self.brew.chair.is_some() {
            self.brew.clear();
        }
        let Some(cup) = self.brew.cup else {
            self.me.anim.cup = approach(self.me.anim.cup, 0.0, dt * 3.0);
            self.me.anim.sip = 0.0;
            return;
        };
        let hurry = self.riding.is_some() || self.me.swim || self.me.hp <= 0.0;
        if hurry {
            self.brew.clear();
            return;
        }
        if self.brew.chair.is_none() && self.brew.pour.is_none() && self.brew.sip <= 0.0 && self.brew.down.is_none() && self.after.is_none() {
            if cup.left > 0 && self.prompt.is_none() {
                self.prompt = Some(format!("{}  {}", config::key_name(set.key(Act::Fire)), tr("Yudum al", "Take a sip")));
            }
            if cup.left > 0 && input.pressed(set, Act::Fire) {
                self.brew.sip = 0.001;
            }
        }
        let putting = self.brew.down.is_some();
        self.me.anim.cup = approach(self.me.anim.cup, f32::from(!putting), dt * 1.7);
        if putting && self.me.anim.cup <= 0.0 {
            if let Some(p) = self.brew.down.take() {
                self.brew.left.push((cup.drink, p));
                audio::play(Snd::Clink, p, 0.6);
            }
            self.brew.cup = None;
            return;
        }
        if self.me.anim.cup >= 1.0 {
            self.brew.from = None;
        }
        let t = self.brew.sip;
        let mut c = cup;
        c.warm = (c.warm - dt / 150.0).max(0.0);
        if t > 0.0 {
            let next = t + dt;
            if t < 0.72 && next >= 0.72 {
                audio::play(Snd::Sip, self.me.pos + UP * 1.5, 0.45);
            }
            if t < 1.15 && next >= 1.15 {
                c.left = c.left.saturating_sub(1);
                self.me.hp = (self.me.hp + 1.0 + 2.0 * c.warm).min(100.0);
                self.me.breath = 1.0;
            }
            self.brew.sip = if next > 2.3 { 0.0 } else { next };
        }
        self.me.anim.sip = smooth(0.0, 0.75, t) * (1.0 - smooth(1.45, 2.25, t));
        self.brew.cup = Some(c);
        if c.left > 0
            && self.rng.chance(c.warm * dt * 9.0)
            && let Some(at) = self.cup_at()
        {
            let v = v3(self.rng.range(-0.015, 0.015), 0.09, self.rng.range(-0.015, 0.015));
            self.spark(at.t + UP * 0.05, v, 0.008, 0.028, 1.1, [0.95, 0.96, 0.98, 0.11 * c.warm], false, 0.0);
        }
    }
    /// The cup in the world: in the hand, or on its way there.
    fn cup_at(&self) -> Option<Xf> {
        let c = self.brew.cup?;
        let b = self.my_body()?;
        let xf = Xf::yaw(self.me.yaw, self.me.pos);
        let held = xf.then(b.pose(&self.my_anim()).cup);
        let foot = UP * FOOT.at(slot(c.drink));
        Some(match self.brew.from.or(self.brew.down) {
            Some(p) => Xf { t: (p + foot).lerp(held.t, smooth(0.35, 1.0, self.me.anim.cup)), ..held },
            None => held,
        })
    }
    pub fn draw_brew(&self, s: &mut Scene) {
        let mut push = |mesh: &Shared, xf: Xf| s.objects.push(Object { mesh: mesh.clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        let cup = |d: Drink, left: usize| self.brew.meshes.get(slot(d)).and_then(|m| m.get(left));
        for d in [Drink::Tea, Drink::Coffee] {
            let Some(f) = self.stand(d) else { continue };
            let t = self.brew.pour.filter(|p| p.0 == d).map(|p| p.1);
            if let Some(m) = self.brew.pot.get(slot(d)) {
                push(m, f.then(pot_at(d, t.unwrap_or(0.0))));
            }
            if let Some(t) = t.filter(|_| self.brew.cup.is_none()) {
                let k = ((t - RUN[0]) / (RUN[1] - RUN[0])).clamp(0.0, 1.0);
                let at = f.point(GLASS);
                push(&self.brew.saucer, Xf { t: at, ..f });
                if let Some(m) = cup(d, (k * SIPS as f32).round() as usize) {
                    push(m, Xf { t: at + UP * (FOOT.at(slot(d)) + 0.003), ..f });
                }
            }
        }
        for (d, p) in &self.brew.left {
            push(&self.brew.saucer, Xf::at(*p));
            if let Some(m) = cup(*d, 0) {
                push(m, Xf::at(*p + UP * (FOOT.at(slot(*d)) + 0.003)));
            }
        }
        if let (Some(c), Some(at)) = (self.brew.cup, self.cup_at())
            && let Some(m) = cup(c.drink, c.left)
        {
            push(m, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stream_falls_into_the_glass() {
        for d in [Drink::Tea, Drink::Coffee] {
            let lip = pot_at(d, 2.4).point(ends(d)[1]);
            assert!((lip.xz() - GLASS.xz()).len() < 0.035, "{d:?} {lip:?}");
            assert!(lip.y > TOP + 0.09, "{d:?} {lip:?}");
            assert!((pot_at(d, 0.0).t - pot_at(d, POUR).t).len() < 0.001);
        }
    }
}
