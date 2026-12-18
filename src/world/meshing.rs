use super::buildings::Structure;
use super::facade::{building_box, building_mesh, face, structure_mesh};
use super::mesh::{InstanceBatch, Layer, MeshBuilder, MeshPart, Surf, surf};
use super::props::{PropInstance, PropKind};
use super::roads::{RoadClass, RoadEdge, RoadSurface};
use super::zones::{Surface, Zone};
use super::{CHUNK, CHUNKS, CELL, TILE, TILES, World};
use crate::gfx::{Material, Vertex, material, pack_normal};
use crate::math::{Aabb, Vec2, Vec3, smoothstep, vec2, vec3};
use crate::noise::value2;

/// lod 0 and 1 address a tile (`tile` = tz * 4 + tx inside the chunk); lod 2 addresses a whole chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeshKey {
    pub cx: u8,
    pub cz: u8,
    pub tile: u8,
    pub lod: u8,
}

pub const LOD_FAR: u8 = 2;

impl MeshKey {
    pub fn tile(cx: usize, cz: usize, tx: usize, tz: usize, lod: u8) -> MeshKey {
        MeshKey { cx: cx as u8, cz: cz as u8, tile: (tz * TILES + tx) as u8, lod }
    }
    pub fn chunk(cx: usize, cz: usize) -> MeshKey {
        MeshKey { cx: cx as u8, cz: cz as u8, tile: 0, lod: LOD_FAR }
    }
    pub fn origin(&self) -> Vec2 {
        let base = vec2(f32::from(self.cx) * CHUNK, f32::from(self.cz) * CHUNK);
        if self.lod == LOD_FAR {
            return base;
        }
        base + vec2(f32::from(self.tile % TILES as u8) * TILE, f32::from(self.tile / TILES as u8) * TILE)
    }
    pub fn size(&self) -> f32 {
        if self.lod == LOD_FAR { CHUNK } else { TILE }
    }
    pub fn valid(&self) -> bool {
        usize::from(self.cx) < CHUNKS && usize::from(self.cz) < CHUNKS && usize::from(self.tile) < TILES * TILES && self.lod <= LOD_FAR
    }
}

#[derive(Clone, Debug)]
pub struct ChunkMesh {
    pub key: MeshKey,
    pub parts: Vec<MeshPart>,
    pub props: Vec<InstanceBatch>,
    pub bounds: Aabb,
    pub triangles: usize,
}

impl ChunkMesh {
    pub fn bytes(&self) -> usize {
        self.parts.iter().map(|p| p.vertices.len() * 32 + p.indices.len() * 4).sum::<usize>() + self.props.iter().map(|b| b.instances.len() * 64).sum::<usize>()
    }
}

fn zone_rgb(z: Zone) -> ([u8; 3], Material) {
    match z {
        Zone::Sea | Zone::Lake | Zone::River => ([150, 140, 112], Material::Sand),
        Zone::Beach => ([214, 198, 156], Material::Sand),
        Zone::Urban(_) => ([120, 128, 92], Material::Grass),
        Zone::Wheat => ([192, 170, 104], Material::Grass),
        Zone::Sunflower => ([138, 146, 64], Material::Grass),
        Zone::Orchard => ([118, 120, 78], Material::Dirt),
        Zone::Olive => ([150, 136, 100], Material::Dirt),
        Zone::Vineyard => ([146, 124, 90], Material::Dirt),
        Zone::Pasture => ([112, 134, 74], Material::Grass),
        Zone::PineForest => ([76, 90, 56], Material::Grass),
        Zone::Deciduous => ([84, 102, 60], Material::Grass),
        Zone::Scrub => ([136, 130, 92], Material::Dirt),
        Zone::Rock => ([132, 124, 114], Material::Rock),
    }
}

fn surface_rgb(s: Surface) -> Option<([u8; 3], Material)> {
    match s {
        Surface::Paving => Some(([150, 146, 136], Material::Concrete)),
        Surface::Gravel => Some(([128, 122, 112], Material::Dirt)),
        Surface::Rock => Some(([128, 120, 110], Material::Rock)),
        Surface::Sand => Some(([212, 196, 154], Material::Sand)),
        _ => None,
    }
}

