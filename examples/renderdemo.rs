//! Renderer showcase on a procedural street (not game content). Free-fly with right mouse + WASD/QE,
//! Shift for speed, T/G to move time. `renderdemo <backend> <frames> <hour> [quality]` renders
//! `frames` frames without vsync, prints timings and writes target/renderdemo-<backend>-<hour>.png.

use manian::anim::{ClipId, ClipLibrary, Pose};
use manian::ffi::{self, Gfx, Platform};
use manian::gfx::{Instance, Material, Vertex, material, pack_normal};
use manian::math::{Aabb, Mat4, PI, Quat, TAU, Vec3, vec2, vec3};
use manian::mesh::human::{Archetype, HumanParams, build_human};
use manian::mesh::vehicle::{Paint, VehicleModel, build_vehicle};
use manian::mesh::{Lod, rgb};
use manian::noise::{Rng, fbm2, ridged2};
use manian::render::{Blend, Camera, Canvas, DrawOpts, Environment, FontKey, Indices, Light, MeshPart, RenderConfig, Renderer, VehicleDraw, VehicleLights};
use manian::settings::Quality;

#[derive(Default)]
struct Geo {
    v: Vec<Vertex>,
    i: Vec<u32>,
}

impl Geo {
    fn vert(&mut self, p: Vec3, n: Vec3, uv: [f32; 2], c: [u8; 4], m: [u8; 4], ao: f32) -> u32 {
        let id = u32::try_from(self.v.len()).unwrap_or(0);
        self.v.push(Vertex { pos: p.to_array(), normal: pack_normal(n, ao), uv, color: c, material: m });
        id
    }

    fn quad(&mut self, p: [Vec3; 4], c: [u8; 4], m: [u8; 4], uv: [[f32; 2]; 4], ao: [f32; 4]) {
        let [a, b, _, d] = p;
        let n = (b - a).cross(d - a).normalize_or(Vec3::Y);
        let base = u32::try_from(self.v.len()).unwrap_or(0);
        for ((q, t), o) in p.iter().zip(uv).zip(ao) {
            self.vert(*q, n, t, c, m, o);
        }
        self.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn flat(&mut self, p: [Vec3; 4], c: [u8; 4], m: [u8; 4]) {
        self.quad(p, c, m, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], [1.0; 4]);
    }

    fn wall(&mut self, a: Vec3, b: Vec3, h: f32, c: [u8; 4], m: [u8; 4]) {
        let up = vec3(0.0, h, 0.0);
        self.quad([a, b, b + up, a + up], c, m, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], [0.55, 0.55, 1.0, 1.0]);
    }

    fn cylinder(&mut self, base: Vec3, (r0, r1): (f32, f32), h: f32, sides: u32, c: [u8; 4], m: [u8; 4]) {
        for s in 0..sides {
            let a0 = s as f32 / sides as f32 * TAU;
            let a1 = (s + 1) as f32 / sides as f32 * TAU;
            let d0 = vec3(a0.cos(), 0.0, a0.sin());
            let d1 = vec3(a1.cos(), 0.0, a1.sin());
            let b = u32::try_from(self.v.len()).unwrap_or(0);
            self.vert(base + d0 * r0, d0, [0.0, 0.0], c, m, 0.6);
            self.vert(base + d1 * r0, d1, [1.0, 0.0], c, m, 0.6);
            self.vert(base + d1 * r1 + vec3(0.0, h, 0.0), d1, [1.0, 1.0], c, m, 1.0);
            self.vert(base + d0 * r1 + vec3(0.0, h, 0.0), d0, [0.0, 1.0], c, m, 1.0);
            self.i.extend_from_slice(&[b, b + 2, b + 1, b, b + 3, b + 2]);
        }
    }

    fn bounds(&self) -> Aabb {
        let mut b = Aabb::EMPTY;
        for v in &self.v {
            b.grow(Vec3 { x: v.pos[0], y: v.pos[1], z: v.pos[2] });
        }
        b
    }

    /// Splits triangles into square chunks by centroid, like world chunks arriving from a streamer.
    fn chunks(&self, size: f32) -> Vec<((i32, i32), Geo)> {
        let mut out: Vec<((i32, i32), Geo)> = Vec::new();
        for t in self.i.as_chunks::<3>().0 {
            let vs: Vec<Vertex> = t.iter().filter_map(|&i| self.v.get(i as usize).copied()).collect();
            if vs.len() != 3 {
                continue;
            }
            let cx = vs.iter().map(|v| v.pos[0]).sum::<f32>() / 3.0;
            let cz = vs.iter().map(|v| v.pos[2]).sum::<f32>() / 3.0;
            let key = ((cx / size).floor() as i32, (cz / size).floor() as i32);
            let at = match out.iter().position(|c| c.0 == key) {
                Some(i) => i,
                None => {
                    out.push((key, Geo::default()));
                    out.len() - 1
                }
            };
            if let Some((_, g)) = out.get_mut(at) {
                for v in vs {
                    let id = u32::try_from(g.v.len()).unwrap_or(0);
                    g.v.push(v);
                    g.i.push(id);
                }
            }
        }
        out
    }

    fn part(&self, blend: Blend) -> MeshPart<'_> {
        MeshPart { vertices: &self.v, indices: Indices::U32(&self.i), blend, bounds: self.bounds() }
    }
}

