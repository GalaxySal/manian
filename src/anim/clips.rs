//! Hand-authored clips built from key poses (contact, passing, anticipation, follow-through).
//! Angles are degrees in rest-pose model axes; left-side values mirror to the right.

use super::{BONE_COUNT, Bone, Clip, ClipEvent, Key, quat_mirror};
use crate::math::{Quat, Vec3, vec3};

/// Hip-joint height above the root in `SitDrive`/`SitBench` at reference scale.
pub const SEATED_HIP_HEIGHT: f32 = 0.50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipId {
    Idle,
    Walk,
    Jog,
    Run,
    Sprint,
    TurnLeft,
    TurnRight,
    CrouchIdle,
    CrouchWalk,
    JumpStart,
    JumpAir,
    JumpLand,
    Fall,
    PistolAim,
    PistolRecoil,
    PistolReload,
    RifleAim,
    RifleRecoil,
    RifleReload,
    PunchCombo,
    HitFront,
    HitBack,
    DeathFront,
    DeathBack,
    EnterCar,
    ExitCar,
    SitDrive,
    SteerLeft,
    SteerRight,
    SitBench,
    PhoneCall,
    Smoke,
    Drink,
    HandsUp,
}

impl ClipId {
    pub const ALL: [ClipId; 34] = [
        ClipId::Idle,
        ClipId::Walk,
        ClipId::Jog,
        ClipId::Run,
        ClipId::Sprint,
        ClipId::TurnLeft,
        ClipId::TurnRight,
        ClipId::CrouchIdle,
        ClipId::CrouchWalk,
        ClipId::JumpStart,
        ClipId::JumpAir,
        ClipId::JumpLand,
        ClipId::Fall,
        ClipId::PistolAim,
        ClipId::PistolRecoil,
        ClipId::PistolReload,
        ClipId::RifleAim,
        ClipId::RifleRecoil,
        ClipId::RifleReload,
        ClipId::PunchCombo,
        ClipId::HitFront,
        ClipId::HitBack,
        ClipId::DeathFront,
        ClipId::DeathBack,
        ClipId::EnterCar,
        ClipId::ExitCar,
        ClipId::SitDrive,
        ClipId::SteerLeft,
        ClipId::SteerRight,
        ClipId::SitBench,
        ClipId::PhoneCall,
        ClipId::Smoke,
        ClipId::Drink,
        ClipId::HandsUp,
    ];

    /// Upright locomotion clips in increasing speed, for `anim::locomotion`.
    pub const LOCOMOTION: [ClipId; 4] = [ClipId::Walk, ClipId::Jog, ClipId::Run, ClipId::Sprint];
}

#[derive(Clone, Debug)]
pub struct ClipLibrary {
    pub clips: Vec<Clip>,
}

impl ClipLibrary {
    pub fn get(&self, id: ClipId) -> Option<&Clip> {
        self.clips.get(id as usize)
    }

    pub fn build() -> ClipLibrary {
        ClipLibrary { clips: ClipId::ALL.iter().map(|&id| build(id)).collect() }
    }
}

fn e(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_euler_yxz(y.to_radians(), x.to_radians(), z.to_radians())
}

fn aa(axis: Vec3, deg: f32) -> Quat {
    Quat::from_axis_angle(axis, deg.to_radians())
}

const ARM_DIR: Vec3 = vec3(-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2, 0.0);
const ELBOW_AXIS: Vec3 = vec3(std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2, 0.0);

#[derive(Clone, Debug)]
struct P {
    rot: [Quat; BONE_COUNT],
    pelvis: Vec3,
    root: Vec3,
    yaw: f32,
}

impl P {
    fn put(&mut self, b: Bone, q: Quat) {
        if let Some(r) = self.rot.get_mut(b.index()) {
            *r = q;
        }
    }

    fn side(mut self, left: bool, b: Bone, q: Quat) -> P {
        if left {
            self.put(b, q);
        } else {
            self.put(b.mirror(), quat_mirror(q));
        }
        self
    }

    /// Arm in left-side terms: forward swing, abduction from hanging, inward yaw, internal twist,
    /// elbow flexion.
    fn arm(self, left: bool, fwd: f32, abd: f32, inward: f32, tw: f32, elbow: f32) -> P {
        let up = e(fwd, -inward, 45.0 - abd) * aa(ARM_DIR, tw);
        self.side(left, Bone::UpperArmL, up).side(left, Bone::ForearmL, aa(ELBOW_AXIS, elbow))
    }

    fn hand(self, left: bool, flex: f32, pronate: f32, curl: f32, thumb: f32) -> P {
        self.side(left, Bone::HandL, aa(ARM_DIR, pronate) * aa(Vec3::Z, flex))
            .side(left, Bone::FingersL, aa(Vec3::Z, curl))
            .side(left, Bone::Fingers2L, aa(Vec3::Z, curl * 1.15))
            .side(left, Bone::ThumbL, aa(ARM_DIR, thumb * 0.6))
            .side(left, Bone::Thumb2L, aa(ARM_DIR, thumb * 0.4))
    }

    fn grip(self, left: bool) -> P {
        self.side(left, Bone::FingersL, aa(Vec3::Z, 75.0)).side(left, Bone::Fingers2L, aa(Vec3::Z, 85.0)).side(left, Bone::ThumbL, aa(ARM_DIR, 35.0))
    }

