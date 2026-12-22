//! Procedural material textures: rgb albedo, alpha height (above 0.62 marks glass on facade sheets).
use crate::math::*;

pub const SIZE: usize = 512;
pub const ASPHALT: usize = 0;
pub const PAVING: usize = 1;
pub const COBBLE: usize = 2;
pub const PLASTER: usize = 3;
pub const BRICK: usize = 4;
pub const STONE: usize = 5;
pub const ROOF: usize = 6;
pub const GRASS: usize = 7;
pub const FIELD: usize = 8;
pub const SAND: usize = 9;
pub const ROCK: usize = 10;
pub const CONCRETE: usize = 11;
pub const WOOD: usize = 12;
pub const METAL: usize = 13;
pub const FACADE: usize = 14;
pub const FACADE_OLD: usize = 15;
pub const FACADE_WORK: usize = 16;
pub const SHOP: usize = 17;
pub const LEAF: usize = 18;
pub const BARK: usize = 19;
pub const FLAT: usize = 20;
pub const GLASS: usize = 21;
pub const NOISE: usize = 22;
pub const FABRIC: usize = 23;
pub const TILE: usize = 24;
pub const RAIL: usize = 25;
pub const BLADES: usize = 26;
/// Yellow brick, laid like red brick.
pub const GOLD: usize = 27;
pub const COUNT: usize = 28;
/// Firms' boards, lettered at start-up and appended to the generated set.
pub const LIVERY: usize = COUNT;

type Px = ([f32; 3], f32);

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
fn mul(a: [f32; 3], k: f32) -> [f32; 3] {
    a.map(|v| v * k)
}
fn g(v: f32) -> [f32; 3] {
    [v, v, v]
}

/// Brick-like layout: returns (edge distance 0..1, cell hash).
fn courses(u: f32, v: f32, nx: f32, ny: f32, jitter: f32, seed: u32) -> (f32, u32, f32, f32) {
    let y = v * ny;
    let row = y.floor();
    let shift = if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
    let x = u * nx + shift + jitter * (unit(hash2(row as i32, 7, seed)) - 0.5);
    let col = x.floor();
    let (fx, fy) = (x - col, y - row);
    let e = (fx.min(1.0 - fx) * ny / nx.max(1.0) * (nx / ny).max(1.0)).min(fy.min(1.0 - fy) * (nx / ny).max(1.0) * 0.5);
    (e, hash2((col as i32).rem_euclid(nx as i32), row as i32, seed), fx, fy)
}

fn cellular(u: f32, v: f32, n: i32, seed: u32) -> (f32, f32, u32) {
    let (x, y) = (u * n as f32, v * n as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b, mut id) = (9.0f32, 9.0f32, 0);
    for j in -1..=1 {
        for i in -1..=1 {
            let h = hash2((ix + i).rem_euclid(n), (iy + j).rem_euclid(n), seed);
            let p = v2((ix + i) as f32 + 0.15 + 0.7 * unit(h), (iy + j) as f32 + 0.15 + 0.7 * unit(hash(h)));
            let d = (p - v2(x, y)).len();
            if d < a {
                b = a;
                a = d;
                id = h;
            } else if d < b {
                b = d;
            }
        }
    }
    (a, b, id)
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let ([x, y, z], [p, q, r]) = (a, b);
    [x + p, y + q, z + r]
}
fn window(u: f32, v: f32, h: u32, old: bool) -> Option<Px> {
    let (l, r, t, b) = if old { (0.31, 0.69, 0.16, 0.80) } else { (0.2, 0.8, 0.2, 0.78) };
    if u < l || u > r || v < t || v > b {
        let sill = v > b && v < b + 0.045 && u > l - 0.04 && u < r + 0.04;
        let lintel = v < t && v > t - 0.05 && u > l - 0.03 && u < r + 0.03 && old;
        return (sill || lintel).then_some(([0.8, 0.78, 0.74], 0.58));
    }
    let (x, y) = ((u - l) / (r - l), (v - t) / (b - t));
    let frame = x < 0.055 || x > 0.945 || y < 0.04 || y > 0.96 || (x - 0.5).abs() < 0.03 || (old && (y - 0.3).abs() < 0.018);
    if frame {
        return Some((if h & 7 < 5 { [0.86, 0.86, 0.83] } else { [0.33, 0.22, 0.14] }, 0.3));
    }
    let drawn = unit(hash(h)) * 0.5;
    if h & 3 == 0 && y < drawn + 0.1 {
        return Some((mul([0.72, 0.7, 0.64], 0.86 + 0.14 * (y * 190.0).sin()), 0.4));
    }
    let fold = 0.5 + 0.5 * (x * 60.0 + (y * 3.0).sin()).sin();
    let curtain = if x < 0.24 || x > 0.76 { 0.30 + 0.16 * fold } else { 0.07 };
    let depth = lerp(0.8, 1.35, y);
    Some((mul([curtain, curtain * 1.02, curtain * 1.06], depth), 0.95))
}

