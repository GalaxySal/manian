//! Defne, Selim's wife: her day at home, walking and driving out together, and their talks.
use crate::agents::{Mind, Person};
use crate::audio::{self, Snd};
use crate::brew::SEAT;
use crate::city::Use;
use crate::game::{Buy, Game, HOSTS, Item, Shop};
use crate::interior::Fit;
use crate::math::*;
use crate::people::{self, Body, Dress};
use crate::phys::slide;
use crate::render::{Scene, Skin};
use crate::script::{self, Machine};
use crate::ui::tr;
use std::collections::BTreeMap;
use std::rc::Rc;

pub const BODY: usize = 17;
/// Defne in her nightclothes.
pub const NIGHT: usize = 28;
pub const NAME: &str = "Defne";
const TALKS: &str = concat!(include_str!("../assets/defne.mn"), include_str!("../assets/neighbours.mn"));
/// Story talks in order, each with the mission that has to be over first.
const STORY: [(&str, &str); 6] = [("first", "return"), ("ring", "return"), ("ozan", "ledger"), ("worry", "debt"), ("paper", "print"), ("free", "hearing")];

#[derive(Default)]
pub struct Mate {
    pub id: u32,
    /// Out together with Selim.
    pub with: bool,
    /// Beside him in the car.
    pub riding: bool,
    pub abed: bool,
    /// Seconds of the current embrace, and until the next small talk.
    hug: f32,
    told: usize,
    small: usize,
    greeted: bool,
    /// Selim has the key and is on his way to her for the first time.
    pub awaits: bool,
    route: Vec<V3>,
    /// Where he has just walked, for following him over the stairs.
    trail: Vec<V3>,
    goal: Option<(V3, f32, bool)>,
}

pub fn palette() -> [[f32; 4]; 16] {
    people::palette(Dress::Wife, 17)
}