    fn clav(self, left: bool, up: f32, fwd: f32) -> P {
        self.side(left, Bone::ClavicleL, e(0.0, fwd, -up))
    }

    fn leg(self, left: bool, thigh: f32, abd: f32, knee: f32, foot: f32) -> P {
        self.side(left, Bone::ThighL, e(thigh, 0.0, -abd)).side(left, Bone::CalfL, e(knee, 0.0, 0.0)).side(left, Bone::FootL, e(foot, 0.0, 0.0))
    }

    fn toe(self, left: bool, deg: f32) -> P {
        self.side(left, Bone::ToeL, e(deg, 0.0, 0.0))
    }

    fn spine(mut self, pitch: f32, yaw: f32, roll: f32) -> P {
        for (b, w) in [(Bone::Spine1, 0.3), (Bone::Spine2, 0.35), (Bone::Chest, 0.35)] {
            self.put(b, e(pitch * w, yaw * w, roll * w));
        }
        self
    }

    fn head(mut self, pitch: f32, yaw: f32, roll: f32) -> P {
        self.put(Bone::Neck, e(pitch * 0.4, yaw * 0.4, roll * 0.4));
        self.put(Bone::Head, e(pitch * 0.6, yaw * 0.6, roll * 0.6));
        self
    }

    fn jaw(mut self, open: f32) -> P {
        self.put(Bone::Jaw, e(open, 0.0, 0.0));
        self
    }

    fn pel(mut self, x: f32, y: f32, z: f32, pitch: f32, yaw: f32, roll: f32) -> P {
        self.pelvis = vec3(x, y, z);
        self.put(Bone::Pelvis, e(pitch, yaw, roll));
        self
    }

    fn at(mut self, root: Vec3, yaw: f32) -> P {
        self.root = root;
        self.yaw = yaw.to_radians();
        self
    }

    fn mirrored(&self) -> P {
        let mut rot = self.rot;
        for b in Bone::ALL {
            let q = self.rot.get(b.mirror().index()).copied().unwrap_or(Quat::IDENTITY);
            if let Some(r) = rot.get_mut(b.index()) {
                *r = quat_mirror(q);
            }
        }
        P { rot, pelvis: vec3(-self.pelvis.x, self.pelvis.y, self.pelvis.z), root: self.root, yaw: self.yaw }
    }
}

fn rest() -> P {
    P { rot: [Quat::IDENTITY; BONE_COUNT], pelvis: Vec3::ZERO, root: Vec3::ZERO, yaw: 0.0 }
}

fn stand() -> P {
    rest()
        .arm(true, 4.0, 5.0, 0.0, 12.0, 14.0)
        .arm(false, 4.0, 5.0, 0.0, 12.0, 14.0)
        .hand(true, 8.0, 0.0, 18.0, 10.0)
        .hand(false, 8.0, 0.0, 18.0, 10.0)
        .leg(true, 0.0, 1.5, -2.0, 2.0)
        .leg(false, 0.0, 1.5, -2.0, 2.0)
}

fn seated() -> P {
    stand()
        .pel(0.0, SEATED_HIP_HEIGHT - 0.93, 0.05, -8.0, 0.0, 0.0)
        .leg(true, 88.0, 6.0, -82.0, 2.0)
        .leg(false, 88.0, 6.0, -82.0, 2.0)
        .spine(4.0, 0.0, 0.0)
}

fn clip(name: &'static str, looping: bool, speed: f32, keys: Vec<(f32, P)>, events: Vec<(f32, ClipEvent)>) -> Clip {
    let duration = keys.last().map_or(0.0, |k| k.0);
    let keys = keys.into_iter().map(|(time, p)| Key { time, rot: p.rot, pelvis: p.pelvis, root: p.root, yaw: p.yaw }).collect();
    Clip { name, duration, looping, speed, keys, events }
}

/// Looping clip: appends the first pose at `duration` with the root advanced by `travel`.
fn cycle(name: &'static str, duration: f32, speed: f32, mut keys: Vec<(f32, P)>, travel: Vec3, events: Vec<(f32, ClipEvent)>) -> Clip {
    if let Some(first) = keys.first().cloned() {
        let mut p = first.1;
        p.root += travel;
        keys.push((duration, p));
    }
    clip(name, true, speed, keys, events)
}

struct Gait {
    speed: f32,
    period: f32,
    /// Per half-cycle key: stance thigh, knee, foot; swing thigh, knee, foot; pelvis height; arm phase.
    table: [[f32; 8]; 4],
    lean: f32,
    arm: f32,
    elbow: f32,
    hip_yaw: f32,
    crouch: f32,
}

