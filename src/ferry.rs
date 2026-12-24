//! Long ways made short: the coach between the cities, and the ferry that takes the car along.
use crate::audio::{self, Snd};
use crate::cars::SPECS;
use crate::city::Use;
use crate::config::{self, Act, Input, Settings};
use crate::game::{After, Buy, Game, Item, Shop};
use crate::lands::Survey;
use crate::math::*;
use crate::mesh::{Mesh, rgb, shade};
use crate::sites::face;
use crate::tex;
use crate::ui::tr;
use crate::world::{COUNTRY, DIRS, Kind, Place, SPOT, STREET, World, cell_from, cell_words, cells, ni};

/// The quays: one for the first country, one for each of the lands around it.
const QUAYS: [&str; 5] = ["Kordelya Feribot İskelesi", "Harman Feribot İskelesi", "Kuzey Feribot İskelesi", "Mirasol Feribot İskelesi", "Bağyakası Feribot İskelesi"];
/// From the end of the road to where the pier begins, and half its width.
const APRON: f32 = 9.0;
const HALF: f32 = 4.4;
/// Half the length of the slope that leads up to the boards.
const LEAD: f32 = 2.0;
/// Length of the ship, and how deep the water at her bow has to be.
const LONG: f32 = 62.0;
const DEPTH: f32 = 3.2;
/// How far beside the shelter the ticket machine stands.
pub const ASIDE: f32 = 3.3;

/// Which way somebody travels, and to which place in the list of its kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Trip {
    pub sea: bool,
    pub to: usize,
}

/// A pier as ground to walk and drive on.
#[derive(Clone, Copy)]
pub struct Pier {
    from: V2,
    out: V2,
    pub len: f32,
    pub fall: f32,
    /// Height of its boards at the shore, and of the road where it leads up to them.
    pub deck: f32,
    pub road: f32,
}
impl Pier {
    /// Whether a point is within `r` of the pier, the hut beside it or the ship.
    pub fn near(&self, p: V2, r: f32) -> bool {
        let d = p - self.from;
        (-LEAD - r..self.len + LONG + r).contains(&d.dot(self.out)) && d.dot(self.out.perp()).abs() < HALF + 8.0 + r
    }
    /// Height, direction and slope of the boards at a point, if it is on them.
    pub fn at(&self, p: V2) -> Option<(f32, V2, f32)> {
        let d = p - self.from;
        let z = d.dot(self.out);
        if !(-LEAD..self.len + 3.0).contains(&z) || d.dot(self.out.perp()).abs() > HALF {
            return None;
        }
        let rise = self.deck - self.road;
        Some(if z < LEAD {
            (lerp(self.road, self.deck, (z + LEAD) / (LEAD * 2.0)), self.out, rise / (LEAD * 2.0))
        } else {
            (self.deck - self.fall * (z / self.len).min(1.0), self.out, -self.fall / self.len)
        })
    }
}

