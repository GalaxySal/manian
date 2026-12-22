use crate::ffi::{self, Vertex};
use crate::math::*;
use crate::tex;
use std::rc::Rc;

pub fn pack_n(n: V3, ao: f32) -> [u8; 4] {
    let c = |v: f32| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0 + 0.5) as u8;
    [c(n.x), c(n.y), c(n.z), (ao.clamp(0.0, 1.0) * 255.0) as u8]
}
pub fn rgb(r: f32, g: f32, b: f32, gloss: f32) -> [u8; 4] {
    [r, g, b, gloss].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)
}
pub fn shade(c: [u8; 4], k: f32) -> [u8; 4] {
    [(f32::from(c[0]) * k).min(255.0) as u8, (f32::from(c[1]) * k).min(255.0) as u8, (f32::from(c[2]) * k).min(255.0) as u8, c[3]]
}
/// Key colour replaced by the instance or object tint.
pub const PAINT: [u8; 4] = [255, 0, 255, 210];
pub const WHITE: [u8; 4] = [255, 255, 255, 40];

#[derive(Clone, Default)]
pub struct Mesh {
    pub verts: Vec<Vertex>,
    pub tris: Vec<(u8, Vec<u32>)>,
}

impl Mesh {
    pub fn is_empty(&self) -> bool {
        self.verts.is_empty()
    }
    pub fn vert(&mut self, p: V3, n: V3, uv: [f32; 2], col: [u8; 4], ao: f32) -> u32 {
        self.verts.push(Vertex { pos: p.arr(), nrm: pack_n(n, ao), uv, col });
        self.verts.len() as u32 - 1
    }
    fn list(&mut self, mat: usize) -> Option<&mut Vec<u32>> {
        let m = mat as u8;
        if !self.tris.iter().any(|t| t.0 == m) {
            self.tris.push((m, Vec::new()));
        }
        self.tris.iter_mut().find(|t| t.0 == m).map(|t| &mut t.1)
    }
    pub fn tri(&mut self, mat: usize, i: [u32; 3]) {
        if let Some(l) = self.list(mat) {
            l.extend(i);
        }
    }
    /// Quad with corners counter-clockwise seen from the front.
    pub fn quad(&mut self, mat: usize, p: [V3; 4], uv: [[f32; 2]; 4], col: [u8; 4]) {
        self.quad_ao(mat, p, uv, col, [1.0; 4]);
    }
    pub fn quad_ao(&mut self, mat: usize, p: [V3; 4], uv: [[f32; 2]; 4], col: [u8; 4], ao: [f32; 4]) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]).norm();
        let a = self.vert(p[0], n, uv[0], col, ao[0]);
        self.vert(p[1], n, uv[1], col, ao[1]);
        self.vert(p[2], n, uv[2], col, ao[2]);
        self.vert(p[3], n, uv[3], col, ao[3]);
        if let Some(l) = self.list(mat) {
            l.extend([a, a + 1, a + 2, a, a + 2, a + 3]);
        }
    }
    /// Vertical wall from a to b (left to right seen from the front), uv in metres / `scale`.
    pub fn wall(&mut self, mat: usize, a: V3, b: V3, h: f32, scale: f32, col: [u8; 4]) {
        let l = (b - a).len() / scale;
        let t = UP * h;
        self.quad(mat, [a, b, b + t, a + t], [[0.0, h / scale], [l, h / scale], [l, 0.0], [0.0, 0.0]], col);
    }
    pub fn poly(&mut self, mat: usize, pts: &[V3], scale: f32, col: [u8; 4]) {
        let Some((&a, rest)) = pts.split_first() else { return };
        let (Some(&b), Some(&c)) = (rest.first(), rest.get(1)) else { return };
        let n = (b - a).cross(c - a).norm();
        let base = self.verts.len() as u32;
        for p in pts {
            self.vert(*p, n, [p.x / scale, p.z / scale], col, 1.0);
        }
        for i in 1..pts.len() as u32 - 1 {
            self.tri(mat, [base, base + i, base + i + 1]);
        }
    }
    pub fn boxed(&mut self, mat: usize, xf: Xf, half: V3, scale: f32, col: [u8; 4]) {
        let faces = [
            (xf.x, xf.y, xf.z, half.x, half.y, half.z),
            (-xf.x, xf.y, -xf.z, half.x, half.y, half.z),
            (-xf.z, xf.y, xf.x, half.z, half.y, half.x),
            (xf.z, xf.y, -xf.x, half.z, half.y, half.x),
            (xf.x, -xf.z, xf.y, half.x, half.z, half.y),
            (xf.x, xf.z, -xf.y, half.x, half.z, half.y),
        ];
        for (r, u, n, hr, hu, hn) in faces {
            let c = xf.t + n * hn;
            let (r2, u2) = (r * hr, u * hu);
            let (w, h) = (2.0 * hr / scale, 2.0 * hu / scale);
            self.quad(mat, [c - r2 - u2, c + r2 - u2, c + r2 + u2, c - r2 + u2], [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]], col);
        }
    }
    /// Tapered tube through points with radii.
    pub fn tube(&mut self, mat: usize, path: &[(V3, f32)], sides: u32, col: [u8; 4], cap: bool) {
        let mut prev = None;
        for (i, (p, r)) in path.iter().enumerate() {
            let next = path.get(i + 1).or(path.get(i)).map_or(*p, |q| q.0);
            let last = path.get(i.wrapping_sub(1)).or(path.get(i)).map_or(*p, |q| q.0);
            let d = (next - last).norm();
            let side = if d.y.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { UP };
            let a = d.cross(side).norm();
            let b = d.cross(a);
            let start = self.verts.len() as u32;
            for s in 0..=sides {
                let (sn, cs) = (s as f32 / sides as f32 * TAU).sin_cos();
                let n = a * cs + b * sn;
                self.vert(*p + n * *r, n, [s as f32 / sides as f32, i as f32 * 0.7], col, 1.0);
            }
            if let Some(q) = prev {
                let q: u32 = q;
                for s in 0..sides {
                    self.tri(mat, [q + s, q + s + 1, start + s + 1]);
                    self.tri(mat, [q + s, start + s + 1, start + s]);
                }
            }
            if cap && i + 1 == path.len() {
                let c = self.vert(*p, d, [0.5, 0.5], col, 1.0);
                for s in 0..sides {
                    self.tri(mat, [c, start + s, start + s + 1]);
                }
            }
            prev = Some(start);
        }
    }
    pub fn append(&mut self, o: &Mesh, xf: Xf, tint: Option<[u8; 4]>) {
        let base = self.verts.len() as u32;
        for v in &o.verts {
            let mut v = *v;
            v.pos = xf.point(v3(v.pos[0], v.pos[1], v.pos[2])).arr();
            let n = xf.dir(v3(f32::from(v.nrm[0]) / 127.5 - 1.0, f32::from(v.nrm[1]) / 127.5 - 1.0, f32::from(v.nrm[2]) / 127.5 - 1.0)).norm();
            v.nrm = pack_n(n, f32::from(v.nrm[3]) / 255.0);
            if let Some(t) = tint
                && v.col == PAINT
            {
                v.col = t;
            }
            self.verts.push(v);
        }
        for (m, l) in &o.tris {
            if let Some(d) = self.list(*m as usize) {
                d.extend(l.iter().map(|i| i + base));
            }
        }
    }
    pub fn upload(&self) -> Gpu {
        let mut all: Vec<u32> = Vec::new();
        let mut parts = Vec::new();
        for (m, l) in &self.tris {
            if !l.is_empty() {
                parts.push(Part { mat: *m, first: all.len() as u32, count: l.len() as u32 });
                all.extend(l);
            }
        }
        let mut lo = v3(f32::MAX, f32::MAX, f32::MAX);
        let mut hi = -lo;
        for v in &self.verts {
            lo = v3(lo.x.min(v.pos[0]), lo.y.min(v.pos[1]), lo.z.min(v.pos[2]));
            hi = v3(hi.x.max(v.pos[0]), hi.y.max(v.pos[1]), hi.z.max(v.pos[2]));
        }
        if self.verts.is_empty() {
            return Gpu::default();
        }
        Gpu { vb: ffi::buffer(0, &self.verts), ib: index_buffer(&all, self.verts.len()), count: all.len() as u32, parts, center: (lo + hi) * 0.5, radius: (hi - lo).len() * 0.5 }
    }
}

