use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

pub const PI: f32 = std::f32::consts::PI;
pub const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}
pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}
pub const fn v2(x: f32, y: f32) -> V2 {
    V2 { x, y }
}
pub const UP: V3 = v3(0.0, 1.0, 0.0);

macro_rules! ops {
    ($t:ident, $($f:ident),+) => {
        impl Add for $t { type Output = Self; fn add(self, o: Self) -> Self { Self { $($f: self.$f + o.$f),+ } } }
        impl Sub for $t { type Output = Self; fn sub(self, o: Self) -> Self { Self { $($f: self.$f - o.$f),+ } } }
        impl Mul<f32> for $t { type Output = Self; fn mul(self, k: f32) -> Self { Self { $($f: self.$f * k),+ } } }
        impl Neg for $t { type Output = Self; fn neg(self) -> Self { Self { $($f: -self.$f),+ } } }
        impl AddAssign for $t { fn add_assign(&mut self, o: Self) { *self = *self + o; } }
        impl SubAssign for $t { fn sub_assign(&mut self, o: Self) { *self = *self - o; } }
        impl $t {
            pub fn dot(self, o: Self) -> f32 { 0.0 $(+ self.$f * o.$f)+ }
            pub fn len2(self) -> f32 { self.dot(self) }
            pub fn len(self) -> f32 { self.len2().sqrt() }
            pub fn norm(self) -> Self { let l = self.len(); if l > 1e-8 { self * (1.0 / l) } else { self } }
            pub fn lerp(self, o: Self, t: f32) -> Self { self + (o - self) * t }
        }
    };
}
ops!(V3, x, y, z);
ops!(V2, x, y);