impl World {
    /// How far out a pier from the end of a road reaches its ship, if one can stand there, and how much it falls on the way.
    pub fn pier(&self, n: usize) -> Option<(f32, f32)> {
        let (c, d) = (self.node(n), self.away(n));
        if self.neighbours(n).any(|e| (self.node(e.0) - c).norm().dot(d) > 0.35) {
            return None;
        }
        self.berth(c, d)
    }
    /// The same for any place on the shore and any way out to sea.
    fn berth(&self, c: V2, d: V2) -> Option<(f32, f32)> {
        let deck = self.bed(c);
        if !(1.7..11.0).contains(&deck) {
            return None;
        }
        let bed = |x: f32, z: f32| self.bed(c + d * z + d.perp() * x);
        let far = (6..76).map(|k| k as f32 * 3.0).find(|z| bed(0.0, *z) < -DEPTH)?;
        let fall = (deck - 3.0).max(0.0);
        let clear = (3..far as i32 / 3).all(|k| [-HALF, 0.0, HALF].iter().all(|x| bed(*x, k as f32 * 3.0) < deck - fall * k as f32 * 3.0 / far + 0.2));
        let afloat = (0..12).all(|k| [-14.0, 0.0, 14.0].iter().all(|x| bed(*x, far + 2.0 + k as f32 * 6.0) < -DEPTH + 0.6));
        let open = (1..4).all(|k| self.block_at(c + d * (k as f32 * 20.0)).is_none());
        (clear && afloat && open && fall < far * 0.13).then_some((far, fall))
    }
    /// Builds short roads down to the shore where the new lands have good places for a quay, nearest to their cities.
    pub fn landings(&mut self, s: &mut Survey) {
        let joined = self.reached();
        for (land, k) in [(1u8, 3usize), (2, 4), (4, 6)] {
            let Some(heart) = self.cities().nth(k).map(|p| p.node) else { continue };
            let far = |c: (i32, i32)| v2((c.0 - heart.0) as f32, (c.1 - heart.1) as f32).len();
            let mut shore: Option<Vec<(i32, i32)>> = None;
            let mut taken: Vec<(i32, i32)> = Vec::new();
            for turn in 0..3 {
                let ask = [SPOT, 4 + usize::from(land), turn];
                let known = s.book.recall(ask);
                let c = known.as_deref().map_or_else(
                    || {
                        let near = shore.get_or_insert_with(|| {
                            let mut all: Vec<_> = cells().filter(|c| self.land_of(*c) == land && (1.8..9.0).contains(&self.h.at(ni(c.0, c.1)))).collect();
                            all.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
                            all
                        });
                        let apart = |c: &(i32, i32)| !taken.iter().any(|t| (t.0 - c.0).abs().max((t.1 - c.1).abs()) < 12);
                        let bare = |c: &(i32, i32)| (-2..=2).all(|a| (-2..=2).all(|b| self.neighbours(ni(c.0 + a, c.1 + b)).next().is_none()));
                        near.iter().copied().find(|c| apart(c) && bare(c) && self.seaward(*c).is_some())
                    },
                    |w| (!w.is_empty()).then(|| cell_from(w)),
                );
                if known.is_none() {
                    s.book.note(ask, &c.map(|c| cell_words(c).to_vec()).unwrap_or_default());
                }
                let Some((c, (d, x, y, sign))) = c.and_then(|c| Some((c, self.seaward(c)?))) else { break };
                let (n, m) = (ni(c.0, c.1), ni(c.0 - x, c.1 - y));
                let Some(to) = crate::lands::nearest(m, &joined) else { break };
                if let Some(e) = self.road.get_mut(if sign > 0 { m } else { n }).and_then(|r| r.get_mut(d)) {
                    *e = COUNTRY;
                }
                self.lay(s, m, to, COUNTRY, &joined);
                taken.push(c);
            }
        }
    }
    /// The way out to sea from a node on the shore where a pier could stand: its place in the list of directions, the step and its sign.
    fn seaward(&self, c: (i32, i32)) -> Option<(usize, i32, i32, i32)> {
        DIRS.into_iter().enumerate().flat_map(|(d, (x, y))| [(d, x, y, 1), (d, -x, -y, -1)]).find(|(_, x, y, _)| {
            let back = self.h.at(ni(c.0 - x, c.1 - y));
            (2.0..24.0).contains(&back) && self.berth(self.node(ni(c.0, c.1)), v2(*x as f32, *y as f32).norm()).is_some_and(|p| p.0 < 150.0)
        })
    }
    /// Finds every quay its place, as near to the city of its land as the shore allows.
    pub fn quays(&mut self) {
        let hearts: Vec<V2> = [0usize, 3, 4, 5, 6].iter().filter_map(|k| self.cities().nth(*k)).map(|p| self.node(ni(p.node.0, p.node.1))).collect();
        let mut best: [Option<(f32, (i32, i32))>; 5] = [None; 5];
        for c in cells() {
            let n = ni(c.0, c.1);
            let h = self.h.at(n);
            if !(1.6..11.5).contains(&h) || !self.neighbours(n).any(|e| e.3 >= STREET) || self.decks.contains_key(&n) {
                continue;
            }
            let land = usize::from(self.land_of(c));
            let (Some(b), Some(heart)) = (best.get_mut(land), hearts.get(land)) else { continue };
            let d = (self.node(n) - *heart).len();
            if b.is_none_or(|b| d < b.0) && self.pier(n).is_some() {
                *b = Some((d, c));
            }
        }
        for (name, b) in QUAYS.into_iter().zip(best) {
            let Some((_, node)) = b else { continue };
            let n = ni(node.0, node.1);
            let Some((len, fall)) = self.pier(n) else { continue };
            let (from, out) = (self.node(n), self.away(n));
            self.piers.push(Pier { from, out, len, fall, deck: self.bed(from) + 0.11, road: self.bed(from - out * LEAD) });
            self.places.push(Place { name, kind: Kind::Quay, node, radius: 110.0 });
        }
    }
    /// The stop in each city where the coaches leave from.
    pub fn stations(&mut self) {
        let stops = crate::bus::stops(self);
        self.coaches = self.cities().map(|c| self.node(ni(c.node.0, c.node.1))).filter_map(|c| stops.iter().copied().min_by(|a, b| (*a - c).len2().total_cmp(&(*b - c).len2()))).collect();
    }
}

