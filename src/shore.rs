//! People on the beaches: some lie on towels by the parasols, some swim.
use crate::agents::{Mind, Person, road_node};
use crate::game::Game;
use crate::interior::soft;
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::people::Dress;
use crate::phys::SEA;
use crate::render::{Object, Scene};
use crate::tex;
use crate::world::{Kind, Place, World, ni};
use std::rc::Rc;

const BASKERS: usize = 14;
const SWIMMERS: usize = 9;
/// Feet below the surface of somebody afloat.
const DRAUGHT: f32 = 1.42;
const OPEN: std::ops::Range<f32> = 9.0..19.5;

pub struct Parasol {
    pub at: V3,
    pub yaw: f32,
    pub tint: V3,
}
pub fn parasols(w: &World, p: &Place) -> Vec<Parasol> {
    let c = w.node(ni(p.node.0, p.node.1));
    let mut r = Rng::new(hash2(p.node.0, p.node.1, 3));
    let mut out = Vec::new();
    for _ in 0..90 {
        let q = c + v2(r.f() - 0.5, r.f() - 0.5) * 200.0;
        let h = w.height(q);
        if (0.7..2.8).contains(&h) {
            let tint = r.pick(&[v3(0.85, 0.82, 0.74), v3(0.2, 0.42, 0.55), v3(0.76, 0.34, 0.22), v3(0.86, 0.68, 0.26)]);
            out.push(Parasol { at: q.at(h), yaw: r.f() * TAU, tint });
        }
    }
    out
}

#[derive(Clone, Copy)]
struct Spot {
    /// The towel, or where a swimmer turns about.
    at: Xf,
    wet: bool,
    seed: u32,
    who: u32,
}
fn spots(w: &World, p: &Place) -> Vec<Spot> {
    let c = w.node(ni(p.node.0, p.node.1));
    let mut r = Rng::new(hash2(p.node.0, p.node.1, 31));
    let mut out: Vec<Spot> = Vec::new();
    for s in parasols(w, p) {
        let n = w.normal(s.at.xz());
        let down = n.xz().norm();
        // The lounger of every parasol stands on its other side.
        let q = Xf::yaw(s.yaw, s.at).point(v3(-1.25, 0.0, 0.0)).xz();
        let clear = out.iter().all(|o| (o.at.t.xz() - q).len() > 2.4) && (q - c).len() > 7.0;
        if out.len() < BASKERS && clear {
            // Feet towards the water, flat on the sand.
            let z = -down.at(0.0);
            let z = (z - n * z.dot(n)).norm();
            out.push(Spot { at: Xf { x: n.cross(z), y: n, z, t: q.at(w.height(q) + 0.02) }, wet: false, seed: r.u32(), who: 0 });
        }
    }
    let mut sea: Vec<V2> = (0..700).map(|_| c + v2(r.f() - 0.5, r.f() - 0.5) * 420.0).filter(|q| (-4.2..-2.0).contains(&(w.height(*q) - SEA))).collect();
    sea.sort_by(|a, b| (*a - c).len2().total_cmp(&(*b - c).len2()));
    let mut taken: Vec<V2> = Vec::new();
    for q in sea {
        if taken.len() < SWIMMERS && taken.iter().all(|t| (*t - q).len() > 11.0) {
            taken.push(q);
            out.push(Spot { at: Xf::yaw(r.f() * TAU, q.at(SEA - DRAUGHT)), wet: true, seed: r.u32(), who: 0 });
        }
    }
    out
}

pub struct Shore {
    beach: Option<usize>,
    spots: Vec<Spot>,
    towel: Shared,
    fresh: f32,
}
impl Shore {
    pub fn new() -> Self {
        let mut m = Mesh::default();
        soft(&mut m, tex::FABRIC, Xf::ID, v3(0.42, 0.012, 0.95), 0.01, [255, 255, 255, 10]);
        for (z, h) in [(-0.78, 0.045), (-0.66, 0.02), (0.78, 0.045), (0.66, 0.02)] {
            soft(&mut m, tex::FABRIC, Xf::at(v3(0.0, 0.004, z)), v3(0.415, 0.011, h), 0.008, [120, 110, 100, 10]);
        }
        Self { beach: None, spots: Vec::new(), towel: Rc::new(m.upload()), fresh: 0.0 }
    }
}

