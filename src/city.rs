//! Blocks and buildings: layout is shared by meshing, collision and interiors.
use crate::math::*;
use crate::mesh::*;
use crate::tex;
use crate::world::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Use {
    #[default]
    Home,
    Market,
    Cafe,
    Arms,
    Garage,
    Clothes,
    Office,
    Police,
    Clinic,
    Hall,
    Mosque,
    Barber,
    /// Fast food, pastries, and the headman's office.
    Grill,
    Sweets,
    Headman,
    School,
    /// A software house.
    Studio,
    Phones,
    Computers,
    Post,
    /// Branches of the marketplaces Kervansepet and Mandallı, and the office of the listings.
    Kervan,
    Mandal,
    Rihtim,
    /// A sports club.
    Club,
}
impl Use {
    pub fn is_shop(self) -> bool {
        matches!(
            self,
            Self::Market
                | Self::Cafe
                | Self::Arms
                | Self::Garage
                | Self::Clothes
                | Self::Police
                | Self::Clinic
                | Self::Barber
                | Self::Grill
                | Self::Sweets
                | Self::Headman
                | Self::Phones
                | Self::Computers
                | Self::Post
                | Self::Kervan
                | Self::Mandal
                | Self::Rihtim
                | Self::Club
        )
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Roof {
    Flat,
    Gable,
    Hip,
}
#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub id: u32,
    pub q: [V2; 4],
    pub y: f32,
    pub floors: u32,
    pub ground: f32,
    pub floor: f32,
    pub over: f32,
    pub wall: usize,
    pub sheet: usize,
    pub color: [u8; 4],
    pub trim: [u8; 4],
    pub roof: Roof,
    pub tile: [u8; 4],
    pub usage: Use,
    pub zone: Zone,
}
impl Building {
    pub fn top(&self) -> f32 {
        self.y + self.ground + (self.floors.max(1) - 1) as f32 * self.floor
    }
    /// Local frame: x along the front (left to right from the street), y up, z towards the street.
    pub fn frame(&self) -> Xf {
        let r = (self.q[1] - self.q[0]).norm().at(0.0);
        Xf { x: r, y: UP, z: r.cross(UP), t: self.q[0].at(self.y) }
    }
    pub fn width(&self) -> f32 {
        (self.q[1] - self.q[0]).len()
    }
    pub fn depth(&self) -> f32 {
        let f = self.frame();
        (-f.inv_point(self.q[2].at(0.0)).z).min(-f.inv_point(self.q[3].at(0.0)).z)
    }
    pub fn bays(&self) -> u32 {
        ((self.width() / 3.1).round() as u32).max(1)
    }
    /// Where the windows of the front lie across a bay, as shares of its width.
    pub fn window_sides(&self) -> [f32; 2] {
        if self.sheet == tex::FACADE_OLD { [0.31, 0.69] } else { [0.2, 0.8] }
    }
    /// Sill and lintel of the windows of a floor, above the foot of the building; work halls have no such rows.
    pub fn window_rows(&self, floor: u32) -> Option<[f32; 2]> {
        if self.sheet == tex::FACADE_WORK || floor >= self.floors {
            return None;
        }
        let [t, b] = if self.sheet == tex::FACADE_OLD { [0.16, 0.8] } else { [0.2, 0.78] };
        let Some(up) = floor.checked_sub(1) else { return Some([1.05, 2.5]) };
        let y = self.ground + up as f32 * self.floor;
        Some([y + self.floor * (1.0 - b), y + self.floor * (1.0 - t)])
    }
    pub fn door(&self) -> f32 {
        let n = self.bays();
        ((n / 2) as f32 + 0.5) * self.width() / n as f32
    }
    pub fn door_pos(&self) -> V3 {
        self.frame().point(v3(self.door(), 0.0, 0.6))
    }
}

/// The colours the newer cities are painted in.
fn palette(city: u8) -> Option<&'static [[f32; 3]]> {
    const GRAIN: [[f32; 3]; 5] = [[0.9, 0.79, 0.58], [0.84, 0.68, 0.52], [0.72, 0.5, 0.41], [0.92, 0.87, 0.75], [0.68, 0.56, 0.46]];
    const TIMBER: [[f32; 3]; 5] = [[0.62, 0.45, 0.31], [0.8, 0.78, 0.7], [0.48, 0.36, 0.27], [0.55, 0.58, 0.5], [0.7, 0.55, 0.4]];
    const CHALK: [[f32; 3]; 5] = [[0.97, 0.97, 0.95], [0.95, 0.94, 0.9], [0.98, 0.96, 0.92], [0.8, 0.88, 0.93], [0.96, 0.9, 0.8]];
    const SIENNA: [[f32; 3]; 5] = [[0.86, 0.66, 0.48], [0.79, 0.55, 0.45], [0.93, 0.81, 0.62], [0.88, 0.72, 0.64], [0.7, 0.46, 0.38]];
    match city {
        4 => Some(&GRAIN),
        5 => Some(&TIMBER),
        6 => Some(&CHALK),
        7 => Some(&SIENNA),
        _ => None,
    }
}
/// The tint of a roof up close: slate in the mountains, red clay elsewhere.
fn tile(city: u8) -> [u8; 4] {
    match city {
        5 => rgb(0.42, 0.6, 0.86, 0.12),
        7 => rgb(0.8, 0.66, 0.6, 0.1),
        _ => rgb(0.95, 0.9, 0.86, 0.1),
    }
}
pub fn far_roof(city: u8) -> [u8; 4] {
    match city {
        5 => rgb(0.27, 0.25, 0.27, 0.1),
        7 => rgb(0.52, 0.27, 0.18, 0.1),
        _ => rgb(0.62, 0.36, 0.25, 0.1),
    }
}

const PASTEL: [[f32; 3]; 12] = [
    [0.93, 0.85, 0.68],
    [0.9, 0.76, 0.6],
    [0.88, 0.68, 0.56],
    [0.78, 0.82, 0.8],
    [0.72, 0.78, 0.83],
    [0.95, 0.92, 0.85],
    [0.82, 0.8, 0.74],
    [0.86, 0.79, 0.62],
    [0.74, 0.79, 0.68],
    [0.91, 0.82, 0.76],
    [0.8, 0.62, 0.5],
    [0.69, 0.7, 0.7],
];
const SHOPS: [Use; 9] = [Use::Market, Use::Cafe, Use::Clothes, Use::Barber, Use::Market, Use::Arms, Use::Garage, Use::Clinic, Use::Police];

