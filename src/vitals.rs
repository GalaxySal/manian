//! What is inside Selim's computers and how hard each part of them works, from the programs that are open and what they do.
use crate::boot::{FAN, FIRST};
use crate::desk::{APPS, App, Desk, Power, about};
use crate::gadgets::{CARD, DISK};
use crate::game::Game;
use crate::math::*;
use crate::rig::WATCH;
use crate::ui::{Col, icon, tr};
use std::collections::VecDeque;

/// Samples kept, and seconds between two of them.
pub const KEPT: usize = 120;
const STEP: f32 = 0.5;
pub const THREADS: usize = 16;
/// Megabytes the system itself holds, and gigabytes it fills on the disk.
const SYSTEM: f32 = 2150.0;
const INSTALLED: f32 = 41.0;
/// Megabytes a second the radio brings down.
const STREAM: f32 = 0.024;

pub struct Machine {
    pub name: &'static str,
    pub chip: &'static str,
    pub cores: usize,
    pub threads: usize,
    /// Gigahertz at rest, all day long and in a hurry.
    pub clock: [f32; 3],
    pub cache: u32,
    pub graphics: &'static str,
    /// The newest drawing interface its driver speaks.
    pub speaks: &'static str,
    /// Gigabytes of the graphics card's own memory; none if it shares the computer's.
    pub video: f32,
    pub memory: f32,
    pub sticks: &'static str,
    pub screen: &'static str,
}
pub const MACHINES: [Machine; 2] = [
    Machine {
        name: "Lodos Defter 14",
        chip: "Kıvılcım 4U",
        cores: 4,
        threads: 8,
        clock: [0.8, 2.4, 4.2],
        cache: 8,
        graphics: "Kıvılcım Işık 2",
        speaks: "Direct3D 12",
        video: 0.0,
        memory: 16.0,
        sticks: "2 × 8 GB, 5600 MT/s",
        screen: "14\", 1920 × 1200",
    },
    Machine {
        name: "Karayel A7",
        chip: "Kıvılcım 8",
        cores: 8,
        threads: 16,
        clock: [1.2, 3.8, 5.1],
        cache: 32,
        graphics: "Bora 700",
        speaks: "Direct3D 12",
        video: 8.0,
        memory: 32.0,
        sticks: "2 × 16 GB, 6000 MT/s",
        screen: "Poyraz Ufuk 27, 2560 × 1600",
    },
];
pub struct Drive {
    pub name: &'static str,
    pub size: f32,
    /// Megabytes a second at best.
    pub pace: f32,
    pub kind: &'static str,
}
const FAST: Drive = Drive { name: "Karayel S1", size: 1000.0, pace: 6800.0, kind: "NVMe SSD" };
const PLAIN: [Drive; 2] = [Drive { name: "Kıyı D0", size: 512.0, pace: 540.0, kind: "SATA SSD" }, Drive { name: "Kıyı D1", size: 1000.0, pace: 540.0, kind: "SATA SSD" }];

pub fn machine(tower: bool) -> &'static Machine {
    let [a, b] = &MACHINES;
    if tower { b } else { a }
}
/// The disks of a computer, and which of them the system starts from.
pub fn drives(g: &Game, tower: bool) -> (Vec<&'static Drive>, usize) {
    let [a, b] = &PLAIN;
    match (tower, g.rig.parts.at(DISK)) {
        (false, new) => (vec![if new { &FAST } else { a }], 0),
        (true, true) => (vec![&FAST, b], usize::from(g.rig.board.at(FIRST) == 1)),
        (true, false) => (vec![b], 0),
    }
}
/// Decimal comma in Turkish.
pub fn num(v: f32, n: usize) -> String {
    let s = format!("{v:.n$}");
    if tr("", "e").is_empty() { s.replace('.', ",") } else { s }
}
pub fn clock(tower: bool) -> String {
    format!("{} GHz", num(machine(tower).clock[1], 1))
}
/// Everything a buyer would ask about the machine.
pub fn specs(g: &Game, tower: bool) -> Vec<(&'static str, String)> {
    let m = machine(tower);
    let video = if m.video > 0.0 { format!("{}, {:.0} GB", m.graphics, m.video) } else { format!("{}, {}", m.graphics, tr("ortak bellek", "shared memory")) };
    vec![
        (tr("Bilgisayar", "Computer"), m.name.into()),
        (tr("İşlemci", "Processor"), format!("{}, {} {}, {}", m.chip, m.cores, tr("çekirdek", "cores"), clock(tower))),
        (tr("Bellek", "Memory"), format!("{:.0} GB ({})", m.memory, m.sticks)),
        (tr("Ekran kartı", "Graphics"), video),
        (tr("Disk", "Storage"), drives(g, tower).0.iter().map(|d| format!("{} {:.0} GB", d.name, d.size)).collect::<Vec<_>>().join(", ")),
        (tr("Ekran", "Display"), m.screen.into()),
        (tr("Grafik arabirimi", "Graphics interface"), m.speaks.into()),
    ]
}

