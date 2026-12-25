//! Hair and beard of the player: grown from roots on the head, cut to length and combed.
use crate::ffi::{self, SkinVertex, Vertex};
use crate::math::*;
use crate::people::Reader;
use crate::render::SkinGpu;
use std::collections::HashMap;
use std::rc::Rc;

/// Centimetres a day; quicker than life so that a week makes a difference.
const HAIR_RATE: f32 = 0.55;
const BEARD_RATE: f32 = 0.16;
const HAIR_MAX: [f32; 3] = [26.0, 24.0, 26.0];
const BEARD_MAX: [f32; 4] = [3.0, 9.0, 4.5, 3.0];
const HAIR: u8 = 4;
/// A finger bone no hair hangs from; its place in the hair's own pose carries the swing.
const SWAY: u8 = 45;
/// Bones of the hands, which no hair hangs on, carry the loose ends of long hair: side, front or back, and every other lock.
const STRAND: u8 = 46;
pub const STRANDS: usize = 8;
const SKULL: usize = 4;
const CHEST: u8 = 2;
/// From this length at the sides or the back, hair hangs in locks.
const LONG: f32 = 4.5;
/// Steps from skin to hair; the first uses the slot of a hat nobody wears here.
const STUBBLE: [u8; 3] = [11, 14, 15];

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Comb {
    Forward,
    #[default]
    Side,
    Back,
    Up,
    Loose,
    /// Swept over from a side parting, with body.
    Swept,
}
impl Comb {
    const ALL: [Self; 5] = [Self::Forward, Self::Side, Self::Back, Self::Up, Self::Loose];
}

/// Lengths in centimetres. Hair: top, sides, back. Beard: moustache, chin, cheeks, neck.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Groom {
    pub hair: [f32; 3],
    pub beard: [f32; 4],
    pub comb: Comb,
    pub dye: usize,
}
impl Default for Groom {
    fn default() -> Self {
        Self { hair: [3.8, 1.1, 1.2], beard: [0.048, 0.048, 0.03, 0.008], comb: Comb::Side, dye: 0 }
    }
}

/// Defne's: long waves down to the breast.
pub const WAVES: Groom = Groom { hair: [48.0, 50.0, 50.0], beard: [0.0; 4], comb: Comb::Swept, dye: 0 };

