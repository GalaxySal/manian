//! The task manager: what runs, what it takes, how hard each part of the computer works and what comes up by itself.
use crate::desk::{APPS, App, BAR, Desk, H, Pen, Tap, WHITE, about, badge};
use crate::frost::Look;
use crate::game::Game;
use crate::math::*;
use crate::ui::{Col, Font, fade, icon, tr};
use crate::vitals::{CPU, GPU, IO, KEPT, MEM, NET, THREADS, clock, drives, filled, machine, num, radio_card, specs};

const COLUMN: f32 = 92.0;
const TEAL: Col = [34, 138, 158, 255];
const PLUM: Col = [146, 84, 178, 255];
const MOSS: Col = [86, 146, 58, 255];
const RUST: Col = [198, 112, 40, 255];
const ROSE: Col = [190, 66, 96, 255];
const INKY: Col = [72, 104, 186, 255];

/// What the task manager shows.
#[derive(Default)]
pub struct Panel {
    page: usize,
    part: usize,
    /// Column the list is ordered by, counted from one, and whether the other way round.
    order: (usize, bool),
    pick: Option<&'static str>,
}
/// A part of the computer as the list on the left has it.
struct Part {
    name: String,
    model: String,
    state: String,
    col: Col,
    /// Readings between nothing and the top of the scale, and what the top stands for.
    line: Vec<f32>,
    top: String,
    facts: Vec<(&'static str, String)>,
}
fn percent(v: f32) -> String {
    format!("%{v:.0}")
}
fn megabytes(v: f32) -> String {
    if v >= 1024.0 { format!("{} GB", num(v / 1024.0, 1)) } else { format!("{v:.0} MB") }
}
/// A round top for a scale that has to hold `v`.
fn ceiling(v: f32) -> f32 {
    [0.1, 0.5, 1.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0].into_iter().find(|t| *t >= v).unwrap_or(10_000.0)
}
fn cell(k: usize, v: f32) -> String {
    match k {
        CPU | GPU => format!("%{}", num(v, 1)),
        MEM => megabytes(v),
        IO => format!("{} MB/s", num(v, 1)),
        _ => format!("{} Mb/s", num(v, 1)),
    }
}
/// How close a reading comes to being a lot, for the tint behind it.
fn heat(k: usize, v: f32) -> f32 {
    (v / [35.0, 3000.0, 120.0, 60.0, 60.0].at(k)).clamp(0.0, 1.0).sqrt()
}

impl Desk {
    pub fn manage(&mut self, t: Tap) {
        match t {
            Tap::Leaf(k) => {
                self.panel.page = k;
                self.top_of_page(App::Monitor);
            }
            Tap::Part(k) => {
                self.panel.part = k;
                self.top_of_page(App::Monitor);
            }
            Tap::Column(k) => self.panel.order = (k, self.panel.order.0 == k && !self.panel.order.1),
            Tap::Proc(k) => self.panel.pick = self.vitals().list.get(k).map(|p| p.name[0]),
            _ => {}
        }
    }
    pub fn monitor(&self, p: &mut Pen, r: [f32; 4], g: &Game) {
        let scroll = r[1] - p.y;
        let names = [(icon::NOTE, tr("İşlemler", "Processes")), (icon::CHART, tr("Performans", "Performance")), (icon::POWER, tr("Başlangıç", "Start-up")), (icon::LAPTOP, tr("Sistem", "System"))];
        let items: Vec<_> = names.into_iter().enumerate().map(|(i, (s, n))| (s, n.to_string(), Tap::Leaf(i), self.panel.page == i)).collect();
        Self::side(p, r, 152.0, &items, scroll);
        match self.panel.page {
            0 => self.running_list(p, scroll),
            1 => self.performance(p, g, scroll),
            2 => self.start_list(p, g),
            _ => self.about_machine(p, g),
        }
    }

