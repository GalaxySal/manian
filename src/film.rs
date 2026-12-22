//! The prologue: cameras, blocking and captions for every shot named in the story script.
use crate::agents::{Mind, Person, Rider, Role, pace_of, road_node, track};
use crate::audio::{self, Snd};
use crate::cars;
use crate::city::{Building, Use};
use crate::config::{Act, Input, Settings};
use crate::game::{Game, HERO, View};
use crate::hair::Groom;
use crate::math::*;
use crate::people::{Dress, Hold};
use crate::phys::SEA;
use crate::render::Lamp;
use crate::script::{Machine, Reply, Val};
use crate::ui::{Col, Font, INK, MUSTARD, PAPER, Ui, fade, icon, tr};
use crate::world::{CELL, Kind, LANE, M, World, Zone, ci, ni};

const HEAD: f32 = 1.62;
/// Seconds the old phone rings, and when it leaves the picture for Selim's ear.
const RINGS: f32 = 2.3;
const HALIL: u32 = 4090;
const EAR: f32 = 3.0;
/// Who is who: the name in the story, the name on screen and the part played.
const CAST: [(&str, [&str; 2], [&str; 2]); 6] = [
    (HERO, ["Selim Karaca", "Selim Karaca"], ["Rıhtım işçisi", "Dock worker"]),
    ("Halil", ["Halil Usta", "Halil"], ["Vardiya amiri", "Shift foreman"]),
    ("Ozan", ["Ozan Karaca", "Ozan Karaca"], ["Selim'in kardeşi, telefonda", "Selim's brother, on the phone"]),
    ("Polis", ["Polis memuru", "Police officer"], ["Kordelya Emniyeti", "Kordelya Police"]),
    ("Cavit", ["Cavit", "Cavit"], ["Selim'in koğuş arkadaşı", "Selim's cellmate"]),
    ("Taksici", ["Taksici", "Taxi driver"], ["Cezaevi durağı", "Prison taxi rank"]),
];
/// Height of the black bars as a share of the picture.
const BAR: f32 = 0.115;

/// A place seen from its front: `out` points away from the door, `side` to the right of whoever steps out.
#[derive(Clone, Copy, Default)]
struct Stage {
    at: V2,
    out: V2,
}
impl Stage {
    fn mark(&self, side: f32, out: f32) -> V2 {
        self.at + self.out.perp() * side + self.out * out
    }
}

#[derive(Clone, Copy)]
enum Lens {
    /// Glides from one viewpoint to another.
    Glide { eye: [V3; 2], aim: [V3; 2], fov: [f32; 2], secs: f32 },
    /// Cuts between Selim and somebody whose head is at the given point; the second value is how far behind
    /// that person the camera stands.
    Talk(V3, f32),
    /// Keeps pace with the cab; offsets are right, up and back.
    Chase { off: [V3; 2], secs: f32 },
}

struct Fire {
    from: V3,
    to: V3,
    top: f32,
    force: f32,
}

pub struct Film {
    name: String,
    lens: Lens,
    age: f32,
    /// How black the picture is while the next place loads.
    dark: f32,
    ready: bool,
    hidden: bool,
    phone: bool,
    scared: bool,
    walk: Option<(V2, f32)>,
    cast: Vec<u32>,
    fleet: Vec<u32>,
    cab: u32,
    turn: f32,
    fire: Option<Fire>,
    /// A work light over the actors in night shots.
    key: Option<V3>,
    title: Option<([String; 4], f32)>,
    credit: Option<([String; 2], f32)>,
    /// Those who have spoken so far, and the seconds since the last of them was introduced.
    met: Vec<usize>,
    intro: f32,
    /// Whose face was on screen last, so the cut holds until the other one speaks.
    mine: Option<bool>,
    since: f32,
    before: (Groom, View),
    /// Where a new game puts Selim down, and which way he faces.
    start: (V3, V2),
    total: f32,
}
impl Film {
    pub fn hides(&self) -> bool {
        self.hidden
    }
    /// How loud the fire is, 0..1.
    pub fn roar(&self) -> f32 {
        self.fire.as_ref().map_or(0.0, |f| f.force)
    }
    pub fn loading(&self) -> bool {
        !self.ready
    }
    pub fn caption(&mut self, t: [String; 4]) {
        self.title = Some((t, 0.0));
    }
    pub fn credits(&mut self, t: [String; 2]) {
        self.credit = Some((t, 0.0));
    }
}

fn cell(p: V2) -> usize {
    let (i, j) = World::cell_of(p);
    ci(i, j)
}
fn ease(t: f32) -> f32 {
    smooth(0.0, 1.0, t)
}
fn aim_at(eye: V3, aim: V3) -> Xf {
    let d = (aim - eye).norm();
    Xf::from_yp(yaw_of(d), d.y.clamp(-1.0, 1.0).asin(), eye)
}