fn pixel(kind: usize, u: f32, v: f32) -> Px {
    let n = |f: i32, s: u32| fbm(u * f as f32, v * f as f32, s, 4, f);
    let fine = noise(u * 256.0, v * 256.0, 91, 256);
    match kind {
        ASPHALT => {
            let (a, _, id) = cellular(u, v, 96, 3);
            let stone = (1.0 - a * 1.5).max(0.0) * (0.5 + unit(id) * 0.8);
            let crack = (n(6, 5) - 0.5).abs();
            let c = 0.27 + stone * 0.12 + (n(4, 8) - 0.5) * 0.12 + fine * 0.05;
            let k = if crack < 0.006 { 0.62 } else { 1.0 };
            (mul([1.0, 0.99, 0.97], c * k), 0.25 + stone * 0.3 * k)
        }
        PAVING => {
            let (e, id, ..) = courses(u, v, 5.0, 5.0, 0.0, 11);
            let gap = smooth(0.0, 0.05, e);
            let c = 0.52 + unit(id) * 0.12 + (n(8, 2) - 0.5) * 0.18 + fine * 0.04;
            (mul([1.0, 0.97, 0.92], c * (0.5 + 0.5 * gap)), gap * 0.4 + fine * 0.06)
        }
        COBBLE => {
            let (a, b, id) = cellular(u, v, 14, 21);
            let gap = smooth(0.02, 0.26, b - a);
            let c = 0.3 + unit(id) * 0.2 + fine * 0.07;
            (mix(g(0.17), mul([1.0, 0.97, 0.93], c), gap), gap * 0.5)
        }
        PLASTER => {
            let streak = fbm(u * 24.0, v * 3.0, 14, 3, 24);
            let c = 0.86 + (n(5, 1) - 0.5) * 0.1 + (streak - 0.5) * 0.05 + (fine - 0.5) * 0.06;
            (g(c.min(1.0)), 0.3 + fine * 0.1 + n(20, 4) * 0.15)
        }
        BRICK | GOLD => {
            let (e, id, ..) = courses(u, v, 8.0, 24.0, 0.0, 31);
            let m = smooth(0.02, 0.12, e);
            let k = 0.75 + unit(id) * 0.45 + (fine - 0.5) * 0.2;
            (mix([0.66, 0.63, 0.57], mul(if kind == GOLD { [0.6, 0.42, 0.22] } else { [0.56, 0.29, 0.2] }, k), m), m * 0.4 + fine * 0.05)
        }
        STONE => {
            let (e, id, ..) = courses(u, v, 5.0, 10.0, 0.5, 41);
            let m = smooth(0.0, 0.1, e + (n(24, 6) - 0.5) * 0.06);
            let k = 0.66 + unit(id) * 0.24 + (n(16, 9) - 0.5) * 0.3 + (fine - 0.5) * 0.08;
            (mix([0.42, 0.39, 0.33], mul([0.96, 0.88, 0.74], k), m), m * 0.42 + n(30, 3) * 0.12)
        }
        ROOF => {
            let (x, y) = (u * 14.0, v * 10.0);
            let id = hash2(x.floor() as i32, y.floor() as i32, 51);
            let (fx, fy) = (x.fract(), y.fract());
            let round = (fx * PI).sin();
            let shade = 0.5 + 0.5 * round;
            let lip = if fy > 0.9 { 0.55 } else { 0.85 + fy * 0.15 };
            let k = shade * lip * (0.75 + unit(id) * 0.45);
            (mix(mul([0.72, 0.36, 0.22], k), mul([0.5, 0.42, 0.32], k), n(6, 3) * 0.6), round * 0.45 * lip)
        }
        GRASS => {
            let blade = fbm(u * 90.0, v * 90.0, 61, 3, 90);
            let clump = n(9, 62);
            let c = 0.42 + blade * 0.5;
            (mix(mul([0.36, 0.44, 0.2], c), mul([0.52, 0.5, 0.27], c), clump), blade * 0.55)
        }
        FIELD => {
            let row = (v * TAU * 16.0 + n(6, 71) * 1.5).sin() * 0.5 + 0.5;
            let c = 0.4 + n(40, 72) * 0.45;
            (mix(mul([0.5, 0.36, 0.24], c), mul([0.72, 0.62, 0.32], c + 0.2), row), row * 0.4 + fine * 0.1)
        }
        SAND => {
            let ripple = (v * TAU * 20.0 + n(5, 81) * 9.0).sin() * 0.5 + 0.5;
            let c = 0.76 + (fine - 0.5) * 0.2 + ripple * 0.06 + (n(8, 82) - 0.5) * 0.15;
            (mul([0.96, 0.86, 0.66], c), ripple * 0.2 + fine * 0.12)
        }
        ROCK => {
            let r = 1.0 - (fbm(u * 6.0, v * 12.0, 92, 5, 6) - 0.5).abs() * 2.0;
            let (a, b, _) = cellular(u, v, 7, 93);
            let c = 0.28 + r * 0.36 * smooth(0.0, 0.12, b - a) + (fine - 0.5) * 0.12;
            (mul([1.0, 0.95, 0.87], c), r * 0.55)
        }
        CONCRETE => {
            let joint = (u * 2.0).fract().min((v * 2.0).fract());
            let j = if joint < 0.012 { 0.6 } else { 1.0 };
            let c = 0.62 + (n(7, 101) - 0.5) * 0.22 + (fbm(u * 30.0, v * 2.0, 102, 3, 30) - 0.5) * 0.14 + (fine - 0.5) * 0.06;
            (mul([1.0, 0.985, 0.95], c * j), 0.35 * j + fine * 0.05)
        }
        WOOD => {
            let plank = (u * 6.0).floor();
            let e = (u * 6.0).fract();
            let grain = fbm(u * 96.0, v * 4.0 + plank * 3.7, 111, 4, 96);
            let c = (0.55 + unit(hash(plank as u32 + 5)) * 0.16 + (grain - 0.5) * 0.34) * if e < 0.03 { 0.4 } else { 1.0 };
            (mul([0.94, 0.74, 0.55], c), grain * 0.2)
        }
        METAL => {
            let rib = (v * 24.0).fract();
            let c = 0.62 + 0.25 * (rib * PI).sin() + (n(8, 121) - 0.5) * 0.16;
            (g(c), 0.2 + 0.35 * (rib * PI).sin())
        }
        FACADE | FACADE_OLD | FACADE_WORK => {
            let (x, y) = ((u * 2.0).fract(), (v * 2.0).fract());
            let id = hash2((u * 2.0) as i32, (v * 2.0) as i32, 131 + kind as u32);
            if kind == FACADE_WORK {
                let band = y > 0.22 && y < 0.74;
                if band {
                    let m = (x * 4.0).fract();
                    if !(0.06..=0.94).contains(&m) || (y - 0.45).abs() < 0.012 {
                        return (g(0.3), 0.3);
                    }
                    let c = 0.08 + unit(hash(id ^ (x * 4.0) as u32)) * 0.12;
                    return ([c, c * 1.1, c * 1.2], 0.95);
                }
                let c = 0.74 + (n(9, 8) - 0.5) * 0.16;
                return (g(c), 0.35);
            }
            window(x, y, id, kind == FACADE_OLD).unwrap_or_else(|| {
                let stain = if y > 0.8 { (fbm(u * 30.0, v * 4.0, 15, 3, 30) - 0.4).max(0.0) * 0.4 } else { 0.0 };
                (g(0.86 + (n(6, 1) - 0.5) * 0.16 - stain + (fine - 0.5) * 0.05), 0.32 + fine * 0.08)
            })
        }
        SHOP => {
            if v < 0.2 {
                let e = v < 0.02 || v > 0.18;
                return (g(if e { 0.45 } else { 0.95 }), 0.3);
            }
            if v > 0.88 {
                return (mul([0.42, 0.4, 0.38], 0.8 + fine * 0.3), 0.3);
            }
            let m = (u * 4.0).fract();
            if !(0.03..=0.97).contains(&m) || v > 0.86 {
                return (g(0.22), 0.3);
            }
            let glare = smooth(0.55, 0.75, n(3, 3)) * 0.05 + 0.06 * (0.86 - v);
            let dim = |k: f32| mul([1.0, 0.95, 0.86], k + glare);
            let far = {
                let slot = (u * 34.0).floor() as i32;
                let row = (v * 9.0).floor() as i32;
                let h = hash2(slot, row, 151);
                let y = (v * 9.0).fract();
                if v < 0.36 || v > 0.7 || y > 0.88 {
                    0.045
                } else if !h.is_multiple_of(3) && y > 0.35 + 0.35 * unit(h) {
                    0.07 + 0.09 * unit(hash(h))
                } else {
                    0.03
                }
            };
            let bulb = v2((u * 6.0).fract() / 6.0 - 1.0 / 12.0, v - 0.3).len();
            let mut c = if bulb < 0.012 { [1.0, 0.82, 0.55] } else { add3(dim(far), mul([0.5, 0.36, 0.2], smooth(0.13, 0.0, bulb) * 0.3)) };
            let step = if v > 0.78 { 0.86 } else { 0.78 };
            let slots = if v > 0.78 { 11.0 } else { 15.0 };
            let item = hash2((u * slots) as i32, slots as i32, 157);
            let x = (u * slots).fract() - 0.5;
            let (half, tall) = (0.2 + 0.24 * unit(item), 0.035 + 0.07 * unit(hash(item)));
            let y = (step - v) / tall;
            let shape = match item % 3 {
                0 => x.abs() < half && y < 1.0,
                1 => (x / half).powi(2) + (y * 2.0 - 1.0).powi(2) < 1.0,
                _ => x.abs() < half * (1.0 - y * 0.55) && y < 1.0,
            };
            if shape && y > 0.0 && !item.is_multiple_of(7) {
                let tone = [[0.66, 0.58, 0.44], [0.42, 0.24, 0.16], [0.3, 0.34, 0.24], [0.56, 0.3, 0.2], [0.68, 0.66, 0.6], [0.24, 0.3, 0.38]].at(hash(item ^ 5) as usize % 6);
                c = mul(tone, 0.34 + 0.42 * (1.0 - (x / half - 0.3).powi(2)).max(0.0));
            } else if v > step - 0.004 && v < step + 0.012 {
                c = g(0.4);
            }
            (mul(c, 0.8), 0.95)
        }
        LEAF => {
            let (mut best, mut shade) = (0.0f32, 0.0f32);
            let n = 19;
            let (x, y) = (u * n as f32, v * n as f32);
            for j in -1..=1 {
                for i in -1..=1 {
                    let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
                    let h = hash2(cx, cy, 161);
                    let c = v2(cx as f32 + unit(h), cy as f32 + unit(hash(h)));
                    let rim = (v2(c.x / n as f32 - 0.5, c.y / n as f32 - 0.5)).len();
                    if rim > 0.44 + 0.05 * unit(h >> 4) {
                        continue;
                    }
                    let (s, co) = (unit(hash(h ^ 77)) * TAU).sin_cos();
                    let d = v2(x, y) - c;
                    let (a, b) = (d.x * co + d.y * s, d.y * co - d.x * s);
                    let l = 1.0 - (a * a / 0.62 + b * b / 0.14);
                    if l > 0.0 && l > best {
                        best = l;
                        shade = 0.55 + 0.55 * unit(h >> 2) - (b.abs() < 0.03) as u32 as f32 * 0.12;
                    }
                }
            }
            (mul([0.92, 1.0, 0.72], shade.max(0.5)), if best > 0.0 { 1.0 } else { 0.0 })
        }
        BLADES => {
            let mut hit = 0.0f32;
            for k in 0..34 {
                let h = hash(k * 31 + 7);
                let (x0, lean, tall) = (0.06 + 0.88 * unit(h), (unit(hash(h)) - 0.5) * 0.5, 0.35 + 0.62 * unit(hash(h ^ 3)));
                let t = (1.0 - v) / tall;
                if t < 1.0 && (u - x0 - lean * t * t).abs() < 0.013 * (1.0 - t * 0.85) {
                    hit = hit.max(0.6 + 0.4 * t);
                }
            }
            (mul([0.95, 0.98, 0.6], hit.max(0.5)), if hit > 0.0 { 1.0 } else { 0.0 })
        }
        RAIL => {
            let x = (u * 8.0).fract() - 0.5;
            let curl = ((v2(x, (v * 8.0).fract() - 0.5)).len() - 0.3).abs() < 0.07 && (0.4..0.63).contains(&v);
            let on = x.abs() < 0.09 || curl || v < 0.05 || v > 0.94;
            (g(0.95), if on { 1.0 } else { 0.0 })
        }
        BARK => {
            let r = fbm(u * 18.0, v * 5.0, 171, 4, 18);
            (mul([0.52, 0.44, 0.35], 0.45 + r * 0.9), r * 0.6)
        }
        GLASS => ([0.09, 0.11, 0.12], 0.95),
        NOISE => ([n(8, 181), n(8, 182), n(8, 183)], n(16, 184)),
        FABRIC => {
            // No regular weave: evenly spaced threads turn into waves once they are smaller than a pixel.
            let nap = n(64, 193) - 0.5;
            (g(0.86 + nap * 0.05 + (n(5, 191) - 0.5) * 0.07), 0.29 + nap * 0.05)
        }
        TILE => {
            let (e, id, ..) = courses(u, v, 8.0, 8.0, 0.0, 201);
            let e = if ((v * 8.0) as i32) % 2 == 1 { ((u * 8.0 + 0.5).fract() - 0.5).abs().min(e.max(0.03)) } else { e };
            let m = smooth(0.0, 0.03, e);
            (g(lerp(0.6, 0.9 + unit(id) * 0.06, m)), m * 0.3)
        }
        _ => (g(1.0), 0.3),
    }
}