    fn running_list(&self, p: &mut Pen, scroll: f32) {
        let v = self.vitals();
        let [x, y, w, h] = p.area;
        let Look { ink, dim, tone, line, card, .. } = p.look;
        let (head, foot) = (54.0, 50.0);
        let at = |k: usize| x + w - 12.0 - (5 - k) as f32 * COLUMN;
        let now = v.now();
        let (order, back) = self.panel.order;
        let all = [now.cpu, now.mem, now.disk[0] + now.disk[1], now.net[0] + now.net[1], now.gpu];
        for (k, name) in [tr("İşlemci", "CPU"), tr("Bellek", "Memory"), tr("Disk", "Disk"), tr("Ağ", "Network"), tr("Ekran kartı", "GPU")].into_iter().enumerate() {
            let b = [at(k), y, COLUMN, head];
            if p.tap(b, Tap::Column(k + 1)) || order == k + 1 {
                p.u.rect(b[0], b[1], b[2], b[3], fade(ink, 0.05));
            }
            let s = match k {
                IO | NET => num(all.at(k), 1),
                _ => percent(all.at(k)),
            };
            p.u.right(Font::Text, b[0] + COLUMN - 10.0, y + 6.0, &s, ink);
            p.u.right(Font::Small, b[0] + COLUMN - 10.0, y + 30.0, name, if order == k + 1 { tone } else { dim });
        }
        let b = [x, y, at(0) - x, head];
        p.tap(b, Tap::Column(0));
        p.u.text(Font::Small, x + 20.0, y + 30.0, tr("Ad", "Name"), if order == 0 { tone } else { dim });
        p.u.rect(x, y + head - 1.0, w, 1.0, line);

        let picked = self.panel.pick.and_then(|n| v.list.iter().find(|q| q.name[0] == n));
        let low = y + h - foot;
        p.u.rect(x, low, w, 1.0, line);
        p.u.text(Font::Small, x + 20.0, low + 16.0, &format!("{} {}   ·   {} {}", v.list.len(), tr("işlem", "processes"), megabytes(v.held()), tr("bellek", "memory")), dim);
        let tap = picked.and_then(|q| q.app).map(Tap::Close);
        p.button([x + w - 162.0, low + 9.0, 150.0, 32.0], tr("Görevi sonlandır", "End task"), tap.is_some(), tap);

        p.view([x, y + head, w, h - head - foot]);
        p.y = y + head - scroll;
        let mut rows: Vec<usize> = (0..v.list.len()).collect();
        let read = |i: &usize, k: usize| v.list.get(*i).map_or(0.0, |q| q.need.0.at(k));
        match order.checked_sub(1) {
            Some(k) => rows.sort_by(|a, b| read(b, k).total_cmp(&read(a, k))),
            None => rows.sort_by_key(|i| v.list.get(*i).map(|q| tr(q.name[0], q.name[1]))),
        }
        if back {
            rows.reverse();
        }
        for own in [true, false] {
            let group: Vec<_> = rows.iter().filter_map(|i| v.list.get(*i).map(|q| (*i, q))).filter(|q| q.1.app.is_some() == own).collect();
            p.y += 8.0;
            p.u.text(Font::Label, x + 20.0, p.y, &format!("{} ({})", if own { tr("Uygulamalar", "Apps") } else { tr("Arka plan işlemleri", "Background processes") }, group.len()), ink);
            p.y += 28.0;
            for (i, q) in group {
                let b = [x + 8.0, p.y, w - 16.0, 32.0];
                let (over, on) = (p.tap(b, Tap::Proc(i)), self.panel.pick == Some(q.name[0]));
                for (k, n) in q.need.0.into_iter().enumerate() {
                    p.u.rect(at(k) + 1.0, p.y + 1.0, COLUMN - 2.0, 30.0, fade(tone, 0.04 + 0.4 * heat(k, n)));
                    p.u.right(Font::Small, at(k) + COLUMN - 10.0, p.y + 7.0, &cell(k, n), ink);
                }
                if on || over {
                    p.u.round(b, 5.0, if on { fade(tone, 0.22) } else { fade(ink, 0.05) });
                }
                badge(p.u, v2(x + 32.0, p.y + 16.0), 21.0, q.sign, q.col);
                let name = p.cut(Font::Small, tr(q.name[0], q.name[1]), at(0) - x - 60.0);
                p.u.text(Font::Small, x + 52.0, p.y + 7.0, &name, ink);
                p.y += 33.0;
            }
        }
        if p.look.dark {
            p.u.rect(x, low - 1.0, w, 1.0, fade(card, 0.4));
        }
    }