impl Game {
    /// Starts a new game with the prologue.
    pub fn open_film(&mut self) {
        let Some(m) = self.missions.first() else { return };
        let Some(mut machine) = Machine::new(m.program.clone(), Some("prologue")) else { return };
        machine.share(&m.top);
        self.film = Some(Film {
            name: String::new(),
            lens: Lens::Talk(V3::default(), 0.75),
            age: 0.0,
            dark: 1.0,
            ready: false,
            hidden: true,
            phone: false,
            scared: false,
            walk: None,
            cast: Vec::new(),
            fleet: Vec::new(),
            cab: 0,
            turn: 0.0,
            fire: None,
            key: None,
            title: None,
            credit: None,
            met: Vec::new(),
            intro: 0.0,
            mine: None,
            since: 0.0,
            before: (self.me.groom, self.view),
            start: (self.me.pos, self.me.look),
            total: 0.0,
        });
        self.view = View::Third;
        // Six years younger, and shaved for work.
        self.me.groom.beard = [0.0; 4];
        self.roll_script(machine);
    }

    /// Sets a shot up on the first call and answers once its surroundings are loaded.
    pub fn shot(&mut self, name: &str) -> Reply {
        match &self.film {
            Some(f) if f.name == name && f.ready => return Reply::Done(Val::Nil),
            Some(f) if f.name == name => return Reply::Wait,
            None => return Reply::Done(Val::Nil),
            Some(_) => {}
        }
        let old = self.film_eye().t;
        self.strike();
        if let Some(f) = &mut self.film {
            f.name = name.into();
            (f.age, f.since) = (0.0, 0.0);
            (f.ready, f.hidden, f.phone, f.scared) = (false, false, false, false);
            (f.walk, f.mine, f.key) = (None, None, None);
        }
        self.block(name);
        let far = (self.film_eye().t - old).len() > 160.0;
        if let Some(f) = &mut self.film {
            f.ready = !far;
            f.dark = if far { 1.0 } else { f.dark };
        }
        Reply::Wait
    }
    /// Clears actors and cars of the last shot.
    fn strike(&mut self) {
        let Some(f) = &mut self.film else { return };
        let (cast, fleet) = (std::mem::take(&mut f.cast), std::mem::take(&mut f.fleet));
        f.cab = 0;
        self.people.retain(|p| !cast.contains(&p.id));
        self.cars.retain(|c| !fleet.contains(&c.car.id));
    }

    fn footing(&self, p: V2) -> V3 {
        p.at(self.world.ground(p).0)
    }
    fn actor(&mut self, dress: Dress, seed: u32, at: V2, to: V2, gun: bool) -> V3 {
        let id = self.next_id();
        let pos = self.footing(at);
        let mut p = Person::new(id, dress, seed, pos, self.bodies.len());
        (p.mind, p.script, p.yaw) = (Mind::Act, true, yaw_of((to - at).at(0.0)));
        if gun {
            p.weapon = 1;
            p.anim.hold = Hold::Pistol;
            p.anim.aim = 1.0;
        }
        self.people.push(p);
        if let Some(f) = &mut self.film {
            f.cast.push(id);
        }
        pos + UP * HEAD
    }
    fn prop_car(&mut self, kind: usize, at: V2, yaw: f32, driver: bool) -> usize {
        let i = self.add_car(kind, at.at(0.0), yaw, Role::Script, 9);
        if let Some(u) = self.cars.get_mut(i) {
            u.car.lights = true;
            u.car.siren = kind == cars::POLICE;
            u.rider = driver.then_some(Rider { dress: Dress::Civil, seed: 31 });
            let id = u.car.id;
            if let Some(f) = &mut self.film {
                f.fleet.push(id);
            }
        }
        i
    }
    fn put_me(&mut self, at: V2, to: V2) {
        self.me.pos = self.footing(at);
        self.me.yaw = yaw_of((to - at).at(0.0));
        self.me.look = v2(self.me.yaw, -0.1);
        self.me.vel = V3::default();
        self.focus = self.me.pos;
    }
    /// The warehouse that burns: the biggest hall among those near the water.
    fn quay(&self) -> (Stage, Option<Fire>) {
        let home = self.home_door();
        // Surrounded by the port, so no flats look onto the yard.
        let deep = |p: V2| (0..8).all(|k| self.world.zone.at(cell(p + heading(k as f32 / 8.0 * TAU).xz() * CELL)) == Zone::Port);
        let hall = |b: &Building| b.zone == Zone::Port && b.usage == Use::Hall && b.width() > 13.0;
        let Some(b) = self.search(&|b| hall(b) && deep(b.door_pos().xz()), home).or_else(|| self.search(&hall, home)) else {
            return (Stage { at: home, out: v2(0.0, 1.0) }, None);
        };
        let f = b.frame();
        let mid = f.t + f.x * (b.width() * 0.5);
        let stage = Stage { at: mid.xz(), out: f.z.xz().norm() };
        let from = f.t + f.z * 0.3;
        (stage, Some(Fire { from, to: from + f.x * b.width(), top: b.top() - b.y + b.floor, force: 1.0 }))
    }
    /// Open water closest to a place.
    fn water(&self, p: V2) -> Option<V2> {
        (2..60).find_map(|r| (0..32).map(|k| p + heading(k as f32 / 32.0 * TAU).xz() * (r as f32 * 10.0)).find(|q| self.world.height(*q) < SEA - 1.5))
    }
    fn gate(&self) -> Stage {
        let at = self.world.places.iter().find(|p| p.kind == Kind::Prison).map_or_else(V2::default, |p| self.world.node(ni(p.node.0, p.node.1)));
        Stage { at: at - v2(0.0, CELL * 0.25), out: v2(0.0, 1.0) }
    }
    /// A stretch of country road closest to a point, optionally one with the sea beside it.
    fn stretch(&self, near: V2, coast: bool) -> Option<usize> {
        let by_sea = |p: V2| (0..12).any(|k| self.world.height(p + heading(k as f32 / 12.0 * TAU).xz() * 110.0) < SEA - 0.5);
        let mut list: Vec<(f32, usize)> = (0..M * M).filter(|n| self.world.neighbours(*n).any(|e| e.3 >= 4) && self.world.owner.at(*n) == 0).map(|n| ((self.world.node(n) - near).len(), n)).collect();
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        list.iter().find(|(_, n)| !coast || by_sea(self.world.node(*n))).map(|x| x.1)
    }
    /// Sends the cab down the road that leaves a junction.
    fn send_cab(&mut self, a: usize) -> Option<V3> {
        let (_, b, _, _) = self.world.neighbours(a).max_by_key(|e| e.3).map(|e| (a, e.0, e.1, e.3))?;
        let (t, class) = track(&self.world, a, b, |c| LANE.at(c as usize), 8.0)?;
        let (p, q) = (*t.first()?, *t.get(1)?);
        let i = self.prop_car(cars::TAXI, p, yaw_of((q - p).at(0.0)), true);
        let u = self.cars.get_mut(i)?;
        u.role = Role::Traffic;
        u.path = t.into_iter().skip(1).collect();
        (u.from, u.to, u.limit) = (a, b, pace_of(cars::TAXI, class));
        u.car.vel = u.car.forward() * (u.limit * 0.8);
        u.car.rpm = 2200.0;
        let (id, yaw, pos) = (u.car.id, u.car.yaw, u.car.pos);
        if let Some(f) = &mut self.film {
            (f.cab, f.turn) = (id, yaw);
        }
        self.me.pos = pos;
        self.focus = pos;
        Some(pos)
    }
    fn light(&mut self, p: V2) {
        let at = self.footing(p) + UP * 4.6;
        if let Some(f) = &mut self.film {
            f.key = Some(at);
        }
    }
    fn sky(&mut self, cloud: f32, rain: f32) {
        let w = &mut self.weather;
        (w.cloud, w.rain, w.wet) = (cloud, rain, if rain > 0.0 { 0.85 } else { 0.1 });
        w.next.push_front((cloud, rain));
    }