fn gait(name: &'static str, g: &Gait) -> Clip {
    let c = g.crouch;
    let mut half = Vec::new();
    for (k, row) in g.table.iter().enumerate() {
        let [st, sk, sf, wt, wk, wf, py, ap] = *row;
        let t = g.period * k as f32 / 8.0;
        let sway = if g.speed < 2.0 { 0.018 } else { 0.008 } * (1.0 - k as f32 / 4.0);
        let yaw = g.hip_yaw * (1.0 - k as f32 / 2.0);
        let p = rest()
            .pel(-sway, py - c * 0.33, 0.0, c * -6.0, -yaw, (1.0 - k as f32 / 2.0) * 2.0)
            .spine(g.lean - c * 22.0, yaw * 1.6, 0.0)
            .head(-g.lean * 0.6 + c * 14.0, -yaw * 0.8, 0.0)
            .leg(true, st + c * 50.0, 2.0, sk - c * 80.0, sf + c * 30.0)
            .leg(false, wt + c * 50.0, 2.0, wk - c * 80.0, wf + c * 30.0)
            .toe(true, if k == 3 { 20.0 } else { 0.0 })
            .arm(false, g.arm * ap + 4.0, 8.0, g.elbow * 0.15, 15.0, g.elbow + 10.0 * ap.max(0.0))
            .arm(true, -g.arm * ap + 4.0, 8.0, g.elbow * 0.15, 15.0, g.elbow + 10.0 * (-ap).max(0.0))
            .hand(true, 10.0, 0.0, if g.speed > 3.0 { 55.0 } else { 22.0 }, 20.0)
            .hand(false, 10.0, 0.0, if g.speed > 3.0 { 55.0 } else { 22.0 }, 20.0)
            .at(vec3(0.0, 0.0, -g.speed * t), 0.0);
        half.push((t, p));
    }
    let mut keys = half.clone();
    for (t, p) in &half {
        let tt = t + g.period * 0.5;
        keys.push((tt, p.mirrored().at(vec3(0.0, 0.0, -g.speed * tt), 0.0)));
    }
    let ev = vec![(0.0, ClipEvent::FootLeft), (g.period * 0.5, ClipEvent::FootRight)];
    cycle(name, g.period, g.speed, keys, vec3(0.0, 0.0, -g.speed * g.period), ev)
}

const WALK: [[f32; 8]; 4] = [
    [25.0, -4.0, 12.0, -15.0, -12.0, -18.0, -0.012, 1.0],
    [20.0, -16.0, 0.0, -10.0, -38.0, -25.0, -0.03, 0.6],
    [3.0, -6.0, 0.0, 18.0, -62.0, 8.0, 0.01, 0.0],
    [-10.0, -6.0, -8.0, 28.0, -30.0, 6.0, -0.004, -0.6],
];
const JOG: [[f32; 8]; 4] = [
    [28.0, -18.0, 4.0, -20.0, -40.0, -20.0, -0.02, 1.0],
    [8.0, -38.0, -4.0, 10.0, -100.0, 5.0, -0.05, 0.2],
    [-22.0, -18.0, -25.0, 40.0, -80.0, 8.0, -0.01, -0.8],
    [-12.0, -55.0, -15.0, 38.0, -45.0, 6.0, 0.02, -1.0],
];
const RUN: [[f32; 8]; 4] = [
    [35.0, -20.0, 4.0, -25.0, -55.0, -20.0, -0.02, 1.0],
    [10.0, -42.0, -5.0, 15.0, -115.0, 5.0, -0.055, 0.2],
    [-28.0, -15.0, -30.0, 50.0, -95.0, 10.0, -0.005, -0.8],
    [-15.0, -70.0, -15.0, 48.0, -55.0, 6.0, 0.03, -1.0],
];
const SPRINT: [[f32; 8]; 4] = [
    [42.0, -25.0, 0.0, -25.0, -70.0, -20.0, -0.03, 1.0],
    [15.0, -45.0, -5.0, 25.0, -125.0, 5.0, -0.065, 0.2],
    [-30.0, -15.0, -30.0, 65.0, -105.0, 10.0, -0.01, -0.8],
    [-18.0, -85.0, -15.0, 60.0, -60.0, 5.0, 0.03, -1.0],
];

fn pistol_aim() -> P {
    stand()
        .spine(-2.0, 18.0, 0.0)
        .head(-4.0, -16.0, 3.0)
        .clav(false, 4.0, -6.0)
        .clav(true, 2.0, -8.0)
        .arm(false, 82.0, 0.0, 26.0, 0.0, 6.0)
        .hand(false, -6.0, 0.0, 0.0, 0.0)
        .grip(false)
        .arm(true, 74.0, 0.0, 52.0, 30.0, 38.0)
        .hand(true, 10.0, -25.0, 70.0, 30.0)
        .leg(true, 8.0, 4.0, -8.0, 0.0)
        .leg(false, -6.0, 4.0, -6.0, 4.0)
}

fn rifle_aim() -> P {
    stand()
        .spine(-4.0, 30.0, 0.0)
        .head(-6.0, -24.0, 10.0)
        .clav(false, 8.0, -4.0)
        .arm(false, 40.0, 55.0, 15.0, 10.0, 105.0)
        .hand(false, 0.0, 0.0, 0.0, 0.0)
        .grip(false)
        .arm(true, 70.0, 10.0, 22.0, 35.0, 40.0)
        .hand(true, 5.0, -30.0, 60.0, 25.0)
        .leg(true, 10.0, 5.0, -10.0, 0.0)
        .leg(false, -8.0, 5.0, -8.0, 5.0)
}

fn guard() -> P {
    stand()
        .pel(0.0, -0.04, 0.0, 0.0, 12.0, 0.0)
        .spine(-6.0, -6.0, 0.0)
        .head(-8.0, -6.0, 0.0)
        .arm(true, 50.0, 10.0, 20.0, 25.0, 120.0)
        .arm(false, 40.0, 15.0, 20.0, 25.0, 130.0)
        .hand(true, 0.0, 30.0, 95.0, 50.0)
        .hand(false, 0.0, 30.0, 95.0, 50.0)
        .leg(true, 14.0, 6.0, -16.0, 2.0)
        .leg(false, -10.0, 6.0, -14.0, 8.0)
}

