//! Software and the people behind it: releases for Selim's devices, the developers who write them, and the crews who bring them to street cabinets.
use crate::agents::{Mind, Person, Role};
use crate::audio::{self, Snd};
use crate::cars;
use crate::city::Use;
use crate::desk::{Pen, Tap};
use crate::game::{Buy, Game, Item, Shop};
use crate::math::*;
use crate::people::Dress;
use crate::ui::{Col, icon, tr};
use crate::world::{HALF_W, KERB, STREET, WALK_W, World, Zone, ci, inset};
use std::collections::BTreeMap;

pub const LAPTOP: usize = 0;
pub const MODEM: usize = 1;
pub const PHONE: usize = 2;
pub const TV: usize = 3;
const STEPS: usize = 3;
const HOUSE: &str = "Lodos";

struct Product {
    name: &'static str,
    /// Main version, the lead developer, and the day of the first release.
    main: u32,
    lead: &'static str,
    from: u32,
    size: f32,
    notes: [[&'static str; 2]; STEPS],
}
const PRODUCTS: [Product; 4] = [
    Product {
        name: "Liman",
        main: 3,
        lead: "Ece Tunalı",
        from: 2,
        size: 640.0,
        notes: [
            ["Pusula sayfaları önden indirir, daha çabuk açar.", "Pusula fetches pages ahead and opens them sooner."],
            ["Bağlantı sıkıştırması eklendi, sayfalar daha küçük iner.", "Connections are compressed, so pages come down smaller."],
            ["Pusula'nın önbelleği yeniden yazıldı.", "Pusula's cache has been rewritten."],
        ],
    },
    Product {
        name: "Kıyı Modem",
        main: 2,
        lead: "Barış Kemer",
        from: 4,
        size: 48.0,
        notes: [
            ["Modem hattı daha kısa sürede buluyor.", "The modem finds the line in less time."],
            ["Kablosuz ağ duvar arkasında biraz daha hızlı.", "Wireless is a little faster behind walls."],
            ["Açılış ve hat seçimi iyileştirildi.", "Start-up and line selection improved."],
        ],
    },
    Product {
        name: "Martı",
        main: 5,
        lead: "Derin Uslu",
        from: 6,
        size: 210.0,
        notes: [
            ["Ekran kapalıyken pil daha yavaş azalıyor.", "The battery drains more slowly with the screen off."],
            ["Radyo dinlerken harcanan pil azaldı.", "Listening to the radio uses less battery."],
            ["Arka plandaki işler birleştirildi, pil daha uzun gidiyor.", "Background work is grouped, so the battery lasts longer."],
        ],
    },
    Product {
        name: "Yelken",
        main: 1,
        lead: "Nehir Akay",
        from: 8,
        size: 380.0,
        notes: [
            ["Televizyon ana ekranı daha çabuk geliyor.", "The TV home screen comes up faster."],
            ["Menüler arası geçiş hızlandı.", "Moving between menus is quicker."],
            ["Açılış yeniden düzenlendi.", "Start-up has been reworked."],
        ],
    },
];
/// Days between two releases of one product.
const GAP: u32 = 6;
const INSTALL: f32 = 5.0;
/// Seconds a cabinet needs, and what a round of three pays.
const FLASH: f32 = 4.0;
const WAGE: i64 = 240;

struct Load {
    k: usize,
    left: f32,
    install: f32,
}
struct Round {
    stops: Vec<V2>,
    next: usize,
    done: f32,
}
struct Crew {
    cell: (i32, i32),
    ids: [u32; 2],
    van: u32,
}
#[derive(Default)]
pub struct Rollout {
    /// Release each device runs, counted from none.
    pub runs: [u32; 4],
    told: [u32; 4],
    load: Option<Load>,
    crew: Option<Crew>,
    round: Option<Round>,
    wait: f32,
}
impl Rollout {
    /// Whether the laptop's own system is coming down or, if not, being put in.
    pub fn updating(&self) -> Option<bool> {
        self.load.as_ref().filter(|l| l.k == LAPTOP).map(|l| l.left > 0.0)
    }
}

/// By the kerb a few steps from the cabinet, on the side away from the crossing.
fn van_place(w: &World, at: V2, yaw: f32) -> Option<V2> {
    let f = Xf::yaw(yaw, at.at(0.0));
    let room = |p: V2| (p - w.node(crate::agents::road_node(w, p))).len();
    [-7.5, 7.5, -11.0, 11.0].map(|x| f.point(v3(x, 0.0, -(WALK_W.at(STREET as usize) + KERB))).xz()).into_iter().max_by(|a, b| room(*a).total_cmp(&room(*b))).filter(|p| room(*p) > 15.0)
}
/// The street cabinet of a block, if it has one: its place and the way it faces.
pub fn cabinet(w: &World, c: (i32, i32)) -> Option<(V2, f32)> {
    if !hash2(c.0, c.1, 701).is_multiple_of(3) || !matches!(w.zone.at(ci(c.0, c.1)), Zone::Center | Zone::Old | Zone::Housing | Zone::Suburb | Zone::Village) {
        return None;
    }
    let sides = w.sides(c);
    let k = (0..4usize).find(|k| sides.at(*k) >= STREET)?;
    let walk = inset(w.corners(c), sides.map(|k| HALF_W.at(k as usize) + WALK_W.at(k as usize)));
    let (a, b) = (walk.at(k), walk.at((k + 1) % 4));
    let t = (b - a).norm();
    Some((a + t * 1.7 - t.perp() * 0.3, yaw_of((-t.perp()).at(0.0))))
}
fn version(k: usize, step: u32) -> String {
    PRODUCTS.get(k).map_or(String::new(), |p| format!("{} {}.{step}", p.name, p.main))
}

impl Game {
    /// How far a device has come, 0 to 3.
    pub fn runs(&self, k: usize) -> f32 {
        self.rollout.runs.at(k) as f32
    }
    fn out(&self, k: usize) -> u32 {
        PRODUCTS.get(k).filter(|p| self.day >= p.from).map_or(0, |p| (1 + (self.day - p.from) / GAP).min(STEPS as u32))
    }
    /// The release of a product its developers are busy with, counted from none.
    pub fn work_on(&self, k: usize) -> usize {
        let out = self.out(k) as usize;
        if self.due_today(k).is_some() { out - 1 } else { out.min(STEPS - 1) }
    }
    /// The news on the day a release goes out.
    pub fn due_today(&self, k: usize) -> Option<String> {
        let (p, out) = (PRODUCTS.get(k)?, self.out(k));
        (out > 0 && self.day == p.from + (out - 1) * GAP).then(|| {
            let [a, b] = p.notes.at(out as usize - 1);
            format!("{} {}: {}", version(k, out), tr("bugün çıkıyor", "goes out today"), tr(a, b))
        })
    }
    /// The computers' system as a bare number.
    pub fn release(&self) -> String {
        self.system_name(LAPTOP).split_once(' ').map_or(String::new(), |s| s.1.into())
    }
    pub fn system_name(&self, k: usize) -> String {
        version(k, self.rollout.runs.at(k))
    }
    pub fn fetch_update(&mut self, k: usize) {
        let ready = self.out(k) > self.rollout.runs.at(k) && self.rollout.load.is_none();
        if let Some(p) = PRODUCTS.get(k).filter(|_| ready && self.online()) {
            self.rollout.load = Some(Load { k, left: p.size, install: INSTALL });
            audio::ui(Snd::Click);
        }
    }
    pub fn run_rollout(&mut self, dt: f32) {
        for (k, p) in PRODUCTS.iter().enumerate() {
            let out = self.out(k);
            if out > self.rollout.told.at(k) {
                put(&mut self.rollout.told, k, out);
                let note = p.notes.at(out as usize - 1);
                let who = [format!("{HOUSE} Yazılım"), format!("{HOUSE} Software")];
                let text = |lang: usize, a: &str, b: &str| format!("{} {a} {} {b} {}", version(k, out), note.at(lang), p.lead);
                self.receive(who, [text(0, "yayında.", "Laptoptaki Ayarlar'dan yükleyebilirsin. Ekip:"), text(1, "is out.", "Install it from Settings on your laptop. Team:")], None);
                break;
            }
        }
        let (online, rate) = (self.online(), self.speed() / 8.0);
        let mut moved = 0.0;
        let mut ready = None;
        if let Some(l) = &mut self.rollout.load {
            if l.left > 0.0 {
                if online {
                    moved = (rate * dt).min(l.left);
                    l.left -= moved;
                    if l.left < 0.01 {
                        l.left = 0.0;
                    }
                }
            } else {
                l.install -= dt;
                ready = (l.install <= 0.0).then_some(l.k);
            }
        }
        if moved > 0.0 {
            self.transfer(moved);
        }
        if let Some(k) = ready {
            self.rollout.load = None;
            let now = self.rollout.runs.at(k) + 1;
            put(&mut self.rollout.runs, k, now);
            self.note(format!("{} {}", version(k, now), tr("yüklendi", "installed")));
        }
        self.run_crew(dt);
    }
    fn run_crew(&mut self, dt: f32) {
        if self.room.is_some() {
            return;
        }
        let here = self.me.pos.xz();
        if let Some(c) = &self.rollout.crew {
            if !self.people.iter().any(|p| c.ids.contains(&p.id)) {
                self.rollout.crew = None;
            }
            return;
        }
        self.rollout.wait -= dt;
        if self.rollout.wait > 0.0 {
            return;
        }
        self.rollout.wait = 2.0;
        if !(9.0..17.5).contains(&self.hour) || self.weather.rain > 0.3 {
            return;
        }
        let w = self.world.clone();
        let (i, j) = World::cell_of(here);
        let near = (-3..=3).flat_map(|b| (-3..=3).map(move |a| (i + a, j + b))).filter(|c| hash2(c.0, c.1, self.day).is_multiple_of(2)).find_map(|c| {
            let (p, yaw) = cabinet(&w, c)?;
            (68.0..150.0).contains(&(p - here).len()).then_some((c, p, yaw))
        });
        let Some((cell, at, yaw)) = near else { return };
        let f = Xf::yaw(yaw, at.at(0.0));
        let mut ids = [0; 2];
        for (n, (x, z, turn, crouch)) in [(0.0, -0.72, PI, 0.72), (0.95, -0.6, PI * 0.8, 0.0)].into_iter().enumerate() {
            let q = f.point(v3(x, 0.0, z)).xz();
            let id = self.next_id();
            let mut p = Person::new(id, Dress::Tech, hash2(cell.0, cell.1, self.day * 2 + n as u32), q.at(w.ground(q).0), self.bodies.len());
            (p.mind, p.yaw) = (Mind::Crew, wrap_angle(yaw + turn));
            (p.anim.crouch, p.anim.phone) = (crouch, f32::from(n == 1));
            self.people.push(p);
            put(&mut ids, n, id);
        }
        let van = if let Some(kerb) = van_place(&w, at, yaw)
            && self.cars.iter().all(|c| (c.car.pos.xz() - kerb).len() > 6.0)
        {
            let n = self.add_car(cars::VAN, kerb.at(0.0), yaw + PI * 0.5, Role::Parked, hash2(cell.0, cell.1, 5));
            self.cars.get_mut(n).map_or(0, |u| {
                (u.car.livery, u.car.tint) = (0, [0.86, 0.84, 0.78, 0.4]);
                u.car.id
            })
        } else {
            0
        };
        self.rollout.crew = Some(Crew { cell, ids, van });
    }
    pub fn open_studio(&mut self) {
        let item = |t: &str, e: &str, act: Buy| Item { name: [t.into(), e.into()], price: 0, act };
        let items = vec![item("Neler üzerinde çalışıyorsunuz?", "What are you working on?", Buy::Plans), item("Saha ekibinde iş var mı?", "Any work with the field crew?", Buy::Round)];
        self.shop = Some(Shop { usage: Use::Studio, title: None, cursor: 0, items });
        audio::ui(Snd::Click);
    }
    pub fn answer_studio(&mut self, act: Buy) {
        self.shop = None;
        if act == Buy::Plans {
            // The product whose next release is closest.
            let next = PRODUCTS.iter().enumerate().filter(|(k, _)| self.out(*k) < STEPS as u32).min_by_key(|(k, p)| p.from + self.out(*k) * GAP);
            return self.note(match next {
                Some((k, p)) => {
                    let days = (p.from + self.out(k) * GAP).saturating_sub(self.day);
                    let name = version(k, self.out(k) + 1);
                    format!("{name}, {days} {} {}", tr("gün sonra çıkıyor. Başında duran:", "days to go. Led by"), p.lead)
                }
                None => tr("Bütün sürümler yayında. Şimdi hata raporlarını okuyoruz.", "Everything is released. We're reading bug reports now.").into(),
            });
        }
        if self.script.is_some() || self.job.is_some() || self.rollout.round.is_some() {
            return self.note(tr("Önce elindeki işi bitir.", "Finish the job you have first."));
        }
        let w = self.world.clone();
        let here = self.me.pos.xz();
        let (i, j) = World::cell_of(here);
        let mut all: Vec<V2> = (-12..=12).flat_map(|b| (-12..=12).map(move |a| (i + a, j + b))).filter_map(|c| cabinet(&w, c)).map(|c| c.0).filter(|p| (*p - here).len() > 90.0).collect();
        all.sort_by(|a, b| (*a - here).len2().total_cmp(&(*b - here).len2()));
        let pick = self.day as usize % 3;
        let stops: Vec<V2> = all.into_iter().skip(pick).step_by(3).take(3).collect();
        if stops.len() < 3 {
            return self.note(tr("Bu çevrede dolap kalmadı.", "There are no cabinets left around here."));
        }
        self.rollout.round = Some(Round { stops, next: 0, done: 0.0 });
        self.stats.jobs += 1;
        self.note(tr("Yükleme cihazı sende. Üç dolap haritada sırayla işaretlenecek.", "You have the flashing unit. The three cabinets will be marked one after another."));
    }
    pub fn round_stop(&self) -> Option<V2> {
        self.rollout.round.as_ref().and_then(|r| r.stops.get(r.next)).copied()
    }
    /// Work on a cabinet while the key is held; true when it takes the key.
    pub fn flash(&mut self, key: &str, held: bool, dt: f32) -> bool {
        let Some(at) = self.round_stop().filter(|p| (*p - self.me.pos.xz()).len() < 1.7) else { return false };
        let Some(r) = &mut self.rollout.round else { return false };
        r.done = if held { r.done + dt / FLASH } else { (r.done - dt * 0.5).max(0.0) };
        let (k, done) = (r.next, r.done);
        if done >= 1.0 {
            (r.next, r.done) = (k + 1, 0.0);
            audio::play(Snd::Click, at.at(self.me.pos.y + 0.8), 0.8);
            if k + 1 == r.stops.len() {
                self.rollout.round = None;
                self.earn(WAGE);
                self.note(tr("Üç dolap da yeni sürümde.", "All three cabinets run the new release."));
            } else {
                self.note(format!("{} {}/3", tr("Dolap güncellendi:", "Cabinet updated:"), k + 1));
            }
            return true;
        }
        self.prompt = Some(format!("{key}  {} %{:.0}", tr("Basılı tut, sürümü yükle", "Hold to load the release"), done * 100.0));
        true
    }
    pub fn save_rollout(&self, m: &mut BTreeMap<String, String>) {
        let r = &self.rollout;
        m.insert("rollout".into(), r.runs.iter().chain(&r.told).map(u32::to_string).collect::<Vec<_>>().join(" "));
    }
    pub fn load_rollout(&mut self, m: &BTreeMap<String, String>) {
        let l: Vec<u32> = crate::config::list(m, "rollout").into_iter().map(|v| (v as u32).min(STEPS as u32)).collect();
        self.rollout = Rollout { runs: std::array::from_fn(|k| l.get(k).copied().unwrap_or(0)), told: std::array::from_fn(|k| l.get(k + 4).copied().unwrap_or(0)), ..Rollout::default() };
    }
    /// What a member of the crew says about the cabinet.
    pub fn crew_line(&self, seed: u32) -> [String; 2] {
        let step = self.out(MODEM);
        let left = self.rollout.crew.as_ref().map_or(1, |c| 1 + hash2(c.cell.0, c.cell.1, c.van) % 4);
        if seed.is_multiple_of(2) {
            [format!("Dolaba {} yüklüyoruz. Bugün {left} dolap daha var.", version(MODEM, step)), format!("We're loading {} on this cabinet. {left} more to go today.", version(MODEM, step))]
        } else {
            ["Yükleme bitmeden kablo çekilmez. Bunu herkes bir kere öğrenir.".into(), "Never pull a cable before it finishes. Everybody learns that once.".into()]
        }
    }
    #[cfg(feature = "probe")]
    pub fn probe_crew(&mut self) {
        let w = self.world.clone();
        let (i, j) = World::cell_of(self.me.pos.xz());
        let all: Vec<f32> = (-3..=3).flat_map(|b| (-3..=3).map(move |a| (i + a, j + b))).filter_map(|c| cabinet(&w, c)).map(|c| (c.0 - self.me.pos.xz()).len().round()).collect();
        println!("  cabinets {all:?} rain {} wait {}", self.weather.rain, self.rollout.wait);
        println!("  crew {:?} round {:?} runs {:?} load {:?}", self.rollout.crew.as_ref().map(|c| c.cell), self.round_stop(), self.rollout.runs, self.rollout.load.as_ref().map(|l| l.left));
        let Some(c) = &self.rollout.crew else { return };
        let Some((p, yaw)) = cabinet(&self.world, c.cell) else { return };
        let q = Xf::yaw(yaw, p.at(0.0)).point(v3(2.4, 0.0, -3.2)).xz();
        self.me.pos = q.at(self.world.ground(q).0);
        self.me.look = v2(yaw_of((p - q).at(0.0)), -0.12);
    }
    /// Jumps from cabinet to cabinet.
    #[cfg(feature = "probe")]
    pub fn probe_round(&mut self) {
        println!("  round {:?} money {}", self.round_stop(), self.me.money);
        if let Some(p) = self.round_stop() {
            let q = p + v2(0.6, 0.6);
            self.me.pos = q.at(self.world.ground(q).0);
            (self.room, self.riding) = (None, None);
        }
    }
}

/// The section of the laptop's settings that lists every device with its release.
pub fn page(p: &mut Pen, g: &Game, dim: Col) {
    p.label(tr("Güncellemeler", "Updates"));
    for k in 0..PRODUCTS.len() {
        row(p, g, k, dim);
    }
}
/// One device with the release it runs and the one waiting for it.
pub fn row(p: &mut Pen, g: &Game, k: usize, dim: Col) {
    if let Some(q) = PRODUCTS.get(k) {
        let (runs, out) = (g.rollout.runs.at(k), g.out(k));
        let sign = [icon::LAPTOP, icon::WIFI, icon::CALL, icon::PLAY].at(k);
        let load = g.rollout.load.as_ref().filter(|l| l.k == k);
        let (state, sub, tap) = match load {
            Some(l) if l.left > 0.0 && !g.online() => (tr("Bekliyor", "Waiting").to_string(), tr("İnternet gelince sürer", "Resumes when you're online").to_string(), None),
            Some(l) if l.left > 0.0 => (format!("%{:.0}", (1.0 - l.left / q.size) * 100.0), format!("{:.0} / {:.0} MB", q.size - l.left, q.size), None),
            Some(_) => (tr("Kuruluyor", "Installing").to_string(), version(k, runs + 1), None),
            None if out > runs => {
                let note = q.notes.at(runs as usize);
                (tr("Yükle", "Install").to_string(), format!("{}: {}", version(k, runs + 1), tr(note[0], note[1])), Some(Tap::Update(k)))
            }
            None => (tr("Güncel", "Up to date").to_string(), format!("{}, {}", version(k, runs), q.lead), None),
        };
        p.row((sign, [24, 92, 96, 255]), q.name, &sub, (&state, dim), tap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_crew_never_parks_on_a_crossing() {
        let w = World::generate();
        let n = crate::world::N as i32;
        let all: Vec<_> = (0..n * n).filter_map(|i| cabinet(&w, (i % n, i / n))).collect();
        let vans: Vec<V2> = all.iter().filter_map(|(p, yaw)| van_place(&w, *p, *yaw)).collect();
        assert!(vans.len() * 10 > all.len() * 8, "{} of {}", vans.len(), all.len());
        assert!(vans.iter().all(|p| (*p - w.node(crate::agents::road_node(&w, *p))).len() > 15.0));
    }
}