pub fn generate(kind: usize) -> (Vec<u8>, u32) {
    let mut out = Vec::with_capacity(SIZE * SIZE * 6);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (c, a) = pixel(kind, (x as f32 + 0.5) / SIZE as f32, (y as f32 + 0.5) / SIZE as f32);
            for v in c {
                out.push((v.clamp(0.0, 1.0) * 255.0) as u8);
            }
            out.push((a.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    finish(out, kind == LEAF || kind == RAIL || kind == BLADES)
}
/// Adds the smaller levels to a `SIZE` square picture and packs it; `thin` keeps cut-out leaves from vanishing.
pub fn finish(mut out: Vec<u8>, thin: bool) -> (Vec<u8>, u32) {
    let (mut start, mut size, mut mips) = (0, SIZE, 1);
    while size > 1 {
        let half = size / 2;
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let p = |dx: usize, dy: usize| u32::from(out.at(start + ((y * 2 + dy) * size + x * 2 + dx) * 4 + c));
                    let mut v = (p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1) + 2) / 4;
                    if thin && c == 3 {
                        v = (v * 115 / 100).min(255);
                    }
                    out.push(v as u8);
                }
            }
        }
        start += size * size * 4;
        size = half;
        mips += 1;
    }
    (compress(&out), mips)
}