    fn parts(&self, g: &Game) -> Vec<Part> {
        let tower = self.here;
        let (m, v) = (machine(tower), self.vitals());
        let now = v.now();
        let line = |f: &dyn Fn(&crate::vitals::Sample) -> f32| v.past.iter().map(f).collect::<Vec<f32>>();
        let whole = m.memory * 1024.0;
        let minutes = ((g.hours() - v.since).max(0.0) * 60.0) as u32;
        let mut list = vec![
            Part {
                name: tr("İşlemci", "Processor").into(),
                model: m.chip.into(),
                state: format!("%{:.0}   {} GHz", now.cpu, num(v.pace(tower), 2)),
                col: TEAL,
                line: line(&|s| s.cpu / 100.0),
                top: percent(100.0),
                facts: vec![
                    (tr("Kullanım", "In use"), percent(now.cpu)),
                    (tr("Hız", "Speed"), format!("{} GHz", num(v.pace(tower), 2))),
                    (tr("Sıcaklık", "Temperature"), format!("{:.0} °C", now.hot[0])),
                    (tr("Çalışma süresi", "Up time"), format!("{}:{:02}", minutes / 60, minutes % 60)),
                    (tr("Temel hız", "Base speed"), clock(tower)),
                    (tr("Çekirdek", "Cores"), m.cores.to_string()),
                    (tr("İş parçacığı", "Threads"), m.threads.to_string()),
                    (tr("Önbellek", "Cache"), format!("{} MB", m.cache)),
                ],
            },
            Part {
                name: tr("Bellek", "Memory").into(),
                model: format!("{:.0} GB", m.memory),
                state: format!("{} / {:.0} GB   %{:.0}", num(v.held() / 1024.0, 1), m.memory, now.mem),
                col: PLUM,
                line: line(&|s| s.mem / 100.0),
                top: format!("{:.0} GB", m.memory),
                facts: vec![
                    (tr("Kullanılan", "In use"), megabytes(v.held())),
                    (tr("Boş", "Free"), megabytes(whole - v.held())),
                    (tr("Programlar", "Programs"), megabytes(v.list.iter().filter(|q| q.app.is_some()).map(|q| q.need.0.at(MEM)).sum())),
                    (tr("Modüller", "Modules"), m.sticks.into()),
                ],
            },
        ];
        let (disks, first) = drives(g, tower);
        for (k, d) in disks.iter().enumerate() {
            let own = k == first;
            let moved = |s: &crate::vitals::Sample| if own { s.disk[0] + s.disk[1] } else { 0.0 };
            let top = ceiling(v.past.iter().map(moved).fold(1.0, f32::max));
            let [read, write] = if own { now.disk } else { [0.0; 2] };
            list.push(Part {
                name: format!("Disk {k}"),
                model: d.name.into(),
                state: format!("{}   %{:.0}", d.kind, (read + write) / d.pace * 100.0),
                col: MOSS,
                line: line(&|s| moved(s) / top),
                top: format!("{top:.0} MB/s"),
                facts: vec![
                    (tr("Etkin", "Active"), percent((read + write) / d.pace * 100.0)),
                    (tr("Okuma", "Reading"), format!("{} MB/s", num(read, 1))),
                    (tr("Yazma", "Writing"), format!("{} MB/s", num(write, 1))),
                    (tr("Tür", "Type"), d.kind.into()),
                    (tr("Kapasite", "Capacity"), format!("{:.0} GB", d.size)),
                    (tr("Dolu", "Filled"), if own { format!("{} GB", num(filled(g), 1)) } else { "0 GB".into() }),
                    (tr("Sistem diski", "System disk"), if own { tr("Evet", "Yes") } else { tr("Hayır", "No") }.into()),
                ],
            });
        }
        let top = ceiling(v.past.iter().map(|s| s.net[0]).fold(0.1, f32::max));
        list.push(Part {
            name: tr("Kablosuz ağ", "Wireless").into(),
            model: radio_card(g, tower).into(),
            state: format!("{} {}   {} {} Mb/s", tr("A", "D"), num(now.net[0], 1), tr("G", "U"), num(now.net[1], 1)),
            col: RUST,
            line: line(&|s| s.net[0] / top),
            top: format!("{} Mb/s", num(top, usize::from(top < 1.0))),
            facts: vec![
                (tr("Alınan", "Receiving"), format!("{} Mb/s", num(now.net[0], 1))),
                (tr("Gönderilen", "Sending"), format!("{} Mb/s", num(now.net[1], 1))),
                (tr("Ağ", "Network"), if g.wifi() > 0 { g.net.air.name.clone() } else { tr("Bağlı değil", "Not connected").into() }),
                (tr("Sinyal", "Signal"), format!("{} / 4", g.wifi())),
                (tr("Hat hızı", "Line speed"), format!("{:.0} Mb/s", g.speed())),
                (tr("Bu hafta", "This week"), megabytes(g.net.used)),
            ],
        });
        let shared = if m.video > 0.0 { m.video } else { m.memory * 0.5 };
        list.push(Part {
            name: tr("Ekran kartı", "Graphics").into(),
            model: m.graphics.into(),
            state: format!("%{:.0}   {:.0} °C", now.gpu, now.hot[1]),
            col: ROSE,
            line: line(&|s| s.gpu / 100.0),
            top: percent(100.0),
            facts: vec![
                (tr("Kullanım", "In use"), percent(now.gpu)),
                (if m.video > 0.0 { tr("Ekran belleği", "Video memory") } else { tr("Ortak bellek", "Shared memory") }, format!("{} / {shared:.0} GB", num(now.video / 1024.0, 1))),
                (tr("Sıcaklık", "Temperature"), format!("{:.0} °C", now.hot[1])),
                (tr("Arabirim", "Interface"), m.speaks.into()),
            ],
        });
        let worst = self.laps.iter().copied().fold(0.0, f32::max);
        let (draws, tris, _, scale) = self.load;
        let top = ceiling(worst.max(10.0));
        list.push(Part {
            name: tr("Görüntü", "Picture").into(),
            model: m.screen.into(),
            state: format!("{:.0} fps", 1000.0 / self.frame()),
            col: INKY,
            line: self.laps.iter().map(|l| l / top).collect(),
            top: format!("{top:.0} ms"),
            facts: vec![
                (tr("Kare hızı", "Frame rate"), format!("{:.0} fps", 1000.0 / self.frame())),
                (tr("Ortalama kare", "Average frame"), format!("{} ms", num(self.frame(), 1))),
                (tr("En uzun kare", "Longest frame"), format!("{} ms", num(worst, 1))),
                (tr("Çizim çağrısı", "Draw calls"), draws.to_string()),
                (tr("Üçgen", "Triangles"), format!("{:.0}K", tris as f32 / 1000.0)),
                (tr("İç çözünürlük", "Render scale"), percent(scale * 100.0)),
            ],
        });
        list
    }
    fn performance(&self, p: &mut Pen, g: &Game, scroll: f32) {
        let list = self.parts(g);
        let [x, y, w, h] = p.area;
        let Look { ink, dim, card, line, .. } = p.look;
        let left = 202.0;
        for (k, q) in list.iter().enumerate() {
            let b = [x + 8.0, y + 8.0 + k as f32 * 62.0, left - 14.0, 58.0];
            let (over, on) = (p.tap(b, Tap::Part(k)), self.panel.part == k);
            if on || over {
                p.u.round(b, 6.0, if on { card } else { fade(ink, 0.05) });
            }
            let few: Vec<f32> = q.line.iter().rev().step_by(4).rev().copied().collect();
            graph(p, [b[0] + 8.0, b[1] + 11.0, 54.0, 36.0], &few, KEPT / 4, q.col, 0);
            let name = p.cut(Font::Label, &q.name, left - 92.0);
            p.u.text(Font::Label, b[0] + 72.0, b[1] + 7.0, &name, ink);
            let s = p.cut(Font::Small, &q.state, left - 88.0);
            p.u.text(Font::Small, b[0] + 72.0, b[1] + 29.0, &s, dim);
        }
        p.u.rect(x + left, y, 1.0, h, line);
        let Some(q) = list.get(self.panel.part).or(list.first()) else { return };
        p.view([x + left + 1.0, y, w - left - 1.0, h.min(H - BAR - y)]);
        p.y = y + 12.0 - scroll;
        let (x, w) = (p.left() + 20.0, p.wide() - 40.0);
        p.u.text(Font::Head, x, p.y, &q.name, ink);
        let room = w - p.u.measure(Font::Head, &q.name) - 20.0;
        let model = p.cut(Font::Text, &q.model, room);
        p.u.right(Font::Text, x + w, p.y + 8.0, &model, ink);
        p.y += 42.0;
        p.u.right(Font::Small, x + w, p.y, &q.top, dim);
        p.y += 20.0;
        graph(p, [x, p.y, w, 168.0], &q.line, KEPT, q.col, 6);
        p.y += 172.0;
        let span = if self.panel.part + 1 == list.len() { tr("son 120 kare", "last 120 frames") } else { tr("60 saniye", "60 seconds") };
        p.u.text(Font::Small, x, p.y, span, dim);
        p.u.right(Font::Small, x + w, p.y, "0", dim);
        p.y += 28.0;
        if self.panel.part == CPU {
            self.threads(p, x, w, q.col);
        }
        if self.panel.part == MEM {
            self.shares(p, x, w, q.col, machine(self.here).memory * 1024.0);
        }
        let cols = if q.facts.iter().any(|f| p.u.measure(Font::Text, &f.1) > w / 4.0 - 10.0) { 2 } else { 4 };
        for row in q.facts.chunks(cols) {
            for (k, (name, s)) in row.iter().enumerate() {
                let at = x + k as f32 * w / cols as f32;
                p.u.text(Font::Small, at, p.y, name, dim);
                p.u.text(Font::Text, at, p.y + 19.0, s, ink);
            }
            p.y += 54.0;
        }
    }
    /// One small graph for every thread of the processor.
    fn threads(&self, p: &mut Pen, x: f32, w: f32, col: Col) {
        let v = self.vitals();
        let n = machine(self.here).threads.min(THREADS);
        let cw = (w + 6.0) / 8.0;
        for k in 0..n {
            let few: Vec<f32> = v.past.iter().rev().step_by(4).rev().map(|s| s.threads.at(k) / 100.0).collect();
            graph(p, [x + (k % 8) as f32 * cw, p.y + (k / 8) as f32 * 40.0, cw - 6.0, 34.0], &few, KEPT / 4, col, 0);
        }
        p.y += n.div_ceil(8) as f32 * 40.0 + 12.0;
    }
    /// The memory as one bar: a piece for the system, one for every open program and what is left.
    fn shares(&self, p: &mut Pen, x: f32, w: f32, col: Col, whole: f32) {
        let v = self.vitals();
        let dim = p.look.dim;
        p.u.rect(x, p.y, w, 30.0, fade(col, 0.1));
        let mut at = x;
        let apps = v.list.iter().filter(|q| q.app.is_some());
        let used = apps.clone().map(|q| q.need.0.at(MEM)).sum::<f32>();
        let rest = [(v.held() - used, [96, 106, 118, 255])];
        for (mb, c) in rest.into_iter().chain(apps.map(|q| (q.need.0.at(MEM), q.col))) {
            let s = mb / whole * w;
            p.u.rect(at, p.y, (s - 1.0).max(1.0), 30.0, c);
            at += s;
        }
        p.y += 35.0;
        p.u.text(Font::Small, x, p.y, tr("Sistem, açık programlar ve boş alan", "System, open programs and what is free"), dim);
        p.y += 32.0;
    }

