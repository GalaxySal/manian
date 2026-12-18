//! Dev-only model viewer: software-rasterises procedural people, vehicles and props into PNG
//! contact sheets under target/modelview/. Usage: `cargo run --release --example modelview [humans|anim|vehicles|props]`.

use manian::anim::{ClipId, ClipLibrary, Pose};
use manian::gfx::{SkinVertex, Vertex};
use manian::math::{Mat4, Vec3, vec3};
use manian::mesh::human::{Archetype, HumanParams, build_human};
use manian::mesh::props::{Prop, build_prop};
use manian::mesh::vehicle::{Paint, VehicleMesh, VehicleModel, build_vehicle};
use manian::mesh::{Lod, StaticMesh};

#[derive(Clone, Copy)]
struct V {
    p: Vec3,
    n: Vec3,
    c: [f32; 3],
    ao: f32,
    emit: f32,
}

struct Canvas {
    w: usize,
    h: usize,
    rgb: Vec<[f32; 3]>,
    z: Vec<f32>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Canvas {
        let mut c = Canvas { w, h, rgb: vec![[0.0; 3]; w * h], z: vec![f32::MAX; w * h] };
        for y in 0..h {
            let t = y as f32 / h as f32;
            for x in 0..w {
                if let Some(p) = c.rgb.get_mut(y * w + x) {
                    *p = [0.62 - 0.12 * t, 0.64 - 0.12 * t, 0.66 - 0.1 * t];
                }
            }
        }
        c
    }

    fn draw(&mut self, cell: [usize; 4], vp: &Mat4, tris: &[[V; 3]]) {
        let [cx, cy, cw, ch] = cell;
        let light = vec3(-0.45, 0.8, -0.4).normalize_or(Vec3::Y);
        for t in tris {
            let s: Vec<(f32, f32, f32)> = t
                .iter()
                .filter_map(|v| {
                    let c = vp.project_point(v.p);
                    if c.w <= 0.01 {
                        return None;
                    }
                    Some((cx as f32 + (c.x / c.w * 0.5 + 0.5) * cw as f32, cy as f32 + (0.5 - c.y / c.w * 0.5) * ch as f32, c.z / c.w))
                })
                .collect();
            let [Some(a), Some(b), Some(c)] = [s.first().copied(), s.get(1).copied(), s.get(2).copied()] else { continue };
            let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            if area >= 0.0 {
                continue;
            }
            let x0 = a.0.min(b.0).min(c.0).floor().max(cx as f32) as usize;
            let x1 = a.0.max(b.0).max(c.0).ceil().min((cx + cw) as f32 - 1.0).max(0.0) as usize;
            let y0 = a.1.min(b.1).min(c.1).floor().max(cy as f32) as usize;
            let y1 = a.1.max(b.1).max(c.1).ceil().min((cy + ch) as f32 - 1.0).max(0.0) as usize;
            let shade = |v: &V| {
                let d = v.n.dot(light).max(0.0);
                let sky = 0.5 + 0.5 * v.n.y;
                let k = 0.32 * v.ao * (0.6 + 0.4 * sky) + 0.78 * d * (0.55 + 0.45 * v.ao);
                [v.c[0] * k + v.emit * v.c[0], v.c[1] * k + v.emit * v.c[1], v.c[2] * k + v.emit * v.c[2]]
            };
            let sa = shade(&t[0]);
            let sb = shade(&t[1]);
            let sc = shade(&t[2]);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let w0 = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) / area;
                    let w1 = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * a.2 + w1 * b.2 + w2 * c.2;
                    let i = y * self.w + x;
                    if let (Some(zb), Some(px)) = (self.z.get_mut(i), self.rgb.get_mut(i))
                        && z < *zb
                    {
                        *zb = z;
                        *px = [(sa[0], sb[0], sc[0]), (sa[1], sb[1], sc[1]), (sa[2], sb[2], sc[2])].map(|(a, b, c)| w0 * a + w1 * b + w2 * c);
                    }
                }
            }
        }
    }

    fn save(&self, name: &str) {
        let mut out = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.rgb {
            for c in p {
                out.push((c.clamp(0.0, 1.0).powf(1.0 / 1.25) * 255.0) as u8);
            }
            out.push(255);
        }
        let dir = std::path::Path::new("target/modelview");
        let _ = std::fs::create_dir_all(dir);
        if let Some(png) = manian::png::encode_rgba(self.w as u32, self.h as u32, &out) {
            let _ = std::fs::write(dir.join(name), png);
            println!("wrote target/modelview/{name}");
        }
    }
}