/// Packs a mip chain into DXT5 blocks: a quarter of the memory traffic on slow video memory.
fn compress(px: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(px.len() / 4 + 64);
    let (mut start, mut size) = (0, SIZE);
    while size > 0 {
        for y in (0..size).step_by(4) {
            for x in (0..size).step_by(4) {
                let texel = |k: usize| {
                    let at = start + ((y + k / 4).min(size - 1) * size + (x + k % 4).min(size - 1)) * 4;
                    [0, 1, 2, 3].map(|c| i32::from(px.at(at + c)))
                };
                block(&std::array::from_fn(texel), &mut out);
            }
        }
        start += size * size * 4;
        size /= 2;
    }
    out
}
fn block(t: &[[i32; 4]; 16], out: &mut Vec<u8>) {
    let (mut lo, mut hi) = ([255i32; 4], [0i32; 4]);
    for p in t {
        lo = [0, 1, 2, 3].map(|c| lo.at(c).min(p.at(c)));
        hi = [0, 1, 2, 3].map(|c| hi.at(c).max(p.at(c)));
    }
    let (a0, a1) = (hi[3], lo[3]);
    let mut bits = 0u64;
    if a0 > a1 {
        for (k, p) in t.iter().enumerate() {
            let step = ((a0 - p[3]) * 14 + (a0 - a1)) / ((a0 - a1) * 2);
            let code = match step {
                0 => 0,
                7 => 1,
                s => s as u64 + 1,
            };
            bits |= code << (k * 3);
        }
    }
    out.extend([a0 as u8, a1 as u8]);
    out.extend(bits.to_le_bytes().iter().take(6));
    // Red and blue may fall while green rises; follow the diagonal the texels lie on.
    let mid = [0, 1, 2].map(|c| (lo.at(c) + hi.at(c)) / 2);
    for c in [0usize, 2] {
        let lean: i32 = t.iter().map(|p| (p.at(c) - mid.at(c)) * (p[1] - mid[1])).sum();
        if lean < 0 {
            let (l, h) = (lo.at(c), hi.at(c));
            put(&mut lo, c, h);
            put(&mut hi, c, l);
        }
    }
    let pack = |c: [i32; 4]| ((c[0] * 31 + 127) / 255) << 11 | ((c[1] * 63 + 127) / 255) << 5 | ((c[2] * 31 + 127) / 255);
    let open = |v: i32| [(v >> 11) * 255 / 31, (v >> 5 & 63) * 255 / 63, (v & 31) * 255 / 31];
    let (c0, c1) = (pack(hi), pack(lo));
    let (p0, p1) = (open(c0), open(c1));
    let ramp = [p0, p1, [0, 1, 2].map(|c| (p0.at(c) * 2 + p1.at(c)) / 3), [0, 1, 2].map(|c| (p0.at(c) + p1.at(c) * 2) / 3)];
    let mut codes = 0u32;
    for (k, p) in t.iter().enumerate() {
        let off = |r: &[i32; 3]| (0..3).map(|c| (r.at(c) - p.at(c)).pow(2)).sum::<i32>();
        let best = ramp.iter().enumerate().min_by_key(|r| off(r.1)).map_or(0, |r| r.0);
        codes |= (best as u32) << (k * 2);
    }
    out.extend((c0 as u16).to_le_bytes());
    out.extend((c1 as u16).to_le_bytes());
    out.extend(codes.to_le_bytes());
}

pub fn generate_all() -> Vec<(Vec<u8>, u32)> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![(Vec::new(), 0); COUNT]);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= COUNT {
                        break;
                    }
                    let t = generate(k);
                    if let Ok(mut d) = done.lock() {
                        put(&mut d, k, t);
                    }
                }
            });
        }
    });
    done.into_inner().unwrap_or_default()
}
