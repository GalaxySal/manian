use crate::assets::MatKey;
use crate::core::geom::Aabb;
use crate::core::math::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use crate::gfx::{VertexSkinned, VertexStatic, pack_normal, pack_unorm4};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surf {
    pub color: [f32; 4],
    pub roughness: f32,
    pub metal: f32,
    pub emissive: f32,
    pub ao: f32,
}

impl Default for Surf {
    fn default() -> Self {
        Surf { color: [1.0; 4], roughness: 0.8, metal: 0.0, emissive: 0.0, ao: 1.0 }
    }
}

impl Surf {
    pub fn color(r: f32, g: f32, b: f32) -> Surf {
        Surf { color: [r, g, b, 1.0], ..Surf::default() }
    }
    pub fn rough(mut self, r: f32) -> Surf {
        self.roughness = r;
        self
    }
    pub fn metal(mut self, m: f32) -> Surf {
        self.metal = m;
        self
    }
    pub fn emissive(mut self, e: f32) -> Surf {
        self.emissive = e;
        self
    }
    pub fn ao(mut self, a: f32) -> Surf {
        self.ao = a;
        self
    }
    fn packed_color(&self) -> [u8; 4] {
        pack_unorm4(self.color)
    }
    fn packed_extra(&self) -> [u8; 4] {
        pack_unorm4([self.roughness, self.metal, self.emissive, self.ao])
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub vertices: Vec<VertexStatic>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct SkinnedMeshData {
    pub vertices: Vec<VertexSkinned>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub parts: BTreeMap<MatKey, MeshData>,
}

impl Model {
    pub fn part(&mut self, mat: MatKey) -> &mut MeshData {
        self.parts.entry(mat).or_default()
    }
    pub fn merge(&mut self, other: &Model, m: &Mat4) {
        for (mat, mesh) in &other.parts {
            self.part(*mat).append_transformed(mesh, m);
        }
    }
    pub fn bounds(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for mesh in self.parts.values() {
            for v in &mesh.vertices {
                b.grow(vec3(v.pos[0], v.pos[1], v.pos[2]));
            }
        }
        b
    }
    pub fn triangle_count(&self) -> usize {
        self.parts.values().map(|m| m.indices.len() / 3).sum()
    }
}

pub fn vertex(p: Vec3, n: Vec3, uv: Vec2, s: &Surf) -> VertexStatic {
    VertexStatic { pos: p.to_array(), normal: pack_normal(n), color: s.packed_color(), uv: [uv.x, uv.y], extra: s.packed_extra() }
}

impl MeshData {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
    pub fn base(&self) -> u32 {
        self.vertices.len() as u32
    }
    pub fn push_vertex(&mut self, v: VertexStatic) -> u32 {
        self.vertices.push(v);
        self.vertices.len() as u32 - 1
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }
    pub fn quad(&mut self, p: [Vec3; 4], uv: [Vec2; 4], s: &Surf) {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y);
        let b = self.base();
        for (pp, tt) in p.iter().zip(uv.iter()) {
            self.vertices.push(vertex(*pp, n, *tt, s));
        }
        self.indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    pub fn quad_auto_uv(&mut self, p: [Vec3; 4], uv_scale: f32, s: &Surf) {
        let u = (p[1] - p[0]).length() * uv_scale;
        let v = (p[3] - p[0]).length() * uv_scale;
        self.quad(p, [vec2(0.0, v), vec2(u, v), vec2(u, 0.0), vec2(0.0, 0.0)], s);
    }
    pub fn add_box(&mut self, center: Vec3, half: Vec3, rot: Quat, uv_scale: f32, s: &Surf) {
        let c = |x: f32, y: f32, z: f32| center + rot.rotate(vec3(x * half.x, y * half.y, z * half.z));
        let faces = [
            [c(-1.0, -1.0, 1.0), c(1.0, -1.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0)],
            [c(1.0, -1.0, -1.0), c(-1.0, -1.0, -1.0), c(-1.0, 1.0, -1.0), c(1.0, 1.0, -1.0)],
            [c(1.0, -1.0, 1.0), c(1.0, -1.0, -1.0), c(1.0, 1.0, -1.0), c(1.0, 1.0, 1.0)],
            [c(-1.0, -1.0, -1.0), c(-1.0, -1.0, 1.0), c(-1.0, 1.0, 1.0), c(-1.0, 1.0, -1.0)],
            [c(-1.0, 1.0, 1.0), c(1.0, 1.0, 1.0), c(1.0, 1.0, -1.0), c(-1.0, 1.0, -1.0)],
            [c(-1.0, -1.0, -1.0), c(1.0, -1.0, -1.0), c(1.0, -1.0, 1.0), c(-1.0, -1.0, 1.0)],
        ];
        for f in faces {
            self.quad_auto_uv(f, uv_scale, s);
        }
    }
    pub fn add_cylinder(&mut self, base: Vec3, axis: Vec3, radii: (f32, f32), segments: u32, caps: bool, s: &Surf) {
        let (radius_bottom, radius_top) = radii;
        let seg = segments.max(3);
        let up = axis.normalize_or(Vec3::Y);
        let h = axis.length();
        let side = if up.y.abs() < 0.99 { Vec3::Y } else { Vec3::X };
        let t1 = up.cross(side).normalize_or(Vec3::X);
        let t2 = up.cross(t1);
        let slope = (radius_bottom - radius_top) / h.max(1e-4);
        let start = self.base();
        for i in 0..=seg {
            let a = i as f32 / seg as f32 * std::f32::consts::TAU;
            let dir = t1 * a.cos() + t2 * a.sin();
            let n = (dir + up * slope).normalize_or(dir);
            let u = i as f32 / seg as f32;
            self.vertices.push(vertex(base + dir * radius_bottom, n, vec2(u, 1.0), s));
            self.vertices.push(vertex(base + axis + dir * radius_top, n, vec2(u, 0.0), s));
        }
        for i in 0..seg {
            let a = start + i * 2;
            self.indices.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
        if caps {
            for (center, r, n) in [(base, radius_bottom, -up), (base + axis, radius_top, up)] {
                if r <= 0.0 {
                    continue;
                }
                let c = self.push_vertex(vertex(center, n, vec2(0.5, 0.5), s));
                let ring = self.base();
                for i in 0..=seg {
                    let a = i as f32 / seg as f32 * std::f32::consts::TAU;
                    let d = t1 * a.cos() + t2 * a.sin();
                    self.vertices.push(vertex(center + d * r, n, vec2(0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5), s));
                }
                for i in 0..seg {
                    if n.dot(up) > 0.0 {
                        self.tri(c, ring + i, ring + i + 1);
                    } else {
                        self.tri(c, ring + i + 1, ring + i);
                    }
                }
            }
        }
    }
    pub fn add_sphere(&mut self, center: Vec3, radius: Vec3, rings: u32, segments: u32, s: &Surf) {
        let rings = rings.max(2);
        let seg = segments.max(3);
        let start = self.base();
        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let phi = v * std::f32::consts::PI;
            for i in 0..=seg {
                let u = i as f32 / seg as f32;
                let th = u * std::f32::consts::TAU;
                let n = vec3(phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin());
                let p = center + n.mul_elem(radius);
                let nn = vec3(n.x / radius.x.max(1e-4), n.y / radius.y.max(1e-4), n.z / radius.z.max(1e-4)).normalize_or(n);
                self.vertices.push(vertex(p, nn, vec2(u, v), s));
            }
        }
        let row = seg + 1;
        for r in 0..rings {
            for i in 0..seg {
                let a = start + r * row + i;
                let b = a + row;
                self.indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    pub fn append_transformed(&mut self, other: &MeshData, m: &Mat4) {
        let base = self.base();
        self.vertices.reserve(other.vertices.len());
        for v in &other.vertices {
            let p = m.transform_point(vec3(v.pos[0], v.pos[1], v.pos[2]));
            let n = unpack_normal(v.normal);
            let tn = m.transform_vector(n).normalize_or(n);
            self.vertices.push(VertexStatic { pos: p.to_array(), normal: pack_normal(tn), ..*v });
        }
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }
    pub fn append(&mut self, other: &MeshData) {
        let base = self.base();
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }
    pub fn bounds(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for v in &self.vertices {
            b.grow(vec3(v.pos[0], v.pos[1], v.pos[2]));
        }
        b
    }
    pub fn recompute_normals(&mut self) {
        let mut acc = vec![Vec3::ZERO; self.vertices.len()];
        for &[a, b, c] in self.indices.as_chunks::<3>().0 {
            let p = |i: u32| self.vertices.get(i as usize).map(|v| vec3(v.pos[0], v.pos[1], v.pos[2])).unwrap_or(Vec3::ZERO);
            let n = (p(b) - p(a)).cross(p(c) - p(a));
            for i in [a, b, c] {
                if let Some(x) = acc.get_mut(i as usize) {
                    *x += n;
                }
            }
        }
        for (v, n) in self.vertices.iter_mut().zip(acc) {
            v.normal = pack_normal(n.normalize_or(Vec3::Y));
        }
    }
    pub fn indices_u16(&self) -> Option<Vec<u16>> {
        if self.vertices.len() > usize::from(u16::MAX) {
            return None;
        }
        Some(self.indices.iter().map(|&i| i as u16).collect())
    }
}

pub fn unpack_normal(n: [u8; 4]) -> Vec3 {
    let f = |b: u8| f32::from(b) / 255.0 * 2.0 - 1.0;
    vec3(f(n[0]), f(n[1]), f(n[2])).normalize_or(Vec3::Y)
}