fn unpack(n: [u8; 4]) -> (Vec3, f32) {
    let f = |v: u8| f32::from(v) / 255.0 * 2.0 - 1.0;
    (vec3(f(n[0]), f(n[1]), f(n[2])).normalize_or(Vec3::Y), f32::from(n[3]) / 255.0)
}

fn col(c: [u8; 4]) -> [f32; 3] {
    [0, 1, 2].map(|k| (f32::from(c.get(k).copied().unwrap_or(0)) / 255.0).powf(1.25))
}

fn tris_static(m: &StaticMesh, xf: &Mat4) -> Vec<[V; 3]> {
    let vs: Vec<V> = m
        .vertices
        .iter()
        .map(|v: &Vertex| {
            let (n, ao) = unpack(v.normal);
            V { p: xf.transform_point(Vec3 { x: v.pos[0], y: v.pos[1], z: v.pos[2] }), n: xf.transform_vector(n).normalize_or(n), c: col(v.color), ao, emit: f32::from(v.material[2]) / 255.0 }
        })
        .collect();
    m.indices.as_chunks::<3>().0.iter().filter_map(|&[a, b, c]| Some([*vs.get(usize::from(a))?, *vs.get(usize::from(b))?, *vs.get(usize::from(c))?])).collect()
}

fn tris_skinned(verts: &[SkinVertex], idx: &[u16], rows: &[[[f32; 4]; 3]], xf: &Mat4) -> Vec<[V; 3]> {
    let vs: Vec<V> = verts
        .iter()
        .map(|v| {
            let mut m = [[0.0f32; 4]; 3];
            for (&b, &wt) in v.bones.iter().zip(v.weights.iter()) {
                let w = f32::from(wt) / 255.0;
                if let Some(r) = rows.get(usize::from(b)) {
                    for (a, b) in m.iter_mut().zip(r.iter()) {
                        for (x, y) in a.iter_mut().zip(b.iter()) {
                            *x += y * w;
                        }
                    }
                }
            }
            let p = Vec3 { x: v.pos[0], y: v.pos[1], z: v.pos[2] };
            let (n, ao) = unpack(v.normal);
            let tp = |r: &[f32; 4], q: Vec3, w: f32| r[0] * q.x + r[1] * q.y + r[2] * q.z + r[3] * w;
            let pp = vec3(tp(&m[0], p, 1.0), tp(&m[1], p, 1.0), tp(&m[2], p, 1.0));
            let nn = vec3(tp(&m[0], n, 0.0), tp(&m[1], n, 0.0), tp(&m[2], n, 0.0)).normalize_or(n);
            V { p: xf.transform_point(pp), n: xf.transform_vector(nn).normalize_or(nn), c: col(v.color), ao, emit: 0.0 }
        })
        .collect();
    idx.as_chunks::<3>().0.iter().filter_map(|&[a, b, c]| Some([*vs.get(usize::from(a))?, *vs.get(usize::from(b))?, *vs.get(usize::from(c))?])).collect()
}

fn camera(target: Vec3, dist: f32, yaw: f32, pitch: f32, fov: f32, aspect: f32) -> Mat4 {
    let eye = target + vec3(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()) * dist;
    Mat4::perspective(fov, aspect, 0.05, 200.0) * Mat4::look_at(eye, target, Vec3::Y)
}