/// The ticket machine beside a stop: feet on the pavement, face towards +z.
pub fn machine(m: &mut Mesh, at: Xf) {
    let mut add = |mat: usize, c: V3, h: V3, col: [u8; 4]| m.boxed(mat, at.then(Xf::at(c)), h, 1.0, col);
    let blue = rgb(0.12, 0.25, 0.38, 0.4);
    add(tex::FLAT, v3(0.0, 0.05, 0.0), v3(0.34, 0.05, 0.26), rgb(0.3, 0.31, 0.32, 0.2));
    add(tex::FLAT, v3(0.0, 0.95, 0.0), v3(0.29, 0.85, 0.2), blue);
    add(tex::FLAT, v3(0.0, 1.3, 0.202), v3(0.2, 0.15, 0.004), rgb(0.6, 0.78, 0.82, 0.9));
    add(tex::FLAT, v3(-0.1, 1.03, 0.204), v3(0.07, 0.05, 0.006), rgb(0.8, 0.8, 0.78, 0.3));
    add(tex::FLAT, v3(0.12, 1.03, 0.206), v3(0.05, 0.012, 0.004), rgb(0.05, 0.05, 0.06, 0.2));
    add(tex::FLAT, v3(0.0, 0.62, 0.2), v3(0.13, 0.07, 0.012), rgb(0.05, 0.05, 0.06, 0.3));
    add(tex::FLAT, v3(0.0, 2.12, 0.0), v3(0.52, 0.2, 0.06), rgb(0.93, 0.7, 0.2, 0.3));
    add(tex::FLAT, v3(0.0, 1.86, 0.0), v3(0.05, 0.08, 0.05), blue);
    for (turn, z) in [(0.0, 0.066), (PI, -0.066)] {
        m.append(&crate::wear::sign("OTOGAR", 0.17, rgb(0.1, 0.12, 0.16, 0.2)), at.then(Xf::yaw(turn, v3(0.0, 2.05, z))), None);
    }
}

