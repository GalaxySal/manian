//! Switching the computers on and off: the maker's mark, the board's own screens, the system coming up and going down.
use crate::audio::{self, Snd};
use crate::config::Input;
use crate::desk::{Desk, H, Pen, Power, Tap, W, WHITE, sail};
use crate::gadgets::DISK;
use crate::game::Game;
use crate::math::*;
use crate::ui::{Col, Font, Ui, fade, tr};
use crate::vitals::{clock, drives, machine};

const DARK: Col = [4, 5, 7, 255];
const GLOW: Col = [110, 214, 224, 255];
const PALE: Col = [176, 186, 194, 255];
const MARK: Col = [214, 92, 58, 255];
/// Seconds of a full shutdown and of typing the PIN.
const DOWN: f32 = 2.2;
const TYPED: f32 = 0.75;
/// What the board keeps: fan, fast start, beep, light while off, and which disk goes first.
pub const FAN: usize = 0;
pub const FAST: usize = 1;
pub const BEEP: usize = 2;
pub const STANDBY: usize = 3;
pub const FIRST: usize = 4;
pub const KEPT: usize = 5;
const CHOICES: [([&str; 2], &[[&str; 2]]); KEPT] = [
    (["Fan hızı", "Fan speed"], &[["Sessiz", "Quiet"], ["Dengeli", "Balanced"], ["Güçlü", "Strong"]]),
    (["Hızlı açılış", "Fast start"], &[["Kapalı", "Off"], ["Açık", "On"]]),
    (["Açılış sesi", "Start-up beep"], &[["Kapalı", "Off"], ["Açık", "On"]]),
    (["Kapalıyken ışıklar", "Lights while off"], &[["Söner", "Go out"], ["Yanar", "Stay on"]]),
    (["İlk açılacak disk", "Disk to start from"], &[["Karayel S1", "Karayel S1"], ["Kıyı D1", "Kıyı D1"]]),
];
pub const KEEP: [usize; KEPT] = [1, 0, 1, 1, 0];

/// When the maker's mark, the board's screen and the system appear, and when the lock screen does.
const fn plan(tower: bool) -> [f32; 4] {
    if tower { [1.1, 2.7, 5.4, 9.0] } else { [0.4, 2.2, 2.2, 6.0] }
}
pub fn allowed(k: usize, v: usize) -> usize {
    v.min(CHOICES.get(k).map_or(0, |c| c.1.len() - 1))
}

impl Desk {
    /// Each machine keeps its own power and its own open programs.
    pub fn change_seat(&mut self, tower: bool) {
        if self.here != tower {
            self.here = tower;
            std::mem::swap(&mut self.power, &mut self.away.0);
            std::mem::swap(&mut self.wins, &mut self.away.1);
            std::mem::swap(&mut self.fresh, &mut self.away.2);
        }
    }
    pub fn switch_on(&mut self) {
        self.power = Power::Boot(0.0);
        self.hurry = false;
        self.new_vitals();
        audio::ui(Snd::Switch);
    }
    /// Carries on whatever the machine is doing between dark and the desktop.
    pub fn run_power(&mut self, g: &mut Game, dt: f32) {
        let tower = g.rig.tower;
        let kept = g.rig.board;
        match &mut self.power {
            Power::Boot(t) => {
                let [_, board, system, end] = plan(tower);
                let was = *t;
                let quick = g.rig.parts.at(DISK) && !(tower && kept.at(FIRST) == 1);
                *t += dt * if quick { 2.0 } else { 1.0 } * if self.hurry { 4.0 } else { 1.0 };
                if tower && was < board && *t >= board {
                    if kept.at(BEEP) == 1 {
                        audio::tone(crate::cell::melody(&[(980.0, 0.0, 0.13)], 0.0));
                    }
                    if kept.at(FAST) == 1 {
                        *t = system;
                    }
                }
                if *t >= end {
                    self.power = Power::Locked;
                }
            }
            Power::Pin(t) => {
                *t += dt;
                if *t > TYPED {
                    self.enter(g);
                }
            }
            Power::Down(t) => {
                *t += dt;
                if *t > DOWN {
                    self.power = Power::Off;
                    g.rig.on = false;
                    audio::ui(Snd::Switch);
                }
            }
            _ => {}
        }
        let live = g.live();
        let lit = |p: Power| match p {
            Power::Off => f32::from(kept.at(STANDBY) == 1 && live),
            Power::Boot(t) => (t / 2.2).min(1.0),
            Power::Down(t) => 1.0 - (t / DOWN).min(1.0),
            _ => 1.0,
        };
        g.rig.wake = lit(self.power).max(lit(self.away.0));
        // Fans race as the current comes in, settle, and work hardest under the racing game.
        let air = |p: Power, busy: bool| match p {
            Power::Off | Power::Locked if !busy => 0.0,
            Power::Boot(t) => 0.35 + 0.65 * smooth(0.0, 0.5, t) * smooth(2.4, 1.0, t),
            Power::Down(t) => 0.35 * (1.0 - t / DOWN).max(0.0),
            _ if busy => 0.9,
            _ => 0.35,
        };
        let busy = self.racing(g);
        let blow = if self.here { air(self.power, busy) } else { air(self.away.0, false) };
        g.rig.air = damp(g.rig.air, blow * [0.55, 1.0, 1.5].at(kept.at(FAN)), 2.5, dt);
    }
    /// Keys that count before the desktop is there.
    pub fn early_keys(&mut self, g: &mut Game, input: &Input) {
        let hit = |k: i32| input.key(k);
        match self.power {
            Power::Boot(t) => {
                let [mark, _, system, _] = plan(g.rig.tower);
                if hit(0x2E) && g.rig.tower && (mark..system).contains(&t) {
                    (self.power, self.aim) = (Power::Board, 0);
                } else if input.any() {
                    self.hurry = true;
                }
            }
            Power::Board => {
                let rows = KEPT - usize::from(!g.rig.parts.at(DISK));
                if hit(0x28) {
                    self.aim = (self.aim + 1) % rows;
                } else if hit(0x26) {
                    self.aim = (self.aim + rows - 1) % rows;
                } else if hit(0x27) || hit(0x0D) {
                    Self::turn_board(g, self.aim, 1);
                } else if hit(0x25) {
                    Self::turn_board(g, self.aim, usize::MAX);
                } else if hit(0x79) {
                    self.leave_board(g);
                }
            }
            _ => {}
        }
    }
    fn turn_board(g: &mut Game, k: usize, by: usize) {
        let n = CHOICES.get(k).map_or(1, |c| c.1.len());
        let next = (g.rig.board.at(k) + n).wrapping_add(by) % n;
        put(&mut g.rig.board, k, next);
        audio::ui(Snd::Tick);
    }
    pub fn leave_board(&mut self, g: &Game) {
        self.power = Power::Boot(plan(g.rig.tower)[2]);
        self.hurry = false;
    }
    pub fn board_act(&mut self, g: &mut Game, k: usize) {
        if k < KEPT {
            self.aim = k;
            Self::turn_board(g, k, 1);
        } else {
            self.leave_board(g);
        }
    }