fn pond_depth(x: f32, z: f32) -> f32 {
    let dx = (x + 70.0) / 26.0;
    let dz = (z - 38.0) / 14.0;
    (1.0 - (dx * dx + dz * dz)).max(0.0)
}

fn ground_h(x: f32, z: f32) -> f32 {
    let hills = fbm2(vec2(x * 0.012, z * 0.012), 4, 2.0, 0.5, 7) * 4.0;
    let flat = ((z.abs() - 12.0) / 30.0).clamp(0.0, 1.0);
    hills * flat - pond_depth(x, z) * 2.4
}

fn ground(g: &mut Geo, water: &mut Geo) {
    let n = 100i32;
    let cell = 4.0;
    let start = u32::try_from(g.v.len()).unwrap_or(0);
    for j in 0..=n {
        for i in 0..=n {
            let x = (i - n / 2) as f32 * cell;
            let z = (j - n / 2) as f32 * cell;
            let h = ground_h(x, z);
            let e = 0.5;
            let nrm = vec3(ground_h(x - e, z) - ground_h(x + e, z), 2.0 * e, ground_h(x, z - e) - ground_h(x, z + e)).normalize_or(Vec3::Y);
            let k = fbm2(vec2(x * 0.03, z * 0.03), 3, 2.0, 0.5, 3);
            let c = if pond_depth(x, z) > 0.05 { rgb(96, 86, 62) } else { manian::mesh::mix(rgb(84, 112, 52), rgb(122, 120, 66), k) };
            let cls = if pond_depth(x, z) > 0.05 { Material::Dirt } else { Material::Grass };
            g.vert(vec3(x, h, z), nrm, [x, z], c, material(0.9, 0.0, 0.0, cls), 1.0);
        }
    }
    let row = (n + 1) as u32;
    for j in 0..n as u32 {
        for i in 0..n as u32 {
            let a = start + j * row + i;
            g.i.extend_from_slice(&[a, a + row, a + row + 1, a, a + row + 1, a + 1]);
        }
    }
    let wn = 24;
    let wb = u32::try_from(water.v.len()).unwrap_or(0);
    for j in 0..=wn {
        for i in 0..=wn {
            let x = -100.0 + i as f32 * 60.0 / wn as f32;
            let z = 22.0 + j as f32 * 32.0 / wn as f32;
            let depth = ((-0.35 - ground_h(x, z)) / 1.2).clamp(0.0, 1.0);
            water.vert(vec3(x, -0.35, z), Vec3::Y, [0.0, 0.0], [150, 200, 190, (depth * 255.0) as u8], material(0.05, 0.0, 0.0, Material::Water), 1.0);
        }
    }
    let wr = wn as u32 + 1;
    for j in 0..wn as u32 {
        for i in 0..wn as u32 {
            let a = wb + j * wr + i;
            water.i.extend_from_slice(&[a, a + wr, a + wr + 1, a, a + wr + 1, a + 1]);
        }
    }
}