/// The pier relative to the end of its road, with +z leading out to sea: its boards, piles, lamps and the hut for the tickets.
pub fn pier(p: &Pier, plain: bool, drop: &dyn Fn(f32, f32) -> f32) -> Mesh {
    let (far, fall, low) = (p.len, p.fall, p.road - p.deck);
    let mut m = Mesh::default();
    let grey = rgb(0.7, 0.69, 0.66, 0.1);
    face(&mut m, tex::CONCRETE, [v3(-HALF, low, -LEAD), v3(HALF, low, -LEAD), v3(HALF, 0.0, LEAD), v3(-HALF, 0.0, LEAD)], UP, 3.0, grey);
    for x in [-HALF, HALF] {
        face(&mut m, tex::CONCRETE, [v3(x, low, -LEAD), v3(x, 0.0, LEAD), v3(x, -0.9, LEAD), v3(x, low - 0.9, -LEAD)], v3(x, 0.0, 0.0).norm(), 3.0, shade(grey, 0.9));
    }
    let mut add = |mat: usize, lo: V3, hi: V3, col: [u8; 4]| m.boxed(mat, Xf::at((lo + hi) * 0.5), (hi - lo) * 0.5, 3.0, col);
    let steps = (far / 6.0) as i32;
    for k in 0..steps {
        let at = |k: i32| lerp(LEAD, far, k as f32 / steps as f32);
        add(tex::CONCRETE, v3(-HALF, -0.55, at(k)), v3(HALF, 0.0, at(k + 1)), grey);
    }
    let lean = |m: Mesh| {
        let mut m = m;
        for v in &mut m.verts {
            v.pos[1] -= fall * (v.pos[2] / far).clamp(0.0, 1.0);
        }
        m
    };
    if plain {
        return lean(m);
    }
    for side in [-1.0f32, 1.0] {
        let x = side * (HALF - 0.12);
        add(tex::CONCRETE, v3(x - 0.12, 0.0, APRON), v3(x + 0.12, 0.3, far), shade(grey, 0.9));
        let mut z = APRON;
        while z < far {
            add(tex::CONCRETE, v3(x - 0.3, drop(x, z) - 1.0, z - 0.3), v3(x + 0.3, -0.5, z + 0.3), shade(grey, 0.8));
            // A rail on posts, and a bollard on every other bay.
            add(tex::FLAT, v3(x - 0.03, 0.3, z - 0.03), v3(x + 0.03, 1.12, z + 0.03), rgb(0.9, 0.9, 0.88, 0.3));
            z += 6.0;
        }
        for y in [0.7, 1.1] {
            add(tex::FLAT, v3(x - 0.025, y - 0.025, APRON), v3(x + 0.025, y + 0.025, far - 1.0), rgb(0.9, 0.9, 0.88, 0.3));
        }
    }
    let mut z = APRON + 4.0;
    while z < far {
        add(tex::FLAT, v3(-0.07, 0.002, z), v3(0.07, 0.006, z + 2.0), rgb(0.92, 0.91, 0.86, 0.2));
        z += 5.0;
    }
    lean(m)
}