    /// Puts everybody on their marks and picks the camera.
    fn block(&mut self, name: &str) {
        let mut fire = None;
        let still = |eye: V3, aim: V3, to: V3, secs: f32, fov: f32| Lens::Glide { eye: [eye, to], aim: [aim, aim], fov: [fov, fov * 0.92], secs };
        let lens = match name {
            "quay" => {
                self.sky(1.0, 0.7);
                let (q, _) = self.quay();
                self.put_me(q.mark(0.0, 7.0), q.at);
                let sea = self.water(q.at).unwrap_or(q.mark(0.0, 60.0));
                let d = (sea - q.at).norm();
                let (a, b) = (sea + d * 46.0 + d.perp() * 34.0, sea + d * 26.0 - d.perp() * 12.0);
                Lens::Glide { eye: [a.at(SEA + 9.0), b.at(SEA + 12.0)], aim: [q.at.at(9.0), q.at.at(7.0)], fov: [0.8, 0.72], secs: 8.0 }
            }
            "yard" => {
                let (q, _) = self.quay();
                let (a, b) = (q.mark(-0.8, 6.5), q.mark(0.8, 7.1));
                self.put_me(a, b);
                self.light(q.mark(-1.6, 9.0));
                Lens::Talk(self.actor(Dress::Civil, HALIL, b, a, false), 0.75)
            }
            "walk" => {
                let (q, _) = self.quay();
                let (a, b) = (q.mark(9.0, 6.2), q.mark(-9.0, 5.6));
                self.put_me(a, b);
                self.light(q.mark(-1.0, 8.6));
                if let Some(f) = &mut self.film {
                    f.walk = Some((b, 1.15));
                    f.phone = true;
                }
                let track = |p: V2, k: f32| self.footing(p) + UP * k;
                audio::play(Snd::Ring, track(a, 1.0), 0.9);
                Lens::Glide { eye: [track(q.mark(5.0, 9.4), 1.5), track(q.mark(-12.0, 8.4), 1.6)], aim: [track(a, 1.45), track(q.mark(-5.0, 5.8), 1.5)], fov: [0.62, 0.7], secs: 12.0 }
            }
            "fire" => {
                let (q, blaze) = self.quay();
                fire = blaze;
                let a = q.mark(-2.6, 9.6);
                self.put_me(a, q.at);
                let at = self.footing(q.at) + UP * 2.8;
                audio::play(Snd::Boom, at, 1.0);
                audio::play(Snd::Glass, at, 1.0);
                let eye = self.footing(q.mark(-1.0, 13.6)) + UP * 1.1;
                still(eye, at, eye - q.out.at(0.0) * 0.5, 7.0, 0.86)
            }
            "arrest" => {
                let (q, blaze) = self.quay();
                fire = blaze;
                let (a, b) = (q.mark(-2.6, 8.6), q.mark(-0.4, 11.4));
                self.put_me(a, b);
                let head = self.actor(Dress::Police, 88, b, a, true);
                self.actor(Dress::Police, 91, q.mark(-4.8, 11.8), a, true);
                // Broadside on behind the officer, lights turning.
                let yaw = yaw_of((q.out.perp() * -0.9 - q.out * 0.43).at(0.0));
                self.prop_car(cars::POLICE, q.mark(3.5, 13.0), yaw, false);
                if let Some(f) = &mut self.film {
                    f.scared = true;
                }
                Lens::Talk(head, 0.75)
            }
            "smoke" => {
                let (q, blaze) = self.quay();
                fire = blaze.map(|f| Fire { force: 2.4, ..f });
                self.put_me(q.mark(-3.0, 15.0), q.at);
                let sea = self.water(q.at).unwrap_or(q.mark(0.0, 60.0));
                let d = (sea - q.at).norm();
                let (a, b) = (q.at + d * 70.0 + d.perp() * 46.0, q.at + d * 150.0 + d.perp() * 20.0);
                Lens::Glide { eye: [a.at(30.0), b.at(64.0)], aim: [q.at.at(10.0), q.at.at(20.0)], fov: [0.85, 0.85], secs: 12.0 }
            }
            "prison" => {
                self.me.groom = self.film.as_ref().map_or(self.me.groom, |f| f.before.0);
                self.sky(0.35, 0.0);
                let g = self.gate();
                self.put_me(g.mark(0.0, 2.0), g.at);
                let y = self.world.height(g.at);
                Lens::Glide {
                    eye: [g.mark(-60.0, 120.0).at(y + 46.0), g.mark(-24.0, 62.0).at(y + 17.0)],
                    aim: [g.mark(0.0, -60.0).at(y + 2.0), g.mark(0.0, -20.0).at(y + 4.0)],
                    fov: [0.85, 0.8],
                    secs: 8.0,
                }
            }
            "gate" => {
                let g = self.gate();
                let (a, b) = (g.mark(0.0, 1.6), g.mark(-0.3, -0.9));
                self.put_me(a, b);
                let head = self.actor(Dress::Civil, 5150, b, a, false);
                self.actor(Dress::Gendarme, 14, g.mark(5.2, 0.6), g.mark(5.2, 9.0), false);
                Lens::Talk(head, 0.75)
            }
            "road" => {
                let g = self.gate();
                let a = g.mark(1.5, 3.0);
                self.put_me(a, g.mark(1.5, 12.0));
                if let Some(f) = &mut self.film {
                    f.walk = Some((g.mark(1.5, 8.5), 1.2));
                }
                let eye = self.footing(g.mark(-3.4, 15.0)) + UP * 1.0;
                still(eye, self.footing(g.mark(1.2, 6.0)) + UP * 1.7, eye - g.out.at(0.0) * 1.2, 9.0, 0.8)
            }
            "taxi" => {
                let n = road_node(&self.world, self.gate().mark(0.0, CELL * 0.25));
                let c = self.world.node(n);
                let (d, class) = self.world.neighbours(n).max_by_key(|x| x.3).map_or((v2(1.0, 0.0), 3), |x| ((self.world.node(x.0) - c).norm(), x.3));
                let p = c + d * 12.0 + d.perp() * LANE.at(class as usize);
                let i = self.prop_car(cars::TAXI, p, yaw_of(d.at(0.0)), true);
                let seat = cars::SPECS.get(cars::TAXI).map_or(V3::default(), |s| s.seat);
                let head = self.cars.get(i).map_or(V3::default(), |u| u.car.xf().point(seat + UP * 0.66));
                let me = p + d.perp() * 1.75 + d * 0.25;
                self.put_me(me, p);
                Lens::Talk(head, -1.0)
            }
            "valley" | "coast" => {
                let coast = name == "coast";
                let (a, b) = (self.gate().at, self.home_door());
                let at = self.stretch(a.lerp(b, if coast { 0.75 } else { 0.35 }), coast).and_then(|n| self.send_cab(n));
                if let Some(f) = &mut self.film {
                    f.hidden = true;
                }
                if coast {
                    let sea = at.and_then(|p| self.water(p.xz()).map(|w| w - p.xz())).unwrap_or(v2(1.0, 0.0));
                    let turn = self.film.as_ref().map_or(0.0, |f| f.turn);
                    let s = if sea.dot(v2(turn.cos(), turn.sin())) > 0.0 { -1.0 } else { 1.0 };
                    Lens::Chase { off: [v3(s * 9.0, 2.6, -7.0), v3(s * 12.0, 5.0, 5.0)], secs: 6.0 }
                } else {
                    Lens::Chase { off: [v3(-3.0, 3.0, 11.0), v3(-9.0, 17.0, 30.0)], secs: 7.0 }
                }
            }
            "skyline" => {
                if let Some(f) = &mut self.film {
                    f.hidden = true;
                }
                let home = self.home_door();
                self.put_me(home, home + v2(0.0, 1.0));
                let c = self.world.places.first().map_or(home, |p| self.world.node(ni(p.node.0, p.node.1)));
                let d = (home - c).norm();
                let y = self.world.height(c).max(0.0);
                let (a, b) = (c + d * 330.0 + d.perp() * 90.0, c + d * 250.0 - d.perp() * 60.0);
                Lens::Glide { eye: [a.at(y + 74.0), b.at(y + 52.0)], aim: [c.at(y + 10.0), c.at(y + 14.0)], fov: [0.9, 0.82], secs: 7.0 }
            }
            _ => {
                self.come_home();
                let me = self.me.pos;
                let (f, r) = (heading(self.me.look.x), v3(self.me.look.x.cos(), 0.0, self.me.look.x.sin()));
                Lens::Glide { eye: [me - f * 5.0 + r * 2.0 + UP * 13.0, me - f * 3.3 + r * 0.38 + UP * 1.95], aim: [me + UP * 1.4, me + f * 6.0 + r * 0.38 + UP * 1.0], fov: [0.8, 1.0], secs: 4.0 }
            }
        };
        if let Some(f) = &mut self.film {
            (f.lens, f.fire) = (lens, fire);
        }
    }
    /// Where the story hands over: on foot, close to the family flat.
    fn come_home(&mut self) {
        let Some((pos, look)) = self.film.as_ref().map(|f| f.start) else { return };
        (self.me.pos, self.me.look, self.me.yaw) = (pos, look, look.x);
        self.me.vel = V3::default();
        self.focus = pos;
    }