impl V3 {
    pub fn cross(self, o: Self) -> Self {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn xz(self) -> V2 {
        v2(self.x, self.z)
    }
    pub fn arr(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    pub fn w(self, w: f32) -> [f32; 4] {
        [self.x, self.y, self.z, w]
    }
    pub fn scale(self, o: Self) -> Self {
        v3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl V2 {
    pub fn cross(self, o: Self) -> f32 {
        self.x * o.y - self.y * o.x
    }
    pub fn perp(self) -> Self {
        v2(-self.y, self.x)
    }
    pub fn at(self, y: f32) -> V3 {
        v3(self.x, y, self.y)
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn damp(a: f32, b: f32, rate: f32, dt: f32) -> f32 {
    lerp(b, a, (-rate * dt).exp())
}
pub fn approach(a: f32, b: f32, step: f32) -> f32 {
    if a < b { (a + step).min(b) } else { (a - step).max(b) }
}
pub fn wrap_angle(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
pub fn heading(yaw: f32) -> V3 {
    v3(yaw.sin(), 0.0, -yaw.cos())
}
pub fn yaw_of(d: V3) -> f32 {
    d.x.atan2(-d.z)
}

/// Rigid or scaled transform stored as basis columns plus translation.
#[derive(Clone, Copy, Debug)]
pub struct Xf {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub t: V3,
}
impl Default for Xf {
    fn default() -> Self {
        Self::ID
    }
}
impl Xf {
    pub const ID: Self = Self { x: v3(1.0, 0.0, 0.0), y: UP, z: v3(0.0, 0.0, 1.0), t: v3(0.0, 0.0, 0.0) };
    pub fn at(t: V3) -> Self {
        Self { t, ..Self::ID }
    }
    pub fn yaw(yaw: f32, t: V3) -> Self {
        let (s, c) = yaw.sin_cos();
        Self { x: v3(c, 0.0, s), y: UP, z: v3(-s, 0.0, c), t }
    }
    pub fn axis(a: V3, angle: f32) -> Self {
        let (s, c) = angle.sin_cos();
        let k = 1.0 - c;
        Self {
            x: v3(c + a.x * a.x * k, a.y * a.x * k + a.z * s, a.z * a.x * k - a.y * s),
            y: v3(a.x * a.y * k - a.z * s, c + a.y * a.y * k, a.z * a.y * k + a.x * s),
            z: v3(a.x * a.z * k + a.y * s, a.y * a.z * k - a.x * s, c + a.z * a.z * k),
            t: V3::default(),
        }
    }
    pub fn dir(self, v: V3) -> V3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }
    pub fn point(self, v: V3) -> V3 {
        self.dir(v) + self.t
    }
    pub fn then(self, o: Self) -> Self {
        Self { x: self.dir(o.x), y: self.dir(o.y), z: self.dir(o.z), t: self.point(o.t) }
    }
    pub fn inv_dir(self, v: V3) -> V3 {
        v3(self.x.dot(v), self.y.dot(v), self.z.dot(v))
    }
    pub fn inv_point(self, v: V3) -> V3 {
        self.inv_dir(v - self.t)
    }
    pub fn scaled(self, s: V3) -> Self {
        Self { x: self.x * s.x, y: self.y * s.y, z: self.z * s.z, t: self.t }
    }
    pub fn rows(self) -> [[f32; 4]; 3] {
        [[self.x.x, self.y.x, self.z.x, self.t.x], [self.x.y, self.y.y, self.z.y, self.t.y], [self.x.z, self.y.z, self.z.z, self.t.z]]
    }
    pub fn from_yp(yaw: f32, pitch: f32, t: V3) -> Self {
        let mut r = Self::yaw(yaw, t).then(Self::axis(v3(1.0, 0.0, 0.0), pitch));
        r.t = t;
        r
    }
}

#[derive(Clone, Copy, Default)]
pub struct Mat4(pub [[f32; 4]; 4]);
impl Mat4 {
    /// View-projection for a camera at the origin; positions are camera relative.
    pub fn camera(cam: Xf, fov_y: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y * 0.5).tan();
        let q = far / (near - far);
        let (r, u, b) = (cam.x, cam.y, cam.z);
        Self([(r * (f / aspect)).w(0.0), (u * f).w(0.0), (b * q).w(q * near), (-b).w(0.0)])
    }
    pub fn ortho(cam: Xf, half: f32, depth: f32) -> Self {
        let (r, u, b) = (cam.x, cam.y, cam.z);
        let k = 1.0 / half;
        Self([(r * k).w(-r.dot(cam.t) * k), (u * k).w(-u.dot(cam.t) * k), (b * (-0.5 / depth)).w(0.5 + b.dot(cam.t) * 0.5 / depth), [0.0, 0.0, 0.0, 1.0]])
    }
    pub fn planes(&self) -> [[f32; 4]; 5] {
        let [x, y, z, w] = self.0;
        let c = |a: [f32; 4], s: f32| {
            let p = [w[0] + a[0] * s, w[1] + a[1] * s, w[2] + a[2] * s, w[3] + a[3] * s];
            let l = v3(p[0], p[1], p[2]).len().max(1e-6);
            p.map(|v| v / l)
        };
        [c(x, 1.0), c(x, -1.0), c(y, 1.0), c(y, -1.0), c(z, -1.0)]
    }
}
pub fn sphere_visible(planes: &[[f32; 4]; 5], c: V3, r: f32) -> bool {
    planes.iter().all(|p| p[0] * c.x + p[1] * c.y + p[2] * c.z + p[3] > -r)
}

pub trait At<T> {
    fn at(&self, i: usize) -> T;
}
impl<T: Copy + Default> At<T> for [T] {
    #[inline]
    fn at(&self, i: usize) -> T {
        self.get(i).copied().unwrap_or_default()
    }
}
pub fn put<T>(s: &mut [T], i: usize, v: T) {
    if let Some(x) = s.get_mut(i) {
        *x = v;
    }
}

pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}
pub fn hash2(x: i32, y: i32, s: u32) -> u32 {
    hash((x as u32).wrapping_mul(0x9e37_79b1) ^ hash((y as u32).wrapping_mul(0x85eb_ca77) ^ s))
}
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_216.0
}

#[derive(Clone, Copy)]
pub struct Rng(pub u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(hash(seed ^ 0x5bd1_e995))
    }
    pub fn u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        hash(self.0)
    }
    pub fn f(&mut self) -> f32 {
        unit(self.u32())
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.f())
    }
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { self.u32() as usize % n }
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<T: Copy + Default>(&mut self, s: &[T]) -> T {
        s.at(self.below(s.len()))
    }
}

/// Value noise in 0..1; `period` > 0 makes it tile.
pub fn noise(x: f32, y: f32, seed: u32, period: i32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (sx, sy) = (tx * tx * tx * (tx * (tx * 6.0 - 15.0) + 10.0), ty * ty * ty * (ty * (ty * 6.0 - 15.0) + 10.0));
    let w = |v: i32| if period > 0 { v.rem_euclid(period) } else { v };
    let (ix, iy) = (fx as i32, fy as i32);
    let g = |a: i32, b: i32| unit(hash2(w(a), w(b), seed));
    lerp(lerp(g(ix, iy), g(ix + 1, iy), sx), lerp(g(ix, iy + 1), g(ix + 1, iy + 1), sx), sy)
}
pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32, period: i32) -> f32 {
    let (mut s, mut a, mut f, mut t) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..octaves {
        s += a * noise(x * f, y * f, seed.wrapping_add(o * 131), period << o);
        t += a;
        a *= 0.5;
        f *= 2.0;
    }
    s / t
}