fn terrain(mb: &mut MeshBuilder, w: &World, org: Vec2, size: f32, n: usize, skirt: f32) {
    let step = size / n as f32;
    let m = n + 3;
    let mut hs = vec![0.0f32; m * m];
    for (k, h) in hs.iter_mut().enumerate() {
        let p = org + vec2((k % m) as f32 - 1.0, (k / m) as f32 - 1.0) * step;
        *h = w.height_at(p.x, p.y);
    }
    let hg = |i: usize, j: usize| hs.get(j * m + i).copied().unwrap_or(0.0);
    let mut verts: Vec<(Vec3, Vec3, [u8; 4], Material)> = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        for i in 0..=n {
            let p = org + vec2(i as f32, j as f32) * step;
            let y = hg(i + 1, j + 1);
            let nrm = vec3(hg(i, j + 1) - hg(i + 2, j + 1), 2.0 * step, hg(i + 1, j) - hg(i + 1, j + 2)).normalize_or(Vec3::Y);
            let zone = w.zone_at(p.x, p.y);
            let (mut rgb, mut mat) = zone_rgb(zone);
            if let Some((c, mm)) = surface_rgb(w.zone_surface(zone, p)) {
                rgb = c;
                mat = mm;
            }
            if nrm.y < 0.7 {
                let t = smoothstep(0.7, 0.5, nrm.y);
                for (c, r) in rgb.iter_mut().zip([128u8, 120, 110]) {
                    *c = (f32::from(*c) * (1.0 - t) + f32::from(r) * t) as u8;
                }
                if t > 0.5 {
                    mat = Material::Rock;
                }
            }
            if matches!(zone, Zone::Sea | Zone::Lake | Zone::River) {
                let wl = w.water_level(p.x, p.y).unwrap_or(0.0);
                let dark = (1.0 - (wl - y).max(0.0) * 0.04).clamp(0.45, 1.0);
                rgb = rgb.map(|c| (f32::from(c) * dark) as u8);
            }
            let v = 0.88 + 0.24 * value2(p * (1.0 / 23.0), w.seed ^ 3) - 0.06 * value2(p * (1.0 / 4.0), w.seed ^ 4);
            let col = [(f32::from(rgb[0]) * v).min(255.0) as u8, (f32::from(rgb[1]) * v).min(255.0) as u8, (f32::from(rgb[2]) * v).min(255.0) as u8, 255];
            verts.push((vec3(p.x, y, p.y), nrm, col, mat));
        }
    }
    let l = Layer::Terrain;
    let vtx = |v: &(Vec3, Vec3, [u8; 4], Material), mat: Material| Vertex {
        pos: v.0.to_array(),
        normal: pack_normal(v.1, 1.0),
        uv: [v.0.x, v.0.z],
        color: v.2,
        material: material(if mat == Material::Sand { 0.6 } else { 0.92 }, 0.0, 0.0, mat),
    };
    for j in 0..n {
        for i in 0..n {
            let ids = [j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i];
            let q: Vec<&(Vec3, Vec3, [u8; 4], Material)> = ids.iter().filter_map(|k| verts.get(*k)).collect();
            let [a, b, c, d] = q.as_slice() else { continue };
            let mat = a.3;
            let ia = mb.vert_full(l, vtx(a, mat));
            let ib = mb.vert_full(l, vtx(b, mat));
            let ic = mb.vert_full(l, vtx(c, mat));
            let id = mb.vert_full(l, vtx(d, mat));
            if (a.0.y - c.0.y).abs() < (b.0.y - d.0.y).abs() {
                mb.tri_idx(l, ia, id, ic);
                mb.tri_idx(l, ia, ic, ib);
            } else {
                mb.tri_idx(l, ia, id, ib);
                mb.tri_idx(l, ib, id, ic);
            }
        }
    }
    let edge_ids: [Vec<usize>; 4] = [
        (0..=n).collect(),
        (0..=n).map(|i| i * (n + 1) + n).collect(),
        (0..=n).rev().map(|i| n * (n + 1) + i).collect(),
        (0..=n).rev().map(|i| i * (n + 1)).collect(),
    ];
    let out_dirs = [vec3(0.0, 0.0, -1.0), Vec3::X, Vec3::Z, -Vec3::X];
    for (ids, od) in edge_ids.iter().zip(out_dirs) {
        for w2 in ids.windows(2) {
            let (Some(a), Some(b)) = (w2.first().and_then(|k| verts.get(*k)), w2.get(1).and_then(|k| verts.get(*k))) else { continue };
            let s = Surf { color: a.2, mat: material(0.95, 0.0, 0.0, a.3), ao: 0.7 };
            face(mb, l, [a.0, b.0, b.0 - Vec3::Y * skirt, a.0 - Vec3::Y * skirt], od, &s);
        }
    }
}

struct Sec {
    p: Vec3,
    r: Vec3,
    s: f32,
    gap: f32,
}

fn trimmed(e: &RoadEdge, ta: f32, tb: f32) -> Vec<(Vec3, f32)> {
    let mut out = Vec::new();
    let mut acc = 0.0;
    let end = e.length - tb;
    for w in e.pts.windows(2) {
        let [a, b] = w else { continue };
        let l = a.xz().distance(b.xz());
        let s0 = acc;
        let s1 = acc + l;
        acc = s1;
        if s1 < ta || s0 > end || l < 1e-4 {
            continue;
        }
        if out.is_empty() {
            let t = ((ta - s0) / l).clamp(0.0, 1.0);
            out.push((a.lerp(*b, t), s0 + t * l));
        }
        if s1 <= end {
            out.push((*b, s1));
        } else {
            let t = ((end - s0) / l).clamp(0.0, 1.0);
            out.push((a.lerp(*b, t), end));
        }
    }
    out
}