pub struct Cut {
    pub name: [&'static str; 2],
    pub price: i64,
    hair: [f32; 3],
    comb: Comb,
}
const fn cut(tr: &'static str, en: &'static str, price: i64, hair: [f32; 3], comb: Comb) -> Cut {
    Cut { name: [tr, en], price, hair, comb }
}
pub const CUTS: [Cut; 10] = [
    cut("Ustura", "Clean shave", 90, [0.0, 0.0, 0.0], Comb::Up),
    cut("Üç numara", "Buzz cut", 80, [0.6, 0.45, 0.45], Comb::Up),
    cut("Asker tıraşı", "Crew cut", 110, [1.6, 0.4, 0.3], Comb::Up),
    cut("Klasik", "Classic", 140, [3.0, 1.3, 1.3], Comb::Side),
    cut("Yanlar sıfır", "High fade", 180, [4.5, 0.15, 0.15], Comb::Side),
    cut("Geriye taralı", "Slicked back", 190, [7.0, 1.6, 2.2], Comb::Back),
    cut("Kısa perçem", "Short fringe", 160, [3.2, 0.7, 0.7], Comb::Forward),
    cut("Dik model", "Brushed up", 170, [3.6, 0.8, 0.8], Comb::Up),
    cut("Ense boyu", "Collar length", 210, [11.0, 8.0, 10.0], Comb::Loose),
    cut("Omuz boyu", "Shoulder length", 260, [21.0, 18.0, 21.0], Comb::Loose),
];

pub struct Trim {
    pub name: [&'static str; 2],
    pub price: i64,
    beard: [f32; 4],
}
const fn trim(tr: &'static str, en: &'static str, price: i64, beard: [f32; 4]) -> Trim {
    Trim { name: [tr, en], price, beard }
}
pub const TRIMS: [Trim; 8] = [
    trim("Sinekkaydı tıraş", "Hot towel shave", 60, [0.0; 4]),
    trim("Kirli sakal", "Stubble", 50, [0.22, 0.22, 0.18, 0.05]),
    trim("Bıyık", "Moustache", 70, [1.3, 0.0, 0.0, 0.0]),
    trim("Keçi sakal", "Goatee", 80, [0.8, 1.6, 0.0, 0.0]),
    trim("Çene hattı", "Jaw line", 85, [0.25, 0.7, 0.45, 0.0]),
    trim("Kısa sakal", "Short beard", 90, [0.8, 1.0, 0.8, 0.0]),
    trim("Dolgun sakal", "Full beard", 110, [1.3, 2.6, 1.7, 0.3]),
    trim("Uzun sakal", "Long beard", 130, [1.8, 6.5, 2.8, 1.0]),
];

pub struct Dye {
    pub name: [&'static str; 2],
    pub price: i64,
    pub color: u32,
}
const fn dye(tr: &'static str, en: &'static str, price: i64, color: u32) -> Dye {
    Dye { name: [tr, en], price, color }
}
/// The first is Selim's own colour.
pub const DYES: [Dye; 9] = [
    dye("Kendi rengi", "Natural", 60, 0x2a_221d),
    dye("Koyu kahve", "Dark brown", 150, 0x3a_291d),
    dye("Kestane", "Chestnut", 150, 0x5c_3a24),
    dye("Kumral", "Light brown", 170, 0x85_6440),
    dye("Sarı", "Blond", 220, 0xa4_8c62),
    dye("Kızıl", "Auburn", 200, 0x7a_3018),
    dye("Kül", "Ash grey", 240, 0x86_8683),
    dye("Platin", "Platinum", 280, 0xd6_cfc0),
    dye("Lacivert", "Midnight blue", 240, 0x1e_2f52),
];

impl Groom {
    pub fn grow(&mut self, days: f32) {
        for (v, max) in self.hair.iter_mut().zip(HAIR_MAX) {
            *v = (*v + HAIR_RATE * days).min(max.max(*v));
        }
        for (v, max) in self.beard.iter_mut().zip(BEARD_MAX) {
            *v = (*v + BEARD_RATE * days).min(max.max(*v));
        }
    }
    /// The haircut `k`, and whether hair must be added to reach it.
    pub fn cut(self, k: usize) -> (Self, bool) {
        let Some(c) = CUTS.get(k) else { return (self, false) };
        let short = self.hair.iter().zip(&c.hair).any(|(have, want)| *have + 0.6 < *want);
        (Self { hair: c.hair, comb: c.comb, ..self }, short)
    }
    /// The beard `k`; nothing can be trimmed longer than it has grown.
    pub fn trim(self, k: usize) -> (Self, bool) {
        let Some(t) = TRIMS.get(k) else { return (self, false) };
        let short = self.beard.iter().zip(&t.beard).any(|(have, want)| *have * 1.15 + 0.12 < *want);
        let mut beard = self.beard;
        for (v, want) in beard.iter_mut().zip(t.beard) {
            *v = v.min(want);
        }
        (Self { beard, ..self }, short)
    }
    /// Under a helmet or a cap everything on top lies flat.
    pub fn pressed(self) -> Self {
        let mut hair = self.hair;
        for (v, max) in hair.iter_mut().zip([0.25, 0.25, 26.0]) {
            *v = v.min(max);
        }
        Self { hair, ..self }
    }
    pub fn color(self) -> u32 {
        DYES.get(self.dye).map_or(0, |d| d.color)
    }
    /// Far enough apart for the difference to show.
    pub fn differs(&self, o: &Self) -> bool {
        let far = |a: f32, b: f32| (a - b).abs() > 0.04 + 0.05 * a.min(b);
        self.comb != o.comb || self.hair.iter().zip(&o.hair).chain(self.beard.iter().zip(&o.beard)).any(|(a, b)| far(*a, *b))
    }
    pub fn save(&self) -> Vec<f32> {
        let comb = Comb::ALL.iter().position(|c| *c == self.comb).unwrap_or(0);
        self.hair.iter().chain(&self.beard).copied().chain([comb as f32, self.dye as f32]).collect()
    }
    pub fn read(v: &[f32]) -> Option<Self> {
        let (hair, rest) = v.split_first_chunk::<3>()?;
        let (beard, rest) = rest.split_first_chunk::<4>()?;
        let sane = |v: f32| if v.is_finite() { v.clamp(0.0, 30.0) } else { 0.0 };
        Some(Self { hair: hair.map(sane), beard: beard.map(sane), comb: Comb::ALL.get(rest.at(0) as usize).copied().unwrap_or_default(), dye: (rest.at(1) as usize).min(DYES.len() - 1) })
    }
}

#[derive(Clone, Copy, Default)]
struct Root {
    pos: V3,
    nrm: V3,
    /// Distance inside the hairline, negative outside it.
    field: f32,
    bones: [u8; 4],
    weights: [u8; 4],
}
#[derive(Default)]
pub struct Scalp {
    eye: V3,
    mouth: V3,
    crown: f32,
    /// How far the ears stand out sideways.
    ears: f32,
    roots: Vec<Root>,
    faces: Vec<[u16; 3]>,
    /// Thinned roots that keep hair out of the head, sorted into cubes.
    skull: HashMap<[i32; 3], Vec<Root>>,
    /// Points of the dressed trunk, for hair long enough to lie on it.
    torso: Vec<V3>,
}
#[derive(Clone, Copy, Default)]
struct Tip {
    pos: V3,
    /// 0 skin, 1 to 3 stubble, 4 hair.
    cover: u8,
    /// How far the surface is hair rather than skin.
    thick: f32,
    shade: f32,
}

impl Scalp {
    pub fn bald(&self) -> bool {
        self.roots.is_empty()
    }
    pub fn read(r: &mut Reader) -> Self {
        let (eye, mouth, crown) = (r.v3(), r.v3(), r.f32());
        let (nv, ni) = (r.u32().min(40_000), r.u32().min(400_000));
        let roots: Vec<Root> = (0..nv).map(|_| Root { pos: r.v3(), nrm: r.v3().norm(), field: r.f32(), bones: r.bytes(), weights: r.bytes() }).collect();
        let faces = (0..ni / 3).map(|_| std::array::from_fn(|_| u16::from_le_bytes(r.bytes()))).collect();
        let mut skull: HashMap<[i32; 3], Vec<Root>> = HashMap::new();
        for r in roots.iter().step_by(9) {
            skull.entry(cube(r.pos)).or_default().push(*r);
        }
        let ears = roots.iter().map(|r| r.pos.x.abs()).filter(|x| *x < 0.11).fold(0.0, f32::max);
        Self { eye, mouth, crown, ears, roots, faces, skull, torso: Vec::new() }
    }

    /// Lets hair lie on a body as well as on the head.
    pub fn drape(&mut self, body: impl Iterator<Item = (V3, V3)>) {
        let reach = self.eye.y - 0.7..self.mouth.y - 0.05;
        self.torso.clear();
        for (pos, nrm) in body {
            if pos.x.abs() < 0.24 && reach.contains(&pos.y) {
                self.torso.push(pos);
            }
            // The bare forehead keeps hair off as well.
            if pos.y > self.eye.y + 0.02 && pos.z < self.eye.z + 0.06 {
                self.skull.entry(cube(pos)).or_default().push(Root { pos, nrm, field: -1.0, ..Root::default() });
            }
        }
        // Her hairline sits lower than the one the head was modelled with.
        for r in self.roots.iter_mut().filter(|r| r.pos.y > self.eye.y + 0.035) {
            r.field += 0.011;
        }
    }
    /// How far the clothes reach at a height and width, on the breast (-1) or the back (1).
    fn dressed(&self, x: f32, y: f32, side: f32) -> Option<f32> {
        self.torso.iter().filter(|p| (p.x - x).abs() < 0.03 && (p.y - y).abs() < 0.028).map(|p| p.z * side).max_by(f32::total_cmp).map(|z| z * side)
    }

