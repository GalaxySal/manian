//! Head-up display and the road atlas.
use crate::cars::{self, SPECS};
use crate::config::{self, Act, Input, Settings};
use crate::ffi;
use crate::game::{Game, Mark, MarkKind, View};
use crate::math::*;
use crate::ui::{Col, Font, INK, MOSS, MUSTARD, OXIDE, PAPER, Ui, fade, tr, upper};
use crate::weapons::{self, ALL};
use crate::world::{AVENUE, CELL, COUNTRY, DIRS, EDGE, HALF_W, HI, HIGHWAY, Kind, LO, M, World, Zone, ci, ni, node_ij};

const PX: usize = 2048;
/// Below this scale the map shows roads as long strokes and leaves the streets out.
const FAR: f32 = 0.05;
const STREET_INK: Col = [250, 247, 238, 255];
const CASING: Col = [150, 142, 124, 255];

/// Printed base map plus the road list used by the full-size atlas.
pub struct Atlas {
    base: u32,
    guns: u32,
    /// Every bus stop on the map.
    stops: Vec<V2>,
    roads: Vec<(V2, V2, u8)>,
    /// The country roads and motorways again, in strokes of several blocks for the small scales.
    strokes: Vec<(V2, V2, u8)>,
    center: V2,
    zoom: f32,
    drag: Option<V2>,
    moved: f32,
}

pub fn paint_base(w: &World) -> Vec<u8> {
    let mut out = vec![255u8; PX * PX * 4];
    let step = EDGE * 2.0 / PX as f32;
    let work = std::sync::Mutex::new(out.chunks_mut(PX * 4).enumerate().collect::<Vec<_>>());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while let Some((j, row)) = work.lock().ok().and_then(|mut l| l.pop()) {
                    let [here, below] = [j, j + 1].map(|j| (0..=PX).map(|i| w.height(v2((i as f32 + 0.5) * step - EDGE, (j as f32 + 0.5) * step - EDGE))).collect::<Vec<f32>>());
                    for (i, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let (h, hx, hy) = (here.at(i), here.at(i + 1), below.at(i));
                        let col = if h < 0.0 {
                            v3(134.0, 166.0, 174.0).lerp(v3(104.0, 140.0, 154.0), smooth(0.0, -30.0, h))
                        } else {
                            let p = v2((i as f32 + 0.5) * step - EDGE, (j as f32 + 0.5) * step - EDGE);
                            let green = crate::chunk::forest(w, p) * smooth(3.0, 12.0, h);
                            let [dry, snow] = w.climate(p, h);
                            let mut c = v3(232.0, 223.0, 200.0).lerp(v3(190.0, 200.0, 164.0), green.clamp(0.0, 1.0) * 0.8);
                            c = c.lerp(v3(236.0, 214.0, 158.0), dry * 0.55);
                            c = c.lerp(v3(204.0, 186.0, 158.0), smooth(180.0, 640.0, h));
                            c = c.lerp(v3(240.0, 242.0, 244.0), snow * 0.8);
                            let shade = ((h - hx) + (h - hy)) * 0.024;
                            c = c * (1.0 + shade.clamp(-0.14, 0.08));
                            let line = |k: f32| (h / k).floor() != (hx / k).floor() || (h / k).floor() != (hy / k).floor();
                            if line(50.0) { c * 0.88 } else { c }
                        };
                        let edge = (h < 0.0) != (hx < 0.0) || (h < 0.0) != (hy < 0.0);
                        let c = if edge { v3(74.0, 98.0, 108.0) } else { col };
                        for (d, v) in px.iter_mut().zip(c.arr()) {
                            *d = v as u8;
                        }
                    }
                }
            });
        }
    });
    drop(work);
    out
}

const DEEP: Col = [44, 74, 104, 255];

fn zone_tint(z: Zone) -> Col {
    match z {
        Zone::Center | Zone::Square => [216, 184, 150, 255],
        Zone::Old => [214, 192, 160, 255],
        Zone::Industry | Zone::Port => [196, 192, 184, 255],
        Zone::Yard => [198, 200, 158, 255],
        Zone::Turf => [150, 182, 128, 255],
        Zone::Park => [176, 192, 146, 255],
        Zone::Airfield | Zone::Prison => [186, 184, 178, 255],
        _ => [222, 208, 180, 255],
    }
}
fn mark_col(k: MarkKind) -> Col {
    match k {
        MarkKind::Goal => OXIDE,
        MarkKind::Story => DEEP,
        MarkKind::Job => MOSS,
        MarkKind::Way | MarkKind::Home => INK,
    }
}
fn arrow(u: &mut Ui, c: V2, dir: V2, r: f32, col: Col) {
    let (f, s) = (dir * r, dir.perp() * r);
    u.shape([c + f, c - f * 0.7 + s * 0.72, c - f * 0.35, c - f * 0.7 - s * 0.72], col);
}
/// A little house for the player's home, a diamond for everything else.
fn pin(u: &mut Ui, c: V2, r: f32, m: &Mark, goal: Option<V2>) {
    if m.kind != MarkKind::Home {
        return flag(u, c, r, mark_col(m.kind));
    }
    let col = if goal == Some(m.pos) { OXIDE } else { INK };
    for (r, col) in [(r + 2.0, PAPER), (r, col)] {
        u.shape([c + v2(0.0, -r), c + v2(r, 0.0), c, c + v2(-r, 0.0)], col);
        u.rect(c.x - r * 0.68, c.y - r * 0.1, r * 1.36, r * 0.95, col);
    }
    u.rect(c.x - r * 0.18, c.y + r * 0.2, r * 0.36, r * 0.65, PAPER);
}
/// A bus seen from the front, in the blue of the signs at the stops.
fn shelter(u: &mut Ui, c: V2, r: f32) {
    u.rect(c.x - r - 1.0, c.y - r - 1.0, r * 2.0 + 2.0, r * 2.0 + 2.0, PAPER);
    u.rect(c.x - r, c.y - r, r * 2.0, r * 2.0, DEEP);
    u.rect(c.x - r * 0.6, c.y - r * 0.6, r * 1.2, r * 0.65, PAPER);
    for s in [-0.42, 0.42] {
        u.rect(c.x + r * (s - 0.16), c.y + r * 0.32, r * 0.32, r * 0.32, PAPER);
    }
}
fn flag(u: &mut Ui, c: V2, r: f32, col: Col) {
    u.shape([c + v2(0.0, -r - 1.5), c + v2(r + 1.5, 0.0), c + v2(0.0, r + 1.5), c + v2(-r - 1.5, 0.0)], PAPER);
    u.shape([c + v2(0.0, -r), c + v2(r, 0.0), c + v2(0.0, r), c + v2(-r, 0.0)], col);
}

