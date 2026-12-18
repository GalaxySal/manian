//! Dev tool: software-rasterises streamed world meshes (LOD 0 near, 1 mid, 2 far) from a few
//! viewpoints in each city into target/chunkview_*.png. Usage: chunkview [seed] [view filter]

use manian::gfx::Vertex;
use manian::math::{Mat4, Vec2, Vec3, Vec4, smoothstep, vec2, vec3};
use manian::world::mesh::{Layer, MeshPart};
use manian::world::meshing::{MeshKey, build_mesh};
use manian::world::plan::CityKind;
use manian::world::props::{PROP_KINDS, PropKind, prop_mesh};
use manian::world::roads::RoadClass;
use manian::world::{CHUNK, CHUNKS, TILE, TILES, World};
use std::collections::HashMap;

const W: usize = 1280;
const H: usize = 720;

struct Tri {
    p: [Vec4; 3],
    c: [Vec3; 3],
    alpha: f32,
}

fn shade(v: &Vertex, sun: Vec3, world_pos: Vec3, eye: Vec3) -> (Vec3, f32) {
    let n = vec3(f32::from(v.normal[0]) / 127.5 - 1.0, f32::from(v.normal[1]) / 127.5 - 1.0, f32::from(v.normal[2]) / 127.5 - 1.0);
    let lin = |c: u8| (f32::from(c) / 255.0).powf(2.2);
    let mut albedo = vec3(lin(v.color[0]), lin(v.color[1]), lin(v.color[2]));
    let class = v.material[3];
    let mut alpha = 1.0;
    if class == 14 {
        let foam = f32::from(v.color[3]) / 255.0;
        albedo = albedo.lerp(vec3(0.85, 0.88, 0.9), foam * 0.6);
        alpha = 0.82;
    }
    let ndl = n.dot(sun).max(0.0);
    let sky = 0.32 + 0.18 * n.y;
    let ao = f32::from(v.normal[3]) / 255.0;
    let mut c = albedo.mul_elem(vec3(1.0, 0.86, 0.68) * (ndl * 1.25) + vec3(0.42, 0.5, 0.62) * (sky * ao));
    if class == 4 {
        let view = (world_pos - eye).normalize_or(Vec3::Z);
        let r = view - n * (2.0 * view.dot(n));
        let fres = (1.0 - (-view).dot(n).max(0.0)).powi(4);
        c = c * 0.5 + vec3(0.45, 0.42, 0.4).lerp(vec3(0.8, 0.6, 0.45), smoothstep(-0.1, 0.3, r.y)) * (0.25 + 0.5 * fres);
    }
    let d = world_pos.distance(eye);
    let fog = 1.0 - (-d / 9000.0).exp();
    (c.lerp(vec3(0.78, 0.66, 0.55), fog), alpha)
}

fn clip_near(p: &[(Vec4, Vec3); 3]) -> Vec<[(Vec4, Vec3); 3]> {
    let near = 0.05;
    let inside: Vec<bool> = p.iter().map(|v| v.0.w > near).collect();
    let cnt = inside.iter().filter(|x| **x).count();
    if cnt == 3 {
        return vec![*p];
    }
    if cnt == 0 {
        return Vec::new();
    }
    let mut poly = Vec::new();
    for i in 0..3 {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % 3)) else { continue };
        let ia = a.0.w > near;
        let ib = b.0.w > near;
        if ia {
            poly.push(*a);
        }
        if ia != ib {
            let t = (near - a.0.w) / (b.0.w - a.0.w);
            poly.push((a.0 + (b.0 - a.0) * t, a.1.lerp(b.1, t)));
        }
    }
    let mut out = Vec::new();
    if let Some(&f) = poly.first() {
        for w in poly.windows(2).skip(1) {
            if let [b, c] = w {
                out.push([f, *b, *c]);
            }
        }
    }
    out
}

struct Scene {
    tris: Vec<Tri>,
    glass: Vec<Tri>,
}

