use super::math::{Mat4, Quat, Vec3, Vec4, vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb {
    pub center: Vec3,
    pub half: Vec3,
    pub rot: Quat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Frustum {
    pub planes: [Vec4; 6],
}

impl Aabb {
    pub const EMPTY: Aabb = Aabb { min: vec3(f32::MAX, f32::MAX, f32::MAX), max: vec3(f32::MIN, f32::MIN, f32::MIN) };
    pub fn new(min: Vec3, max: Vec3) -> Aabb {
        Aabb { min, max }
    }
    pub fn from_center_half(c: Vec3, h: Vec3) -> Aabb {
        Aabb { min: c - h, max: c + h }
    }
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn half(&self) -> Vec3 {
        (self.max - self.min) * 0.5
    }
    pub fn is_valid(&self) -> bool {
        self.min.x <= self.max.x && self.min.y <= self.max.y && self.min.z <= self.max.z
    }
    pub fn grow(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }
    pub fn union(&self, o: &Aabb) -> Aabb {
        Aabb { min: self.min.min(o.min), max: self.max.max(o.max) }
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
        let ax = m.transform_vector(vec3(h.x, 0.0, 0.0)).abs();
        let ay = m.transform_vector(vec3(0.0, h.y, 0.0)).abs();
        let az = m.transform_vector(vec3(0.0, 0.0, h.z)).abs();
        Aabb::from_center_half(c, ax + ay + az)
    }
    pub fn ray_hit(&self, r: &Ray, max_t: f32) -> Option<f32> {
        let mut tmin = 0.0f32;
        let mut tmax = max_t;
        for (o, d, lo, hi) in
            [(r.origin.x, r.dir.x, self.min.x, self.max.x), (r.origin.y, r.dir.y, self.min.y, self.max.y), (r.origin.z, r.dir.z, self.min.z, self.max.z)]
        {
            if d.abs() < 1e-12 {
                if o < lo || o > hi {
                    return None;
                }
            } else {
                let inv = 1.0 / d;
                let mut t0 = (lo - o) * inv;
                let mut t1 = (hi - o) * inv;
                if t0 > t1 {
                    std::mem::swap(&mut t0, &mut t1);
                }
                tmin = tmin.max(t0);
                tmax = tmax.min(t1);
                if tmin > tmax {
                    return None;
                }
            }
        }
        Some(tmin)
    }
}

impl Obb {
    pub fn new(center: Vec3, half: Vec3, rot: Quat) -> Obb {
        Obb { center, half, rot }
    }
    pub fn axes(&self) -> [Vec3; 3] {
        [self.rot.x_axis(), self.rot.up(), self.rot.forward()]
    }
    pub fn aabb(&self) -> Aabb {
        let [a, b, c] = self.axes();
        let e = (a * self.half.x).abs() + (b * self.half.y).abs() + (c * self.half.z).abs();
        Aabb::from_center_half(self.center, e)
    }
    pub fn to_local(self, p: Vec3) -> Vec3 {
        self.rot.conjugate().rotate(p - self.center)
    }
    pub fn to_world(self, p: Vec3) -> Vec3 {
        self.center + self.rot.rotate(p)
    }
    pub fn closest_point(&self, p: Vec3) -> Vec3 {
        let l = self.to_local(p);
        let c = vec3(l.x.clamp(-self.half.x, self.half.x), l.y.clamp(-self.half.y, self.half.y), l.z.clamp(-self.half.z, self.half.z));
        self.to_world(c)
    }
    pub fn ray_hit(&self, r: &Ray, max_t: f32) -> Option<f32> {
        let inv = self.rot.conjugate();
        let local = Ray { origin: inv.rotate(r.origin - self.center), dir: inv.rotate(r.dir) };
        Aabb::from_center_half(Vec3::ZERO, self.half).ray_hit(&local, max_t)
    }
}

impl Ray {
    pub fn new(origin: Vec3, dir: Vec3) -> Ray {
        Ray { origin, dir: dir.normalize_or(Vec3::Z) }
    }
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }
}

impl Frustum {
    pub fn from_view_proj(m: &Mat4) -> Frustum {
        let r0 = m.row(0);
        let r1 = m.row(1);
        let r2 = m.row(2);
        let r3 = m.row(3);
        let norm = |p: Vec4| {
            let l = p.xyz().length();
            if l > 1e-12 { p * (1.0 / l) } else { p }
        };
        Frustum { planes: [norm(r3 + r0), norm(r3 - r0), norm(r3 + r1), norm(r3 - r1), norm(r2), norm(r3 - r2)] }
    }
    pub fn sphere_visible(&self, c: Vec3, r: f32) -> bool {
        self.planes.iter().all(|p| p.xyz().dot(c) + p.w >= -r)
    }
    pub fn aabb_visible(&self, b: &Aabb) -> bool {
        let c = b.center();
        let h = b.half();
        self.planes.iter().all(|p| {
            let n = p.xyz();
            let r = h.x * n.x.abs() + h.y * n.y.abs() + h.z * n.z.abs();
            n.dot(c) + p.w >= -r
        })
    }
}
