use std::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

pub const PI: f32 = std::f32::consts::PI;
pub const TAU: f32 = std::f32::consts::TAU;

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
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
pub fn wrap_angle(a: f32) -> f32 {
    let r = (a + PI).rem_euclid(TAU);
    r - PI
}

#[inline]
pub fn approach(cur: f32, target: f32, step: f32) -> f32 {
    if cur < target { (cur + step).min(target) } else { (cur - step).max(target) }
}

#[inline]
pub fn damp(cur: f32, target: f32, rate: f32, dt: f32) -> f32 {
    lerp(cur, target, 1.0 - (-rate * dt).exp())
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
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
    pub fn perp_dot(self, o: Vec2) -> f32 {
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
    pub fn normalize_or(self, fallback: Vec2) -> Vec2 {
        let l = self.length();
        if l > 1e-8 { self * (1.0 / l) } else { fallback }
    }
    pub fn perp(self) -> Vec2 {
        vec2(-self.y, self.x)
    }
    pub fn lerp(self, o: Vec2, t: f32) -> Vec2 {
        self + (o - self) * t
    }
    pub fn rotate(self, angle: f32) -> Vec2 {
        let (s, c) = angle.sin_cos();
        vec2(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn distance(self, o: Vec2) -> f32 {
        (self - o).length()
    }
    pub fn extend(self, y: f32) -> Vec3 {
        vec3(self.x, y, self.y)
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
    pub fn mul_elem(self, o: Vec3) -> Vec3 {
        vec3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
    pub fn min(self, o: Vec3) -> Vec3 {
        vec3(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    pub fn max(self, o: Vec3) -> Vec3 {
        vec3(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
    pub fn distance(self, o: Vec3) -> f32 {
        (self - o).length()
    }
    pub fn xz(self) -> Vec2 {
        vec2(self.x, self.z)
    }
    pub fn extend(self, w: f32) -> Vec4 {
        vec4(self.x, self.y, self.z, w)
    }
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    pub fn any_orthonormal(self) -> Vec3 {
        let a = if self.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
        self.cross(a).normalize_or(Vec3::Z)
    }
}

impl Vec4 {
    pub const ZERO: Vec4 = vec4(0.0, 0.0, 0.0, 0.0);
    pub fn dot(self, o: Vec4) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }
    pub fn xyz(self) -> Vec3 {
        vec3(self.x, self.y, self.z)
    }
    pub fn to_array(self) -> [f32; 4] {
        [self.x, self.y, self.z, self.w]
    }
}

macro_rules! vec_ops {
    ($t:ident, $($f:ident),+) => {
        impl Add for $t { type Output = $t; fn add(self, o: $t) -> $t { $t { $($f: self.$f + o.$f),+ } } }
        impl Sub for $t { type Output = $t; fn sub(self, o: $t) -> $t { $t { $($f: self.$f - o.$f),+ } } }
        impl Mul<f32> for $t { type Output = $t; fn mul(self, s: f32) -> $t { $t { $($f: self.$f * s),+ } } }
        impl Mul<$t> for f32 { type Output = $t; fn mul(self, v: $t) -> $t { $t { $($f: v.$f * self),+ } } }
        impl Div<f32> for $t { type Output = $t; fn div(self, s: f32) -> $t { let r = if s.abs() > 1e-20 { 1.0 / s } else { 0.0 }; $t { $($f: self.$f * r),+ } } }
        impl Neg for $t { type Output = $t; fn neg(self) -> $t { $t { $($f: -self.$f),+ } } }
        impl AddAssign for $t { fn add_assign(&mut self, o: $t) { $(self.$f += o.$f;)+ } }
        impl SubAssign for $t { fn sub_assign(&mut self, o: $t) { $(self.$f -= o.$f;)+ } }
        impl MulAssign<f32> for $t { fn mul_assign(&mut self, s: f32) { $(self.$f *= s;)+ } }
    };
}

vec_ops!(Vec2, x, y);
vec_ops!(Vec3, x, y, z);
vec_ops!(Vec4, x, y, z, w);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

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
    pub fn from_euler_yxz(yaw: f32, pitch: f32, roll: f32) -> Quat {
        Quat::from_yaw(yaw) * Quat::from_axis_angle(Vec3::X, pitch) * Quat::from_axis_angle(Vec3::Z, roll)
    }
    pub fn conjugate(self) -> Quat {
        Quat { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }
    pub fn normalize(self) -> Quat {
        let l = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if l < 1e-8 {
            return Quat::IDENTITY;
        }
        let r = 1.0 / l;
        Quat { x: self.x * r, y: self.y * r, z: self.z * r, w: self.w * r }
    }
    pub fn rotate(self, v: Vec3) -> Vec3 {
        let q = vec3(self.x, self.y, self.z);
        let t = q.cross(v) * 2.0;
        v + t * self.w + q.cross(t)
    }
    pub fn dot(self, o: Quat) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }
    pub fn nlerp(self, o: Quat, t: f32) -> Quat {
        let o = if self.dot(o) < 0.0 { Quat { x: -o.x, y: -o.y, z: -o.z, w: -o.w } } else { o };
        Quat {
            x: lerp(self.x, o.x, t),
            y: lerp(self.y, o.y, t),
            z: lerp(self.z, o.z, t),
            w: lerp(self.w, o.w, t),
        }
        .normalize()
    }
    pub fn slerp(self, o: Quat, t: f32) -> Quat {
        let mut d = self.dot(o);
        let o = if d < 0.0 {
            d = -d;
            Quat { x: -o.x, y: -o.y, z: -o.z, w: -o.w }
        } else {
            o
        };
        if d > 0.9995 {
            return self.nlerp(o, t);
        }
        let th = d.clamp(-1.0, 1.0).acos();
        let s = th.sin();
        let a = ((1.0 - t) * th).sin() / s;
        let b = (t * th).sin() / s;
        Quat { x: self.x * a + o.x * b, y: self.y * a + o.y * b, z: self.z * a + o.z * b, w: self.w * a + o.w * b }
    }
    pub fn forward(self) -> Vec3 {
        self.rotate(vec3(0.0, 0.0, -1.0))
    }
    pub fn right(self) -> Vec3 {
        self.rotate(Vec3::X)
    }
    pub fn up(self) -> Vec3 {
        self.rotate(Vec3::Y)
    }
}

impl Mul for Quat {
    type Output = Quat;
    fn mul(self, o: Quat) -> Quat {
        Quat {
            x: self.w * o.x + self.x * o.w + self.y * o.z - self.z * o.y,
            y: self.w * o.y - self.x * o.z + self.y * o.w + self.z * o.x,
            z: self.w * o.z + self.x * o.y - self.y * o.x + self.z * o.w,
            w: self.w * o.w - self.x * o.x - self.y * o.y - self.z * o.z,
        }
    }
}

/// Column-major 4x4 matrix; `m * v` treats `v` as a column vector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub cols: [Vec4; 4],
}

impl Default for Mat4 {
    fn default() -> Self {
        Mat4::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4 {
        cols: [vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0)],
    };

    pub fn from_cols(a: Vec4, b: Vec4, c: Vec4, d: Vec4) -> Mat4 {
        Mat4 { cols: [a, b, c, d] }
    }

    pub fn translation(t: Vec3) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.cols[3] = t.extend(1.0);
        m
    }

    pub fn scale(s: Vec3) -> Mat4 {
        Mat4::from_cols(vec4(s.x, 0.0, 0.0, 0.0), vec4(0.0, s.y, 0.0, 0.0), vec4(0.0, 0.0, s.z, 0.0), vec4(0.0, 0.0, 0.0, 1.0))
    }

    pub fn from_quat(q: Quat) -> Mat4 {
        let x = q.rotate(Vec3::X);
        let y = q.rotate(Vec3::Y);
        let z = q.rotate(Vec3::Z);
        Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), vec4(0.0, 0.0, 0.0, 1.0))
    }

    pub fn from_trs(t: Vec3, r: Quat, s: Vec3) -> Mat4 {
        let x = r.rotate(Vec3::X) * s.x;
        let y = r.rotate(Vec3::Y) * s.y;
        let z = r.rotate(Vec3::Z) * s.z;
        Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), t.extend(1.0))
    }

    /// Right-handed view matrix looking from `eye` toward `target`.
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
        let f = (target - eye).normalize_or(vec3(0.0, 0.0, -1.0));
        let s = f.cross(up).normalize_or(Vec3::X);
        let u = s.cross(f);
        Mat4::from_cols(
            vec4(s.x, u.x, -f.x, 0.0),
            vec4(s.y, u.y, -f.y, 0.0),
            vec4(s.z, u.z, -f.z, 0.0),
            vec4(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
        )
    }

    /// Right-handed perspective projection with clip depth in [0, 1] (D3D convention).
    pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let f = 1.0 / (fov_y * 0.5).tan().max(1e-6);
        let a = if aspect.abs() > 1e-6 { aspect } else { 1.0 };
        let r = far / (near - far);
        Mat4::from_cols(vec4(f / a, 0.0, 0.0, 0.0), vec4(0.0, f, 0.0, 0.0), vec4(0.0, 0.0, r, -1.0), vec4(0.0, 0.0, r * near, 0.0))
    }

    /// Right-handed orthographic projection with clip depth in [0, 1].
    pub fn orthographic(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
        let rl = if (r - l).abs() > 1e-8 { 1.0 / (r - l) } else { 0.0 };
        let tb = if (t - b).abs() > 1e-8 { 1.0 / (t - b) } else { 0.0 };
        let fnr = if (f - n).abs() > 1e-8 { 1.0 / (n - f) } else { 0.0 };
        Mat4::from_cols(
            vec4(2.0 * rl, 0.0, 0.0, 0.0),
            vec4(0.0, 2.0 * tb, 0.0, 0.0),
            vec4(0.0, 0.0, fnr, 0.0),
            vec4(-(r + l) * rl, -(t + b) * tb, n * fnr, 1.0),
        )
    }

    pub fn row(&self, i: usize) -> Vec4 {
        let c = &self.cols;
        match i {
            0 => vec4(c[0].x, c[1].x, c[2].x, c[3].x),
            1 => vec4(c[0].y, c[1].y, c[2].y, c[3].y),
            2 => vec4(c[0].z, c[1].z, c[2].z, c[3].z),
            _ => vec4(c[0].w, c[1].w, c[2].w, c[3].w),
        }
    }

    /// Rows as vec4 constants, the layout shaders read with `xform4`.
    pub fn rows(&self) -> [[f32; 4]; 4] {
        [self.row(0).to_array(), self.row(1).to_array(), self.row(2).to_array(), self.row(3).to_array()]
    }

    pub fn rows3(&self) -> [[f32; 4]; 3] {
        [self.row(0).to_array(), self.row(1).to_array(), self.row(2).to_array()]
    }

    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        let v = *self * p.extend(1.0);
        v.xyz()
    }

    pub fn transform_vector(&self, v: Vec3) -> Vec3 {
        (*self * v.extend(0.0)).xyz()
    }

    pub fn project_point(&self, p: Vec3) -> Vec4 {
        *self * p.extend(1.0)
    }

    pub fn transpose(&self) -> Mat4 {
        Mat4::from_cols(self.row(0), self.row(1), self.row(2), self.row(3))
    }

    /// Inverse of an affine transform (rotation, translation, positive scale).
    pub fn inverse_affine(&self) -> Mat4 {
        let x = self.cols[0].xyz();
        let y = self.cols[1].xyz();
        let z = self.cols[2].xyz();
        let t = self.cols[3].xyz();
        let sx = x.length_sq();
        let sy = y.length_sq();
        let sz = z.length_sq();
        let ix = if sx > 1e-12 { x / sx } else { Vec3::ZERO };
        let iy = if sy > 1e-12 { y / sy } else { Vec3::ZERO };
        let iz = if sz > 1e-12 { z / sz } else { Vec3::ZERO };
        Mat4::from_cols(
            vec4(ix.x, iy.x, iz.x, 0.0),
            vec4(ix.y, iy.y, iz.y, 0.0),
            vec4(ix.z, iy.z, iz.z, 0.0),
            vec4(-ix.dot(t), -iy.dot(t), -iz.dot(t), 1.0),
        )
    }

    /// General 4x4 inverse; returns identity for a singular matrix.
    pub fn inverse(&self) -> Mat4 {
        let m: [f32; 16] = [
            self.cols[0].x, self.cols[0].y, self.cols[0].z, self.cols[0].w,
            self.cols[1].x, self.cols[1].y, self.cols[1].z, self.cols[1].w,
            self.cols[2].x, self.cols[2].y, self.cols[2].z, self.cols[2].w,
            self.cols[3].x, self.cols[3].y, self.cols[3].z, self.cols[3].w,
        ];
        let [m0, m1, m2, m3, m4, m5, m6, m7, m8, m9, m10, m11, m12, m13, m14, m15] = m;
        let mut inv = [0.0f32; 16];
        let i = &mut inv;
        i[0] = m5 * m10 * m15 - m5 * m11 * m14 - m9 * m6 * m15 + m9 * m7 * m14 + m13 * m6 * m11 - m13 * m7 * m10;
        i[4] = -m4 * m10 * m15 + m4 * m11 * m14 + m8 * m6 * m15 - m8 * m7 * m14 - m12 * m6 * m11 + m12 * m7 * m10;
        i[8] = m4 * m9 * m15 - m4 * m11 * m13 - m8 * m5 * m15 + m8 * m7 * m13 + m12 * m5 * m11 - m12 * m7 * m9;
        i[12] = -m4 * m9 * m14 + m4 * m10 * m13 + m8 * m5 * m14 - m8 * m6 * m13 - m12 * m5 * m10 + m12 * m6 * m9;
        i[1] = -m1 * m10 * m15 + m1 * m11 * m14 + m9 * m2 * m15 - m9 * m3 * m14 - m13 * m2 * m11 + m13 * m3 * m10;
        i[5] = m0 * m10 * m15 - m0 * m11 * m14 - m8 * m2 * m15 + m8 * m3 * m14 + m12 * m2 * m11 - m12 * m3 * m10;
        i[9] = -m0 * m9 * m15 + m0 * m11 * m13 + m8 * m1 * m15 - m8 * m3 * m13 - m12 * m1 * m11 + m12 * m3 * m9;
        i[13] = m0 * m9 * m14 - m0 * m10 * m13 - m8 * m1 * m14 + m8 * m2 * m13 + m12 * m1 * m10 - m12 * m2 * m9;
        i[2] = m1 * m6 * m15 - m1 * m7 * m14 - m5 * m2 * m15 + m5 * m3 * m14 + m13 * m2 * m7 - m13 * m3 * m6;
        i[6] = -m0 * m6 * m15 + m0 * m7 * m14 + m4 * m2 * m15 - m4 * m3 * m14 - m12 * m2 * m7 + m12 * m3 * m6;
        i[10] = m0 * m5 * m15 - m0 * m7 * m13 - m4 * m1 * m15 + m4 * m3 * m13 + m12 * m1 * m7 - m12 * m3 * m5;
        i[14] = -m0 * m5 * m14 + m0 * m6 * m13 + m4 * m1 * m14 - m4 * m2 * m13 - m12 * m1 * m6 + m12 * m2 * m5;
        i[3] = -m1 * m6 * m11 + m1 * m7 * m10 + m5 * m2 * m11 - m5 * m3 * m10 - m9 * m2 * m7 + m9 * m3 * m6;
        i[7] = m0 * m6 * m11 - m0 * m7 * m10 - m4 * m2 * m11 + m4 * m3 * m10 + m8 * m2 * m7 - m8 * m3 * m6;
        i[11] = -m0 * m5 * m11 + m0 * m7 * m9 + m4 * m1 * m11 - m4 * m3 * m9 - m8 * m1 * m7 + m8 * m3 * m5;
        i[15] = m0 * m5 * m10 - m0 * m6 * m9 - m4 * m1 * m10 + m4 * m2 * m9 + m8 * m1 * m6 - m8 * m2 * m5;
        let det = m0 * i[0] + m1 * i[4] + m2 * i[8] + m3 * i[12];
        if det.abs() < 1e-20 {
            return Mat4::IDENTITY;
        }
        let r = 1.0 / det;
        let [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15] = inv;
        Mat4::from_cols(
            vec4(a0 * r, a1 * r, a2 * r, a3 * r),
            vec4(a4 * r, a5 * r, a6 * r, a7 * r),
            vec4(a8 * r, a9 * r, a10 * r, a11 * r),
            vec4(a12 * r, a13 * r, a14 * r, a15 * r),
        )
    }
}