/// Follows every road between crossings and keeps a point of it now and then.
fn strokes(w: &World) -> Vec<(V2, V2, u8)> {
    let mut out = Vec::new();
    let roads: Vec<usize> = w.roads().into_iter().enumerate().filter(|r| r.1).map(|r| r.0).collect();
    for class in [COUNTRY, HIGHWAY] {
        let next = |n: usize| w.neighbours(n).filter(move |e| e.3 == class).map(|e| e.0);
        let mut seen = std::collections::HashSet::new();
        let (first, rest): (Vec<usize>, Vec<usize>) = roads.iter().copied().filter(|n| next(*n).next().is_some()).partition(|n| next(*n).count() != 2);
        for start in first.into_iter().chain(rest) {
            for way in next(start) {
                let (mut last, mut n, mut kept, mut run) = (start, way, start, 0);
                while seen.insert((last.min(n), last.max(n))) {
                    run += 1;
                    let on = Some(n).filter(|n| next(*n).count() == 2).and_then(|n| next(n).find(|m| *m != last));
                    let done = on.is_none_or(|m| seen.contains(&(n.min(m), n.max(m))));
                    if run == 5 || done {
                        out.push((w.node(kept), w.node(n), class));
                        (kept, run) = (n, 0);
                    }
                    let Some(m) = on else { break };
                    (last, n) = (n, m);
                }
            }
        }
    }
    out
}

impl Atlas {
    pub fn new(w: &World, px: &[u8]) -> Self {
        let base = ffi::texture(PX as u32, PX as u32, 0, 1, Some(px));
        let [cw, ch] = weapons::CARD;
        let guns = ffi::texture(cw as u32, (ch * ALL.len()) as u32, 0, 1, Some(&weapons::cards()));
        let mut roads = Vec::new();
        for n in 0..M * M {
            let (i, j) = node_ij(n);
            for (d, (dx, dy)) in DIRS.into_iter().enumerate() {
                let class = w.road.get(n).map_or(0, |r| r.at(d));
                if class > 0 {
                    roads.push((w.node(n), w.node(ni(i + dx, j + dy)), class));
                }
            }
        }
        roads.sort_by_key(|r| if r.2 == COUNTRY { 3 } else { r.2 });
        let strokes = strokes(w);
        Self { base, guns, roads, strokes, stops: crate::bus::stops(w), center: V2::default(), zoom: 0.03, drag: None, moved: 0.0 }
    }
    pub fn open(&mut self, at: V2) {
        self.center = at;
        self.zoom = 0.11;
    }

    fn mini(&self, u: &mut Ui, g: &Game) {
        let (x, y, w, h) = (28.0, u.h - 28.0 - 168.0, 252.0, 168.0);
        let me = g.me.pos.xz();
        let fast = g.riding_car().map_or(0.0, |c| c.car.vel.len());
        let s = lerp(0.74, 0.4, (fast / 40.0).min(1.0));
        let yaw = g.me.look.x;
        u.rect(x - 5.0, y - 5.0, w + 10.0, h + 10.0, PAPER);
        self.chart(u, g, [x, y, w, h], me, (s, yaw), 0.6);
        u.clip(None);
        let hp = g.me.hp / 100.0;
        u.rect(x - 5.0, y + h + 5.0, w + 10.0, 9.0, PAPER);
        u.rect(x, y + h + 6.0, w * 0.6, 4.0, fade(INK, 0.22));
        u.rect(x, y + h + 6.0, w * 0.6 * hp, 4.0, if hp < 0.3 { OXIDE } else { MOSS });
        u.rect(x + w * 0.62, y + h + 6.0, w * 0.38, 4.0, fade(INK, 0.22));
        u.rect(x + w * 0.62, y + h + 6.0, w * 0.38 * g.me.armor / 100.0, 4.0, DEEP);
        if g.me.lungs < 0.99 {
            u.rect(x - 5.0, y + h + 14.0, w + 10.0, 8.0, PAPER);
            u.rect(x, y + h + 15.0, w * g.me.lungs, 5.0, if g.me.lungs < 0.25 { OXIDE } else { DEEP });
        }
        if g.me.breath < 0.98 {
            u.rect(x, y + h + 11.0, w * g.me.breath, 2.0, MUSTARD);
        }
    }