    /// Shares of moustache, chin, cheeks and neck at a point of the face, and how far inside the beard it lies.
    fn zones(&self, p: V3) -> ([f32; 4], f32) {
        let (x, y) = (p.x.abs(), p.y - self.mouth.y);
        let brow = self.eye.y - self.mouth.y;
        let line = lerp(lerp(0.0165, 0.008, smooth(0.026, 0.042, x)), brow + 0.012, smooth(0.044, 0.074, x));
        let lips = ((x / 0.027).powi(2) + ((y + 0.0005) / 0.0112).powi(2)).sqrt();
        let lip = if p.z < self.mouth.z + 0.022 { (lips - 1.0) * 0.012 } else { 1.0 };
        let ear = if x > 0.06 { (self.eye.z + 0.086 - p.z).min(0.078 - x) } else { 1.0 };
        let inside = (line - y).min(lip).min(ear).min(y + 0.07);
        let neck = smooth(-0.045, -0.062, y + (p.z - self.mouth.z) * 0.16);
        let front = 1.0 - smooth(0.026, 0.036, x + (y + 0.02).max(0.0) * 0.1);
        let upper = front * smooth(-0.012, -0.002, y);
        let chin = front * (1.0 - smooth(-0.012, -0.002, y)) * (1.0 - neck);
        ([upper, chin, (1.0 - front) * (1.0 - neck), neck], inside)
    }

    /// Keeps a point at least `gap` outside the head and the neck below it.
    fn clear(&self, p: V3, gap: f32) -> V3 {
        let [x, y, z] = cube(p);
        let near = (0..27).filter_map(|k| self.skull.get(&[x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1])).flatten();
        let mut p = p;
        if let Some(q) = near.min_by(|a, b| (a.pos - p).len2().total_cmp(&(b.pos - p).len2())) {
            let d = (p - q.pos).dot(q.nrm);
            if d < gap && (p - q.pos).len2() < 0.0016 {
                p += q.nrm * (gap - d);
            }
        }
        let low = self.mouth.y - p.y;
        if low > -0.03 {
            let c = v2(0.0, self.eye.z + 0.125);
            let d = p.xz() - c;
            let l = d.len().max(1e-4);
            // Shoulders widen sideways much more than the chest and the back do.
            let wide = 0.068 + gap + lerp(0.034, 0.075, d.x.abs() / l) * smooth(0.06, 0.16, low);
            let k = smooth(-0.03, 0.0, low);
            if l < wide {
                let q = c + d * (wide / l);
                p = p.lerp(v3(q.x, p.y, q.y), k);
            }
        }
        p
    }

    fn strand(&self, r: &Root, len: f32, comb: V3, lift: f32, fall: f32, gap: f32) -> V3 {
        const STEPS: usize = 7;
        if len < 0.004 {
            return r.pos + r.nrm * gap;
        }
        let step = len / STEPS as f32;
        let flat = comb - r.nrm * comb.dot(r.nrm);
        let mut dir = (r.nrm * lift + flat.norm() * (1.0 - lift * 0.5)).norm();
        let mut p = r.pos + r.nrm * gap;
        for _ in 0..STEPS {
            p = self.clear(p + dir * step, gap);
            dir = (dir - UP * (step * fall)).norm();
        }
        p
    }

    /// Length in centimetres at a root, how far up the head it lies, and which way the hair is combed there.
    fn combed(&self, r: &Root, g: &Groom) -> (f32, f32, V3, f32, f32) {
        let mid = self.eye.z + 0.095;
        let up = smooth(self.eye.y + 0.03, self.crown - 0.012, r.pos.y);
        let back = smooth(mid + 0.01, mid + 0.06, r.pos.z);
        let [top, side, nape] = g.hair;
        let low = lerp(side, nape, back);
        let mut cm = lerp(low, top, up);
        // Above the forehead hair starts at its line instead of hanging over it.
        let brow = smooth(mid - 0.02, mid - 0.05, r.pos.z) * smooth(self.eye.y + 0.02, self.eye.y + 0.05, r.pos.y);
        cm *= lerp(1.0, smooth(0.0, 0.016, r.field), if g.comb == Comb::Forward { brow * 0.5 } else { brow });
        cm *= smooth(-0.0005, 0.004, r.field);
        let x = r.pos.x;
        let away = smooth(-0.006, 0.006, x + 0.034 - brow * 0.004) * 2.0 - 1.0;
        let (comb, lift, fall) = match g.comb {
            Comb::Forward => (v3(x * 2.0, -0.25, -1.0), 0.3, 14.0),
            Comb::Side => (v3(away, 0.1, 0.4), 0.34, 16.0),
            Comb::Back => (v3(x * 1.5, -0.1, 1.0), 0.32, 16.0),
            Comb::Up => (v3(x * 3.0, 0.6, -0.25), 1.2, 3.0),
            Comb::Swept => (v3(away, 0.2, 0.5), 0.5, 14.0),
            Comb::Loose => (v3(x.signum() * smooth(0.0, 0.008, x.abs()), -0.2, 0.55), 0.4, 30.0),
        };
        let down = v3(x.signum() * 0.1, -1.0, 0.45);
        (cm, up, down.lerp(comb, up), lift, fall)
    }
    fn on_head(&self, r: &Root, i: usize, g: &Groom) -> Tip {
        let (cm, up, comb, lift, fall) = self.combed(r, g);
        let len = cm * 0.01;
        let gap = 0.0012 + (len * 0.32).min(0.0105) * (0.75 + 0.35 * up);
        let across = comb.cross(r.nrm).norm();
        let a = r.pos.dot(across);
        let lock = (a * 420.0 + r.pos.dot(comb) * 22.0).sin() * 0.6 + (a * 890.0 + 1.3).sin() * 0.4;
        let grain = unit(hash(i as u32 * 7 + 3)) - 0.5;
        let strength = smooth(0.4, 2.5, cm);
        let pos = self.strand(r, len * (1.0 + 0.1 * grain), comb, lift, fall, gap) + r.nrm * (lock * 0.0022 * strength);
        Tip { pos, cover: cover(cm), thick: strength, shade: 0.74 + (lock * 0.2 + grain * 0.1) * strength.max(0.3) }
    }