/// The yellow brick house where the story begins.
pub const HOUSE: u32 = 95_291_504;

pub fn buildings(w: &World, c: (i32, i32)) -> Vec<Building> {
    let zone = w.zone.at(ci(c.0, c.1));
    let mut out = Vec::new();
    if !matches!(zone, Zone::Center | Zone::Old | Zone::Housing | Zone::Suburb | Zone::Industry | Zone::Village | Zone::Port | Zone::Square | Zone::Stop) {
        return out;
    }
    if let Some(s) = w.schools.iter().find(|s| s.cell == c) {
        return vec![s.building(w)];
    }
    let city = w.owner.at(ci(c.0, c.1));
    let style = crate::world::style(city);
    let seed = hash2(c.0, c.1, SEED + 500);
    let mut rng = Rng::new(seed);
    let sides = w.sides(c);
    if zone == Zone::Square {
        if seed.is_multiple_of(3) {
            let q = inset(w.corners(c), [17.0; 4]);
            let y = q.iter().map(|p| w.height(*p)).fold(f32::MAX, f32::min) + 0.14;
            out.push(Building {
                id: seed & !63,
                q: [q[1], q[0], q[3], q[2]],
                y,
                floors: 1,
                ground: 9.0,
                floor: 4.0,
                over: 0.0,
                wall: tex::STONE,
                sheet: tex::STONE,
                color: rgb(0.96, 0.92, 0.84, 0.1),
                trim: rgb(0.5, 0.55, 0.56, 0.4),
                roof: Roof::Flat,
                tile: tile(city),
                usage: Use::Mosque,
                zone,
            });
        }
        return out;
    }
    if zone == Zone::Stop {
        let Some(k) = (0..4usize).find(|k| sides.at(*k) > 0) else { return out };
        let (a, b) = (w.corners(c).at(k), w.corners(c).at((k + 1) % 4));
        let t = (b - a).norm();
        let mid = a.lerp(b, 0.5) + t.perp() * 27.0;
        let color = rng.pick(&PASTEL);
        for (i, (usage, x, wide)) in [(if seed.is_multiple_of(2) { Use::Grill } else { Use::Cafe }, -11.0, 11.0), (Use::Market, 0.0, 11.0), (Use::Garage, 11.0, 11.0)].into_iter().enumerate() {
            let (l, r) = (mid + t * (x - wide * 0.5), mid + t * (x + wide * 0.5));
            let q = [r, l, l + t.perp() * 11.0, r + t.perp() * 11.0];
            let y = q.iter().map(|p| w.height(*p)).fold(f32::MAX, f32::min).max(w.height(l.lerp(r, 0.5)) - 0.6) + 0.16;
            out.push(Building {
                id: (seed & !63) | i as u32,
                q,
                y,
                floors: 1,
                ground: 4.2,
                floor: 3.05,
                over: 0.0,
                wall: tex::PLASTER,
                sheet: tex::FACADE,
                color: rgb(color[0], color[1], color[2], 0.12),
                trim: rgb(0.93, 0.91, 0.86, 0.2),
                roof: Roof::Flat,
                tile: tile(city),
                usage,
                zone,
            });
        }
        return out;
    }
    let (set, depth, lot, fill): (f32, f32, f32, f32) = match zone {
        Zone::Center => (0.0, 14.0, 15.0, 1.0),
        Zone::Old => (0.0, 10.5, 9.0, 0.97),
        Zone::Housing => (if style == 3 { 3.0 } else { 0.4 }, 13.0, if style == 3 { 21.0 } else { 15.5 }, 0.94),
        Zone::Suburb => (4.0, 11.0, 19.0, 0.9),
        Zone::Village => (2.5, 10.0, 18.0, 0.66),
        Zone::Port => (3.0, 17.0, 34.0, 0.7),
        _ => (3.0, 18.0, 36.0, 0.9),
    };
    let line = sides.map(|k| (HALF_W.at(k as usize) + WALK_W.at(k as usize)).max(3.0) + set);
    let outer = inset(w.corners(c), line);
    let short = (0..4).map(|k| (outer.at((k + 1) % 4) - outer.at(k)).len()).fold(f32::MAX, f32::min);
    let depth = depth.min(short * 0.42);
    let inner = inset(outer, [depth; 4]);
    let detached = matches!(zone, Zone::Suburb | Zone::Village) || (zone == Zone::Housing && style == 3);
    for k in 0..4usize {
        if sides.at(k) == 0 {
            continue;
        }
        let (s, e, is, ie) = (outer.at(k), outer.at((k + 1) % 4), inner.at(k), inner.at((k + 1) % 4));
        let n = ((e - s).len() / lot).round().max(1.0) as usize;
        for i in 0..n {
            let id = (seed & !63) | (k as u32 * 16 + i as u32);
            let mut r = Rng::new(id);
            if !rng.chance(fill) {
                continue;
            }
            let (mut t0, mut t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            if detached {
                if n > 2 && i + 1 == n {
                    continue;
                }
                let g = (t1 - t0) * if zone == Zone::Housing { 0.09 } else { 0.14 };
                t0 += g + if i == 0 { depth * 0.5 / (e - s).len() } else { 0.0 };
                t1 -= g;
            }
            let mut q = [s.lerp(e, t1), s.lerp(e, t0), is.lerp(ie, t0), is.lerp(ie, t1)];
            if detached {
                let d = (e - s).norm().perp() * depth;
                q = [q[0], q[1], q[1] + d, q[0] + d];
            }
            if (q[1] - q[0]).len() < 4.0 {
                continue;
            }
            let color = if let Some(own) = palette(city) {
                r.pick(own)
            } else if style == 2 || (zone == Zone::Old && r.chance(0.25)) {
                [0.93, 0.88, 0.78]
            } else {
                r.pick(&PASTEL)
            };
            let v = r.range(0.88, 1.04);
            let color = rgb(color[0] * v, color[1] * v, color[2] * v, 0.12);
            let y = q.iter().map(|p| w.height(*p)).fold(f32::MAX, f32::min).max(w.height(q[0].lerp(q[1], 0.5)) - 0.6) + 0.16;
            let floors = match zone {
                Zone::Center => 5 + r.below(5),
                Zone::Old => 2 + r.below(3),
                Zone::Housing => 4 + r.below(if style == 3 { 6 } else { 4 }),
                Zone::Suburb => 1 + r.below(3),
                Zone::Village => 1 + r.below(2),
                _ => 1,
            } as u32;
            let shop_p = match zone {
                Zone::Center => 0.85,
                Zone::Old => 0.6,
                Zone::Housing => 0.45,
                Zone::Village => 0.2,
                _ => 0.0,
            };
            let hall = matches!(zone, Zone::Industry | Zone::Port);
            let office = zone == Zone::Center && r.chance(0.3);
            let usage = if hall {
                Use::Hall
            } else if r.chance(shop_p) {
                r.pick(&SHOPS)
            } else if office {
                Use::Office
            } else {
                Use::Home
            };
            let usage = crate::town::refit(w, id, usage);
            let stone = city == 2 && zone == Zone::Old || city == 5 && r.chance(0.5);
            let (wall, sheet) = if hall {
                (if r.chance(0.5) { tex::BRICK } else { tex::METAL }, tex::METAL)
            } else if office {
                (tex::CONCRETE, tex::FACADE_WORK)
            } else if stone {
                (tex::STONE, tex::FACADE_OLD)
            } else if zone == Zone::Old {
                (tex::PLASTER, tex::FACADE_OLD)
            } else {
                (tex::PLASTER, tex::FACADE)
            };
            let (wall, color) = if id == HOUSE { (tex::GOLD, rgb(0.98 * v, 0.95 * v, 0.88 * v, 0.12)) } else { (wall, color) };
            let roof = if hall || (zone == Zone::Housing && r.chance(0.35)) {
                Roof::Gable
            } else if matches!(zone, Zone::Old | Zone::Suburb | Zone::Village) && !(city == 6 && r.chance(0.6)) {
                if detached { Roof::Hip } else { Roof::Gable }
            } else {
                Roof::Flat
            };
            out.push(Building {
                id,
                q,
                y,
                floors,
                ground: if hall {
                    r.range(7.0, 10.0)
                } else if usage == Use::Home {
                    3.2
                } else {
                    3.9
                },
                floor: 3.05,
                over: if zone == Zone::Housing && style == 1 && r.chance(0.6) {
                    1.0
                } else if zone == Zone::Old && !stone && r.chance(0.5) {
                    0.55
                } else {
                    0.0
                },
                wall,
                sheet,
                color: if hall { rgb(0.72 * v, 0.74 * v, 0.74 * v, 0.2) } else { color },
                trim: match city {
                    5 => rgb(0.42, 0.29, 0.2, 0.15),
                    6 => rgb(0.2, 0.42, 0.66, 0.2),
                    7 => rgb(0.36, 0.46, 0.33, 0.15),
                    _ if r.chance(0.5) => rgb(0.93, 0.91, 0.86, 0.2),
                    _ => shade(color, 0.72),
                },
                tile: tile(city),
                roof,
                usage,
                zone,
            });
        }
    }
    out
}

fn panel(m: &mut Mesh, f: Xf, mat: usize, x: [f32; 2], y: [f32; 2], z: f32, scale: f32, col: [u8; 4]) {
    if x[1] - x[0] < 0.01 || y[1] - y[0] < 0.01 {
        return;
    }
    let uv = |a: f32, b: f32| [a / scale, -b / scale];
    m.quad(
        mat,
        [f.point(v3(x[0], y[0], z)), f.point(v3(x[1], y[0], z)), f.point(v3(x[1], y[1], z)), f.point(v3(x[0], y[1], z))],
        [uv(x[0], y[0]), uv(x[1], y[0]), uv(x[1], y[1]), uv(x[0], y[1])],
        col,
    );
}
fn slab(m: &mut Mesh, f: Xf, mat: usize, lo: V3, hi: V3, col: [u8; 4]) {
    m.boxed(mat, Xf { t: f.point((lo + hi) * 0.5), ..f }, (hi - lo) * 0.5, 2.0, col);
}

/// Ledge seen only from the street: front, top and underside.
fn ledge(m: &mut Mesh, f: Xf, mat: usize, lo: V3, hi: V3, col: [u8; 4]) {
    let p = |x: f32, y: f32, z: f32| f.point(v3(x, y, z));
    let w = (hi.x - lo.x) / 2.0;
    let uv = [[0.0, 0.2], [w, 0.2], [w, 0.0], [0.0, 0.0]];
    m.quad(mat, [p(lo.x, lo.y, hi.z), p(hi.x, lo.y, hi.z), p(hi.x, hi.y, hi.z), p(lo.x, hi.y, hi.z)], uv, col);
    m.quad(mat, [p(lo.x, hi.y, hi.z), p(hi.x, hi.y, hi.z), p(hi.x, hi.y, lo.z), p(lo.x, hi.y, lo.z)], uv, col);
    m.quad(mat, [p(lo.x, lo.y, lo.z), p(hi.x, lo.y, lo.z), p(hi.x, lo.y, hi.z), p(lo.x, lo.y, hi.z)], uv, shade(col, 0.6));
}

/// Recessed opening: reveals, pane and optional sill inside a wall panel at depth z.
fn opening(m: &mut Mesh, f: Xf, x: [f32; 2], y: [f32; 2], z: f32, pane: (usize, [[f32; 2]; 2]), col: [u8; 4], reveal: [u8; 4]) {
    let d = z - 0.17;
    let p = |a: f32, b: f32, c: f32| f.point(v3(a, b, c));
    let (mat, [a, b]) = pane;
    let uv = [[a[0], b[1]], [b[0], b[1]], [b[0], a[1]], [a[0], a[1]]];
    m.quad(mat, [p(x[0], y[0], d), p(x[1], y[0], d), p(x[1], y[1], d), p(x[0], y[1], d)], uv, col);
    let zero = [[0.0; 2]; 4];
    let dark = shade(reveal, 0.8);
    m.quad(tex::FLAT, [p(x[0], y[0], z), p(x[0], y[0], d), p(x[0], y[1], d), p(x[0], y[1], z)], zero, dark);
    m.quad(tex::FLAT, [p(x[1], y[0], d), p(x[1], y[0], z), p(x[1], y[1], z), p(x[1], y[1], d)], zero, dark);
    m.quad(tex::FLAT, [p(x[0], y[0], z), p(x[1], y[0], z), p(x[1], y[0], d), p(x[0], y[0], d)], zero, reveal);
    m.quad(tex::FLAT, [p(x[0], y[1], d), p(x[1], y[1], d), p(x[1], y[1], z), p(x[0], y[1], z)], zero, shade(reveal, 0.55));
}

/// Red, white and blue bands climbing round a post beside the door.
fn barber_pole(m: &mut Mesh, f: Xf, x: f32) {
    let c = v3(x, 1.95, 0.24);
    let (rows, cols, r, h) = (24, 12, 0.075, 0.62);
    let at = |i: i32, j: i32| {
        let a = j as f32 / cols as f32 * TAU + i as f32 * 0.26;
        f.point(c + v3(a.sin() * r, (i as f32 / rows as f32 - 0.5) * h, a.cos() * r))
    };
    for i in 0..rows {
        for j in 0..cols {
            let col = [[176, 44, 38, 210], WHITE, [40, 70, 132, 210], WHITE].at((j / 3) as usize);
            m.quad(tex::FLAT, [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], [[0.0; 2]; 4], col);
        }
    }
    let steel = [190, 192, 196, 220];
    for s in [-1.0, 1.0] {
        let p = f.point(c + UP * (s * h * 0.5));
        let up = UP * (0.05 * s);
        m.tube(tex::FLAT, &[(p - up * 0.4, 0.088), (p + up * 0.4, 0.088), (p + up, 0.05)], 12, steel, true);
        m.tube(tex::FLAT, &[(p, 0.02), (f.point(c + v3(0.0, s * h * 0.5, -0.24)), 0.02)], 6, steel, false);
    }
}
/// Rounded letter box on a foot, with a slot and the hours of collection.
fn letter_box(m: &mut Mesh, f: Xf) {
    let (blue, cream) = ([44, 86, 128, 130], [240, 234, 214, 70]);
    m.tube(tex::METAL, &[(f.t, 0.15), (f.t + UP * 0.05, 0.14), (f.t + UP * 0.07, 0.05), (f.t + UP * 0.62, 0.045)], 14, [58, 62, 68, 120], true);
    m.boxed(tex::FLAT, Xf { t: f.point(v3(0.0, 0.88, 0.0)), ..f }, v3(0.2, 0.27, 0.15), 1.0, blue);
    let arch: Vec<V3> = (0..=10).map(|k| (k as f32 / 10.0 * PI).sin_cos()).map(|(s, c)| v3(-c * 0.2, 1.15 + s * 0.13, 0.0)).collect();
    for w in arch.windows(2) {
        let (a, b) = (w.at(0), w.at(1));
        let q = [v3(a.x, a.y, 0.15), v3(b.x, b.y, 0.15), v3(b.x, b.y, -0.15), v3(a.x, a.y, -0.15)].map(|p| f.point(p));
        m.quad(tex::FLAT, q, [[0.0; 2]; 4], blue);
        for (z, s) in [(0.15, 1.0f32), (-0.15, -1.0)] {
            let [p, q, r] = [v3(0.0, 1.15, z), v3(a.x, a.y, z), v3(b.x, b.y, z)].map(|p| f.point(p));
            m.quad(tex::FLAT, if s > 0.0 { [p, r, q, p] } else { [p, q, r, p] }, [[0.0; 2]; 4], blue);
        }
    }
    for (y, half, z, col) in
        [(1.08, v3(0.14, 0.02, 0.004), 0.153, [22, 24, 28, 40]), (1.115, v3(0.155, 0.012, 0.018), 0.165, blue), (0.86, v3(0.09, 0.06, 0.003), 0.152, cream), (0.7, v3(0.2, 0.012, 0.004), 0.152, cream)]
    {
        m.boxed(tex::FLAT, Xf { t: f.point(v3(0.0, y, z)), ..f }, half, 1.0, col);
    }
}
/// The word over a shop's door.
fn board(u: Use) -> &'static str {
    match u {
        Use::Market => "BAKKAL",
        Use::Cafe => "KIRAATHANE",
        Use::Arms => "AV BAYİİ",
        Use::Garage => "OTO SANAYİ",
        Use::Clothes => "TERZİ",
        Use::Police => "KARAKOL",
        Use::Clinic => "DİSPANSER",
        Use::Barber => "BERBER",
        Use::Grill => "KÖFTE BURGER",
        Use::Sweets => "TATLICI",
        Use::Headman => "MUHTARLIK",
        Use::Phones => "TELEFON",
        Use::Computers => "BİLGİSAYAR",
        Use::Post => "KIRLANGIÇ POSTA",
        Use::Kervan => "KERVANSEPET",
        Use::Mandal => "MANDALLI",
        Use::Rihtim => "RIHTIM İLAN",
        Use::Club => "SPOR KULÜBÜ",
        _ => "",
    }
}
/// Slices of meat on an upright skewer, for the shop front and the counter alike.
pub fn spit(m: &mut Mesh, f: Xf, k: f32) {
    let steel = [190, 192, 196, 220];
    let at = |y: f32, r: f32| (f.point(v3(0.0, y * k, 0.0)), r * k);
    m.tube(tex::FLAT, &[at(-0.5, 0.2), at(-0.47, 0.22), at(-0.45, 0.012), at(0.62, 0.012), at(0.63, 0.0)], 14, steel, true);
    for i in 0..13 {
        let y = -0.4 + i as f32 * 0.07;
        let r = 0.085 + 0.125 * smooth(-0.5, 0.36, y);
        let col = shade([150, 84, 48, 70], 0.86 + 0.05 * (i % 4) as f32);
        m.tube(tex::FLAT, &[at(y, r * 0.93), at(y + 0.03, r), at(y + 0.066, r * 0.95)], 18, col, true);
    }
    for x in [-0.17, 0.0, 0.17] {
        m.boxed(tex::FLAT, Xf { t: f.point(v3(x * k, 0.05 * k, -0.27 * k)), ..f }, v3(0.07, 0.42, 0.02) * k, 1.0, [228, 104, 46, 235]);
    }
}
fn front_detail(m: &mut Mesh, b: &Building, f: Xf) {
    let n = b.bays();
    let w = b.width();
    let bw = w / n as f32;
    let mut r = Rng::new(b.id ^ 0x77);
    let plinth = 0.9;
    let old = b.sheet == tex::FACADE_OLD;
    let (wl, wr, wt, wb) = if old { (0.31, 0.69, 0.16, 0.80) } else { (0.2, 0.8, 0.2, 0.78) };
    let wall = |m: &mut Mesh, x: [f32; 2], y: [f32; 2], z: f32| panel(m, f, b.wall, x, y, z, 3.0, b.color);
    let sign = [rgb(0.55, 0.12, 0.1, 0.4), rgb(0.1, 0.24, 0.4, 0.4), rgb(0.12, 0.34, 0.24, 0.4), rgb(0.75, 0.6, 0.2, 0.4), rgb(0.16, 0.16, 0.17, 0.5)];
    let lift = b.y - plinth;
    panel(m, Xf { t: v3(f.t.x, lift, f.t.z), ..f }, tex::STONE, [0.0, w], [-1.2, plinth], 0.04, 3.0, rgb(0.62, 0.6, 0.57, 0.1));
    let door_bay = n / 2;
    for i in 0..n {
        let (x0, x1) = (i as f32 * bw, (i + 1) as f32 * bw);
        let g = b.ground;
        if i == door_bay {
            let c = (x0 + x1) * 0.5;
            let dw = if b.usage.is_shop() { 0.75 } else { 0.62 };
            wall(m, [x0, c - dw], [0.0, g], 0.0);
            wall(m, [c + dw, x1], [0.0, g], 0.0);
            wall(m, [c - dw, c + dw], [2.35, g], 0.0);
            let col =
                if b.usage.is_shop() { rgb(0.42, 0.44, 0.45, 0.4) } else { r.pick(&[rgb(0.36, 0.2, 0.12, 0.4), rgb(0.16, 0.26, 0.24, 0.4), rgb(0.3, 0.3, 0.32, 0.5), rgb(0.42, 0.13, 0.1, 0.4)]) };
            opening(m, f, [c - dw, c + dw], [0.0, 2.35], 0.0, (tex::WOOD, [[0.0, 0.0], [0.33, 1.0]]), col, b.trim);
            slab(m, f, tex::CONCRETE, v3(c - dw - 0.25, -0.5, -0.1), v3(c + dw + 0.25, 0.0, 0.42), rgb(0.72, 0.7, 0.66, 0.1));
            slab(m, f, tex::FLAT, v3(c - dw - 0.3, 2.5, 0.0), v3(c + dw + 0.3, 2.62, 0.75), b.trim);
            slab(m, f, tex::FLAT, v3(c + dw - 0.16, 1.0, -0.16), v3(c + dw - 0.12, 1.25, -0.1), rgb(0.8, 0.7, 0.45, 0.9));
        } else if b.usage.is_shop() {
            let (a, c) = (x0 + 0.16, x1 - 0.16);
            wall(m, [x0, a], [0.0, g], 0.0);
            wall(m, [c, x1], [0.0, g], 0.0);
            wall(m, [a, c], [3.05, g], 0.0);
            wall(m, [a, c], [0.0, 0.42], 0.0);
            opening(m, f, [a, c], [0.42, 3.05], 0.0, (tex::SHOP, [[i as f32 * 0.31, 0.22], [i as f32 * 0.31 + 0.5, 0.85]]), WHITE, rgb(0.2, 0.2, 0.21, 0.5));
        } else {
            let (a, c, y0, y1) = (x0 + bw * wl, x0 + bw * wr, 1.05, 2.5);
            wall(m, [x0, a], [0.0, g], 0.0);
            wall(m, [c, x1], [0.0, g], 0.0);
            wall(m, [a, c], [0.0, y0], 0.0);
            wall(m, [a, c], [y1, g], 0.0);
            let (tu, tv) = ((i % 2) as f32 * 0.5, r.below(2) as f32 * 0.5);
            opening(m, f, [a, c], [y0, y1], 0.0, (b.sheet, [[tu + wl * 0.5, tv + wt * 0.5], [tu + wr * 0.5, tv + wb * 0.5]]), shade(WHITE, 0.6), b.trim);
            if b.zone != Zone::Center {
                panel(m, f, tex::RAIL, [a, c], [y0, y1], 0.05, 1.2, rgb(0.16, 0.16, 0.17, 0.5));
            }
        }
    }
    if b.usage.is_shop() {
        let col = r.pick(&sign);
        let col = crate::stall::livery(b.usage).unwrap_or(col);
        if b.usage == Use::Barber {
            barber_pole(m, f, b.door() + 0.95);
        }
        if matches!(b.usage, Use::Police | Use::Headman) {
            crate::flag::over_door(m, Xf { t: f.point(v3(b.door(), 2.72, 0.1)), ..f });
        }
        if b.usage == Use::Post {
            letter_box(m, Xf { t: f.point(v3(b.door() + 1.15, 0.0, 0.32)), ..f });
        }
        if b.usage == Use::Grill {
            spit(m, Xf { t: f.point(v3(b.door() + 1.15, 2.05, 0.3)), ..f }, 0.62);
        }
        slab(m, f, tex::FLAT, v3(0.3, 3.1, 0.0), v3(w - 0.3, 3.62, 0.12), col);
        let ink = if col[0] > 160 { [40, 34, 26, 40] } else { crate::wear::CHALK };
        let name = crate::wear::sign(board(b.usage), 0.27, ink);
        let wide = name.verts.iter().map(|v| v.pos[0]).fold(0.0, f32::max);
        let k = ((w * 0.5 - 0.55) / wide.max(0.1)).min(1.0);
        m.append(&name, Xf { t: f.point(v3(w * 0.5, 3.36 - 0.135 * k, 0.126)), ..f }.scaled(v3(k, k, 1.0)), None);
        if r.chance(0.65) {
            let awn = r.pick(&sign);
            let awn = crate::stall::livery(b.usage).unwrap_or(awn);
            let p = |x: f32, y: f32, z: f32| f.point(v3(x, y, z));
            let (a, c) = (0.3, w - 0.3);
            m.quad(tex::FABRIC, [p(a, 2.62, 1.35), p(c, 2.62, 1.35), p(c, 3.12, 0.05), p(a, 3.12, 0.05)], [[0.0, 1.0], [w, 1.0], [w, 0.0], [0.0, 0.0]], awn);
            m.quad(tex::FABRIC, [p(c, 2.6, 1.35), p(a, 2.6, 1.35), p(a, 3.1, 0.05), p(c, 3.1, 0.05)], [[0.0, 1.0], [w, 1.0], [w, 0.0], [0.0, 0.0]], shade(awn, 0.6));
            for v in m.verts.iter_mut().rev().take(4) {
                v.nrm = pack_n(-UP, 0.8);
            }
            panel(m, f, tex::FABRIC, [a, c], [2.42, 2.62], 1.35, 1.0, awn);
        }
    }
    let z = b.over;
    if b.over > 0.0 && b.floors > 1 {
        let (g, t) = (b.ground, b.ground + (b.floors - 1) as f32 * b.floor);
        let p = |x: f32, y: f32, z: f32| f.point(v3(x, y, z));
        m.quad(tex::PLASTER, [p(0.0, g, 0.0), p(w, g, 0.0), p(w, g, z), p(0.0, g, z)], [[0.0; 2]; 4], shade(b.color, 0.6));
        let side = [[0.0, 0.0], [z / 3.0, 0.0], [z / 3.0, (g - t) / 3.0], [0.0, (g - t) / 3.0]];
        m.quad(b.wall, [p(0.0, g, 0.0), p(0.0, g, z), p(0.0, t, z), p(0.0, t, 0.0)], side, b.color);
        m.quad(b.wall, [p(w, g, z), p(w, g, 0.0), p(w, t, 0.0), p(w, t, z)], side, b.color);
    }
    let balcony_bay = r.below(n as usize) as u32;
    let every = r.chance(0.4);
    let solid = r.chance(0.4);
    let shutters = old || r.chance(0.35);
    let shutter = r.pick(&[rgb(0.2, 0.36, 0.3, 0.2), rgb(0.35, 0.22, 0.14, 0.2), rgb(0.28, 0.38, 0.46, 0.2), rgb(0.85, 0.83, 0.78, 0.2)]);
    if b.floors > 1 && b.sheet != tex::FACADE_WORK {
        let (lo, hi) = (b.ground, b.ground + (b.floors - 1) as f32 * b.floor);
        for i in 0..=n {
            let x = i as f32 * bw;
            wall(m, [(x - bw * (1.0 - wr)).max(0.0), (x + bw * wl).min(w)], [lo, hi], z);
        }
    }
    for fl in 1..b.floors {
        let y = b.ground + (fl - 1) as f32 * b.floor;
        if b.sheet == tex::FACADE_WORK {
            panel(m, f, b.sheet, [0.0, w], [y, y + b.floor], z, b.floor * 2.0, b.color);
            ledge(m, f, tex::FLAT, v3(0.0, y - 0.08, z), v3(w, y + 0.1, z + 0.12), b.trim);
            continue;
        }
        for i in 0..n {
            let (x0, x1) = (i as f32 * bw, (i + 1) as f32 * bw);
            let bal = b.zone != Zone::Center && b.usage != Use::School && (i == balcony_bay || (every && i % 2 == balcony_bay % 2)) && !(old && fl > 1);
            let (a, c) = (x0 + bw * wl, x0 + bw * wr);
            let y0 = if bal { y + 0.06 } else { y + b.floor * (1.0 - wb) };
            let y1 = y + b.floor * (1.0 - wt);
            wall(m, [a, c], [y, y0], z);
            wall(m, [a, c], [y1, y + b.floor], z);
            let (tu, tv) = (r.below(2) as f32 * 0.5, r.below(2) as f32 * 0.5);
            opening(m, f, [a, c], [y0, y1], z, (b.sheet, [[tu + wl * 0.5, tv + wt * 0.5], [tu + wr * 0.5, tv + wb * 0.5]]), WHITE, b.trim);
            if !bal {
                ledge(m, f, tex::FLAT, v3(a - 0.08, y0 - 0.09, z), v3(c + 0.08, y0, z + 0.12), b.trim);
                if shutters {
                    let sw = (c - a) * 0.5;
                    panel(m, f, tex::METAL, [a - sw, a - 0.02], [y0, y1], z + 0.05, 1.6, shutter);
                    panel(m, f, tex::METAL, [c + 0.02, c + sw], [y0, y1], z + 0.05, 1.6, shutter);
                } else if r.chance(0.13) {
                    ledge(m, f, tex::METAL, v3(a, y0 - 0.85, z), v3(a + 0.8, y0 - 0.3, z + 0.3), rgb(0.88, 0.88, 0.86, 0.3));
                }
            } else {
                let bz = z + 1.15;
                let (l, rr) = (x0 + 0.1, x1 - 0.1);
                ledge(m, f, tex::CONCRETE, v3(l, y - 0.1, z), v3(rr, y + 0.05, bz), rgb(0.8, 0.78, 0.74, 0.1));
                if solid {
                    slab(m, f, tex::PLASTER, v3(l, y + 0.05, bz - 0.08), v3(rr, y + 0.95, bz), b.trim);
                } else {
                    panel(m, f, tex::RAIL, [l, rr], [y + 0.05, y + 1.0], bz - 0.03, 0.95, rgb(0.2, 0.2, 0.21, 0.5));
                    ledge(m, f, tex::FLAT, v3(l, y + 0.98, bz - 0.06), v3(rr, y + 1.03, bz), rgb(0.2, 0.2, 0.21, 0.5));
                }
                let side = |x: f32| Xf { x: f.z, y: UP, z: -f.x, t: f.point(v3(x, 0.0, z)) };
                panel(m, side(l), tex::RAIL, [0.0, 1.1], [y - 0.0 + 0.05, y + 1.0], 0.0, 0.95, rgb(0.2, 0.2, 0.21, 0.5));
                panel(m, side(rr), tex::RAIL, [0.0, 1.1], [y + 0.05, y + 1.0], 0.0, 0.95, rgb(0.2, 0.2, 0.21, 0.5));
                if r.chance(0.3) {
                    for k in 0..4 {
                        let x = l + 0.3 + k as f32 * 0.55;
                        let col = r.pick(&[rgb(0.85, 0.85, 0.88, 0.0), rgb(0.35, 0.45, 0.62, 0.0), rgb(0.7, 0.3, 0.3, 0.0), rgb(0.82, 0.74, 0.5, 0.0)]);
                        panel(m, f, tex::FABRIC, [x, x + 0.42], [y + 1.1, y + 1.75], bz - 0.2, 1.0, col);
                    }
                }
            }
        }
    }
    let t = b.top() - b.y;
    slab(m, f, tex::FLAT, v3(-0.1, t - 0.12, z - 0.2), v3(w + 0.1, t + 0.14, z + 0.28), b.trim);
}