pub fn index_buffer(all: &[u32], verts: usize) -> u32 {
    if verts < 65536 { ffi::buffer(1, &all.iter().map(|i| *i as u16).collect::<Vec<_>>()) } else { ffi::buffer(2, all) }
}

#[derive(Clone, Copy)]
pub struct Part {
    pub mat: u8,
    pub first: u32,
    pub count: u32,
}
#[derive(Default)]
pub struct Gpu {
    pub vb: u32,
    pub ib: u32,
    pub count: u32,
    pub parts: Vec<Part>,
    pub center: V3,
    pub radius: f32,
}
impl Drop for Gpu {
    fn drop(&mut self) {
        ffi::buffer_free(self.vb);
        ffi::buffer_free(self.ib);
    }
}
pub type Shared = Rc<Gpu>;

pub fn is_cutout(mat: u8) -> bool {
    matches!(mat as usize, tex::LEAF | tex::RAIL | tex::BLADES)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of triangles whose winding agrees with their vertex normals.
    fn outward(m: &Mesh) -> f32 {
        let (mut good, mut all) = (0, 0);
        let at =
            |i: u32| m.verts.get(i as usize).map(|v| (v3(v.pos[0], v.pos[1], v.pos[2]), v3(f32::from(v.nrm[0]) - 127.5, f32::from(v.nrm[1]) - 127.5, f32::from(v.nrm[2]) - 127.5))).unwrap_or_default();
        for [a, b, c] in m.tris.iter().flat_map(|(_, l)| l.as_chunks::<3>().0) {
            let (a, b, c) = (at(*a), at(*b), at(*c));
            let n = (b.0 - a.0).cross(c.0 - a.0);
            if n.len() > 1e-9 {
                all += 1;
                good += i32::from(n.dot(a.1 + b.1 + c.1) > 0.0);
            }
        }
        good as f32 / all.max(1) as f32
    }
    #[test]
    fn surfaces_face_outward() {
        let mut m = Mesh::default();
        m.boxed(0, Xf::ID, v3(1.0, 2.0, 3.0), 1.0, WHITE);
        assert_eq!(outward(&m), 1.0, "box");
        for end in [v3(0.0, 0.0, 1.0), v3(0.0, 1.0, 0.0), v3(1.0, 0.0, -1.0), v3(0.0, -1.0, 0.2)] {
            let mut m = Mesh::default();
            m.tube(0, &[(V3::default(), 0.1), (end, 0.1)], 8, WHITE, true);
            assert_eq!(outward(&m), 1.0, "tube {end:?}");
        }
        let report = |name: String, m: &Mesh| (!m.verts.is_empty() && outward(m) < 0.985).then(|| format!("{name} {:.3}", outward(m)));
        let props = (crate::props::LAMP..crate::props::KINDS)
            .filter(|k| ![crate::props::BALE, crate::props::FOUNTAIN, crate::props::WHEAT, crate::props::SUNFLOWER].contains(k))
            .flat_map(|k| [false, true].map(|l| report(format!("prop {k} {l}"), &crate::props::build(k, l))));
        let guns = (1..crate::weapons::ALL.len()).map(|k| report(format!("gun {k}"), &crate::weapons::model(k)));
        let mut round = Mesh::default();
        crate::interior::soft(&mut round, 0, Xf::ID, v3(1.0, 0.5, 0.3), 0.1, WHITE);
        let w = crate::world::World::generate();
        let homes = (0..60).flat_map(|k| crate::city::buildings(&w, (24 + k % 10, 330 + k / 10))).flat_map(|b| {
            [0, 1, 2].map(|d| {
                let mut m = Mesh::default();
                crate::city::emit(&mut m, &b, d);
                report(format!("{:?} {:?} detail {d}", b.usage, b.roof), &m)
            })
        });
        let cars = (0..crate::cars::COUNT).flat_map(|i| {
            let (_, a, b, l, k, h, [fork, crank, _]) = crate::cars::shape(i);
            [
                ("fork", fork),
                ("crank", crank),
                ("near", a.0),
                ("glass", a.1),
                ("far", b.0),
                ("front", l.into_iter().next().unwrap_or_default()),
                ("beacon", k.into_iter().next().unwrap_or_default()),
                ("wheel", h.into_iter().next().unwrap_or_default()),
            ]
            .map(|(n, m)| report(format!("car {i} {n}"), &m))
        });
        let mut bad: Vec<String> = props
            .chain(guns)
            .chain([report("soft".into(), &round)])
            .chain(crate::bikes::helmets().map(|m| report("helmet".into(), &m)))
            .chain(crate::wear::hats().map(|m| report("hat".into(), &m)))
            .chain(homes)
            .chain(cars)
            .flatten()
            .collect();
        bad.sort();
        bad.dedup();
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