    /// Waves from a side parting down over breast and back: one sheet on either side of the parting, split at the shoulders.
    fn tresses(&self, coarse: bool, verts: &mut Vec<SkinVertex>, index: &mut Vec<u16>) {
        /// Share of a strand that lies on the head, and share of a sheet that falls in front of the shoulder.
        const HEAD: f32 = 0.4;
        const FRONT: f32 = 0.36;
        let (cols, rows, clump) = if coarse { (24, 13, 4) } else { (72, 34, 6) };
        let heart = v3(0.0, self.eye.y + 0.02, self.eye.z + 0.095);
        let size = v3(self.ears + 0.009, self.crown - heart.y + 0.018, 0.12);
        let line = self.roots.iter().filter(|r| r.pos.x.abs() < 0.03 && r.field > 0.0 && r.pos.z < heart.z - 0.03).map(|r| r.pos).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(heart);
        let brow = ((line.y - heart.y) / size.y).atan2((heart.z - line.z) / size.z);
        for side in [-1.0f32, 1.0] {
            let dice = |j: usize, k: u32| unit(hash(j as u32 * 31 + k + if side > 0.0 { 977 } else { 0 })) - 0.5;
            let share = |j: usize| j as f32 / (cols - 1) as f32;
            let place = |j: usize, i: usize| j * rows + i;
            let mut net = vec![V3::default(); cols * rows];
            for j in 0..cols {
                let u = share(j);
                let turn = lerp(brow, 1.95, smooth(0.0, 0.62, u) * 0.6 + (u / 0.62).min(1.0) * 0.4);
                let from = v3(-0.3, turn.sin(), -turn.cos()).norm();
                let azimuth = (58.0 + 126.0 * u.powf(0.85)).to_radians();
                let to = v3(side * azimuth.sin(), -0.24, -azimuth.cos()).norm();
                let angle = from.dot(to).clamp(-1.0, 1.0).acos().max(0.01);
                let hem = self.mouth.y - lerp(0.27, 0.33, smooth(0.0, 1.0, u)) + dice(j / clump, 1) * 0.05;
                let ear = v3(to.x * size.x, to.y * size.y, to.z * size.z) + heart;
                for i in 0..rows {
                    let t = i as f32 / (rows - 1) as f32;
                    let q = if t < HEAD {
                        let k = t / HEAD;
                        let d = (from * ((1.0 - k) * angle).sin() + to * (k * angle).sin()) * (1.0 / angle.sin());
                        // Flat at the parting and at the edge of the face, full in between.
                        let lift = lerp(0.955, 1.02, smooth(0.0, 0.2, k)) * lerp(0.98, 1.0, smooth(0.0, 0.08, u)) + 0.05 * (k * PI).sin() * smooth(0.0, 0.25, u);
                        self.clear(heart + v3(d.x * size.x, d.y * size.y, d.z * size.z) * lift, 0.011 + 0.005 * smooth(0.0, 0.2, k) * smooth(0.0, 0.1, u))
                    } else {
                        let y = lerp(ear.y, hem, (t - HEAD) / (1.0 - HEAD));
                        let hang = v3(ear.x * 0.96, y, ear.z);
                        let (x, face) = if u < FRONT { (lerp(0.062, 0.118, u / FRONT), -1.0) } else { (0.15 - 0.162 * (u - FRONT) / (1.0 - FRONT), 1.0) };
                        let x = x * side;
                        let z = self.dressed(x, y, face).unwrap_or(ear.z + face * 0.02) + face * 0.02;
                        hang.lerp(v3(x, y, z), smooth(self.mouth.y - 0.01, self.mouth.y - 0.15, y))
                    };
                    put(&mut net, place(j, i), q);
                }
            }
            // The sheet is one down to the shoulder and two below it; strands part from each other near their ends.
            let split = (FRONT * (cols - 1) as f32) as usize;
            let joined = |j: usize, i: usize| {
                let t = i as f32 / (rows - 1) as f32;
                !(j == split && t > 0.62 || t > 0.96 && (j + 1).is_multiple_of(clump))
            };
            for _ in 0..if coarse { 4 } else { 12 } {
                let old = net.clone();
                for j in 0..cols {
                    for i in 2..rows - 1 {
                        let here = old.at(place(j, i));
                        let mut sum = old.at(place(j, i - 1)) + old.at(place(j, i + 1));
                        let mut n = 2.0;
                        if j > 0 && joined(j - 1, i) {
                            (sum, n) = (sum + old.at(place(j - 1, i)), n + 1.0);
                        }
                        if j + 1 < cols && joined(j, i) {
                            (sum, n) = (sum + old.at(place(j + 1, i)), n + 1.0);
                        }
                        let ease = if j == 0 || j + 1 == cols { 0.0 } else { 0.5 };
                        put(&mut net, place(j, i), here.lerp(sum * (1.0 / n), ease));
                    }
                }
            }
            let normal = |net: &[V3], j: usize, i: usize| {
                let (l, r) = (if j > 0 && joined(j - 1, i) { j - 1 } else { j }, if j + 1 < cols && joined(j, i) { j + 1 } else { j });
                let across = net.at(place(r, i)) - net.at(place(l, i));
                let along = net.at(place(j, (i + 1).min(rows - 1))) - net.at(place(j, i.saturating_sub(1)));
                (along.cross(across) * side).norm()
            };
            // Waves that neighbours share, fine ridges between strands, and ends drawn to points.
            let calm = net.clone();
            for j in 0..cols {
                let mid = (j / clump * clump + clump / 2).min(cols - 1);
                let ridge = dice(j, 2) * 0.0036 + ((j % clump) as f32 / clump as f32 * PI).sin() * 0.0034;
                for i in 1..rows {
                    let t = i as f32 / (rows - 1) as f32;
                    let n = normal(&calm, j, i);
                    let along = (calm.at(place(j, (i + 1).min(rows - 1))) - calm.at(place(j, i - 1))).norm();
                    let across = along.cross(n);
                    let phase = t * 25.0 + share(j) * 5.0 + dice(j / clump, 3) * 1.5 + side;
                    let wave = smooth(0.3, 0.62, t);
                    let ends = smooth(0.84, 1.0, t) * 0.6;
                    let q = calm.at(place(j, i)).lerp(calm.at(place(mid, i)), ends);
                    let shift = across * (phase.sin() * 0.009 * wave) + n * (ridge * smooth(0.0, 0.2, t) * (1.0 - ends) + (phase.cos() * 0.0065 + 0.004) * wave);
                    let q = q + shift;
                    // Smoothing and waves must not press the edge into the forehead.
                    put(&mut net, place(j, i), if t < HEAD { self.clear(q, lerp(0.009, 0.0105, smooth(0.0, 0.1, share(j)))) } else { q });
                }
            }
            for inner in [false, true] {
                let base = verts.len() as u16;
                for j in 0..cols {
                    let tone = 0.79 + dice(j, 4) * 0.13 - if j % clump == 0 { 0.06 } else { 0.0 } + dice(j / clump, 5) * 0.05;
                    for i in 0..rows {
                        let n = normal(&net, j, i);
                        let p = net.at(place(j, i)) - if inner { n * 0.0025 } else { V3::default() };
                        let n = if inner { -n } else { n };
                        let loose = smooth(self.mouth.y - 0.045, self.mouth.y - 0.17, p.y);
                        // The ends hang free and give way to the wind.
                        let free = loose * smooth(self.mouth.y - 0.1, self.mouth.y - 0.27, p.y) * 0.92;
                        let (swing, free) = ((loose * 255.0) as u8, (free * 255.0) as u8);
                        let strand = STRAND + u8::from(side > 0.0) * 4 + u8::from(j > split) * 2 + (j * 12 / cols % 2) as u8;
                        verts.push(SkinVertex {
                            v: Vertex {
                                pos: p.arr(),
                                nrm: [n.x, n.y, n.z, 1.0].map(|v| ((v * 0.5 + 0.5) * 255.0) as u8),
                                uv: [p.x * 5.0 + p.z * 3.0, p.y * 5.0],
                                col: [HAIR, ((tone * if inner { 0.72 } else { 1.0 }).clamp(0.3, 1.0) * 255.0) as u8, 0, 255],
                            },
                            bones: [SKULL as u8, CHEST, strand, 0],
                            weights: [255 - swing, swing - free, free, 0],
                        });
                    }
                }
                for j in 0..cols - 1 {
                    for i in (0..rows - 1).filter(|i| joined(j, *i)) {
                        let [a, b, c, d] = [place(j, i), place(j, i + 1), place(j + 1, i), place(j + 1, i + 1)].map(|k| base + k as u16);
                        if (side > 0.0) != inner { index.extend([a, b, c, c, b, d]) } else { index.extend([a, c, b, c, d, b]) }
                    }
                }
            }
        }
    }

