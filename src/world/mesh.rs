use crate::gfx::{Instance, Material, Vertex, material, pack_normal};
use crate::math::{Aabb, Vec2, Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    Terrain,
    Opaque,
    Glass,
    Water,
}

pub const LAYERS: [Layer; 4] = [Layer::Terrain, Layer::Opaque, Layer::Glass, Layer::Water];

#[derive(Clone, Debug)]
pub struct MeshPart {
    pub layer: Layer,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub bounds: Aabb,
}

impl MeshPart {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Surf {
    pub color: [u8; 4],
    pub mat: [u8; 4],
    pub ao: f32,
}

pub fn surf(class: Material, rgb: [u8; 3], rough: f32) -> Surf {
    Surf { color: [rgb[0], rgb[1], rgb[2], 255], mat: material(rough, 0.0, 0.0, class), ao: 1.0 }
}

impl Surf {
    pub fn metal(mut self, m: f32) -> Surf {
        self.mat[1] = crate::gfx::pack_unorm(m);
        self
    }
    pub fn emissive(mut self, e: f32) -> Surf {
        self.mat[2] = crate::gfx::pack_unorm(e);
        self
    }
    pub fn ao(mut self, ao: f32) -> Surf {
        self.ao = ao;
        self
    }
    pub fn alpha(mut self, a: u8) -> Surf {
        self.color[3] = a;
        self
    }
    pub fn shade(mut self, f: f32) -> Surf {
        for c in self.color.iter_mut().take(3) {
            *c = (f32::from(*c) * f).clamp(0.0, 255.0) as u8;
        }
        self
    }
}

#[derive(Default)]
struct Acc {
    v: Vec<Vertex>,
    i: Vec<u32>,
}

#[derive(Default)]
pub struct MeshBuilder {
    acc: [Acc; 4],
}

fn layer_slot(l: Layer) -> usize {
    match l {
        Layer::Terrain => 0,
        Layer::Opaque => 1,
        Layer::Glass => 2,
        Layer::Water => 3,
    }
}

fn world_uv(p: Vec3, n: Vec3) -> [f32; 2] {
    if n.y.abs() > 0.7 {
        return [p.x, p.z];
    }
    let t = vec3(-n.z, 0.0, n.x).normalize_or(Vec3::X);
    [p.dot(t), p.y]
}

impl MeshBuilder {
    pub fn new() -> MeshBuilder {
        MeshBuilder::default()
    }

    fn acc(&mut self, l: Layer) -> &mut Acc {
        let s = layer_slot(l);
        match s {
            0 => &mut self.acc[0],
            1 => &mut self.acc[1],
            2 => &mut self.acc[2],
            _ => &mut self.acc[3],
        }
    }

    pub fn vertex_count(&self, l: Layer) -> u32 {
        let s = layer_slot(l);
        self.acc.get(s).map_or(0, |a| a.v.len() as u32)
    }

    pub fn vert(&mut self, l: Layer, p: Vec3, n: Vec3, s: &Surf) -> u32 {
        let a = self.acc(l);
        let id = a.v.len() as u32;
        a.v.push(Vertex { pos: p.to_array(), normal: pack_normal(n, s.ao), uv: world_uv(p, n), color: s.color, material: s.mat });
        id
    }

    pub fn vert_full(&mut self, l: Layer, v: Vertex) -> u32 {
        let a = self.acc(l);
        let id = a.v.len() as u32;
        a.v.push(v);
        id
    }

    pub fn tri_idx(&mut self, l: Layer, a: u32, b: u32, c: u32) {
        self.acc(l).i.extend_from_slice(&[a, b, c]);
    }

    pub fn tri(&mut self, l: Layer, p: [Vec3; 3], s: &Surf) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let a = self.vert(l, p[0], n, s);
        let b = self.vert(l, p[1], n, s);
        let c = self.vert(l, p[2], n, s);
        self.tri_idx(l, a, b, c);
    }

