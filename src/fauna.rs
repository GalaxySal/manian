//! Street animals: pigeons that pick at the pavement and scatter, cats that can be petted.
use crate::agents::road_node;
use crate::audio::{self, Snd};
use crate::cars::smooth_normals;
use crate::game::Game;
use crate::math::*;
use crate::mesh::{Mesh, PAINT, Shared};
use crate::render::{Object, Scene};
use crate::tex;
use crate::world::{HALF_W, World};
use std::rc::Rc;

const FAR: f32 = 75.0;
const FLOCK: usize = 7;
const BIRDS: usize = 21;
const CATS: usize = 3;
const DARK: [u8; 4] = [34, 33, 36, 40];

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Pigeon on foot or cat sitting; seconds left until the next idea.
    Rest(f32),
    Walk(f32),
    /// Airborne, or a cat running away.
    Flee(f32),
}
#[derive(Clone, Copy)]
pub struct Beast {
    cat: bool,
    pos: V3,
    yaw: f32,
    vel: V3,
    mode: Mode,
    phase: f32,
    tint: [f32; 4],
}
pub struct Herd {
    list: Vec<Beast>,
    wait: f32,
    bird: [Shared; 2],
    wing: Shared,
    cat: [Shared; 2],
    paw: Shared,
}

fn grey(k: f32) -> [u8; 4] {
    [(104.0 * k) as u8, (110.0 * k) as u8, (122.0 * k) as u8, 30]
}
/// A pigeon about 30 cm long with its beak to −z: standing with folded wings, or in the air without them.
fn pigeon(air: bool) -> Mesh {
    let mut m = Mesh::default();
    let body = [(v3(0.0, 0.1, 0.15), 0.012), (v3(0.0, 0.105, 0.09), 0.032), (v3(0.0, 0.11, 0.03), 0.05), (v3(0.0, 0.12, -0.03), 0.053), (v3(0.0, 0.142, -0.07), 0.038)];
    m.tube(tex::FLAT, &body, 10, PAINT, true);
    m.tube(tex::FLAT, &[(v3(0.0, 0.142, -0.068), 0.039), (v3(0.0, 0.172, -0.088), 0.024)], 10, [52, 92, 78, 150], false);
    m.tube(tex::FLAT, &[(v3(0.0, 0.17, -0.087), 0.024), (v3(0.0, 0.196, -0.096), 0.023), (v3(0.0, 0.213, -0.1), 0.012)], 10, [78, 84, 100, 40], true);
    m.tube(tex::FLAT, &[(v3(0.0, 0.195, -0.115), 0.007), (v3(0.0, 0.189, -0.141), 0.002)], 6, [70, 62, 58, 60], true);
    for s in [-1.0, 1.0] {
        m.tube(tex::FLAT, &[(v3(s * 0.0205, 0.2, -0.105), 0.0045), (v3(s * 0.024, 0.2, -0.106), 0.002)], 6, [196, 92, 36, 200], true);
        if air {
            m.tube(tex::FLAT, &[(v3(s * 0.02, 0.07, 0.04), 0.005), (v3(s * 0.02, 0.065, 0.1), 0.004)], 5, [176, 82, 78, 40], true);
        } else {
            m.tube(
                tex::FLAT,
                &[(v3(s * 0.044, 0.125, -0.055), 0.012), (v3(s * 0.05, 0.12, 0.0), 0.03), (v3(s * 0.038, 0.118, 0.08), 0.022), (v3(s * 0.014, 0.112, 0.155), 0.004)],
                8,
                grey(1.12),
                true,
            );
            m.tube(tex::FLAT, &[(v3(s * 0.053, 0.12, 0.03), 0.026), (v3(s * 0.05, 0.12, 0.04), 0.026)], 8, DARK, true);
            m.tube(tex::FLAT, &[(v3(s * 0.022, 0.07, 0.0), 0.007), (v3(s * 0.022, 0.006, 0.004), 0.005), (v3(s * 0.022, 0.004, -0.026), 0.004)], 5, [176, 82, 78, 40], true);
        }
    }
    let fan = |x: f32, z: f32| v3(x, 0.1 - z * 0.05, 0.12 + z);
    let wide = if air { 0.055 } else { 0.026 };
    for (a, b, c) in [(0.0, 0.07, grey(0.9)), (0.07, 0.095, DARK)] {
        let q = [fan(-0.018 - wide * a * 10.0, a), fan(0.018 + wide * a * 10.0, a), fan(0.018 + wide * b * 10.0, b), fan(-0.018 - wide * b * 10.0, b)];
        m.quad(tex::FLAT, q, [[0.0; 2]; 4], c);
        m.quad(tex::FLAT, [q[3], q[2], q[1], q[0]], [[0.0; 2]; 4], c);
    }
    smooth_normals(&m, 0.8)
}
/// Right wing spread along +x from the shoulder.
fn wing() -> Mesh {
    let mut m = Mesh::default();
    let ribs = [(0.0, -0.05, 0.06), (0.1, -0.075, 0.055), (0.19, -0.05, 0.05), (0.27, 0.0, 0.045), (0.31, 0.04, 0.05)];
    for w in ribs.windows(2) {
        let ((x0, a0, b0), (x1, a1, b1)) = (w.at(0), w.at(1));
        let k = |a: f32, b: f32, t: f32| lerp(a, b, t);
        for (t0, t1, c) in [(0.0, 0.7, grey(1.05)), (0.7, 1.0, DARK)] {
            let q = [v3(x0, 0.0, k(a0, b0, t0)), v3(x0, 0.0, k(a0, b0, t1)), v3(x1, 0.0, k(a1, b1, t1)), v3(x1, 0.0, k(a1, b1, t0))];
            m.quad(tex::FLAT, q, [[0.0; 2]; 4], c);
            m.quad(tex::FLAT, [q[3], q[2], q[1], q[0]], [[0.0; 2]; 4], c);
        }
    }
    m
}
/// Sitting upright, or on its feet with the legs left out.
fn cat(sits: bool) -> Mesh {
    let mut m = Mesh::default();
    let fur = tex::FABRIC;
    let (head, spine) = if sits {
        (v3(0.0, 0.335, -0.1), vec![(v3(0.0, 0.05, 0.1), 0.05), (v3(0.0, 0.1, 0.07), 0.085), (v3(0.0, 0.18, 0.01), 0.075), (v3(0.0, 0.25, -0.045), 0.058), (v3(0.0, 0.31, -0.08), 0.042)])
    } else {
        (v3(0.0, 0.275, -0.265), vec![(v3(0.0, 0.215, 0.2), 0.035), (v3(0.0, 0.215, 0.14), 0.062), (v3(0.0, 0.205, 0.0), 0.068), (v3(0.0, 0.21, -0.12), 0.062), (v3(0.0, 0.245, -0.21), 0.042)])
    };
    m.tube(fur, &spine, 12, PAINT, true);
    let round = |m: &mut Mesh, c: V3, r: V3, col: [u8; 4]| {
        let path: Vec<(V3, f32)> = (0..=8).map(|k| (k as f32 / 8.0 * PI).sin_cos()).map(|(s, co)| (c + v3(0.0, 0.0, co * r.z), (s * r.x).max(0.001))).collect();
        m.tube(tex::FABRIC, &path, 12, col, false);
    };
    round(&mut m, head, v3(0.05, 0.0, 0.052), PAINT);
    round(&mut m, head + v3(0.0, -0.014, -0.04), v3(0.026, 0.0, 0.022), [206, 198, 186, 20]);
    m.tube(tex::FLAT, &[(head + v3(0.0, -0.004, -0.06), 0.006), (head + v3(0.0, -0.007, -0.066), 0.003)], 6, [150, 84, 80, 60], true);
    for s in [-1.0, 1.0] {
        let ear = head + v3(s * 0.03, 0.032, 0.0);
        m.tube(fur, &[(ear, 0.02), (ear + v3(s * 0.008, 0.042, 0.003), 0.002)], 7, PAINT, true);
        let eye = head + v3(s * 0.02, 0.01, -0.041);
        m.tube(tex::FLAT, &[(eye, 0.0095), (eye + v3(s * 0.001, 0.0, -0.005), 0.007)], 8, [150, 156, 52, 220], true);
        m.tube(tex::FLAT, &[(eye + v3(s * 0.001, 0.0, -0.0045), 0.0035), (eye + v3(s * 0.0012, 0.0, -0.0065), 0.003)], 6, [12, 12, 14, 230], true);
        if sits {
            m.tube(fur, &[(v3(s * 0.033, 0.2, -0.06), 0.03), (v3(s * 0.032, 0.02, -0.1), 0.018), (v3(s * 0.032, 0.014, -0.125), 0.017)], 8, PAINT, true);
            m.tube(fur, &[(v3(s * 0.06, 0.09, 0.1), 0.05), (v3(s * 0.07, 0.04, 0.0), 0.034), (v3(s * 0.068, 0.017, -0.05), 0.018)], 8, PAINT, true);
        }
    }
    let tail = if sits {
        [v3(0.0, 0.05, 0.14), v3(0.08, 0.02, 0.17), v3(0.14, 0.018, 0.09), v3(0.13, 0.018, -0.01)]
    } else {
        [v3(0.0, 0.22, 0.2), v3(0.0, 0.25, 0.28), v3(0.0, 0.34, 0.33), v3(0.0, 0.43, 0.34)]
    };
    let line: Vec<(V3, f32)> = tail.into_iter().zip([0.022, 0.018, 0.016, 0.011]).collect();
    m.tube(fur, &line, 8, PAINT, true);
    smooth_normals(&m, 0.8)
}
fn paw() -> Mesh {
    let mut m = Mesh::default();
    m.tube(tex::FABRIC, &[(V3::default(), 0.03), (v3(0.0, -0.1, 0.006), 0.019), (v3(0.0, -0.17, -0.004), 0.017), (v3(0.0, -0.178, -0.024), 0.014)], 8, PAINT, true);
    smooth_normals(&m, 0.8)
}