    /// Keeps the shot running; called last, so nothing else moves the camera.
    pub fn run_film(&mut self, input: &Input, set: &Settings, dt: f32) {
        let Some(mut f) = self.film.take() else { return };
        f.total += dt;
        if self.script.is_none() || f.total > 1.0 && (input.key(0x0D) || input.pressed(set, Act::Jump)) {
            self.film = Some(f);
            return self.close_film();
        }
        if !f.ready {
            f.age += dt;
            f.ready = f.age > 0.4 && self.missing == 0 || f.age > 6.0;
            if f.ready {
                f.age = 0.0;
            }
        } else {
            f.age += dt;
            f.since += dt;
            f.dark = (f.dark - dt * 1.6).max(0.0);
            if let Some(t) = &mut f.title {
                t.1 += dt;
            }
            if let Some(t) = &mut f.credit {
                t.1 += dt;
            }
        }
        self.act(&mut f, dt);
        if let Some(x) = &f.fire {
            self.burn(x, dt);
        }
        f.intro += dt;
        if let Some(l) = &self.line {
            if let Some(k) = CAST.iter().position(|c| c.0 == l.who).filter(|k| !f.met.contains(k)) {
                f.met.push(k);
                f.intro = 0.0;
            }
            let mine = l.who == HERO;
            if f.mine != Some(mine) {
                f.mine = Some(mine);
                f.since = 0.0;
            }
        }
        self.blackout = f.dark;
        self.film = Some(f);
        self.cam = self.film_eye();
        self.fov = self.film_fov();
    }
    /// Moves Selim, and keeps him with the cab while he rides in it.
    fn act(&mut self, f: &mut Film, dt: f32) {
        self.me.hp = 100.0;
        self.prompt = None;
        if let Some(u) = self.cars.iter().find(|c| c.car.id == f.cab) {
            self.me.pos = u.car.pos;
            f.turn += wrap_angle(u.car.yaw - f.turn) * (1.0 - (-3.0 * dt).exp());
            return;
        }
        let here = self.me.pos.xz();
        let mut go = V2::default();
        if f.ready
            && let Some((to, v)) = f.walk
            && (to - here).len() > 0.15
        {
            go = (to - here).norm() * v;
        }
        self.me.pos = self.footing(here + go * dt);
        if go.len() > 0.1 {
            self.me.yaw = yaw_of(go.at(0.0));
        }
        let a = &mut self.me.anim;
        a.phone = if f.phone && f.ready { smooth(EAR - 0.4, EAR + 0.2, f.age) } else { 0.0 };
        a.call = 1.0;
        a.fear = if f.scared { 0.55 } else { 0.0 };
        a.step(v2(0.0, go.len()), dt);
    }
    fn burn(&mut self, x: &Fire, dt: f32) {
        let big = x.force > 1.0;
        let flames = 380.0 * dt * x.force.min(1.4);
        for _ in 0..flames as usize + usize::from(self.rng.chance(flames.fract())) {
            // Doors and windows feed the fire, so it stands in tongues that are hottest at the root.
            let k = (self.rng.below(6) as f32 + 0.5 + self.rng.range(-0.3, 0.3)) / 6.0;
            let (low, root) = (self.rng.chance(0.6), self.rng.chance(0.4));
            let p = x.from.lerp(x.to, k) + UP * if low { 0.2 } else { x.top * 0.92 };
            let v = v3(self.rng.range(-0.3, 0.3), self.rng.range(3.0, 7.0) * if root { 0.5 } else { 1.0 }, self.rng.range(-0.1, 0.5));
            let (size, life) = (self.rng.range(0.55, 1.25) * x.force.sqrt(), self.rng.range(0.35, 0.9));
            let color = if root { [1.0, 0.72, 0.28, 0.6] } else { [1.0, 0.33, 0.05, 0.5] };
            self.spark(p, v, size, -0.7, life, color, true, -2.0);
            if let Some(f) = self.fx.last_mut() {
                f.p.stretch = UP * (size * 1.9);
            }
        }
        let smoke = if big { 16.0 } else { 12.0 } * dt;
        if self.rng.chance(smoke) {
            let p = x.from.lerp(x.to, self.rng.range(0.1, 0.9)) + UP * x.top;
            let v = v3(self.rng.range(0.6, 1.6), self.rng.range(2.6, 4.4), self.rng.range(-0.5, 0.5)) * x.force.sqrt();
            self.spark(p, v, 1.6 * x.force, 1.3 * x.force, if big { 9.0 } else { 5.0 }, if big { [0.2, 0.13, 0.1, 0.55] } else { [0.09, 0.07, 0.06, 0.5] }, false, -0.3);
        }
        if self.rng.chance(9.0 * dt) {
            let p = x.from.lerp(x.to, self.rng.f()) + UP * (x.top * 0.6);
            let v = v3(self.rng.range(-1.5, 1.5), self.rng.range(2.0, 6.0), self.rng.range(-1.5, 1.5));
            self.spark(p, v, 0.05, 0.0, 1.8, [1.0, 0.6, 0.2, 1.0], true, 1.0);
        }
    }
    /// Light the fire throws on the yard.
    pub fn film_lamps(&self, lamps: &mut Vec<Lamp>) {
        let Some(f) = &self.film else { return };
        lamps.extend(f.key.map(|pos| Lamp { pos, color: v3(2.6, 2.1, 1.4), range: 19.0, spot: None }));
        let Some(x) = &f.fire else { return };
        let out = (x.to - x.from).norm().cross(UP);
        for k in 0..2 {
            let flick = 0.8 + 0.2 * (self.age * (11.0 + k as f32 * 3.7)).sin() * (self.age * 7.3).cos();
            let pos = x.from.lerp(x.to, 0.25 + 0.5 * k as f32) + UP * 3.4 + out * 2.4;
            lamps.push(Lamp { pos, color: v3(1.15, 0.42, 0.11) * flick, range: 36.0, spot: None });
        }
    }

