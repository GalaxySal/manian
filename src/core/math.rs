use std::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

pub const PI: f32 = std::f32::consts::PI;
pub const TAU: f32 = std::f32::consts::TAU;

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let d = e1 - e0;
    if d.abs() < f32::EPSILON {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = clamp01((x - e0) / d);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn approach(cur: f32, target: f32, max_delta: f32) -> f32 {
    if cur < target { (cur + max_delta).min(target) } else { (cur - max_delta).max(target) }
}

#[inline]
pub fn damp(cur: f32, target: f32, rate: f32, dt: f32) -> f32 {
    lerp(cur, target, 1.0 - (-rate * dt).exp())
}

pub fn wrap_angle(a: f32) -> f32 {
    let mut r = (a + PI) % TAU;
    if r < 0.0 {
        r += TAU;
    }
    r - PI
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Mat4 {
    pub c: [[f32; 4]; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub pos: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
}

#[inline]
pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

#[inline]
pub const fn vec3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

#[inline]
pub const fn vec4(x: f32, y: f32, z: f32, w: f32) -> Vec4 {
    Vec4 { x, y, z, w }
}

impl Vec2 {
    pub const ZERO: Vec2 = vec2(0.0, 0.0);
    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: Vec2) -> f32 {
        self.x * o.y - self.y * o.x
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }
    pub fn normalize_or_zero(self) -> Vec2 {
        let l = self.length();
        if l > 1e-8 { self * (1.0 / l) } else { Vec2::ZERO }
    }
    pub fn perp(self) -> Vec2 {
        vec2(-self.y, self.x)
    }
    pub fn lerp(self, o: Vec2, t: f32) -> Vec2 {
        self + (o - self) * t
    }
    pub fn distance(self, o: Vec2) -> f32 {
        (self - o).length()
    }
    pub fn rotate(self, a: f32) -> Vec2 {
        let (s, c) = a.sin_cos();
        vec2(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }
}

impl Vec3 {
    pub const ZERO: Vec3 = vec3(0.0, 0.0, 0.0);
    pub const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
    pub const X: Vec3 = vec3(1.0, 0.0, 0.0);
    pub const Y: Vec3 = vec3(0.0, 1.0, 0.0);
    pub const Z: Vec3 = vec3(0.0, 0.0, 1.0);
    pub fn splat(v: f32) -> Vec3 {
        vec3(v, v, v)
    }
    pub fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Vec3) -> Vec3 {
        vec3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }
    pub fn normalize_or_zero(self) -> Vec3 {
        let l = self.length();
        if l > 1e-8 { self * (1.0 / l) } else { Vec3::ZERO }
    }
    pub fn normalize_or(self, fallback: Vec3) -> Vec3 {
        let l = self.length();
        if l > 1e-8 { self * (1.0 / l) } else { fallback }
    }
    pub fn lerp(self, o: Vec3, t: f32) -> Vec3 {
        self + (o - self) * t
    }
    pub fn distance(self, o: Vec3) -> f32 {
        (self - o).length()
    }
    pub fn distance_sq(self, o: Vec3) -> f32 {
        (self - o).length_sq()
    }
    pub fn mul_elem(self, o: Vec3) -> Vec3 {
        vec3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
    pub fn min(self, o: Vec3) -> Vec3 {
        vec3(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    pub fn max(self, o: Vec3) -> Vec3 {
        vec3(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
    pub fn abs(self) -> Vec3 {
        vec3(self.x.abs(), self.y.abs(), self.z.abs())
    }
    pub fn xz(self) -> Vec2 {
        vec2(self.x, self.z)
    }
    pub fn with_y(self, y: f32) -> Vec3 {
        vec3(self.x, y, self.z)
    }
    pub fn extend(self, w: f32) -> Vec4 {
        vec4(self.x, self.y, self.z, w)
    }
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Vec4 {
    pub const ZERO: Vec4 = vec4(0.0, 0.0, 0.0, 0.0);
    pub fn xyz(self) -> Vec3 {
        vec3(self.x, self.y, self.z)
    }
    pub fn dot(self, o: Vec4) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }
    pub fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }
}

macro_rules! impl_ops {
    ($t:ident, $($f:ident),+) => {
        impl Add for $t { type Output = $t; #[inline] fn add(self, o: $t) -> $t { $t { $($f: self.$f + o.$f),+ } } }
        impl Sub for $t { type Output = $t; #[inline] fn sub(self, o: $t) -> $t { $t { $($f: self.$f - o.$f),+ } } }
        impl Mul<f32> for $t { type Output = $t; #[inline] fn mul(self, s: f32) -> $t { $t { $($f: self.$f * s),+ } } }
        impl Div<f32> for $t { type Output = $t; #[inline] fn div(self, s: f32) -> $t { let inv = if s != 0.0 { 1.0 / s } else { 0.0 }; $t { $($f: self.$f * inv),+ } } }
        impl Neg for $t { type Output = $t; #[inline] fn neg(self) -> $t { $t { $($f: -self.$f),+ } } }
        impl AddAssign for $t { #[inline] fn add_assign(&mut self, o: $t) { $(self.$f += o.$f;)+ } }
        impl SubAssign for $t { #[inline] fn sub_assign(&mut self, o: $t) { $(self.$f -= o.$f;)+ } }
        impl MulAssign<f32> for $t { #[inline] fn mul_assign(&mut self, s: f32) { $(self.$f *= s;)+ } }
    };
}

impl_ops!(Vec2, x, y);
impl_ops!(Vec3, x, y, z);
impl_ops!(Vec4, x, y, z, w);

impl Default for Quat {
    fn default() -> Self {
        Quat::IDENTITY
    }
}

impl Quat {
    pub const IDENTITY: Quat = Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    pub fn from_axis_angle(axis: Vec3, angle: f32) -> Quat {
        let a = axis.normalize_or(Vec3::Y);
        let (s, c) = (angle * 0.5).sin_cos();
        Quat { x: a.x * s, y: a.y * s, z: a.z * s, w: c }
    }
    pub fn from_yaw(yaw: f32) -> Quat {
        Quat::from_axis_angle(Vec3::Y, yaw)
    }
    pub fn from_euler(yaw: f32, pitch: f32, roll: f32) -> Quat {
        Quat::from_yaw(yaw) * Quat::from_axis_angle(Vec3::X, pitch) * Quat::from_axis_angle(Vec3::Z, roll)
    }
    pub fn from_basis(right: Vec3, up: Vec3, fwd: Vec3) -> Quat {
        let m = [[right.x, right.y, right.z], [up.x, up.y, up.z], [fwd.x, fwd.y, fwd.z]];
        let (m00, m01, m02) = (m[0][0], m[1][0], m[2][0]);
        let (m10, m11, m12) = (m[0][1], m[1][1], m[2][1]);
        let (m20, m21, m22) = (m[0][2], m[1][2], m[2][2]);
        let tr = m00 + m11 + m22;
        let q = if tr > 0.0 {
            let s = (tr + 1.0).sqrt() * 2.0;
            Quat { w: 0.25 * s, x: (m21 - m12) / s, y: (m02 - m20) / s, z: (m10 - m01) / s }
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).max(1e-12).sqrt() * 2.0;
            Quat { w: (m21 - m12) / s, x: 0.25 * s, y: (m01 + m10) / s, z: (m02 + m20) / s }
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).max(1e-12).sqrt() * 2.0;
            Quat { w: (m02 - m20) / s, x: (m01 + m10) / s, y: 0.25 * s, z: (m12 + m21) / s }
        } else {
            let s = (1.0 + m22 - m00 - m11).max(1e-12).sqrt() * 2.0;
            Quat { w: (m10 - m01) / s, x: (m02 + m20) / s, y: (m12 + m21) / s, z: 0.25 * s }
        };
        q.normalize()
    }
    pub fn look_rotation(fwd: Vec3, up: Vec3) -> Quat {
        let f = fwd.normalize_or(Vec3::Z);
        let r = up.cross(f).normalize_or(Vec3::X);
        let u = f.cross(r);
        Quat::from_basis(r, u, f)
    }
    pub fn dot(self, o: Quat) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }
    pub fn normalize(self) -> Quat {
        let l = self.dot(self).sqrt();
        if l > 1e-8 {
            let i = 1.0 / l;
            Quat { x: self.x * i, y: self.y * i, z: self.z * i, w: self.w * i }
        } else {
            Quat::IDENTITY
        }
    }
    pub fn conjugate(self) -> Quat {
        Quat { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }
    pub fn rotate(self, v: Vec3) -> Vec3 {
        let q = vec3(self.x, self.y, self.z);
        let t = q.cross(v) * 2.0;
        v + t * self.w + q.cross(t)
    }
    pub fn right(self) -> Vec3 {
        self.rotate(-Vec3::X)
    }
    pub fn x_axis(self) -> Vec3 {
        self.rotate(Vec3::X)
    }
    pub fn up(self) -> Vec3 {
        self.rotate(Vec3::Y)
    }
    pub fn forward(self) -> Vec3 {
        self.rotate(Vec3::Z)
    }
    pub fn slerp(self, o: Quat, t: f32) -> Quat {
        let mut d = self.dot(o);
        let mut b = o;
        if d < 0.0 {
            d = -d;
            b = Quat { x: -o.x, y: -o.y, z: -o.z, w: -o.w };
        }
        if d > 0.9995 {
            return Quat {
                x: lerp(self.x, b.x, t),
                y: lerp(self.y, b.y, t),
                z: lerp(self.z, b.z, t),
                w: lerp(self.w, b.w, t),
            }
            .normalize();
        }
        let th = d.clamp(-1.0, 1.0).acos();
        let s = th.sin();
        let wa = ((1.0 - t) * th).sin() / s;
        let wb = (t * th).sin() / s;
        Quat { x: self.x * wa + b.x * wb, y: self.y * wa + b.y * wb, z: self.z * wa + b.z * wb, w: self.w * wa + b.w * wb }
    }
    pub fn yaw(self) -> f32 {
        let f = self.forward();
        f.x.atan2(f.z)
    }
}

impl Mul for Quat {
    type Output = Quat;
    fn mul(self, o: Quat) -> Quat {
        Quat {
            w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
            x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
        }
    }
}

impl Default for Mat4 {
    fn default() -> Self {
        Mat4::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4 { c: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]] };

    pub fn from_cols(c0: Vec4, c1: Vec4, c2: Vec4, c3: Vec4) -> Mat4 {
        Mat4 { c: [c0.to_array(), c1.to_array(), c2.to_array(), c3.to_array()] }
    }
    pub fn col(&self, i: usize) -> Vec4 {
        let c = self.c.get(i).copied().unwrap_or([0.0; 4]);
        vec4(c[0], c[1], c[2], c[3])
    }
    pub fn row(&self, i: usize) -> Vec4 {
        let g = |c: &[f32; 4]| c.get(i).copied().unwrap_or(0.0);
        vec4(g(&self.c[0]), g(&self.c[1]), g(&self.c[2]), g(&self.c[3]))
    }
    pub fn to_cols_array(self) -> [f32; 16] {
        let c = &self.c;
        [
            c[0][0], c[0][1], c[0][2], c[0][3], c[1][0], c[1][1], c[1][2], c[1][3], c[2][0], c[2][1], c[2][2], c[2][3], c[3][0], c[3][1], c[3][2], c[3][3],
        ]
    }
    pub fn translation(t: Vec3) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.c[3] = [t.x, t.y, t.z, 1.0];
        m
    }
    pub fn scale(s: Vec3) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.c[0][0] = s.x;
        m.c[1][1] = s.y;
        m.c[2][2] = s.z;
        m
    }
    pub fn from_quat(q: Quat) -> Mat4 {
        let (x, y, z, w) = (q.x, q.y, q.z, q.w);
        let (x2, y2, z2) = (x + x, y + y, z + z);
        let (xx, xy, xz) = (x * x2, x * y2, x * z2);
        let (yy, yz, zz) = (y * y2, y * z2, z * z2);
        let (wx, wy, wz) = (w * x2, w * y2, w * z2);
        Mat4 {
            c: [
                [1.0 - (yy + zz), xy + wz, xz - wy, 0.0],
                [xy - wz, 1.0 - (xx + zz), yz + wx, 0.0],
                [xz + wy, yz - wx, 1.0 - (xx + yy), 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }
    pub fn from_trs(t: Vec3, r: Quat, s: Vec3) -> Mat4 {
        let mut m = Mat4::from_quat(r);
        for (i, k) in [s.x, s.y, s.z].into_iter().enumerate() {
            if let Some(col) = m.c.get_mut(i) {
                col[0] *= k;
                col[1] *= k;
                col[2] *= k;
            }
        }
        m.c[3] = [t.x, t.y, t.z, 1.0];
        m
    }
    pub fn look_at_rh(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
        let f = (target - eye).normalize_or(Vec3::Z);
        let s = f.cross(up).normalize_or(Vec3::X);
        let u = s.cross(f);
        Mat4 {
            c: [
                [s.x, u.x, -f.x, 0.0],
                [s.y, u.y, -f.y, 0.0],
                [s.z, u.z, -f.z, 0.0],
                [-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0],
            ],
        }
    }
    pub fn perspective_rh_zo(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let h = 1.0 / (fov_y * 0.5).tan().max(1e-6);
        let w = h / aspect.max(1e-6);
        let r = far / (near - far);
        Mat4 { c: [[w, 0.0, 0.0, 0.0], [0.0, h, 0.0, 0.0], [0.0, 0.0, r, -1.0], [0.0, 0.0, r * near, 0.0]] }
    }
    pub fn orthographic_rh_zo(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
        let rw = 1.0 / (r - l);
        let rh = 1.0 / (t - b);
        let rd = 1.0 / (n - f);
        Mat4 { c: [[2.0 * rw, 0.0, 0.0, 0.0], [0.0, 2.0 * rh, 0.0, 0.0], [0.0, 0.0, rd, 0.0], [-(l + r) * rw, -(t + b) * rh, n * rd, 1.0]] }
    }
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        let v = *self * p.extend(1.0);
        if v.w.abs() > 1e-12 && (v.w - 1.0).abs() > 1e-7 { v.xyz() / v.w } else { v.xyz() }
    }
    pub fn transform_vector(&self, d: Vec3) -> Vec3 {
        (*self * d.extend(0.0)).xyz()
    }
    pub fn transpose(&self) -> Mat4 {
        Mat4::from_cols(self.row(0), self.row(1), self.row(2), self.row(3))
    }
    pub fn inverse(&self) -> Mat4 {
        let m = self.to_cols_array();
        let mut inv = [0.0f32; 16];
        let g = |i: usize| m.get(i).copied().unwrap_or(0.0);
        let (a0, a1, a2, a3) = (g(0), g(1), g(2), g(3));
        let (a4, a5, a6, a7) = (g(4), g(5), g(6), g(7));
        let (a8, a9, a10, a11) = (g(8), g(9), g(10), g(11));
        let (a12, a13, a14, a15) = (g(12), g(13), g(14), g(15));
        let vals = [
            a5 * a10 * a15 - a5 * a11 * a14 - a9 * a6 * a15 + a9 * a7 * a14 + a13 * a6 * a11 - a13 * a7 * a10,
            -a1 * a10 * a15 + a1 * a11 * a14 + a9 * a2 * a15 - a9 * a3 * a14 - a13 * a2 * a11 + a13 * a3 * a10,
            a1 * a6 * a15 - a1 * a7 * a14 - a5 * a2 * a15 + a5 * a3 * a14 + a13 * a2 * a7 - a13 * a3 * a6,
            -a1 * a6 * a11 + a1 * a7 * a10 + a5 * a2 * a11 - a5 * a3 * a10 - a9 * a2 * a7 + a9 * a3 * a6,
            -a4 * a10 * a15 + a4 * a11 * a14 + a8 * a6 * a15 - a8 * a7 * a14 - a12 * a6 * a11 + a12 * a7 * a10,
            a0 * a10 * a15 - a0 * a11 * a14 - a8 * a2 * a15 + a8 * a3 * a14 + a12 * a2 * a11 - a12 * a3 * a10,
            -a0 * a6 * a15 + a0 * a7 * a14 + a4 * a2 * a15 - a4 * a3 * a14 - a12 * a2 * a7 + a12 * a3 * a6,
            a0 * a6 * a11 - a0 * a7 * a10 - a4 * a2 * a11 + a4 * a3 * a10 + a8 * a2 * a7 - a8 * a3 * a6,
            a4 * a9 * a15 - a4 * a11 * a13 - a8 * a5 * a15 + a8 * a7 * a13 + a12 * a5 * a11 - a12 * a7 * a9,
            -a0 * a9 * a15 + a0 * a11 * a13 + a8 * a1 * a15 - a8 * a3 * a13 - a12 * a1 * a11 + a12 * a3 * a9,
            a0 * a5 * a15 - a0 * a7 * a13 - a4 * a1 * a15 + a4 * a3 * a13 + a12 * a1 * a7 - a12 * a3 * a5,
            -a0 * a5 * a11 + a0 * a7 * a9 + a4 * a1 * a11 - a4 * a3 * a9 - a8 * a1 * a7 + a8 * a3 * a5,
            -a4 * a9 * a14 + a4 * a10 * a13 + a8 * a5 * a14 - a8 * a6 * a13 - a12 * a5 * a10 + a12 * a6 * a9,
            a0 * a9 * a14 - a0 * a10 * a13 - a8 * a1 * a14 + a8 * a2 * a13 + a12 * a1 * a10 - a12 * a2 * a9,
            -a0 * a5 * a14 + a0 * a6 * a13 + a4 * a1 * a14 - a4 * a2 * a13 - a12 * a1 * a6 + a12 * a2 * a5,
            a0 * a5 * a10 - a0 * a6 * a9 - a4 * a1 * a10 + a4 * a2 * a9 + a8 * a1 * a6 - a8 * a2 * a5,
        ];
        inv.copy_from_slice(&vals);
        let det = a0 * inv[0] + a1 * inv[4] + a2 * inv[8] + a3 * inv[12];
        if det.abs() < 1e-20 {
            return Mat4::IDENTITY;
        }
        let id = 1.0 / det;
        let mut out = Mat4::IDENTITY;
        for (i, v) in inv.iter().enumerate() {
            if let Some(col) = out.c.get_mut(i / 4)
                && let Some(e) = col.get_mut(i % 4)
            {
                *e = v * id;
            }
        }
        out
    }
    pub fn to_rows3x4(self) -> [[f32; 4]; 3] {
        [self.row(0).to_array(), self.row(1).to_array(), self.row(2).to_array()]
    }
}

impl Mul for Mat4 {
    type Output = Mat4;
    fn mul(self, o: Mat4) -> Mat4 {
        Mat4::from_cols(self * o.col(0), self * o.col(1), self * o.col(2), self * o.col(3))
    }
}

impl Mul<Vec4> for Mat4 {
    type Output = Vec4;
    fn mul(self, v: Vec4) -> Vec4 {
        let c = &self.c;
        vec4(
            c[0][0] * v.x + c[1][0] * v.y + c[2][0] * v.z + c[3][0] * v.w,
            c[0][1] * v.x + c[1][1] * v.y + c[2][1] * v.z + c[3][1] * v.w,
            c[0][2] * v.x + c[1][2] * v.y + c[2][2] * v.z + c[3][2] * v.w,
            c[0][3] * v.x + c[1][3] * v.y + c[2][3] * v.z + c[3][3] * v.w,
        )
    }
}

impl Default for Transform {
    fn default() -> Self {
        Transform::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Transform = Transform { pos: Vec3::ZERO, rot: Quat::IDENTITY, scale: Vec3::ONE };
    pub fn new(pos: Vec3, rot: Quat) -> Transform {
        Transform { pos, rot, scale: Vec3::ONE }
    }
    pub fn from_pos(pos: Vec3) -> Transform {
        Transform { pos, ..Transform::IDENTITY }
    }
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_trs(self.pos, self.rot, self.scale)
    }
    pub fn apply(&self, p: Vec3) -> Vec3 {
        self.pos + self.rot.rotate(p.mul_elem(self.scale))
    }
    pub fn mul(&self, child: &Transform) -> Transform {
        Transform { pos: self.apply(child.pos), rot: (self.rot * child.rot).normalize(), scale: self.scale.mul_elem(child.scale) }
    }
}