fn street(g: &mut Geo, decals: &mut Geo) {
    let asphalt = material(0.85, 0.0, 0.0, Material::Asphalt);
    for s in 0..40 {
        let x0 = -200.0 + s as f32 * 10.0;
        let x1 = x0 + 10.0;
        g.quad([vec3(x0, 0.05, 4.0), vec3(x1, 0.05, 4.0), vec3(x1, 0.05, -4.0), vec3(x0, 0.05, -4.0)], rgb(70, 70, 72), asphalt, [[-4.0, x0], [-4.0, x1], [4.0, x1], [4.0, x0]], [1.0; 4]);
        for side in [-1.0f32, 1.0] {
            let (za, zb) = (4.0 * side, 7.0 * side);
            let (za, zb) = if side > 0.0 { (za, zb) } else { (zb, za) };
            let walk = material(0.8, 0.0, 0.0, Material::Concrete);
            g.flat([vec3(x0, 0.18, zb), vec3(x1, 0.18, zb), vec3(x1, 0.18, za), vec3(x0, 0.18, za)], rgb(168, 160, 146), walk);
            let kerb = 4.0 * side;
            g.quad([vec3(x0, 0.05, kerb), vec3(x1, 0.05, kerb), vec3(x1, 0.18, kerb), vec3(x0, 0.18, kerb)], rgb(150, 148, 140), walk, [[0.0; 2]; 4], [0.6, 0.6, 1.0, 1.0]);
        }
        let paint = material(0.6, 0.0, 0.0, Material::Generic);
        decals.flat([vec3(x0 + 1.0, 0.06, 0.08), vec3(x0 + 5.0, 0.06, 0.08), vec3(x0 + 5.0, 0.06, -0.08), vec3(x0 + 1.0, 0.06, -0.08)], [225, 220, 200, 230], paint);
    }
}

struct Block {
    x: f32,
    z: f32,
    w: f32,
    d: f32,
    h: f32,
    color: [u8; 4],
    cls: Material,
    seed: u32,
}

fn building(g: &mut Geo, glass: &mut Geo, b: Block) {
    let Block { x, z, w, d, h, color, cls, seed } = b;
    let m = material(0.85, 0.0, 0.0, cls);
    let c = [vec3(x, 0.0, z), vec3(x + w, 0.0, z), vec3(x + w, 0.0, z + d), vec3(x, 0.0, z + d)];
    let [c0, c1, c2, c3] = c;
    for (a, b) in [(c1, c0), (c2, c1), (c3, c2), (c0, c3)] {
        g.wall(a, b, h, color, m);
        let along = b - a;
        let len = along.length();
        let dir = along * (1.0 / len.max(0.01));
        let out = dir.cross(Vec3::Y).normalize_or(Vec3::Z) * 0.03;
        let cols = (len / 3.2).floor() as i32;
        let floors = ((h - 1.0) / 3.0).floor() as i32;
        let mut r = Rng::new(u64::from(seed) * 31 + len as u64);
        for f in 0..floors {
            for k in 0..cols {
                let u0 = (k as f32 + 0.3) * len / cols as f32;
                let u1 = u0 + 1.2;
                let y0 = 1.2 + f as f32 * 3.0;
                let p = |u: f32, y: f32| a + dir * u + vec3(0.0, y, 0.0) + out;
                let lit = if r.chance(0.8) { 1.0 } else { 0.0 };
                glass.flat([p(u0, y0), p(u1, y0), p(u1, y0 + 1.6), p(u0, y0 + 1.6)], rgb(40, 52, 60), material(0.05, 0.0, lit, Material::Glass));
                g.flat([p(u0 - 0.12, y0 - 0.12), p(u1 + 0.12, y0 - 0.12), p(u1 + 0.12, y0 - 0.02), p(u0 - 0.12, y0 - 0.02)].map(|q| q + out * 2.0), rgb(210, 204, 190), material(0.7, 0.0, 0.0, Material::Stone));
            }
        }
    }
    let ridge = h + d.min(w) * 0.35;
    let tile = material(0.75, 0.0, 0.0, Material::RoofTile);
    let roof = rgb(168, 82, 52);
    let e = 0.5;
    let (a, b, cc, dd) = (vec3(x - e, h, z - e), vec3(x + w + e, h, z - e), vec3(x + w + e, h, z + d + e), vec3(x - e, h, z + d + e));
    let (r0, r1) = (vec3(x - e, ridge, z + d * 0.5), vec3(x + w + e, ridge, z + d * 0.5));
    g.flat([b, a, r0, r1], roof, tile);
    g.flat([dd, cc, r1, r0], roof, tile);
    let gm = material(0.85, 0.0, 0.0, cls);
    for (p, q, rr) in [(c0, c3, vec3(x, ridge, z + d * 0.5)), (c2, c1, vec3(x + w, ridge, z + d * 0.5))] {
        let base = u32::try_from(g.v.len()).unwrap_or(0);
        let n = (q - p).cross(rr - p).normalize_or(Vec3::X);
        for v in [p + vec3(0.0, h, 0.0), q + vec3(0.0, h, 0.0), rr] {
            g.vert(v, n, [0.0, 0.0], color, gm, 1.0);
        }
        g.i.extend_from_slice(&[base, base + 1, base + 2]);
    }
}