/// The ferry at rest: her bow at the origin on the water line, the rest of her along +z.
pub fn ship(plain: bool) -> Mesh {
    let mut m = Mesh::default();
    let (navy, white, red) = (rgb(0.1, 0.19, 0.29, 0.5), rgb(0.93, 0.93, 0.9, 0.4), rgb(0.55, 0.16, 0.12, 0.2));
    // Half widths at the keel, on the water line and at the deck, from bow to stern.
    let ribs = [(0.0, 1.6, 2.6, 3.7), (4.0, 2.8, 4.2, 5.4), (10.0, 4.6, 6.0, 6.8), (18.0, 5.8, 7.0, 7.3), (46.0, 5.8, 7.0, 7.3), (56.0, 4.8, 6.6, 7.1), (LONG, 3.4, 6.0, 6.7)];
    let rib = |(z, a, b, c): (f32, f32, f32, f32)| [v3(0.0, -2.5, z), v3(a, -2.3, z), v3(b, 0.35, z), v3(c, 5.2, z)];
    for (a, b) in ribs.iter().zip(ribs.iter().skip(1)) {
        let (p, q) = (rib(*a), rib(*b));
        for k in 0..3usize {
            let col = if k == 2 { navy } else { red };
            for s in [1.0f32, -1.0] {
                let side = |v: V3| v3(v.x * s, v.y, v.z);
                face(&mut m, tex::FLAT, [p.at(k), q.at(k), q.at(k + 1), p.at(k + 1)].map(side), if k == 0 { UP * -1.0 } else { v3(s, 0.0, 0.0) }, 4.0, col);
            }
        }
        let deck = [v3(-p[3].x, 5.2, p[3].z), v3(p[3].x, 5.2, p[3].z), v3(q[3].x, 5.2, q[3].z), v3(-q[3].x, 5.2, q[3].z)];
        face(&mut m, tex::CONCRETE, deck, UP, 4.0, rgb(0.42, 0.5, 0.46, 0.15));
        // A white band under the rail.
        for s in [1.0f32, -1.0] {
            let band = [v3(p[3].x * s, 5.2, p[3].z), v3(q[3].x * s, 5.2, q[3].z), v3(q[3].x * s, 6.2, q[3].z), v3(p[3].x * s, 6.2, p[3].z)];
            for out in [s, -s] {
                face(&mut m, tex::FLAT, band.map(|v| v + v3(out * 0.03, 0.0, 0.0)), v3(out, 0.0, 0.0), 4.0, white);
            }
        }
    }
    let (_, a, b, c) = ribs[6];
    face(&mut m, tex::FLAT, [v3(-c, 6.2, LONG), v3(c, 6.2, LONG), v3(b, 0.35, LONG), v3(-b, 0.35, LONG)], v3(0.0, 0.0, 1.0), 4.0, navy);
    face(&mut m, tex::FLAT, [v3(-b, 0.35, LONG), v3(b, 0.35, LONG), v3(a, -2.3, LONG), v3(-a, -2.3, LONG)], v3(0.0, 0.0, 1.0), 4.0, red);
    // The open mouth of the car deck.
    face(&mut m, tex::FLAT, [v3(-1.6, -2.3, 0.0), v3(1.6, -2.3, 0.0), v3(2.6, 0.35, 0.0), v3(-2.6, 0.35, 0.0)], v3(0.0, 0.0, -1.0), 4.0, red);
    let mut add = |mat: usize, lo: V3, hi: V3, col: [u8; 4]| m.boxed(mat, Xf::at((lo + hi) * 0.5), (hi - lo) * 0.5, 4.0, col);
    let dark = rgb(0.05, 0.07, 0.09, 0.95);
    add(tex::FLAT, v3(-2.6, 0.35, -0.02), v3(2.6, 1.6, 0.3), rgb(0.3, 0.32, 0.33, 0.2));
    add(tex::FLAT, v3(-3.1, 1.6, 0.3), v3(3.1, 5.2, 0.6), rgb(0.13, 0.13, 0.13, 0.1));
    for x in [-3.2f32, 3.2] {
        add(tex::FLAT, v3(x - 0.45, 1.0, -0.1), v3(x + 0.45, 5.3, 0.4), navy);
    }
    add(tex::FLAT, v3(-3.7, 4.9, -0.1), v3(3.7, 6.2, 0.4), white);
    // Saloons one above the other, each with its row of windows.
    let floors: [(f32, f32, f32, f32, f32); 3] = [(5.2, 8.0, 6.3, 13.0, 55.0), (8.0, 10.7, 5.6, 17.0, 50.0), (10.7, 13.3, 6.6, 18.0, 25.0)];
    for (k, (lo, hi, half, z0, z1)) in floors.into_iter().enumerate() {
        add(tex::FLAT, v3(-half, lo, z0), v3(half, hi, z1), white);
        add(tex::FLAT, v3(-half - 0.5, hi - 0.12, z0 - 0.6), v3(half + 0.5, hi + 0.06, z1 + 0.6), shade(white, 0.92));
        if plain {
            continue;
        }
        if k == 2 {
            add(tex::FLAT, v3(-half + 0.3, lo + 1.05, z0 - 0.03), v3(half - 0.3, hi - 0.5, z0), dark);
        }
        let n = ((z1 - z0) / 2.4) as i32;
        for i in 0..n {
            let z = z0 + 0.7 + i as f32 * 2.4;
            for x in [-half, half] {
                add(tex::FLAT, v3(x - 0.03, lo + 1.0, z), v3(x + 0.03, hi - 0.55, z + 1.7), dark);
            }
        }
    }
    add(tex::FLAT, v3(-1.7, 10.7, 38.0), v3(1.7, 16.6, 43.0), rgb(0.86, 0.6, 0.18, 0.3));
    add(tex::FLAT, v3(-1.75, 15.4, 37.9), v3(1.75, 16.7, 43.1), rgb(0.08, 0.08, 0.09, 0.2));
    add(tex::FLAT, v3(-0.12, 13.3, 21.0), v3(0.12, 19.0, 21.24), white);
    add(tex::FLAT, v3(-1.5, 16.6, 21.0), v3(1.5, 16.75, 21.2), white);
    if plain {
        return m;
    }
    for side in [-1.0f32, 1.0] {
        for z in [29.0f32, 35.0, 46.0] {
            let c = v3(side * 6.7, 9.2, z);
            let p = [(-2.6, 0.1), (-2.2, 0.62), (0.0, 0.86), (2.2, 0.62), (2.6, 0.1)].map(|(z, r)| (c + v3(0.0, 0.0, z), r));
            m.tube(tex::FLAT, &p, 10, rgb(0.9, 0.4, 0.12, 0.4), true);
            for e in [-1.7f32, 1.7] {
                m.tube(tex::FLAT, &[(v3(side * 5.7, 8.0, z + e), 0.07), (v3(side * 5.9, 10.4, z + e), 0.07), (v3(side * 6.7, 10.5, z + e), 0.06), (v3(side * 6.7, 9.9, z + e), 0.03)], 6, white, false);
            }
        }
        let word = crate::wear::sign("MARTI", 1.1, white);
        let turn = if side > 0.0 { PI * 0.5 } else { -PI * 0.5 };
        m.append(&word, Xf::yaw(-turn, v3(side * 7.42, 3.3, 24.0)), None);
        for z in 0..7 {
            m.tube(tex::FLAT, &[(v3(side * 7.36, 4.35, 26.0 + z as f32 * 3.2), 0.3), (v3(side * 7.42, 4.35, 26.0 + z as f32 * 3.2), 0.26)], 12, dark, true);
        }
    }
    m
}

