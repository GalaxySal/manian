use crate::noise::{hash2, unit};

pub const NOISE_SIZE: u32 = 256;

fn tile_value(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let fx = x - xi;
    let fy = y - yi;
    let (ix, iy) = (xi as i32, yi as i32);
    let h = |a: i32, b: i32| unit(hash2(a.rem_euclid(period), b.rem_euclid(period), seed));
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let top = h(ix, iy) + (h(ix + 1, iy) - h(ix, iy)) * sx;
    let bot = h(ix, iy + 1) + (h(ix + 1, iy + 1) - h(ix, iy + 1)) * sx;
    top + (bot - top) * sy
}

fn tile_fbm(u: f32, v: f32, period: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut p = period;
    for o in 0..octaves {
        sum += tile_value(u * p as f32, v * p as f32, p, seed.wrapping_add(o * 977)) * amp;
        norm += amp;
        amp *= 0.5;
        p *= 2;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

fn tile_cells(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let x = u * period as f32;
    let y = v * period as f32;
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let mut best = f32::MAX;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let gx = cx + dx;
            let gy = cy + dy;
            let hx = hash2(gx.rem_euclid(period), gy.rem_euclid(period), seed);
            let px = gx as f32 + unit(hx);
            let py = gy as f32 + unit(hx.rotate_left(13) ^ 0x5bd1_e995);
            let d = (px - x) * (px - x) + (py - y) * (py - y);
            best = best.min(d);
        }
    }
    (1.0 - best.sqrt()).clamp(0.0, 1.0)
}

fn q(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Tileable RGBA detail noise with a full mip chain: R broad blotches, G medium, B fine grain, A cells.
pub fn detail_noise() -> (Vec<u8>, u32) {
    let n = NOISE_SIZE as usize;
    let mut level = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let u = x as f32 / n as f32;
            let v = y as f32 / n as f32;
            let r = tile_fbm(u, v, 4, 5, 11);
            let g = tile_fbm(u, v, 16, 4, 23);
            let b = tile_fbm(u, v, 64, 2, 37) * 0.7 + unit(hash2(x as i32, y as i32, 41)) * 0.3;
            let a = tile_cells(u, v, 16, 53) * 0.7 + tile_fbm(u, v, 32, 2, 61) * 0.3;
            let stretch = |c: f32| (c - 0.5) * 1.8 + 0.5;
            level.extend_from_slice(&[q(stretch(r)), q(stretch(g)), q(stretch(b)), q(a)]);
        }
    }
    let mut data = level.clone();
    let mut size = n;
    let mut levels = 1u32;
    while size > 1 {
        let half = size / 2;
        let mut next = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at = |xx: usize, yy: usize| u32::from(level.get((yy * size + xx) * 4 + c).copied().unwrap_or(0));
                    let s = at(x * 2, y * 2) + at(x * 2 + 1, y * 2) + at(x * 2, y * 2 + 1) + at(x * 2 + 1, y * 2 + 1);
                    next.push(((s + 2) / 4) as u8);
                }
            }
        }
        data.extend_from_slice(&next);
        level = next;
        size = half;
        levels += 1;
    }
    (data, levels)
}