fn humans() {
    let mut people = vec![HumanParams::protagonist()];
    for (i, a) in Archetype::ALL.iter().enumerate() {
        people.push(HumanParams::random(100 + i as u32 * 7, *a));
    }
    let (cw, ch) = (180usize, 330usize);
    let cols = 6;
    for (sheet, chunk) in people.chunks(6).enumerate() {
        let mut cv = Canvas::new(cw * cols, ch * chunk.len());
        for (r, p) in chunk.iter().enumerate() {
            let m = build_human(p, Lod::L0);
            let mut rows = Vec::new();
            Pose::rest(&m.skeleton).skin_rows(&m.skeleton, &mut rows);
            let t = tris_skinned(&m.vertices, &m.indices, &rows, &Mat4::IDENTITY);
            let mid = vec3(0.0, p.height * 0.5, 0.0);
            for (c, yaw) in [0.0f32, 0.7, std::f32::consts::FRAC_PI_2, std::f32::consts::PI].iter().enumerate() {
                cv.draw([c * cw, r * ch, cw, ch], &camera(mid, 5.2, *yaw, 0.08, 0.4, cw as f32 / ch as f32), &t);
            }
            let head = vec3(0.0, p.height - 0.1, 0.0);
            cv.draw([4 * cw, r * ch, cw, ch / 2], &camera(head, 0.75, 0.35, 0.05, 0.4, cw as f32 / (ch / 2) as f32), &t);
            cv.draw([4 * cw, r * ch + ch / 2, cw, ch / 2], &camera(head, 0.75, -1.2, 0.05, 0.4, cw as f32 / (ch / 2) as f32), &t);
            let hand = m.skeleton.joint(manian::anim::Bone::HandL) + vec3(-0.02, -0.05, 0.0);
            cv.draw([5 * cw, r * ch, cw, ch / 2], &camera(hand, 0.45, 1.2, 0.1, 0.5, cw as f32 / (ch / 2) as f32), &t);
            for (k, lod) in [Lod::L1, Lod::L2].iter().enumerate() {
                let ml = build_human(p, *lod);
                let tl = tris_skinned(&ml.vertices, &ml.indices, &rows, &Mat4::IDENTITY);
                cv.draw([5 * cw + k * cw / 2, r * ch + ch / 2, cw / 2, ch / 2], &camera(mid, 5.2, 0.4, 0.08, 0.4, 1.0 / ((ch / 2) as f32 / (cw / 2) as f32)), &tl);
            }
            println!("{:?} {:?} age {:.0}: L0 {} L1 {} L2 {}", p.sex, p.outfit.top, p.age, m.triangle_count(), build_human(p, Lod::L1).triangle_count(), build_human(p, Lod::L2).triangle_count());
        }
        cv.save(&format!("humans{sheet}.png"));
    }
}

fn anim() {
    let lib = ClipLibrary::build();
    let p = HumanParams::protagonist();
    let m = build_human(&p, Lod::L0);
    let s = &m.skeleton;
    let shots = [
        (ClipId::Idle, 0.3),
        (ClipId::Walk, 0.1),
        (ClipId::Walk, 0.35),
        (ClipId::Run, 0.2),
        (ClipId::Sprint, 0.4),
        (ClipId::CrouchWalk, 0.3),
        (ClipId::JumpStart, 0.5),
        (ClipId::PistolAim, 0.0),
        (ClipId::RifleAim, 0.0),
        (ClipId::PunchCombo, 0.43),
        (ClipId::DeathFront, 1.0),
        (ClipId::EnterCar, 0.55),
        (ClipId::SitDrive, 0.0),
        (ClipId::PhoneCall, 0.2),
        (ClipId::Smoke, 0.3),
        (ClipId::HandsUp, 0.2),
    ];
    let (cw, ch) = (200usize, 300usize);
    let cols = 4;
    let mut cv = Canvas::new(cw * cols, ch * shots.len().div_ceil(cols) * 2);
    let mut rows = Vec::new();
    for (k, (id, f)) in shots.iter().enumerate() {
        let Some(c) = lib.get(*id) else { continue };
        let mut pose = Pose::rest(s);
        c.sample(c.duration * f, s, true, &mut pose);
        pose.apply_twist(s);
        pose.skin_rows(s, &mut rows);
        let t = tris_skinned(&m.vertices, &m.indices, &rows, &Mat4::IDENTITY);
        let (cx, cy) = ((k % cols) * cw, (k / cols) * ch * 2);
        let mid = vec3(0.0, 0.85, 0.0);
        cv.draw([cx, cy, cw, ch], &camera(mid, 5.5, 0.6, 0.12, 0.42, cw as f32 / ch as f32), &t);
        cv.draw([cx, cy + ch, cw, ch], &camera(mid, 5.5, 1.57, 0.05, 0.42, cw as f32 / ch as f32), &t);
    }
    cv.save("anim.png");
}

