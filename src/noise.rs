use crate::math::{Vec2, lerp, vec2};

#[inline]
pub fn hash32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    hash32((x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f))
}

#[inline]
pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    hash32(hash2(x, y, seed) ^ (z as u32).wrapping_mul(0x9e37_79b9))
}

#[inline]
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn grad2(h: u32, x: f32, y: f32) -> f32 {
    match h & 7 {
        0 => x + y,
        1 => x - y,
        2 => -x + y,
        3 => -x - y,
        4 => x,
        5 => -x,
        6 => y,
        _ => -y,
    }
}

/// Gradient noise in roughly [-1, 1].
pub fn perlin2(p: Vec2, seed: u32) -> f32 {
    let xf = p.x.floor();
    let yf = p.y.floor();
    let xi = xf as i32;
    let yi = yf as i32;
    let fx = p.x - xf;
    let fy = p.y - yf;
    let u = fade(fx);
    let v = fade(fy);
    let a = grad2(hash2(xi, yi, seed), fx, fy);
    let b = grad2(hash2(xi + 1, yi, seed), fx - 1.0, fy);
    let c = grad2(hash2(xi, yi + 1, seed), fx, fy - 1.0);
    let d = grad2(hash2(xi + 1, yi + 1, seed), fx - 1.0, fy - 1.0);
    lerp(lerp(a, b, u), lerp(c, d, u), v) * std::f32::consts::FRAC_1_SQRT_2
}

/// Value noise in [0, 1].
pub fn value2(p: Vec2, seed: u32) -> f32 {
    let xf = p.x.floor();
    let yf = p.y.floor();
    let xi = xf as i32;
    let yi = yf as i32;
    let u = fade(p.x - xf);
    let v = fade(p.y - yf);
    let a = unit(hash2(xi, yi, seed));
    let b = unit(hash2(xi + 1, yi, seed));
    let c = unit(hash2(xi, yi + 1, seed));
    let d = unit(hash2(xi + 1, yi + 1, seed));
    lerp(lerp(a, b, u), lerp(c, d, u), v)
}

/// Fractal sum of gradient noise, normalised to roughly [-1, 1].
pub fn fbm2(p: Vec2, octaves: u32, lacunarity: f32, gain: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut norm = 0.0;
    let mut q = p;
    for i in 0..octaves {
        sum += perlin2(q, seed.wrapping_add(i.wrapping_mul(1013))) * amp;
        norm += amp;
        amp *= gain;
        q = vec2(q.x * lacunarity + 17.31, q.y * lacunarity - 9.17);
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// Ridged multifractal in [0, 1], for mountain crests.
pub fn ridged2(p: Vec2, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut weight = 1.0;
    let mut q = p;
    let mut norm = 0.0;
    for i in 0..octaves {
        let n = 1.0 - perlin2(q, seed.wrapping_add(i.wrapping_mul(7919))).abs();
        let n = n * n * weight;
        weight = (n * 2.0).clamp(0.0, 1.0);
        sum += n * amp;
        norm += amp;
        amp *= 0.5;
        q = vec2(q.x * 2.03 + 3.1, q.y * 2.03 - 1.7);
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// Distance to the nearest jittered feature point, plus that cell's hash.
pub fn worley2(p: Vec2, seed: u32) -> (f32, u32) {
    let xi = p.x.floor() as i32;
    let yi = p.y.floor() as i32;
    let mut best = f32::MAX;
    let mut id = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let h = hash2(xi + dx, yi + dy, seed);
            let fp = vec2((xi + dx) as f32 + unit(h), (yi + dy) as f32 + unit(hash32(h)));
            let d = (fp - p).length_sq();
            if d < best {
                best = d;
                id = h;
            }
        }
    }
    (best.sqrt(), id)
}

/// Small deterministic PRNG (PCG32).
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
    inc: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng { state: 0, inc: (seed << 1) | 1 };
        r.next_u32();
        r.state = r.state.wrapping_add(seed ^ 0x853c_49e6_748f_ea9b);
        r.next_u32();
        r
    }

    pub fn from_parts(a: u32, b: u32) -> Rng {
        Rng::new((u64::from(a) << 32) | u64::from(b))
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    pub fn f32(&mut self) -> f32 {
        unit(self.next_u32())
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    /// Uniform integer in [lo, hi); returns `lo` when the range is empty.
    pub fn range_i(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        let span = (hi as i64 - lo as i64) as u64;
        lo + (u64::from(self.next_u32()) % span) as i32
    }

    pub fn index(&mut self, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        (self.next_u32() as usize) % len
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let i = self.index(items.len());
        items.get(i)
    }

    pub fn normal(&mut self) -> f32 {
        let u1 = self.f32().max(1e-7);
        let u2 = self.f32();
        (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_ranges() {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for i in 0..4000 {
            let p = vec2(i as f32 * 0.137, i as f32 * 0.071);
            let v = fbm2(p, 5, 2.0, 0.5, 7);
            lo = lo.min(v);
            hi = hi.max(v);
            let r = ridged2(p, 4, 3);
            assert!((0.0..=1.0).contains(&r));
        }
        assert!(lo >= -1.0 && hi <= 1.0 && hi - lo > 0.3);
    }

    #[test]
    fn rng_deterministic() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
        let mut c = Rng::new(1);
        for _ in 0..1000 {
            let v = c.range_i(-3, 5);
            assert!((-3..5).contains(&v));
        }
    }
}