    /// The street map in a frame, `s` pixels to the metre, turned so that `yaw` points up; `low` sets how far down the focus sits.
    pub fn chart(&self, u: &mut Ui, g: &Game, [x, y, w, h]: [f32; 4], me: V2, (s, yaw): (f32, f32), low: f32) {
        let (right, fwd) = (v2(yaw.cos(), yaw.sin()), v2(yaw.sin(), -yaw.cos()));
        let c = v2(x + w * 0.5, y + h * low);
        let at = |p: V2| {
            let d = p - me;
            c + v2(d.dot(right), -d.dot(fwd)) * s
        };
        let back = |q: V2| {
            let d = (q - c) * (1.0 / s);
            me + right * d.x - fwd * d.y
        };
        u.clip(Some([x, y, w, h]));
        let corners = [v2(x, y), v2(x + w, y), v2(x + w, y + h), v2(x, y + h)];
        let uv = corners.map(|q| {
            let p = back(q);
            [(p.x + EDGE) / (EDGE * 2.0), (p.y + EDGE) / (EDGE * 2.0)]
        });
        u.quad(corners, uv, [255; 4], self.base);
        let (i, j) = World::cell_of(me);
        let r = (150.0 / s / CELL).ceil() as i32 + 1;
        for b in -r..=r {
            for a in -r..=r {
                let z = g.world.zone.at(ci(i + a, j + b));
                if z != Zone::Wild {
                    u.shape(g.world.corners((i + a, j + b)).map(at), zone_tint(z));
                }
            }
        }
        let roads = g.world.edges_in(i - r, j - r, i + r, j + r);
        for pass in 0..2 {
            for e in &roads {
                let half = HALF_W.at(e.class as usize) * s;
                let (wide, col) = if pass == 0 { (half * 2.0 + 2.4, CASING) } else { (half * 2.0, if e.class == HIGHWAY { MUSTARD } else { STREET_INK }) };
                for q in e.pts.windows(2) {
                    u.line(at(q.at(0)), at(q.at(1)), wide, col);
                }
            }
        }
        let mut from = g.me.pos.xz();
        for p in g.path.iter().skip(1) {
            u.line(at(from), at(*p), 4.0, fade(OXIDE, 0.85));
            from = *p;
            if (from - me).len() > 700.0 {
                break;
            }
        }
        if s > 0.12 {
            for p in &self.stops {
                let q = at(*p);
                if q.x > x && q.x < x + w && q.y > y && q.y < y + h {
                    shelter(u, q, if s > 0.3 { 5.0 } else { 3.5 });
                }
            }
        }
        for c in g.cars.iter().filter(|c| c.role == crate::agents::Role::Police) {
            let q = at(c.car.pos.xz());
            u.disc(q, 4.0, if g.age.fract() < 0.5 { OXIDE } else { DEEP });
        }
        for p in g.people.iter().filter(|p| p.mind == crate::agents::Mind::Cop && p.alive()) {
            u.disc(at(p.pos.xz()), 2.6, DEEP);
        }
        for m in &g.marks {
            let q = at(m.pos);
            let q = v2(q.x.clamp(x + 9.0, x + w - 9.0), q.y.clamp(y + 9.0, y + h - 9.0));
            pin(u, q, 6.0, m, g.goal_at);
        }
        let mine = g.riding_car().map_or(g.me.yaw, |c| c.car.yaw);
        let d = heading(mine).xz();
        arrow(u, at(g.me.pos.xz()), v2(d.dot(right), -d.dot(fwd)), 9.0, INK);
        let north = v2(right.y, fwd.y) * -1.0;
        let n = c + v2(north.x, -north.y) * 1000.0;
        let q = v2(n.x.clamp(x + 10.0, x + w - 10.0), n.y.clamp(y + 10.0, y + h - 10.0));
        u.text(Font::Tiny, q.x - 5.0, q.y - 8.0, tr("K", "N"), INK);
    }