fn sections(w: &World, pts: &[(Vec3, f32)], bridges: bool) -> Vec<Sec> {
    let n = pts.len();
    (0..n)
        .filter_map(|i| {
            let (p, s) = *pts.get(i)?;
            let prev = pts.get(i.wrapping_sub(1)).map_or(p, |x| x.0);
            let next = pts.get(i + 1).map_or(p, |x| x.0);
            let t = (next.xz() - prev.xz()).normalize_or(vec2(1.0, 0.0));
            let r = t.perp();
            let gap = if bridges { p.y - w.height_at(p.x, p.z) } else { 0.0 };
            Some(Sec { p, r: vec3(r.x, 0.0, r.y), s, gap })
        })
        .collect()
}

fn inside(org: Vec2, size: f32, p: Vec2) -> bool {
    p.x >= org.x && p.y >= org.y && p.x < org.x + size && p.y < org.y + size
}

fn road_surf(e: &RoadEdge) -> Surf {
    match e.class.surface() {
        RoadSurface::Asphalt => surf(Material::Asphalt, [74, 74, 76], 0.85),
        RoadSurface::Cobble => surf(Material::Stone, [112, 104, 96], 0.9),
        RoadSurface::Dirt => surf(Material::Dirt, [140, 120, 90], 0.95),
        RoadSurface::Paving => surf(Material::Stone, [170, 160, 146], 0.85),
    }
}

fn strip(mb: &mut MeshBuilder, a: &Sec, b: &Sec, (o0, o1): (f32, f32), (y0, y1): (f32, f32), s: &Surf) {
    let p = |sec: &Sec, o: f32, y: f32| sec.p + sec.r * o + Vec3::Y * y;
    face(mb, Layer::Opaque, [p(a, o0, y0), p(b, o0, y0), p(b, o1, y1), p(a, o1, y1)], Vec3::Y, s);
}

fn wall(mb: &mut MeshBuilder, a: &Sec, b: &Sec, o: f32, (y0, y1): (f32, f32), dir: f32, s: &Surf) {
    let p = |sec: &Sec, y: f32| sec.p + sec.r * o + Vec3::Y * y;
    face(mb, Layer::Opaque, [p(a, y0), p(b, y0), p(b, y1), p(a, y1)], a.r * dir, s);
}