fn add_part(sc: &mut Scene, part: &MeshPart, xf: Option<&[[f32; 4]; 3]>, tint: [f32; 4], vp: &Mat4, sun: Vec3, eye: Vec3) {
    let mut cache: Vec<(Vec4, Vec3, f32)> = Vec::with_capacity(part.vertices.len());
    for v in &part.vertices {
        let mut p = vec3(v.pos[0], v.pos[1], v.pos[2]);
        let mut vv = *v;
        if let Some(r) = xf {
            let q = p;
            p = vec3(r[0][0] * q.x + r[0][1] * q.y + r[0][2] * q.z + r[0][3], r[1][0] * q.x + r[1][1] * q.y + r[1][2] * q.z + r[1][3], r[2][0] * q.x + r[2][1] * q.y + r[2][2] * q.z + r[2][3]);
            let n = vec3(f32::from(v.normal[0]) / 127.5 - 1.0, f32::from(v.normal[1]) / 127.5 - 1.0, f32::from(v.normal[2]) / 127.5 - 1.0);
            let nn = vec3(r[0][0] * n.x + r[0][1] * n.y + r[0][2] * n.z, r[1][0] * n.x + r[1][1] * n.y + r[1][2] * n.z, r[2][0] * n.x + r[2][1] * n.y + r[2][2] * n.z).normalize_or(Vec3::Y);
            vv.normal = manian::gfx::pack_normal(nn, f32::from(v.normal[3]) / 255.0);
            for k in 0..3 {
                vv.color[k] = (f32::from(v.color[k]) * tint[k]).min(255.0) as u8;
            }
        }
        let (c, a) = shade(&vv, sun, p, eye);
        cache.push((vp.project_point(p), c, a));
    }
    for t in part.indices.chunks_exact(3) {
        let (Some(a), Some(b), Some(c)) = (t.first().and_then(|i| cache.get(*i as usize)), t.get(1).and_then(|i| cache.get(*i as usize)), t.get(2).and_then(|i| cache.get(*i as usize))) else { continue };
        for tri in clip_near(&[(a.0, a.1), (b.0, b.1), (c.0, c.1)]) {
            let t = Tri { p: [tri[0].0, tri[1].0, tri[2].0], c: [tri[0].1, tri[1].1, tri[2].1], alpha: a.2 };
            if part.layer == Layer::Water || part.layer == Layer::Glass {
                sc.glass.push(t);
            } else {
                sc.tris.push(t);
            }
        }
    }
}

fn raster(tris: &[Tri], color: &mut [Vec3], depth: &mut [f32], y0: usize, y1: usize, blend: bool) {
    for t in tris {
        let s: Vec<(f32, f32, f32)> = t.p.iter().map(|p| ((p.x / p.w * 0.5 + 0.5) * W as f32, (0.5 - p.y / p.w * 0.5) * H as f32, p.z / p.w)).collect();
        let [a, b, c] = [s[0], s[1], s[2]];
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area >= 0.0 && !blend {
            continue;
        }
        if area.abs() < 1e-9 {
            continue;
        }
        let minx = a.0.min(b.0).min(c.0).floor().max(0.0) as i32;
        let maxx = a.0.max(b.0).max(c.0).ceil().min(W as f32 - 1.0) as i32;
        let miny = (a.1.min(b.1).min(c.1).floor().max(y0 as f32)) as i32;
        let maxy = (a.1.max(b.1).max(c.1).ceil().min(y1 as f32 - 1.0)) as i32;
        for y in miny..=maxy {
            for x in minx..=maxx {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let w0 = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) / area;
                let w1 = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * a.2 + w1 * b.2 + w2 * c.2;
                let idx = (y as usize - y0) * W + x as usize;
                let Some(d) = depth.get_mut(idx) else { continue };
                if z >= *d || z < 0.0 {
                    continue;
                }
                let col = t.c[0] * w0 + t.c[1] * w1 + t.c[2] * w2;
                if let Some(o) = color.get_mut(idx) {
                    if blend {
                        *o = o.lerp(col, t.alpha);
                    } else {
                        *d = z;
                        *o = col;
                    }
                }
            }
        }
    }
}