    /// Full-size map; returns true when it should close.
    pub fn screen(&mut self, u: &mut Ui, g: &mut Game, input: &Input, set: &Settings, dt: f32) -> bool {
        let (w, h) = (u.w, u.h);
        let mid = v2(w * 0.5, h * 0.5);
        let cur = input.cursor * (1.0 / u.k);
        let walk = input.walk(set);
        self.center += v2(walk.x, -walk.y) * (520.0 * dt / self.zoom);
        let step = input.wheel as f32 + input.triggers().map_or(0.0, |(l, r)| (r - l) * dt * 8.0);
        if step != 0.0 {
            let old = self.zoom;
            self.zoom = (self.zoom * 1.22f32.powf(step)).clamp(h / (EDGE * 2.0), 0.9);
            if input.wheel != 0 {
                self.center += (cur - mid) * (1.0 / old - 1.0 / self.zoom);
            }
        }
        let held = input.holding(config::MOUSE);
        let mut pick = None;
        match self.drag {
            Some(last) if held => {
                self.moved += (cur - last).len();
                self.center -= (cur - last) * (1.0 / self.zoom);
                self.drag = Some(cur);
            }
            Some(_) => {
                if self.moved < 5.0 {
                    pick = Some(cur);
                }
                self.drag = None;
            }
            None if held => {
                self.drag = Some(cur);
                self.moved = 0.0;
            }
            None => {}
        }
        if input.pad_key(0x1000) {
            pick = Some(mid);
        }
        // The sheet always fills the window, or lies in its middle where it is too small to.
        let room = [w, h - 44.0].map(|s| (EDGE - s * 0.5 / self.zoom).max(0.0));
        let low = 22.0 / self.zoom;
        self.center = v2(self.center.x.clamp(-room[0], room[0]), self.center.y.clamp(low - room[1], low + room[1]));
        let (z, c) = (self.zoom, self.center);
        if let Some(p) = pick {
            let p = c + (p - mid) * (1.0 / z);
            g.way = if g.way.is_some_and(|w| (w - p).len() * z < 14.0) { None } else { Some(p) };
            g.reroute();
        }
        let at = |p: V2| mid + (p - c) * z;
        u.rect(0.0, 0.0, w, h, [104, 140, 154, 255]);
        let (a, b) = (at(v2(-EDGE, -EDGE)), at(v2(EDGE, EDGE)));
        u.image(a.x, a.y, b.x - a.x, b.y - a.y, self.base, [0.0, 0.0, 1.0, 1.0], [255; 4]);
        let view = |p: V2| p.x > -60.0 && p.y > -60.0 && p.x < w + 60.0 && p.y < h + 60.0;
        let mut left = 3200usize;
        let (a, b) = [v2(0.0, 0.0), v2(w, h)].map(|p| World::cell_of(c + (p - mid) * (1.0 / z))).into();
        for j in (a.1 - 1).max(LO)..(b.1 + 2).min(HI) {
            for i in (a.0 - 1).max(LO)..(b.0 + 2).min(HI) {
                let k = g.world.zone.at(ci(i, j));
                if k == Zone::Wild || z < FAR && !k.paved() {
                    continue;
                }
                let q = g.world.corners((i, j)).map(at);
                if view(q[0]) && left > 0 {
                    left -= 1;
                    u.shape(q, zone_tint(k));
                }
            }
        }
        for pass in 0..2 {
            let mut left = 5000usize;
            for (a, b, class) in if z < FAR { &self.strokes } else { &self.roads } {
                if *class < AVENUE && z < 0.17 || left == 0 {
                    continue;
                }
                let (p, q) = (at(*a), at(*b));
                if !view(p) && !view(q) {
                    continue;
                }
                left -= 1;
                let wide = (HALF_W.at(*class as usize) * 2.0 * z).max(if *class == HIGHWAY {
                    3.4
                } else if *class >= AVENUE {
                    1.7
                } else {
                    1.0
                });
                if pass == 0 {
                    u.line(p, q, wide + 1.8, CASING);
                } else {
                    u.line(p, q, wide, if *class == HIGHWAY { MUSTARD } else { STREET_INK });
                }
            }
        }
        if z > 0.1 {
            for p in &self.stops {
                let q = at(*p);
                if view(q) && z < 0.2 {
                    u.disc(q, 1.8, DEEP);
                } else if view(q) {
                    shelter(u, q, if z > 0.3 { 7.0 } else { 5.0 });
                }
            }
        }
        let me = g.me.pos.xz();
        let mut from = me;
        for p in g.path.iter().skip(1) {
            u.line(at(from), at(*p), 3.6, OXIDE);
            from = *p;
        }
        // Big names first; a smaller one that would run into them waits until there is room.
        let rank = |k: Kind| match k {
            Kind::City => 0,
            Kind::Town => 1,
            Kind::Quay | Kind::Airfield | Kind::Stadium => 2,
            Kind::Village => 3,
            _ => 4,
        };
        let mut order: Vec<_> = g.world.places.iter().map(|p| (rank(p.kind), p, at(g.world.node(ni(p.node.0, p.node.1))))).collect();
        order.retain(|(r, _, q)| view(*q) && z > [0.0, 0.0, 0.03, 0.024, 0.045].at(*r));
        order.sort_by_key(|o| o.0);
        let mut taken: Vec<[f32; 4]> = Vec::new();
        for (_, p, q) in order {
            let (f, col) = match p.kind {
                Kind::City => (Font::Name, INK),
                Kind::Town => (Font::Label, INK),
                Kind::Village => (Font::Tiny, INK),
                _ => (Font::Tiny, DEEP),
            };
            let t = u.measure(f, p.name);
            let (tx, ty) = (q.x - t * 0.5, q.y + if p.kind == Kind::City { -50.0 } else { 5.0 });
            let tall = if p.kind == Kind::City { 34.0 } else { 20.0 };
            let own = [tx - 6.0, ty, tx + t + 6.0, ty + tall];
            if taken.iter().any(|r| own[0] < r[2] && own[2] > r[0] && own[1] < r[3] && own[3] > r[1]) {
                continue;
            }
            taken.push(own);
            if p.kind != Kind::City {
                u.disc(q, 3.0, col);
            }
            u.text(f, tx + 1.0, ty + 1.0, p.name, fade(PAPER, 0.8));
            u.text(f, tx, ty, p.name, col);
        }
        for m in &g.marks {
            pin(u, at(m.pos), 8.0, m, g.goal_at);
        }
        arrow(u, at(me), heading(g.me.yaw).xz(), 12.0, OXIDE);
        u.rect(0.0, h - 44.0, w, 44.0, PAPER);
        u.rect(0.0, h - 45.0, w, 1.0, INK);
        let metres = [100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0].into_iter().find(|m| m * z > 70.0).unwrap_or(5000.0);
        u.rect(28.0, h - 16.0, metres * z, 3.0, INK);
        let label = if metres < 1000.0 { format!("{metres:.0} m") } else { format!("{:.0} km", metres / 1000.0) };
        u.text(Font::Tiny, 28.0, h - 36.0, &label, INK);
        let help = tr("Tıkla: işaret koy    Tekerlek: yakınlaştır    Sürükle: gezin", "Click: set marker    Wheel: zoom    Drag: pan");
        let t = u.measure(Font::Text, help);
        u.text(Font::Text, w - 28.0 - t, h - 34.0, help, INK);
        if z > 0.1 {
            let x = (metres * z).max(60.0) + 64.0;
            shelter(u, v2(x, h - 22.0), 7.0);
            u.text(Font::Text, x + 14.0, h - 34.0, tr("Otobüs durağı", "Bus stop"), INK);
        }
        if input.pad.is_some() {
            u.line(mid - v2(10.0, 0.0), mid + v2(10.0, 0.0), 1.5, INK);
            u.line(mid - v2(0.0, 10.0), mid + v2(0.0, 10.0), 1.5, INK);
        }
        input.pressed(set, Act::Map) || input.key(0x1B) || input.pad_key(0x2000)
    }
}