fn vehicles() {
    let (cw, ch) = (300usize, 190usize);
    let models = VehicleModel::ALL;
    let mut cv = Canvas::new(cw * 4, ch * models.len());
    for (r, model) in models.iter().enumerate() {
        let paint = Paint::stock(*model, r as u32 * 13 + 5);
        let t0 = std::time::Instant::now();
        let vm = build_vehicle(*model, paint, Lod::L0);
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        let t = vehicle_tris(&vm);
        let spec = model.spec();
        let len = spec.length;
        let mid = vec3(0.0, spec.height * 0.45, 0.0);
        let d = len * 1.55 + 1.0;
        for (c, (yaw, pitch)) in [(0.8f32, 0.25f32), (-2.4, 0.2), (std::f32::consts::FRAC_PI_2, 0.02)].iter().enumerate() {
            cv.draw([c * cw, r * ch, cw, ch], &camera(mid, d, *yaw, *pitch, 0.5, cw as f32 / ch as f32), &t);
        }
        let seat = spec.seats.first().map_or(vec3(-0.35, 1.0, 0.0), |s| s.eye);
        cv.draw([3 * cw, r * ch, cw, ch], &(Mat4::perspective(1.2, cw as f32 / ch as f32, 0.05, 100.0) * Mat4::look_at(seat, seat + vec3(0.1, -0.15, -1.0), Vec3::Y)), &t);
        let l2 = build_vehicle(*model, paint, Lod::L2);
        println!("{:<14} L0 {:>5} tris L1 {:>5} L2 {:>4}  {:.2} ms", spec.name, vm.triangle_count(), build_vehicle(*model, paint, Lod::L1).triangle_count(), l2.triangle_count(), ms);
    }
    cv.save("vehicles.png");
}

fn vehicle_tris(vm: &VehicleMesh) -> Vec<[V; 3]> {
    let mut t = Vec::new();
    for part in &vm.parts {
        let xf = Mat4::translation(part.pivot);
        t.extend(tris_static(&part.opaque, &xf));
        t.extend(tris_static(&part.glass, &xf));
    }
    for w in &vm.wheels {
        let xf = Mat4::translation(w.pos) * if w.pos.x > 0.0 { Mat4::from_quat(manian::math::Quat::from_yaw(manian::math::PI)) } else { Mat4::IDENTITY };
        t.extend(tris_static(&vm.wheel, &xf));
    }
    t
}

fn props() {
    let (cw, ch) = (260usize, 200usize);
    let mut cv = Canvas::new(cw * Prop::ALL.len(), ch);
    for (k, p) in Prop::ALL.iter().enumerate() {
        let pm = build_prop(*p);
        let t = tris_static(&pm.mesh, &Mat4::IDENTITY);
        let b = pm.mesh.bounds;
        let size = (b.max - b.min).length().max(0.05);
        cv.draw([k * cw, 0, cw, ch], &camera(b.center(), size * 2.2, 0.9, 0.35, 0.5, cw as f32 / ch as f32), &t);
        println!("{:?}: {} tris", p, pm.mesh.triangle_count());
    }
    cv.save("props.png");
}

fn main() {
    let what = std::env::args().nth(1).unwrap_or_else(|| "all".to_string());
    let t = std::time::Instant::now();
    let mut n = 0;
    for s in 0..50u32 {
        n += build_human(&HumanParams::random(s, Archetype::ALL.get(s as usize % 10).copied().unwrap_or(Archetype::Student)), Lod::L0).triangle_count();
    }
    println!("50 LOD0 humans: {:.2} ms each ({} tris avg)", t.elapsed().as_secs_f32() * 1000.0 / 50.0, n / 50);
    if what == "all" || what == "humans" {
        humans();
    }
    if what == "all" || what == "anim" {
        anim();
    }
    if what == "all" || what == "vehicles" {
        vehicles();
    }
    if what == "all" || what == "props" {
        props();
    }
}