impl Mul for Mat4 {
    type Output = Mat4;
    fn mul(self, o: Mat4) -> Mat4 {
        Mat4::from_cols(self * o.cols[0], self * o.cols[1], self * o.cols[2], self * o.cols[3])
    }
}

impl Mul<Vec4> for Mat4 {
    type Output = Vec4;
    fn mul(self, v: Vec4) -> Vec4 {
        let c = &self.cols;
        c[0] * v.x + c[1] * v.y + c[2] * v.z + c[3] * v.w
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const EMPTY: Aabb = Aabb { min: vec3(f32::MAX, f32::MAX, f32::MAX), max: vec3(f32::MIN, f32::MIN, f32::MIN) };

    pub fn new(min: Vec3, max: Vec3) -> Aabb {
        Aabb { min, max }
    }
    pub fn from_center(c: Vec3, half: Vec3) -> Aabb {
        Aabb { min: c - half, max: c + half }
    }
    pub fn grow(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }
    pub fn union(&self, o: &Aabb) -> Aabb {
        Aabb { min: self.min.min(o.min), max: self.max.max(o.max) }
    }
    pub fn is_valid(&self) -> bool {
        self.min.x <= self.max.x && self.min.y <= self.max.y && self.min.z <= self.max.z
    }
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn half(&self) -> Vec3 {
        (self.max - self.min) * 0.5
    }
    pub fn contains(&self, p: Vec3) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y && p.z >= self.min.z && p.z <= self.max.z
    }
    pub fn intersects(&self, o: &Aabb) -> bool {
        self.min.x <= o.max.x && self.max.x >= o.min.x && self.min.y <= o.max.y && self.max.y >= o.min.y && self.min.z <= o.max.z && self.max.z >= o.min.z
    }
    pub fn transformed(&self, m: &Mat4) -> Aabb {
        let c = m.transform_point(self.center());
        let h = self.half();
        let ax = m.cols[0].xyz();
        let ay = m.cols[1].xyz();
        let az = m.cols[2].xyz();
        let e = vec3(
            ax.x.abs() * h.x + ay.x.abs() * h.y + az.x.abs() * h.z,
            ax.y.abs() * h.x + ay.y.abs() * h.y + az.y.abs() * h.z,
            ax.z.abs() * h.x + ay.z.abs() * h.y + az.z.abs() * h.z,
        );
        Aabb::from_center(c, e)
    }
    /// Slab test; returns the entry distance along `dir` if the ray hits within `max_t`.
    pub fn ray(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        let mut t0 = 0.0f32;
        let mut t1 = max_t;
        for (o, d, lo, hi) in [(origin.x, dir.x, self.min.x, self.max.x), (origin.y, dir.y, self.min.y, self.max.y), (origin.z, dir.z, self.min.z, self.max.z)] {
            if d.abs() < 1e-12 {
                if o < lo || o > hi {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / d;
            let (mut a, mut b) = ((lo - o) * inv, (hi - o) * inv);
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            t0 = t0.max(a);
            t1 = t1.min(b);
            if t0 > t1 {
                return None;
            }
        }
        Some(t0)
    }
}

/// View frustum as six inward-facing planes (xyz = normal, w = distance).
#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    pub planes: [Vec4; 6],
}

impl Frustum {
    /// Extracts planes from a view-projection matrix with clip depth in [0, 1].
    pub fn from_view_proj(m: &Mat4) -> Frustum {
        let r0 = m.row(0);
        let r1 = m.row(1);
        let r2 = m.row(2);
        let r3 = m.row(3);
        let norm = |p: Vec4| {
            let l = p.xyz().length();
            if l > 1e-8 { p * (1.0 / l) } else { p }
        };
        Frustum { planes: [norm(r3 + r0), norm(r3 - r0), norm(r3 + r1), norm(r3 - r1), norm(r2), norm(r3 - r2)] }
    }