impl Game {
    /// Defne's body and the hair that lies on it.
    pub fn draw_defne(&self, s: &mut Scene, b: &Body, xf: Xf, bones: Vec<[f32; 4]>, palette: [[f32; 4]; 16], dist: f32) {
        let mesh = if dist > 9.0 { &self.waves.far } else { &self.waves.near };
        s.skins.push(Skin { mesh: mesh.clone(), xf, bones: self.waves.pose(&bones), palette });
        s.skins.push(b.skin(xf, bones, palette, dist));
    }
    pub fn married(&self) -> bool {
        self.mate.awaits || self.done.contains("return")
    }
    /// The floor of the family house she lives on, seen from inside it.
    pub fn at_home(&self) -> bool {
        self.room.as_ref().is_some_and(|r| self.homes.first() == Some(&r.building.id) && r.floor == u32::from(r.building.floors > 2) && r.fixtures.iter().any(|f| f.kind == Fit::Tea))
    }
    /// Foot of the stairs, while the way home leads up them.
    pub fn upstairs(&self) -> Option<V3> {
        let r = self.room.as_ref().filter(|r| self.mate.awaits && self.homes.first() == Some(&r.building.id) && r.floor == 0 && !self.at_home() && !r.on_stairs(self.me.pos))?;
        let w = r.way.as_ref()?.well;
        Some(r.frame.point(v3(w.foot, 1.5, (w.zm + w.z1) * 0.5)))
    }
    /// Where the hour finds her: a place in the room, the way she faces, and whether she sits.
    fn habit(&self) -> Option<(V3, f32, bool)> {
        let r = self.room.as_ref()?;
        let at = |kind: Fit, last: bool| {
            let mut all = r.fixtures.iter().filter(|f| f.kind == kind);
            let f = if last { all.next_back() } else { all.next() }?;
            let out = r.frame.dir(f.out());
            let p = r.frame.point(f.pos.xz().at(0.0));
            Some(if kind == Fit::Seat { (p, yaw_of(out), true) } else { (r.slide(p + out * 0.62, 0.25), yaw_of(-out), false) })
        };
        if let Some((p, yaw)) = self.window_chore() {
            return Some((p, yaw, false));
        }
        match self.hour {
            h if (6.5..8.5).contains(&h) || (17.0..19.0).contains(&h) => at(Fit::Stove, false),
            h if (8.5..10.0).contains(&h) => at(Fit::Tea, false),
            h if (10.0..11.5).contains(&h) => at(Fit::Washer, false).or_else(|| at(Fit::Wardrobe, false)),
            h if (12.0..13.0).contains(&h) => at(Fit::Fridge, false),
            h if (15.0..16.0).contains(&h) => at(Fit::Wardrobe, false),
            _ => at(Fit::Seat, true),
        }
    }
    fn mate(&mut self) -> Option<&mut Person> {
        let id = self.mate.id;
        self.people.iter_mut().find(|p| p.id == id && p.mind == Mind::Mate)
    }
    pub fn mate_at(&self) -> Option<V3> {
        self.people.iter().find(|p| p.id == self.mate.id && p.mind == Mind::Mate).map(|p| p.pos)
    }
    fn call_mate(&mut self, at: V3, yaw: f32) {
        self.people.retain(|p| p.mind != Mind::Mate);
        let id = self.next_id();
        let mut p = Person::new(id, Dress::Wife, 17, at, self.bodies.len());
        (p.mind, p.script, p.inside, p.yaw, p.ground) = (Mind::Mate, true, self.room.is_some(), yaw, at.y);
        self.people.push(p);
        self.mate.id = id;
        self.mate.route.clear();
        self.mate.goal = None;
    }
    pub fn part(&mut self, why: [&str; 2]) {
        if self.mate.with {
            self.mate.with = false;
            self.mate.riding = false;
            self.note(tr(why[0], why[1]));
        }
    }
    pub fn run_mate(&mut self, dt: f32) {
        if !self.married() || self.film.is_some() {
            self.mate.abed = false;
            return;
        }
        if !self.mate.greeted {
            self.mate.greeted = true;
            self.receive(
                [NAME, NAME].map(String::from),
                [
                    "Nöbetten çıktım, eve geçtim. Nermin aradı. Anahtarı aldıysan zili çalma, kapıyı kendin aç.".into(),
                    "My shift is over and I'm home. Nermin called. If you have the key, don't ring. Open the door yourself.".into(),
                ],
                None,
            );
        }
        let (me, home, sleeping) = (self.me.pos, self.at_home(), self.sleep.on);
        let late = !(6.5..23.5).contains(&self.hour);
        let danger = self.wanted > 1 || self.me.hp <= 0.0 || self.people.iter().any(|p| p.mind == Mind::Foe && p.alive() && (p.pos - me).len() < 60.0);
        if self.mate.with && danger {
            let w = self.world.clone();
            if let Some(p) = self.mate() {
                (p.mind, p.timer, p.script) = (Mind::Flee, 60.0, false);
                p.leave_towel(&w);
            }
            self.part(["Defne eve döndü.", "Defne went home."]);
        }
        if self.mate.with && self.room.is_none() && self.riding_car().is_some_and(|c| crate::cars::SPECS.get(c.car.kind).is_none_or(|s| s.two())) {
            self.part(["Defne eve yürüyerek döndü.", "Defne walked back home."]);
        }
        self.mate.riding = self.mate.with && self.riding.is_some();
        self.mate.abed = home && !self.mate.with && (sleeping || late) && self.mate.hug <= 0.0;
        let here = self.mate.with || home;
        if !here || self.mate.abed || self.mate.riding {
            self.people.retain(|p| p.mind != Mind::Mate);
            return;
        }
        let indoors = self.room.is_some();
        if self.mate.trail.last().is_none_or(|q| (*q - me).len() > 0.2) {
            self.mate.trail.push(me);
            if self.mate.trail.len() > 90 {
                self.mate.trail.remove(0);
            }
        }
        let lost = self.people.iter().find(|p| p.mind == Mind::Mate).is_none_or(|p| p.inside != indoors || (p.pos - me).len() > 45.0);
        if lost {
            let side = Xf::yaw(self.me.look.x, me).point(v3(0.8, 0.0, 0.7));
            let (at, yaw) = match self.room.as_ref() {
                Some(_) if !self.mate.with => self.habit().map_or((me, 0.0), |h| (h.0, h.1)),
                Some(r) => (r.slide(side, 0.25), self.me.look.x),
                None => {
                    let q = slide(&self.streamer, side, 0.28, 1.7);
                    (q.xz().at(self.world.ground(q.xz()).0), self.me.look.x)
                }
            };
            let at = self.room.as_ref().map_or(at, |r| at.xz().at(r.ground(at.xz().at(me.y))));
            self.call_mate(at, yaw);
        }
        if self.mate.hug > 0.0 {
            return self.embrace(dt);
        }
        // The first time he comes home she walks up to him and speaks first.
        let welcome = home && self.mate.told == 0 && self.done.contains("return");
        // On her feet she stays until the talk is over.
        let talking = home && self.script.as_ref().is_some_and(|s| s.index == usize::MAX) && self.mate().is_some_and(|p| p.anim.sit <= 0.0);
        let goal = if self.mate.with {
            let gap = self.mate_at().map_or(0.0, |p| (p - me).xz().len());
            // At his side while walking, turned towards him when he stops.
            let side = Xf::yaw(self.me.yaw, me).point(v3(0.75, 0.0, if self.me.anim.speed > 0.5 { -0.1 } else { 0.35 }));
            let cabin = self.room.as_ref().and_then(|r| r.beside(me));
            if let Some(at) = cabin {
                Some((at, self.me.yaw, false))
            } else if gap < 1.5 && self.me.anim.speed < 0.3 {
                None
            } else {
                Some((side, self.me.yaw, false))
            }
        } else if welcome || talking {
            let gap = self.mate_at().map_or(0.0, |p| (p - me).xz().len());
            (gap > 1.4).then_some((me, self.me.yaw + PI, false))
        } else {
            self.habit()
        };
        self.stroll(goal, dt);
        if welcome && self.mate_at().is_some_and(|p| (p - me).xz().len() < 2.2) && self.script.is_none() && self.line.is_none() && self.me.hp > 0.0 {
            return self.talk();
        }
        let washer = self.room.as_ref().and_then(|r| r.fixtures.iter().find(|f| f.kind == Fit::Washer).map(|f| r.frame.point(f.pos)));
        if let (Some(at), Some(p)) = (washer, self.mate_at())
            && home
            && (at - p).xz().len() < 0.9
        {
            self.mate_washes(at);
        }
    }
    /// Moves her towards a goal, along the free floor when inside.
    fn stroll(&mut self, goal: Option<(V3, f32, bool)>, dt: f32) {
        let me = self.me.pos;
        let quick = if self.mate.with { (self.me.anim.speed + 0.4).clamp(1.3, 5.6) } else { 1.05 };
        let Some(pos) = self.mate_at() else { return };
        let moved = match (&self.mate.goal, &goal) {
            (Some(a), Some(b)) => (a.0 - b.0).xz().len() > 0.35,
            (None, None) => false,
            _ => true,
        };
        // Pushed off her way, by furniture or the player: look for a new one.
        let astray = self.room.is_some() && self.mate.route.first().is_some_and(|q| (*q - pos).xz().len() > 0.7);
        let climb = self.mate.with && self.room.as_ref().is_some_and(|r| (me.y - pos.y).abs() > 0.3 || r.on_stairs(me) || r.on_stairs(pos));
        if climb {
            let near = self.mate.trail.iter().enumerate().min_by(|a, b| (*a.1 - pos).len2().total_cmp(&(*b.1 - pos).len2())).map_or(0, |a| a.0);
            self.mate.route = self.mate.trail.iter().skip(near + 1).copied().filter(|q| (*q - me).len() > 1.0).collect();
            self.mate.goal = None;
        } else if moved || astray {
            self.mate.route = match (&self.room, &goal) {
                (Some(r), Some(g)) => r.route(r.slide(pos, 0.2), g.0),
                (None, Some(g)) => vec![g.0],
                _ => Vec::new(),
            };
            self.mate.goal = goal;
        }
        while self.mate.route.first().is_some_and(|q| (*q - pos).xz().len() < 0.2) {
            self.mate.route.remove(0);
        }
        let next = self.mate.route.first().copied();
        let arrived = next.is_none();
        let goal = self.mate.goal;
        let seated = arrived && goal.is_some_and(|g| g.2 && (g.0 - pos).xz().len() < 0.6);
        let look = (me - pos).xz();
        let Some(p) = self.mate() else { return };
        let a = &mut p.anim;
        // Up from the chair before going anywhere.
        a.sit = approach(a.sit, f32::from(seated), dt * 1.3);
        a.lounge = 1.0;
        let go = next.filter(|_| a.sit <= 0.0).map_or(V2::default(), |q| (q - pos).xz().norm() * quick.min((q - pos).xz().len() * 4.0 + 0.6));
        p.vel = p.vel.lerp(go.at(0.0), 1.0 - (-8.0 * dt).exp());
        let speed = p.vel.xz().len();
        let want = if speed > 0.25 {
            yaw_of(p.vel)
        } else if seated {
            goal.map_or(p.yaw, |g| g.1)
        } else if look.len() < 2.2 {
            yaw_of(look.at(0.0))
        } else {
            goal.map_or(p.yaw, |g| g.1)
        };
        p.yaw = wrap_angle(p.yaw + wrap_angle(want - p.yaw) * (1.0 - (-7.0 * dt).exp()));
        let (f, r) = (heading(p.yaw), v3(p.yaw.cos(), 0.0, p.yaw.sin()));
        let local = v2(p.vel.dot(r), p.vel.dot(f));
        p.anim.step(local, dt);
        p.anim.look = if look.len() < 4.0 { wrap_angle(yaw_of(look.at(0.0)) - p.yaw).clamp(-0.9, 0.9) } else { 0.0 };
        let (sit, mut q) = (p.anim.sit, p.pos + p.vel * dt);
        if let (true, Some(g)) = (seated, goal) {
            q = q.lerp(g.0, 1.0 - (-6.0 * dt).exp());
        }
        if let (Some(r), false) = (&self.room, seated || sit > 0.0) {
            q = r.slide(q, 0.2);
        }
        let base = match &self.room {
            Some(r) => r.ground(q.xz().at(pos.y)),
            None => {
                q = slide(&self.streamer, q, 0.28, 1.7);
                let step = crate::phys::tread(&self.streamer, q).unwrap_or(f32::MIN);
                damp(q.y, self.world.ground(q.xz()).0.max(step), 14.0, dt)
            }
        };
        q.y = base + SEAT * smooth(0.0, 1.0, sit);
        if let Some(p) = self.mate() {
            p.pos = q;
            p.ground = base;
        }
    }
    fn embrace(&mut self, dt: f32) {
        self.mate.hug = (self.mate.hug - dt).max(0.0);
        let k = smooth(0.0, 0.5, self.mate.hug) * smooth(3.0, 2.5, self.mate.hug);
        let me = self.me.pos;
        let Some(p) = self.mate() else { return };
        let to = (me - p.pos).xz().norm();
        let near = (me.xz() - to * 0.36).at(p.pos.y);
        p.pos = p.pos.lerp(near, 1.0 - (-5.0 * dt).exp());
        p.vel = V3::default();
        p.yaw = yaw_of(to.at(0.0));
        p.anim.step(V2::default(), dt);
        (p.anim.hug, p.anim.look, p.anim.sit) = (k, 0.35 * k, 0.0);
        self.me.vel = V3::default();
        self.me.yaw = yaw_of(-to.at(0.0));
        self.me.anim.hug = k;
        self.me.anim.look = -0.35 * k;
    }
    pub fn embracing(&self) -> bool {
        self.mate.hug > 0.0
    }
    /// Offers to talk when she stands close and no fixture is nearer.
    pub fn near_mate(&self) -> bool {
        let look = heading(self.me.look.x);
        self.mate_at().is_some_and(|p| {
            let d = (p - self.me.pos).xz();
            d.len() < 1.7 && d.norm().dot(look.xz()) > 0.55
        }) && self.script.is_none()
    }
    pub fn open_mate(&mut self) {
        let item = |t: &str, e: &str, act: Buy| Item { name: [t.into(), e.into()], price: 0, act };
        let items = vec![
            item("Konuş", "Talk", Buy::Talk),
            item("Sarıl", "Hold her", Buy::Hug),
            if self.mate.with { item("Sen eve geç", "You go on home", Buy::Part) } else { item("Birlikte çıkalım", "Let's go out together", Buy::Join) },
        ];
        self.shop = Some(Shop { usage: Use::Home, title: Some(NAME), cursor: 0, items });
        audio::ui(Snd::Click);
    }
    pub fn answer_mate(&mut self, act: Buy) {
        self.shop = None;
        match act {
            Buy::Hug => {
                self.mate.hug = 3.0;
                self.me.hp = (self.me.hp + 15.0).min(100.0);
            }
            Buy::Join => {
                self.mate.with = true;
                self.note(tr("Defne seninle geliyor.", "Defne is coming with you."));
            }
            Buy::Part => {
                self.part(["Defne eve geçiyor.", "Defne is heading home."]);
                let w = self.world.clone();
                if let Some(p) = self.mate()
                    && !p.inside
                {
                    (p.mind, p.script) = (Mind::Walk, false);
                    p.leave_towel(&w);
                }
            }
            _ => self.talk(),
        }
    }
    fn talk(&mut self) {
        let name = match STORY.get(self.mate.told) {
            Some((name, after)) if self.done.contains(*after) => {
                self.mate.told += 1;
                *name
            }
            _ => {
                self.mate.small += 1;
                let by_sea = self.room.is_none() && self.world.height(self.me.pos.xz()) < 4.0;
                match self.mate.small % 3 {
                    _ if self.mate.small % 5 == 4 && self.at_home() => ["nurten", "sibel", "hatice"].at(self.mate.small / 5 % 3),
                    0 if by_sea => "sea",
                    0 if self.room.is_none() => "out",
                    1 if self.weather.rain > 0.2 => "rain",
                    _ if (6.0..11.0).contains(&self.hour) => "morning",
                    _ if (11.0..17.0).contains(&self.hour) => "noon",
                    _ if (17.0..22.0).contains(&self.hour) => "evening",
                    _ => "night",
                }
            }
        };
        let machine = script::compile(TALKS, &HOSTS).ok().and_then(|p| Machine::new(Rc::new(p), Some(name)));
        if let Some(m) = machine {
            self.roll_script(m);
        }
    }
    /// What she says on the phone.
    pub fn ring_mate(&mut self) -> [&'static str; 2] {
        if !self.married() {
            return ["Aradığınız kişi nöbette, şu an yanıt veremiyor.", "The person you are calling is on shift and can't answer."];
        }
        if self.mate.with {
            return ["Yanındayım Selim. Bağırsan da duyarım.", "I'm right next to you, Selim. I'd hear you if you whispered."];
        }
        if self.at_home() {
            return ["Yan odadan mı arıyorsun?", "Are you calling me from the next room?"];
        }
        if self.wanted > 0 {
            return ["Siren sesi duyuyorum. Önce onu hallet, sonra ara.", "I can hear sirens. Sort that out first, then call."];
        }
        if self.room.is_none() && self.riding.is_none() && (self.home_door() - self.me.pos.xz()).len() < 220.0 {
            self.mate.with = true;
            return ["Aşağıdaysan bekle, iniyorum.", "If you're downstairs, wait. I'm coming."];
        }
        ["Evdeyim. Mahalleye gelince ara, aşağı inerim.", "I'm at home. Call when you're in the neighbourhood and I'll come down."]
    }
    pub fn save_mate(&self, m: &mut BTreeMap<String, String>) {
        let s = &self.mate;
        m.insert("defne".into(), format!("{} {} {} {}", u8::from(s.with), s.told, s.small, u8::from(s.greeted)));
    }
    pub fn load_mate(&mut self, m: &BTreeMap<String, String>) {
        let v = crate::config::list(m, "defne");
        self.mate = Mate { with: v.at(0) > 0.5, told: v.at(1) as usize, small: v.at(2) as usize, greeted: v.at(3) > 0.5, ..Mate::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_talk_can_be_held() {
        let made = script::compile(TALKS, &HOSTS);
        assert!(made.is_ok(), "{:?}", made.as_ref().err());
        let Ok(p) = made.map(Rc::new) else { return };
        for name in STORY.map(|s| s.0).into_iter().chain(["sea", "out", "rain", "morning", "noon", "evening", "night", "nurten", "sibel", "hatice"]) {
            assert!(Machine::new(p.clone(), Some(name)).is_some(), "{name}");
        }
    }
}