fn mountains() -> Vec<Geo> {
    let mut out = Vec::new();
    let sectors = 16;
    let steps = 24;
    for s in 0..sectors {
        let mut g = Geo::default();
        for k in 0..=steps {
            let a = (s * steps + k) as f32 / (sectors * steps) as f32 * TAU;
            let dir = vec3(a.cos(), 0.0, a.sin());
            let ridge = ridged2(vec2(a * 3.0, 1.7), 4, 19);
            let r = 3200.0 + fbm2(vec2(a * 2.0, 0.3), 3, 2.0, 0.5, 5) * 2600.0;
            let hgt = 180.0 + ridge * 1100.0;
            let c0 = rgb(74, 88, 60);
            let c1 = manian::mesh::mix(rgb(96, 100, 82), rgb(120, 112, 98), ridge);
            let mrock = material(0.9, 0.0, 0.0, Material::Rock);
            let up = Vec3::Y;
            g.vert(dir * 900.0 + vec3(0.0, -2.0, 0.0), up, [0.0, 0.0], c0, material(0.9, 0.0, 0.0, Material::Grass), 1.0);
            g.vert(dir * (r - 700.0) + vec3(0.0, hgt * 0.3, 0.0), (up - dir * 0.6).normalize_or(up), [0.0, 0.0], c0, mrock, 0.8);
            g.vert(dir * r + vec3(0.0, hgt, 0.0), (up - dir * 0.3).normalize_or(up), [0.0, 0.0], c1, mrock, 1.0);
            g.vert(dir * (r + 2500.0) + vec3(0.0, 40.0, 0.0), (up + dir * 0.5).normalize_or(up), [0.0, 0.0], c0, mrock, 1.0);
        }
        for k in 0..steps as u32 {
            let a = k * 4;
            let b = a + 4;
            for l in 0..3 {
                g.i.extend_from_slice(&[a + l, a + l + 1, b + l + 1, a + l, b + l + 1, b + l]);
            }
        }
        out.push(g);
    }
    out
}