/// Weapon ring: printed cards set in a circle, the chosen one pulled out.
/// A ring segment `half` radians to each side of `a`; the gap to its neighbours is as wide outside as inside.
fn slab(u: &mut Ui, c: V2, half: f32, [r0, r1]: [f32; 2], a: f32, col: Col) {
    let edge = |r: f32, s: f32| a + s * (half - 3.0 / r);
    let steps = 14;
    for i in 0..steps {
        let p = |i: i32, r: f32| {
            let t = lerp(edge(r, -1.0), edge(r, 1.0), i as f32 / steps as f32);
            c + v2(t.sin(), -t.cos()) * r
        };
        u.shape([p(i, r1), p(i + 1, r1), p(i + 1, r0), p(i, r0)], col);
    }
}
/// Stations around a dial, with what each is playing right now in the middle.
fn tuner(u: &mut Ui, g: &Game) {
    use crate::radio::{STATIONS, on_air};
    let show = g.tuner.show * g.tuner.show * (3.0 - 2.0 * g.tuner.show);
    if show < 0.01 {
        return;
    }
    let (w, h) = (u.w, u.h);
    u.rect(0.0, 0.0, w, h, fade(INK, 0.36 * show));
    let c = v2(w * 0.5, h * 0.48);
    let n = STATIONS.len() + 1;
    let half = TAU / n as f32 * 0.5;
    let grow = lerp(0.9, 1.0, show);
    for k in 0..n {
        let a = k as f32 * half * 2.0;
        let (on, now) = (k == g.tuner.pick, k == g.radio);
        let (r0, r1) = (152.0 * grow, if on { 304.0 } else { 290.0 } * grow);
        slab(u, c, half, [r0, r1], a, fade(PAPER, if on { 1.0 } else { 0.84 } * show));
        if now {
            slab(u, c, half, [r0 - 9.0, r0 - 4.0], a, fade(OXIDE, show));
        }
        let mid = c + v2(a.sin(), -a.cos()) * (224.0 * grow);
        let ink = fade(INK, show);
        match k.checked_sub(1).and_then(|k| STATIONS.get(k)) {
            Some(s) => {
                u.center(Font::Head, mid.x, mid.y - 26.0, s.dial, if on { fade(OXIDE, show) } else { ink });
                u.center(Font::Text, mid.x, mid.y + 6.0, s.name, ink);
            }
            None => u.center(Font::Text, mid.x, mid.y - 10.0, tr("Kapalı", "Off"), if g.riding_car().is_some() { ink } else { fade(INK, 0.35 * show) }),
        }
        // Tuning marks along the rim.
        for i in 0..9 {
            let t = a + half * 2.0 * (i as f32 / 9.0 - 0.444);
            let d = v2(t.sin(), -t.cos());
            let r = 312.0 * grow;
            u.line(c + d * r, c + d * (r + if i == 4 { 13.0 } else { 7.0 }), 1.6, fade(PAPER, if on { 1.0 } else { 0.45 } * show));
        }
    }
    u.arc(c, 136.0, 0.0, TAU, 136.0, fade(INK, 0.76 * show));
    let paper = fade(PAPER, show);
    match g.tuner.pick.checked_sub(1).and_then(|k| on_air(k, g.air).song()) {
        Some(s) => {
            u.center(Font::Tiny, c.x, c.y - 48.0, tr("Şimdi çalan", "On air"), fade(PAPER, 0.7 * show));
            u.center(Font::Head, c.x, c.y - 24.0, s.title, paper);
            u.center(Font::Text, c.x, c.y + 14.0, s.band, paper);
        }
        None => u.center(Font::Text, c.x, c.y - 12.0, tr("Sessizlik", "Silence"), paper),
    }
}
fn ring(u: &mut Ui, g: &Game, cards: u32) {
    let show = g.ring.show * g.ring.show * (3.0 - 2.0 * g.ring.show);
    if show < 0.01 {
        return;
    }
    let (w, h) = (u.w, u.h);
    u.rect(0.0, 0.0, w, h, fade(INK, 0.42 * show));
    let c = v2(w * 0.5, h * 0.48);
    let n = ALL.len();
    let half = TAU / n as f32 * 0.5;
    let slab = |u: &mut Ui, r0: f32, r1: f32, a: f32, col: Col| slab(u, c, half, [r0, r1], a, col);
    for (k, x) in ALL.iter().enumerate() {
        let a = k as f32 * half * 2.0;
        let (own, on) = (k == 0 || g.me.owned.at(k), k == g.ring.pick);
        let grow = lerp(0.88, 1.0, show);
        let out = if on { 12.0 } else { 0.0 };
        let (r0, r1) = ((150.0 + out) * grow, (292.0 + out) * grow);
        let paper = if own { fade(PAPER, if on { 1.0 } else { 0.86 } * show) } else { fade(PAPER, 0.2 * show) };
        slab(u, r0, r1, a, paper);
        if on {
            slab(u, r1 + 4.0, r1 + 10.0, a, fade(if own { OXIDE } else { PAPER }, show));
        }
        let ink = if own { fade(INK, show) } else { fade(PAPER, 0.7 * show) };
        let mid = c + v2(a.sin(), -a.cos()) * ((r0 + r1) * 0.5);
        let v = k as f32 / n as f32;
        u.stamp(mid.x - 66.0, mid.y - 41.0, 132.0, 66.0, cards, [0.0, v, 1.0, v + 1.0 / n as f32], ink);
        let label = if k == 0 {
            String::new()
        } else if own {
            format!("{} / {}", g.me.clip.at(k), g.me.ammo.at(k))
        } else {
            format!("₺{}", x.price)
        };
        let dry = own && k > 0 && g.me.clip.at(k) + g.me.ammo.at(k) == 0;
        u.center(Font::Text, mid.x, mid.y + 24.0, &label, if dry { fade(OXIDE, show) } else { ink });
    }
    let Some(x) = ALL.get(g.ring.pick) else { return };
    let own = g.ring.pick == 0 || g.me.owned.at(g.ring.pick);
    let paper = fade(PAPER, show);
    u.arc(c, 138.0, 0.0, TAU, 138.0, fade(INK, 0.72 * show));
    u.center(Font::Head, c.x, c.y - 52.0, tr(x.name[0], x.name[1]), paper);
    if !own {
        u.center(Font::Text, c.x, c.y - 10.0, tr("Sende yok", "Not owned"), paper);
        u.center(Font::Tiny, c.x, c.y + 18.0, tr("Silahçılarda satılır", "Sold at gun shops"), fade(PAPER, 0.75 * show));
        return;
    }
    let rate = 1.0 / x.gap;
    let rows = [
        (tr("Güç", "Power"), (x.damage * x.pellets as f32 / 60.0).sqrt()),
        (tr("Hız", "Rate"), (rate / 13.0).sqrt()),
        (tr("İsabet", "Accuracy"), if g.ring.pick == 0 { 1.0 } else { 1.0 - (x.spread / 0.07).sqrt() * 0.9 }),
    ];
    for (i, (name, v)) in rows.into_iter().enumerate() {
        let y = c.y - 8.0 + i as f32 * 24.0;
        u.text(Font::Tiny, c.x - 92.0, y, name, fade(PAPER, 0.85 * show));
        u.rect(c.x - 18.0, y + 7.0, 110.0, 4.0, fade(PAPER, 0.22 * show));
        u.rect(c.x - 18.0, y + 7.0, 110.0 * v.clamp(0.04, 1.0), 4.0, paper);
    }
}