    fn film_fov(&self) -> f32 {
        match self.film.as_ref().map(|f| (f.lens, f.age, f.mine)) {
            Some((Lens::Glide { fov, secs, .. }, t, _)) => lerp(fov[0], fov[1], ease(t / secs)),
            Some((Lens::Talk(..), _, Some(_))) => 0.6,
            Some((Lens::Talk(..), _, None)) => 0.75,
            _ => 0.85,
        }
    }
    /// The camera of the running shot.
    fn film_eye(&self) -> Xf {
        let Some(f) = &self.film else { return self.cam };
        let t = if f.ready { f.age } else { 0.0 };
        let (eye, aim) = match f.lens {
            Lens::Glide { eye, aim, secs, .. } => {
                let k = ease(t / secs);
                (eye[0].lerp(eye[1], k), aim[0].lerp(aim[1], k))
            }
            Lens::Talk(other, back) => {
                let me = self.me.pos + UP * HEAD;
                let d = (other - me).xz().at(0.0);
                let (n, side) = (d.norm(), d.xz().perp().norm().at(0.0));
                let other = if back < 0.0 && f.mine == Some(true) { v3(other.x, me.y, other.z) } else { other };
                let push = f.since.min(8.0) * 0.03;
                match f.mine {
                    // Both faces stay on the same side of the line between them.
                    Some(mine) => {
                        let (who, by, dir, gap) = if mine { (me, other, -n, back) } else { (other, me, n, 0.75) };
                        (by - dir * (gap - push) + side * (gap * 0.7).max(0.05) + UP * 0.1, who - UP * 0.06 + side * 0.08)
                    }
                    None => (me.lerp(other, 0.5) + side * (3.4 - push) + UP * 0.1, me.lerp(other, 0.5) - UP * 0.3),
                }
            }
            Lens::Chase { off, secs } => {
                let o = off[0].lerp(off[1], ease(t / secs));
                let x = Xf::yaw(f.turn, self.me.pos);
                (x.point(o), self.me.pos + UP * 1.2 + heading(f.turn) * if o.z > 0.0 { 5.0 } else { 0.0 })
            }
        };
        let sway = v3((self.age * 0.9).sin(), (self.age * 1.3).sin(), (self.age * 0.7).cos()) * 0.012;
        let low = self.world.ground(eye.xz()).0.max(SEA) + 0.35;
        aim_at(v3(eye.x, eye.y.max(low), eye.z) + sway, aim)
    }