    /// The way one lock takes from its root down to the hem.
    fn hang(&self, r: &Root, g: &Groom, grain: f32) -> Vec<V3> {
        const STEP: f32 = 0.012;
        let (cm, up, comb, _, fall) = self.combed(r, g);
        let hem = self.mouth.y + 0.012 - g.hair.at(2) * 0.0062 + grain * 0.02;
        let gap = 0.004 + 0.0035 * up + 0.0008 * grain;
        let flat = comb - r.nrm * comb.dot(r.nrm);
        let mut dir = (r.nrm * 0.12 + flat.norm()).norm();
        let mut way = vec![r.pos - r.nrm * 0.001];
        let mut p = r.pos + r.nrm * 0.0015;
        for n in 0..(cm * 0.0135 / STEP) as usize {
            way.push(p);
            if p.y < hem {
                break;
            }
            let mut q = p + dir * STEP;
            // Hair is parted around the face.
            let side = if r.pos.x < 0.0 { -1.0 } else { 1.0 };
            let front = smooth(self.eye.z + 0.052, self.eye.z + 0.03, q.z) * smooth(self.eye.y + 0.06, self.eye.y + 0.03, q.y);
            q.x = lerp(q.x, side * (q.x * side).max(0.071), front);
            q.z += 0.005 * front;
            let ear = smooth(0.045, 0.02, (q.z - self.eye.z - 0.1).abs()) * smooth(0.06, 0.03, (q.y - self.eye.y + 0.012).abs());
            q.x = lerp(q.x, side * (q.x * side).max(self.ears + 0.004), ear);
            // New hair starts out under the hair that comes down from above it.
            q = self.clear(q, gap * (0.35 + n as f32 * 0.08).min(1.0));
            // Combed on for a while, then drawn down by its own weight.
            let mut d = (q - p).norm();
            // An ear moves a lock aside but does not send it flying.
            let out = v3(q.x, 0.0, q.z - self.eye.z - 0.095).norm();
            d += out * (-0.9 * d.dot(out).max(0.0) * smooth(self.eye.y + 0.05, self.eye.y + 0.01, q.y));
            dir = (d * 0.75 + dir * 0.25 - UP * (STEP * fall)).norm();
            p = q;
        }
        for _ in 0..4 {
            let old = way.clone();
            for (v, w) in way.iter_mut().skip(1).zip(old.windows(3)) {
                *v = w.at(1) * 0.5 + (w.at(0) + w.at(2)) * 0.25;
            }
        }
        way
    }
    /// Long hair as tapering locks, each a flat tube running from the scalp to the hem.
    fn locks(&self, g: &Groom, verts: &mut Vec<SkinVertex>, index: &mut Vec<u16>) {
        const RINGS: usize = 9;
        let heart = v3(0.0, self.eye.y + 0.02, self.eye.z + 0.095);
        let mut taken: HashMap<[i32; 3], Vec<V3>> = HashMap::new();
        for (i, r) in self.roots.iter().enumerate() {
            if r.field < 0.009 || self.combed(r, g).0 < LONG {
                continue;
            }
            let home = r.pos.arr().map(|v| (v / 0.0085).floor() as i32);
            let [x, y, z] = home;
            let close = (0..27).filter_map(|k| taken.get(&[x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1])).flatten().any(|q| (*q - r.pos).len2() < 0.000_072);
            if close {
                continue;
            }
            taken.entry(home).or_default().push(r.pos);
            let dice = |k: u32| unit(hash(i as u32 * 13 + k)) - 0.5;
            let way = self.hang(r, g, dice(1) * 2.0);
            if way.len() < 4 {
                continue;
            }
            let base = verts.len() as u16;
            let at = |t: f32| {
                let f = t * (way.len() - 1) as f32;
                way.at(f as usize).lerp(way.at((f as usize + 1).min(way.len() - 1)), f.fract())
            };
            let tone = 0.8 + dice(2) * 0.11;
            for k in 0..RINGS {
                let t = k as f32 / (RINGS - 1) as f32;
                let dir = (at((t + 0.08).min(1.0)) - at((t - 0.08).max(0.0))).norm();
                let p = at(t);
                let away = p - heart;
                let away = v3(away.x, away.y * smooth(-0.05, 0.03, away.y), away.z);
                let side = dir.cross(away).norm();
                let out = side.cross(dir).norm();
                let p = p + side * ((t * 7.0 + dice(3) * TAU).sin() * 0.0022 * t);
                let (wide, thick) = (lerp(0.0016, 0.0118, smooth(0.0, 0.28, t)) * (1.0 - 0.93 * smooth(0.55, 1.0, t)), 0.0015 * (1.0 - 0.7 * smooth(0.6, 1.0, t)));
                let loose = smooth(0.25, 1.0, t) * smooth(self.eye.y + 0.03, self.mouth.y - 0.04, p.y);
                let shade = tone * lerp(0.94, 1.0, smooth(0.0, 0.35, t));
                for (a, b, n) in [(1.0, 0.0, 0.8), (0.0, 1.0, 1.0), (-1.0, 0.0, 0.8), (0.0, -1.0, -1.0)] {
                    let nrm = (out * n + side * (a * 0.2)).norm();
                    let pos = p + side * (a * wide) + out * (b * thick);
                    let swing = (loose * 255.0) as u8;
                    verts.push(SkinVertex {
                        v: Vertex {
                            pos: pos.arr(),
                            nrm: [nrm.x, nrm.y, nrm.z, 1.0].map(|v| ((v * 0.5 + 0.5) * 255.0) as u8),
                            uv: [pos.x * 5.0 + pos.z * 3.0, pos.y * 5.0],
                            col: [HAIR, ((shade * if b > 0.0 { 1.05 } else { 0.92 }).clamp(0.3, 1.0) * 255.0) as u8, 0, 255],
                        },
                        bones: [SKULL as u8, SWAY, 0, 0],
                        weights: [255 - swing, swing, 0, 0],
                    });
                }
            }
            for k in 0..RINGS as u16 - 1 {
                for j in 0..4u16 {
                    let (a, b) = (base + k * 4 + j, base + k * 4 + (j + 1) % 4);
                    index.extend([a, a + 4, b, b, a + 4, b + 4]);
                }
            }
        }
    }