/// Five strokes struck through on the fifth, like a warden's tally.
fn tally(u: &mut Ui, x: f32, y: f32, n: u8, alpha: f32) {
    for i in 0..n.min(4) {
        let o = f32::from(i) * 9.0;
        u.line(v2(x + o + 2.0, y), v2(x + o, y + 26.0), 3.6, fade(OXIDE, alpha));
    }
    if n >= 5 {
        u.line(v2(x - 6.0, y + 20.0), v2(x + 36.0, y + 5.0), 3.6, fade(OXIDE, alpha));
    }
}

/// The radio's scale: a needle that slides to the station, and what it is playing.
fn dial(u: &mut Ui, g: &Game) {
    let Some(on) = g.heard else { return };
    let (Some(s), Some(song)) = (crate::radio::STATIONS.get(on.station), on.song()) else { return };
    let a = g.dial.min(1.0) * ((5.0 - g.dial) * 5.0).clamp(0.0, 1.0);
    let (x, y, w) = (u.w - 28.0 - 300.0, u.h - 312.0, 300.0);
    u.rect(x, y, w, 92.0, fade(PAPER, a * 0.94));
    u.text(Font::Head, x + 14.0, y + 6.0, s.name, fade(INK, a));
    u.right(Font::Text, x + w - 14.0, y + 11.0, s.dial, fade(OXIDE, a));
    u.text(Font::Text, x + 14.0, y + 38.0, &format!("{}  ·  {}", song.band, song.title), fade(INK, a));
    let at = |mhz: f32| x + 14.0 + (mhz - 88.0) / 20.0 * (w - 28.0);
    for k in 0..=20 {
        let tall = if k % 4 == 0 { 9.0 } else { 5.0 };
        u.rect(at(88.0 + k as f32), y + 84.0 - tall, 1.0, tall, fade(INK, a * 0.55));
    }
    let to: f32 = s.dial.parse().unwrap_or(88.0);
    let slide = smooth(5.0, 4.3, g.dial);
    u.rect(at(lerp(to - 4.0, to, slide)) - 1.0, y + 68.0, 3.0, 20.0, fade(OXIDE, a));
}
pub fn meter(u: &mut Ui, ms: f32, scale: f32) {
    let t = format!("{:.0} FPS   {ms:.1} ms   %{:.0}", 1000.0 / ms.max(0.1), scale * 100.0);
    let w = u.measure(Font::Tiny, &t);
    u.over(Font::Tiny, (u.w - w) * 0.5, 10.0, &t, PAPER);
}
pub fn draw(u: &mut Ui, g: &Game, set: &Settings, atlas: &Atlas) {
    let (w, h) = (u.w, u.h);
    if g.blackout > 0.6 && g.banner.is_none() {
        return;
    }
    if g.ring.show > 0.0 {
        ring(u, g, atlas.guns);
    }
    tuner(u, g);
    atlas.mini(u, g);
    pointer(u, g);
    crate::derby::plate(u, g);
    crate::bus::plate(u, g);
    let place = g.world.district(g.me.pos.xz());
    if !place.is_empty() {
        u.over(Font::Text, 28.0, h - 232.0, place, PAPER);
    }
    let time = format!("{:02}:{:02}", g.hour as u32, (g.hour.fract() * 60.0) as u32);
    let t = u.measure(Font::Text, &time);
    u.over(Font::Text, 280.0 - t, h - 232.0, &time, PAPER);

    let cash = format!("₺{}", g.me.money);
    u.right(Font::Head, w - 28.0, 22.0, &cash, PAPER);
    if g.wanted > 0 {
        let hunted = g.unseen < 1.0;
        let a = if hunted { 1.0 } else { 0.45 + 0.4 * (g.age * 5.0).sin().abs() };
        let x = w - 74.0;
        u.rect(x - 14.0, 58.0, 60.0, 42.0, fade(PAPER, 0.92));
        tally(u, x, 66.0, g.wanted, a);
        if !hunted {
            u.right(Font::Tiny, x - 22.0, 70.0, tr("izini arıyorlar", "searching"), PAPER);
        }
    }

    if g.dial > 0.0 {
        dial(u, g);
    }
    if let Some(c) = g.riding_car().filter(|_| !g.bus.aboard) {
        let kmh = c.car.vel.len() * 3.6;
        let limit = g.speed_limit() * 3.6;
        let c0 = v2(w - 112.0, h - 104.0);
        let turn = match c.car.kind {
            cars::BIKE => 0.8 * g.me.breath,
            cars::MOTO => (c.car.rpm / 11000.0).min(1.0),
            _ => (c.car.rpm / 7000.0).min(1.0),
        };
        u.arc(c0, 76.0, -2.2, 2.2, 5.0, fade(INK, 0.55));
        u.arc(c0, 76.0, -2.2, -2.2 + 4.4 * turn, 5.0, if turn > 0.86 { OXIDE } else { PAPER });
        u.center(Font::Figure, c0.x, c0.y - 34.0, &format!("{kmh:.0}"), PAPER);
        let gear = if c.car.speed() < -0.5 { "R".into() } else { c.car.gear.to_string() };
        u.center(Font::Text, c0.x, c0.y + 18.0, &if c.car.kind == cars::BIKE { "km/h".into() } else { format!("km/h  {gear}") }, PAPER);
        if limit > 1.0 && kmh > limit + 12.0 {
            u.center(Font::Tiny, c0.x, c0.y + 44.0, &format!("{:.0}", (limit / 10.0).round() * 10.0), MUSTARD);
        }
        if c.car.health < 60.0 {
            let k = (c.car.health / 100.0).clamp(0.0, 1.0);
            u.rect(c0.x - 40.0, c0.y + 66.0, 80.0, 4.0, fade(INK, 0.6));
            u.rect(c0.x - 40.0, c0.y + 66.0, 80.0 * k, 4.0, if k < 0.3 { OXIDE } else { MUSTARD });
        }
        if let Some(s) = SPECS.get(c.car.kind) {
            u.right(Font::Tiny, w - 28.0, h - 212.0, &if c.car.plate == 0 { s.name.into() } else { format!("{} · {}", s.name, crate::plates::text(c.car.plate)) }, fade(PAPER, 0.8));
        }
    } else if g.me.weapon > 0
        && let Some(x) = ALL.get(g.me.weapon)
    {
        let clip = g.me.clip.at(g.me.weapon);
        let rest = format!("/ {}", g.me.ammo.at(g.me.weapon));
        let rw = u.measure(Font::Text, &rest);
        u.over(Font::Text, w - 28.0 - rw, h - 54.0, &rest, fade(PAPER, 0.85));
        u.right(Font::Figure, w - 36.0 - rw, h - 80.0, &clip.to_string(), if clip == 0 { OXIDE } else { PAPER });
        u.right(Font::Tiny, w - 28.0, h - 100.0, tr(x.name[0], x.name[1]), PAPER);
    }

    if g.ring.show.max(g.tuner.show) > 0.3 {
        // The ring owns the middle of the screen.
    } else if g.me.anim.aim > 0.4 || (g.eye() == View::First && g.me.weapon > 0 && g.riding.is_none()) {
        let c = v2(w * 0.5, h * 0.5);
        let gap = 5.0 + g.me.vel.len() * 1.6 + g.me.anim.recoil * 9.0;
        for d in [v2(1.0, 0.0), v2(-1.0, 0.0), v2(0.0, 1.0), v2(0.0, -1.0)] {
            u.line(c + d * gap, c + d * (gap + 8.0), 3.6, fade(INK, 0.6));
            u.line(c + d * gap, c + d * (gap + 8.0), 1.8, PAPER);
        }
        if g.hit_mark > 0.0 {
            for d in [v2(0.7, 0.7), v2(-0.7, 0.7), v2(0.7, -0.7), v2(-0.7, -0.7)] {
                u.line(c + d * 9.0, c + d * 17.0, 2.4, OXIDE);
            }
        }
    } else if g.room.is_some() || g.eye() == View::First {
        u.disc(v2(w * 0.5, h * 0.5), 2.0, fade(PAPER, 0.7));
    }

    // A long note would run into the goal in the middle, so it starts below it.
    let long = (g.job.is_some() || g.script.is_some()) && g.notes.iter().any(|n| u.measure(Font::Text, &n.0) > w * 0.5 - 260.0);
    let mut y = if long { 100.0 } else { 26.0 };
    for (n, left) in &g.notes {
        let a = left.min(1.0);
        let t = u.measure(Font::Text, n);
        u.rect(28.0, y, 3.0, 24.0, fade(OXIDE, a));
        u.rect(31.0, y, t + 22.0, 24.0, fade(PAPER, a * 0.93));
        u.text(Font::Text, 42.0, y + 1.0, n, fade(INK, a));
        y += 30.0;
    }
    if let Some(p) = &g.prompt {
        let (key, rest) = p.split_once("  ").unwrap_or(("", p));
        let (kw, rw) = (u.measure(Font::Text, key), u.measure(Font::Text, rest));
        let pad = if key.is_empty() { 0.0 } else { kw + 18.0 };
        let x = w * 0.5 - (pad + rw + 24.0) * 0.5;
        let y = h - if g.line.is_some() { 176.0 } else { 126.0 };
        u.rect(x, y, pad + rw + 24.0, 32.0, fade(PAPER, 0.93));
        if !key.is_empty() {
            u.rect(x, y, pad, 32.0, INK);
            u.text(Font::Text, x + 9.0, y + 5.0, key, PAPER);
        }
        u.text(Font::Text, x + pad + 12.0, y + 5.0, rest, INK);
    }
    if let Some(l) = &g.line {
        let lines = u.wrap(Font::Text, tr(&l.text[0], &l.text[1]), 640.0);
        let mut y = h - 70.0 - lines.len() as f32 * 25.0;
        let wide = lines.iter().map(|t| u.measure(Font::Text, t)).fold(0.0, f32::max) + 36.0;
        u.rect((w - wide) * 0.5, y - 26.0, wide, lines.len() as f32 * 25.0 + 34.0, fade(INK, 0.62));
        if !l.who.is_empty() {
            u.center(Font::Tiny, w * 0.5, y - 20.0, &upper(crate::voice::shown(&l.who)), MUSTARD);
        }
        for t in lines {
            u.center(Font::Text, w * 0.5, y, &t, PAPER);
            y += 25.0;
        }
    }
    if let Some(s) = &g.script {
        goal(u, tr(&s.goal[0], &s.goal[1]), s.timer);
    } else if let Some(j) = &g.job {
        goal(u, &g.job_goal(), (j.kind != crate::game::JobKind::Course && !(j.stage == 0 && j.kind == crate::game::JobKind::Cargo(crate::longhaul::LONG))).then_some(j.timer));
    }
    if let Some((t, left)) = &g.banner {
        let a = left.min(1.0);
        let text = tr(&t[0], &t[1]);
        let tw = u.measure(Font::Name, text);
        let y = h * 0.3;
        u.rect(0.0, y, tw + 118.0, 62.0, fade(PAPER, a * 0.95));
        u.rect(0.0, y + 58.0, tw + 118.0, 4.0, fade(OXIDE, a));
        u.text(Font::Name, 84.0, y + 10.0, text, fade(INK, a));
    }
    crate::folk::panel(u, g, set, [w, h]);
    crate::skill::panel(u, g, w);
    crate::fight::panel(u, g, [w, h]);
    crate::club::panel(u, g, set, w);
    if let Some(s) = &g.plates.slate {
        crate::plates::form(u, g, s, [w - 28.0 - 440.0, 120.0, 440.0]);
    } else if let Some(s) = &g.shop {
        let (x, bw) = (w - 28.0 - 440.0, 440.0);
        let row = 36.0;
        let y = 120.0;
        let tall = 74.0 + s.items.len() as f32 * row + 44.0;
        u.rect(x, y, bw, tall, PAPER);
        u.rect(x, y, bw, 5.0, OXIDE);
        u.text(Font::Name, x + 22.0, y + 18.0, s.title.unwrap_or_else(|| crate::game::building_name_of(s.usage)), INK);
        for (i, it) in s.items.iter().enumerate() {
            let y = y + 70.0 + i as f32 * row;
            let on = i == s.cursor;
            if on {
                u.rect(x, y, bw, row, INK);
            } else {
                u.rect(x + 22.0, y + row - 1.0, bw - 44.0, 1.0, fade(INK, 0.18));
            }
            let c = if on { PAPER } else { INK };
            u.text(Font::Text, x + 22.0, y + 7.0, tr(&it.name[0], &it.name[1]), c);
            let p = if it.price > 0 { format!("₺{}", it.price) } else { String::new() };
            let t = u.measure(Font::Text, &p);
            u.text(Font::Text, x + bw - 22.0 - t, y + 7.0, &p, if it.price > g.me.money { OXIDE } else { c });
        }
        let help = format!(
            "{}: {}    {}: {}",
            config::key_name(set.key(Act::Use)),
            if s.title.is_some() { tr("seç", "choose") } else { tr("satın al", "buy") },
            config::key_name(set.key(Act::Enter)),
            tr("çık", "leave")
        );
        u.text(Font::Tiny, x + 22.0, y + tall - 28.0, &help, INK);
    }
}