impl Game {
    fn beach_open(&self) -> bool {
        OPEN.contains(&self.hour) && self.weather.rain < 0.15
    }
    pub fn run_shore(&mut self, dt: f32) {
        let here = self.focus.xz();
        let w = self.world.clone();
        let near = w.places.iter().position(|p| p.kind == Kind::Beach && (w.node(ni(p.node.0, p.node.1)) - here).len() < 330.0);
        if near != self.shore.beach {
            self.shore.beach = near;
            self.shore.spots = near.and_then(|i| w.places.get(i)).map(|p| spots(&w, p)).unwrap_or_default();
            self.shore.fresh = 1.0;
        }
        if near.is_none() {
            return;
        }
        self.shore.fresh -= dt;
        let open = self.beach_open();
        if !open {
            // Evening or rain: everybody picks up and walks off.
            for p in self.people.iter_mut().filter(|p| p.mind == Mind::Bask) {
                p.leave_towel(&w);
                p.mind = Mind::Walk;
            }
            self.people.retain(|p| p.mind != Mind::Bathe || (p.pos.xz() - here).len() < 60.0);
            return;
        }
        let share = (self.crowd * 100.0) as u32;
        for k in 0..self.shore.spots.len() {
            let Some(s) = self.shore.spots.get(k).copied() else { break };
            let d = (s.at.t.xz() - here).len();
            if d > 118.0 || d < 85.0 && self.shore.fresh <= 0.0 || s.seed % 100 >= share || self.people.iter().any(|p| p.id == s.who) {
                continue;
            }
            let id = self.next_id();
            let mut p = Person::new(id, Dress::Swim, s.seed, s.at.t, self.bodies.len());
            p.yaw = yaw_of(-s.at.z);
            p.timer = 0.0;
            if s.wet {
                p.mind = Mind::Bathe;
                (p.anim.swim, p.anim.flat) = (1.0, 1.0);
                p.path.push_back(s.at.t.xz());
            } else {
                p.mind = Mind::Bask;
                (p.anim.rest, p.anim.lay, p.anim.drowse) = (1.0, if s.seed.is_multiple_of(3) { 2 } else { 1 }, f32::from(!s.seed.is_multiple_of(4)));
                p.lie = Some(s.at);
            }
            self.people.push(p);
            if let Some(s) = self.shore.spots.get_mut(k) {
                s.who = id;
            }
        }
    }
    /// Stands the player near one of the towels, looking out to sea.
    #[cfg(feature = "probe")]
    pub fn probe_shore(&mut self, k: usize, back: f32) {
        let Some(s) = self.shore.spots.get(k).copied() else { return println!("  no spot") };
        let wet = self.shore.spots.iter().filter(|s| s.wet).count();
        println!("  {} spots, {wet} in the water", self.shore.spots.len());
        let q = (s.at.t + s.at.z * back).xz();
        self.me.pos = q.at(self.world.ground(q).0);
        self.me.look = v2(yaw_of(-s.at.z), -0.22);
        self.me.yaw = self.me.look.x;
    }
    pub fn draw_towels(&self, s: &mut Scene) {
        if !self.beach_open() {
            return;
        }
        for t in self.shore.spots.iter().filter(|t| !t.wet && (t.at.t - self.cam.t).len() < 130.0) {
            let tint = [[0.72, 0.3, 0.2, 1.0], [0.24, 0.46, 0.58, 1.0], [0.86, 0.8, 0.66, 1.0], [0.82, 0.6, 0.2, 1.0]].at((t.seed >> 8) as usize % 4);
            s.objects.push(Object { mesh: self.shore.towel.clone(), xf: t.at, tint, shadow: false, emissive: 0.0 });
        }
    }
}
impl Person {
    /// On their feet again, with a road to make for.
    pub fn leave_towel(&mut self, w: &World) {
        let n = road_node(w, self.pos.xz());
        (self.from, self.to, self.lie) = (n, n, None);
        (self.anim.rest, self.anim.drowse) = (0.0, 0.0);
        self.path.clear();
    }
    /// Lengths to and fro, or treading water on the spot; away from danger when frightened.
    pub fn bathe(&mut self, scare: V3, dt: f32) {
        let home = self.path.front().copied().unwrap_or_else(|| self.pos.xz());
        let lap = self.anim.seed * TAU + self.anim.time * 0.09;
        let mut go = V2::default();
        if self.timer > 0.0 {
            go = (self.pos - scare).xz().norm() * 1.5;
        } else if self.anim.seed > 0.3 || (home - self.pos.xz()).len() > 9.0 {
            let to = home + v2(lap.cos() * 7.0, lap.sin() * 3.5);
            go = (to - self.pos.xz()).norm() * ((to - self.pos.xz()).len() * 0.8).min(0.95);
        }
        self.timer -= dt;
        self.anim.flat = damp(self.anim.flat, f32::from(go.len() > 0.4), 2.0, dt);
        self.vel = self.vel.lerp(go.at(0.0), 1.0 - (-2.0 * dt).exp());
        if self.vel.len() > 0.2 {
            self.yaw = wrap_angle(self.yaw + wrap_angle(yaw_of(self.vel) - self.yaw) * (1.0 - (-2.5 * dt).exp()));
        }
        self.pos += self.vel * dt;
        self.pos.y = SEA - DRAUGHT;
        self.ground = self.pos.y;
        let (f, r) = (heading(self.yaw), v3(self.yaw.cos(), 0.0, self.yaw.sin()));
        self.anim.step(v2(self.vel.dot(r), self.vel.dot(f)), dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_beach_has_room_to_lie_and_to_swim() {
        let w = World::generate();
        for p in w.places.iter().filter(|p| p.kind == Kind::Beach) {
            let all = spots(&w, p);
            let wet = all.iter().filter(|s| s.wet).count();
            assert!(wet >= 4 && all.len() - wet >= 4, "{}: {} on the sand, {wet} in the water", p.name, all.len() - wet);
            assert!(all.iter().all(|s| s.wet == (w.height(s.at.t.xz()) < SEA)), "{}", p.name);
        }
    }
}
