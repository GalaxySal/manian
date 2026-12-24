//! Things that hold on to the ring of the best phone, and the charger carried from home to a socket elsewhere.
use crate::cars::BIKE;
use crate::game::Game;
use crate::interior::{Fit, soft};
use crate::math::*;
use crate::mesh::{Mesh, Shared, rgb};
use crate::render::Object;
use crate::tex;
use crate::ui::tr;
use crate::wear::sign;
use std::collections::BTreeMap;
use std::rc::Rc;

pub const STAND: usize = 0;
pub const HOLDER: usize = 1;
pub const WALLET: usize = 2;
/// Name, what it does, price.
pub const CLIPS: [([&str; 2], [&str; 2], i64); 3] = [
    (
        ["Mıknatıslı masa standı", "Magnetic desk stand"],
        ["Lodos 10 Zirve'yi yan tutar, doldurur; saati ve havayı gösterir", "Holds a Lodos 10 Zirve sideways and charges it; shows the time and the weather"],
        140,
    ),
    (["Mıknatıslı araç tutacağı", "Magnetic car holder"], ["Lodos 10 Zirve'yi gösterge üstünde doldurur, yolu gösterir", "Charges a Lodos 10 Zirve on the dashboard and shows the way"], 75),
    (["Mıknatıslı cüzdan", "Magnetic wallet"], ["Telefonun arkasında durur; içindeki kartla otobüs beşte bir ucuz", "Sits on the back of the phone; its card takes a fifth off bus fares"], 35),
];
const BLACK: [u8; 4] = [20, 22, 26, 110];
const LIT: [u8; 4] = [236, 240, 238, 60];
const TEAL: [u8; 4] = [96, 206, 186, 60];