fn road_edge(mb: &mut MeshBuilder, w: &World, ei: u32, org: Vec2, size: f32, lod: u8) {
    let Some(e) = w.roads.edges.get(ei as usize) else { return };
    let (ta, tb) = w.roads.trim(ei);
    let pts = trimmed(e, ta, tb);
    let secs = sections(w, &pts, lod == 0);
    let ch = e.carriage_half();
    let sw = e.sidewalk;
    let rs = road_surf(e);
    let curb = surf(Material::Concrete, [176, 172, 164], 0.8);
    let walk = surf(Material::Concrete, [158, 152, 142], 0.85);
    let white = surf(Material::Concrete, [220, 220, 214], 0.6);
    let lift = if lod >= 2 { 1.2 } else { 0.16 };
    let kerb = 0.15;
    let stairs = e.class == RoadClass::Stairs;
    for k in 0..secs.len().saturating_sub(1) {
        let (Some(a), Some(b)) = (secs.get(k), secs.get(k + 1)) else { continue };
        if !inside(org, size, (a.p.xz() + b.p.xz()) * 0.5) {
            continue;
        }
        if stairs && lod == 0 {
            let steps = ((b.p.y - a.p.y).abs() / 0.17).ceil().clamp(1.0, 60.0) as usize;
            for i in 0..steps {
                let t0 = i as f32 / steps as f32;
                let t1 = (i + 1) as f32 / steps as f32;
                let y = a.p.y + (b.p.y - a.p.y) * if b.p.y > a.p.y { t1 } else { t0 } + lift;
                let c0 = a.p.lerp(b.p, t0);
                let c1 = a.p.lerp(b.p, t1);
                let q = [vec3(c0.x, y, c0.z) - a.r * ch, vec3(c1.x, y, c1.z) - a.r * ch, vec3(c1.x, y, c1.z) + a.r * ch, vec3(c0.x, y, c0.z) + a.r * ch];
                face(mb, Layer::Opaque, q, Vec3::Y, &rs);
                let yb = y - (b.p.y - a.p.y).abs() / steps as f32;
                let front = if b.p.y > a.p.y { c0 } else { c1 };
                face(mb, Layer::Opaque, [vec3(front.x, yb, front.z) - a.r * ch, vec3(front.x, yb, front.z) + a.r * ch, vec3(front.x, y, front.z) + a.r * ch, vec3(front.x, y, front.z) - a.r * ch], (c0 - c1) * if b.p.y > a.p.y { 1.0 } else { -1.0 }, &rs.shade(0.85));
            }
            continue;
        }
        strip(mb, a, b, (-ch, ch), (lift, lift), &rs);
        if lod >= 2 {
            continue;
        }
        if sw > 0.0 {
            if lod == 0 {
                for sg in [-1.0f32, 1.0] {
                    wall(mb, a, b, sg * ch, (lift, lift + kerb), -sg, &curb);
                    strip(mb, a, b, (sg * ch, sg * (ch + sw)), (lift + kerb, lift + kerb), &walk);
                    wall(mb, a, b, sg * (ch + sw), (lift - 0.4, lift + kerb), sg, &curb);
                }
            } else {
                strip(mb, a, b, (-ch - sw, -ch), (lift + 0.05, lift + 0.05), &walk);
                strip(mb, a, b, (ch, ch + sw), (lift + 0.05, lift + 0.05), &walk);
            }
        }
        let gap = a.gap.min(b.gap);
        if lod == 0 && gap > 1.6 {
            let hw = ch + sw;
            let deck = surf(Material::Concrete, [168, 164, 156], 0.9);
            strip(mb, a, b, (-hw - 0.3, hw + 0.3), (lift - 1.2, lift - 1.2), &deck);
            for sg in [-1.0f32, 1.0] {
                wall(mb, a, b, sg * (hw + 0.3), (lift - 1.2, lift + 1.0), sg, &deck);
                strip(mb, a, b, (sg * (hw + 0.3), sg * hw), (lift + 1.0, lift + 1.0), &deck);
                wall(mb, a, b, sg * hw, (lift + kerb, lift + 1.0), -sg, &deck);
            }
            let fa = mb_floor(a.s / 28.0);
            let fb = mb_floor(b.s / 28.0);
            if fb > fa {
                let t = ((fb as f32 * 28.0) - a.s) / (b.s - a.s).max(0.1);
                let p = a.p.lerp(b.p, t.clamp(0.0, 1.0));
                let ground = w.height_at(p.x, p.z) - 1.0;
                let h = p.y - 1.2 - ground;
                if h > 0.5 {
                    let tdir = (b.p - a.p).normalize_or(Vec3::X);
                    mb.post(Layer::Opaque, vec3(p.x, ground, p.z), vec3(tdir.x, 0.0, tdir.z).normalize_or(Vec3::X), (1.0, hw * 0.6), h, &deck);
                }
            }
        }
        if lod == 0 {
            if e.median > 0.0 {
                let mh = e.median * 0.5;
                if e.class == RoadClass::Motorway {
                    let bar = surf(Material::Concrete, [190, 188, 182], 0.8);
                    wall(mb, a, b, -0.3, (lift, lift + 0.9), -1.0, &bar);
                    wall(mb, a, b, 0.3, (lift, lift + 0.9), 1.0, &bar);
                    strip(mb, a, b, (-0.3, 0.3), (lift + 0.9, lift + 0.9), &bar);
                } else {
                    wall(mb, a, b, -mh, (lift, lift + kerb), -1.0, &curb);
                    wall(mb, a, b, mh, (lift, lift + kerb), 1.0, &curb);
                    strip(mb, a, b, (-mh, mh), (lift + kerb, lift + kerb), &surf(Material::Grass, [96, 120, 70], 0.95));
                }
            }
            let ml = lift + 0.025;
            let lw = e.lane_width;
            let dash = |mb: &mut MeshBuilder, off: f32, period: f32, on: f32| {
                let s0 = a.s;
                let s1 = b.s;
                let mut s = (s0 / period).floor() * period;
                while s < s1 {
                    let d0 = s.max(s0);
                    let d1 = (s + on).min(s1);
                    if d1 > d0 {
                        let t0 = (d0 - s0) / (s1 - s0).max(1e-3);
                        let t1 = (d1 - s0) / (s1 - s0).max(1e-3);
                        let p0 = a.p.lerp(b.p, t0) + a.r * off + Vec3::Y * ml;
                        let p1 = a.p.lerp(b.p, t1) + a.r * off + Vec3::Y * ml;
                        face(mb, Layer::Opaque, [p0 - a.r * 0.07, p1 - a.r * 0.07, p1 + a.r * 0.07, p0 + a.r * 0.07], Vec3::Y, &white);
                    }
                    s += period;
                }
            };
            match e.class {
                RoadClass::Motorway | RoadClass::Arterial => {
                    for sg in [-1.0f32, 1.0] {
                        for li in 1..e.lanes_fwd {
                            dash(mb, sg * (e.median * 0.5 + f32::from(li) * lw), 12.0, 4.0);
                        }
                        if e.class == RoadClass::Motorway {
                            dash(mb, sg * (e.median * 0.5 + f32::from(e.lanes_fwd) * lw + 0.1), 1.0, 1.0);
                            dash(mb, sg * (e.median * 0.5 + 0.2), 1.0, 1.0);
                        }
                    }
                }
                RoadClass::Collector | RoadClass::Country => {
                    dash(mb, 0.0, if e.class == RoadClass::Country { 12.0 } else { 1.0 }, if e.class == RoadClass::Country { 5.0 } else { 1.0 });
                    if e.class == RoadClass::Country {
                        dash(mb, ch - e.class.shoulder() - 0.1, 1.0, 1.0);
                        dash(mb, -(ch - e.class.shoulder() - 0.1), 1.0, 1.0);
                    }
                }
                RoadClass::Local => dash(mb, 0.0, 9.0, 3.0),
                _ => {}
            }
            if matches!(e.class, RoadClass::Arterial | RoadClass::Collector) {
                let len = secs.last().map_or(0.0, |x| x.s);
                for (zs, ze) in [(ta + 0.8, ta + 3.8), (len - 3.8, len - 0.8)] {
                    if zs >= a.s && zs < b.s && ze <= b.s {
                        let t0 = (zs - a.s) / (b.s - a.s).max(1e-3);
                        let t1 = (ze - a.s) / (b.s - a.s).max(1e-3);
                        let mut o = -ch + 0.4;
                        while o < ch - 0.4 {
                            let p0 = a.p.lerp(b.p, t0) + a.r * o + Vec3::Y * ml;
                            let p1 = a.p.lerp(b.p, t1) + a.r * o + Vec3::Y * ml;
                            face(mb, Layer::Opaque, [p0, p1, p1 + a.r * 0.5, p0 + a.r * 0.5], Vec3::Y, &white);
                            o += 1.0;
                        }
                    }
                }
            }
        }
    }
}