    fn on_face(&self, r: &Root, i: usize, g: &Groom) -> Tip {
        let (zones, inside) = self.zones(r.pos);
        let grain = unit(hash(i as u32 * 5 + 11)) - 0.5;
        let edge = smooth(-0.001, lerp(0.006, 0.014, zones.at(2)), inside + grain * 0.003);
        let cm = zones.iter().zip(&g.beard).map(|(z, l)| z * l).sum::<f32>() * edge;
        let upper = zones.at(0);
        let side = r.pos.x.signum() * smooth(0.002, 0.012, r.pos.x.abs());
        let comb = v3(0.0, -1.0, -0.1).lerp(v3(side, -0.35, 0.0), upper);
        // The moustache follows the lip instead of growing over it.
        let len = cm * 0.01 * lerp(1.0, 0.45, upper);
        let gap = 0.0009 + (len * 0.42).min(0.012);
        let lock = (r.pos.x * 520.0).sin() * 0.5 + (r.pos.x * 910.0 + r.pos.y * 130.0).sin() * 0.5;
        let strength = smooth(0.3, 1.6, cm);
        let pos = self.strand(r, len * (1.0 + 0.16 * grain), comb, 0.55, 14.0, gap) + r.nrm * (lock * 0.0016 * strength);
        Tip { pos, cover: cover(cm), thick: strength, shade: 0.74 + lock * 0.12 * strength + grain * 0.07 }
    }