    pub fn quad(&mut self, l: Layer, p: [Vec3; 4], s: &Surf) {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y);
        self.quad_n(l, p, n, s);
    }

    pub fn quad_n(&mut self, l: Layer, p: [Vec3; 4], n: Vec3, s: &Surf) {
        let a = self.vert(l, p[0], n, s);
        let b = self.vert(l, p[1], n, s);
        let c = self.vert(l, p[2], n, s);
        let d = self.vert(l, p[3], n, s);
        self.tri_idx(l, a, b, c);
        self.tri_idx(l, a, c, d);
    }

    pub fn quad2(&mut self, l: Layer, p: [Vec3; 4], s: &Surf) {
        self.quad(l, p, s);
        self.quad(l, [p[1], p[0], p[3], p[2]], s);
    }

    /// Oriented box: centre, half-extent vectors along its three axes.
    pub fn obox(&mut self, l: Layer, c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, s: &Surf) {
        let corner = |sx: f32, sy: f32, sz: f32| c + ax * sx + ay * sy + az * sz;
        let faces: [[(f32, f32, f32); 4]; 6] = [
            [(1., -1., 1.), (1., -1., -1.), (1., 1., -1.), (1., 1., 1.)],
            [(-1., -1., -1.), (-1., -1., 1.), (-1., 1., 1.), (-1., 1., -1.)],
            [(-1., 1., 1.), (1., 1., 1.), (1., 1., -1.), (-1., 1., -1.)],
            [(-1., -1., -1.), (1., -1., -1.), (1., -1., 1.), (-1., -1., 1.)],
            [(-1., -1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., 1., 1.)],
            [(1., -1., -1.), (-1., -1., -1.), (-1., 1., -1.), (1., 1., -1.)],
        ];
        let flip = ax.cross(ay).dot(az) < 0.0;
        for f in faces {
            let mut q = f.map(|(x, y, z)| corner(x, y, z));
            if flip {
                q.swap(1, 3);
            }
            self.quad(l, q, s);
        }
    }

    pub fn abox(&mut self, l: Layer, min: Vec3, max: Vec3, s: &Surf) {
        let c = (min + max) * 0.5;
        let h = (max - min) * 0.5;
        self.obox(l, c, vec3(h.x, 0.0, 0.0), vec3(0.0, h.y, 0.0), vec3(0.0, 0.0, h.z), s);
    }

    /// Box standing on `base` with footprint axes `u` (unit, horizontal) and `w = Y x u`.
    pub fn post(&mut self, l: Layer, base: Vec3, u: Vec3, half_u: f32, half_w: f32, h: f32, s: &Surf) {
        let w = vec3(u.z, 0.0, -u.x);
        self.obox(l, base + Vec3::Y * (h * 0.5), u * half_u, Vec3::Y * (h * 0.5), w * half_w, s);
    }

    pub fn cylinder(&mut self, l: Layer, base: Vec3, r0: f32, r1: f32, h: f32, segs: u32, s: &Surf, cap: bool) {
        self.lathe(l, base, &[(r0, 0.0), (r1, h)], segs, s);
        if cap && r1 > 0.0 {
            let top = base + Vec3::Y * h;
            let c = self.vert(l, top, Vec3::Y, s);
            let first = self.vertex_count(l);
            for i in 0..segs {
                let a = i as f32 / segs as f32 * crate::math::TAU;
                self.vert(l, top + vec3(a.cos() * r1, 0.0, a.sin() * r1), Vec3::Y, s);
            }
            for i in 0..segs {
                self.tri_idx(l, c, first + (i + 1) % segs, first + i);
            }
        }
    }

    /// Surface of revolution around +Y through `base`; profile is (radius, height) bottom to top.
    pub fn lathe(&mut self, l: Layer, base: Vec3, profile: &[(f32, f32)], segs: u32, s: &Surf) {
        let segs = segs.max(3);
        let rings = profile.len() as u32;
        if rings < 2 {
            return;
        }
        let first = self.vertex_count(l);
        for (k, &(r, y)) in profile.iter().enumerate() {
            let prev = profile.get(k.saturating_sub(1)).copied().unwrap_or((r, y));
            let next = profile.get(k + 1).copied().unwrap_or((r, y));
            let dr = next.0 - prev.0;
            let dy = next.1 - prev.1;
            for i in 0..=segs {
                let a = i as f32 / segs as f32 * crate::math::TAU;
                let (sa, ca) = a.sin_cos();
                let n = vec3(ca * dy, -dr, sa * dy).normalize_or(Vec3::Y);
                self.vert(l, base + vec3(ca * r, y, sa * r), n, s);
            }
        }
        let stride = segs + 1;
        for k in 0..rings - 1 {
            for i in 0..segs {
                let a = first + k * stride + i;
                let b = a + stride;
                self.tri_idx(l, a, b, a + 1);
                self.tri_idx(l, a + 1, b, b + 1);
            }
        }
    }

    /// Vertical prism over a CCW (positive area) footprint.
    pub fn prism(&mut self, l: Layer, poly: &[Vec2], y0: f32, y1: f32, s: &Surf, top: bool) {
        let n = poly.len();
        for (i, a) in poly.iter().enumerate() {
            let Some(b) = poly.get((i + 1) % n.max(1)) else {
                continue;
            };
            self.quad(l, [b.extend(y0), a.extend(y0), a.extend(y1), b.extend(y1)], s);
        }
        if top && n >= 3 {
            let base = self.vertex_count(l);
            for p in poly {
                self.vert(l, p.extend(y1), Vec3::Y, s);
            }
            for i in 1..n as u32 - 1 {
                self.tri_idx(l, base, base + i + 1, base + i);
            }
        }
    }

    pub fn ribbon(&mut self, l: Layer, left: &[Vec3], right: &[Vec3], s: &Surf) {
        let base = self.vertex_count(l);
        let n = left.len().min(right.len());
        if n < 2 {
            return;
        }
        for (a, b) in left.iter().zip(right.iter()).take(n) {
            self.vert(l, *a, Vec3::Y, s);
            self.vert(l, *b, Vec3::Y, s);
        }
        for i in 0..n as u32 - 1 {
            let a = base + i * 2;
            self.tri_idx(l, a, a + 1, a + 3);
            self.tri_idx(l, a, a + 3, a + 2);
        }
        self.fix_normals(l, base);
    }

    pub fn fix_normals(&mut self, l: Layer, from_vertex: u32) {
        let a = self.acc(l);
        let mut acc = vec![Vec3::ZERO; a.v.len().saturating_sub(from_vertex as usize)];
        for t in a.i.chunks_exact(3) {
            let [i0, i1, i2] = [t[0], t[1], t[2]];
            if i0 < from_vertex || i1 < from_vertex || i2 < from_vertex {
                continue;
            }
            let p = |i: u32| a.v.get(i as usize).map_or(Vec3::ZERO, |v| Vec3 { x: v.pos[0], y: v.pos[1], z: v.pos[2] });
            let n = (p(i1) - p(i0)).cross(p(i2) - p(i0));
            for i in [i0, i1, i2] {
                if let Some(x) = acc.get_mut((i - from_vertex) as usize) {
                    *x += n;
                }
            }
        }
        for (v, n) in a.v.iter_mut().skip(from_vertex as usize).zip(acc) {
            v.normal = pack_normal(n.normalize_or(Vec3::Y), f32::from(v.normal[3]) / 255.0);
        }
    }

    pub fn append(&mut self, l: Layer, verts: &[Vertex], idx: &[u32], xf: &dyn Fn(Vertex) -> Vertex) {
        let a = self.acc(l);
        let base = a.v.len() as u32;
        a.v.extend(verts.iter().map(|v| xf(*v)));
        a.i.extend(idx.iter().map(|i| i + base));
    }

    pub fn triangles(&self) -> usize {
        self.acc.iter().map(|a| a.i.len() / 3).sum()
    }

    pub fn finish(self) -> Vec<MeshPart> {
        let mut out = Vec::new();
        for (layer, a) in LAYERS.iter().zip(self.acc) {
            if a.i.is_empty() {
                continue;
            }
            let mut b = Aabb::EMPTY;
            for v in &a.v {
                b.grow(vec3(v.pos[0], v.pos[1], v.pos[2]));
            }
            out.push(MeshPart { layer: *layer, vertices: a.v, indices: a.i, bounds: b });
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct InstanceBatch {
    pub prop: crate::world::props::PropKind,
    pub instances: Vec<Instance>,
    pub bounds: Aabb,
}

pub fn instance(pos: Vec3, yaw: f32, scale: Vec3, tint: [f32; 4]) -> Instance {
    let (s, c) = yaw.sin_cos();
    Instance {
        rows: [[c * scale.x, 0.0, s * scale.z, pos.x], [0.0, scale.y, 0.0, pos.y], [-s * scale.x, 0.0, c * scale.z, pos.z]],
        tint,
    }
}