fn mb_floor(x: f32) -> i64 {
    x.floor() as i64
}

fn junction(mb: &mut MeshBuilder, w: &World, ni: usize, lod: u8) {
    let Some(n) = w.roads.nodes.get(ni) else { return };
    let r = w.roads.junction_r.get(ni).copied().unwrap_or(0.0);
    if r <= 0.0 {
        return;
    }
    let mut arms: Vec<(f32, Vec3, Vec3, f32, f32, Surf)> = Vec::new();
    for &ei in &n.edges {
        let Some(e) = w.roads.edges.get(ei as usize) else { continue };
        let (ta, tb) = w.roads.trim(ei);
        let pts = trimmed(e, ta, tb);
        let at_a = e.a == ni as u32;
        let (end, next) = if at_a { (pts.first(), pts.get(1)) } else { (pts.last(), pts.get(pts.len().wrapping_sub(2))) };
        let (Some(end), Some(next)) = (end, next) else { continue };
        let d = (next.0.xz() - end.0.xz()).normalize_or(vec2(1.0, 0.0));
        let ang = d.y.atan2(d.x);
        let rr = d.perp();
        arms.push((ang, end.0, vec3(rr.x, 0.0, rr.y), e.carriage_half(), e.sidewalk, road_surf(e)));
    }
    if arms.len() < 2 {
        return;
    }
    arms.sort_by(|a, b| a.0.total_cmp(&b.0));
    let lift = 0.16;
    let c = n.pos.extend(n.y + lift);
    let rs = arms.first().map_or(surf(Material::Asphalt, [74, 74, 76], 0.85), |a| a.5);
    let k = arms.len();
    let walk = surf(Material::Concrete, [158, 152, 142], 0.85);
    let curb = surf(Material::Concrete, [176, 172, 164], 0.8);
    for i in 0..k {
        let (Some(a), Some(b)) = (arms.get(i), arms.get((i + 1) % k)) else { continue };
        let pa_l = a.1 - a.2 * a.3 + Vec3::Y * lift;
        let pa_r = a.1 + a.2 * a.3 + Vec3::Y * lift;
        let pb_l = b.1 - b.2 * b.3 + Vec3::Y * lift;
        super::facade::tri_face(mb, Layer::Opaque, [c, pa_l, pa_r], Vec3::Y, &rs);
        super::facade::tri_face(mb, Layer::Opaque, [c, pa_r, pb_l], Vec3::Y, &rs);
        if lod == 0 && a.4 > 0.0 && b.4 > 0.0 {
            let k_up = Vec3::Y * 0.15;
            let oa = pa_r + a.2 * a.4;
            let ob = pb_l - b.2 * b.4;
            face(mb, Layer::Opaque, [pa_r + k_up, oa + k_up, ob + k_up, pb_l + k_up], Vec3::Y, &walk);
            let mid = (pa_r + pb_l) * 0.5 - c;
            face(mb, Layer::Opaque, [pa_r, pb_l, pb_l + k_up, pa_r + k_up], -mid, &curb);
        }
    }
}