/// What is on the glass of a phone standing sideways, rebuilt only when it changes.
#[derive(Default)]
struct Face {
    says: String,
    mesh: Option<Shared>,
}
pub struct Clips {
    pub owned: [bool; CLIPS.len()],
    /// The charger from the desk is in his bag.
    pub bag: bool,
    /// Seconds the hand stays on a lead, and where that is.
    pub grip: (f32, V3),
    face: Face,
    kit: [Shared; 5],
}
const HEAD: usize = 3;
const BANK: usize = 4;
impl Clips {
    pub fn new() -> Self {
        Self { owned: [false; CLIPS.len()], bag: false, grip: (0.0, V3::default()), face: Face::default(), kit: [stand(), holder(), wallet(), head(), bank()].map(|m| Rc::new(m.upload())) }
    }
}
/// Middle and lie of the plate on the stand and in the car.
fn plate(up: f32, lean: f32) -> Xf {
    Xf { t: v3(0.0, up, 0.0), ..Xf::axis(v3(1.0, 0.0, 0.0), -lean) }
}
fn grip_plate(m: &mut Mesh, f: Xf) {
    let o = |z: f32| f.point(v3(0.0, 0.0, z));
    m.tube(tex::FLAT, &[(o(-0.007), 0.0), (o(-0.007), 0.024), (o(-0.004), 0.0285), (o(0.0), 0.0285), (o(0.0004), 0.027)], 32, rgb(0.72, 0.7, 0.66, 0.85), false);
    m.tube(tex::FLAT, &[(o(0.0004), 0.027), (o(0.0008), 0.0262), (o(0.0008), 0.0)], 32, [40, 42, 46, 60], false);
}
/// A weighted foot, a bent stem and the plate.
pub fn stand() -> Mesh {
    let mut m = Mesh::default();
    let o = |y: f32| v3(0.0, y, -0.02);
    m.tube(tex::FLAT, &[(o(0.0), 0.0), (o(0.0), 0.044), (o(0.006), 0.045), (o(0.008), 0.043), (o(0.0085), 0.0)], 36, rgb(0.72, 0.7, 0.66, 0.85), false);
    m.tube(tex::FLAT, &[(v3(0.0, 0.006, -0.04), 0.0055), (v3(0.0, 0.06, -0.042), 0.0052), (v3(0.0, 0.082, -0.032), 0.005), (v3(0.0, 0.085, -0.006), 0.005)], 14, rgb(0.6, 0.58, 0.55, 0.85), true);
    grip_plate(&mut m, plate(0.085, 0.24));
    m
}
/// The same plate on a short arm, with a pad stuck to the dashboard.
pub fn holder() -> Mesh {
    let mut m = Mesh::default();
    soft(&mut m, tex::FLAT, Xf::at(v3(0.0, 0.004, -0.02)), v3(0.026, 0.004, 0.026), 0.003, BLACK);
    m.tube(tex::FLAT, &[(v3(0.0, 0.006, -0.022), 0.009), (v3(0.0, 0.03, -0.026), 0.0062), (v3(0.0, 0.052, -0.016), 0.0062), (v3(0.0, 0.056, -0.006), 0.008)], 12, BLACK, true);
    grip_plate(&mut m, plate(0.056, 0.1));
    m
}
/// Lies in the frame of a phone, against its back.
pub fn wallet() -> Mesh {
    let mut m = Mesh::default();
    let hide = [112, 66, 40, 40];
    let at = |x: f32, y: f32, z: f32| Xf::at(v3(x, y, z));
    soft(&mut m, tex::FABRIC, at(0.0, -0.02, -0.0068), v3(0.032, 0.046, 0.0028), 0.0024, hide);
    // Two cards look out of the top.
    m.boxed(tex::FLAT, at(0.0, 0.0245, -0.0062), v3(0.027, 0.006, 0.0005), 1.0, [30, 120, 134, 160]);
    m.boxed(tex::FLAT, at(0.001, 0.0225, -0.0078), v3(0.027, 0.005, 0.0005), 1.0, [212, 150, 66, 160]);
    for s in [-1.0, 1.0] {
        m.boxed(tex::FLAT, at(s * 0.0292, -0.022, -0.0097), v3(0.0004, 0.038, 0.0002), 1.0, [196, 156, 116, 30]);
    }
    m
}
fn bank() -> Mesh {
    let mut m = Mesh::default();
    soft(&mut m, tex::FLAT, Xf::at(v3(0.0, -0.014, -0.0096)), v3(0.033, 0.05, 0.0056), 0.0045, [44, 48, 54, 120]);
    for k in 0..4 {
        m.boxed(tex::FLAT, Xf::at(v3(-0.009 + k as f32 * 0.006, -0.055, -0.0153)), v3(0.0014, 0.0014, 0.0002), 1.0, [130, 236, 190, 254]);
    }
    m
}
/// The block with the pins; the lead leaves from under it.
fn head() -> Mesh {
    let mut m = Mesh::default();
    soft(&mut m, tex::FLAT, Xf::at(UP * 0.02), v3(0.02, 0.021, 0.017), 0.005, [240, 240, 238, 190]);
    m
}
/// The way a phone lies in its mesh, undone.
fn unheld() -> Xf {
    Xf::at(v3(0.0, -0.045, 0.035)).then(Xf::axis(v3(1.0, 0.0, 0.0), -0.9))
}
/// Capitals as the sign letters know them.
fn capitals(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'i' if tr("a", "b") == "a" => vec!['İ'],
            _ => c.to_uppercase().collect(),
        })
        .collect()
}
/// Which way at the next corner, and how far it is. -1 left, 1 right, 0 straight to the end.
pub fn next_turn(path: &[V2], at: V2) -> Option<(i32, f32)> {
    let near = |a: V2, b: V2| {
        let d = b - a;
        let t = ((at - a).dot(d) / d.dot(d).max(1e-4)).clamp(0.0, 1.0);
        a + d * t
    };
    let (k, from) = path.windows(2).enumerate().map(|(i, w)| (i, near(w.at(0), w.at(1)))).min_by(|a, b| (a.1 - at).len().total_cmp(&(b.1 - at).len()))?;
    let rest: Vec<V2> = [from].into_iter().chain(path.iter().skip(k + 1).copied()).collect();
    let mut gone = 0.0;
    for w in rest.windows(3) {
        let (a, b) = (w.at(1) - w.at(0), w.at(2) - w.at(1));
        gone += a.len();
        if a.len() < 1.0 {
            continue;
        }
        let bend = a.norm().perp().dot(b.norm());
        if bend.abs() > 0.5 || a.dot(b) < 0.0 {
            return Some((if bend > 0.0 { 1 } else { -1 }, gone));
        }
    }
    Some((0, rest.windows(2).map(|w| (w.at(1) - w.at(0)).len()).sum()))
}
/// Arrow on the glass, 1 high.
fn arrow(m: &mut Mesh, at: V2, h: f32, way: i32) {
    let p = |x: f32, y: f32| v3(at.x + x * h * if way < 0 { -1.0 } else { 1.0 }, at.y + y * h, 0.0);
    let line: &[(f32, f32)] = if way == 0 { &[(0.0, -0.5), (0.0, 0.5)] } else { &[(-0.18, -0.5), (-0.18, 0.05), (-0.06, 0.2), (0.4, 0.2)] };
    let path: Vec<(V3, f32)> = line.iter().map(|(x, y)| (p(*x, *y), h * 0.065)).collect();
    m.tube(tex::FLAT, &path, 6, TEAL, true);
    let barbs = if way == 0 { [(-0.26, 0.2), (0.0, 0.5), (0.26, 0.2)] } else { [(0.16, 0.44), (0.42, 0.2), (0.16, -0.04)] };
    let path: Vec<(V3, f32)> = barbs.iter().map(|(x, y)| (p(*x, *y), h * 0.065)).collect();
    m.tube(tex::FLAT, &path, 6, TEAL, true);
}

