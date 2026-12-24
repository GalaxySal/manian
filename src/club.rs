//! Sports clubs: one in every city, with a ring, a mat and bags, and a coach who teaches one technique at a time.
use crate::agents::{Mind, Person};
use crate::audio::{self, Snd};
use crate::city::{self, Building, Use};
use crate::config::{self, Act, Input, Settings};
use crate::fight::{self, ARTS, Art, BLOWS, Blow, Fighter, ME, Mode, TECHS, tech};
use crate::game::{After, Buy, Game, Item, Shop};
use crate::interior::{Plan, Rect};
use crate::math::*;
use crate::mesh::{Mesh, Shared};
use crate::people::{Dress, Posed, Stance};
use crate::render::{Object, Scene};
use crate::skill::Skill;
use crate::tex;
use crate::ui::{Col, Font, INK, MUSTARD, OXIDE, PAPER, Ui, fade, tr};
use crate::world::{Kind, World, ni};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The ground floor nearest the middle of each city that is wide enough for a ring and a mat.
pub fn clubs(w: &World, taken: &[u32]) -> Vec<(u32, Use, V2)> {
    let find = |p: &crate::world::Place| {
        let c = w.node(ni(p.node.0, p.node.1));
        let all = (-14..14).flat_map(|j| (-14..14).map(move |i| (i, j))).flat_map(|(i, j)| city::buildings(w, (p.node.0 + i, p.node.1 + j)));
        let fit =
            |b: &Building| matches!(b.usage, Use::Office | Use::Market | Use::Clothes | Use::Cafe | Use::Home) && b.id != city::HOUSE && b.width() > 12.4 && b.depth() > 10.6 && !taken.contains(&b.id);
        // An old town has only narrow shops; there a wide house gives up its ground floor.
        let far = |b: &Building| (b.door_pos().xz() - c).len2() + if b.usage == Use::Home { 1e9 } else { 0.0 };
        all.filter(fit).min_by(|a, b| far(a).total_cmp(&far(b))).map(|b| (b.id, Use::Club, b.door_pos().xz()))
    };
    w.places.iter().filter(|p| p.kind == Kind::City).filter_map(find).collect()
}

/// What stands where in a club, in the frame of the building.
#[derive(Clone, Default)]
pub struct Gym {
    pub ring: V3,
    pub mat: V3,
    pub bags: Vec<V3>,
    coach: V3,
    /// Where members train by themselves, and which way they look.
    spots: Vec<(V3, f32)>,
}
const RING: f32 = 2.15;
const STEEL: [u8; 4] = [150, 156, 162, 190];
const WOOD: [u8; 4] = [150, 108, 70, 90];