fn water(mb: &mut MeshBuilder, w: &World, org: Vec2, size: f32, n: usize) {
    let step = size / n as f32;
    let l = Layer::Water;
    let lake_c = w.terrain.lake.center;
    let lake_near = org.distance(lake_c) < 5000.0 || (org + vec2(size, size)).distance(lake_c) < 5000.0;
    for (level, is_lake) in [(0.0f32, false), (w.terrain.lake_level, true)] {
        if is_lake && !lake_near {
            continue;
        }
        let mut grid: Vec<Option<(f32, bool)>> = Vec::with_capacity((n + 1) * (n + 1));
        let mut any = false;
        for j in 0..=n {
            for i in 0..=n {
                let p = org + vec2(i as f32, j as f32) * step;
                let wet = if is_lake { w.terrain.lake_shape(p) < 1.15 } else { w.terrain.coast_d(p) < 120.0 };
                let h = w.height_at(p.x, p.y);
                any |= wet && h < level + 0.5;
                grid.push(wet.then_some((level - h, h < level)));
            }
        }
        if !any {
            continue;
        }
        let vert = |mb: &mut MeshBuilder, i: usize, j: usize, g: &[Option<(f32, bool)>]| {
            let p = org + vec2(i as f32, j as f32) * step;
            let depth = g.get(j * (n + 1) + i).and_then(|x| *x).map_or(-1.0, |x| x.0);
            let foam = 1.0 - smoothstep(0.0, 2.5, depth);
            let deep = smoothstep(0.0, 25.0, depth);
            let col = [(70.0 - 50.0 * deep) as u8, (140.0 - 80.0 * deep) as u8, (146.0 - 56.0 * deep) as u8, (foam * 255.0) as u8];
            mb.vert_full(l, Vertex { pos: [p.x, level, p.y], normal: pack_normal(Vec3::Y, 1.0), uv: [p.x, p.y], color: col, material: material(0.05, 0.0, 0.0, Material::Water) })
        };
        let base = mb.vertex_count(l);
        for j in 0..=n {
            for i in 0..=n {
                vert(mb, i, j, &grid);
            }
        }
        for j in 0..n {
            for i in 0..n {
                let ids = [j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i];
                let cells: Vec<Option<(f32, bool)>> = ids.iter().map(|k| grid.get(*k).copied().flatten()).collect();
                if cells.iter().any(|c| c.is_none()) || !cells.iter().any(|c| c.is_some_and(|x| x.1)) {
                    continue;
                }
                let [a, b, c, d] = ids.map(|x| base + x as u32);
                mb.tri_idx(l, a, d, c);
                mb.tri_idx(l, a, c, b);
            }
        }
    }
    for r in &w.terrain.rivers {
        for k in 0..r.pts.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (r.pts.get(k), r.pts.get(k + 1)) else { continue };
            if !inside(org, size, (*a + *b) * 0.5) {
                continue;
            }
            let d = (*b - *a).normalize_or(vec2(1.0, 0.0)).perp();
            let wa = r.width.get(k).copied().unwrap_or(10.0) * 0.5 + 3.0;
            let wb = r.width.get(k + 1).copied().unwrap_or(10.0) * 0.5 + 3.0;
            let ya = r.surface(k);
            let yb = r.surface(k + 1);
            if ya < 0.05 && w.terrain.coast_d(*a) < 0.0 {
                continue;
            }
            let pv = |p: Vec2, o: f32, y: f32, foam: f32| Vertex {
                pos: [p.x + d.x * o, y, p.y + d.y * o],
                normal: pack_normal(Vec3::Y, 1.0),
                uv: [p.x, p.y],
                color: [60, 110, 100, (foam * 255.0) as u8],
                material: material(0.05, 0.0, 0.0, Material::Water),
            };
            let ids: Vec<u32> = [pv(*a, -wa, ya, 0.8), pv(*a, 0.0, ya, 0.0), pv(*a, wa, ya, 0.8), pv(*b, -wb, yb, 0.8), pv(*b, 0.0, yb, 0.0), pv(*b, wb, yb, 0.8)].into_iter().map(|v| mb.vert_full(l, v)).collect();
            if let [a0, a1, a2, b0, b1, b2] = ids.as_slice() {
                for (p, q, rr, s) in [(*a0, *a1, *b1, *b0), (*a1, *a2, *b2, *b1)] {
                    mb.tri_idx(l, p, q, rr);
                    mb.tri_idx(l, p, rr, s);
                }
            }
        }
    }
}

fn fix_water_winding(parts: &mut [MeshPart]) {
    for p in parts.iter_mut().filter(|p| p.layer == Layer::Water) {
        for t in p.indices.as_chunks_mut::<3>().0 {
            let [a, b, c] = *t;
            let pos = |i: u32| p.vertices.get(i as usize).map_or(Vec3::ZERO, |v| vec3(v.pos[0], v.pos[1], v.pos[2]));
            let n = (pos(b) - pos(a)).cross(pos(c) - pos(a));
            if n.y < 0.0 {
                t.swap(1, 2);
            }
        }
    }
}