/// What a program takes: percent of the processor, megabytes, megabytes a second from the disk, megabits a second, percent of the graphics card.
#[derive(Default, Clone, Copy, Debug)]
pub struct Need(pub [f32; 5]);
pub const CPU: usize = 0;
pub const MEM: usize = 1;
pub const IO: usize = 2;
pub const NET: usize = 3;
pub const GPU: usize = 4;

pub struct Proc {
    pub name: [&'static str; 2],
    pub sign: char,
    pub col: Col,
    /// The program behind it; parts of the system have none and cannot be ended.
    pub app: Option<App>,
    pub need: Need,
}
#[derive(Default, Clone, Copy)]
pub struct Sample {
    /// Percent of processor, memory and graphics card.
    pub cpu: f32,
    pub mem: f32,
    pub gpu: f32,
    /// Megabytes read and written a second by the system's disk.
    pub disk: [f32; 2],
    /// Megabits a second down and up.
    pub net: [f32; 2],
    /// Megabytes of graphics memory.
    pub video: f32,
    /// Degrees of processor and graphics card.
    pub hot: [f32; 2],
    pub threads: [f32; THREADS],
}
#[derive(Default)]
pub struct Vitals {
    pub past: VecDeque<Sample>,
    pub list: Vec<Proc>,
    /// The hour it was switched on, and how long that took.
    pub since: f32,
    pub took: f32,
    wait: f32,
    count: u32,
    /// Traffic counter of the line when last looked at.
    line: f32,
    /// Megabytes read since the last sample for programs that were just opened.
    fetch: f32,
}
impl Vitals {
    pub fn now(&self) -> Sample {
        self.past.back().copied().unwrap_or_default()
    }
}
/// A steady wobble around one, so that no reading stands still.
fn stir(k: u32, count: u32, much: f32) -> f32 {
    1.0 + (hash2(k as i32, count as i32, 77) % 1000) as f32 / 500.0 * much - much
}
/// Megabytes a program holds once open.
fn holds(a: App) -> f32 {
    match a {
        App::Race => 3900.0,
        App::Maps => 262.0,
        App::Web => 148.0,
        App::Mail => 96.0,
        App::Lights => 71.0,
        App::Files => 66.0,
        App::Settings => 61.0,
        App::Music => 54.0,
        App::Programs => 48.0,
        App::Monitor => 39.0,
        App::Snake | App::Mines | App::Notes => 28.0,
        App::Calc | App::Prompt => 16.0,
    }
}

impl Desk {
    /// A machine that is switched on starts from nothing and reads the system from the disk.
    pub fn new_vitals(&mut self) {
        *self.vitals_mut() = Vitals { fetch: 900.0, ..Vitals::default() };
    }
    pub fn vitals(&self) -> &Vitals {
        let [a, b] = &self.pulse;
        if self.here { b } else { a }
    }
    fn vitals_mut(&mut self) -> &mut Vitals {
        let [a, b] = &mut self.pulse;
        if self.here { b } else { a }
    }
    /// Real milliseconds a frame has taken lately.
    pub fn frame(&self) -> f32 {
        (self.laps.iter().sum::<f32>() / self.laps.len().max(1) as f32).max(0.1)
    }
    pub fn run_vitals(&mut self, g: &Game, dt: f32) {
        match self.power {
            Power::Boot(_) => {
                self.vitals_mut().took += dt;
                return;
            }
            Power::Off | Power::Board | Power::Down(_) => return,
            _ => {}
        }
        let v = self.vitals_mut();
        if v.since == 0.0 {
            (v.since, v.line) = (g.hours().max(0.01), g.net.used);
        }
        v.wait -= dt;
        if v.wait > 0.0 {
            return;
        }
        v.wait = STEP;
        v.count += 1;
        let count = v.count;
        // The line is counted over a week and starts again.
        let mb = (g.net.used - v.line).max(0.0) / STEP;
        v.line = g.net.used;
        let list = self.processes(g, mb, count);
        let opened = self.wins.iter().filter(|w| w.fresh()).map(|w| holds(w.app)).sum::<f32>();
        let tower = self.here;
        let v = self.vitals_mut();
        v.list = list;
        v.fetch += opened;
        v.sample(g, tower, mb);
    }
    fn processes(&self, g: &Game, mb: f32, count: u32) -> Vec<Proc> {
        let tower = self.here;
        let m = machine(tower);
        let fps = 1000.0 / self.frame();
        let up = self.power == Power::Up;
        let racing = self.racing(g);
        let (load, update) = (self.fetching(), g.rollout.updating());
        let radio = if g.cell.tune > 0 && g.online() { STREAM } else { 0.0 };
        let mut left = (mb - radio).max(0.0);
        let mut list = Vec::new();
        for (i, w) in self.wins.iter().enumerate() {
            let shown = up && w.shown();
            // One thread lays the window out for every frame; its share of the whole processor.
            let drawn = if shown { w.cost.0 * fps * 0.1 / m.threads as f32 } else { 0.0 };
            let mut n = [drawn, holds(w.app), 0.0, 0.0, if shown { w.cost.1 as f32 * fps / 160_000.0 / if tower { 2.2 } else { 1.0 } } else { 0.0 }];
            match w.app {
                App::Race if racing => (n[CPU], n[GPU]) = (n[CPU] + 23.0, 81.0),
                App::Race if tower => n[CPU] += 1.4,
                App::Race => n[MEM] = 40.0,
                App::Web => n[MEM] += self.web.tabs.len() as f32 * 74.0,
                App::Notes => n[MEM] += self.page.text.len() as f32 / 1024.0,
                App::Music => n[NET] += radio * 8.0,
                App::Programs if load == Some(true) => (n[NET], n[IO], left) = (n[NET] + left * 8.0, left, 0.0),
                App::Programs if load == Some(false) => (n[CPU], n[IO]) = (n[CPU] + 5.0, 170.0),
                _ => {}
            }
            let (_, sign, col, _) = about(w.app);
            let name = APPS.iter().find(|a| a.0 == w.app).map_or([""; 2], |a| a.1);
            for v in &mut n {
                *v *= stir(i as u32 * 7 + name[0].len() as u32, count, 0.06);
            }
            list.push(Proc { name, sign, col, app: Some(w.app), need: Need(n) });
        }
        let sound = g.lofi().is_some() || g.cell.tune > 0;
        let shapes = self.wins.iter().filter(|w| w.shown()).map(|w| w.cost.1 as f32).sum::<f32>() + 260.0;
        let updates = match update {
            Some(true) => Need([0.9, 96.0, left, left * 8.0, 0.0]),
            Some(false) => Need([7.0, 210.0, 190.0, 0.0, 0.0]),
            None => Need([0.0, 24.0, 0.0, 0.0, 0.0]),
        };
        if update == Some(true) {
            left = 0.0;
        }
        // Whatever is left on the line was asked for by the browser.
        if let Some(w) = list.iter_mut().find(|p| p.app == Some(App::Web)) {
            w.need.0[NET] += left * 8.0;
        }
        let follows = tower && g.rig.lit && g.rig.ring == WATCH;
        let gray = [92, 102, 114, 255];
        for (k, (name, sign, need)) in [
            (["Liman çekirdeği", "Liman kernel"], icon::GEAR, Need([0.4, 312.0, 0.1, 0.0, 0.0])),
            (["Pencere yöneticisi", "Window manager"], icon::MOST, Need([0.3, 118.0, 0.0, 0.0, shapes * fps / 90_000.0 / if tower { 2.2 } else { 1.0 }])),
            (["Ses hizmeti", "Sound service"], icon::VOLUME, Need([if sound { 0.5 } else { 0.0 }, 34.0, 0.0, 0.0, 0.0])),
            (["Ağ hizmeti", "Network service"], icon::WIFI, Need([mb * 0.12, 42.0, 0.0, if g.online() { 0.02 } else { 0.0 }, 0.0])),
            (
                ["Işık hizmeti", "Light service"],
                icon::BULB,
                Need([
                    if follows {
                        0.8
                    } else if g.rig.lit {
                        0.2
                    } else {
                        0.0
                    },
                    27.0,
                    0.0,
                    0.0,
                    0.0,
                ]),
            ),
            (["Güncelleme hizmeti", "Update service"], icon::AGAIN, updates),
            (["Dosya dizini", "File index"], icon::FOLDER, Need([if count < 40 { 2.4 } else { 0.0 }, 88.0, if count < 40 { 14.0 } else { 0.0 }, 0.0, 0.0])),
        ]
        .into_iter()
        .enumerate()
        {
            let need = Need(need.0.map(|v| v * stir(100 + k as u32, count, 0.12)));
            list.push(Proc { name, sign, col: gray, app: None, need });
        }
        list
    }
}
impl Vitals {
    fn sample(&mut self, g: &Game, tower: bool, mb: f32) {
        let m = machine(tower);
        let (disks, first) = drives(g, tower);
        let pace = disks.get(first).map_or(540.0, |d| d.pace);
        let sum = |k: usize| self.list.iter().map(|p| p.need.0.at(k)).sum::<f32>();
        // Programs just opened are read at the pace of the disk and unpacked by the processor.
        let read = (self.fetch / STEP).min(pace * 0.6);
        self.fetch = (self.fetch - read * STEP).max(0.0);
        let cpu = (sum(CPU) + 30.0 * (read / 700.0).min(1.0)).min(100.0);
        let was = self.now();
        let before = if self.past.is_empty() { [38.0, 36.0] } else { was.hot };
        let cool = if tower { [1.12, 1.0, 0.86].at(g.rig.board.at(FAN)) } else { 1.15 };
        let gpu = sum(GPU).min(100.0);
        let hot = [(before[0], 34.0 + (cpu * 0.95).sqrt() * 5.0 * cool), (before[1], 33.0 + (gpu * 0.95).sqrt() * 4.1 * cool)].map(|(now, to)| damp(now, to, 0.12, STEP));
        let mut threads = [0.0; THREADS];
        let share: Vec<f32> = (0..m.threads as u32).map(|k| stir(300 + k, self.count, 0.45) * stir(400 + k, 0, 0.4)).collect();
        let mean = share.iter().sum::<f32>() / m.threads as f32;
        for (t, s) in threads.iter_mut().zip(&share) {
            *t = (cpu * s / mean).min(100.0);
        }
        let own = if m.video > 0.0 { 420.0 } else { 260.0 };
        let race = self.list.iter().any(|p| p.app == Some(App::Race));
        let down = (sum(NET)).max(mb * 8.0);
        self.past.push_back(Sample {
            cpu,
            gpu,
            mem: self.held() / (m.memory * 1024.0) * 100.0,
            disk: [read, sum(IO)],
            net: [down, down * 0.035],
            video: own + self.list.len() as f32 * 21.0 + if race && tower { 3400.0 } else { 0.0 },
            hot,
            threads,
        });
        while self.past.len() > KEPT {
            self.past.pop_front();
        }
    }
    /// Megabytes in use.
    pub fn held(&self) -> f32 {
        SYSTEM + self.list.iter().map(|p| p.need.0.at(MEM)).sum::<f32>()
    }
    /// Gigahertz right now: the chip sleeps, works and hurries.
    pub fn pace(&self, tower: bool) -> f32 {
        let [rest, base, top] = machine(tower).clock;
        let c = self.now().cpu;
        lerp(lerp(rest, base, smooth(0.0, 9.0, c)), top, smooth(6.0, 45.0, c)) * stir(500, self.count, 0.012)
    }
}
/// Gigabytes the system and the programs that are installed take.
pub fn filled(g: &Game) -> f32 {
    INSTALLED + APPS.iter().filter(|a| g.rig.shelf.has(a.0)).map(|a| crate::programs::weight(a.0)).sum::<f32>() / 1024.0
}
/// Whether the wireless card was changed.
pub fn radio_card(g: &Game, tower: bool) -> &'static str {
    match (tower, g.rig.parts.at(CARD)) {
        (false, true) => "Karayel Ağ 6",
        (false, false) => "Lodos Ağ 5",
        _ => "Karayel A7 Ağ",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_add_up() {
        let list = [App::Race, App::Web].map(|a| Proc { name: ["a", "b"], sign: 'a', col: [0; 4], app: Some(a), need: Need([12.0, holds(a), 0.0, 1.0, 20.0]) });
        let mut v = Vitals { list: list.into(), ..Vitals::default() };
        assert_eq!(v.held(), SYSTEM + holds(App::Race) + holds(App::Web));
        assert!((0..400).all(|k| (0.94..=1.06).contains(&stir(3, k, 0.06))));
        let idle = v.pace(true);
        v.past.push_back(Sample { cpu: 60.0, ..Sample::default() });
        assert!(idle < v.pace(true) && v.pace(true) < 5.3);
        assert!(MACHINES.iter().all(|m| m.threads <= THREADS && m.clock.is_sorted()));
    }
}