pub fn emit(m: &mut Mesh, b: &Building, detail: u32) {
    if b.usage == Use::Mosque {
        return mosque(m, b, detail);
    }
    let f = b.frame();
    let (w, t) = (b.width(), b.top() - b.y);
    let q = b.q.map(|p| p.at(b.y));
    let sheet_wall = |m: &mut Mesh, a: V3, c: V3| {
        let l = (c - a).len();
        let bays = (l / 3.1).round().max(1.0) * 0.5;
        let rows = b.floors as f32 * 0.5;
        m.quad(b.sheet, [a, c, c + UP * t, a + UP * t], [[0.0, rows], [bays, rows], [bays, 0.0], [0.0, 0.0]], b.color);
        if detail < 2 {
            m.wall(tex::STONE, a - UP * 1.5, c - UP * 1.5, 1.52, 3.0, rgb(0.62, 0.6, 0.57, 0.1));
        }
    };
    if b.usage == Use::Hall {
        for (a, c) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[3]), (q[3], q[0])] {
            m.wall(b.wall, a - UP * 1.2, c - UP * 1.2, t + 1.2, 4.0, b.color);
        }
        if detail == 0 {
            for k in 0..(w / 7.0) as i32 {
                let x = 2.0 + k as f32 * 7.0;
                opening(m, f, [x, x + 3.8], [0.0, 4.2], 0.02, (tex::METAL, [[0.0, 0.0], [1.0, 1.4]]), rgb(0.36, 0.45, 0.52, 0.3), b.trim);
                panel(m, f, tex::FACADE_WORK, [x, x + 3.8], [t - 1.9, t - 0.7], 0.03, 6.0, b.color);
            }
            let half = 2.6f32.min(w * 0.42);
            let (mid, y) = (b.door(), 4.36);
            let p = |x: f32, y: f32, z: f32| f.point(v3(mid + x, y, z));
            let (sheet, uv) = crate::cargo::strip(crate::cargo::owner(b.id));
            slab(m, f, tex::FLAT, v3(mid - half - 0.08, y - 0.08, 0.0), v3(mid + half + 0.08, y + half * 0.5 + 0.08, 0.14), rgb(0.2, 0.2, 0.21, 0.4));
            m.quad(sheet, [p(-half, y, 0.16), p(half, y, 0.16), p(half, y + half * 0.5, 0.16), p(-half, y + half * 0.5, 0.16)], uv, WHITE);
        }
    } else {
        if detail == 0 {
            front_detail(m, b, f);
        } else {
            let o = if b.over > 0.0 { f.z * b.over } else { V3::default() };
            sheet_wall(m, q[0] + o, q[1] + o);
        }
        sheet_wall(m, q[2], q[3]);
        for (a, c) in [(q[1], q[2]), (q[3], q[0])] {
            m.wall(b.wall, a - UP * 1.2, c - UP * 1.2, t + 1.2, 3.0, b.color);
        }
    }
    let over = f.z * b.over;
    let r = [q[0] + over, q[1] + over, q[2], q[3]].map(|p| p + UP * t);
    let tile = b.tile;
    let mid = |a: V3, c: V3| (a + c) * 0.5;
    let rise = (b.depth() * 0.24).clamp(1.2, 3.4);
    match b.roof {
        Roof::Flat => {
            m.poly(tex::CONCRETE, &r, 4.0, rgb(0.72, 0.7, 0.66, 0.08));
            if detail == 0 {
                for (a, c) in [(r[0], r[1]), (r[1], r[2]), (r[2], r[3]), (r[3], r[0])] {
                    m.wall(b.wall, a, c, 0.9, 3.0, b.color);
                    m.wall(b.wall, c, a, 0.9, 3.0, shade(b.color, 0.8));
                }
            }
            if detail == 0 {
                rooftop(m, b, f, t);
            }
        }
        Roof::Gable => {
            let mat = if b.usage == Use::Hall { tex::METAL } else { tex::ROOF };
            let (g0, g1) = (mid(r[0], r[3]) + UP * rise, mid(r[1], r[2]) + UP * rise);
            let eave = |p: V3, ridge: V3| p + (p - ridge) * 0.09;
            let sl = (r[0] - g0).len() / 3.0;
            let ln = w / 3.0;
            let uv = [[0.0, sl], [ln, sl], [ln, 0.0], [0.0, 0.0]];
            m.quad(mat, [eave(r[0], g0), eave(r[1], g1), g1, g0], uv, tile);
            m.quad(mat, [eave(r[2], g1), eave(r[3], g0), g0, g1], uv, tile);
            for tri in [[r[1], r[2], g1], [r[3], r[0], g0]] {
                let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]).norm();
                let i = tri.map(|p| m.vert(p, n, [p.x * 0.3, p.y * 0.3], b.color, 1.0));
                m.tri(b.wall, i);
            }
            if detail == 0 && b.usage != Use::Hall {
                chimney(m, b, g0.lerp(g1, 0.2 + unit(b.id) * 0.5));
            }
        }
        Roof::Hip => {
            let k = (b.depth() * 0.5 / w).min(0.5);
            let (c0, c1) = (mid(r[0], r[3]), mid(r[1], r[2]));
            let (g0, g1) = (c0.lerp(c1, k) + UP * rise, c1.lerp(c0, k) + UP * rise);
            let c = mid(c0, c1);
            let e = r.map(|p| p + (p - c).norm() * 0.6 - UP * 0.12);
            let (ln, sl) = (w / 3.0, b.depth() * 0.2);
            let uv = [[0.0, sl], [ln, sl], [ln * 0.7, 0.0], [ln * 0.3, 0.0]];
            m.quad(tex::ROOF, [e[0], e[1], g1, g0], uv, tile);
            m.quad(tex::ROOF, [e[2], e[3], g0, g1], uv, tile);
            for (a, d, g) in [(e[1], e[2], g1), (e[3], e[0], g0)] {
                let n = (d - a).cross(g - a).norm();
                let i = [m.vert(a, n, [0.0, sl], tile, 1.0), m.vert(d, n, [b.depth() / 3.0, sl], tile, 1.0), m.vert(g, n, [b.depth() / 6.0, 0.0], tile, 1.0)];
                m.tri(tex::ROOF, i);
            }
            if detail == 0 {
                m.poly(tex::WOOD, &[e[3], e[2], e[1], e[0]], 2.0, rgb(0.5, 0.4, 0.32, 0.1));
                chimney(m, b, g0);
            }
        }
    }
}