fn rails(mb: &mut MeshBuilder, w: &World, org: Vec2, size: f32, lod: u8) {
    let ballast = surf(Material::Rock, [110, 104, 96], 0.95);
    let steel = surf(Material::Metal, [120, 116, 112], 0.4).metal(0.9);
    let sleeper = surf(Material::Wood, [80, 66, 54], 0.9);
    for r in &w.roads.rails {
        let pts: Vec<(Vec3, f32)> = {
            let mut acc = 0.0;
            r.pts.iter().enumerate().map(|(i, p)| {
                if i > 0 {
                    acc += r.pts.get(i - 1).map_or(0.0, |q| q.xz().distance(p.xz()));
                }
                (*p, acc)
            })
            .collect()
        };
        let secs = sections(w, &pts, false);
        for k in 0..secs.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (secs.get(k), secs.get(k + 1)) else { continue };
            if !inside(org, size, (a.p.xz() + b.p.xz()) * 0.5) {
                continue;
            }
            strip(mb, a, b, (-2.2, -1.5), (-0.1, 0.3), &ballast);
            strip(mb, a, b, (-1.5, 1.5), (0.3, 0.3), &ballast);
            strip(mb, a, b, (1.5, 2.2), (0.3, -0.1), &ballast);
            if lod > 0 {
                continue;
            }
            for g in [-0.72f32, 0.72] {
                strip(mb, a, b, (g - 0.04, g + 0.04), (0.5, 0.5), &steel);
                wall(mb, a, b, g - 0.04, (0.38, 0.5), -1.0, &steel);
                wall(mb, a, b, g + 0.04, (0.38, 0.5), 1.0, &steel);
            }
            let n = ((b.s - a.s) / 0.7) as usize;
            for i in 0..n {
                let t0 = i as f32 / n.max(1) as f32;
                let t1 = t0 + 0.25 / (b.s - a.s).max(0.1);
                let p0 = a.p.lerp(b.p, t0) + Vec3::Y * 0.38;
                let p1 = a.p.lerp(b.p, t1.min(1.0)) + Vec3::Y * 0.38;
                face(mb, Layer::Opaque, [p0 - a.r * 1.25, p1 - a.r * 1.25, p1 + a.r * 1.25, p0 + a.r * 1.25], Vec3::Y, &sleeper);
            }
        }
    }
}

fn wires(mb: &mut MeshBuilder, props: &[PropInstance]) {
    let cable = surf(Material::Metal, [40, 40, 40], 0.5);
    let poles: Vec<&PropInstance> = props.iter().filter(|p| p.kind == PropKind::PowerPole).collect();
    for w in poles.windows(2) {
        let [a, b] = w else { continue };
        if a.pos.distance(b.pos) > 70.0 {
            continue;
        }
        let side = |p: &PropInstance| vec3(p.yaw.cos(), 0.0, -p.yaw.sin());
        for off in [-1.0f32, 0.0, 1.0] {
            let pa = a.pos + side(a) * off + Vec3::Y * 9.05;
            let pb = b.pos + side(b) * off + Vec3::Y * 9.05;
            let segs = 4;
            for k in 0..segs {
                let t0 = k as f32 / segs as f32;
                let t1 = (k + 1) as f32 / segs as f32;
                let sag = |t: f32| -4.0 * t * (1.0 - t) * 0.9;
                let p0 = pa.lerp(pb, t0) + Vec3::Y * sag(t0);
                let p1 = pa.lerp(pb, t1) + Vec3::Y * sag(t1);
                let wv = Vec3::Y * 0.03;
                mb.quad2(Layer::Opaque, [p0 - wv, p1 - wv, p1 + wv, p0 + wv], &cable);
            }
        }
    }
}

fn massing(mb: &mut MeshBuilder, w: &World, org: Vec2, size: f32) {
    let g = 2.0 * CELL;
    let n = (size / g) as usize;
    for j in 0..n {
        for i in 0..n {
            let min = org + vec2(i as f32, j as f32) * g;
            let mut ids = Vec::new();
            w.buildings_in_aabb(&Aabb::new(vec3(min.x, -1e4, min.y), vec3(min.x + g, 1e4, min.y + g)), &mut ids);
            let mut area = 0.0;
            let mut top = 0.0;
            let mut base = f32::MAX;
            let mut col = [0.0f32; 3];
            let mut cnt = 0.0;
            for id in &ids {
                let Some(b) = w.buildings.get(*id as usize) else { continue };
                let c = b.center();
                if c.x < min.x || c.y < min.y || c.x >= min.x + g || c.y >= min.y + g {
                    continue;
                }
                if b.height() > 22.0 {
                    building_box(mb, b);
                    continue;
                }
                let a = (b.corners[1] - b.corners[0]).length() * (b.corners[2] - b.corners[1]).length();
                area += a;
                top += b.top_y() * a;
                base = base.min(b.base_y);
                for (k, cc) in col.iter_mut().enumerate() {
                    *cc += f32::from(b.roof_rgb.get(k).copied().unwrap_or(128)) * a;
                }
                cnt += 1.0;
            }
            if cnt < 1.0 || area < 50.0 {
                continue;
            }
            let side = area.sqrt().min(g * 0.92);
            let c = min + vec2(g * 0.5, g * 0.5);
            let h = top / area;
            let rgb = col.map(|x| (x / area) as u8);
            let s = surf(Material::Plaster, [rgb[0] / 2 + 100, rgb[1] / 2 + 96, rgb[2] / 2 + 90], 0.9);
            let hs = side * 0.5;
            mb.abox(Layer::Opaque, vec3(c.x - hs, base, c.y - hs), vec3(c.x + hs, h, c.y + hs), &s);
        }
    }
}