impl Herd {
    pub fn new() -> Self {
        let up = |m: Mesh| Rc::new(m.upload());
        Self { list: Vec::new(), wait: 0.0, bird: [up(pigeon(false)), up(pigeon(true))], wing: up(wing()), cat: [up(cat(true)), up(cat(false))], paw: up(paw()) }
    }
    pub fn clear(&mut self) {
        self.list.clear();
    }
    fn count(&self, cat: bool) -> usize {
        self.list.iter().filter(|b| b.cat == cat).count()
    }
}

impl Game {
    /// A place on the pavement some way off, out of doors in a built-up area.
    fn perch(&mut self) -> Option<V3> {
        let a = self.rng.f() * TAU;
        let far = v2(a.cos(), a.sin()) * self.rng.range(28.0, 60.0);
        let n = road_node(&self.world, self.me.pos.xz() + far);
        let c = self.world.node(n);
        let (m, _, _, class) = self.world.neighbours(n).max_by_key(|x| x.3)?;
        let d = (self.world.node(m) - c).norm();
        let p = c + d * self.rng.range(11.0, 30.0) + d.perp() * (HALF_W.at(class as usize) + self.rng.range(0.7, 1.5));
        let (i, j) = World::cell_of(p);
        let gap = (p - self.me.pos.xz()).len();
        (self.world.zone.at(crate::world::ci(i, j)).paved() && (18.0..FAR - 8.0).contains(&gap)).then(|| p.at(self.world.ground(p).0))
    }
    fn settle_animals(&mut self) {
        let (birds, cats) = (self.herd.count(false), self.herd.count(true));
        let light = (6.5..19.5).contains(&self.hour) && self.weather.rain < 0.3;
        let cat = cats < CATS && (birds + FLOCK > BIRDS || !light || self.rng.chance(0.3));
        if !cat && (birds + FLOCK > BIRDS || !light) {
            return;
        }
        let Some(p) = (0..6).find_map(|_| self.perch()) else { return };
        for _ in 0..if cat { 1 } else { FLOCK } {
            let q = p.xz() + if cat { V2::default() } else { v2(self.rng.range(-1.3, 1.3), self.rng.range(-1.3, 1.3)) };
            let c = self.rng.pick(&if cat {
                [[0.62, 0.4, 0.22], [0.2, 0.19, 0.2], [0.55, 0.53, 0.5], [0.78, 0.74, 0.68], [0.42, 0.36, 0.3]]
            } else {
                [[0.46, 0.48, 0.54], [0.4, 0.42, 0.48], [0.52, 0.53, 0.57], [0.34, 0.35, 0.4], [0.66, 0.62, 0.6]]
            });
            self.herd.list.push(Beast {
                cat,
                pos: q.at(self.world.ground(q).0),
                yaw: self.rng.f() * TAU,
                vel: V3::default(),
                mode: Mode::Rest(self.rng.range(0.5, 5.0)),
                phase: self.rng.f(),
                tint: [c.at(0), c.at(1), c.at(2), 0.14],
            });
        }
    }
    pub fn animals(&mut self, dt: f32) {
        if self.room.is_some() {
            return;
        }
        let eye = self.me.pos;
        self.herd.wait -= dt;
        if self.herd.wait <= 0.0 {
            self.herd.wait = 1.3;
            self.herd.list.retain(|b| (b.pos - eye).xz().len() < FAR && b.pos.y - eye.y < 30.0);
            self.settle_animals();
        }
        // Whoever comes close, and from how far that is too close.
        let mut fear: Vec<(V3, f32, f32)> = vec![(self.me.pos, self.me.vel.len(), 0.0)];
        fear.extend(self.people.iter().filter(|p| !p.inside).map(|p| (p.pos, p.vel.len(), 0.0)));
        fear.extend(self.cars.iter().filter(|c| c.car.speed().abs() > 0.6).map(|c| (c.car.pos, c.car.speed().abs(), 1.8)));
        let panic = self.scare != V3::default() && (self.scare - eye).len() < 60.0 && self.shake > 0.05;
        let mut list = std::mem::take(&mut self.herd.list);
        let mut lift: Option<V3> = None;
        for b in &mut list {
            let near = fear.iter().filter(|f| (f.0.y - b.pos.y).abs() < 3.0).find(|(p, v, size)| {
                let reach = size + if b.cat { if *v > 3.4 { 4.5 } else { 0.0 } } else { 1.7 + v * 0.55 };
                (*p - b.pos).xz().len() < reach
            });
            let calm = !matches!(b.mode, Mode::Flee(_));
            if calm && (near.is_some() || panic) {
                let from = near.map_or(eye, |n| n.0);
                let away = (b.pos - from).xz().norm().at(0.0);
                let turn = Xf::yaw(self.rng.range(-0.6, 0.6), V3::default()).dir(away);
                b.vel = if b.cat { turn * 5.2 } else { turn * self.rng.range(4.5, 6.5) + UP * self.rng.range(2.6, 3.8) };
                b.mode = Mode::Flee(if b.cat { self.rng.range(1.4, 2.4) } else { 30.0 });
                if !b.cat {
                    lift = Some(b.pos);
                }
            }
            match b.mode {
                Mode::Rest(t) => {
                    b.vel = V3::default();
                    b.mode = if t > 0.0 { Mode::Rest(t - dt) } else { Mode::Walk(if b.cat { self.rng.range(1.5, 5.0) } else { self.rng.range(0.3, 1.2) }) };
                    if t <= 0.0 {
                        b.yaw += self.rng.range(-1.6, 1.6);
                    }
                    b.phase += dt * if b.cat { 0.4 } else { 1.1 };
                }
                Mode::Walk(t) => {
                    b.vel = heading(b.yaw) * if b.cat { 0.75 } else { 0.32 };
                    b.phase += dt * if b.cat { 1.5 } else { 2.6 };
                    b.mode = if t > 0.0 { Mode::Walk(t - dt) } else { Mode::Rest(if b.cat { self.rng.range(4.0, 14.0) } else { self.rng.range(0.6, 3.0) }) };
                }
                Mode::Flee(t) => {
                    b.phase += dt * if b.cat { 3.4 } else { 6.5 };
                    if !b.cat {
                        b.vel.y = damp(b.vel.y, 2.2, 0.6, dt);
                        let side = v3(-b.vel.z, 0.0, b.vel.x).norm();
                        b.vel += side * ((self.age * 0.9 + b.phase * 0.02).sin() * 2.0 * dt);
                    }
                    b.mode = if t > 0.0 { Mode::Flee(t - dt) } else { Mode::Rest(2.0) };
                    b.yaw = yaw_of(b.vel.xz().at(0.0));
                }
            }
            let mut q = b.pos + b.vel * dt;
            if b.cat || calm {
                let (h, kind) = self.world.ground(q.xz());
                // Nobody strolls out into the road or into a wall.
                if calm && kind != 2 {
                    b.yaw += PI * 0.7;
                    q = b.pos;
                }
                q = if b.cat { crate::phys::slide(&self.streamer, q, 0.16, 0.4) } else { q };
                q.y = h;
            }
            b.pos = q;
        }
        self.herd.list = list;
        if let Some(p) = lift {
            audio::play(Snd::Wings, p + UP, 0.8);
        }
    }
    /// Puts a flock and a cat right in front of the player.
    #[cfg(feature = "probe")]
    pub fn probe_beasts(&mut self) {
        println!("  birds {} cats {}", self.herd.count(false), self.herd.count(true));
        let f = heading(self.me.yaw);
        for (i, b) in self.herd.list.iter_mut().enumerate() {
            let k = i as f32;
            let q = self.me.pos + f * if b.cat { 1.5 } else { 3.0 + (k * 1.7) % 1.6 } + f.cross(UP) * ((k * 0.77) % 2.4 - 1.2);
            b.pos = q.xz().at(self.world.ground(q.xz()).0);
        }
    }
    /// The cat within arm's reach, if it trusts the player.
    pub fn cat_near(&self) -> Option<usize> {
        let front = self.me.pos + heading(self.me.yaw) * 0.6;
        self.herd.list.iter().position(|b| b.cat && !matches!(b.mode, Mode::Flee(_)) && (b.pos - front).len() < 1.0)
    }
    pub fn pet(&mut self, i: usize) {
        let me = self.me.pos;
        if let Some(b) = self.herd.list.get_mut(i) {
            b.mode = Mode::Rest(9.0);
            b.yaw = yaw_of((me - b.pos).xz().at(0.0));
            audio::play(Snd::Purr, b.pos + UP * 0.3, 0.9);
            self.stock.kneel = 1.6;
            self.me.hp = (self.me.hp + 2.0).min(100.0);
        }
    }
    pub fn draw_animals(&self, s: &mut Scene) {
        let eye = self.cam.t;
        for b in &self.herd.list {
            let d = (b.pos - eye).len();
            if d > if b.cat { 60.0 } else { FAR } {
                continue;
            }
            let mut push = |m: &Shared, xf: Xf, shadow: bool| s.objects.push(Object { mesh: m.clone(), xf, tint: b.tint, shadow: shadow && d < 25.0, emissive: 0.0 });
            let xf = Xf::yaw(b.yaw, b.pos);
            let moving = b.vel.len2() > 0.01;
            let swing = (b.phase * TAU).sin();
            let x = v3(1.0, 0.0, 0.0);
            if b.cat {
                if !moving {
                    push(&self.herd.cat[0], xf, true);
                    continue;
                }
                let run = matches!(b.mode, Mode::Flee(_));
                push(&self.herd.cat[1], xf.then(Xf::at(UP * (0.008 * swing.abs()))), true);
                if d < 32.0 {
                    for k in 0..4 {
                        let (side, back) = (if k % 2 == 0 { -1.0 } else { 1.0 }, k / 2);
                        let ph = b.phase + if run { back as f32 * 0.45 } else { [0.0, 0.5, 0.75, 0.25].at(k) };
                        let a = (ph * TAU).sin() * if run { 0.95 } else { 0.42 };
                        push(&self.herd.paw, xf.then(Xf { t: v3(side * 0.036, 0.19, if back == 0 { -0.14 } else { 0.14 }), ..Xf::axis(x, a) }), false);
                    }
                }
                continue;
            }
            if let Mode::Flee(_) = b.mode {
                push(&self.herd.bird[1], xf.then(Xf::axis(x, 0.3)), false);
                let a = swing * 0.95 + 0.15;
                let hinge = v3(0.035, 0.14, -0.02);
                let right = Xf { t: hinge, ..Xf::axis(v3(0.0, 0.0, 1.0), a) };
                push(&self.herd.wing, xf.then(right), false);
                // The left wing is the same one turned round and beating the other way.
                let left = Xf::yaw(PI, v3(-hinge.x, hinge.y, hinge.z)).then(Xf::axis(v3(0.0, 0.0, 1.0), a));
                push(&self.herd.wing, xf.then(left), false);
                continue;
            }
            // Pecking: the whole bird tips over its legs.
            let peck = if moving { 0.06 * swing } else { -0.75 * smooth(0.55, 0.95, swing) };
            push(&self.herd.bird[0], xf.then(Xf::axis(x, peck)), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animals_have_a_sensible_size() {
        for (m, tall) in [(pigeon(false), 0.24), (pigeon(true), 0.24), (cat(true), 0.45), (cat(false), 0.46), (paw(), 0.06)] {
            let top = m.verts.iter().map(|v| v.pos.at(1)).fold(f32::MIN, f32::max);
            let low = m.verts.iter().map(|v| v.pos.at(1)).fold(f32::MAX, f32::min);
            assert!(top < tall && low > -0.22 && m.verts.len() > 50);
        }
    }
}