    /// Head and beard as one skinned surface.
    fn grow(&self, g: &Groom, coarse: bool) -> (Vec<SkinVertex>, Vec<u16>) {
        let mut verts = Vec::new();
        let mut index = Vec::new();
        // Long hair lies over shorter layers, so a parting never shows the scalp.
        let layer = |k: f32| Groom { hair: g.hair.map(|v| if v > 1.2 { (v * k).max(1.2) } else { v }), ..*g };
        let hangs = g.hair.iter().skip(1).any(|v| *v > LONG);
        let long = g.hair.iter().any(|v| *v > 5.0);
        let coats = [(false, 1.0, !hangs), (false, 0.5, long && !hangs), (false, 0.0, long || hangs), (true, 1.0, true)];
        if hangs {
            if self.torso.is_empty() {
                self.locks(g, &mut verts, &mut index);
            } else {
                self.tresses(coarse, &mut verts, &mut index);
            }
        }
        for (face, k, _) in coats.into_iter().filter(|c| c.2) {
            // Under hanging locks the scalp only needs a thin cover.
            let g = &if hangs && !face { Groom { hair: g.hair.map(|v| v.min(if self.torso.is_empty() { 0.65 } else { 0.42 })), ..*g } } else { layer(k) };
            let tips: Vec<Option<Tip>> = self
                .roots
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let near = if face { self.zones(r.pos).1 > -0.02 } else { r.field > -0.02 };
                    // The thin cover ends well under the edge of the sheet above it.
                    let under = hangs && !self.torso.is_empty() && r.pos.z < self.eye.z + 0.07;
                    let r = &if under { Root { field: r.field - 0.012, ..*r } } else { *r };
                    near.then(|| if face { self.on_face(r, i, g) } else { self.on_head(r, i, g) })
                })
                .collect();
            let tip = |i: u16| tips.get(usize::from(i)).copied().flatten();
            let mut pull = vec![0.0f32; self.roots.len()];
            let mut used: Vec<([u16; 3], [Tip; 3])> = Vec::new();
            let mut sums = vec![V3::default(); self.roots.len()];
            for f in &self.faces {
                let [Some(a), Some(b), Some(c)] = f.map(tip) else { continue };
                if a.cover.max(b.cover).max(c.cover) == 0 {
                    continue;
                }
                // Where long hair leaves the skin, the edge belongs to the hair.
                let reach = f.iter().zip([a, b, c]).map(|(i, t)| (t.pos - self.roots.at(usize::from(*i)).pos).len()).fold(0.0, f32::max);
                let n = (b.pos - a.pos).cross(c.pos - a.pos);
                for i in f {
                    let i = usize::from(*i);
                    let sum = sums.at(i) + n;
                    put(&mut sums, i, sum);
                    let far = pull.at(i).max(reach);
                    put(&mut pull, i, far);
                }
                used.push((*f, [a, b, c]));
            }
            let mut ids = vec![u16::MAX; self.roots.len()];
            for (f, t) in used {
                for (i, t) in f.into_iter().zip(t) {
                    let i = usize::from(i);
                    if ids.at(i) == u16::MAX {
                        let r = self.roots.at(i);
                        let nrm = r.nrm.lerp(sums.at(i).norm(), 0.8 * t.thick).norm();
                        let region = match t.cover {
                            _ if pull.at(i) > 0.013 => HAIR,
                            0 => 0,
                            4 => HAIR,
                            k => STUBBLE.at(usize::from(k) - 1),
                        };
                        let shade = if region == 0 { 0.81 } else { t.shade };
                        let pos = if t.cover == 0 { r.pos + r.nrm * 0.0002 } else { t.pos };
                        put(&mut ids, i, verts.len() as u16);
                        verts.push(SkinVertex {
                            v: Vertex {
                                pos: pos.arr(),
                                nrm: [nrm.x, nrm.y, nrm.z, 1.0].map(|v| ((v * 0.5 + 0.5) * 255.0) as u8),
                                uv: [pos.x * 5.0 + pos.z * 3.0, pos.y * 5.0],
                                col: [region, (shade.clamp(0.3, 1.0) * 255.0) as u8, 0, 255],
                            },
                            bones: r.bones,
                            weights: r.weights,
                        });
                    }
                    index.push(ids.at(i));
                }
            }
        }
        (verts, index)
    }
    pub fn build(&self, g: &Groom, coarse: bool) -> Rc<SkinGpu> {
        let (v, i) = self.grow(g, coarse);
        if i.is_empty() {
            return Rc::new(SkinGpu::default());
        }
        Rc::new(SkinGpu { vb: ffi::buffer(0, &v), ib: ffi::buffer(1, &i), count: i.len() as u32 })
    }
}
fn cube(p: V3) -> [i32; 3] {
    p.arr().map(|v| (v / 0.03).floor() as i32)
}
fn cover(cm: f32) -> u8 {
    match cm {
        ..0.012 => 0,
        0.012..0.05 => 1,
        0.05..0.15 => 2,
        0.15..0.4 => 3,
        _ => 4,
    }
}

/// Long hair whose ends the wind takes.
#[derive(Default)]
pub struct Tresses {
    pub near: Rc<SkinGpu>,
    pub far: Rc<SkinGpu>,
    nape: V3,
    /// How far each loose strand has turned to the side and back, and how fast that changes.
    lag: [V2; STRANDS],
    rate: [V2; STRANDS],
    yaw: f32,
}
impl Tresses {
    pub fn new(s: &Scalp) -> Self {
        let [near, far] = [false, true].map(|far| s.build(&WAVES, far));
        Self { near, far, nape: v3(0.0, s.mouth.y - 0.09, s.eye.z + 0.1), ..Self::default() }
    }
    /// `air` is the wind felt by the head, in its own frame: x to its right, z from front to back.
    pub fn blow(&mut self, yaw: f32, air: V3, age: f32, dt: f32) {
        let turned = (wrap_angle(yaw - self.yaw) / dt.max(0.001)).clamp(-6.0, 6.0);
        self.yaw = yaw;
        let force = air.len().min(14.0);
        for (k, (lag, rate)) in self.lag.iter_mut().zip(&mut self.rate).enumerate() {
            let (t, back) = (k as f32, k % 4 > 1);
            let flutter = (age * (3.1 + t * 0.37) + t * 2.3).sin() * 0.6 + (age * (7.3 + t * 0.61) + t).sin() * 0.4;
            let share = 0.075 + 0.018 * (t * 1.9).sin();
            let goal = v2(air.x * share + turned * 0.05 + flutter * force * 0.026, air.z * share + (flutter * 0.7 + 0.4) * force * 0.028 * if back { 1.0 } else { -1.0 });
            // Neither the locks in front nor those behind can pass through the body.
            let goal = v2(goal.x.clamp(-0.8, 0.8), if back { goal.y.clamp(-0.02, 1.0) } else { goal.y.clamp(-0.7, 0.02) });
            for _ in 0..4 {
                let h = dt.min(0.05) / 4.0;
                *rate = *rate + ((goal - *lag) * 70.0 - *rate * 7.0) * h;
                *lag += *rate * h;
            }
        }
    }
    pub fn pose(&self, bones: &[[f32; 4]]) -> Vec<[f32; 4]> {
        let mut out = bones.to_vec();
        let [a, b, c] = std::array::from_fn(|k| bones.at(usize::from(CHEST) * 3 + k));
        let col = |k: usize| v3(a.at(k), b.at(k), c.at(k));
        let chest = Xf { x: col(0), y: col(1), z: col(2), t: col(3) };
        for (k, lag) in self.lag.iter().enumerate() {
            let turn = Xf::axis(v3(1.0, 0.0, 0.0), -lag.y).then(Xf::axis(v3(0.0, 0.0, 1.0), lag.x));
            let bent = chest.then(Xf { t: self.nape - turn.dir(self.nape), ..turn });
            for (i, row) in bent.rows().into_iter().enumerate() {
                put(&mut out, (usize::from(STRAND) + k) * 3 + i, row);
            }
        }
        out
    }
}

/// The player's hair as drawn now, with a flattened copy for under helmets and hats.
#[derive(Default)]
pub struct Hair {
    scalp: Scalp,
    shown: [Option<Groom>; 2],
    pub free: Rc<SkinGpu>,
    pub flat: Rc<SkinGpu>,
    /// Lag of hanging hair behind the head, as turns about its axes, and how fast that changes.
    lag: V3,
    rate: V3,
    yaw: f32,
}
impl Hair {
    /// `drive` is where the hair wants to hang: negative x is swept back, y twisted, z to the side.
    pub fn swing(&mut self, yaw: f32, drive: V3, dt: f32) {
        let turned = wrap_angle(yaw - self.yaw) / dt.max(0.001);
        self.yaw = yaw;
        let goal = v3(drive.x.clamp(-0.6, 0.04), (drive.y - turned * 0.06).clamp(-0.45, 0.45), drive.z.clamp(-0.3, 0.3));
        for _ in 0..4 {
            let h = dt.min(0.05) / 4.0;
            self.rate += ((goal - self.lag) * 130.0 - self.rate * 9.0) * h;
            self.lag += self.rate * h;
        }
        self.lag.x = self.lag.x.clamp(-0.7, 0.06);
    }
    /// The body's pose with the spare bone turned about the nape by the lag.
    pub fn pose(&self, bones: &[[f32; 4]]) -> Vec<[f32; 4]> {
        let mut out = bones.to_vec();
        let [a, b, c] = std::array::from_fn(|k| bones.at(SKULL * 3 + k));
        let col = |k: usize| v3(a.at(k), b.at(k), c.at(k));
        let head = Xf { x: col(0), y: col(1), z: col(2), t: col(3) };
        let nape = v3(0.0, self.scalp.eye.y - 0.01, self.scalp.eye.z + 0.12);
        let turn = Xf::axis(UP, self.lag.y).then(Xf::axis(v3(1.0, 0.0, 0.0), self.lag.x)).then(Xf::axis(v3(0.0, 0.0, 1.0), self.lag.z));
        let bent = head.then(Xf { t: nape - turn.dir(nape), ..turn });
        for (k, row) in bent.rows().into_iter().enumerate() {
            put(&mut out, usize::from(SWAY) * 3 + k, row);
        }
        out
    }
    pub fn new(scalp: Scalp) -> Self {
        Self { scalp, ..Self::default() }
    }
    /// Regrows the surface when it has changed; the flat copy only once something covers it.
    pub fn follow(&mut self, g: &Groom, covered: bool) {
        let slot = usize::from(covered);
        if self.shown.at(slot).is_some_and(|s| !s.differs(g)) {
            return;
        }
        put(&mut self.shown, slot, Some(*g));
        if covered {
            self.flat = self.scalp.build(&g.pressed(), false);
        } else {
            self.free = self.scalp.build(g, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hair_grows_and_only_scissors_shorten_it() {
        let mut g = Groom::default().cut(0).0.trim(0).0;
        assert_eq!((g.hair, g.beard), ([0.0; 3], [0.0; 4]));
        assert!(!g.trim(0).1 && g.trim(6).1 && g.cut(3).1);
        let before = g;
        g.grow(5.0);
        assert!(g.differs(&before) && g.hair.iter().chain(&g.beard).all(|v| *v > 0.5));
        g.grow(1000.0);
        assert_eq!((g.hair, g.beard), (HAIR_MAX, BEARD_MAX));
        assert!((0..CUTS.len()).all(|k| !g.cut(k).1) && (0..TRIMS.len()).all(|k| !g.trim(k).1));
        assert_eq!(Groom::read(&g.save()), Some(g));
    }
    #[test]
    fn every_style_stays_a_sound_surface() {
        let (_, [s, hers]) = crate::people::parse(crate::people::DATA);
        assert!((0.07..0.105).contains(&s.ears), "{}", s.ears);
        assert!(s.roots.len() > 1000 && !s.faces.is_empty());
        let full = Groom { beard: BEARD_MAX, ..Groom::default() };
        for g in (0..CUTS.len()).map(|k| full.cut(k).0).chain((0..TRIMS.len()).map(|k| full.trim(k).0)) {
            let (v, i) = s.grow(&g, false);
            assert!(v.len() < 65_535 && i.iter().all(|i| usize::from(*i) < v.len()));
            let ok = |p: [f32; 3]| p.iter().all(|c| c.is_finite()) && p.at(0).abs() < 0.25 && (1.25..2.03).contains(&p.at(1)) && p.at(2).abs() < 0.4;
            assert!(v.iter().all(|v| ok(v.v.pos)), "{g:?}");
        }
        let (v, i) = hers.grow(&WAVES, false);
        println!("waves {} points {} triangles", v.len(), i.len() / 3);
        assert!(!i.is_empty() && v.len() < 65_535 && v.iter().all(|v| v.v.pos.iter().all(|c| c.is_finite()) && v.v.pos.at(1) > 1.0));
    }
}