    /// Ends the prologue, watched or skipped, and hands Selim over in front of the flat.
    fn close_film(&mut self) {
        self.strike();
        if self.film.as_ref().is_some_and(|f| f.name != "arrival") {
            self.come_home();
            self.blackout = 1.6;
        }
        let Some(f) = self.film.take() else { return };
        (self.me.groom, self.view) = f.before;
        self.close_script();
        self.fx.clear();
        (self.me.anim.phone, self.me.anim.call, self.me.anim.fear) = (0.0, 0.0, 0.0);
        self.hour = 9.4;
        self.sky(0.35, 0.0);
        self.grown = self.hours();
        self.begin(0);
    }
}

/// Selim's old phone in close-up: the call coming in, then taken.
fn old_phone(u: &mut Ui, f: &Film) {
    let up = smooth(0.1, 0.55, f.age) * (1.0 - smooth(EAR - 0.35, EAR + 0.15, f.age));
    if up <= 0.0 {
        return;
    }
    let (w, h) = (212.0, 410.0);
    let taken = f.age > RINGS;
    let shake = if taken { 0.0 } else { (f.age * 95.0).sin() * 1.4 * smooth(0.0, 0.2, (f.age * 1.6).fract()) * (1.0 - smooth(0.55, 0.7, (f.age * 1.6).fract())) };
    let (x, y) = (u.w - w - 96.0 + shake, u.h * (1.0 - BAR) - (h + 26.0) * up + (1.0 - up) * 60.0);
    let old = u.origin;
    u.clip(Some([0.0, 0.0, u.w, u.h * (1.0 - BAR)]));
    // Shell with a polished rim, all of it rounder than phones are now.
    for k in 0..4 {
        let s = k as f32 * 5.0;
        u.round([x - s, y - s + 8.0, w + s * 2.0, h + s * 2.0], 46.0 + s, [0, 0, 0, 26]);
    }
    let shell: Col = [226, 231, 236, 255];
    u.round([x, y, w, h], 44.0, [142, 150, 160, 255]);
    u.round([x + 2.0, y + 1.5, w - 4.0, h - 3.0], 42.5, [250, 251, 252, 255]);
    u.round([x + 4.5, y + 4.5, w - 9.0, h - 9.0], 40.0, shell);
    u.round([x + w * 0.5 - 21.0, y + 24.0, 42.0, 5.5], 2.75, [92, 100, 110, 255]);
    u.round([x + w * 0.5 + 44.0, y + 21.5, 10.0, 10.0], 5.0, [28, 32, 38, 255]);
    u.round([x + w * 0.5 + 46.5, y + 24.0, 4.0, 4.0], 2.0, [58, 74, 104, 255]);
    u.round([x + w * 0.5 - 38.0, y + 32.0, 3.0, 3.0], 1.5, [92, 100, 110, 255]);
    u.mid(Font::Small, x + w * 0.5, y + 33.0, "TELVA", [120, 128, 138, 255]);
    let key = [x + w * 0.5 - 27.0, y + h - 41.0, 54.0, 22.0];
    u.round(key, 10.0, [150, 158, 168, 255]);
    u.round([key[0] + 1.6, key[1] + 1.6, key[2] - 3.2, key[3] - 3.2], 8.6, [236, 240, 243, 255]);
    let s = [x + 15.0, y + 56.0, w - 30.0, h - 112.0];
    let [sx, sy, sw, sh] = s;
    u.rect(sx - 2.0, sy - 2.0, sw + 4.0, sh + 4.0, [18, 22, 28, 255]);
    let q = [v2(sx, sy), v2(sx + sw, sy), v2(sx + sw, sy + sh), v2(sx, sy + sh)];
    u.blend(q, [[36, 92, 132, 255], [28, 78, 122, 255], [10, 26, 48, 255], [12, 34, 58, 255]]);
    u.rect(sx, sy, sw, 17.0, [0, 0, 0, 255]);
    u.text(Font::Small, sx + 6.0, sy - 0.5, "3G", [160, 190, 214, 255]);
    u.text(Font::Small, sx + sw - 37.0, sy - 0.5, "01:14", [214, 222, 230, 255]);
    for k in 0..4 {
        let t = 3.0 + k as f32 * 2.4;
        u.rect(sx + 28.0 + k as f32 * 4.0, sy + 13.5 - t, 2.8, t, if k < 3 { [160, 190, 214, 255] } else { [70, 84, 98, 255] });
    }
    let mid = sx + sw * 0.5;
    u.mid(Font::Head, mid, sy + 28.0, "Ozan", [246, 248, 250, 255]);
    let line = if taken { format!("00:0{}", (f.age - RINGS) as u32) } else { tr("Gelen arama", "Incoming call").into() };
    u.mid(Font::Label, mid, sy + 60.0, &line, [170, 200, 222, 255]);
    let pic = [mid - 46.0, sy + 92.0, 92.0, 92.0];
    u.rect(pic[0] - 3.0, pic[1] - 3.0, 98.0, 98.0, [232, 236, 240, 255]);
    u.blend(
        [v2(pic[0], pic[1]), v2(pic[0] + 92.0, pic[1]), v2(pic[0] + 92.0, pic[1] + 92.0), v2(pic[0], pic[1] + 92.0)],
        [[150, 172, 188, 255], [150, 172, 188, 255], [84, 108, 128, 255], [84, 108, 128, 255]],
    );
    u.icon(v2(mid, pic[1] + 46.0), icon::PERSON, 2.3, [238, 242, 246, 255]);
    let y = sy + sh - 45.0;
    let (yes, no) = ([72, 160, 62, 255], [196, 54, 44, 255]);
    if taken {
        u.round([sx + 20.0, y - 14.0, sw - 40.0, 34.0], 4.0, no);
        u.icon(v2(mid, y + 3.0), icon::HANG, 0.8, PAPER);
    } else {
        let slide = smooth(RINGS - 0.45, RINGS - 0.05, f.age) * 52.0;
        for (c, sign, col, off) in [(sx + 32.0, icon::CALL, yes, slide), (sx + sw - 32.0, icon::HANG, no, 0.0)] {
            u.round([c - 24.0, y - 21.0, 48.0, 48.0], 24.0, fade(col, 0.3));
            u.round([c - 18.0 + off, y - 15.0, 36.0, 36.0], 18.0, col);
            u.icon(v2(c + off, y + 3.0), sign, 0.74, PAPER);
        }
    }
    // A band of light over the glass.
    u.blend(
        [v2(sx + sw * 0.55, sy), v2(sx + sw, sy), v2(sx + sw, sy + sh * 0.6), v2(sx + sw * 0.8, sy + sh * 0.6)],
        [[255, 255, 255, 30], [255, 255, 255, 12], [255, 255, 255, 0], [255, 255, 255, 0]],
    );
    u.clip(None);
    u.origin = old;
}