fn render(world: &World, eye: Vec3, target: Vec3, name: &str, protos: &HashMap<(PropKind, u8), Vec<MeshPart>>, stats: &mut HashMap<u8, (usize, usize, f32)>) {
    let view = Mat4::look_at(eye, target, Vec3::Y);
    let proj = Mat4::perspective(1.0, W as f32 / H as f32, 0.5, 20000.0);
    let vp = proj * view;
    let sun = vec3(-0.55, 0.32, 0.4).normalize_or(Vec3::Y);
    let mut keys = Vec::new();
    for cz in 0..CHUNKS {
        for cx in 0..CHUNKS {
            let cc = vec2((cx as f32 + 0.5) * CHUNK, (cz as f32 + 0.5) * CHUNK);
            let d = cc.distance(eye.xz());
            if d > 9000.0 {
                continue;
            }
            if d < 1700.0 {
                for tz in 0..TILES {
                    for tx in 0..TILES {
                        let tc = vec2(cx as f32 * CHUNK + (tx as f32 + 0.5) * TILE, cz as f32 * CHUNK + (tz as f32 + 0.5) * TILE);
                        let td = tc.distance(eye.xz());
                        keys.push(MeshKey::tile(cx, cz, tx, tz, if td < 420.0 { 0 } else { 1 }));
                    }
                }
            } else {
                keys.push(MeshKey::chunk(cx, cz));
            }
        }
    }
    let meshes: Vec<_> = std::thread::scope(|s| {
        let chunks: Vec<Vec<MeshKey>> = keys.chunks(keys.len().div_ceil(7).max(1)).map(|c| c.to_vec()).collect();
        let hs: Vec<_> = chunks
            .into_iter()
            .map(|ks| {
                s.spawn(move || {
                    ks.iter()
                        .map(|k| {
                            let t = std::time::Instant::now();
                            let m = build_mesh(world, *k);
                            (m, t.elapsed().as_secs_f32() * 1000.0)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok()).flatten().collect()
    });
    let mut sc = Scene { tris: Vec::new(), glass: Vec::new() };
    for (m, ms) in &meshes {
        let st = stats.entry(m.key.lod).or_insert((0, 0, 0.0));
        st.0 += 1;
        st.1 = st.1.max(m.triangles);
        st.2 = st.2.max(*ms);
        for p in &m.parts {
            add_part(&mut sc, p, None, [1.0; 4], &vp, sun, eye);
        }
        for b in &m.props {
            let Some(parts) = protos.get(&(b.prop, m.key.lod.min(1))) else { continue };
            for inst in &b.instances {
                let pos = vec3(inst.rows[0][3], inst.rows[1][3], inst.rows[2][3]);
                if pos.distance(eye) > 2500.0 {
                    continue;
                }
                for p in parts {
                    add_part(&mut sc, p, Some(&inst.rows), inst.tint, &vp, sun, eye);
                }
            }
        }
    }
    let mut color = vec![Vec3::ZERO; W * H];
    for (y, row) in color.chunks_mut(W).enumerate() {
        let t = y as f32 / H as f32;
        for c in row.iter_mut() {
            *c = vec3(0.35, 0.47, 0.66).lerp(vec3(0.85, 0.7, 0.55), t * t);
        }
    }
    let mut depth = vec![1.0f32; W * H];
    let threads = 8;
    let band = H.div_ceil(threads);
    std::thread::scope(|s| {
        for (k, (cb, db)) in color.chunks_mut(band * W).zip(depth.chunks_mut(band * W)).enumerate() {
            let tris = &sc.tris;
            let glass = &sc.glass;
            s.spawn(move || {
                let y0 = k * band;
                let y1 = (y0 + band).min(H);
                raster(tris, cb, db, y0, y1, false);
                raster(glass, cb, db, y0, y1, true);
            });
        }
    });
    let mut bytes = Vec::with_capacity(W * H * 4);
    for c in &color {
        let tm = |x: f32| ((x / (1.0 + x) * 1.6).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
        bytes.extend_from_slice(&[tm(c.x), tm(c.y), tm(c.z), 255]);
    }
    if let Some(png) = manian::png::encode_rgba(W as u32, H as u32, &bytes) {
        let path = format!("target/chunkview_{name}.png");
        if std::fs::write(&path, png).is_ok() {
            println!("wrote {path} ({} opaque tris, {} meshes)", sc.tris.len(), meshes.len());
        }
    }
}

fn street_view(world: &World, center: Vec2, class: RoadClass) -> Option<(Vec3, Vec3)> {
    let mut best: Option<(f32, usize)> = None;
    for (i, e) in world.roads.edges.iter().enumerate() {
        if e.class != class || e.length < 80.0 {
            continue;
        }
        let Some(p) = e.pts.first() else { continue };
        let d = p.xz().distance(center);
        if best.is_none_or(|b| d < b.0) {
            best = Some((d, i));
        }
    }
    let e = world.roads.edges.get(best?.1)?;
    let a = *e.pts.first()?;
    let b = *e.pts.get(e.pts.len().min(4) - 1)?;
    let dir = (b - a).normalize_or(Vec3::X);
    let right = vec3(-dir.z, 0.0, dir.x);
    let eye = a + right * (e.carriage_half() * 0.5) + Vec3::Y * 1.8;
    let eye = vec3(eye.x, world.height_at(eye.x, eye.z).max(a.y) + 1.8, eye.z);
    Some((eye, eye + dir * 50.0 + Vec3::Y * 1.5))
}

fn main() {
    let seed = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1u64);
    let world = World::generate(seed);
    println!("generate {:.0} ms", world.timings.total_ms);
    let mut protos = HashMap::new();
    for k in PROP_KINDS {
        for lod in 0..2u8 {
            protos.insert((k, lod), prop_mesh(k, lod));
        }
    }
    let mut stats = HashMap::new();
    let mut views: Vec<(String, Vec3, Vec3)> = Vec::new();
    for c in &world.plan.cities {
        let n = format!("{:?}", c.kind).to_lowercase();
        let class = if c.kind == CityKind::Hill { RoadClass::Lane } else { RoadClass::Collector };
        if let Some((e, t)) = street_view(&world, c.center, class) {
            views.push((format!("{n}_street"), e, t));
        }
        let g = world.height_at(c.center.x, c.center.y);
        let eye = vec3(c.center.x - 260.0, g + 140.0, c.center.y + 420.0);
        views.push((format!("{n}_aerial"), eye, vec3(c.center.x, g, c.center.y - 150.0)));
    }
    if let Some(v) = world.villages.first() {
        let g = world.height_at(v.center.x, v.center.y);
        views.push(("village".to_string(), vec3(v.center.x - 120.0, g + 45.0, v.center.y + 150.0), vec3(v.center.x, g, v.center.y)));
    }
    let lc = world.plan.lake.center;
    views.push(("countryside".to_string(), vec3(lc.x - 2500.0, world.height_at(lc.x - 2500.0, lc.y + 6000.0) + 260.0, lc.y + 6000.0), vec3(lc.x, world.terrain.lake_level, lc.y)));
    let only = std::env::args().nth(2).unwrap_or_default();
    for (name, eye, target) in views.iter().filter(|v| v.0.contains(only.as_str())) {
        render(&world, *eye, *target, name, &protos, &mut stats);
    }
    let mut keys: Vec<_> = stats.iter().collect();
    keys.sort_by_key(|k| *k.0);
    for (lod, (n, maxt, maxms)) in keys {
        println!("lod {lod}: {n} meshes built, max {maxt} triangles, max {maxms:.1} ms");
    }
}