fn drive() -> P {
    seated().arm(true, 48.0, 14.0, 18.0, 30.0, 58.0).arm(false, 48.0, 14.0, 18.0, 30.0, 58.0).grip(true).grip(false).head(-2.0, 0.0, 0.0).leg(false, 82.0, 4.0, -70.0, -10.0)
}

fn reverse(name: &'static str, src: &Clip, events: Vec<(f32, ClipEvent)>) -> Clip {
    let d = src.duration;
    let (end_root, end_yaw) = src.keys.last().map_or((Vec3::ZERO, 0.0), |k| (k.root, k.yaw));
    let back = Quat::from_yaw(-end_yaw);
    let keys = src
        .keys
        .iter()
        .rev()
        .map(|k| Key { time: d - k.time, rot: k.rot, pelvis: k.pelvis, root: back.rotate(k.root - end_root), yaw: k.yaw - end_yaw })
        .collect();
    Clip { name, duration: d, looping: false, speed: 0.0, keys, events }
}

fn build(id: ClipId) -> Clip {
    use ClipEvent as E;
    let z = Vec3::ZERO;
    match id {
        ClipId::Idle => cycle(
            "idle",
            4.0,
            0.0,
            vec![
                (0.0, stand().pel(-0.012, 0.0, 0.0, 0.0, 0.0, 1.5).spine(0.0, 0.0, -1.0).head(1.0, 2.0, 0.0).leg(false, 2.0, 1.0, -7.0, 4.0)),
                (1.0, stand().pel(-0.010, -0.002, 0.0, 0.0, 0.0, 1.2).spine(1.6, 0.0, -1.0).head(0.0, -3.0, 0.0).leg(false, 2.0, 1.0, -6.0, 4.0)),
                (2.0, stand().pel(0.012, 0.0, 0.0, 0.0, 0.0, -1.5).spine(0.0, 0.0, 1.0).head(-2.0, -6.0, 1.0).leg(true, 2.0, 1.0, -7.0, 4.0)),
                (3.0, stand().pel(0.010, -0.002, 0.0, 0.0, 0.0, -1.2).spine(1.6, 0.0, 1.0).head(0.0, 4.0, 0.0).leg(true, 2.0, 1.0, -6.0, 4.0)),
            ],
            z,
            vec![],
        ),
        ClipId::Walk => gait("walk", &Gait { speed: 1.4, period: 1.1, table: WALK, lean: -3.0, arm: 16.0, elbow: 16.0, hip_yaw: 5.0, crouch: 0.0 }),
        ClipId::Jog => gait("jog", &Gait { speed: 3.2, period: 0.74, table: JOG, lean: -7.0, arm: 30.0, elbow: 75.0, hip_yaw: 6.0, crouch: 0.0 }),
        ClipId::Run => gait("run", &Gait { speed: 5.0, period: 0.66, table: RUN, lean: -10.0, arm: 40.0, elbow: 85.0, hip_yaw: 6.0, crouch: 0.0 }),
        ClipId::Sprint => gait("sprint", &Gait { speed: 7.0, period: 0.58, table: SPRINT, lean: -16.0, arm: 55.0, elbow: 90.0, hip_yaw: 7.0, crouch: 0.0 }),
        ClipId::CrouchWalk => {
            let t = WALK.map(|r| [r[0] * 0.7, r[1] * 0.6, r[2] * 0.5, r[3] * 0.7, r[4] * 0.8, r[5] * 0.5, r[6] * 0.5, r[7]]);
            gait("crouch_walk", &Gait { speed: 1.0, period: 1.2, table: t, lean: -4.0, arm: 10.0, elbow: 40.0, hip_yaw: 4.0, crouch: 1.0 })
        }
        ClipId::CrouchIdle => {
            let c = |br: f32, x: f32| {
                stand()
                    .pel(x, -0.33, 0.0, -6.0, 0.0, 0.0)
                    .spine(-24.0 + br, 0.0, 0.0)
                    .head(16.0, 0.0, 0.0)
                    .leg(true, 52.0, 6.0, -84.0, 32.0)
                    .leg(false, 46.0, 6.0, -78.0, 32.0)
                    .arm(true, 25.0, 10.0, 15.0, 20.0, 45.0)
                    .arm(false, 25.0, 10.0, 15.0, 20.0, 45.0)
            };
            cycle("crouch_idle", 3.0, 0.0, vec![(0.0, c(0.0, -0.005)), (1.5, c(2.0, 0.005))], z, vec![])
        }
        ClipId::TurnLeft | ClipId::TurnRight => {
            let s = if id == ClipId::TurnLeft { 1.0 } else { -1.0 };
            let lead = id == ClipId::TurnRight;
            let k = |yaw: f32, py: f32, hy: f32, lift: bool| {
                let p = stand().pel(0.0, -0.01, 0.0, 0.0, -s * py, 0.0).spine(0.0, s * py * 0.5, 0.0).head(0.0, s * hy, 0.0).at(z, s * yaw);
                if lift { p.leg(lead, 14.0, 2.0, -34.0, 10.0) } else { p }
            };
            let ev = vec![(0.3, if lead { E::FootLeft } else { E::FootRight }), (0.62, if lead { E::FootRight } else { E::FootLeft })];
            let keys = vec![(0.0, k(0.0, 0.0, 0.0, false)), (0.22, k(20.0, 18.0, 30.0, true)), (0.45, k(55.0, 12.0, 20.0, false)), (0.65, k(80.0, 4.0, 6.0, false).leg(!lead, 12.0, 2.0, -30.0, 8.0)), (0.9, k(90.0, 0.0, 0.0, false))];
            clip(if s > 0.0 { "turn_left" } else { "turn_right" }, false, 0.0, keys, ev)
        }
        ClipId::JumpStart => clip(
            "jump_start",
            false,
            0.0,
            vec![
                (0.0, stand()),
                (0.14, stand().pel(0.0, -0.14, 0.02, -8.0, 0.0, 0.0).spine(-18.0, 0.0, 0.0).leg(true, 40.0, 4.0, -70.0, 25.0).leg(false, 40.0, 4.0, -70.0, 25.0).arm(true, -30.0, 10.0, 0.0, 10.0, 20.0).arm(false, -30.0, 10.0, 0.0, 10.0, 20.0)),
                (0.3, stand().pel(0.0, 0.06, 0.0, 0.0, 0.0, 0.0).spine(-4.0, 0.0, 0.0).leg(true, 5.0, 2.0, -5.0, -30.0).leg(false, -5.0, 2.0, -8.0, -35.0).arm(true, 60.0, 20.0, 0.0, 10.0, 30.0).arm(false, 60.0, 20.0, 0.0, 10.0, 30.0)),
            ],
            vec![(0.26, E::Release)],
        ),
        ClipId::JumpAir => {
            let a = |k: f32| stand().spine(-3.0, 0.0, 0.0).leg(true, 30.0 + k, 4.0, -50.0, 0.0).leg(false, 15.0 - k, 4.0, -40.0, -5.0).arm(true, 35.0, 35.0 + k, 0.0, 10.0, 35.0).arm(false, 35.0, 35.0 - k, 0.0, 10.0, 35.0);
            cycle("jump_air", 0.8, 0.0, vec![(0.0, a(4.0)), (0.4, a(-4.0))], z, vec![])
        }
        ClipId::JumpLand => clip(
            "jump_land",
            false,
            0.0,
            vec![
                (0.0, stand().leg(true, 25.0, 4.0, -30.0, -10.0).leg(false, 20.0, 4.0, -30.0, -10.0).arm(true, 30.0, 30.0, 0.0, 10.0, 30.0).arm(false, 30.0, 30.0, 0.0, 10.0, 30.0)),
                (0.1, stand().pel(0.0, -0.2, 0.03, -10.0, 0.0, 0.0).spine(-20.0, 0.0, 0.0).head(10.0, 0.0, 0.0).leg(true, 55.0, 6.0, -90.0, 35.0).leg(false, 55.0, 6.0, -90.0, 35.0).arm(true, 20.0, 25.0, 0.0, 10.0, 40.0).arm(false, 20.0, 25.0, 0.0, 10.0, 40.0)),
                (0.45, stand()),
            ],
            vec![(0.05, E::Impact)],
        ),
        ClipId::Fall => {
            let f = |k: f32| stand().spine(6.0, 0.0, k * 0.2).head(10.0, 0.0, 0.0).leg(true, 30.0 + k, 6.0, -40.0 - k, 0.0).leg(false, 10.0 - k, 6.0, -30.0 + k, 0.0).arm(true, 60.0 + k, 70.0, 0.0, 0.0, 30.0).arm(false, 60.0 - k, 70.0, 0.0, 0.0, 30.0);
            cycle("fall", 1.0, 0.0, vec![(0.0, f(15.0)), (0.5, f(-15.0))], z, vec![])
        }
        ClipId::PistolAim => cycle("pistol_aim", 3.0, 0.0, vec![(0.0, pistol_aim()), (1.5, pistol_aim().spine(-1.0, 18.5, 0.3))], z, vec![]),
        ClipId::PistolRecoil => clip(
            "pistol_recoil",
            false,
            0.0,
            vec![(0.0, pistol_aim()), (0.05, pistol_aim().arm(false, 90.0, 0.0, 26.0, 0.0, 16.0).hand(false, -26.0, 0.0, 0.0, 0.0).grip(false).spine(1.0, 18.0, 0.0)), (0.25, pistol_aim())],
            vec![(0.0, E::Fire)],
        ),
        ClipId::PistolReload => {
            let low = |p: P| p.arm(false, 45.0, 0.0, 28.0, 0.0, 70.0).hand(false, -10.0, -20.0, 0.0, 0.0).grip(false).spine(-6.0, 10.0, 0.0).head(-18.0, -6.0, 0.0);
            let keys = vec![
                (0.0, pistol_aim()),
                (0.25, low(pistol_aim()).arm(true, 30.0, 0.0, 40.0, 20.0, 70.0)),
                (0.55, low(pistol_aim()).arm(true, -10.0, 15.0, 0.0, 10.0, 60.0).hand(true, 0.0, 0.0, 60.0, 30.0)),
                (0.95, low(pistol_aim()).arm(true, 35.0, 0.0, 42.0, 20.0, 75.0).hand(true, 10.0, -20.0, 60.0, 30.0)),
                (1.25, low(pistol_aim()).arm(true, 40.0, 0.0, 50.0, 30.0, 85.0).hand(true, 0.0, -40.0, 85.0, 40.0)),
                (1.6, pistol_aim()),
            ];
            clip("pistol_reload", false, 0.0, keys, vec![(0.3, E::MagOut), (1.0, E::MagIn), (1.3, E::Release)])
        }
        ClipId::RifleAim => cycle("rifle_aim", 3.0, 0.0, vec![(0.0, rifle_aim()), (1.5, rifle_aim().spine(-3.0, 30.5, 0.3))], z, vec![]),
        ClipId::RifleRecoil => clip(
            "rifle_recoil",
            false,
            0.0,
            vec![(0.0, rifle_aim()), (0.04, rifle_aim().spine(0.0, 28.0, 0.0).clav(false, 8.0, 6.0).head(-3.0, -24.0, 10.0)), (0.16, rifle_aim())],
            vec![(0.0, E::Fire)],
        ),
        ClipId::RifleReload => {
            let tilt = |p: P| p.spine(-8.0, 24.0, 0.0).head(-20.0, -16.0, 4.0).arm(false, 30.0, 40.0, 25.0, 10.0, 95.0).grip(false);
            let keys = vec![
                (0.0, rifle_aim()),
                (0.3, tilt(rifle_aim()).arm(true, 45.0, 5.0, 20.0, 30.0, 70.0).hand(true, 0.0, -10.0, 60.0, 30.0)),
                (0.7, tilt(rifle_aim()).arm(true, -5.0, 18.0, 0.0, 10.0, 55.0).hand(true, 0.0, 0.0, 70.0, 30.0)),
                (1.3, tilt(rifle_aim()).arm(true, 45.0, 5.0, 20.0, 30.0, 70.0).hand(true, 0.0, -10.0, 60.0, 30.0)),
                (1.6, tilt(rifle_aim()).arm(true, 55.0, 30.0, 10.0, 30.0, 95.0).hand(true, 0.0, -50.0, 80.0, 40.0)),
                (2.0, rifle_aim()),
            ];
            clip("rifle_reload", false, 0.0, keys, vec![(0.35, E::MagOut), (1.35, E::MagIn), (1.65, E::Release)])
        }
        ClipId::PunchCombo => {
            let jab = guard().arm(true, 88.0, 0.0, 12.0, 60.0, 6.0).spine(-8.0, 8.0, 0.0).pel(0.0, -0.04, -0.03, 0.0, 6.0, 0.0);
            let cross = guard().arm(false, 88.0, 0.0, 14.0, 60.0, 6.0).spine(-10.0, -30.0, 0.0).pel(0.0, -0.05, -0.05, 0.0, -14.0, 0.0).leg(false, -16.0, 6.0, -10.0, 20.0);
            let hook = guard().arm(true, 82.0, 70.0, 40.0, 0.0, 95.0).spine(-8.0, 32.0, 0.0).pel(0.0, -0.05, -0.02, 0.0, 18.0, 0.0);
            clip(
                "punch_combo",
                false,
                0.0,
                vec![(0.0, guard()), (0.16, jab), (0.38, guard()), (0.6, cross), (0.84, guard()), (1.05, hook), (1.4, guard())],
                vec![(0.16, E::Impact), (0.6, E::Impact), (1.05, E::Impact)],
            )
        }
        ClipId::HitFront | ClipId::HitBack => {
            let s = if id == ClipId::HitFront { 1.0 } else { -1.0 };
            let hit = stand().spine(14.0 * s, 6.0, 3.0).head(16.0 * s, -8.0, 4.0).pel(0.0, -0.03, 0.04 * s, 4.0 * s, 0.0, 0.0).arm(true, -10.0 * s, 25.0, 0.0, 10.0, 40.0).arm(false, -12.0 * s, 20.0, 0.0, 10.0, 35.0).leg(true, -8.0 * s, 4.0, -18.0, 6.0);
            clip(
                if s > 0.0 { "hit_front" } else { "hit_back" },
                false,
                0.0,
                vec![(0.0, stand()), (0.08, hit.clone()), (0.25, hit.at(vec3(0.0, 0.0, 0.18 * s), 0.0)), (0.55, stand().at(vec3(0.0, 0.0, 0.22 * s), 0.0))],
                vec![(0.0, E::Impact)],
            )
        }
        ClipId::DeathFront => clip(
            "death_front",
            false,
            0.0,
            vec![
                (0.0, stand()),
                (0.3, stand().pel(0.0, -0.25, -0.05, -10.0, 0.0, 0.0).spine(-25.0, 0.0, 0.0).head(-20.0, 0.0, 0.0).leg(true, 50.0, 4.0, -90.0, 20.0).leg(false, 40.0, 4.0, -80.0, 20.0).arm(true, 20.0, 20.0, 0.0, 10.0, 30.0).arm(false, 15.0, 20.0, 0.0, 10.0, 30.0)),
                (0.7, stand().pel(0.0, -0.6, -0.4, -60.0, 0.0, 0.0).spine(-10.0, 0.0, 0.0).head(10.0, 0.0, 0.0).leg(true, 40.0, 6.0, -60.0, -20.0).leg(false, 30.0, 6.0, -50.0, -20.0).arm(true, 80.0, 30.0, 0.0, 10.0, 40.0).arm(false, 70.0, 30.0, 0.0, 10.0, 40.0).at(vec3(0.0, 0.0, -0.3), 0.0)),
                (1.1, stand().pel(0.0, -0.78, -0.55, -88.0, 0.0, 6.0).spine(2.0, 0.0, 0.0).head(20.0, 30.0, 0.0).leg(true, 4.0, 10.0, -12.0, -40.0).leg(false, 0.0, 6.0, -30.0, -40.0).arm(true, 150.0, 50.0, 0.0, 20.0, 50.0).arm(false, 40.0, 30.0, 0.0, 20.0, 20.0).at(vec3(0.0, 0.0, -0.5), 0.0)),
                (1.6, stand().pel(0.0, -0.8, -0.55, -90.0, 0.0, 6.0).spine(4.0, 0.0, 0.0).head(24.0, 34.0, 0.0).leg(true, 2.0, 10.0, -14.0, -45.0).leg(false, 0.0, 6.0, -32.0, -45.0).arm(true, 150.0, 55.0, 0.0, 20.0, 55.0).arm(false, 36.0, 30.0, 0.0, 20.0, 20.0).at(vec3(0.0, 0.0, -0.5), 0.0)),
            ],
            vec![(1.05, E::Impact)],
        ),
        ClipId::DeathBack => clip(
            "death_back",
            false,
            0.0,
            vec![
                (0.0, stand()),
                (0.25, stand().pel(0.0, -0.08, 0.06, 10.0, 0.0, 0.0).spine(15.0, 0.0, 0.0).head(20.0, 0.0, 0.0).arm(true, -20.0, 40.0, 0.0, 10.0, 30.0).arm(false, -15.0, 40.0, 0.0, 10.0, 30.0).leg(true, 15.0, 4.0, -30.0, 10.0)),
                (0.6, stand().pel(0.0, -0.5, 0.35, 45.0, 0.0, 0.0).spine(15.0, 0.0, 0.0).head(10.0, 0.0, 0.0).leg(true, 70.0, 8.0, -80.0, 0.0).leg(false, 55.0, 8.0, -70.0, 0.0).arm(true, 30.0, 70.0, 0.0, 10.0, 40.0).arm(false, 30.0, 70.0, 0.0, 10.0, 40.0).at(vec3(0.0, 0.0, 0.25), 0.0)),
                (1.0, stand().pel(0.0, -0.8, 0.6, 88.0, 0.0, -4.0).spine(0.0, 0.0, 0.0).head(-10.0, -25.0, 0.0).leg(true, 20.0, 10.0, -30.0, 0.0).leg(false, 4.0, 8.0, -6.0, 10.0).arm(true, 10.0, 80.0, 0.0, 10.0, 30.0).arm(false, 0.0, 60.0, 0.0, 10.0, 20.0).at(vec3(0.0, 0.0, 0.4), 0.0)),
                (1.5, stand().pel(0.0, -0.82, 0.6, 90.0, 0.0, -4.0).spine(2.0, 0.0, 0.0).head(-12.0, -30.0, 0.0).leg(true, 16.0, 12.0, -26.0, 4.0).leg(false, 2.0, 8.0, -4.0, 12.0).arm(true, 6.0, 84.0, 0.0, 10.0, 34.0).arm(false, -2.0, 64.0, 0.0, 10.0, 24.0).at(vec3(0.0, 0.0, 0.4), 0.0)),
            ],
            vec![(0.95, E::Impact)],
        ),
        ClipId::EnterCar => enter_car(),
        ClipId::ExitCar => reverse("exit_car", &enter_car(), vec![(0.3, E::DoorOpen), (0.9, E::Release), (1.9, E::DoorClose)]),
        ClipId::SitDrive => cycle("sit_drive", 4.0, 0.0, vec![(0.0, drive()), (2.0, drive().spine(5.5, 0.0, 0.0).head(-1.0, 3.0, 0.0))], z, vec![]),
        ClipId::SteerLeft => clip("steer_left", true, 0.0, vec![(0.0, steer(1.0)), (1.0, steer(1.0))], vec![]),
        ClipId::SteerRight => clip("steer_right", true, 0.0, vec![(0.0, steer(-1.0)), (1.0, steer(-1.0))], vec![]),
        ClipId::SitBench => {
            let b = |hy: f32, br: f32| {
                seated()
                    .spine(-4.0 + br, 0.0, 0.0)
                    .head(-6.0, hy, 0.0)
                    .leg(true, 80.0, 8.0, -72.0, 0.0)
                    .leg(false, 84.0, 10.0, -86.0, 6.0)
                    .arm(true, 30.0, 6.0, 10.0, 30.0, 40.0)
                    .arm(false, 30.0, 6.0, 10.0, 30.0, 40.0)
                    .hand(true, 20.0, 40.0, 30.0, 10.0)
                    .hand(false, 20.0, 40.0, 30.0, 10.0)
            };
            cycle("sit_bench", 8.0, 0.0, vec![(0.0, b(0.0, 0.0)), (2.0, b(0.0, 1.5)), (3.5, b(35.0, 0.0)), (5.0, b(30.0, 1.5)), (6.5, b(-10.0, 0.0))], z, vec![])
        }
        ClipId::PhoneCall => {
            let p = |hy: f32, jaw: f32, x: f32| {
                stand()
                    .pel(x, 0.0, 0.0, 0.0, 0.0, -x * 80.0)
                    .head(-4.0, hy, 6.0)
                    .jaw(jaw)
                    .arm(false, 30.0, 32.0, 40.0, 10.0, 145.0)
                    .hand(false, 30.0, 70.0, 45.0, 30.0)
                    .arm(true, 12.0, 8.0, 30.0, 40.0, 70.0)
            };
            cycle("phone_call", 4.0, 0.0, vec![(0.0, p(4.0, 0.0, 0.01)), (1.0, p(-6.0, 6.0, 0.012)), (2.0, p(-10.0, 0.0, -0.01)), (3.0, p(2.0, 5.0, -0.012))], z, vec![])
        }
        ClipId::Smoke => {
            let down = |x: f32| stand().pel(x, 0.0, 0.0, 0.0, 0.0, -x * 80.0).arm(false, 18.0, 10.0, 25.0, 30.0, 85.0).hand(false, 25.0, 50.0, 30.0, 20.0).arm(true, 4.0, 4.0, 0.0, 10.0, 14.0);
            let up = stand().arm(false, 25.0, 25.0, 55.0, 20.0, 140.0).hand(false, 30.0, 60.0, 30.0, 20.0).head(4.0, 0.0, 0.0).arm(true, 4.0, 4.0, 0.0, 10.0, 14.0);
            let keys = vec![(0.0, down(0.01)), (1.3, down(0.01)), (1.8, up.clone()), (2.5, up.head(10.0, 0.0, 0.0)), (3.1, down(0.0)), (4.6, down(-0.01).hand(false, 45.0, 50.0, 30.0, 20.0)), (5.0, down(-0.01))];
            cycle("smoke", 7.0, 0.0, keys, z, vec![(1.9, E::Seated), (5.0, E::Release)])
        }
        ClipId::Drink => {
            let down = stand().arm(false, 20.0, 8.0, 25.0, 25.0, 80.0).hand(false, 10.0, 30.0, 70.0, 40.0);
            let up = stand().arm(false, 40.0, 20.0, 50.0, 10.0, 140.0).hand(false, -20.0, 30.0, 70.0, 40.0).head(20.0, 0.0, 0.0).spine(6.0, 0.0, 0.0);
            cycle("drink", 6.0, 0.0, vec![(0.0, down.clone()), (1.6, down.clone()), (2.2, up.clone()), (3.0, up), (3.6, down)], z, vec![])
        }
        ClipId::HandsUp => {
            let h = |k: f32| stand().arm(true, 10.0, 150.0 + k, 0.0, -60.0, 70.0).arm(false, 10.0, 150.0 - k, 0.0, -60.0, 70.0).hand(true, -10.0, 0.0, 5.0, 0.0).hand(false, -10.0, 0.0, 5.0, 0.0).head(-6.0, 0.0, 0.0);
            cycle("hands_up", 2.0, 0.0, vec![(0.0, h(2.0)), (1.0, h(-2.0))], z, vec![])
        }
    }
}