fn tree() -> (Geo, Geo) {
    let mut trunk = Geo::default();
    trunk.cylinder(Vec3::ZERO, (0.22, 0.14), 3.2, 7, rgb(92, 74, 58), material(0.9, 0.0, 0.0, Material::Wood));
    let mut leaves = Geo::default();
    let mut r = Rng::new(9);
    let leaf = material(0.7, 0.0, 0.0, Material::Foliage);
    for _ in 0..22 {
        let c = vec3(r.range(-1.6, 1.6), r.range(3.0, 6.0), r.range(-1.6, 1.6));
        let a = r.range(0.0, PI);
        let s = r.range(1.1, 1.8);
        let ax = vec3(a.cos(), 0.0, a.sin()) * s;
        let ay = vec3(0.0, s * 0.9, 0.0);
        let tone = manian::mesh::mix(rgb(58, 92, 38), rgb(98, 120, 50), r.f32());
        let nrm = (c - vec3(0.0, 4.2, 0.0)).normalize_or(Vec3::Y);
        let base = u32::try_from(leaves.v.len()).unwrap_or(0);
        for (p, uv) in [(c - ax - ay, [0.0, 1.0]), (c + ax - ay, [1.0, 1.0]), (c + ax + ay, [1.0, 0.0]), (c - ax + ay, [0.0, 0.0])] {
            leaves.vert(p, nrm, uv, tone, leaf, 0.85);
        }
        leaves.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    (trunk, leaves)
}

fn lamp() -> Geo {
    let mut g = Geo::default();
    let metal = material(0.4, 0.8, 0.0, Material::Metal);
    let dark = rgb(54, 58, 56);
    g.cylinder(Vec3::ZERO, (0.09, 0.06), 6.2, 6, dark, metal);
    g.cylinder(vec3(0.0, 6.1, 0.0), (0.05, 0.05), 0.12, 6, dark, metal);
    let arm = [vec3(-0.05, 6.15, 0.0), vec3(1.3, 6.15, 0.0), vec3(1.3, 6.25, 0.0), vec3(-0.05, 6.25, 0.0)];
    g.flat(arm, dark, metal);
    let [a, b, c, d] = arm;
    g.flat([b, a, d, c].map(|p| p + vec3(0.0, 0.0, 0.001)), dark, metal);
    let head = |x: f32, z: f32, y: f32| vec3(1.3 + x, y, z);
    g.flat([head(-0.35, -0.2, 6.3), head(0.35, -0.2, 6.3), head(0.35, 0.2, 6.3), head(-0.35, 0.2, 6.3)], dark, metal);
    g.flat([head(-0.35, 0.2, 6.12), head(0.35, 0.2, 6.12), head(0.35, -0.2, 6.12), head(-0.35, -0.2, 6.12)], rgb(255, 196, 120), material(0.1, 0.0, 1.0, Material::Light));
    g
}

struct Walker {
    skin: manian::render::SkinHandle,
    mesh_skel: manian::anim::Skeleton,
    start: Vec3,
    dir: f32,
    walking: bool,
    phase: f32,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pref = match args.get(1).map(String::as_str) {
        Some("d3d10") => ffi::BACKEND_D3D10,
        Some("gl33") => ffi::BACKEND_GL33,
        Some("d3d9") => ffi::BACKEND_D3D9,
        _ => ffi::BACKEND_AUTO,
    };
    let frames: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut hour: f32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(19.0);
    let quality = args.get(4).and_then(|s| Quality::from_id(s)).unwrap_or(Quality::High);
    let Some(platform) = Platform::open("Manian renderdemo", 1280, 720, ffi::WINDOW_WINDOWED) else {
        eprintln!("window failed");
        return;
    };
    let (mut w, mut h) = platform.window_size();
    let gfx = match Gfx::init(&platform, pref, w, h, frames == 0) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("gfx init failed: {e}");
            return;
        }
    };
    let name = match gfx.backend {
        ffi::BACKEND_D3D10 => "d3d10",
        ffi::BACKEND_GL33 => "gl33",
        _ => "d3d9",
    };
    println!("backend {name} adapter '{}' float_rt {} quality {}", gfx.caps.adapter_name(), gfx.caps.float_targets, quality.id());
    let cfg = RenderConfig { quality, shadows: quality, render_scale: 1.0, view_distance: 1.0 };
    let mut r = match Renderer::new(&gfx, cfg) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("renderer: {e}");
            return;
        }
    };
    let Some(mut canvas) = Canvas::new(&gfx) else {
        eprintln!("canvas failed");
        return;
    };

    let t0 = platform.time_ns();
    let (mut world, mut water, mut decals, mut glass) = (Geo::default(), Geo::default(), Geo::default(), Geo::default());
    ground(&mut world, &mut water);
    street(&mut world, &mut decals);
    let palette = [rgb(222, 196, 150), rgb(236, 224, 200), rgb(206, 150, 110), rgb(190, 198, 180), rgb(232, 210, 170)];
    let mut x = -120.0;
    let mut k = 0u32;
    while x < 60.0 {
        let wdt = 11.0 + (k % 3) as f32 * 3.0;
        let hgt = 9.5 + ((k * 7) % 4) as f32 * 3.0;
        let col = palette.get(k as usize % palette.len()).copied().unwrap_or(rgb(220, 200, 170));
        building(&mut world, &mut glass, Block { x, z: -21.5, w: wdt, d: 12.0, h: hgt, color: col, cls: Material::Plaster, seed: k });
        if k.is_multiple_of(2) {
            building(&mut world, &mut glass, Block { x: x + 2.0, z: 9.5, w: wdt - 3.0, d: 10.0, h: hgt - 3.0, color: rgb(176, 104, 80), cls: Material::Brick, seed: k + 100 });
        } else {
            let stone = material(0.9, 0.0, 0.0, Material::Stone);
            world.wall(vec3(x, 0.0, 9.0), vec3(x + wdt, 0.0, 9.0), 2.4, rgb(190, 176, 150), stone);
            world.wall(vec3(x + wdt, 0.0, 9.3), vec3(x, 0.0, 9.3), 2.4, rgb(190, 176, 150), stone);
        }
        x += wdt + 1.5;
        k += 1;
    }
    let layers = [(world.chunks(40.0), Blend::Opaque), (glass.chunks(40.0), Blend::Opaque), (decals.chunks(40.0), Blend::Decal), (water.chunks(40.0), Blend::Water)];
    let mut keys: Vec<(i32, i32)> = layers.iter().flat_map(|l| l.0.iter().map(|c| c.0)).collect();
    keys.sort_unstable();
    keys.dedup();
    let mut chunks = Vec::new();
    for k in keys {
        let parts: Vec<MeshPart> = layers.iter().flat_map(|(l, b)| l.iter().filter(|c| c.0 == k).map(|c| c.1.part(*b))).collect();
        if let Some(m) = r.upload_mesh(&gfx, &parts) {
            chunks.push(m);
        }
    }
    let mounts = mountains();
    let mparts: Vec<MeshPart> = mounts.iter().map(|g| g.part(Blend::Opaque)).collect();
    let mountain_mesh = r.upload_mesh(&gfx, &mparts);
    let (trunk, leaves) = tree();
    let tree_mesh = r.upload_mesh(&gfx, &[trunk.part(Blend::Opaque), leaves.part(Blend::AlphaTest)]);
    let lamp_mesh = r.upload_mesh(&gfx, &[lamp().part(Blend::Opaque)]);
    let mut rng = Rng::new(77);
    let mut trees = Vec::new();
    let mut lamps = Vec::new();
    let mut lamp_heads = Vec::new();
    for i in 0..14 {
        let x = -110.0 + i as f32 * 13.0;
        for side in [-1.0f32, 1.0] {
            let p = vec3(x + rng.range(-1.0, 1.0), 0.18, 6.2 * side);
            let m = Mat4::from_trs(p, Quat::from_yaw(rng.range(0.0, TAU)), Vec3::splat(rng.range(0.85, 1.2)));
            trees.push(Instance { rows: m.rows3(), tint: [rng.range(0.85, 1.1), 1.0, rng.range(0.85, 1.0), 1.0] });
        }
        let lp = vec3(x + 6.5, 0.18, -4.6);
        let lm = Mat4::from_trs(lp, Quat::from_yaw(-PI * 0.5), Vec3::ONE);
        lamps.push(Instance { rows: lm.rows3(), tint: [1.0; 4] });
        lamp_heads.push(lm.transform_point(vec3(1.3, 6.0, 0.0)));
    }
    let (false, Some(mountain_mesh), Some(tree_mesh), Some(lamp_mesh)) = (chunks.is_empty(), mountain_mesh, tree_mesh, lamp_mesh) else {
        eprintln!("upload failed: {}", ffi::gfx_error());
        return;
    };
    let tree_inst = r.upload_instances(&gfx, tree_mesh, &trees);

    let clips = ClipLibrary::build();
    let mut walkers = Vec::new();
    let people = [
        (HumanParams::protagonist(), vec3(14.0, 0.18, 5.4), -PI * 0.5, false),
        (HumanParams::random(11, Archetype::OfficeWorker), vec3(-4.0, 0.18, -5.6), -PI * 0.5, true),
        (HumanParams::random(23, Archetype::Tourist), vec3(8.0, 0.18, -5.2), PI * 0.5, true),
        (HumanParams::random(37, Archetype::Elderly), vec3(-12.0, 0.18, 5.6), PI * 0.5, true),
        (HumanParams::random(41, Archetype::Shopkeeper), vec3(20.0, 0.18, -6.0), 0.2, false),
    ];
    for (i, (p, pos, dir, walking)) in people.into_iter().enumerate() {
        let m = build_human(&p, Lod::L0);
        if let Some(skin) = r.upload_skinned(&gfx, &m) {
            walkers.push(Walker { skin, mesh_skel: m.skeleton.clone(), start: pos, dir, walking, phase: i as f32 * 0.37 });
        }
    }
    let models = [(VehicleModel::Sedan, vec3(4.0, 0.05, 2.0), PI * 0.5), (VehicleModel::Taxi, vec3(-6.0, 0.05, 2.0), PI * 0.5), (VehicleModel::Police, vec3(-14.0, 0.05, -2.0), -PI * 0.5), (VehicleModel::CityBus, vec3(-32.0, 0.05, -2.0), -PI * 0.5)];
    let mut cars = Vec::new();
    for (i, (model, pos, yaw)) in models.into_iter().enumerate() {
        let v = build_vehicle(model, Paint::stock(model, 5 + i as u32 * 13), Lod::L0);
        if let Some(hnd) = r.upload_vehicle(&gfx, &v) {
            cars.push((hnd, model, Mat4::from_trs(pos, Quat::from_yaw(yaw), Vec3::ONE)));
        }
    }
    println!("scene built in {:.0} ms", (platform.time_ns().saturating_sub(t0)) as f64 * 1e-6);

    let mut cam_pos = vec3(30.0, 2.4, 1.4);
    let mut yaw = PI * 0.5 - 0.06;
    let mut pitch = 0.02;
    let mut keys = [false; 256];
    let mut looking = false;
    let mut events = Vec::new();
    let mut frame = 0u32;
    let mut pose_rows = Vec::new();
    let start = platform.time_ns();
    let mut last = start;
    let mut timed = (0u64, 0u32);
    let mut cpu_ns = 0u64;
    let mut stats = manian::render::FrameStats::default();
    let mut avg_ms = 0.0f32;
    'run: loop {
        platform.poll(&mut events);
        for e in &events {
            match e.kind {
                ffi::EV_CLOSE => break 'run,
                ffi::EV_KEY_DOWN if e.a == 0x1B => break 'run,
                ffi::EV_KEY_DOWN | ffi::EV_KEY_UP => {
                    if let Some(k) = keys.get_mut(e.a.clamp(0, 255) as usize) {
                        *k = e.kind == ffi::EV_KEY_DOWN;
                    }
                }
                ffi::EV_MOUSE_BUTTON if e.a == 1 => {
                    looking = e.b != 0;
                    platform.set_cursor_mode(if looking { ffi::CURSOR_CAPTURED } else { ffi::CURSOR_NORMAL });
                }
                ffi::EV_MOUSE_DELTA if looking => {
                    yaw -= e.a as f32 * 0.003;
                    pitch = (pitch - e.b as f32 * 0.003).clamp(-1.5, 1.5);
                }
                ffi::EV_RESIZE => {
                    w = e.a.max(1) as u32;
                    h = e.b.max(1) as u32;
                    gfx.resize(w, h);
                }
                _ => {}
            }
        }
        let now = platform.time_ns();
        let dt = ((now.saturating_sub(last)) as f32 * 1e-9).min(0.1);
        last = now;
        let t = if frames > 0 { frame as f32 / 60.0 } else { (now.saturating_sub(start)) as f32 * 1e-9 };
        let key = |c: u8| keys.get(usize::from(c)).copied().unwrap_or(false);
        let cam = Camera::yaw_pitch(cam_pos, yaw, pitch, 62.0);
        let speed = if key(0x10) { 40.0 } else { 8.0 } * dt;
        let fwd = cam.forward();
        let right = cam.rot.right();
        let mv = |k: u8, v: Vec3| if key(k) { v } else { Vec3::ZERO };
        cam_pos += (mv(b'W', fwd) - mv(b'S', fwd) + mv(b'D', right) - mv(b'A', right) + mv(b'E', Vec3::Y) - mv(b'Q', Vec3::Y)) * speed;
        hour = (hour + (if key(b'T') { 1.5 } else { 0.0 } - if key(b'G') { 1.5 } else { 0.0 }) * dt).rem_euclid(24.0);

        let env = Environment { time_of_day_hours: hour, ..Environment::default() };
        let lit = env.lighting();
        r.begin(&cam, &lit, t);
        let still = DrawOpts::default();
        for c in &chunks {
            r.draw_mesh(*c, &Mat4::IDENTITY, &DrawOpts { ground_y: Some(0.0), ..still });
        }
        r.draw_mesh(mountain_mesh, &Mat4::IDENTITY, &DrawOpts { cast_shadow: false, ..still });
        if let Some(ti) = tree_inst {
            r.draw_instances(tree_mesh, ti, &DrawOpts { wind: 0.5 + lit.wind.y, ..still });
        }
        r.draw_instances_dynamic(&gfx, lamp_mesh, &lamps, &still);
        if lit.street_lights > 0.01 {
            for p in &lamp_heads {
                r.add_light(Light::street_lamp(*p, lit.street_lights));
            }
        }
        for wk in &walkers {
            let clip_id = if wk.walking { ClipId::Walk } else { ClipId::Idle };
            let Some(clip) = clips.get(clip_id) else { continue };
            let ct = t + wk.phase * clip.duration;
            let mut pose = Pose::rest(&wk.mesh_skel);
            clip.sample(ct, &wk.mesh_skel, true, &mut pose);
            pose.skin_rows(&wk.mesh_skel, &mut pose_rows);
            let travel = if wk.walking { (t * 1.35 + wk.phase * 7.0) % 24.0 - 12.0 } else { 0.0 };
            let q = Quat::from_yaw(wk.dir);
            let pos = wk.start + q.forward() * travel;
            r.draw_character(wk.skin, &Mat4::from_trs(pos, q, Vec3::ONE), &pose_rows, &still);
        }
        let night = lit.street_lights > 0.3;
        for (hnd, model, m) in &cars {
            let blink = (t * 1.6).fract() < 0.5;
            let lights = VehicleLights {
                head: night,
                tail: night,
                brake: *model == VehicleModel::Taxi,
                indicator_left: *model == VehicleModel::Sedan && blink,
                beacon_blue: *model == VehicleModel::Police && blink,
                beacon_red: *model == VehicleModel::Police && !blink,
                sign: night,
                ..VehicleLights::default()
            };
            r.draw_vehicle(*hnd, &VehicleDraw::at(*m, lights), &still);
        }

        if !gfx.frame_begin() {
            continue;
        }
        let serif = FontKey::serif(40, 400);
        let sans = FontKey::sans(17, 400);
        let small = FontKey::sans(14, 600);
        canvas.text(&platform, serif, 36.0, 28.0, "Karaköy Rıhtımı", [244, 236, 220, 235]);
        canvas.fill_rect(38.0, 82.0, 120.0, 1.0, [244, 236, 220, 160]);
        let hh = hour.floor() as u32;
        let mm = ((hour - hour.floor()) * 60.0) as u32;
        let info = format!("{name} · {} · {hh:02}:{mm:02} · {avg_ms:.2} ms · {} draws · {} tris", quality.id(), stats.draws, stats.triangles);
        canvas.text(&platform, sans, 38.0, 92.0, &info, [236, 232, 224, 220]);
        canvas.text(&platform, small, 38.0, 116.0, "Pijamalı hasta yağız şoföre çabucak güvendi · İĞÜŞÖÇ ığüşöç", [236, 232, 224, 170]);
        let (cx, cy) = (w as f32 - 90.0, h as f32 - 90.0);
        canvas.disc(cx, cy, 58.0, [18, 20, 22, 140]);
        canvas.circle(cx, cy, 58.0, 1.5, [236, 232, 224, 200]);
        canvas.pie(cx, cy, 52.0, -yaw - PI * 0.5 - 0.5, -yaw - PI * 0.5 + 0.5, [236, 232, 224, 50]);
        canvas.arc(cx, cy, 64.0, 3.0, (-PI * 0.5 - 0.2, -PI * 0.5 + 0.2), [214, 120, 60, 230]);
        canvas.text_aligned(&platform, small, cx - 20.0, cy - 80.0 - 14.0, 40.0, manian::render::Align::Center, "K", [236, 232, 224, 230]);
        canvas.line(cx - 6.0, cy, cx + 6.0, cy, 1.5, [236, 232, 224, 230]);
        canvas.line(cx, cy - 6.0, cx, cy + 6.0, 1.5, [236, 232, 224, 230]);
        stats = r.render(&gfx, w, h, Some(&mut canvas));
        let cpu_end = platform.time_ns();
        frame += 1;
        if frames > 0 && frame == frames {
            if let Some((sw, sh, px)) = gfx.screenshot() {
                if let Some(png) = manian::png::encode_rgba(sw, sh, &px) {
                    let path = format!("target/renderdemo-{name}-{}.png", args.get(3).map_or("19.0", String::as_str));
                    match std::fs::write(&path, png) {
                        Ok(()) => println!("wrote {path} ({sw}x{sh})"),
                        Err(e) => eprintln!("write failed: {e}"),
                    }
                }
            } else {
                eprintln!("screenshot failed: {}", ffi::gfx_error());
            }
        }
        gfx.frame_end(frames == 0);
        let end = platform.time_ns();
        if frame > 20 {
            timed.0 += end.saturating_sub(now);
            cpu_ns += cpu_end.saturating_sub(now);
            timed.1 += 1;
            avg_ms = (timed.0 as f64 / f64::from(timed.1.max(1)) * 1e-6) as f32;
        }
        if frames > 0 && frame >= frames {
            break;
        }
    }
    let cpu_ms = cpu_ns as f64 / f64::from(timed.1.max(1)) * 1e-6;
    println!("frames {} avg frame {:.2} ms (cpu {cpu_ms:.2} ms); draws {} (shadow {}) tris {} items {} lights {}", timed.1, avg_ms, stats.draws, stats.shadow_draws, stats.triangles, stats.items, stats.lights);
    canvas.destroy(&gfx, &platform);
    r.destroy(&gfx);
}
