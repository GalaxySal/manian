//! Wild animals of the woods and hills: red deer in small herds, and foxes after dark.
use crate::audio::{self, Snd};
use crate::chunk::forest;
use crate::game::Game;
use crate::math::*;
use crate::phys::{slide, tread};
use crate::render::Scene;
use crate::stock::{Beast, Kind, Mode};
use crate::world::{HALF_W, World, Zone, ci};

const MOST: usize = 9;
const FAR: f32 = 230.0;
/// They come into being beyond this, so that nobody sees it.
const NEAR: f32 = 95.0;

#[derive(Default)]
pub struct Wild {
    list: Vec<Beast>,
    wait: f32,
}

impl Game {
    /// Open country or woodland away from roads, farms and anything built.
    fn haunt(&self, p: V2) -> bool {
        let (i, j) = World::cell_of(p);
        let h = self.world.height(p);
        self.world.zone.at(ci(i, j)) == Zone::Wild
            && (6.0..420.0).contains(&h)
            && self.world.edges_near(p).iter().all(|e| e.nearest(p).0 > HALF_W.at(e.class as usize) + 14.0)
            && !self.world.farms.iter().any(|f| f.owns(p, 12.0))
            && self.world.place_near(p).is_none()
    }
    fn settle_wild(&mut self) {
        if self.wild.list.len() >= MOST {
            return;
        }
        let a = self.rng.f() * TAU;
        let p = self.me.pos.xz() + v2(a.cos(), a.sin()) * self.rng.range(NEAR, FAR - 40.0);
        if !self.haunt(p) || forest(&self.world, p) < 0.3 {
            return;
        }
        let dark = !(6.0..19.0).contains(&self.hour);
        let fox = self.rng.chance(if dark { 0.55 } else { 0.12 });
        if fox && self.wild.list.iter().any(|b| b.kind == Kind::Fox) {
            return;
        }
        for k in 0..if fox { 1 } else { 2 + self.rng.below(3) } {
            let q = p + v2(self.rng.range(-7.0, 7.0), self.rng.range(-7.0, 7.0));
            let kind = match (fox, k) {
                (true, _) => Kind::Fox,
                (_, 0) => Kind::Stag,
                _ => Kind::Hind,
            };
            let yaw = self.rng.range(-PI, PI);
            let (size, rest) = (self.rng.range(0.92, 1.06), self.rng.range(1.0, 8.0));
            self.wild.list.push(Beast {
                kind,
                pos: q,
                goal: q,
                yaw,
                mode: Mode::Stand(rest, k % 2 == 1),
                pace: 0.0,
                stride: self.rng.f(),
                size,
                head: 0.0,
                turn: 0.0,
                call: self.rng.range(4.0, 40.0),
            });
        }
    }
    pub fn run_wild(&mut self, dt: f32) {
        if self.room.is_some() {
            return;
        }
        let eye = self.me.pos;
        self.wild.wait -= dt;
        if self.wild.wait <= 0.0 {
            self.wild.wait = 1.1;
            self.wild.list.retain(|b| (b.pos - eye.xz()).len() < FAR);
            self.settle_wild();
        }
        // A crouching man is noticed late, a running one early, and an engine from afar.
        let sneak = if self.me.anim.crouch > 0.5 { 0.45 } else { 1.0 };
        let mut fear = vec![(eye.xz(), (13.0 + self.me.vel.len() * 4.0) * sneak)];
        fear.extend(self.cars.iter().filter(|c| c.car.speed().abs() > 1.0).map(|c| (c.car.pos.xz(), 26.0 + c.car.speed().abs())));
        if self.scare != V3::default() && self.shake > 0.05 {
            fear.push((self.scare.xz(), 170.0));
        }
        let mut list = std::mem::take(&mut self.wild.list);
        for b in &mut list {
            let bold = if b.kind == Kind::Fox { 0.7 } else { 1.0 };
            if b.mode != Mode::Flee
                && let Some((q, _)) = fear.iter().find(|(q, r)| (*q - b.pos).len() < r * bold)
            {
                let away = yaw_of((b.pos - *q).at(0.0));
                let tries: [V2; 6] = std::array::from_fn(|_| b.pos + heading(away + self.rng.range(-0.8, 0.8)).xz() * self.rng.range(70.0, 120.0));
                let goal = tries.into_iter().find(|g| self.haunt(*g));
                b.goal = goal.unwrap_or(b.pos + heading(away).xz() * 60.0);
                b.mode = Mode::Flee;
            }
            b.call -= dt;
            if b.call <= 0.0 {
                // Stags call at dawn and dusk, foxes after dark; hinds keep quiet.
                let (snd, hours) = if b.kind == Kind::Stag { (Snd::Bellow, [5.0, 9.0, 17.0, 23.0]) } else { (Snd::Yap, [0.0, 6.0, 19.5, 24.0]) };
                let [a, z, c, d] = hours;
                let time = (a..z).contains(&self.hour) || (c..d).contains(&self.hour);
                b.call = self.rng.range(18.0, 60.0);
                if time && b.kind != Kind::Hind && b.mode != Mode::Flee {
                    audio::vary(snd, b.pos.at(self.world.height(b.pos) + 1.2), 1.0, self.rng.range(0.94, 1.06) / b.size);
                }
            }
            let (walk, run, stride) = b.kind.gait();
            let to = b.goal - b.pos;
            let mut want = 0.0;
            let mut bow = 0.0;
            match b.mode {
                Mode::Stand(t, down) => {
                    bow = if down { b.kind.bow() } else { 0.0 };
                    b.mode = Mode::Stand(t - dt, down);
                    if t <= 0.0 {
                        let q = b.pos + heading(self.rng.range(-PI, PI)).xz() * self.rng.range(4.0, 14.0);
                        b.mode = if self.rng.chance(0.45) && self.haunt(q) {
                            b.goal = q;
                            Mode::Walk
                        } else {
                            Mode::Stand(self.rng.range(2.5, 9.0), !down && b.kind != Kind::Fox)
                        };
                    }
                }
                Mode::Walk | Mode::Flee if to.len() < 1.5 => b.mode = Mode::Stand(self.rng.range(2.0, 6.0), false),
                Mode::Walk => want = walk,
                Mode::Flee => want = run,
            }
            if want > 0.0 {
                let bend = wrap_angle(yaw_of(to.at(0.0)) - b.yaw);
                b.yaw = wrap_angle(b.yaw + bend.clamp(-1.0, 1.0) * (dt * if want > walk { 4.5 } else { 1.8 }).min(1.0));
            }
            b.pace = damp(b.pace, want, if want > walk { 3.5 } else { 2.2 }, dt);
            b.head = damp(b.head, bow, 2.4, dt);
            let look = if b.head > -0.2 && want == 0.0 { ((self.age * 0.31 + b.size * 40.0).sin() * 1.6).clamp(-0.7, 0.7) } else { 0.0 };
            b.turn = damp(b.turn, look, 2.0, dt);
            let q = b.pos + heading(b.yaw).xz() * (b.pace * dt);
            let near = b.pace > 0.05 && (q - eye.xz()).len() < 70.0;
            b.pos = if near { slide(&self.streamer, q.at(self.world.height(q)), 0.4, 1.4).xz() } else { q };
            b.stride = (b.stride + b.pace * dt / lerp(stride, stride * 2.6, smooth(walk, run, b.pace))).fract();
        }
        self.wild.list = list;
    }
    pub fn draw_wild(&self, s: &mut Scene) {
        for (i, b) in self.wild.list.iter().enumerate() {
            let p = b.pos.at(self.world.height(b.pos));
            let y = tread(&self.streamer, p).map_or(p.y, |y| y.max(p.y));
            self.show_beast(s, b, i, v3(p.x, y, p.z), b.yaw);
        }
    }
    /// Brings a herd and a fox in front of the player.
    #[cfg(feature = "probe")]
    pub fn probe_wild(&mut self) {
        let of = |k: Kind| self.wild.list.iter().filter(|b| b.kind == k).count();
        println!("  wild: {} stags {} hinds {} foxes", of(Kind::Stag), of(Kind::Hind), of(Kind::Fox));
        let (f, r) = (heading(self.me.yaw).xz(), heading(self.me.yaw - PI * 0.5).xz());
        self.wild.list.clear();
        for (k, (kind, x, z)) in [(Kind::Stag, -2.2, 7.0), (Kind::Hind, 0.6, 8.0), (Kind::Hind, 3.4, 9.5), (Kind::Fox, 1.2, 4.6)].into_iter().enumerate() {
            let pos = self.me.pos.xz() + f * z + r * x;
            let yaw = self.me.yaw + PI * 0.5 + k as f32 * 0.5;
            self.wild.list.push(Beast { kind, pos, goal: pos, yaw, mode: Mode::Stand(60.0, k == 1), pace: 0.0, stride: 0.0, size: 1.0, head: 0.0, turn: 0.0, call: 0.0 });
        }
        self.me.anim.crouch = 1.0;
    }
}
