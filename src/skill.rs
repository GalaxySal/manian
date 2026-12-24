//! What Selim gets better at by doing it. Nothing fades, nothing is owed, and the story never asks for any of it.
use crate::agents::Role;
use crate::audio::{self, Snd};
use crate::cars::{self, SPECS};
use crate::config::{Act, Input, Settings};
use crate::game::{Buy, Game, Item, two_wheels};
use crate::icons::icon;
use crate::interior::Fit;
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::phone::Sheet;
use crate::render::Object;
use crate::tex;
use crate::ui::{Col, Font, INK, OXIDE, PAPER, Ui, fade, tr};
use std::collections::BTreeMap;
use std::rc::Rc;

pub const COUNT: usize = 7;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skill {
    Wind,
    Power,
    Driving,
    Heavy,
    Aim,
    Repair,
    Fight,
}
struct About {
    skill: Skill,
    name: [&'static str; 2],
    how: [&'static str; 2],
    gain: [&'static str; 2],
    sign: char,
    tone: Col,
}
const ABOUT: [About; COUNT] = [
    About {
        skill: Skill::Wind,
        name: ["Kondisyon", "Stamina"],
        how: ["Koşarak, yüzerek ve pedal çevirerek", "By running, swimming and cycling"],
        gain: ["Nefesin daha uzun yetiyor.", "Your breath lasts longer."],
        sign: icon::HEART,
        tone: [190, 76, 66, 255],
    },
    About {
        skill: Skill::Power,
        name: ["Güç", "Strength"],
        how: ["Koli taşıyarak, parktaki barfikste", "By carrying boxes, on the bar in the park"],
        gain: ["Yük sana daha hafif geliyor.", "Loads feel lighter."],
        sign: icon::WEIGHT,
        tone: [150, 96, 58, 255],
    },
    About {
        skill: Skill::Driving,
        name: ["Sürüş", "Driving"],
        how: ["Çarpmadan gidilen her kilometrede", "With every kilometre driven cleanly"],
        gain: ["Kayan arabayı daha kolay topluyorsun.", "You catch a sliding car more easily."],
        sign: icon::WHEEL,
        tone: [48, 98, 148, 255],
    },
    About {
        skill: Skill::Heavy,
        name: ["Ağır vasıta", "Heavy vehicles"],
        how: ["Kamyon, otobüs ve traktör kullanarak", "By driving lorries, buses and tractors"],
        gain: ["Büyük araca daha çok hâkimsin.", "You have a better feel for big vehicles."],
        sign: icon::LORRY,
        tone: [176, 116, 34, 255],
    },
    About {
        skill: Skill::Aim,
        name: ["Atıcılık", "Marksmanship"],
        how: ["Av bayiindeki atış hattında", "On the shooting lane at the gun shop"],
        gain: ["Elin daha az sallanıyor.", "Your hand is steadier."],
        sign: icon::TARGET,
        tone: [84, 92, 104, 255],
    },
    About {
        skill: Skill::Repair,
        name: ["Tamircilik", "Repairs"],
        how: ["Hasarlı aracını yolda onararak", "By mending your own car on the road"],
        gain: ["Yolda daha çok şey onarabiliyorsun, tamirci de indirim yapıyor.", "You can mend more on the road, and the garage charges less."],
        sign: icon::WRENCH,
        tone: [66, 126, 92, 255],
    },
    About {
        skill: Skill::Fight,
        name: ["Yakın dövüş", "Martial arts"],
        how: ["Spor kulübünde ders alarak", "By taking lessons at a sports club"],
        gain: ["Vuruşun ve dengen daha sağlam.", "Your blows and your balance are firmer."],
        sign: icon::FIST,
        tone: [120, 72, 126, 255],
    },
];
/// Experience at which each of the five steps begins.
const STEPS: [f32; 5] = [0.0, 100.0, 300.0, 700.0, 1500.0];
const TITLES: [[&str; 2]; 5] = [["Acemi", "Novice"], ["Alışkın", "Used to it"], ["İyi", "Good"], ["Usta", "Skilled"], ["Uzman", "Expert"]];
/// What the top step is worth.
const BEST: f32 = 0.25;
/// Metres without a knock before driving counts as clean.
const CLEAN: f32 = 250.0;

fn step_of(xp: f32) -> usize {
    STEPS.iter().rposition(|s| xp >= *s).unwrap_or(0)
}
/// How far along all five steps, from nought to one, without jumps between them.
fn worth(xp: f32) -> f32 {
    let k = step_of(xp);
    let next = STEPS.get(k + 1).map_or(0.0, |n| (xp - STEPS.at(k)) / (n - STEPS.at(k)));
    (k as f32 + next) / (STEPS.len() - 1) as f32
}

/// Selim on the bar in the park.
struct Hang {
    at: V3,
    yaw: f32,
    /// Where in the pull he is, nought hanging and one chin over the bar, and whether he is on the way up.
    up: f32,
    rising: bool,
    count: u32,
}
/// Ten rounds on the lane of the gun shop.
struct Round {
    stand: V3,
    mark: V3,
    back: V3,
    left: u32,
    holes: Vec<V2>,
    score: u32,
    /// What he had before the shop lent him its pistol: weapon in hand, whether he owns one, magazine and spare rounds.
    was: (usize, bool, u32, u32),
    over: f32,
}
#[derive(Default)]
pub struct Skills {
    xp: [f32; COUNT],
    clean: f32,
    hang: Option<Hang>,
    round: Option<Round>,
    /// The car under repair, and the time until the next turn of the spanner.
    mending: Option<(u32, f32)>,
}
/// The pistol the shop lends, the rounds of a go, and what they cost.
const LENT: usize = 1;
const ROUNDS: u32 = 10;
pub const LANE_FEE: i64 = 60;
/// Half the width of the paper target, and of one of its rings.
const PAPER_R: f32 = 0.25;
const RING: f32 = 0.025;
/// Height of the bar in the park, and how far off the ground he hangs from it.
pub const BAR: f32 = 2.3;
const HUNG: f32 = 0.2;

impl Game {
    /// What a skill adds, from nothing to a quarter.
    pub fn edge(&self, s: Skill) -> f32 {
        worth(self.skills.xp.at(s as usize)) * BEST
    }
    pub fn learn(&mut self, s: Skill, xp: f32) {
        let was = self.skills.xp.at(s as usize);
        let now = (was + xp.max(0.0)).min(STEPS[4]);
        put(&mut self.skills.xp, s as usize, now);
        if step_of(now) > step_of(was) {
            let (a, t) = (&ABOUT.iter().find(|a| a.skill == s).unwrap_or(&ABOUT[0]), TITLES.at(step_of(now)));
            self.note(format!("{}: {}. {}", tr(a.name[0], a.name[1]), tr(t[0], t[1]), tr(a.gain[0], a.gain[1])));
            audio::ui(Snd::Tick);
        }
    }
    /// Counts the metres of a drive; after a knock they only count again once he has driven a while.
    pub fn drove(&mut self, kind: usize, metres: f32) {
        if kind == cars::BIKE {
            return self.learn(Skill::Wind, metres * 0.02);
        }
        self.skills.clean += metres;
        if self.skills.clean > CLEAN {
            let big = matches!(kind, cars::TRUCK | cars::BUS | cars::TRACTOR | cars::LIGHT | cars::HEAVY | cars::RIG);
            self.learn(if big { Skill::Heavy } else { Skill::Driving }, metres * if big { 0.03 } else { 0.015 });
        }
    }
    pub fn knocked(&mut self) {
        self.skills.clean = 0.0;
    }
    /// How well a car of this kind is held in a slide.
    pub fn hold_of(&self, kind: usize) -> f32 {
        self.edge(if matches!(kind, cars::TRUCK | cars::BUS | cars::TRACTOR | cars::LIGHT | cars::HEAVY | cars::RIG) { Skill::Heavy } else { Skill::Driving }) / BEST
    }

    // The bar in the park.
    pub fn hanging(&self) -> bool {
        self.skills.hang.is_some()
    }
    /// Offers the bar he stands under; true when it takes the key.
    pub fn at_bar(&mut self, key: &str, hit: bool) -> bool {
        let me = self.me.pos;
        let Some((at, yaw)) = self.streamer.around(me.xz(), 1).flat_map(|t| &t.bars).find(|b| (b.0 - me).xz().len() < 1.0).copied() else { return false };
        self.prompt = Some(format!("{key}  {}", tr("Barfiks çek", "Do pull-ups")));
        if hit {
            // He faces the way he came from.
            let yaw = if heading(yaw).dot(heading(self.me.look.x)) < 0.0 { yaw + PI } else { yaw };
            self.skills.hang = Some(Hang { at, yaw, up: 0.0, rising: false, count: 0 });
            self.me.weapon = 0;
            self.me.anim.crouch = 0.0;
            audio::play(Snd::Metal, at + UP * BAR, 0.25);
        }
        true
    }
    pub fn run_bar(&mut self, input: &Input, set: &Settings, dt: f32) {
        let breath = self.me.breath;
        let edge = self.edge(Skill::Power);
        let Some(h) = &mut self.skills.hang else { return };
        let ready = !h.rising && h.up < 0.08;
        let mut done = false;
        if input.pressed(set, Act::Jump) && ready && breath > 0.14 {
            h.rising = true;
            self.me.breath -= 0.13 * (1.0 - edge);
        }
        if h.rising {
            h.up += dt / lerp(1.15, 0.7, breath);
            if h.up >= 1.0 {
                (h.up, h.rising, h.count, done) = (1.0, false, h.count + 1, true);
            }
        } else {
            h.up = (h.up - dt / 0.85).max(0.0);
            self.me.breath = (self.me.breath + dt * 0.035).min(1.0);
        }
        let (at, yaw, count) = (h.at, h.yaw, h.count);
        let rise = HUNG + 0.5 * smooth(0.0, 1.0, h.up);
        let a = &mut self.me.anim;
        a.step(V2::default(), dt);
        a.air = 1.0;
        a.grab = 1.0;
        a.reach = v3(0.0, BAR - rise, -0.06);
        a.face.effort = h.up;
        (self.me.pos, self.me.yaw, self.me.vel) = (at + UP * rise, yaw, V3::default());
        let keys = [set.key(Act::Jump), set.key(Act::Use)].map(crate::config::key_name);
        let word = if breath > 0.14 { tr("Kendini çek", "Pull up") } else { tr("Biraz soluklan", "Catch your breath") };
        self.prompt = Some(format!("{}  {word}  {count}    {}  {}", keys[0], keys[1], tr("Bırak", "Let go")));
        if done {
            self.learn(Skill::Power, 4.0);
        }
        if input.pressed(set, Act::Use) || input.pressed(set, Act::Enter) || self.me.hp <= 0.0 {
            self.skills.hang = None;
            (self.me.anim.grab, self.me.anim.air) = (0.0, 0.0);
            self.me.pos.y = self.me.ground.max(at.y);
            audio::play(Snd::StepSoft, at, 0.6);
        }
    }

    // The lane at the gun shop.
    pub fn lane_offer(&self) -> Option<Item> {
        self.room.as_ref()?.fixtures.iter().any(|f| f.kind == Fit::Lane).then(|| Item { name: ["Atış hattı, 10 mermi".into(), "Shooting lane, 10 rounds".into()], price: LANE_FEE, act: Buy::Lane })
    }
    pub fn on_range(&self) -> bool {
        self.skills.round.is_some()
    }
    pub fn pay_lane(&mut self) {
        if self.me.money < LANE_FEE {
            self.note(tr("Paran yetmiyor.", "Not enough money."));
            return;
        }
        self.me.money -= LANE_FEE;
        audio::ui(Snd::Cash);
        self.take_lane();
    }
    /// Sets him up at the lane with the shop's pistol; the fee has been paid.
    fn take_lane(&mut self) {
        self.shop = None;
        let Some((stand, mark, back)) = self.room.as_ref().and_then(|r| r.fixtures.iter().find(|f| f.kind == Fit::Lane).map(|f| (r.frame.point(f.pos.xz().at(0.0)), r.frame.point(f.lamp), r.frame.z)))
        else {
            return;
        };
        let m = &mut self.me;
        let was = (m.weapon, m.owned.at(LENT), m.clip.at(LENT), m.ammo.at(LENT));
        put(&mut m.owned, LENT, true);
        put(&mut m.clip, LENT, ROUNDS);
        put(&mut m.ammo, LENT, 0);
        (m.weapon, m.reload) = (LENT, 0.0);
        m.pos = stand;
        m.look = v2(yaw_of(-back), 0.0);
        self.skills.round = Some(Round { stand, mark, back, left: ROUNDS, holes: Vec::new(), score: 0, was, over: 0.0 });
        audio::play(Snd::Reload, stand + UP, 0.7);
    }
    /// A shot on the lane goes into the paper and nowhere else; true when it was one.
    pub fn on_lane(&mut self, from: V3, dir: V3) -> bool {
        let Some(r) = &mut self.skills.round else { return false };
        let along = dir.dot(-r.back);
        let hit = if along > 0.2 { from + dir * ((r.mark - from).dot(-r.back) / along) } else { from - UP * 9.0 };
        let d = hit - r.mark;
        let p = v2(d.dot(r.back.cross(UP)), d.y);
        r.left = r.left.saturating_sub(1);
        let points = (10.0 - (p.len() / RING).floor()).max(0.0) as u32;
        if p.x.abs() < PAPER_R && p.y.abs() < PAPER_R {
            r.holes.push(p);
        }
        r.score += points;
        true
    }
    pub fn run_lane(&mut self, dt: f32) {
        let Some(r) = &mut self.skills.round else { return };
        let away = self.room.is_none() || (self.me.pos - r.stand).xz().len() > 1.5 || self.me.weapon != LENT || self.me.hp <= 0.0;
        if r.left == 0 {
            r.over += dt;
        }
        if !away && r.over < 2.4 {
            return;
        }
        let (score, fired, was) = (r.score, ROUNDS - r.left, r.was);
        self.skills.round = None;
        (self.me.owned, self.me.clip, self.me.ammo) = self.returned(was);
        self.me.weapon = was.0;
        if fired > 0 {
            self.note(format!("{} {score}/{}", tr("Atış puanı:", "Your score:"), ROUNDS * 10));
            self.learn(Skill::Aim, score as f32 * 0.4);
        }
    }
    fn returned(&self, (_, had, clip, spare): (usize, bool, u32, u32)) -> ([bool; 7], [u32; 7], [u32; 7]) {
        let (mut o, mut c, mut a) = (self.me.owned, self.me.clip, self.me.ammo);
        put(&mut o, LENT, had);
        put(&mut c, LENT, clip);
        put(&mut a, LENT, spare);
        (o, c, a)
    }
    pub fn own_weapon(&self) -> usize {
        self.skills.round.as_ref().map_or(self.me.weapon, |r| r.was.0)
    }
    /// The arms that are really his, for the save.
    pub fn own_arms(&self) -> ([bool; 7], [u32; 7], [u32; 7]) {
        self.skills.round.as_ref().map_or((self.me.owned, self.me.clip, self.me.ammo), |r| self.returned(r.was))
    }

    // Under the bonnet.
    /// How far he can bring a car back by himself.
    fn mends_to(&self) -> f32 {
        50.0 + 10.0 * step_of(self.skills.xp.at(Skill::Repair as usize)) as f32
    }
    /// Offers a repair in front of a damaged car of his; true when it takes the key.
    pub fn mend(&mut self, key: &str, hit: bool, dt: f32) -> bool {
        let (me, most) = (self.me.pos, self.mends_to());
        let hood = |c: &crate::phys::Car| c.xf().point(v3(0.0, 0.85, -SPECS.get(c.kind).map_or(2.0, |s| s.l * 0.5)));
        let near = self.cars.iter().find(|u| {
            let c = &u.car;
            u.touched && matches!(u.role, Role::Player | Role::Loose | Role::Parked) && !c.dead() && c.burning <= 0.0 && c.vel.len() < 0.3 && !two_wheels(c.kind) && (hood(c) - me).xz().len() < 1.1
        });
        let Some((id, health, at)) = near.map(|u| (u.car.id, u.car.health, hood(&u.car))) else {
            self.leave_hood();
            return false;
        };
        let busy = self.skills.mending.is_some_and(|m| m.0 == id);
        if self.me.vel.xz().len() > 0.5 && busy {
            self.leave_hood();
            return false;
        }
        if busy {
            let (gain, left) = (dt * 5.0, self.skills.mending.map_or(0.0, |m| m.1) - dt);
            if let Some(u) = self.cars.iter_mut().find(|u| u.car.id == id) {
                u.car.health = (health + gain).min(most);
            }
            self.learn(Skill::Repair, gain * 1.2);
            if left <= 0.0 {
                audio::vary(Snd::Metal, at, 0.22, 1.5 + self.rng.f() * 0.5);
            }
            self.skills.mending = (health + gain < most).then_some((id, if left <= 0.0 { self.rng.range(0.5, 1.1) } else { left }));
            let turn = self.age * 5.0;
            self.clips.grip = (0.2, at + v3(turn.sin() * 0.05, 0.06 + turn.cos() * 0.04, 0.0));
            self.prompt = Some(format!("{}  %{:.0}", tr("Onarılıyor", "Mending"), health));
            if self.skills.mending.is_none() {
                self.leave_hood();
                self.note(tr("Yola çıkacak kadar toparladın. Gerisi tamircinin işi.", "It will get you home. The rest is for the garage."));
            }
            return true;
        }
        if health > most - 3.0 {
            return false;
        }
        self.prompt = Some(format!("{key}  {}  %{health:.0}", tr("Motoru onar", "Mend the engine")));
        if hit {
            self.skills.mending = Some((id, 0.3));
            audio::play(Snd::Door, at, 0.5);
        }
        true
    }
    fn leave_hood(&mut self) {
        self.skills.mending = None;
    }

    pub fn draw_holes(&self, out: &mut Vec<Object>) {
        if let Some(r) = &self.skills.round {
            let f = Xf { x: r.back.cross(UP), y: UP, z: r.back, t: r.mark };
            for h in &r.holes {
                out.push(Object {
                    mesh: self.guide.clone(),
                    xf: Xf { t: f.point(v3(h.x, h.y, 0.008)), ..f }.scaled(v3(0.011, 0.011, 0.002)),
                    tint: [0.03, 0.03, 0.03, 0.1],
                    shadow: false,
                    emissive: 0.0,
                });
            }
        }
    }
    /// How quickly the wheel turns while backing a trailer: gently, until he has learnt it.
    pub fn slow_hand(&self) -> f32 {
        let new = step_of(self.skills.xp.at(Skill::Heavy as usize)) < 2;
        if new && self.road.assist && self.trailer_of(self.riding.unwrap_or(0)).is_some() { 0.55 } else { 1.0 }
    }
    /// Where the wheels of a lorry will go in reverse, once he has a feel for it.
    pub fn draw_track(&self, out: &mut Vec<Object>) {
        let Some(c) = self.riding_car().map(|u| &u.car) else { return };
        let trailer = self.trailer_of(c.id).map(|t| &t.car);
        let able = trailer.is_some() || step_of(self.skills.xp.at(Skill::Heavy as usize)) > 0;
        let Some(s) = SPECS.get(c.kind).filter(|_| matches!(c.kind, cars::TRUCK | cars::BUS | cars::LIGHT | cars::HEAVY | cars::RIG) && able && self.road.assist) else { return };
        if c.ctrl.throttle > -0.05 && c.speed() > -0.15 {
            return;
        }
        // Rolls the car backwards on the lock it has now.
        let (mut yaw, mut at) = (c.yaw, c.pos.xz());
        let bend = c.steer.tan() / s.base;
        if let Some((t, ts)) = trailer.and_then(|t| Some((t, SPECS.get(t.kind)?))) {
            let mut tail = t.yaw;
            for k in 0..22 {
                let end = at - heading(yaw).xz() * crate::semi::FIFTH.z - heading(tail).xz() * (ts.l - ts.over);
                for side in [-1.0, 1.0] {
                    let q = end + heading(tail + PI * 0.5).xz() * (side * ts.w * 0.52);
                    let tint = if k < 4 { [0.8, 0.16, 0.08, 1.0] } else { [0.95, 0.72, 0.16, 1.0] };
                    let y = self.world.ground(q).0 + 0.03;
                    out.push(Object { mesh: self.guide.clone(), xf: Xf::yaw(tail, q.at(y)).scaled(v3(0.07, 0.006, 0.2)), tint, shadow: false, emissive: 0.85 - k as f32 * 0.022 });
                }
                at -= heading(yaw).xz() * 0.55;
                yaw += bend * 0.55;
                tail += 0.55 * wrap_angle(tail - yaw).sin() / ts.base;
            }
            return;
        }
        for k in 0..14 {
            for side in [-1.0, 1.0] {
                let q = at - heading(yaw).xz() * (s.l * 0.5) + heading(yaw + PI * 0.5).xz() * (side * s.w * 0.52);
                let near = 1.0 - k as f32 / 14.0;
                let tint = if k < 3 { [0.8, 0.16, 0.08, 1.0] } else { [0.95, 0.72, 0.16, 1.0] };
                let y = self.world.ground(q).0 + 0.03;
                out.push(Object { mesh: self.guide.clone(), xf: Xf::yaw(yaw, q.at(y)).scaled(v3(0.05, 0.006, 0.2)), tint, shadow: false, emissive: 0.35 + near * 0.5 });
            }
            at -= heading(yaw).xz() * 0.55;
            yaw += bend * 0.55;
        }
    }
    pub fn save_skills(&self, m: &mut BTreeMap<String, String>) {
        m.insert("skills".into(), self.skills.xp.map(|x| format!("{x:.1}")).join(" "));
    }
    pub fn load_skills(&mut self, m: &BTreeMap<String, String>) {
        let v = crate::config::list(m, "skills");
        self.skills = Skills { xp: std::array::from_fn(|i| v.at(i).clamp(0.0, STEPS[4])), ..Skills::default() };
        self.me.anim.grab = 0.0;
    }
    #[cfg(feature = "probe")]
    pub fn probe_skill(&mut self, what: &str, k: f32) {
        match what {
            "all" => self.skills.xp = [k; COUNT],
            "bar" => {
                let near = self.streamer.around(self.me.pos.xz(), 3).flat_map(|t| &t.bars).copied().next();
                println!("  bar {near:?}");
                if let Some((at, yaw)) = near {
                    (self.me.pos, self.me.look) = (at, v2(yaw, -0.1));
                }
            }
            "hood" => {
                if let Some(u) = self.cars.iter_mut().find(|u| u.role == Role::Player || u.role == Role::Loose) {
                    u.car.health = k;
                    u.car.vel = V3::default();
                    self.me.pos = u.car.xf().point(v3(0.0, 0.0, -SPECS.get(u.car.kind).map_or(2.0, |s| s.l * 0.5) - 0.7));
                    self.me.look.x = u.car.yaw + PI;
                }
            }
            "lane" => self.take_lane(),
            "park" => {
                let me = self.me.pos.xz();
                let w = &self.world;
                let all = (0..crate::world::N as i32 - 1).flat_map(|j| (0..crate::world::N as i32 - 1).map(move |i| (i, j)));
                let best =
                    all.filter(|c| w.zone.at(crate::world::ci(c.0, c.1)) == crate::world::Zone::Park).min_by(|a, b| (self.spot(a.0, a.1) - me).len().total_cmp(&(self.spot(b.0, b.1) - me).len()));
                if let Some((i, j)) = best {
                    let p = self.spot(i, j) + v2(4.0, 4.0);
                    (self.me.pos, self.riding, self.room) = (p.at(self.world.ground(p).0), None, None);
                }
            }
            _ => println!("  xp {:?} clean {:.0} breath {:.2}", self.skills.xp, self.skills.clean, self.me.breath),
        }
    }
}

/// A plain block, one unit each way from the middle.
pub fn block() -> Shared {
    let mut m = Mesh::default();
    m.boxed(tex::FLAT, Xf::ID, v3(1.0, 1.0, 1.0), 1.0, [255; 4]);
    Rc::new(m.upload())
}

/// The target as he sees it, large, while he is on the lane.
pub fn panel(u: &mut Ui, g: &Game, w: f32) {
    let Some(r) = &g.skills.round else { return };
    let (size, x, y) = (190.0, w - 28.0 - 214.0, 96.0);
    u.rect(x, y, 214.0, 258.0, fade(PAPER, 0.95));
    u.rect(x, y, 214.0, 3.0, OXIDE);
    let c = v2(x + 107.0, y + 14.0 + size * 0.5);
    let scale = size * 0.5 / PAPER_R;
    for k in (1..=10).rev() {
        let d = k as f32 * RING * scale * 2.0;
        let tone = if k <= 4 { INK } else { [226, 214, 188, 255] };
        u.round([c.x - d * 0.5, c.y - d * 0.5, d, d], d * 0.5, if k <= 4 { PAPER } else { INK });
        u.round([c.x - d * 0.5 + 1.0, c.y - d * 0.5 + 1.0, d - 2.0, d - 2.0], d * 0.5 - 1.0, tone);
    }
    for h in &r.holes {
        let p = c + v2(h.x, -h.y) * scale;
        u.round([p.x - 4.5, p.y - 4.5, 9.0, 9.0], 4.5, PAPER);
        u.round([p.x - 3.5, p.y - 3.5, 7.0, 7.0], 3.5, OXIDE);
    }
    u.text(Font::Label, x + 14.0, y + size + 28.0, &format!("{} {}", tr("Puan", "Score"), r.score), INK);
    u.right(Font::Label, x + 200.0, y + size + 28.0, &format!("{} {}", tr("Mermi", "Rounds"), r.left), INK);
}

impl Sheet<'_> {
    /// The phone's page on what he has learnt.
    pub fn skills(&mut self, g: &Game) {
        self.heading(tr("Beceriler", "Skills"));
        let (ink, dim, card) = (self.ink(), self.dim(), self.card());
        for a in &ABOUT {
            let xp = g.skills.xp.at(a.skill as usize);
            let (k, t) = (step_of(xp), TITLES.at(step_of(xp)));
            let (x, y, w) = (self.o.x + 12.0, self.o.y + self.y, crate::phone::W - 24.0);
            self.u.round([x, y, w, 76.0], 14.0, card);
            self.u.round([x + 10.0, y + 12.0, 38.0, 38.0], 11.0, a.tone);
            self.u.icon(v2(x + 29.0, y + 31.0), a.sign, 0.82, [255, 255, 255, 255]);
            self.u.text(Font::Label, x + 58.0, y + 8.0, tr(a.name[0], a.name[1]), ink);
            self.u.right(Font::Small, x + w - 14.0, y + 11.0, tr(t[0], t[1]), dim);
            let how = self.u.wrap(Font::Small, tr(a.how[0], a.how[1]), w - 70.0).first().cloned().unwrap_or_default();
            self.u.text(Font::Small, x + 58.0, y + 30.0, &how, dim);
            // One stretch for each step still to climb.
            let part = (w - 72.0 - 9.0) / 4.0;
            for i in 0..4 {
                let done = (worth(xp) * 4.0 - i as f32).clamp(0.0, 1.0);
                let bx = x + 58.0 + i as f32 * (part + 3.0);
                self.u.round([bx, y + 58.0, part, 6.0], 3.0, fade(ink, 0.12));
                if done > 0.02 {
                    self.u.round([bx, y + 58.0, (part * done).max(6.0), 6.0], 3.0, if i < k { a.tone } else { fade(a.tone, 0.8) });
                }
            }
            self.y += 82.0;
        }
        for (n, own, all, passed) in g.arts() {
            let end = if passed { tr("sınav geçildi", "examined").into() } else { format!("{own}/{all}") };
            let (x, y) = (self.o.x + 24.0, self.o.y + self.y);
            self.u.text(Font::Small, x, y, tr(n[0], n[1]), ink);
            self.u.right(Font::Small, x + crate::phone::W - 48.0, y, &end, dim);
            self.y += 24.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_climb_evenly_to_a_quarter() {
        assert_eq!(STEPS.map(step_of), [0, 1, 2, 3, 4]);
        let mut last = -1.0;
        for k in 0..=1500 {
            let w = worth(k as f32);
            assert!(w > last && (0.0..=1.0).contains(&w), "{k}: {w}");
            assert!(k == 0 || w - last < 0.004);
            last = w;
        }
        assert_eq!(worth(0.0), 0.0);
        assert_eq!(worth(STEPS[4]) * BEST, 0.25);
        assert_eq!(worth(9999.0), 1.0);
    }
    #[test]
    fn every_skill_is_explained() {
        for (i, a) in ABOUT.iter().enumerate() {
            assert_eq!(a.skill as usize, i);
            assert!(a.how.iter().chain(&a.gain).chain(&a.name).all(|t| t.len() > 2));
        }
    }
}