    pub fn sphere(&self, c: Vec3, r: f32) -> bool {
        self.planes.iter().all(|p| p.xyz().dot(c) + p.w >= -r)
    }

    pub fn aabb(&self, b: &Aabb) -> bool {
        let c = b.center();
        let h = b.half();
        self.planes.iter().all(|p| {
            let n = p.xyz();
            let r = h.x * n.x.abs() + h.y * n.y.abs() + h.z * n.z.abs();
            n.dot(c) + p.w >= -r
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_roundtrip() {
        let m = Mat4::from_trs(vec3(3.0, -2.0, 5.0), Quat::from_euler_yxz(0.7, -0.3, 0.2), vec3(1.0, 2.0, 0.5));
        let p = vec3(1.5, 2.5, -4.0);
        let q = m.inverse().transform_point(m.transform_point(p));
        assert!((q - p).length() < 1e-4);
        let q2 = m.inverse_affine().transform_point(m.transform_point(p));
        assert!((q2 - p).length() < 1e-4);
    }

    #[test]
    fn perspective_depth_range() {
        let p = Mat4::perspective(1.0, 1.5, 0.5, 100.0);
        let near = p.project_point(vec3(0.0, 0.0, -0.5));
        let far = p.project_point(vec3(0.0, 0.0, -100.0));
        assert!((near.z / near.w).abs() < 1e-5);
        assert!((far.z / far.w - 1.0).abs() < 1e-4);
    }

    #[test]
    fn frustum_culls_behind() {
        let vp = Mat4::perspective(1.2, 1.0, 0.1, 50.0) * Mat4::look_at(Vec3::ZERO, vec3(0.0, 0.0, -1.0), Vec3::Y);
        let f = Frustum::from_view_proj(&vp);
        assert!(f.sphere(vec3(0.0, 0.0, -10.0), 1.0));
        assert!(!f.sphere(vec3(0.0, 0.0, 10.0), 1.0));
    }
}
