#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

#[inline]
pub fn hash64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[inline]
pub fn hash2(seed: u64, x: i32, y: i32) -> u64 {
    hash64(seed ^ hash64((x as u32 as u64) | ((y as u32 as u64) << 32)))
}

#[inline]
pub fn hash3(seed: u64, x: i32, y: i32, z: i32) -> u64 {
    hash64(hash2(seed, x, y) ^ (z as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

#[inline]
pub fn hash_to_unit(h: u64) -> f32 {
    ((h >> 40) as f32) * (1.0 / 16_777_216.0)
}

pub fn hash_str(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng { state: hash64(seed.wrapping_add(0x9e37_79b9_7f4a_7c15)) | 1 }
    }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        hash64(self.state)
    }
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }
    pub fn f32(&mut self) -> f32 {
        hash_to_unit(self.next_u64())
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    pub fn range_i(&mut self, lo: i32, hi_inclusive: i32) -> i32 {
        if hi_inclusive <= lo {
            return lo;
        }
        let span = (i64::from(hi_inclusive) - i64::from(lo) + 1) as u64;
        lo.wrapping_add((self.next_u64() % span) as i32)
    }
    pub fn index(&mut self, len: usize) -> usize {
        if len == 0 { 0 } else { (self.next_u64() % len as u64) as usize }
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let i = self.index(items.len());
        items.get(i)
    }
    pub fn signed(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }
    pub fn fork(&mut self, salt: u64) -> Rng {
        Rng::new(self.next_u64() ^ salt)
    }
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn grad2(h: u64, x: f32, y: f32) -> f32 {
    let a = hash_to_unit(h) * std::f32::consts::TAU;
    let (s, c) = a.sin_cos();
    c * x + s * y
}

pub fn perlin2(seed: u64, x: f32, y: f32) -> f32 {
    let xf = x.floor();
    let yf = y.floor();
    let xi = xf as i32;
    let yi = yf as i32;
    let tx = x - xf;
    let ty = y - yf;
    let n00 = grad2(hash2(seed, xi, yi), tx, ty);
    let n10 = grad2(hash2(seed, xi.wrapping_add(1), yi), tx - 1.0, ty);
    let n01 = grad2(hash2(seed, xi, yi.wrapping_add(1)), tx, ty - 1.0);
    let n11 = grad2(hash2(seed, xi.wrapping_add(1), yi.wrapping_add(1)), tx - 1.0, ty - 1.0);
    let u = fade(tx);
    let v = fade(ty);
    let a = n00 + (n10 - n00) * u;
    let b = n01 + (n11 - n01) * u;
    (a + (b - a) * v) * std::f32::consts::SQRT_2
}

pub fn value2(seed: u64, x: f32, y: f32) -> f32 {
    let xf = x.floor();
    let yf = y.floor();
    let xi = xf as i32;
    let yi = yf as i32;
    let u = fade(x - xf);
    let v = fade(y - yf);
    let h = |dx: i32, dy: i32| hash_to_unit(hash2(seed, xi.wrapping_add(dx), yi.wrapping_add(dy)));
    let a = h(0, 0) + (h(1, 0) - h(0, 0)) * u;
    let b = h(0, 1) + (h(1, 1) - h(0, 1)) * u;
    a + (b - a) * v
}

pub fn fbm2(seed: u64, x: f32, y: f32, octaves: u32, lacunarity: f32, gain: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut freq = 1.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += perlin2(seed.wrapping_add(u64::from(o).wrapping_mul(0x632b_e59b_d9b4_e019)), x * freq, y * freq) * amp;
        norm += amp;
        amp *= gain;
        freq *= lacunarity;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

pub fn ridged2(seed: u64, x: f32, y: f32, octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut prev = 1.0;
    for o in 0..octaves {
        let n = 1.0 - perlin2(seed.wrapping_add(u64::from(o).wrapping_mul(0x2545_f491_4f6c_dd1d)), x * freq, y * freq).abs();
        let n = n * n;
        sum += n * amp * prev;
        prev = n;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum
}

pub fn worley2(seed: u64, x: f32, y: f32) -> (f32, f32) {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let mut d1 = f32::MAX;
    let mut d2 = f32::MAX;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = xi.wrapping_add(dx);
            let cy = yi.wrapping_add(dy);
            let h = hash2(seed, cx, cy);
            let px = cx as f32 + hash_to_unit(h);
            let py = cy as f32 + hash_to_unit(hash64(h));
            let d = (px - x) * (px - x) + (py - y) * (py - y);
            if d < d1 {
                d2 = d1;
                d1 = d;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (d1.sqrt(), d2.sqrt())
}
