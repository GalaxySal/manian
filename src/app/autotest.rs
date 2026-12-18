//! `--autotest`: a scripted run (spawn, walk to the car, get in, drive along the road) that
//! writes screenshots to target/autotest-*.png and prints frame timings.

use crate::game::Controls;
use crate::game::Game;
use crate::game::player::PlayerState;
use crate::math::{Vec2, Vec3, vec2};
use crate::physics::VehicleBody;
use crate::render::FrameStats;
use crate::world::World;
use crate::world::roads::{RoadClass, RoadEdge};

pub const DRIVE_SECONDS: f32 = 15.0;

#[derive(Default)]
pub struct Autotest {
    t: f32,
    drive_t: Option<f32>,
    asked: bool,
    shots: Vec<&'static str>,
    pub done: bool,
    pub failed: Option<String>,
    walk: Vec<f32>,
    drive: Vec<f32>,
    cpu: Vec<f32>,
    draws: u64,
    tris: u64,
    frames: u64,
    start: Option<Vec3>,
    last_state: String,
    pub log: Vec<String>,
    /// Set once the run is over: the next frame shows the pause menu and is captured.
    pub pause_shot: bool,
}

fn point_at(e: &RoadEdge, s: f32) -> Option<(Vec3, Vec2)> {
    let mut acc = 0.0;
    let mut last = None;
    for w in e.pts.windows(2) {
        let [a, b] = w else { continue };
        let l = a.xz().distance(b.xz());
        if l < 1e-3 {
            continue;
        }
        let d = (b.xz() - a.xz()) * (1.0 / l);
        if acc + l >= s {
            return Some((a.lerp(*b, ((s - acc) / l).max(0.0)), d));
        }
        acc += l;
        last = Some((*b, d));
    }
    last.map(|(p, d)| (p + (d * (s - acc)).extend(0.0), d))
}

/// Steering (-1..1) that follows the right-hand lane of the nearest road.
pub fn follow_road(world: &World, body: &VehicleBody) -> f32 {
    let p = body.origin();
    let f = body.forward().xz().normalize_or(vec2(0.0, -1.0));
    let ok = |e: &RoadEdge| e.class.drivable() && e.class != RoadClass::Motorway;
    let Some(hit) = world.roads.nearest(p.xz(), 40.0, &ok) else { return 0.0 };
    let Some(e) = world.roads.edges.get(hit.edge as usize) else { return 0.0 };
    let mut s = 0.0;
    for (i, w) in e.pts.windows(2).enumerate() {
        let [a, b] = w else { continue };
        let l = a.xz().distance(b.xz());
        if i as u32 == hit.seg {
            s += l * hit.t;
            break;
        }
        s += l;
    }
    let Some((_, d)) = point_at(e, s) else { return 0.0 };
    let sign = if d.dot(f) >= 0.0 { 1.0 } else { -1.0 };
    let look = 9.0 + body.vel.length() * 0.9;
    let Some((q, dq)) = point_at(e, s + sign * look) else { return 0.0 };
    let travel = dq * sign;
    let lane = if e.one_way() { 0.0 } else { (e.lane_width * 0.5 + e.median * 0.5).min(e.carriage_half() - 1.0) };
    let target = q.xz() + travel.perp() * lane;
    let to = target - p.xz();
    let right = f.perp();
    let ang = to.dot(right).atan2(to.dot(f));
    (ang * 2.4).clamp(-1.0, 1.0)
}

fn stats(v: &[f32]) -> String {
    if v.is_empty() {
        return "no frames".to_string();
    }
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    let avg = s.iter().sum::<f32>() / s.len() as f32;
    let at = |q: f32| s.get(((s.len() - 1) as f32 * q) as usize).copied().unwrap_or(0.0);
    format!("avg {avg:.2} ms ({:.0} fps), p50 {:.2}, p95 {:.2}, max {:.2} over {} frames", 1000.0 / avg.max(0.01), at(0.5), at(0.95), at(1.0), s.len())
}

impl Autotest {
    pub fn show_dev(&self) -> bool {
        self.drive_t.is_some_and(|d| self.t - d > 9.0)
    }