impl Game {
    /// Where one can go from here, how far it is, and what the road or the sea asks for it.
    fn trips(&self, sea: bool, here: usize) -> Vec<Item> {
        let car = sea && self.riding.is_some();
        let list: Vec<(V2, &str)> =
            if sea { self.quays().map(|p| (self.world.node(ni(p.node.0, p.node.1)), p.name)).collect() } else { self.world.coaches.iter().copied().zip(self.world.cities().map(|c| c.name)).collect() };
        let Some(from) = list.get(here).map(|l| l.0) else { return Vec::new() };
        let heads = if self.mate.with { 2 } else { 1 };
        list.iter()
            .enumerate()
            .filter(|(k, _)| *k != here)
            .map(|(k, (p, name))| {
                let far = (*p - from).len() / 1000.0;
                let h = hours(sea, far);
                let (whole, rest) = (h as u32, (h.fract() * 60.0) as u32 / 5 * 5);
                let price = self.ticket(20 + (far * if sea { 5.0 } else { 6.0 }) as i64) * heads + if car { 60 + (far * 9.0) as i64 } else { 0 };
                Item { name: [format!("{name} · {whole} sa {rest} dk"), format!("{name} · {whole} h {rest} min")], price, act: Buy::Voyage(Trip { sea, to: k }) }
            })
            .collect()
    }
    fn quays(&self) -> impl Iterator<Item = &Place> {
        self.world.places.iter().filter(|p| p.kind == Kind::Quay)
    }
    /// The machine at a coach stop or the gate of a quay, on foot or at the wheel. True when it takes the key.
    pub fn at_terminal(&mut self, input: &Input, set: &Settings) -> bool {
        let me = self.me.pos.xz();
        let wheel = self.riding_car().map(|u| (u.car.vel.len(), SPECS.get(u.car.kind).map_or(0.0, |s| s.l), u.tow.is_some()));
        // At the gate or on the boards, but not in the water under them.
        let quay = self.world.piers.iter().position(|p| {
            let d = me - p.from;
            d.dot(p.out.perp()).abs() < HALF + 3.0 && (-7.0..p.len).contains(&d.dot(p.out)) && self.me.pos.y > p.deck - p.fall - 1.5
        });
        let coach = if wheel.is_none() { self.world.coaches.iter().position(|p| (*p - me).len() < 7.0 && self.machine_near()) } else { None };
        let Some((sea, here)) = quay.map(|k| (true, k)).or_else(|| coach.map(|k| (false, k))) else { return false };
        let key = config::key_name(set.key(Act::Use));
        if self.script.is_some() || self.job.is_some() || self.wanted > 0 {
            self.prompt = Some(tr("Önce elindeki işi bitir.", "Finish what you're doing first.").into());
            return false;
        }
        match wheel {
            Some((v, ..)) if v > 1.5 => return false,
            Some((_, long, tow)) if long > 9.5 || tow => {
                self.prompt = Some(tr("Bu araç feribota sığmaz.", "This vehicle won't fit on the ferry.").into());
                return false;
            }
            _ => {}
        }
        let what = match (sea, wheel.is_some()) {
            (true, true) => tr("Arabayla feribota bin", "Drive onto the ferry"),
            (true, false) => tr("Feribota bin", "Board the ferry"),
            _ => tr("Şehirlerarası otobüs bileti", "Coach tickets between cities"),
        };
        self.prompt = Some(format!("{key}  {what}"));
        if input.pressed(set, Act::Use) {
            let items = self.trips(sea, here);
            let title = if sea { tr("Feribot", "Ferry") } else { tr("Otogar", "Coach station") };
            self.shop = Some(Shop { usage: Use::Home, title: Some(title), cursor: 0, items });
            audio::ui(Snd::Click);
        }
        true
    }
    fn machine_near(&self) -> bool {
        let me = self.me.pos.xz();
        self.streamer.around(me, 1).flat_map(|t| &t.stops).any(|(p, yaw)| (p.xz() + heading(*yaw).xz() * ASIDE - me).len() < 1.9)
    }
    pub fn embark(&mut self, t: Trip, price: i64) {
        self.me.money -= price;
        self.shop = None;
        audio::ui(Snd::Cash);
        audio::play(if t.sea { Snd::Chain } else { Snd::Hiss }, self.me.pos + UP * 2.0, 1.0);
        self.after = Some(After::Land(t));
    }
    /// Steps ashore, or drives there, with the hours of the way gone by.
    pub fn land(&mut self, t: Trip) {
        let from = self.me.pos.xz();
        let (p, yaw) = if t.sea {
            let Some(n) = self.quays().nth(t.to).map(|p| ni(p.node.0, p.node.1)) else { return };
            let back = self.world.away(n) * -1.0;
            // On the right-hand side of the road that leads away from the water.
            (self.world.node(n) + back.perp() * 2.2, yaw_of(back.at(0.0)))
        } else {
            let Some(s) = self.world.coaches.get(t.to).copied() else { return };
            let (kerb, yaw) = self.kerb(s);
            (kerb + heading(yaw).xz().perp() * 2.8, yaw)
        };
        let at = p.at(self.world.ground(p).0);
        self.cars.retain(|c| Some(c.car.id) == self.riding || c.touched || (c.car.pos.xz() - p).len() > 14.0);
        if let Some(u) = self.riding.and_then(|id| self.cars.iter_mut().find(|u| u.car.id == id)) {
            (u.car.pos, u.car.yaw, u.car.vel) = (at + UP * 0.1, yaw, V3::default());
        }
        (self.me.pos, self.me.vel, self.me.yaw, self.focus) = (at, V3::default(), yaw, at);
        self.me.look = v2(yaw, 0.0);
        self.doze(hours(t.sea, (p - from).len() / 1000.0), 0.5);
        self.reroute();
        self.save_now = true;
        let name = self.world.place_near(p).map_or("", |q| q.name);
        self.note(format!("{}: {name}", tr("Vardın", "You have arrived")));
    }
}
/// How long a way of so many kilometres takes.
fn hours(sea: bool, far: f32) -> f32 {
    0.4 + far * if sea { 0.14 } else { 0.11 }
}