/// Points out the place to go to in the view itself, with the metres left.
fn pointer(u: &mut Ui, g: &Game) {
    let stairs = g.upstairs().map(|p| (Mark { pos: p.xz(), kind: MarkKind::Goal }, p));
    let street = || g.goal_mark().filter(|m| g.room.is_none() && matches!(m.kind, MarkKind::Goal | MarkKind::Job)).map(|m| (m, m.pos.at(g.world.height(m.pos) + 3.1)));
    let Some((m, at)) = stairs.or_else(street) else { return };
    let left = (m.pos - g.me.pos.xz()).len();
    if g.film.is_some() || !(if g.room.is_some() { 1.0 } else { 3.0 }..900.0).contains(&left) {
        return;
    }
    let p = g.cam.inv_point(at);
    if p.z > -1.0 {
        return;
    }
    let f = u.h * 0.5 / (g.fov * 0.5).tan();
    let c = v2(u.w * 0.5 - p.x / p.z * f, u.h * 0.5 + p.y / p.z * f);
    if !(40.0..u.w - 40.0).contains(&c.x) || !(90.0..u.h - 220.0).contains(&c.y) {
        return;
    }
    let home = Mark { kind: MarkKind::Home, ..m };
    pin(u, c, 10.0, if g.goal_at == Some(g.front_door()) { &home } else { &m }, g.goal_at);
    let text = format!("{left:.0} m");
    let t = u.measure(Font::Tiny, &text);
    u.rect(c.x - t * 0.5 - 6.0, c.y + 16.0, t + 12.0, 20.0, PAPER);
    u.text(Font::Tiny, c.x - t * 0.5, c.y + 18.0, &text, INK);
}
fn goal(u: &mut Ui, text: &str, timer: Option<f32>) {
    let w = u.w;
    if !text.is_empty() {
        let t = u.measure(Font::Text, text);
        u.rect(w * 0.5 - t * 0.5 - 16.0, 22.0, t + 32.0, 32.0, fade(PAPER, 0.93));
        u.text(Font::Text, w * 0.5 - t * 0.5, 27.0, text, INK);
    }
    if let Some(s) = timer {
        let s = s.max(0.0);
        u.center(Font::Head, w * 0.5, 58.0, &format!("{}:{:02}", s as u32 / 60, s as u32 % 60), if s < 15.0 { OXIDE } else { PAPER });
    }
}
