//! CPU-side procedural meshes. Conventions: right-handed, Y up, metres, models face -Z with +X on
//! their right, counter-clockwise front faces.

pub mod human;
pub mod outfit;
pub mod props;
pub mod vehicle;
pub mod vehicle_spec;

mod face;

use crate::anim::Skeleton;
use crate::gfx::{Material, SkinVertex, Vertex, material, pack_normal};
use crate::math::{Aabb, Mat4, Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lod {
    L0,
    L1,
    L2,
}

impl Lod {
    pub const ALL: [Lod; 3] = [Lod::L0, Lod::L1, Lod::L2];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn pick<T>(self, l0: T, l1: T, l2: T) -> T {
        match self {
            Lod::L0 => l0,
            Lod::L1 => l1,
            Lod::L2 => l2,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StaticMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    pub bounds: Aabb,
}

impl StaticMesh {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

impl Default for Aabb {
    fn default() -> Self {
        Aabb::EMPTY
    }
}

/// One draw call worth of skinned geometry on a shared skeleton.
#[derive(Clone, Debug)]
pub struct SkinnedMesh {
    pub vertices: Vec<SkinVertex>,
    pub indices: Vec<u16>,
    pub skeleton: Skeleton,
    /// Bind-pose bounds; grow by ~0.4 m when animated.
    pub bounds: Aabb,
}

impl SkinnedMesh {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

pub fn rgb(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 255]
}

pub fn shade(c: [u8; 4], k: f32) -> [u8; 4] {
    let f = |v: u8| (f32::from(v) * k).clamp(0.0, 255.0) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

pub fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t + 0.5) as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), f(a[3], b[3])]
}

/// Surface sample returned by grid callbacks.
#[derive(Clone, Copy, Debug)]
pub struct Surf {
    pub pos: Vec3,
    pub color: [u8; 4],
    pub mat: [u8; 4],
    pub uv: [f32; 2],
}

impl Surf {
    pub fn new(pos: Vec3, color: [u8; 4], mat: [u8; 4]) -> Surf {
        Surf { pos, color, mat, uv: [0.0, 0.0] }
    }
}

/// Bone influences for one vertex, before quantisation.
pub type Influences = [(u8, f32); 4];

/// Geometry under construction; positions, attributes and optional skin data in parallel arrays.
#[derive(Clone, Debug, Default)]
pub struct Geo {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[u8; 4]>,
    pub mat: Vec<[u8; 4]>,
    pub ao: Vec<f32>,
    pub skin: Vec<Influences>,
    pub idx: Vec<u32>,
}

impl Geo {
    pub fn new() -> Geo {
        Geo::default()
    }

    pub fn len(&self) -> usize {
        self.pos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.idx.len() / 3
    }

    pub fn vertex(&mut self, s: Surf, n: Vec3) -> u32 {
        let i = self.pos.len() as u32;
        self.pos.push(s.pos);
        self.nrm.push(n);
        self.uv.push(s.uv);
        self.col.push(s.color);
        self.mat.push(s.mat);
        self.ao.push(1.0);
        self.skin.push([(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]);
        i
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.idx.extend_from_slice(&[a, b, c, a, c, d]);
    }

    /// Flat-shaded quad with its own vertices; corners counter-clockwise seen from the front.
    pub fn flat_quad(&mut self, p: [Vec3; 4], color: [u8; 4], mat: [u8; 4]) {
        let [a, b, c, d] = p;
        let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let i = [a, b, c, d].map(|q| self.vertex(Surf::new(q, color, mat), n));
        self.quad(i[0], i[1], i[2], i[3]);
    }

    /// Regular surface of `nu` x `nv` samples. Columns wrap when `wrap_u`; the front side is
    /// along d/du x d/dv, reversed with `flip`. Normals are smoothed over the new triangles.
    pub fn grid(&mut self, nu: usize, nv: usize, wrap_u: bool, flip: bool, mut f: impl FnMut(usize, usize) -> Surf) -> usize {
        let base = self.pos.len();
        let ibase = self.idx.len();
        if nu < 2 || nv < 2 {
            return base;
        }
        for j in 0..nv {
            for i in 0..nu {
                let mut s = f(i, j);
                if s.uv == [0.0, 0.0] {
                    s.uv = [i as f32 / (nu - usize::from(!wrap_u)).max(1) as f32, j as f32 / (nv - 1) as f32];
                }
                self.vertex(s, Vec3::ZERO);
            }
        }
        let cols = if wrap_u { nu } else { nu - 1 };
        let at = |i: usize, j: usize| (base + j * nu + i % nu) as u32;
        for j in 0..nv - 1 {
            for i in 0..cols {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                if flip { self.quad(a, d, c, b) } else { self.quad(a, b, c, d) }
            }
        }
        self.smooth_normals(base, ibase);
        base
    }

    /// Area-weighted vertex normals for vertices from `vstart`, using triangles from `istart`.
    pub fn smooth_normals(&mut self, vstart: usize, istart: usize) {
        for n in self.nrm.iter_mut().skip(vstart) {
            *n = Vec3::ZERO;
        }
        let tris: Vec<[u32; 3]> = self.idx.get(istart..).unwrap_or(&[]).as_chunks::<3>().0.to_vec();
        for [a, b, c] in tris {
            let (Some(&pa), Some(&pb), Some(&pc)) = (self.pos.get(a as usize), self.pos.get(b as usize), self.pos.get(c as usize)) else {
                continue;
            };
            let fnrm = (pb - pa).cross(pc - pa);
            for v in [a, b, c] {
                if (v as usize) >= vstart
                    && let Some(n) = self.nrm.get_mut(v as usize)
                {
                    *n += fnrm;
                }
            }
        }
        for n in self.nrm.iter_mut().skip(vstart) {
            *n = n.normalize_or(Vec3::Y);
        }
    }

    pub fn transform(&mut self, start: usize, m: &Mat4) {
        for p in self.pos.iter_mut().skip(start) {
            *p = m.transform_point(*p);
        }
        for n in self.nrm.iter_mut().skip(start) {
            *n = m.transform_vector(*n).normalize_or(*n);
        }
    }

    /// Flips winding (and normals) of the new geometry if its normals point toward `centers`
    /// (one interior reference point per vertex from `vstart`).
    pub fn orient_outward(&mut self, vstart: usize, istart: usize, centers: &[Vec3]) {
        let mut s = 0.0;
        for (k, c) in centers.iter().enumerate() {
            if let (Some(p), Some(n)) = (self.pos.get(vstart + k), self.nrm.get(vstart + k)) {
                s += n.dot(*p - *c);
            }
        }
        if s >= 0.0 {
            return;
        }
        for t in self.idx.get_mut(istart..).unwrap_or(&mut []).as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        for n in self.nrm.iter_mut().skip(vstart) {
            *n = -*n;
        }
    }

    /// Adds back faces (duplicated vertices, reversed winding) for triangles `istart..iend`.
    pub fn double_side(&mut self, vstart: usize, istart: usize, iend: usize) {
        let off = (self.pos.len() - vstart) as u32;
        for k in vstart..self.pos.len() {
            let s = Surf {
                pos: self.pos.get(k).copied().unwrap_or_default(),
                color: self.col.get(k).copied().unwrap_or([255; 4]),
                mat: self.mat.get(k).copied().unwrap_or_default(),
                uv: self.uv.get(k).copied().unwrap_or_default(),
            };
            let n = -self.nrm.get(k).copied().unwrap_or(Vec3::Y);
            let i = self.vertex(s, n) as usize;
            let sk = self.skin.get(k).copied();
            if let (Some(w), Some(d)) = (sk, self.skin.get_mut(i)) {
                *d = w;
            }
            let ao = self.ao.get(k).copied().unwrap_or(1.0) * 0.6;
            if let Some(a) = self.ao.get_mut(i) {
                *a = ao;
            }
        }
        let tris: Vec<u32> = self.idx.get(istart..iend).unwrap_or(&[]).to_vec();
        for t in tris.as_chunks::<3>().0 {
            if let [a, b, c] = *t
                && a as usize >= vstart
                && b as usize >= vstart
                && c as usize >= vstart
            {
                self.tri(a + off, c + off, b + off);
            }
        }
    }

    /// Mirrors geometry across x = 0 and remaps skin bones with `map`.
    pub fn mirror_x_map(&mut self, vstart: usize, istart: usize, map: impl Fn(u8) -> u8) {
        let first_new = self.pos.len();
        self.mirror_x(vstart, istart);
        for k in first_new..self.pos.len() {
            let src = self.skin.get(vstart + k - first_new).copied();
            if let (Some(w), Some(d)) = (src, self.skin.get_mut(k)) {
                *d = w.map(|(b, x)| (map(b), x));
            }
        }
    }

    /// Mirrors left-side body geometry to the right, swapping left/right bones.
    pub fn mirror_skin(&mut self, vstart: usize, istart: usize) {
        self.mirror_x_map(vstart, istart, |b| crate::anim::Bone::from_index(usize::from(b)).map_or(b, |x| x.mirror() as u8));
    }

    /// Duplicates vertices/triangles from `vstart`/`istart` mirrored across x = 0.
    pub fn mirror_x(&mut self, vstart: usize, istart: usize) {
        let off = self.pos.len() as u32 - vstart as u32;
        let vend = self.pos.len();
        for i in vstart..vend {
            let p = self.pos.get(i).copied().unwrap_or_default();
            let n = self.nrm.get(i).copied().unwrap_or(Vec3::Y);
            let s = Surf {
                pos: vec3(-p.x, p.y, p.z),
                color: self.col.get(i).copied().unwrap_or([255; 4]),
                mat: self.mat.get(i).copied().unwrap_or_default(),
                uv: self.uv.get(i).copied().unwrap_or_default(),
            };
            let k = self.vertex(s, vec3(-n.x, n.y, n.z));
            let ao = self.ao.get(i).copied().unwrap_or(1.0);
            if let Some(a) = self.ao.get_mut(k as usize) {
                *a = ao;
            }
        }
        let tris: Vec<u32> = self.idx.get(istart..).unwrap_or(&[]).to_vec();
        for t in tris.as_chunks::<3>().0 {
            let s = vstart as u32;
            if let [a, b, c] = *t
                && a >= s
                && b >= s
                && c >= s
            {
                self.tri(a + off, c + off, b + off);
            }
        }
    }

    pub fn append(&mut self, o: &Geo) {
        let off = self.pos.len() as u32;
        self.pos.extend_from_slice(&o.pos);
        self.nrm.extend_from_slice(&o.nrm);
        self.uv.extend_from_slice(&o.uv);
        self.col.extend_from_slice(&o.col);
        self.mat.extend_from_slice(&o.mat);
        self.ao.extend_from_slice(&o.ao);
        self.skin.extend_from_slice(&o.skin);
        self.idx.extend(o.idx.iter().map(|i| i + off));
    }

    pub fn set_skin(&mut self, start: usize, w: Influences) {
        for s in self.skin.iter_mut().skip(start) {
            *s = w;
        }
    }

    pub fn bounds(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for &p in &self.pos {
            b.grow(p);
        }
        b
    }

    fn indices16(&self) -> Vec<u16> {
        if self.pos.len() > usize::from(u16::MAX) {
            return Vec::new();
        }
        self.idx.iter().map(|&i| i as u16).collect()
    }

    pub fn to_static(&self) -> StaticMesh {
        let vertices = (0..self.pos.len())
            .map(|i| Vertex {
                pos: self.pos.get(i).copied().unwrap_or_default().to_array(),
                normal: pack_normal(self.nrm.get(i).copied().unwrap_or(Vec3::Y), self.ao.get(i).copied().unwrap_or(1.0)),
                uv: self.uv.get(i).copied().unwrap_or_default(),
                color: self.col.get(i).copied().unwrap_or([255; 4]),
                material: self.mat.get(i).copied().unwrap_or_default(),
            })
            .collect();
        StaticMesh { vertices, indices: self.indices16(), bounds: self.bounds() }
    }

    pub fn to_skinned(&self, skeleton: Skeleton) -> SkinnedMesh {
        let vertices = (0..self.pos.len())
            .map(|i| {
                let (bones, weights) = quantize(self.skin.get(i).copied().unwrap_or([(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]));
                SkinVertex {
                    pos: self.pos.get(i).copied().unwrap_or_default().to_array(),
                    normal: pack_normal(self.nrm.get(i).copied().unwrap_or(Vec3::Y), self.ao.get(i).copied().unwrap_or(1.0)),
                    uv: self.uv.get(i).copied().unwrap_or_default(),
                    color: self.col.get(i).copied().unwrap_or([255; 4]),
                    material: self.mat.get(i).copied().unwrap_or_default(),
                    bones,
                    weights,
                }
            })
            .collect();
        SkinnedMesh { vertices, indices: self.indices16(), skeleton, bounds: self.bounds() }
    }
}

/// Quantises influences to u8 weights that sum to exactly 255, heaviest first.
pub fn quantize(mut w: Influences) -> ([u8; 4], [u8; 4]) {
    w.sort_by(|a, b| b.1.total_cmp(&a.1));
    let sum: f32 = w.iter().map(|x| x.1.max(0.0)).sum();
    if sum <= 1e-6 {
        return ([w[0].0, 0, 0, 0], [255, 0, 0, 0]);
    }
    let mut q = w.map(|x| ((x.1.max(0.0) / sum) * 255.0 + 0.5) as i32);
    let total: i32 = q.iter().sum();
    q[0] += 255 - total;
    let q = q.map(|v| v.clamp(0, 255) as u8);
    let bones = [w[0].0, if q[1] > 0 { w[1].0 } else { w[0].0 }, if q[2] > 0 { w[2].0 } else { w[0].0 }, if q[3] > 0 { w[3].0 } else { w[0].0 }];
    (bones, q)
}

pub fn mat_of(class: Material, roughness: f32) -> [u8; 4] {
    material(roughness, 0.0, 0.0, class)
}

/// Point on a uniform Catmull-Rom spline through `pts` at parameter `t` in [0, 1].
pub fn spline(pts: &[f32], t: f32) -> f32 {
    let n = pts.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return pts.first().copied().unwrap_or(0.0);
    }
    let x = t.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (x.floor() as usize).min(n - 2);
    let f = x - i as f32;
    let g = |k: isize| pts.get((i as isize + k).clamp(0, n as isize - 1) as usize).copied().unwrap_or(0.0);
    let (p0, p1, p2, p3) = (g(-1), g(0), g(1), g(2));
    0.5 * (2.0 * p1 + (-p0 + p2) * f + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f * f + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * f * f * f)
}

/// Piecewise-linear lookup in a sorted (x, y) table, clamped at both ends.
pub fn table(pts: &[(f32, f32)], x: f32) -> f32 {
    let mut prev: Option<(f32, f32)> = None;
    for &(px, py) in pts {
        if x <= px {
            return match prev {
                Some((ax, ay)) if px > ax => ay + (py - ay) * ((x - ax) / (px - ax)),
                _ => py,
            };
        }
        prev = Some((px, py));
    }
    prev.map_or(0.0, |p| p.1)
}

/// Smooth curve through sorted (x, y) knots (cubic Hermite with secant tangents), clamped.
pub fn curve(pts: &[(f32, f32)], x: f32) -> f32 {
    curve_fn(pts.len(), |i| pts.get(i).copied().unwrap_or((0.0, 0.0)), x)
}

/// `curve` over knots produced by an accessor, so table columns need no allocation.
pub fn curve_fn(n: usize, at: impl Fn(usize) -> (f32, f32), x: f32) -> f32 {
    if n == 0 {
        return 0.0;
    }
    let (x0, y0) = at(0);
    if x <= x0 || n == 1 {
        return y0;
    }
    for k in 1..n {
        let ((ax, ay), (bx, by)) = (at(k - 1), at(k));
        if x <= bx {
            let span = (bx - ax).max(1e-6);
            let f = (x - ax) / span;
            let m0 = if k >= 2 {
                let p = at(k - 2);
                (by - p.1) / (bx - p.0).max(1e-6)
            } else {
                (by - ay) / span
            };
            let m1 = if k + 1 < n {
                let p = at(k + 1);
                (p.1 - ay) / (p.0 - ax).max(1e-6)
            } else {
                (by - ay) / span
            };
            let (f2, f3) = (f * f, f * f * f);
            return (2.0 * f3 - 3.0 * f2 + 1.0) * ay + (f3 - 2.0 * f2 + f) * span * m0 + (-2.0 * f3 + 3.0 * f2) * by + (f3 - f2) * span * m1;
        }
    }
    at(n - 1).1
}

/// Column `k` (0-based after the x column) of a 5-column knot table.
pub fn curve5(t: &[(f32, f32, f32, f32, f32)], k: usize, x: f32) -> f32 {
    curve_fn(
        t.len(),
        |i| {
            let r = t.get(i).copied().unwrap_or_default();
            (r.0, [r.1, r.2, r.3, r.4].get(k).copied().unwrap_or(0.0))
        },
        x,
    )
}

/// Superellipse radius of a section with half-extents `a` (sides) and `f`/`b` (front/back, -z/+z)
/// at angle `th` (0 = +x, increasing toward -z), exponent `e` (2 = ellipse, larger = boxier).
pub fn section(a: f32, f: f32, b: f32, e: f32, th: f32) -> Vec3 {
    let (s, c) = th.sin_cos();
    let d = if s >= 0.0 { f } else { b };
    let k = (c.abs().powf(e) / a.max(1e-5).powf(e) + s.abs().powf(e) / d.max(1e-5).powf(e)).powf(-1.0 / e);
    vec3(c * k, 0.0, -s * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantized_weights_sum() {
        for w in [[(1u8, 0.3f32), (2, 0.3), (3, 0.3), (4, 0.1)], [(5, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)], [(1, 0.0), (2, 0.0), (3, 0.0), (4, 0.0)]] {
            let (_, q) = quantize(w);
            assert_eq!(q.iter().map(|&x| u32::from(x)).sum::<u32>(), 255);
        }
    }

    #[test]
    fn grid_winding_matches_normals() {
        let mut g = Geo::new();
        g.grid(12, 6, true, false, |i, j| {
            let a = i as f32 / 12.0 * crate::math::TAU;
            Surf::new(vec3(a.cos(), j as f32 * 0.2, -a.sin()), [255; 4], [0; 4])
        });
        for (p, n) in g.pos.iter().zip(&g.nrm) {
            assert!(vec3(p.x, 0.0, p.z).dot(*n) > 0.5);
        }
    }

    #[test]
    fn curve_interpolates_knots() {
        let k = [(0.0, 1.0), (0.3, 2.0), (1.0, 0.5)];
        for &(x, y) in &k {
            assert!((curve(&k, x) - y).abs() < 1e-4);
        }
    }
}