fn steer(s: f32) -> P {
    drive().arm(true, 48.0 + 18.0 * s, 14.0 - 6.0 * s, 18.0, 30.0, 58.0 + 14.0 * s).arm(false, 48.0 - 18.0 * s, 14.0 + 6.0 * s, 18.0, 30.0, 58.0 - 14.0 * s).spine(4.0, 4.0 * s, -2.0 * s).head(-2.0, 6.0 * s, 0.0)
}

/// Driver side is the vehicle's left. Starts beside the door facing forward (-Z), ends seated
/// facing forward with the root 0.55 m to the right and 0.1 m back.
fn enter_car() -> Clip {
    use ClipEvent as E;
    let keys = vec![
        (0.0, stand()),
        (0.35, stand().spine(-6.0, -20.0, 0.0).head(-6.0, -30.0, 0.0).arm(false, 40.0, 30.0, 0.0, 30.0, 50.0).grip(false)),
        (0.7, stand().spine(-4.0, -30.0, 0.0).head(0.0, -20.0, 0.0).arm(false, 20.0, 50.0, 0.0, 30.0, 40.0).leg(true, 10.0, 2.0, -10.0, 0.0).at(vec3(-0.05, 0.0, 0.25), 0.0)),
        (1.1, stand().pel(0.0, -0.2, 0.0, -10.0, 0.0, 0.0).spine(-25.0, -10.0, 0.0).head(-10.0, 0.0, 0.0).leg(false, 70.0, 10.0, -80.0, 0.0).leg(true, 20.0, 4.0, -40.0, 10.0).arm(false, 30.0, 30.0, 0.0, 20.0, 60.0).arm(true, 40.0, 10.0, 0.0, 20.0, 50.0).at(vec3(0.25, 0.0, 0.2), -60.0)),
        (1.5, seated().spine(-10.0, 0.0, 0.0).leg(true, 70.0, 20.0, -60.0, 0.0).arm(true, 30.0, 40.0, 0.0, 20.0, 40.0).at(vec3(0.5, 0.0, 0.12), -10.0)),
        (1.85, drive().arm(true, 40.0, 60.0, 0.0, 20.0, 30.0).spine(0.0, 20.0, 0.0).head(0.0, 40.0, 0.0).at(vec3(0.55, 0.0, 0.1), 0.0)),
        (2.2, drive().at(vec3(0.55, 0.0, 0.1), 0.0)),
    ];
    clip("enter_car", false, 0.0, keys, vec![(0.35, E::DoorOpen), (1.5, E::Seated), (1.95, E::DoorClose)])
}