/// Fits out the hall; gives the keeper's place behind the desk.
pub fn fit(p: &mut Plan, main: Rect, door: f32, paint: [u8; 4]) -> (Gym, (V3, f32)) {
    p.floor(main, tex::FABRIC, 1.0, [66, 70, 76, 30]);
    let mid = (main.x0 + main.x1) * 0.5;
    let ring = v3(main.x0 + RING + 0.55, 0.0, main.z0 + RING + 0.5);
    let mat = v3(main.x1 - 2.75, 0.0, main.z0 + 2.75);
    let post = |p: &mut Plan, x: f32, z: f32, col: [u8; 4]| {
        p.m.tube(tex::FLAT, &[(v3(x, 0.0, z), 0.05), (v3(x, 1.32, z), 0.05), (v3(x, 1.36, z), 0.03)], 12, STEEL, true);
        for y in [0.5, 0.86, 1.2] {
            p.part(Xf::at(v3(x, y, z)), tex::FABRIC, V3::default(), v3(0.075, 0.09, 0.075), 0.03, col);
        }
    };
    p.part(Xf::at(ring + UP * 0.012), tex::FABRIC, V3::default(), v3(RING + 0.12, 0.012, RING + 0.12), 0.01, [46, 74, 104, 25]);
    p.part(Xf::at(ring + UP * 0.02), tex::FABRIC, V3::default(), v3(RING - 0.12, 0.012, RING - 0.12), 0.01, [196, 192, 182, 25]);
    for (i, (x, z)) in [(-RING, -RING), (RING, -RING), (-RING, RING), (RING, RING)].into_iter().enumerate() {
        post(p, ring.x + x, ring.z + z, if i == 0 || i == 3 { [150, 46, 40, 40] } else { [40, 74, 124, 40] });
    }
    // Ropes all round, with a way in at the front.
    let gap = 0.6;
    let (l, r, b, f) = (ring.x - RING, ring.x + RING, ring.z - RING, ring.z + RING);
    for (a, c) in [(v2(l, b), v2(r, b)), (v2(l, b), v2(l, f)), (v2(r, b), v2(r, f)), (v2(l, f), v2(ring.x - gap, f)), (v2(ring.x + gap, f), v2(r, f))] {
        for (y, col) in [(0.5, [178, 52, 44, 60]), (0.86, [226, 222, 212, 60]), (1.2, [44, 82, 136, 60])] {
            p.m.tube(tex::FLAT, &[(a.at(y), 0.017), (((a + c) * 0.5).at(y - 0.012), 0.017), (c.at(y), 0.017)], 8, col, false);
        }
        p.solid.push([a.x.min(c.x) - 0.04, a.y.min(c.y) - 0.04, a.x.max(c.x) + 0.04, a.y.max(c.y) + 0.04]);
    }
    for x in [ring.x - gap, ring.x + gap] {
        p.m.tube(tex::FLAT, &[(v3(x, 0.0, f), 0.03), (v3(x, 1.24, f), 0.03)], 10, STEEL, true);
    }
    // The mat, laid from squares.
    for i in 0..5 {
        for j in 0..5 {
            let edge = i == 0 || j == 0 || i == 4 || j == 4;
            let at = mat + v3(i as f32 - 2.0, 0.014, j as f32 - 2.0);
            p.part(Xf::at(at), tex::FABRIC, V3::default(), v3(0.495, 0.014, 0.495), 0.008, if edge { [170, 62, 46, 25] } else { [74, 126, 108, 25] });
        }
    }
    let side = if door < mid { 1.0 } else { -1.0 };
    let wall = if side > 0.0 { main.x1 } else { main.x0 };
    let far = if side > 0.0 { main.x0 } else { main.x1 };
    // Bags hang on the side of the door, clear of the way in.
    let bags: Vec<V3> = [0.95, 2.45].into_iter().map(|d| v3(far + side * d, 0.0, main.z1 - 2.1)).filter(|b| (b.x - door).abs() > 1.15 && b.z > f + 0.75).collect();
    for b in &bags {
        p.solid.push([b.x - 0.17, b.z - 0.17, b.x + 0.17, b.z + 0.17]);
        p.part(Xf::at(v3(b.x, p.h - 0.05, b.z)), tex::FLAT, V3::default(), v3(0.12, 0.05, 0.12), 0.01, STEEL);
    }
    // Lockers with a bench before them, along the wall opposite.
    let lockers = main.z1 - 3.4;
    let f = p.piece(v2(wall, lockers), v2(-side, 0.0), v2(0.9, 0.24));
    for i in 0..4 {
        let x = -0.675 + i as f32 * 0.45;
        p.part(f, tex::FLAT, v3(x, 0.93, 0.24), v3(0.215, 0.91, 0.23), 0.012, if i % 2 == 0 { [52, 86, 112, 110] } else { [66, 100, 124, 110] });
        for k in 0..3 {
            p.part(f, tex::FLAT, v3(x, 1.6 + k as f32 * 0.04, 0.472), v3(0.11, 0.006, 0.004), 0.002, [30, 44, 56, 80]);
        }
        p.part(f, tex::FLAT, v3(x + 0.15, 0.95, 0.478), v3(0.012, 0.05, 0.01), 0.005, STEEL);
    }
    p.part(f, tex::WOOD, v3(0.0, 0.43, 0.86), v3(0.85, 0.025, 0.15), 0.012, WOOD);
    for x in [-0.7, 0.7] {
        p.part(f, tex::FLAT, v3(x, 0.2, 0.86), v3(0.025, 0.2, 0.12), 0.006, STEEL);
    }
    // Reception.
    let desk = v2(wall - side * 1.5, main.z1 - 1.25);
    let f = p.piece(desk, v2(-side, 0.0), v2(0.72, 0.28));
    p.part(f, tex::WOOD, v3(0.0, 0.5, 0.28), v3(0.72, 0.5, 0.25), 0.02, WOOD);
    p.part(f, tex::STONE, v3(0.0, 1.03, 0.28), v3(0.76, 0.03, 0.3), 0.02, [62, 66, 72, 150]);
    p.add(crate::interior::Fit::Counter, f.point(v3(0.0, 1.1, 0.58)), 0.0);
    // Cups won over the years, on a shelf above.
    let g = Plan::hang(v2(wall - side * 0.02, main.z1 - 1.25), v2(-side, 0.0));
    p.part(g, tex::WOOD, v3(0.0, 1.7, 0.12), v3(0.6, 0.015, 0.12), 0.008, WOOD);
    for (i, k) in [0.8f32, 1.0, 0.7, 0.9].into_iter().enumerate() {
        let o = g.point(v3(-0.42 + i as f32 * 0.28, 1.715, 0.12));
        let at = |y: f32, r: f32| (o + UP * (y * k), r * k);
        p.m.tube(tex::FLAT, &[at(0.0, 0.05), at(0.03, 0.05), at(0.035, 0.014), at(0.09, 0.014), at(0.12, 0.05), at(0.2, 0.066), at(0.21, 0.06), at(0.14, 0.03)], 14, [196, 156, 70, 230], true);
    }
    p.clock(v2(main.x1 - 0.02, mat.z - 1.3), v2(-1.0, 0.0), 2.1);
    p.picture(v2(main.x1 - 0.02, mat.z + 0.5), v2(-1.0, 0.0), 1.2, 0.8);
    let band = [paint.at(0) / 2, paint.at(1) / 2 + 20, paint.at(2) / 2 + 36, 60];
    for x in [main.x0 + 0.012, main.x1 - 0.012] {
        p.part(Xf::at(v3(x, 0.55, (main.z0 + main.z1) * 0.5)), tex::PLASTER, V3::default(), v3(0.006, 0.55, main.d() * 0.5), 0.002, band);
    }
    let keeper = (v3(desk.x + side * 0.55, 0.0, desk.y), if side > 0.0 { -PI * 0.5 } else { PI * 0.5 });
    let spots = vec![(v3(mid + 0.5, 0.0, ring.z + 1.9), PI * 0.8), (v3(ring.x, 0.0, ring.z - 0.7), PI * 0.35)];
    (Gym { ring, mat, bags, coach: v3(mid + 0.35, 0.0, main.z0 + 1.2), spots }, keeper)
}
pub fn bag() -> Mesh {
    let mut m = Mesh::default();
    // Hangs from the origin.
    m.tube(tex::FABRIC, &[(UP * -1.0, 0.15), (UP * -1.02, 0.17), (UP * -1.4, 0.175), (UP * -2.1, 0.175), (UP * -2.2, 0.16), (UP * -2.24, 0.1)], 20, [120, 40, 34, 90], true);
    for y in [-1.08, -2.1] {
        m.tube(tex::FABRIC, &[(UP * y, 0.179), (UP * (y - 0.05), 0.179)], 20, [32, 32, 34, 60], false);
    }
    for i in 0..4 {
        let a = i as f32 * PI * 0.5;
        m.tube(tex::FLAT, &[(v3(a.cos() * 0.15, -1.02, a.sin() * 0.15), 0.006), (UP * -0.7, 0.006)], 5, STEEL, false);
    }
    m.tube(tex::FLAT, &[(UP * -0.7, 0.011), (UP * 0.6, 0.011)], 6, STEEL, false);
    m
}
/// Takes on the colour it is drawn with.
const DYED: [u8; 4] = [255, 0, 255, 110];
/// A boxing glove round the wrist at the origin, knuckles along +y.
pub fn glove() -> Mesh {
    let mut m = Mesh::default();
    let w = DYED;
    m.tube(tex::FLAT, &[(UP * -0.07, 0.044), (UP * -0.01, 0.048), (UP * 0.02, 0.058), (UP * 0.07, 0.074), (UP * 0.12, 0.078), (UP * 0.165, 0.062), (UP * 0.19, 0.03)], 16, w, true);
    m.tube(tex::FLAT, &[(v3(0.0, 0.03, -0.05), 0.022), (v3(0.0, 0.08, -0.08), 0.03), (v3(0.0, 0.12, -0.075), 0.026), (v3(0.0, 0.14, -0.06), 0.012)], 10, w, true);
    m
}
/// Open head guard round the crown at the origin; the face looks along -z.
pub fn guard() -> Mesh {
    let mut m = Mesh::default();
    let w = DYED;
    let band = |y: f32, k: f32| {
        (0..=22)
            .map(|i| {
                let a = (i as f32 / 22.0 - 0.5) * TAU;
                (v3(a.sin() * 0.093 * k, y, a.cos() * 0.112 * k + 0.004), 0.02)
            })
            .collect::<Vec<_>>()
    };
    m.tube(tex::FLAT, &band(-0.068, 1.03), 10, w, false);
    m.tube(tex::FLAT, &band(-0.036, 0.96), 10, w, false);
    for s in [-1.0f32, 1.0] {
        m.tube(tex::FLAT, &[(v3(s * 0.097, -0.07, 0.01), 0.022), (v3(s * 0.1, -0.13, -0.005), 0.026), (v3(s * 0.088, -0.19, -0.035), 0.02), (v3(s * 0.05, -0.235, -0.065), 0.012)], 10, w, true);
    }
    m.tube(tex::FLAT, &[(v3(-0.09, -0.02, 0.0), 0.014), (v3(0.0, 0.022, 0.0), 0.014), (v3(0.09, -0.02, 0.0), 0.014)], 8, w, true);
    m.tube(tex::FLAT, &[(v3(-0.07, -0.13, 0.09), 0.026), (v3(0.0, -0.13, 0.112), 0.028), (v3(0.07, -0.13, 0.09), 0.026)], 10, w, true);
    m
}
/// The bag, a glove and a head guard.
pub fn kit() -> [Shared; 3] {
    [bag(), glove(), guard()].map(|m| Rc::new(m.upload()))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Course {
    Lesson(Blow),
    Exam(usize),
    Spar,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Talk,
    Show,
    Try,
}
struct Drill {
    course: Course,
    phase: Phase,
    other: u32,
    t: f32,
    count: u32,
    /// What is still to be shown in an examination, and how many came off.
    calls: Vec<Blow>,
    good: u32,
}
#[derive(Default)]
pub struct Club {
    /// Hours until which he is a member.
    until: f32,
    greeted: bool,
    passed: [bool; 4],
    wins: u32,
    next: Option<Course>,
    drill: Option<Drill>,
    coach: Option<u32>,
    members: Vec<u32>,
}
const FEE: i64 = 750;
const DAYS: f32 = 30.0;
const TIMES: u32 = 3;
/// Seconds of a friendly match.
const BOUT: f32 = 75.0;
const COACH: [&str; 2] = ["Antrenör", "Coach"];

fn known(m: u32, a: Art) -> (usize, usize) {
    let own = TECHS.iter().filter(|t| t.art == Some(a));
    (own.clone().filter(|t| m & t.blow.bit() != 0).count(), own.count())
}
/// The buttons that do it.
fn keys(set: &Settings, b: Blow) -> String {
    let k = |a: Act| config::key_name(set.key(a));
    let (hit, foot, hold) = (k(Act::Fire), k(Act::Jump), k(Act::Reload));
    let long = tr("basılı", "held");
    match b {
        Blow::Jab | Blow::Shove => hit,
        Blow::Cross => format!("{hit} {hit}"),
        Blow::Swing | Blow::Upper => format!("{hit} {long}"),
        Blow::Hook => format!("{}/{} + {hit} {long}", k(Act::Left), k(Act::Right)),
        Blow::Slip => format!("{} + {foot}", k(Act::Aim)),
        Blow::Dive => format!("{} + {hold}", k(Act::Forward)),
        Blow::Trip => hold,
        Blow::Sweep => format!("{}/{} + {hold}", k(Act::Left), k(Act::Right)),
        Blow::Hip => format!("{} + {hold}", k(Act::Back)),
        Blow::Front => foot,
        Blow::Side => format!("{}/{} + {foot}", k(Act::Left), k(Act::Right)),
        Blow::Round => format!("{} + {foot}", k(Act::Back)),
    }
}
/// What the coach says before showing it.
fn advice(b: Blow) -> [&'static str; 2] {
    match b {
        Blow::Cross => {
            ["Kısa yumruğun ardından arka elini düz uzat. Güç koldan değil, omzundan gelir.", "Follow the jab with your back hand, straight. The power comes from the shoulder, not the arm."]
        }
        Blow::Hook => ["Dirseğini kaldır, yandan gel. Ayağınla birlikte dön.", "Lift the elbow and come from the side. Turn with your foot."],
        Blow::Upper => ["Hafif çök, aşağıdan yukarı çıkar. Yakındayken işe yarar.", "Sink a little and come up from below. It works close in."],
        Blow::Slip => ["Yumruğu karşılama, yanından geçir. Ben vuracağım, sen kaç.", "Don't meet the punch, let it pass. I'll throw, you slip."],
        Blow::Dive => ["Alçal, iki bacağı birden kavra ve ileri it. Başın yanda kalsın.", "Get low, take both legs and drive. Keep your head to the side."],
        Blow::Trip => ["Belinden sar, ayağını arkasına koy, üstüne yürü.", "Lock the waist, put your foot behind and walk through."],
        Blow::Sweep => ["Yakayı tut, dengesini yana al, ayağını süpür. Acele etme.", "Hold the collar, tip the balance, sweep the foot. Don't rush."],
        Blow::Hip => ["Sırtını dön, kalçanı altına sok, kolundan çek. Onu sen kaldırmıyorsun, kendisi geliyor.", "Turn your back, hips under, pull the arm. You don't lift them, they come over."],
        Blow::Front => ["Dizini kaldır, sonra ayağını uzat. Bacağını hemen geri topla.", "Lift the knee, then the foot. Bring the leg back at once."],
        Blow::Side => ["Yan dön, topuğunla it. Gövden geride kalsın.", "Turn side on and push with the heel. Keep your body back."],
        Blow::Round => ["Önce başın döner, sonra ayağın. Hedefi görmeden vurma.", "The head turns first, then the foot. Never kick what you can't see."],
        _ => ["Hazır mısın?", "Ready?"],
    }
}

impl Game {
    fn in_club(&self) -> bool {
        self.room.as_ref().is_some_and(|r| r.gym.is_some())
    }
    fn member(&self) -> bool {
        self.hours() < self.club.until
    }
    /// The coach and whoever else trains at this hour.
    pub fn fill_club(&mut self) {
        (self.club.coach, self.club.drill) = (None, None);
        self.club.members.clear();
        let Some((f, g, seed)) = self.room.as_ref().and_then(|r| Some((r.frame, r.gym.clone()?, r.building.id))) else { return };
        let stand = |game: &mut Self, at: V3, yaw: f32, seed: u32| {
            let id = game.next_id();
            let mut p = Person::new(id, Dress::Civil, seed, f.point(at), game.bodies.len());
            // Light sports clothes, whoever it is.
            put(&mut p.palette, 1, [[0.16, 0.24, 0.36, 0.14], [0.42, 0.12, 0.1, 0.14], [0.66, 0.64, 0.58, 0.14]].at(hash(seed) as usize % 3));
            put(&mut p.palette, 2, [0.09, 0.1, 0.12, 0.14]);
            put(&mut p.palette, 3, [0.7, 0.69, 0.66, 0.2]);
            (p.mind, p.inside, p.yaw) = (Mind::Act, true, wrap_angle(yaw_of(f.dir(heading(yaw)))));
            p.soul = hash(seed ^ 0xC0AC) | 1;
            game.people.push(p);
            id
        };
        let men = |s: u32| (0..40).map(|k| s ^ (k * 7717)).find(|s| self.bodies.get(crate::people::body_for(Dress::Civil, *s, self.bodies.len())).is_some_and(|b| !b.female)).unwrap_or(s);
        let coach = men(seed ^ 0x7E57);
        let busy = (9.0..21.5).contains(&self.hour);
        self.club.coach = Some(stand(self, g.coach, PI, coach));
        for (i, (p, yaw)) in g.spots.iter().enumerate().filter(|_| busy) {
            let id = stand(self, *p, *yaw, hash(seed ^ self.day ^ (i as u32 * 977)));
            self.club.members.push(id);
        }
    }
    pub fn open_club(&mut self) {
        let item = |t: String, e: String, price: i64, act: Buy| Item { name: [t, e], price, act };
        let mut items = Vec::new();
        let open = self.member() || self.duel.me.known == 0;
        if !self.member() {
            items.push(item(format!("Üyelik, {DAYS:.0} gün"), format!("Membership, {DAYS:.0} days"), FEE, Buy::Enrol));
        }
        if open {
            let free = if self.member() { ["", ""] } else { [", ilk ders ücretsiz", ", first lesson free"] };
            for (i, (a, n)) in ARTS.into_iter().enumerate() {
                let next = TECHS.iter().find(|t| t.art == Some(a) && self.duel.me.known & t.blow.bit() == 0);
                match next {
                    Some(t) => items.push(item(format!("{}: {}{}", n[0], t.name[0], free[0]), format!("{}: {}{}", n[1], t.name[1].to_lowercase(), free[1]), 0, Buy::Lesson(t.blow))),
                    None if !self.club.passed.at(i) => items.push(item(format!("{} sınavı", n[0]), format!("{} examination", n[1]), 0, Buy::Exam(i))),
                    None => {}
                }
            }
            if self.member() && self.duel.me.known.count_ones() >= 2 {
                items.push(item("Dostça müsabaka".into(), "Friendly match".into(), 0, Buy::Spar));
            }
        }
        if self.shopkeeper().is_some() {
            items.push(item("Sohbet et".into(), "Have a chat".into(), 0, Buy::Chat));
        }
        self.shop = Some(Shop { usage: Use::Club, title: None, cursor: 0, items });
        audio::ui(Snd::Click);
    }
    pub fn answer_club(&mut self, act: Buy) {
        self.shop = None;
        self.club.next = match act {
            Buy::Enrol => {
                if self.me.money < FEE {
                    return self.note(tr("Paran yetmiyor.", "Not enough money."));
                }
                self.me.money -= FEE;
                self.club.until = self.hours() + DAYS * 24.0;
                audio::ui(Snd::Cash);
                return self.note(tr("Üyelik başladı. Ders saatini sen seçersin, kaçırdığın ders yanmaz.", "You are a member. Come whenever you like; no lesson is ever lost."));
            }
            Buy::Lesson(b) => Some(Course::Lesson(b)),
            Buy::Exam(a) => Some(Course::Exam(a)),
            _ => Some(Course::Spar),
        };
        self.after = Some(After::Drill);
    }
    /// Both take their places.
    pub fn begin_drill(&mut self) {
        let (Some(course), Some(coach)) = (self.club.next.take(), self.club.coach) else { return };
        let Some((f, g)) = self.room.as_ref().and_then(|r| Some((r.frame, r.gym.clone()?))) else { return };
        let boxing = match course {
            Course::Lesson(b) => tech(b).art == Some(Art::Boxing),
            Course::Exam(a) => a == 0,
            Course::Spar => true,
        };
        let mid = if boxing { g.ring } else { g.mat };
        // Whoever trains there makes room.
        let gone = std::mem::take(&mut self.club.members);
        self.people.retain(|p| !gone.contains(&p.id));
        let (a, b) = (f.point(mid + v3(-0.85, 0.0, 0.0)), f.point(mid + v3(0.85, 0.0, 0.0)));
        let yaw = yaw_of(b - a);
        (self.me.pos, self.me.yaw, self.me.look, self.me.vel, self.me.weapon) = (a, yaw, v2(yaw, -0.08), V3::default(), 0);
        (self.duel.score, self.duel.last, self.duel.slipped) = ([0; 2], None, 0);
        self.duel.trial = if let Course::Lesson(b) = course { b.bit() } else { 0 };
        self.duel.me = Fighter::new(Mode::Match, 0.0).knowing(self.duel.me.known);
        let other = if course == Course::Spar {
            let id = self.next_id();
            let seed = (0..60)
                .map(|k| hash(self.day * 31 + self.club.wins * 7 + k))
                .find(|s| self.bodies.get(crate::people::body_for(Dress::Civil, *s, self.bodies.len())).is_some_and(|b| !b.female))
                .unwrap_or(3);
            let mut p = Person::new(id, Dress::Civil, seed, b, self.bodies.len());
            p.inside = true;
            put(&mut p.palette, 1, [0.5, 0.13, 0.1, 0.14]);
            put(&mut p.palette, 2, [0.1, 0.1, 0.12, 0.14]);
            self.people.push(p);
            let mut m = Fighter::new(Mode::Match, (0.2 + self.club.wins as f32 * 0.09).min(0.95));
            let all: Vec<Blow> = TECHS.iter().filter(|t| t.art.is_some()).map(|t| t.blow).collect();
            for k in 0..2 + self.club.wins.min(5) {
                m.known |= all.get(hash(seed ^ (k * 271)) as usize % all.len()).map_or(0, |b| b.bit());
            }
            m.cool = 2.5;
            self.duel.foes.insert(id, m);
            // The coach keeps the count from the side.
            if let Some(p) = self.people.iter_mut().find(|p| p.id == coach) {
                p.pos = f.point(mid + v3(0.0, 0.0, -1.75));
                p.yaw = yaw_of(f.dir(v3(0.0, 0.0, 1.0)));
            }
            id
        } else {
            self.duel.foes.insert(coach, Fighter::new(Mode::Coach, 0.6).knowing(u32::MAX));
            if let Some(p) = self.people.iter_mut().find(|p| p.id == coach) {
                (p.mind, p.pos, p.yaw) = (Mind::Brawl, b, yaw + PI);
            }
            coach
        };
        if let Some(p) = self.people.iter_mut().find(|p| p.id == other) {
            (p.mind, p.yaw, p.vel) = (Mind::Brawl, yaw + PI, V3::default());
        }
        let calls = match course {
            Course::Exam(a) => {
                let own: Vec<Blow> = TECHS.iter().filter(|t| ARTS.get(a).is_some_and(|x| t.art == Some(x.0)) && t.blow != Blow::Slip).map(|t| t.blow).collect();
                (0..5).map(|k| own.at_or((self.rng.u32() as usize + k) % own.len().max(1))).collect()
            }
            _ => Vec::new(),
        };
        self.club.drill = Some(Drill { course, phase: Phase::Talk, other, t: 0.0, count: 0, calls, good: 0 });
        let said = match course {
            Course::Lesson(_) if !self.club.greeted => [
                "Önce kuralı söyleyeyim: burada öğrendiğin, spor ve kendini savunma içindir. Kavga çıkaranı kapıdan sokmam.",
                "The rule first: what you learn here is for sport and for defending yourself. Anyone who picks fights stays outside.",
            ],
            Course::Lesson(b) => advice(b),
            Course::Exam(_) => ["Beş teknik sayacağım. Dördünü temiz yaparsan geçersin.", "I'll call five techniques. Four clean ones and you pass."],
            Course::Spar => [
                "Eldiven ve kask takılı. Pes ettim diyen bırakır, yerdekine vurulmaz. Başlayın!",
                "Gloves and head guards on. Whoever has had enough says so, and nobody hits anyone who is down. Begin!",
            ],
        };
        self.speak_line(tr(COACH[0], COACH[1]).into(), said.map(String::from));
    }
    /// The lesson, the examination or the match, step by step.
    pub fn run_club(&mut self, input: &Input, set: &Settings, dt: f32) {
        if !self.in_club() {
            if self.club.drill.is_some() || self.club.coach.is_some() {
                (self.club.drill, self.club.coach, self.duel.trial) = (None, None, 0);
                self.duel.foes.retain(|_, f| !matches!(f.mode, Mode::Coach | Mode::Match));
            }
            return;
        }
        let age = self.age;
        for (i, id) in self.club.members.clone().into_iter().enumerate() {
            if let Some(p) = self.people.iter_mut().find(|p| p.id == id) {
                p.anim.bout = fight::shadow(age + i as f32 * 3.7, p.anim.seed);
            }
        }
        let Some(mut d) = self.club.drill.take() else { return };
        d.t += dt;
        let use_key = config::key_name(set.key(Act::Use));
        let spar = d.course == Course::Spar;
        if input.pressed(set, Act::Use) && d.t > 0.5 {
            let quit = if spar {
                tr("Pes ettin. Rakibin elini sıktı.", "You gave in. Your opponent shook your hand.")
            } else {
                tr("Dersi bıraktın. Kaldığın teknik seni bekler.", "You left the lesson. The technique will wait for you.")
            };
            self.note(quit);
            return self.end_drill(&d);
        }
        self.prompt = Some(format!("{use_key}  {}", if spar { tr("Pes et", "Give in") } else { tr("Dersi bırak", "Leave the lesson") }));
        let quiet = self.line.is_none();
        let ready = self.duel.me.free() && self.duel.foes.get(&d.other).is_some_and(Fighter::free);
        if !spar && ready && d.phase != Phase::Show {
            self.keep_apart(d.other, dt);
        }
        match (d.course, d.phase) {
            (Course::Lesson(b), Phase::Talk) if quiet => {
                if self.club.greeted {
                    (d.phase, d.t) = (Phase::Show, 0.0);
                } else {
                    self.club.greeted = true;
                    self.speak_line(tr(COACH[0], COACH[1]).into(), advice(b).map(String::from));
                }
            }
            (Course::Lesson(b), Phase::Show) => {
                if b == Blow::Slip || d.count == 1 && ready && d.t > 0.8 {
                    (d.phase, d.t, d.count) = (Phase::Try, 0.0, 0);
                    (self.duel.last, self.duel.slipped) = (None, 0);
                } else if d.count == 0 && ready {
                    // A throw can only be shown on somebody; a blow is shown on the air.
                    self.throw_blow(d.other, b, b.throws().then_some(ME));
                    (d.count, d.t) = (1, 0.0);
                }
            }
            (Course::Lesson(b), Phase::Try) => {
                if b == Blow::Slip {
                    if ready && d.t > 1.9 {
                        d.t = 0.0;
                        self.throw_blow(d.other, Blow::Jab, Some(ME));
                    }
                    d.count = self.duel.slipped;
                } else if let Some((done, ok)) = self.duel.last.take()
                    && ok
                    && (done == b || b == Blow::Cross && done == Blow::Cross)
                {
                    d.count += 1;
                    d.t = 0.0;
                } else if d.t > 14.0 && ready {
                    (d.phase, d.count, d.t) = (Phase::Show, 0, 0.0);
                }
                if d.count >= TIMES && ready {
                    self.duel.me.known |= b.bit();
                    self.learn(Skill::Fight, 45.0);
                    let n = tech(b).name;
                    self.note(format!("{}: {}  ({})", tr("Yeni teknik", "New technique"), tr(n[0], n[1]), keys(set, b)));
                    audio::ui(Snd::Tick);
                    self.speak_line(
                        tr(COACH[0], COACH[1]).into(),
                        ["Güzel, oturdu. Kum torbasında tekrar et, sonra yine gel.".into(), "Good, you have it. Repeat it on the bag, then come again.".into()],
                    );
                    return self.end_drill(&d);
                }
            }
            (Course::Exam(_), Phase::Talk) if quiet => {
                (d.phase, d.t) = (Phase::Try, 0.0);
                self.duel.last = None;
            }
            (Course::Exam(a), _) if d.phase != Phase::Talk => {
                let want = d.calls.first().copied();
                let said = self.duel.last.take();
                let right = said.is_some_and(|(b, ok)| ok && Some(b) == want);
                let wrong = said.is_some_and(|(b, _)| Some(b) != want && b != Blow::Jab) || d.t > 7.0;
                if right || wrong {
                    d.good += u32::from(right);
                    d.calls.remove(0);
                    // Time to get up again before the next one counts.
                    d.t = if right && want.is_some_and(Blow::throws) { -2.5 } else { -0.6 };
                    audio::ui(if right { Snd::Tick } else { Snd::Empty });
                }
                if d.calls.is_empty() {
                    let pass = d.good >= 4;
                    if pass {
                        put(&mut self.club.passed, a, true);
                        self.learn(Skill::Fight, 120.0);
                    }
                    let n = ARTS.get(a).map_or([""; 2], |x| x.1);
                    self.note(if pass {
                        format!("{}: {} ({}/5)", tr(n[0], n[1]), tr("sınavı geçtin", "you passed"), d.good)
                    } else {
                        format!("{}: {} ({}/5)", tr(n[0], n[1]), tr("bu sefer olmadı, istediğin zaman yine dene", "not this time, try again whenever you like"), d.good)
                    });
                    return self.end_drill(&d);
                }
            }
            (Course::Spar, Phase::Talk) => {
                // Nobody starts before the word is given.
                if let Some(f) = self.duel.foes.get_mut(&d.other) {
                    f.cool = f.cool.max(0.8);
                }
                if quiet {
                    (d.phase, d.t) = (Phase::Try, 0.0);
                    self.duel.score = [0; 2];
                    audio::play(Snd::Bell, self.me.pos + UP, 0.8);
                }
            }
            (Course::Spar, _) => {
                let (mine, theirs) = (self.duel.me.falls(), self.duel.foes.get(&d.other).map_or(3, Fighter::falls));
                if (d.t > BOUT || mine >= 3 || theirs >= 3) && (ready || d.t > BOUT + 4.0) {
                    audio::play(Snd::Bell, self.me.pos + UP, 0.8);
                    let [a, b] = self.duel.score;
                    let won = theirs >= 3 || mine < 3 && a > b;
                    let word = if won {
                        self.club.wins += 1;
                        self.learn(Skill::Fight, 90.0);
                        tr("Müsabakayı kazandın", "You won the match")
                    } else if mine < 3 && a == b {
                        self.learn(Skill::Fight, 50.0);
                        tr("Berabere", "A draw")
                    } else {
                        self.learn(Skill::Fight, 40.0);
                        tr("Bu sefer rakibin daha iyiydi", "Your opponent was better this time")
                    };
                    self.note(format!("{word}: {a} - {b}"));
                    return self.end_drill(&d);
                }
            }
            _ => {}
        }
        self.club.drill = Some(d);
    }
    /// The coach keeps one good step away from him.
    fn keep_apart(&mut self, other: u32, dt: f32) {
        let me = self.me.pos;
        let yaw = self.me.yaw;
        if let Some(p) = self.people.iter_mut().find(|p| p.id == other) {
            let d = (me - p.pos).xz();
            let l = d.len();
            p.vel = if l > 1.75 {
                d.norm().at(0.0) * 1.5
            } else if l < 1.15 {
                d.norm().at(0.0) * -1.4
            } else {
                V3::default()
            };
            let want = if l > 0.05 { yaw_of(d.at(0.0)) } else { yaw + PI };
            p.yaw = wrap_angle(p.yaw + wrap_angle(want - p.yaw) * (dt * 8.0).min(1.0));
        }
    }
    fn end_drill(&mut self, d: &Drill) {
        self.duel.foes.remove(&d.other);
        self.duel.trial = 0;
        self.duel.me = Fighter::new(Mode::Fight, 0.0).knowing(self.duel.me.known);
        self.me.anim.bout = Stance::default();
        let home = self.room.as_ref().and_then(|r| Some((r.frame.point(r.gym.as_ref()?.coach), yaw_of(r.frame.z))));
        if d.course == Course::Spar {
            self.people.retain(|p| p.id != d.other);
        }
        let coach = self.club.coach;
        if let Some(p) = self.people.iter_mut().find(|p| Some(p.id) == coach) {
            (p.mind, p.vel, p.anim.bout, p.anim.fall) = (Mind::Act, V3::default(), Stance::default(), 0.0);
            if let Some((at, yaw)) = home {
                (p.pos, p.yaw) = (at, yaw);
            }
        }
    }
    /// Gloves and head guard, on whoever has to wear them now.
    pub fn draw_gear(&self, s: &mut Scene, id: u32, pose: &Posed, xf: Xf) {
        let Some(d) = self.club.drill.as_ref().filter(|d| id == ME || id == d.other) else { return };
        let spar = d.course == Course::Spar;
        let boxing = spar || matches!(d.course, Course::Lesson(b) if tech(b).art == Some(Art::Boxing)) || d.course == Course::Exam(0);
        let tint = if id == ME { [0.06, 0.14, 0.32, 0.45] } else { [0.42, 0.05, 0.04, 0.45] };
        if boxing {
            for f in pose.fists {
                s.objects.push(Object { mesh: self.gym_kit[1].clone(), xf: xf.then(f), tint, shadow: false, emissive: 0.0 });
            }
        }
        if spar && !(id == ME && self.eye() == crate::game::View::First) {
            s.objects.push(Object { mesh: self.gym_kit[2].clone(), xf: xf.then(pose.crown), tint, shadow: false, emissive: 0.0 });
        }
    }
    pub fn draw_bags(&self, out: &mut Vec<Object>) {
        let Some((f, g)) = self.room.as_ref().and_then(|r| Some((r.frame, r.gym.as_ref()?))) else { return };
        for b in &g.bags {
            let at = f.point(*b);
            let swing = self.duel.bag.filter(|x| (x.at - at).len() < 0.1).map_or(V2::default(), |x| x.swing);
            let k = swing.len();
            let turn = if k > 1e-3 { Xf::axis(UP.cross(swing.at(0.0)).norm(), -k * 0.6) } else { Xf::ID };
            out.push(Object { mesh: self.gym_kit[0].clone(), xf: Xf { t: at + UP * 2.75, ..turn }, tint: [1.0; 4], shadow: false, emissive: 0.0 });
        }
    }
    pub fn save_club(&self, m: &mut BTreeMap<String, String>) {
        let c = &self.club;
        let v = [self.duel.me.known as f32, c.until, f32::from(c.greeted), c.wins as f32];
        m.insert("club".into(), v.into_iter().chain(c.passed.map(f32::from)).map(|v| v.to_string()).collect::<Vec<_>>().join(" "));
    }
    pub fn load_club(&mut self, m: &BTreeMap<String, String>) {
        let v = crate::config::list(m, "club");
        self.duel = fight::Duel::fresh(v.at(0) as u32 & ((1 << BLOWS) - 1));
        self.club = Club { until: v.at(1), greeted: v.at(2) > 0.5, wins: v.at(3).max(0.0) as u32, passed: std::array::from_fn(|i| v.at(4 + i) > 0.5), ..Club::default() };
        self.me.anim.bout = Stance::default();
        // A building that has become a club is bought back from him.
        let taken: Vec<u32> = self.world.hubs.iter().filter(|h| h.1 == Use::Club).map(|h| h.0).collect();
        self.me.money += self.homes.iter().filter(|id| taken.contains(id)).map(|id| crate::game::flat_price(*id)).sum::<i64>();
        self.homes.retain(|id| !taken.contains(id));
    }
    #[cfg(feature = "probe")]
    pub fn probe_club(&mut self, what: &str, k: usize) {
        match what {
            "lesson" => self.club.next = TECHS.get(k).map(|t| Course::Lesson(t.blow)),
            "exam" => self.club.next = Some(Course::Exam(k)),
            "spar" => self.club.next = Some(Course::Spar),
            "bag" => {
                if let Some((f, b)) = self.room.as_ref().and_then(|r| Some((r.frame, *r.gym.as_ref()?.bags.first()?))) {
                    (self.me.pos, self.me.yaw) = (f.point(b - v3(0.0, 0.0, 0.95)), yaw_of(f.z));
                    self.me.look = v2(self.me.yaw, -0.1);
                }
                return;
            }
            "wins" => return self.club.wins = k as u32,
            _ => {
                println!(
                    "  club {:?} known {:b} passed {:?} wins {}",
                    self.club.drill.as_ref().map(|d| (d.course, d.phase, d.count, d.good, d.t)),
                    self.duel.me.known,
                    self.club.passed,
                    self.club.wins
                );
                return;
            }
        }
        self.begin_drill();
        self.line = None;
    }
}
trait OrFirst {
    fn at_or(&self, i: usize) -> Blow;
}
impl OrFirst for Vec<Blow> {
    fn at_or(&self, i: usize) -> Blow {
        self.get(i).or(self.first()).copied().unwrap_or(Blow::Jab)
    }
}

/// What is being asked for, how to do it, and how often it has come off.
pub fn panel(u: &mut Ui, g: &Game, set: &Settings, w: f32) {
    let Some(d) = &g.club.drill else { return };
    let (title, how, marks, done): (String, String, u32, u32) = match d.course {
        Course::Lesson(b) => {
            let n = tech(b).name;
            let how = if d.phase == Phase::Try { keys(set, b) } else { tr("Antrenörü izle", "Watch the coach").into() };
            (tr(n[0], n[1]).into(), how, TIMES, d.count.min(TIMES) * u32::from(d.phase == Phase::Try))
        }
        Course::Exam(a) => {
            let n = d.calls.first().filter(|_| d.phase == Phase::Try).map(|b| tech(*b).name);
            let art = ARTS.get(a).map_or([""; 2], |x| x.1);
            (n.map_or(tr(art[0], art[1]), |n| tr(n[0], n[1])).into(), format!("{} {}", tr("Kalan", "Left"), d.calls.len()), 5, d.good)
        }
        Course::Spar => {
            let left = if d.phase == Phase::Try { (BOUT - d.t).max(0.0) } else { BOUT };
            (format!("{:.0}:{:02.0}", (left / 60.0).floor(), (left % 60.0).floor()), tr("Dostça müsabaka", "Friendly match").into(), 0, 0)
        }
    };
    let wide = u.measure(Font::Head, &title).max(u.measure(Font::Label, &how)).max(180.0) + 44.0;
    let (x, y) = ((w - wide) * 0.5, 56.0);
    u.rect(x, y, wide, if marks > 0 { 92.0 } else { 74.0 }, fade(PAPER, 0.95));
    u.rect(x, y, wide, 3.0, OXIDE);
    u.mid(Font::Head, w * 0.5, y + 8.0, &title, INK);
    u.mid(Font::Label, w * 0.5, y + 46.0, &how, INK);
    let from = w * 0.5 - (marks as f32 * 26.0 - 6.0) * 0.5;
    for i in 0..marks {
        let col: Col = if i < done { MUSTARD } else { fade(INK, 0.18) };
        u.rect(from + i as f32 * 26.0, y + 76.0, 20.0, 5.0, col);
    }
}
impl Game {
    /// Names of the arts with how much of each he knows, for the phone.
    pub fn arts(&self) -> Vec<([&'static str; 2], usize, usize, bool)> {
        ARTS.iter().enumerate().map(|(i, (a, n))| (*n, known(self.duel.me.known, *a).0, known(self.duel.me.known, *a).1, self.club.passed.at(i))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_city_has_a_club() {
        let w = World::generate();
        let list: Vec<_> = w.hubs.iter().filter(|h| h.1 == Use::Club).collect();
        assert_eq!(list.len(), w.places.iter().filter(|p| p.kind == Kind::City).count());
        for (id, _, at) in list {
            let (i, j) = World::cell_of(*at);
            let b = (-2..=2).flat_map(|y| (-2..=2).map(move |x| (x, y))).flat_map(|(x, y)| city::buildings(&w, (i + x, j + y))).find(|b| b.id == *id);
            assert!(b.is_some_and(|b| b.usage == Use::Club), "{id}");
            let Some(b) = b else { continue };
            let r = crate::interior::Interior::build(&b, 0, &Default::default(), &|_, _| None);
            assert!(r.gym.is_some(), "{id} has no gym");
            let Some(g) = &r.gym else { continue };
            assert!(!g.bags.is_empty() && (g.ring - g.mat).len() > RING + 2.5, "{id}: {:?} {:?} {}", g.ring, g.mat, g.bags.len());
            // Nothing stands on the mat or in the ring.
            for p in [g.ring, g.mat] {
                for (x, z) in [(0.0, 0.0), (0.9, 0.0), (-0.9, 0.0), (0.0, 1.2), (0.0, -1.2)] {
                    let q = r.frame.point(p + v3(x, 0.0, z));
                    assert!((r.slide(q, 0.26) - q).xz().len() < 0.02, "{id}: something at {x} {z}");
                }
            }
        }
    }
}