pub fn draw(u: &mut Ui, f: &Film, line: Option<(&str, String)>, skip: &str) {
    let (w, h) = (u.w, u.h);
    let bar = h * BAR;
    u.rect(0.0, 0.0, w, bar, [0, 0, 0, 255]);
    u.rect(0.0, h - bar, w, bar, [0, 0, 0, 255]);
    if let Some((t, age)) = &f.title {
        let a = smooth(0.4, 1.2, *age) * (1.0 - smooth(4.0, 4.8, *age));
        if a > 0.0 {
            let y = h - bar - 124.0;
            u.over(Font::Name, 64.0, y, tr(&t[0], &t[1]), fade(PAPER, a));
            u.rect(64.0, y + 50.0, 46.0 * smooth(0.8, 1.8, *age), 3.0, fade(MUSTARD, a));
            u.over(Font::Head, 64.0, y + 62.0, tr(&t[2], &t[3]), fade(PAPER, a));
        }
    }
    if let Some((t, age)) = &f.credit {
        let a = smooth(0.8, 2.0, *age) * (1.0 - smooth(4.8, 5.8, *age));
        if a > 0.0 {
            let text = tr(&t[0], &t[1]);
            let x = (w - u.measure(Font::Title, text)) * 0.5;
            u.text(Font::Title, x + 2.0, h * 0.36 + 3.0, text, fade(INK, a * 0.7));
            u.text(Font::Title, x, h * 0.36, text, fade(PAPER, a));
        }
    }
    if f.phone && f.ready {
        old_phone(u, f);
    }
    if let Some((_, name, part)) = f.met.last().and_then(|k| CAST.get(*k)) {
        let a = smooth(0.1, 0.6, f.intro) * (1.0 - smooth(3.6, 4.2, f.intro));
        if a > 0.0 {
            let y = h - bar - 92.0;
            u.rect(64.0, y + 4.0, 3.0, 50.0 * smooth(0.1, 0.8, f.intro), fade(MUSTARD, a));
            u.over(Font::Head, 80.0, y, tr(name[0], name[1]), fade(PAPER, a));
            u.over(Font::Text, 80.0, y + 32.0, tr(part[0], part[1]), fade(PAPER, a * 0.85));
        }
    }
    if let Some((who, text)) = line {
        let lines = u.wrap(Font::Text, &text, 760.0);
        let mut y = h - bar * 0.5 - lines.len() as f32 * 12.5 + 8.0;
        u.center(Font::Tiny, w * 0.5, y - 21.0, who, MUSTARD);
        for t in lines {
            u.center(Font::Text, w * 0.5, y, &t, PAPER);
            y += 25.0;
        }
    }
    let a = smooth(1.0, 1.6, f.total) * (1.0 - smooth(7.0, 8.0, f.total));
    if a > 0.0 {
        u.right(Font::Tiny, w - 40.0, bar * 0.5 - 8.0, &format!("{skip}  {}", tr("sahneyi geç", "skip")), fade(PAPER, a * 0.8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn country_roads_exist_for_the_drive() {
        let w = World::generate();
        let open = (0..M * M).filter(|n| w.neighbours(*n).any(|e| e.3 >= 4) && w.owner.at(*n) == 0).count();
        assert!(open > 100, "only {open} junctions outside the cities");
        assert!(w.places.iter().any(|p| p.kind == Kind::Prison));
    }
}