impl Game {
    /// Whether something with a magnet can hold his phone: the ring is bare, or the cover has one of its own.
    pub fn ringed(&self) -> bool {
        self.phone_spec().disc.is_some() && self.pocket.case.checked_sub(1).is_none_or(crate::gadgets::magnetic)
    }
    pub fn desk_charger(&self, i: usize) -> bool {
        self.own_room() && self.room.as_ref().and_then(|r| r.fixtures.get(i)).is_some_and(|f| f.kind == Fit::Charger && f.pos.y > 0.65)
    }
    /// The stand is on the desk, the disc by the bed.
    pub fn plate_at(&self, i: usize) -> bool {
        self.ringed() && self.own_room() && !(self.desk_charger(i) && self.clips.bag) && (self.mains.disc || self.stands(i))
    }
    pub fn stands(&self, i: usize) -> bool {
        self.clips.owned[STAND] && self.desk_charger(i)
    }
    /// The phone rides on the dashboard.
    pub fn docked(&self) -> bool {
        self.clips.owned[HOLDER]
            && self.ringed()
            && !self.cell.on
            && !self.bus.aboard
            && self.riding_car().is_some_and(|c| c.car.kind != BIKE && self.models.get(c.car.kind).is_some_and(|m| !m.spec.two()))
    }
    /// The card in the wallet takes a fifth off.
    pub fn ticket(&self, full: i64) -> i64 {
        if self.clips.owned[WALLET] && self.ringed() { full * 4 / 5 } else { full }
    }
    pub fn take_clip(&mut self, k: usize) {
        put(&mut self.clips.owned, k, true);
    }
    /// The desk's charger goes into the bag or back into its socket.
    pub fn pack_charger(&mut self, at: V3) {
        self.clips.bag = !self.clips.bag;
        self.reach_lead(at);
        crate::audio::play(crate::audio::Snd::Click, at, 0.6);
        self.note(if self.clips.bag {
            tr("Şarj aleti çantanda. Kıraathanede ve bürolarda priz var.", "The charger is in your bag. Coffee houses and offices have sockets.")
        } else {
            tr("Şarj aleti yerinde.", "The charger is back in its place.")
        });
    }
    /// The hand goes to a lead for a moment.
    pub fn reach_lead(&mut self, at: V3) {
        self.clips.grip = (0.75, at);
    }
    /// How firmly the hand should hold on now; turns him to it.
    pub fn grips(&mut self, dt: f32) -> f32 {
        let (left, at) = self.clips.grip;
        if left <= 0.0 {
            return 0.0;
        }
        self.clips.grip.0 = left - dt;
        let to = (at - self.me.pos).xz();
        if to.len() > 1.5 {
            return 0.0;
        }
        self.me.yaw = wrap_angle(self.me.yaw + wrap_angle(yaw_of(to.at(0.0)) - self.me.yaw) * (1.0 - (-9.0 * dt).exp()));
        self.me.anim.reach = Xf::yaw(self.me.yaw, self.me.pos).inv_point(at);
        1.0
    }
    /// Writes the glass of a phone on the stand or in the car.
    pub fn run_clips(&mut self) {
        let stood = !self.cell.on && self.mains.on_disc && self.cell.plug.is_some_and(|i| self.stands(i));
        let docked = self.docked();
        if !(stood || docked) || self.mains.phone.charge <= 0.0 {
            self.clips.face = Face::default();
            return;
        }
        let turn = docked.then(|| next_turn(&self.path, self.me.pos.xz())).flatten();
        let (way, big, small) = match turn {
            Some((w, d)) => {
                let step = if d > 500.0 { 50.0 } else { 10.0 };
                let d = (d / step).round() * step;
                (Some(w), if d >= 1000.0 { format!("{:.1} KM", d / 1000.0).replace('.', tr(",", ".")) } else { format!("{d:.0} M") }, self.stamp())
            }
            None => (None, self.stamp(), format!("{:.0}°  {}", self.temperature(), capitals(crate::tv::sky_name(self.weather.cloud, self.weather.rain)))),
        };
        let says = format!("{way:?} {big} {small}");
        if says == self.clips.face.says {
            return;
        }
        let mut m = Mesh::default();
        // The lit part of the glass, dark behind the writing.
        soft(&mut m, tex::FLAT, Xf::at(v3(0.0, 0.0, -0.0004)), v3(0.0735, 0.0327, 0.0002), 0.0002, [9, 13, 18, 200]);
        let mut write = |s: &str, h: f32, x: f32, y: f32, c: [u8; 4]| m.append(&sign(s, h, c), Xf::at(v3(x, y, 0.0)), None);
        if let Some(w) = way {
            write(&big, 0.017, 0.026, 0.0, LIT);
            write(&small, 0.007, 0.026, -0.02, TEAL);
            arrow(&mut m, v2(-0.04, 0.0), 0.04, w);
        } else {
            write(&big, 0.026, 0.0, 0.0, LIT);
            // Long words still fit between the edges.
            write(&small, (0.12 / (small.chars().count() as f32 * 0.8)).min(0.0085), 0.0, -0.021, TEAL);
        }
        self.clips.face = Face { says, mesh: Some(Rc::new(m.upload())) };
    }
    /// The phone standing sideways against a plate, with what its glass says.
    fn prop_phone(&self, s: &mut Vec<Object>, f: Xf) {
        let Some(m) = self.handset.get(2) else { return };
        let body = Xf { x: f.y, y: f.x * -1.0, z: f.z, t: f.point(v3(-0.008, 0.0, 0.0056)) };
        let mut push = |m: &Shared, xf: Xf, emissive: f32| s.push(Object { mesh: m.clone(), xf, tint: [1.0; 4], shadow: false, emissive });
        push(m, body.then(unheld()), 0.0);
        if let Some(face) = &self.clips.face.mesh {
            push(face, Xf { t: f.point(v3(-0.008, 0.0, 0.0056 + 0.0048)), ..f }, 1.4);
        }
    }
    pub fn draw_clip(&self, out: &mut Vec<Object>, k: usize, xf: Xf) {
        if let Some(m) = self.clips.kit.get(k) {
            out.push(Object { mesh: m.clone(), xf, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
    }
    pub fn draw_head(&self, out: &mut Vec<Object>, at: V3) {
        self.draw_clip(out, HEAD, Xf::at(at));
    }
    pub fn draw_stand(&self, out: &mut Vec<Object>, flat: Xf, phone: bool) {
        // A phone lies with its foot to the wall; the stand looks into the room.
        let flat = flat.then(Xf::yaw(PI, V3::default()));
        self.draw_clip(out, STAND, flat);
        if phone {
            self.prop_phone(out, flat.then(plate(0.085, 0.24)));
        }
    }
    /// Holder on the dashboard of the car he drives.
    pub fn draw_dock(&self, out: &mut Vec<Object>) {
        if !self.clips.owned[HOLDER] || self.bus.aboard {
            return;
        }
        let Some((u, m)) = self.riding_car().and_then(|u| Some((u, self.models.get(u.car.kind)?))) else { return };
        if m.spec.two() || u.car.kind == BIKE {
            return;
        }
        let q = m.spec.seat;
        let f = u.car.xf().then(Xf::yaw(-0.32, v3(q.x + 0.33, m.spec.belt + 0.002, q.z - 0.7)));
        self.draw_clip(out, HOLDER, f);
        if self.docked() {
            self.prop_phone(out, f.then(plate(0.056, 0.1)));
        }
    }
    /// What is on the back of the phone in his hand; `body` is the frame of the phone.
    pub fn draw_back(&self, out: &mut Vec<Object>, body: Xf) {
        if !self.ringed() || self.film.is_some() {
            return;
        }
        if self.pocket.feeding {
            self.draw_clip(out, BANK, body);
        } else if self.clips.owned[WALLET] {
            self.draw_clip(out, WALLET, body);
        }
    }
    pub fn save_clips(&self, m: &mut BTreeMap<String, String>) {
        let [a, b, c] = self.clips.owned.map(u8::from);
        m.insert("clips".into(), format!("{a} {b} {c} {}", u8::from(self.clips.bag)));
    }
    pub fn load_clips(&mut self, m: &BTreeMap<String, String>) {
        (self.clips.owned, self.clips.bag) = Default::default();
        if let [a, b, c, bag] = crate::config::list(m, "clips")[..] {
            (self.clips.owned, self.clips.bag) = ([a > 0.5, b > 0.5, c > 0.5], bag > 0.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_turns_where_the_road_does() {
        // North is -z: from there the right hand is +x.
        let north = [v2(0.0, 0.0), v2(0.0, -100.0), v2(80.0, -100.0)];
        assert_eq!(next_turn(&north, v2(1.0, -40.0)), Some((1, 60.0)));
        let west = [v2(0.0, 0.0), v2(0.0, -100.0), v2(-80.0, -100.0)];
        assert_eq!(next_turn(&west, v2(1.0, -40.0)), Some((-1, 60.0)));
        assert_eq!(next_turn(&[v2(0.0, 0.0), v2(0.0, -50.0), v2(2.0, -100.0)], v2(0.0, 0.0)).map(|t| t.0), Some(0));
        assert_eq!(next_turn(&[], v2(0.0, 0.0)), None);
    }
    #[test]
    fn clips_are_real_shapes() {
        for m in [stand(), holder(), wallet(), head(), bank()] {
            assert!(!m.is_empty());
        }
    }
}