    fn start_list(&self, p: &mut Pen, g: &Game) {
        let took = self.vitals().took;
        p.heading(tr("Başlangıç", "Start-up"));
        if took > 0.0 {
            p.label(&format!("{} {} {}", tr("Son açılış", "The last start took"), num(took, 1), tr("saniye sürdü.", "seconds.")));
        }
        p.label(tr("İşaretli programlar oturum açınca kendiliğinden gelir.", "Programs switched on here open when you sign in."));
        for (a, ..) in APPS.iter().filter(|a| g.rig.shelf.has(a.0)) {
            let (name, sign, ..) = about(*a);
            let on = g.rig.shelf.starts().any(|s| s == *a);
            p.switch(sign, name, &megabytes(crate::programs::weight(*a)), on, Tap::Auto(*a));
        }
    }
    fn about_machine(&self, p: &mut Pen, g: &Game) {
        p.y += 14.0;
        self.nameplate(p, g);
    }
    /// The system's sign and name beside what the computer is made of.
    pub fn nameplate(&self, p: &mut Pen, g: &Game) {
        let (x, w) = (p.left() + 18.0, p.wide() - 36.0);
        let Look { ink, dim, tone, .. } = p.look;
        let list = specs(g, self.here);
        let tall = 28.0 + list.len() as f32 * 27.0;
        p.card([x, p.y, w, tall]);
        let c = v2(x + 104.0, p.y + tall * 0.5 - 34.0);
        crate::desk::sail(p.u, c, 38.0, tone, fade(tone, 0.55));
        p.u.mid(Font::Head, c.x, c.y + 50.0, "Liman", ink);
        p.u.mid(Font::Small, c.x, c.y + 82.0, &format!("{} {}", tr("Sürüm", "Version"), g.release()), dim);
        let (a, b) = (x + 210.0, x + 330.0);
        for (k, (name, s)) in list.iter().enumerate() {
            let y = p.y + 16.0 + k as f32 * 27.0;
            p.u.text(Font::Small, a, y, name, dim);
            let s = p.cut(Font::Small, s, x + w - 14.0 - b);
            p.u.text(Font::Small, b, y, &s, ink);
        }
        p.y += tall + 14.0;
    }
}
/// A framed graph that fills from the right.
fn graph(p: &mut Pen, [x, y, w, h]: [f32; 4], line: &[f32], room: usize, col: Col, grid: usize) {
    p.u.rect(x - 1.0, y - 1.0, w + 2.0, h + 2.0, fade(col, 0.55));
    p.u.rect(x, y, w, h, if p.look.dark { [24, 27, 31, 255] } else { WHITE });
    for k in 1..grid {
        p.u.rect(x, y + h * k as f32 / grid as f32, w, 1.0, fade(col, 0.14));
        p.u.rect(x + w * k as f32 / grid as f32, y, 1.0, h, fade(col, 0.14));
    }
    let step = w / (room.max(2) - 1) as f32;
    let at = |i: usize, v: f32| v2(x + w - (line.len() - 1 - i) as f32 * step, y + h - 1.0 - (h - 3.0) * v.clamp(0.0, 1.0));
    for (i, (a, b)) in line.iter().zip(line.iter().skip(1)).enumerate() {
        let (a, b) = (at(i, *a), at(i + 1, *b));
        if a.x < x - 0.5 {
            continue;
        }
        p.u.shape([a, b, v2(b.x, y + h), v2(a.x, y + h)], fade(col, 0.2));
        p.u.line(a, b, if grid > 0 { 1.7 } else { 1.2 }, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vitals::Vitals;

    #[test]
    fn scales_hold_their_readings() {
        for v in [0.0, 0.3, 7.0, 180.0, 3400.0] {
            assert!(ceiling(v) >= v && ceiling(v) <= (v * 5.1).max(0.1), "{v}");
        }
        assert!((0..5).all(|k| heat(k, 1e6) == 1.0 && heat(k, 0.0) == 0.0));
        assert_eq!((megabytes(512.0), Vitals::default().now().cpu), ("512 MB".into(), 0.0));
    }
}