fn chimney(m: &mut Mesh, b: &Building, p: V3) {
    m.boxed(tex::BRICK, Xf { t: p, ..b.frame() }, v3(0.35, 0.9, 0.35), 2.0, WHITE);
    m.boxed(tex::CONCRETE, Xf { t: p + UP * 0.95, ..b.frame() }, v3(0.42, 0.06, 0.42), 2.0, WHITE);
}

fn rooftop(m: &mut Mesh, b: &Building, f: Xf, t: f32) {
    let mut r = Rng::new(b.id ^ 0x3131);
    let (w, d) = (b.width(), b.depth());
    slab(m, f, b.wall, v3(w * 0.5 - 1.6, t, -d * 0.5 - 1.8), v3(w * 0.5 + 1.6, t + 2.3, -d * 0.5 + 1.2), b.color);
    slab(m, f, tex::CONCRETE, v3(w * 0.5 - 1.8, t + 2.3, -d * 0.5 - 2.0), v3(w * 0.5 + 1.8, t + 2.45, -d * 0.5 + 1.4), WHITE);
    for _ in 0..r.below(4) {
        let (x, z) = (r.range(1.2, w - 2.2), -r.range(1.5, d - 2.0));
        match r.below(3) {
            0 => {
                let c = f.point(v3(x, t + 0.6, z));
                m.tube(tex::METAL, &[(c, 0.55), (c + UP * 1.3, 0.55)], 8, rgb(0.8, 0.82, 0.84, 0.4), true);
                m.quad(
                    tex::GLASS,
                    [f.point(v3(x - 1.0, t + 0.1, z + 1.6)), f.point(v3(x + 1.0, t + 0.1, z + 1.6)), f.point(v3(x + 1.0, t + 0.9, z + 0.6)), f.point(v3(x - 1.0, t + 0.9, z + 0.6))],
                    [[0.0; 2]; 4],
                    WHITE,
                );
            }
            1 => {
                let c = f.point(v3(x, t, z));
                m.tube(tex::FLAT, &[(c, 0.03), (c + UP * 2.4, 0.02)], 4, rgb(0.5, 0.5, 0.5, 0.6), false);
                for k in 0..4 {
                    slab(m, f, tex::FLAT, v3(x - 0.5, t + 1.7 + k as f32 * 0.17, z), v3(x + 0.5, t + 1.72 + k as f32 * 0.17, z + 0.02), rgb(0.6, 0.6, 0.6, 0.6));
                }
            }
            _ => {
                slab(m, f, tex::METAL, v3(x, t, z), v3(x + 1.1, t + 0.9, z + 0.7), rgb(0.8, 0.8, 0.78, 0.3));
            }
        }
    }
}

