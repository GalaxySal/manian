//! Clothes: the catalogue, what the player owns and has on, and the hats and glasses themselves.
use crate::cars::smooth_normals;
use crate::interior::soft;
use crate::math::*;
use crate::mesh::{Mesh, Shared, WHITE};
use crate::people::Body;
use crate::tex;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Slot {
    Top,
    Legs,
    Shoes,
    Hat,
    Eyes,
}
pub const SLOTS: [(Slot, [&str; 2]); 5] =
    [(Slot::Top, ["Üst", "Top"]), (Slot::Legs, ["Alt", "Legs"]), (Slot::Shoes, ["Ayakkabı", "Shoes"]), (Slot::Hat, ["Şapka", "Hat"]), (Slot::Eyes, ["Gözlük", "Glasses"])];

pub struct Good {
    pub name: [&'static str; 2],
    pub slot: Slot,
    /// Tops: body in the pack. Hats and glasses: mesh.
    pub make: usize,
    pub color: u32,
    /// Shirt or lining under a top.
    trim: u32,
    shine: f32,
    pub price: i64,
}
const fn good(slot: Slot, tr: &'static str, en: &'static str, make: usize, color: u32, trim: u32, shine: f32, price: i64) -> Good {
    Good { name: [tr, en], slot, make, color, trim, shine, price }
}
const JACKET: usize = 0;
const TEE: usize = 12;
const KNIT: usize = 13;
const SHIRT: usize = 14;
const SUIT: usize = 15;
const GILET: usize = 16;
const POLO: usize = 27;
use Slot::{Eyes, Hat, Legs, Shoes, Top};
pub const GOODS: [Good; 53] = [
    good(Top, "Kahverengi ceket", "Brown jacket", JACKET, 0x4a_3b2f, 0xb7_b2a6, 0.16, 640),
    good(Legs, "Lacivert kot", "Navy jeans", 0, 0x2f_3640, 0, 0.14, 260),
    good(Shoes, "Kahverengi bot", "Brown boots", 0, 0x2b_1f18, 0, 0.3, 420),
    good(Top, "Beyaz tişört", "White T-shirt", TEE, 0xd2_cec4, 0, 0.12, 120),
    good(Legs, "Gri eşofman", "Grey joggers", 0, 0x6a_6c70, 0, 0.1, 160),
    good(Top, "Siyah tişört", "Black T-shirt", TEE, 0x23_2427, 0, 0.12, 120),
    good(Top, "Hardal tişört", "Mustard T-shirt", TEE, 0xb0_8436, 0, 0.12, 140),
    good(Top, "Çam yeşili tişört", "Pine T-shirt", TEE, 0x35_5142, 0, 0.12, 140),
    good(Top, "Kiremit tişört", "Brick T-shirt", TEE, 0x9c_4a34, 0, 0.12, 140),
    good(Top, "Krem kazak", "Cream jumper", KNIT, 0xb9_a98c, 0, 0.08, 320),
    good(Top, "Bordo kazak", "Maroon jumper", KNIT, 0x63_2a2c, 0, 0.08, 320),
    good(Top, "Antrasit kazak", "Charcoal jumper", KNIT, 0x3a_3d42, 0, 0.08, 340),
    good(Top, "Beyaz gömlek", "White shirt", SHIRT, 0xcf_cec8, 0, 0.16, 280),
    good(Top, "Mavi gömlek", "Blue shirt", SHIRT, 0x7c_94ad, 0, 0.16, 280),
    good(Top, "Kum gömlek", "Sand shirt", SHIRT, 0xa8_9472, 0, 0.14, 300),
    good(Top, "Siyah gömlek", "Black shirt", SHIRT, 0x1f_2023, 0, 0.18, 310),
    good(Top, "Lacivert takım ceketi", "Navy suit jacket", SUIT, 0x26_3044, 0xd0_cfca, 0.16, 1450),
    good(Top, "Füme takım ceketi", "Smoke suit jacket", SUIT, 0x3f_4145, 0xc2_c7cc, 0.16, 1450),
    good(Top, "Deri ceket", "Leather jacket", JACKET, 0x1c_1a1a, 0x6e_6a62, 0.46, 1450),
    good(Top, "Kot ceket", "Denim jacket", JACKET, 0x4a_6480, 0xcf_cabd, 0.12, 760),
    good(Top, "Haki mont", "Khaki jacket", JACKET, 0x5c_6044, 0x2c_2d2c, 0.14, 820),
    good(Top, "Lacivert yelek", "Navy bodywarmer", GILET, 0x9b_9a94, 0x27_3a56, 0.2, 560),
    good(Top, "Turuncu yelek", "Orange bodywarmer", GILET, 0x45_484c, 0xb4_5a22, 0.2, 560),
    good(Legs, "Siyah kot", "Black jeans", 0, 0x1e_1f22, 0, 0.14, 270),
    good(Legs, "Açık kot", "Light jeans", 0, 0x6d_86a0, 0, 0.12, 270),
    good(Legs, "Bej keten", "Beige chinos", 0, 0x9d_8a68, 0, 0.12, 290),
    good(Legs, "Haki kargo", "Khaki cargos", 0, 0x55_5638, 0, 0.12, 310),
    good(Legs, "Füme kumaş pantolon", "Smoke dress trousers", 0, 0x3b_3d41, 0, 0.17, 480),
    good(Legs, "Lacivert kumaş pantolon", "Navy dress trousers", 0, 0x24_2d40, 0, 0.17, 480),
    good(Shoes, "Beyaz spor ayakkabı", "White trainers", 0, 0xc9_c7c0, 0, 0.26, 380),
    good(Shoes, "Kırmızı spor ayakkabı", "Red trainers", 0, 0x92_2c26, 0, 0.26, 390),
    good(Shoes, "Siyah spor ayakkabı", "Black trainers", 0, 0x20_2124, 0, 0.26, 380),
    good(Shoes, "Rugan ayakkabı", "Patent shoes", 0, 0x12_1113, 0, 0.72, 690),
    good(Shoes, "Taba bot", "Tan boots", 0, 0x7a_4f2c, 0, 0.34, 520),
    good(Hat, "Siyah kep", "Black cap", 0, 0x1d_1e21, 0, 0.1, 110),
    good(Hat, "Bordo kep", "Maroon cap", 0, 0x6b_2628, 0, 0.1, 110),
    good(Hat, "Gri bere", "Grey beanie", 1, 0x5c_5f63, 0, 0.08, 95),
    good(Hat, "Hardal bere", "Mustard beanie", 1, 0xa7_7b2c, 0, 0.08, 95),
    good(Hat, "Kasket", "Flat cap", 2, 0x4d_4539, 0, 0.1, 180),
    good(Hat, "Lacivert kasket", "Navy flat cap", 2, 0x26_2f3f, 0, 0.1, 180),
    good(Eyes, "Güneş gözlüğü", "Sunglasses", 0, 0x14_1416, 0, 0.8, 240),
    good(Eyes, "Kemik çerçeve", "Tortoise sunglasses", 0, 0x4a_2c18, 0, 0.7, 290),
    good(Eyes, "Tel gözlük", "Wire glasses", 1, 0xa8_9a72, 0, 0.8, 210),
    good(Eyes, "Kalın çerçeveli gözlük", "Thick-rimmed glasses", 1, 0x18_181a, 0, 0.7, 230),
    good(Top, "Beyaz polo", "White polo shirt", POLO, 0xd2_c6b0, 0xc8_bba4, 0.23, 190),
    good(Legs, "Gri keten pantolon", "Grey linen trousers", 0, 0xa0_9788, 0, 0.23, 310),
    good(Top, "Lacivert polo", "Navy polo shirt", POLO, 0x2a_3548, 0x25_2f40, 0.1, 190),
    good(Top, "Lodosspor forması", "Lodosspor shirt", TEE, 0x1f_7f86, 0xe8_e4d8, 0.18, 240),
    good(Top, "Rıhtım Kordelya forması", "Rıhtım Kordelya shirt", TEE, 0xd0_7a2c, 0x25_2a38, 0.18, 240),
    good(Top, "Taşhisar Burçları forması", "Taşhisar Burçları shirt", TEE, 0x74_2634, 0xe2_d3b0, 0.18, 240),
    good(Top, "Bağyolu 1924 forması", "Bağyolu 1924 shirt", TEE, 0x4d_7a3e, 0xe6_dfc8, 0.18, 240),
    good(Top, "Demirkent Ocakspor forması", "Demirkent Ocakspor shirt", TEE, 0x2b_2c31, 0xd2_4b28, 0.18, 240),
    good(Top, "Köprübaşı Gençlik forması", "Köprübaşı Gençlik shirt", TEE, 0x8d_83c4, 0xf0_ecf4, 0.18, 240),
];
/// What Selim owns when he steps off the ferry, and what he has on.
const PACKED: [usize; 8] = [0, 1, 2, 3, 4, 29, 40, 44];
const LINEN: usize = 45;
const FRESH: [Option<usize>; SLOTS.len()] = [Some(44), Some(LINEN), Some(2), None, Some(40)];

fn linear(h: u32, a: f32) -> [f32; 4] {
    [(h >> 16 & 255) as f32 / 255.0, (h >> 8 & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, a]
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Closet {
    pub owned: [bool; GOODS.len()],
    pub on: [Option<usize>; SLOTS.len()],
}
impl Default for Closet {
    fn default() -> Self {
        Self { owned: std::array::from_fn(|i| i == LINEN || PACKED.contains(&i)), on: FRESH }
    }
}
impl Closet {
    pub fn of(slot: Slot) -> impl Iterator<Item = usize> {
        GOODS.iter().enumerate().filter(move |g| g.1.slot == slot).map(|g| g.0)
    }
    pub fn worn(&self, slot: Slot) -> Option<&'static Good> {
        self.on.at(slot as usize).and_then(|k| GOODS.get(k))
    }
    pub fn put_on(&mut self, k: usize) {
        if let Some(g) = GOODS.get(k) {
            put(&mut self.on, g.slot as usize, Some(k));
        }
    }
    /// Hats and glasses can come off; the rest is only ever swapped.
    pub fn bare(slot: Slot) -> bool {
        matches!(slot, Hat | Eyes)
    }
    pub fn body(&self) -> usize {
        self.worn(Top).map_or(0, |g| g.make)
    }
    pub fn dress(&self, pal: &mut [[f32; 4]; 16]) {
        if let Some(g) = self.worn(Top) {
            put(pal, 1, linear(g.color, g.shine));
            put(pal, 10, linear(g.trim, 0.14));
            // The tie of a suit, the padding of a bodywarmer.
            put(pal, 9, linear(if g.make == SUIT { 0x5a_2023 } else { g.trim }, 0.2));
        }
        for (slot, i) in [(Legs, 2), (Shoes, 3)] {
            if let Some(g) = self.worn(slot) {
                put(pal, i, linear(g.color, g.shine));
            }
        }
    }
    pub fn save(&self) -> [String; 2] {
        let list = |v: Vec<usize>| v.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        [
            list(self.owned.iter().enumerate().filter(|o| *o.1).map(|o| o.0).collect()),
            // Zero stands for nothing.
            list(self.on.iter().map(|k| k.map_or(0, |k| k + 1)).collect()),
        ]
    }
    pub fn read(owned: &[f32], on: &[f32]) -> Self {
        let mut c = Self::default();
        if !owned.is_empty() {
            // What he has sold does not come back.
            c.owned.fill(false);
        }
        for k in owned {
            put(&mut c.owned, *k as usize, true);
        }
        for ((slot, _), v) in SLOTS.iter().zip(on) {
            let k = (*v as usize).checked_sub(1).filter(|k| c.owned.at(*k) && GOODS.get(*k).is_some_and(|g| g.slot == *slot));
            if k.is_some() || Self::bare(*slot) {
                put(&mut c.on, *slot as usize, k);
            }
        }
        // Games from before the polo shirt began in the brown jacket; whoever still wears that changes over.
        if !owned.contains(&(LINEN as f32)) && on == [1.0, 2.0, 3.0, 0.0, 0.0] {
            c.on = FRESH;
        }
        c.on.iter().flatten().for_each(|k| put(&mut c.owned, *k, true));
        c
    }
}

/// Everything worn on the head, measured from the crown.
pub struct Extras {
    pub hats: [Shared; 3],
    /// Lettering on the vests of the police and the gendarmes.
    pub badges: [Shared; 13],
    /// The cap of either, with its crest.
    pub duty: Shared,
    /// Frame, and what is fixed to it in its own colour.
    pub glasses: [(Shared, Shared); 2],
}
const CLOTH: [u8; 4] = crate::mesh::PAINT;
fn dome(m: &mut Mesh, c: V3, r: V3, from: f32, slouch: f32, in_out: bool) {
    let (rows, cols) = (12i32, 28i32);
    let at = |i: i32, j: i32| {
        let (a, b) = (lerp(from, PI * 0.5, i as f32 / rows as f32), j as f32 / cols as f32 * TAU);
        let p = v3(b.sin() * a.cos() * r.x, a.sin() * r.y, -b.cos() * a.cos() * r.z);
        c + p + v3(0.0, -slouch * p.y.max(0.0) * p.z * 6.0, 0.0)
    };
    for i in 0..rows {
        for j in 0..cols {
            let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let uv = [[0.0; 2]; 4];
            m.quad(tex::FABRIC, q, uv, CLOTH);
            if in_out && i < 3 {
                m.quad(tex::FABRIC, [q[3], q[2], q[1], q[0]].map(|p| c + (p - c) * 0.985), uv, CLOTH);
            }
        }
    }
}
fn peak(m: &mut Mesh, c: V3, rx: f32, rz: f32, long: f32, drop: f32, wide: f32) {
    let n = 14;
    let at = |i: i32, k: f32, y: f32| {
        let b = (i as f32 / n as f32 * 2.0 - 1.0) * wide;
        let reach = 1.0 - (b / wide).powi(2);
        c + v3(b.sin() * (rx + long * 0.35 * k * reach.sqrt()), y - (b * b * 0.012) - drop * k, -b.cos() * rz - long * k * reach.sqrt())
    };
    for i in 0..n {
        for (a, b) in [(0.0, 0.5), (0.5, 1.0)] {
            let top = [at(i, a, 0.003), at(i + 1, a, 0.003), at(i + 1, b, 0.003), at(i, b, 0.003)];
            let low = [at(i, b, -0.001), at(i + 1, b, -0.001), at(i + 1, a, -0.001), at(i, a, -0.001)];
            m.quad(tex::FABRIC, top, [[0.0; 2]; 4], CLOTH);
            m.quad(tex::FABRIC, low, [[0.0; 2]; 4], CLOTH);
        }
        m.quad(tex::FABRIC, [at(i, 1.0, 0.003), at(i + 1, 1.0, 0.003), at(i + 1, 1.0, -0.001), at(i, 1.0, -0.001)], [[0.0; 2]; 4], CLOTH);
    }
}
/// Strokes of a letter in a box one unit tall, and how wide it is.
fn strokes(c: char) -> (f32, Vec<Vec<V2>>) {
    let line = |p: &[(f32, f32)]| p.iter().map(|(x, y)| v2(*x, *y)).collect::<Vec<V2>>();
    // Part of an ellipse, by turns counted from the right.
    let bow = |c: (f32, f32), r: (f32, f32), a: f32, b: f32| (0..=10).map(|k| lerp(a, b, k as f32 / 10.0) * TAU).map(|t| v2(c.0 + t.cos() * r.0, c.1 + t.sin() * r.1)).collect::<Vec<V2>>();
    let head = |foot: bool| {
        let mut l = vec![line(&[(0.0, 0.0), (0.0, 1.0), (0.28, 1.0)]), bow((0.28, 0.74), (0.26, 0.26), 0.25, -0.25), line(&[(0.28, 0.48), (0.0, 0.48)])];
        if foot {
            l.push(line(&[(0.26, 0.48), (0.56, 0.0)]));
        }
        l
    };
    match c {
        'P' => (0.56, head(false)),
        'R' => (0.58, head(true)),
        'O' => (0.68, vec![bow((0.34, 0.5), (0.34, 0.5), 0.0, 0.5), bow((0.34, 0.5), (0.34, 0.5), 0.5, 1.0)]),
        'L' => (0.48, vec![line(&[(0.0, 1.0), (0.0, 0.0), (0.48, 0.0)])]),
        'İ' => (0.0, vec![line(&[(0.0, 0.0), (0.0, 1.0)]), line(&[(0.0, 1.17), (0.0, 1.32)])]),
        'S' => (0.52, vec![bow((0.26, 0.75), (0.26, 0.25), 0.08, 0.75), bow((0.26, 0.25), (0.26, 0.25), 0.25, -0.42)]),
        'J' => (0.42, vec![line(&[(0.42, 1.0), (0.42, 0.22)]), bow((0.21, 0.22), (0.21, 0.22), 0.0, -0.45)]),
        'A' => (0.68, vec![line(&[(0.0, 0.0), (0.34, 1.0), (0.68, 0.0)]), line(&[(0.13, 0.36), (0.55, 0.36)])]),
        'N' => (0.58, vec![line(&[(0.0, 0.0), (0.0, 1.0), (0.58, 0.0), (0.58, 1.0)])]),
        'M' => (0.74, vec![line(&[(0.0, 0.0), (0.0, 1.0), (0.37, 0.3), (0.74, 1.0), (0.74, 0.0)])]),
        'D' => (0.6, vec![line(&[(0.2, 0.0), (0.0, 0.0), (0.0, 1.0), (0.2, 1.0)]), bow((0.2, 0.5), (0.4, 0.5), 0.25, -0.25)]),
        'K' => (0.56, vec![line(&[(0.0, 0.0), (0.0, 1.0)]), line(&[(0.54, 1.0), (0.0, 0.42)]), line(&[(0.17, 0.6), (0.56, 0.0)])]),
        'U' => (0.6, vec![line(&[(0.0, 1.0), (0.0, 0.3)]), bow((0.3, 0.3), (0.3, 0.3), 0.5, 1.0), line(&[(0.6, 0.3), (0.6, 1.0)])]),
        'Ü' => (
            0.6,
            vec![line(&[(0.0, 1.0), (0.0, 0.3)]), bow((0.3, 0.3), (0.3, 0.3), 0.5, 1.0), line(&[(0.6, 0.3), (0.6, 1.0)]), line(&[(0.16, 1.17), (0.16, 1.24)]), line(&[(0.44, 1.17), (0.44, 1.24)])],
        ),
        'E' => (0.5, vec![line(&[(0.5, 1.0), (0.0, 1.0), (0.0, 0.0), (0.5, 0.0)]), line(&[(0.0, 0.52), (0.42, 0.52)])]),
        'B' => (
            0.58,
            vec![
                line(&[(0.0, 0.0), (0.0, 1.0), (0.28, 1.0)]),
                bow((0.28, 0.76), (0.24, 0.24), 0.25, -0.25),
                line(&[(0.0, 0.52), (0.3, 0.52)]),
                bow((0.3, 0.26), (0.28, 0.26), 0.25, -0.25),
                line(&[(0.3, 0.0), (0.0, 0.0)]),
            ],
        ),
        'C' => (0.6, vec![bow((0.34, 0.5), (0.34, 0.5), 0.12, 0.88)]),
        'F' => (0.48, vec![line(&[(0.48, 1.0), (0.0, 1.0), (0.0, 0.0)]), line(&[(0.0, 0.52), (0.4, 0.52)])]),
        'G' => (0.66, vec![bow((0.34, 0.5), (0.34, 0.5), 0.12, 0.92), line(&[(0.38, 0.46), (0.64, 0.46), (0.64, 0.2)])]),
        'H' => (0.58, vec![line(&[(0.0, 0.0), (0.0, 1.0)]), line(&[(0.58, 0.0), (0.58, 1.0)]), line(&[(0.0, 0.52), (0.58, 0.52)])]),
        'I' => (0.0, vec![line(&[(0.0, 0.0), (0.0, 1.0)])]),
        'Ö' => (0.68, vec![bow((0.34, 0.5), (0.34, 0.5), 0.0, 0.5), bow((0.34, 0.5), (0.34, 0.5), 0.5, 1.0), line(&[(0.2, 1.17), (0.2, 1.24)]), line(&[(0.48, 1.17), (0.48, 1.24)])]),
        'T' => (0.6, vec![line(&[(0.0, 1.0), (0.6, 1.0)]), line(&[(0.3, 1.0), (0.3, 0.0)])]),
        'V' => (0.62, vec![line(&[(0.0, 1.0), (0.31, 0.0), (0.62, 1.0)])]),
        'Y' => (0.6, vec![line(&[(0.0, 1.0), (0.3, 0.46), (0.6, 1.0)]), line(&[(0.3, 0.46), (0.3, 0.0)])]),
        'Z' => (0.56, vec![line(&[(0.0, 1.0), (0.56, 1.0), (0.0, 0.0), (0.56, 0.0)])]),
        'Ğ' => (0.66, vec![bow((0.34, 0.5), (0.34, 0.5), 0.12, 0.92), line(&[(0.38, 0.46), (0.64, 0.46), (0.64, 0.2)]), bow((0.34, 1.32), (0.17, 0.14), 0.52, 0.98)]),
        'Ç' => (0.6, vec![bow((0.34, 0.5), (0.34, 0.5), 0.12, 0.88), line(&[(0.36, -0.02), (0.29, -0.24)])]),
        'Ş' => (0.52, vec![bow((0.26, 0.75), (0.26, 0.25), 0.08, 0.75), bow((0.26, 0.25), (0.26, 0.25), 0.25, -0.42), line(&[(0.26, -0.02), (0.2, -0.24)])]),
        'Q' => (0.7, vec![bow((0.34, 0.5), (0.34, 0.5), 0.0, 0.5), bow((0.34, 0.5), (0.34, 0.5), 0.5, 1.0), line(&[(0.42, 0.28), (0.7, -0.06)])]),
        'W' => (0.9, vec![line(&[(0.0, 1.0), (0.22, 0.0), (0.45, 0.8), (0.68, 0.0), (0.9, 1.0)])]),
        'X' => (0.6, vec![line(&[(0.0, 1.0), (0.6, 0.0)]), line(&[(0.6, 1.0), (0.0, 0.0)])]),
        '0' => (0.56, vec![bow((0.28, 0.5), (0.28, 0.5), 0.0, 0.5), bow((0.28, 0.5), (0.28, 0.5), 0.5, 1.0)]),
        '1' => (0.26, vec![line(&[(0.0, 0.8), (0.22, 1.0), (0.22, 0.0)])]),
        '2' => (0.54, vec![bow((0.27, 0.73), (0.26, 0.27), 0.46, -0.1), line(&[(0.48, 0.57), (0.0, 0.0), (0.54, 0.0)])]),
        '3' => (0.54, vec![bow((0.25, 0.76), (0.24, 0.24), 0.42, -0.25), bow((0.25, 0.26), (0.28, 0.26), 0.25, -0.42)]),
        '4' => (0.6, vec![line(&[(0.44, 0.0), (0.44, 1.0), (0.0, 0.3), (0.6, 0.3)])]),
        '5' => (0.54, vec![line(&[(0.48, 1.0), (0.08, 1.0), (0.04, 0.56)]), bow((0.24, 0.32), (0.29, 0.32), 0.36, -0.4)]),
        '6' => (0.54, vec![bow((0.27, 0.3), (0.27, 0.3), 0.0, 1.0), line(&[(0.01, 0.36), (0.38, 1.0)])]),
        '7' => (0.52, vec![line(&[(0.0, 1.0), (0.52, 1.0), (0.16, 0.0)])]),
        '8' => (0.54, vec![bow((0.27, 0.76), (0.23, 0.24), 0.0, 1.0), bow((0.27, 0.26), (0.27, 0.26), 0.0, 1.0)]),
        '9' => (0.54, vec![bow((0.27, 0.7), (0.27, 0.3), 0.0, 1.0), line(&[(0.53, 0.64), (0.16, 0.0)])]),
        ':' => (0.0, vec![line(&[(0.0, 0.68), (0.0, 0.76)]), line(&[(0.0, 0.22), (0.0, 0.3)])]),
        '.' => (0.0, vec![line(&[(0.0, 0.0), (0.0, 0.06)])]),
        ',' => (0.02, vec![line(&[(0.02, 0.04), (0.0, -0.16)])]),
        '°' => (0.2, vec![bow((0.1, 0.88), (0.1, 0.12), 0.0, 1.0)]),
        '+' => (0.44, vec![line(&[(0.0, 0.46), (0.44, 0.46)]), line(&[(0.22, 0.24), (0.22, 0.68)])]),
        '/' => (0.4, vec![line(&[(0.0, -0.06), (0.4, 1.06)])]),
        '-' => (0.36, vec![line(&[(0.0, 0.48), (0.36, 0.48)])]),
        '\'' => (0.0, vec![line(&[(0.0, 1.0), (0.0, 0.78)])]),
        _ => (0.3, Vec::new()),
    }
}
/// Pale paint for letters on a dark board.
pub const CHALK: [u8; 4] = [234, 230, 218, 60];
/// A word painted on a board that faces +z, its letters `h` tall and centred over the origin.
pub fn sign(word: &str, h: f32, ink: [u8; 4]) -> Mesh {
    script(word, h, ink, |p| v3(p.x, p.y, 0.0))
}
/// Lettering laid on any surface; `on` places points measured in metres from the middle of the base line.
pub fn script(word: &str, h: f32, ink: [u8; 4], on: impl Fn(V2) -> V3) -> Mesh {
    let mut m = Mesh::default();
    let gap = 0.26;
    let wide = word.chars().map(|c| strokes(c).0 + gap).sum::<f32>() - gap;
    let mut at = -wide * 0.5;
    for c in word.chars() {
        let (w, lines) = strokes(c);
        for l in lines {
            for (a, b) in l.iter().zip(l.iter().skip(1)) {
                let d = (*b - *a).norm() * 0.075;
                let (a, b, n) = (*a - d + v2(at, 0.0), *b + d + v2(at, 0.0), d.perp());
                m.quad(tex::FLAT, [a - n, b - n, b + n, a + n].map(|p| on(p * h)), [[0.0; 2]; 4], ink);
            }
        }
        at += w + gap;
    }
    m
}
/// A word across the breast and the back of a vest, measured from the chest joint.
pub fn badge(word: &str, body: Option<&Body>, tape: bool) -> Mesh {
    let mut m = Mesh::default();
    let gap = 0.24;
    let wide = word.chars().map(|c| strokes(c).0 + gap).sum::<f32>() - gap;
    // Without tape it is the number on a football shirt, large on the back.
    let rows = if tape { [(-1.0f32, 0.2, 0.05, 0.052), (1.0, 0.25, 0.08, 0.052)] } else { [(-1.0, 0.2, 0.06, 0.075), (1.0, 0.26, -0.07, 0.2)] };
    for (side, room, y, tall) in rows {
        let h = (room / wide).min(tall);
        let on = |p: V2| {
            let x = (p.x - wide * 0.5) * h;
            let y = y + p.y * h;
            v3(side * x, y, side * (body.map_or(0.15, |b| b.girth(side * x, y, side)) + if tape { 0.007 } else { 0.013 }))
        };
        // Reflecting tape above and below.
        for row in [-0.75, 1.75].into_iter().filter(|_| tape) {
            for k in 0..12 {
                let [a, b] = [k, k + 1].map(|k| wide * (k as f32 / 12.0));
                m.quad(tex::FLAT, [v2(a, row - 0.13), v2(a, row + 0.13), v2(b, row + 0.13), v2(b, row - 0.13)].map(on), [[0.0; 2]; 4], [206, 212, 216, 235]);
            }
        }
        let mut at = 0.0;
        for c in word.chars() {
            let (w, lines) = strokes(c);
            for l in lines {
                for (a, b) in l.iter().zip(l.iter().skip(1)) {
                    let d = (*b - *a).norm() * 0.085;
                    let (a, b, n) = (*a - d + v2(at, 0.0), *b + d + v2(at, 0.0), d.perp());
                    m.quad(tex::FLAT, [a + n, b + n, b - n, a - n].map(on), [[0.0; 2]; 4], [226, 230, 234, 120]);
                    m.quad(tex::FLAT, [a - n, b - n, b + n, a + n].map(on), [[0.0; 2]; 4], [226, 230, 234, 120]);
                }
            }
            at += w + gap;
        }
    }
    m
}
fn duty() -> Mesh {
    let [mut m, ..] = hats();
    let crest = |y: f32, z: f32| Xf::axis(v3(1.0, 0.0, 0.0), 0.32).then(Xf::at(v3(0.0, y, z)));
    soft(&mut m, tex::FLAT, crest(-0.047, -0.1015), v3(0.0165, 0.0185, 0.004), 0.004, [222, 176, 74, 230]);
    soft(&mut m, tex::FLAT, crest(-0.047, -0.1045), v3(0.0105, 0.0125, 0.004), 0.004, [176, 32, 34, 210]);
    m
}
pub fn hats() -> [Mesh; 3] {
    let c = v3(0.0, -0.076, 0.008);
    let mut cap = Mesh::default();
    dome(&mut cap, c, v3(0.09, 0.092, 0.11), 0.0, 0.0, true);
    peak(&mut cap, c + v3(0.0, 0.004, 0.0), 0.088, 0.107, 0.075, 0.016, 0.95);
    soft(&mut cap, tex::FABRIC, Xf::at(c + UP * 0.092), v3(0.008, 0.004, 0.008), 0.004, CLOTH);
    let mut beanie = Mesh::default();
    dome(&mut beanie, c + UP * 0.002, v3(0.09, 0.1, 0.11), -0.1, 0.4, true);
    let ring = |y: f32, k: f32| (0..=28).map(|j| j as f32 / 28.0 * TAU).map(move |b| c + v3(b.sin() * 0.0915 * k, y, -b.cos() * 0.112 * k)).collect::<Vec<V3>>();
    for (lo, hi) in [(ring(-0.016, 1.02), ring(0.0, 1.05)), (ring(0.0, 1.05), ring(0.022, 1.05)), (ring(0.022, 1.05), ring(0.03, 0.99))] {
        for (l, h) in lo.windows(2).zip(hi.windows(2)) {
            beanie.quad(tex::FABRIC, [l.at(0), h.at(0), h.at(1), l.at(1)], [[0.0; 2]; 4], CLOTH);
        }
    }
    let mut flat = Mesh::default();
    dome(&mut flat, c + v3(0.0, 0.004, -0.006), v3(0.096, 0.074, 0.122), 0.0, -0.9, true);
    peak(&mut flat, c + v3(0.0, 0.004, -0.008), 0.085, 0.112, 0.04, 0.012, 0.8);
    [cap, beanie, flat].map(|m| smooth_normals(&m, 0.7))
}
pub fn glasses() -> [(Mesh, Mesh); 2] {
    [(0.027, 0.021, 0.0024, [16, 18, 22, 250]), (0.0225, 0.0195, 0.0014, [0, 0, 0, 0])].map(|(w, h, r, lens)| {
        let (mut frame, mut glass) = (Mesh::default(), Mesh::default());
        for s in [-1.0f32, 1.0] {
            let c = v3(s * 0.0325, -0.13, -0.092);
            let at = |a: f32| {
                // Squarer than an ellipse, and wrapped a little round the face.
                let q = |v: f32| v.signum() * v.abs().powf(0.72);
                let x = q(a.cos()) * w;
                c + v3(x, q(a.sin()) * h - 0.002, (x * s).max(0.0) * 0.22)
            };
            let rim: Vec<(V3, f32)> = (0..=22).map(|k| (at(k as f32 / 22.0 * TAU), r)).collect();
            frame.tube(tex::FLAT, &rim, 6, CLOTH, false);
            let hinge = c + v3(s * (w + 0.001), 0.006, w * 0.22);
            frame.tube(tex::FLAT, &[(hinge, r), (v3(s * 0.076, -0.121, -0.06), r), (v3(s * 0.08, -0.12, 0.004), r), (v3(s * 0.078, -0.14, 0.022), r * 0.8)], 6, CLOTH, true);
            if lens.at(3) > 0 {
                for k in 0..22 {
                    let (a, b) = (at(k as f32 / 22.0 * TAU), at((k + 1) as f32 / 22.0 * TAU));
                    glass.quad(tex::FLAT, [c, b, a, c], [[0.0; 2]; 4], lens);
                    glass.quad(tex::FLAT, [c, a, b, c], [[0.0; 2]; 4], lens);
                }
            }
        }
        frame.tube(tex::FLAT, &[(v3(-0.0065, -0.123, -0.093), r), (v3(0.0, -0.121, -0.095), r), (v3(0.0065, -0.123, -0.093), r)], 6, CLOTH, true);
        if lens.at(3) == 0 {
            // Clear lenses show only as the pads that hold them.
            for s in [-1.0, 1.0] {
                soft(&mut glass, tex::FLAT, Xf::at(v3(s * 0.0085, -0.134, -0.088)), v3(0.0012, 0.004, 0.002), 0.001, WHITE);
            }
        }
        (frame, glass)
    })
}
impl Extras {
    pub fn new(officer: Option<&Body>) -> Self {
        let up = |m: Mesh| Rc::new(m.upload());
        Self {
            hats: hats().map(up),
            badges: ["POLİS", "JANDARMA", "LODOS", "KARAYEL", "ÜÇ KIYI", "KEHRİBAR", "TRAFİK", "SAĞLIK", "ÇEKİCİ", "BOZKIR", "BAĞLAR", "TAŞKIRAN", "EŞİK"].map(|t| up(badge(t, officer, true))),
            duty: up(duty()),
            glasses: glasses().map(|(a, b)| (up(a), up(b))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closet_survives_saving() {
        let mut c = Closet::default();
        for k in [18, 24, 32, 36, 40] {
            put(&mut c.owned, k, true);
            c.put_on(k);
        }
        let [owned, on] = c.save().map(|s| s.split(' ').filter_map(|v| v.parse().ok()).collect::<Vec<f32>>());
        assert_eq!(Closet::read(&owned, &on), c);
        put(&mut c.owned, 3, false);
        let sold: Vec<f32> = c.save()[0].split(' ').filter_map(|v| v.parse().ok()).collect();
        assert!(!Closet::read(&sold, &on).owned[3]);
        // Nothing worn that is not owned, and never without trousers.
        let d = Closet::read(&[], &[19.0, 0.0, 99.0, 0.0, 41.0]);
        assert_eq!(d, Closet::default());
        // An old game still in the first outfit changes over; any other choice is kept.
        let first: [f32; 5] = std::array::from_fn(|i| i as f32);
        assert_eq!(Closet::read(&first, &[1.0, 2.0, 3.0, 0.0, 0.0]).on, FRESH);
        assert_eq!(Closet::read(&first, &[4.0, 2.0, 3.0, 0.0, 0.0]).worn(Slot::Top).map(|g| g.make), Some(TEE));
    }
    #[test]
    fn every_slot_has_something_to_buy() {
        for (slot, _) in SLOTS {
            assert!(Closet::of(slot).count() >= 4);
        }
    }
}