    /// Everything the screen shows before the lock screen and after the desktop.
    pub fn draw_power(&self, p: &mut Pen, g: &Game) {
        p.u.rect(0.0, 0.0, W, H, DARK);
        match self.power {
            Power::Boot(t) => {
                let [mark, board, system, _] = plan(g.rig.tower);
                if t >= system {
                    loading(p.u, t - system, &g.release(), None);
                } else if t >= board {
                    self.checks(p.u, g, (t - board) / (system - board));
                } else if t >= mark {
                    maker(p.u, g.rig.tower, (t - mark) / (board - mark));
                }
            }
            Power::Down(t) => loading(p.u, t, &g.release(), Some(tr("Kapatılıyor", "Shutting down"))),
            Power::Board => self.board(p, g),
            Power::Off => self.no_current(p, g),
            _ => {}
        }
    }
    /// The board counts what is plugged into it.
    fn checks(&self, u: &mut Ui, g: &Game, k: f32) {
        crest(u, v2(64.0, 58.0), 34.0, 1.0);
        u.text(Font::Head, 116.0, 40.0, "Karayel A7", WHITE);
        u.text(Font::Small, 117.0, 72.0, tr("Anakart yazılımı 2.4", "Board firmware 2.4"), PALE);
        let m = machine(true);
        let memory = (smooth(0.12, 0.5, k) * m.memory) as u32;
        let mut rows = vec![
            (0.05, tr("İşlemci", "Processor"), format!("{}, {} {}, {}", m.chip, m.cores, tr("çekirdek", "cores"), clock(true))),
            (0.12, tr("Bellek", "Memory"), format!("{memory} GB")),
            (0.5, tr("Ekran kartı", "Graphics"), format!("{}, {:.0} GB", m.graphics, m.video)),
        ];
        let (disks, first) = drives(g, true);
        for (i, d) in disks.iter().enumerate() {
            let sign = if disks.len() > 1 && i == first { tr("   ilk sırada", "   starts first") } else { "" };
            rows.push((0.58 + 0.06 * i as f32, ["Disk 0", "Disk 1"].at(i), format!("{}, {:.0} GB{sign}", d.name, d.size)));
        }
        rows.push((0.72, tr("Monitör", "Monitor"), m.screen.into()));
        rows.push((0.78, tr("Klavye", "Keyboard"), "Poyraz K75".into()));
        rows.push((0.82, tr("Fare", "Mouse"), "Poyraz M2".into()));
        for (i, (_, name, v)) in rows.iter().filter(|r| k >= r.0).enumerate() {
            let y = 150.0 + i as f32 * 30.0;
            u.text(Font::Mono, 64.0, y, name, PALE);
            u.text(Font::Mono, 260.0, y, v, WHITE);
        }
        u.text(Font::Small, 64.0, H - 60.0, tr("Del  anakart ayarları        Başka bir tuş  açılışı hızlandırır", "Del  board settings        Any other key  speeds this up"), PALE);
    }
    fn board(&self, p: &mut Pen, g: &Game) {
        crest(p.u, v2(64.0, 58.0), 34.0, 1.0);
        p.u.text(Font::Head, 116.0, 40.0, tr("Karayel A7 ayarları", "Karayel A7 settings"), WHITE);
        p.u.text(Font::Small, 117.0, 72.0, &format!("{}   {}", g.stamp(), crate::desk::date_line(g.day)), PALE);
        let rows = KEPT - usize::from(!g.rig.parts.at(DISK));
        for (k, ([a, b], list)) in CHOICES.into_iter().enumerate().take(rows) {
            let r = [56.0, 150.0 + k as f32 * 52.0, 620.0, 44.0];
            let over = p.tap(r, Tap::Board(k));
            if over || self.aim == k {
                p.u.rect(r[0], r[1], r[2], r[3], [255, 255, 255, if self.aim == k { 26 } else { 14 }]);
                p.u.rect(r[0], r[1], 3.0, r[3], if self.aim == k { MARK } else { PALE });
            }
            p.u.text(Font::Text, r[0] + 20.0, r[1] + 11.0, tr(a, b), WHITE);
            let [c, d] = list.get(g.rig.board.at(k)).copied().unwrap_or_default();
            let c = tr(c, d);
            let e = p.u.measure(Font::Text, c);
            p.u.text(Font::Text, r[0] + r[2] - 20.0 - e, r[1] + 11.0, c, GLOW);
        }
        let r = [56.0, 166.0 + rows as f32 * 52.0, 260.0, 44.0];
        let over = p.tap(r, Tap::Board(KEPT));
        p.u.rect(r[0], r[1], r[2], r[3], fade(MARK, if over { 1.0 } else { 0.8 }));
        p.u.mid(Font::Text, r[0] + r[2] * 0.5, r[1] + 11.0, tr("Kaydet ve başlat", "Save and start"), WHITE);
        p.u.text(Font::Small, 64.0, H - 60.0, tr("Ok tuşları  seç ve değiştir        F10  kaydet ve başlat", "Arrows  choose and change        F10  save and start"), PALE);
    }
}
/// The system's sail and name, with dots going round under them.
fn loading(u: &mut Ui, t: f32, release: &str, word: Option<&str>) {
    let a = (t * 1.6).min(1.0);
    let rise = (1.0 - a).powi(3) * 14.0;
    sail(u, v2(W * 0.5, H * 0.32 + rise), 74.0, fade(WHITE, a), fade(GLOW, a));
    u.mid(Font::Figure, W * 0.5, H * 0.47, "Liman", fade(WHITE, a));
    u.mid(Font::Label, W * 0.5, H * 0.56, &format!("{} {release}", tr("Sürüm", "Version")), fade(PALE, a));
    for k in 0..5 {
        let q = (t * 0.75 - k as f32 * 0.07).rem_euclid(1.0);
        let s = q * q * (3.0 - 2.0 * q) * TAU;
        u.round([W * 0.5 + s.sin() * 15.0 - 2.2, H * 0.74 - s.cos() * 15.0 - 2.2, 4.4, 4.4], 2.2, fade(WHITE, a));
    }
    if let Some(w) = word {
        u.mid(Font::Text, W * 0.5, H * 0.8, w, fade(WHITE, a));
    }
}
/// The first thing on the glass: who built the machine or the monitor.
fn maker(u: &mut Ui, tower: bool, k: f32) {
    let a = (k * 5.0).min(1.0) * ((1.0 - k) * 8.0).clamp(0.0, 1.0);
    if tower {
        crest(u, v2(W * 0.5, H * 0.4), 84.0, a);
        u.mid(Font::Figure, W * 0.5, H * 0.53, "POYRAZ", fade(WHITE, a));
        u.mid(Font::Label, W * 0.5, H * 0.61, "Ufuk 27", fade(PALE, a));
    } else {
        u.mid(Font::Figure, W * 0.5, H * 0.4, "Lodos", fade(WHITE, a));
        let c = v2(W * 0.5, H * 0.62);
        u.arc(c, 17.0, 0.0, TAU, 2.5, fade(WHITE, 0.16 * a));
        u.arc(c, 17.0, -PI * 0.5, -PI * 0.5 + TAU * smooth(0.05, 0.9, k).max(0.02), 2.5, fade(GLOW, a));
    }
}
/// Three gusts, each longer than the one below it.
fn crest(u: &mut Ui, c: V2, size: f32, a: f32) {
    for k in 0..3 {
        let y = c.y + (k as f32 - 1.0) * size * 0.34;
        let long = size * (1.0 - k as f32 * 0.24);
        let (x, h, lean) = (c.x - size * 0.5 + (2 - k) as f32 * size * 0.06, size * 0.1, size * 0.16);
        u.shape([v2(x + lean, y - h), v2(x + long, y - h), v2(x + long - lean, y + h), v2(x, y + h)], fade(if k == 0 { MARK } else { WHITE }, a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_machines_start_in_order() {
        for t in [plan(false), plan(true)] {
            assert!(t.is_sorted());
        }
        assert!(KEEP.iter().enumerate().all(|(k, v)| allowed(k, *v) == *v) && allowed(FAN, 9) == 2);
    }
}