fn dome(m: &mut Mesh, c: V3, r: f32, col: [u8; 4], sides: u32) {
    let rings: Vec<(V3, f32)> = (0..=6).map(|k| k as f32 / 6.0 * PI * 0.5).map(|a| (c + UP * (a.sin() * r), (a.cos() * r).max(0.02))).collect();
    m.tube(tex::METAL, &rings, sides, col, false);
}

fn mosque(m: &mut Mesh, b: &Building, detail: u32) {
    let f = b.frame();
    let (w, d) = (b.width(), b.depth());
    let q = b.q.map(|p| p.at(b.y - 1.0));
    let lead = rgb(0.52, 0.58, 0.6, 0.45);
    for (a, c) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[3]), (q[3], q[0])] {
        m.wall(tex::STONE, a, c, 9.0, 3.0, b.color);
    }
    let top = b.q.map(|p| p.at(b.y + 8.0));
    m.poly(tex::CONCRETE, &top, 3.0, lead);
    let c = f.point(v3(w * 0.5, 8.0, -d * 0.5));
    let r = w.min(d) * 0.36;
    let sides = if detail == 0 { 24 } else { 10 };
    m.tube(tex::STONE, &[(c, r * 1.04), (c + UP * 2.2, r * 1.04)], sides, b.color, true);
    dome(m, c + UP * 2.2, r, lead, sides);
    m.tube(tex::FLAT, &[(c + UP * (2.2 + r), 0.12), (c + UP * (4.6 + r), 0.03)], 5, rgb(0.85, 0.7, 0.3, 0.9), false);
    for (x, z) in [(0.16, 0.16), (0.84, 0.16), (0.16, 0.84), (0.84, 0.84)] {
        dome(m, f.point(v3(w * x, 8.0, -d * z)), r * 0.34, lead, sides / 2);
    }
    for x in [0.0, w] {
        let p = f.point(v3(x, -1.0, 0.0));
        let s = sides / 2;
        m.tube(
            tex::STONE,
            &[(p, 1.3), (p + UP * 9.0, 1.2), (p + UP * 10.0, 0.85), (p + UP * 21.0, 0.8), (p + UP * 21.6, 1.35), (p + UP * 22.5, 1.35), (p + UP * 22.5, 0.7), (p + UP * 27.0, 0.66)],
            s,
            b.color,
            false,
        );
        m.tube(tex::METAL, &[(p + UP * 27.0, 0.8), (p + UP * 33.0, 0.02)], s, lead, false);
    }
    if detail == 0 {
        for i in 0..5 {
            let x = w * (0.14 + 0.18 * i as f32);
            if i == 2 {
                opening(m, f, [x - 1.0, x + 1.0], [0.0, 3.4], 0.02, (tex::WOOD, [[0.0, 0.0], [0.5, 1.0]]), rgb(0.42, 0.26, 0.16, 0.4), b.trim);
            } else {
                opening(m, f, [x - 0.6, x + 0.6], [1.6, 4.6], 0.02, (tex::GLASS, [[0.0; 2]; 2]), rgb(0.5, 0.7, 0.75, 0.9), b.trim);
            }
        }
    }
}