    /// Script for this frame and the screenshot to take after it renders.
    pub fn controls(&mut self, game: &Game, dt: f32) -> (Controls, Option<&'static str>) {
        self.t += dt;
        let mut c = Controls::default();
        let mut shot = None;
        if self.pause_shot {
            return (c, Some("autotest-6-pause"));
        }
        let mut take = |name: &'static str, shots: &mut Vec<&'static str>| {
            if !shots.contains(&name) {
                shots.push(name);
                shot = Some(name);
            }
        };
        let pos = game.player.ctrl.pos;
        self.start.get_or_insert(pos);
        let st = format!("{:?}", game.player.state);
        let kind = st.split([' ', '{']).next().unwrap_or("").to_string();
        if kind != self.last_state {
            let door = game.vehicles.first().and_then(|v| v.door_entry_world()).map_or(-1.0, |d| d.xz().distance(pos.xz()));
            self.log.push(format!("{:.2} s: {st} at {:.1} {:.1} {:.1}, {door:.2} m from the door", self.t, pos.x, pos.y, pos.z));
            self.last_state = kind;
        }
        if self.t > 1.0 {
            take("autotest-1-spawn", &mut self.shots);
        }
        match game.player.state {
            PlayerState::OnFoot | PlayerState::ToDoor { .. } => {
                if self.t > 1.2 && !self.asked {
                    let door = game.vehicles.first().and_then(|v| v.door_entry_world());
                    if self.t > 3.5 && game.player.door_in_reach(&game.vehicles).is_some() {
                        c.interact = true;
                        self.asked = true;
                    } else {
                        c.move_world = Some(door.map_or(vec2(0.0, -0.8), |d| (d.xz() - pos.xz()).normalize_or_zero() * 0.8));
                    }
                }
                if self.t > 3.0 {
                    take("autotest-2-walk", &mut self.shots);
                }
            }
            PlayerState::Entering { t, .. } => {
                if t > 0.9 {
                    take("autotest-3-enter", &mut self.shots);
                }
            }
            PlayerState::Driving { vehicle, .. } => {
                let dt0 = *self.drive_t.get_or_insert(self.t);
                let d = self.t - dt0;
                if let Some(v) = game.vehicles.get(vehicle) {
                    c.steer = follow_road(&game.world, &v.body);
                    let kmh = v.body.kmh();
                    c.throttle = if kmh < 42.0 { 0.75 } else if kmh < 50.0 { 0.25 } else { 0.0 };
                    c.brake = if kmh > 58.0 { 0.4 } else { 0.0 };
                    let mark = if d > 12.0 { "log-12" } else if d > 5.0 { "log-5" } else { "" };
                    if !mark.is_empty() && !self.shots.contains(&mark) {
                        self.shots.push(mark);
                        self.log.push(format!("drive {d:.1} s: {kmh:.0} km/h gear {} rpm {:.0} at {}", v.body.drivetrain.gear, v.body.drivetrain.rpm, game.world.place_name(v.body.origin().x, v.body.origin().z)));
                    }
                }
                if d > 5.0 {
                    take("autotest-4-drive", &mut self.shots);
                }
                if d > 12.0 {
                    take("autotest-5-drive", &mut self.shots);
                }
                if d > DRIVE_SECONDS {
                    if let (Some(v), Some(s)) = (game.vehicles.get(vehicle), self.start) {
                        self.log.push(format!("drove {:.0} m from the spawn point", v.body.origin().distance(s)));
                    }
                    self.done = true;
                }
            }
            PlayerState::Exiting { .. } => {}
        }
        if self.t > 60.0 && !self.done {
            self.failed = Some(format!("timed out in state {:?}", game.player.state));
            self.done = true;
        }
        (c, shot)
    }

    pub fn record(&mut self, frame_ms: f32, cpu_ms: f32, driving: bool, s: &FrameStats) {
        if self.t < 0.5 {
            return;
        }
        if driving { &mut self.drive } else { &mut self.walk }.push(frame_ms);
        self.cpu.push(cpu_ms);
        self.draws += u64::from(s.draws);
        self.tris += u64::from(s.triangles);
        self.frames += 1;
    }

    pub fn report(&self) -> String {
        let n = self.frames.max(1);
        let mut out = vec![format!("on foot: {}", stats(&self.walk)), format!("driving: {}", stats(&self.drive)), format!("cpu (until present): {}", stats(&self.cpu)), format!("avg draws {} tris {}", self.draws / n, self.tris / n)];
        out.extend(self.log.iter().cloned());
        if let Some(f) = &self.failed {
            out.push(format!("FAILED: {f}"));
        }
        out.join("\n")
    }
}