#[cfg(feature = "probe")]
impl Game {
    /// Stands at a quay or a coach stop, or travels on from it.
    pub fn probe_ferry(&mut self, what: &str, k: usize, back: f32) {
        match what {
            "quay" => {
                let Some(n) = self.quays().nth(k).map(|p| ni(p.node.0, p.node.1)) else { return println!("  no quay") };
                let p = self.world.node(n) + self.world.away(n) * back;
                self.me.pos = p.at(self.world.ground(p).0.max(self.world.height(self.world.node(n)) + 0.2));
                self.me.look = v2(yaw_of(self.world.away(n).at(0.0)), 0.0);
                println!("  quay {:?} pier {:?}", crate::world::node_ij(n), self.world.pier(n));
            }
            "drive" => {
                let Some(n) = self.quays().nth(k).map(|p| ni(p.node.0, p.node.1)) else { return };
                let out = self.world.away(n);
                let p = self.world.node(n) + out * back;
                let at = p.at(self.world.ground(p).0 + 0.3);
                self.cars.retain(|c| Some(c.car.id) == self.riding || (c.car.pos.xz() - p).len() > 12.0);
                if let Some(u) = self.riding.and_then(|id| self.cars.iter_mut().find(|u| u.car.id == id)) {
                    (u.car.pos, u.car.yaw, u.car.vel) = (at, yaw_of(out.at(0.0)), V3::default());
                }
                (self.me.pos, self.focus, self.me.look) = (at, at, v2(yaw_of(out.at(0.0)), 0.0));
                return;
            }
            "coach" => {
                let Some(p) = self.world.coaches.get(k).copied() else { return };
                let (_, yaw) = self.kerb(p);
                let q = p + heading(yaw).xz() * ASIDE + heading(yaw).xz().perp() * back;
                (self.me.pos, self.me.look) = (q.at(self.world.ground(q).0), v2(yaw - PI * 0.5, 0.0));
            }
            _ => self.land(Trip { sea: what == "sea", to: k }),
        }
        (self.riding, self.focus) = (self.riding.filter(|_| back < -12.0), self.me.pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_has_its_quay_and_every_city_its_coach() {
        let w = World::generate();
        let quays: Vec<&Place> = w.places.iter().filter(|p| p.kind == Kind::Quay).collect();
        assert_eq!(quays.iter().map(|p| p.name).collect::<Vec<_>>(), QUAYS);
        for p in &quays {
            let far = w.pier(ni(p.node.0, p.node.1));
            println!("{} {:?} pier {far:?}", p.name, p.node);
            assert!(far.is_some_and(|f| f.0 > APRON));
        }
        assert_eq!(w.coaches.len(), crate::world::CITIES);
    }
    #[test]
    fn ways_cross_the_whole_country() {
        let w = World::generate();
        let nodes: Vec<usize> = w.cities().map(|c| ni(c.node.0, c.node.1)).collect();
        for (a, b) in [(4, 5), (3, 6), (0, 3)] {
            let clock = std::time::Instant::now();
            let way = crate::agents::route_by(&w, nodes.at(a), nodes.at(b), false);
            println!("{a} to {b}: {} corners in {:?}", way.len(), clock.elapsed());
            assert!(way.len() > 50);
        }
    }
}