fn batch(props: &[PropInstance], filter: &dyn Fn(usize, &PropInstance) -> Option<PropInstance>) -> Vec<InstanceBatch> {
    let mut map: std::collections::BTreeMap<PropKind, Vec<PropInstance>> = std::collections::BTreeMap::new();
    for (i, p) in props.iter().enumerate() {
        if let Some(q) = filter(i, p) {
            map.entry(q.kind).or_default().push(q);
        }
    }
    map.into_iter()
        .map(|(kind, v)| {
            let mut b = Aabb::EMPTY;
            for p in &v {
                b.grow(p.pos);
                b.grow(p.pos + Vec3::Y * (12.0 * p.scale));
            }
            InstanceBatch { prop: kind, instances: v.iter().map(|p| p.to_instance()).collect(), bounds: b }
        })
        .collect()
}

/// Builds the CPU mesh for one tile or chunk. Pure; safe to call from worker threads.
pub fn build_mesh(w: &World, key: MeshKey) -> ChunkMesh {
    let org = key.origin();
    let size = key.size();
    let mut mb = MeshBuilder::new();
    let (grid, skirt) = match key.lod {
        0 => (64, 6.0),
        1 => (16, 12.0),
        _ => (16, 40.0),
    };
    terrain(&mut mb, w, org, size, grid, skirt);
    water(&mut mb, w, org, size, if key.lod == 0 { 16 } else { 8 });
    let c = |v: f32| (v / CELL).floor().clamp(0.0, (super::CELLS - 1) as f32) as usize;
    let mut edges: Vec<u32> = Vec::new();
    for z in c(org.y)..=c(org.y + size - 0.01) {
        for x in c(org.x)..=c(org.x + size - 0.01) {
            edges.extend(w.roads.segs_in_cell(x, z).iter().map(|s| s.0));
        }
    }
    edges.sort_unstable();
    edges.dedup();
    for &ei in &edges {
        let keep = key.lod < LOD_FAR || w.roads.edges.get(ei as usize).is_some_and(|e| matches!(e.class, RoadClass::Motorway | RoadClass::Arterial | RoadClass::Country));
        if keep {
            road_edge(&mut mb, w, ei, org, size, key.lod);
        }
    }
    if key.lod < LOD_FAR {
        for (ni, n) in w.roads.nodes.iter().enumerate() {
            if inside(org, size, n.pos) {
                junction(&mut mb, w, ni, key.lod);
            }
        }
        rails(&mut mb, w, org, size, key.lod);
    }
    let mut ids = Vec::new();
    w.buildings_in_aabb(&Aabb::new(vec3(org.x, -1e4, org.y), vec3(org.x + size, 1e4, org.y + size)), &mut ids);
    if key.lod < LOD_FAR {
        for id in &ids {
            let Some(b) = w.buildings.get(*id as usize) else { continue };
            if inside(org, size, b.center()) {
                building_mesh(&mut mb, b, key.lod);
            }
        }
    } else {
        massing(&mut mb, w, org, size);
    }
    for s in &w.structures {
        let p = structure_pos(s);
        if inside(org, size, p) && (key.lod < LOD_FAR || !matches!(s, Structure::Containers { .. } | Structure::Canopy { .. })) {
            structure_mesh(&mut mb, s, &w.terrain, key.lod);
        }
    }
    let mut props = Vec::new();
    let mut batches = Vec::new();
    if key.lod < LOD_FAR {
        w.props_in(org, size, &mut props, true);
        if key.lod == 0 {
            wires(&mut mb, &props);
            batches = batch(&props, &|_, p| Some(*p));
        } else {
            batches = batch(&props, &|i, p| match p.kind {
                PropKind::Tree(_) if i % 3 == 0 => Some(PropInstance { scale: p.scale * 1.25, ..*p }),
                _ => None,
            });
        }
    }
    let triangles = mb.triangles();
    let mut parts = mb.finish();
    fix_water_winding(&mut parts);
    let mut bounds = Aabb::EMPTY;
    for p in &parts {
        bounds = bounds.union(&p.bounds);
    }
    for b in &batches {
        bounds = bounds.union(&b.bounds);
    }
    ChunkMesh { key, parts, props: batches, bounds, triangles }
}

pub fn structure_pos(s: &Structure) -> Vec2 {
    match s {
        Structure::Wall { pts, .. } => pts.first().copied().unwrap_or_default(),
        Structure::Tower { pos, .. } | Structure::CoolingTower { pos, .. } | Structure::Chimney { pos, .. } | Structure::Crane { pos, .. } | Structure::Lighthouse { pos } | Structure::Containers { pos, .. } => *pos,
        Structure::Stadium { center, .. } => *center,
        Structure::Pier { a, b, .. } | Structure::Dam { a, b, .. } => (*a + *b) * 0.5,
        Structure::Canopy { corners, .. } => (corners[0] + corners[2]) * 0.5,
    }
}
