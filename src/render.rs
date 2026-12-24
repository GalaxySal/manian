use crate::ffi::{self, DrawArgs, Instance, Vertex};
use crate::math::*;
use crate::mesh::{Gpu, Shared, is_cutout, pack_n};
use crate::people;
use crate::rig;
use crate::shader::{self, Dialect, build};
use crate::tex;
use std::rc::Rc;

/// Shadow map edge and covered distance for each quality step.
const SHADOWS: [(u32, f32); 4] = [(8, 0.0), (512, 55.0), (1024, 85.0), (2048, 110.0)];
const FX_QUADS: usize = 2048;
const UI_QUADS: usize = 12000;

#[derive(Clone, Copy, Default)]
pub struct Env {
    pub sun: V3,
    pub sun_col: V3,
    pub zenith: V3,
    pub horizon: V3,
    pub ambient: V3,
    pub bounce: V3,
    pub glow: V3,
    pub fog: f32,
    pub cloud: f32,
    pub wet: f32,
    pub wind: f32,
    pub night: f32,
    pub indoor: f32,
    pub time: f32,
    /// 1 when the eye is below the sea surface.
    pub under: f32,
    /// Share of the windows in town that are dark: half in the evening, nearly all before dawn.
    pub asleep: f32,
}
impl Env {
    /// Physical-looking daylight for hour 0..24; `cloud` and `rain` in 0..1.
    pub fn at(hour: f32, cloud: f32, rain: f32, wet: f32, time: f32) -> Self {
        let a = (hour - 6.0) / 12.0 * PI;
        let elev = a.sin();
        let dir = v3(a.cos() * 0.85, elev * 0.9 + 0.02, 0.42).norm();
        let day = smooth(-0.08, 0.22, elev);
        let low = 1.0 - smooth(0.05, 0.6, elev);
        let night = 1.0 - smooth(-0.12, 0.08, elev);
        let grey = cloud * 0.75;
        let warm = v3(1.0, 0.95, 0.86).lerp(v3(1.0, 0.5, 0.2), low);
        let moon = v3(0.05, 0.07, 0.11);
        let lum = |c: V3| c.dot(v3(0.3, 0.6, 0.1));
        let dull = |c: V3, k: f32| c.lerp(v3(1.0, 1.02, 1.06) * lum(c), k);
        let zen = v3(0.006, 0.01, 0.024).lerp(v3(0.10, 0.23, 0.55), day);
        let zen = zen.lerp(v3(0.16, 0.2, 0.42), low * day * 0.6);
        let hor = v3(0.014, 0.02, 0.036).lerp(v3(0.56, 0.68, 0.8), day);
        let hor = hor.lerp(v3(0.86, 0.5, 0.3), low * day * 0.8);
        let (sun, sun_col) = if elev > -0.05 { (dir, warm * (3.1 * smooth(-0.05, 0.25, elev))) } else { (v3(-dir.x, 0.6, -0.42).norm(), moon * smooth(0.05, 0.2, -elev)) };
        Self {
            under: 0.0,
            asleep: 0.5 + 0.44 * smooth(21.8, 25.2, if hour < 12.0 { hour + 24.0 } else { hour }) * (1.0 - smooth(5.2, 7.2, if hour < 12.0 { hour } else { 0.0 })),
            sun,
            sun_col: sun_col * (1.0 - grey * 0.85),
            zenith: dull(zen, grey) * (1.0 - rain * 0.35),
            horizon: dull(hor, grey) * (1.0 - rain * 0.3),
            ambient: dull(zen * 0.75 + hor * 0.62, grey * 0.6) * (1.0 - rain * 0.2) + v3(0.012, 0.015, 0.024) * (1.0 + night * 1.1),
            bounce: dull(hor * 0.28 + warm * (day * 0.12), 0.2) + v3(0.008, 0.009, 0.012) * (1.0 + night * 1.1),
            glow: warm * (day * (0.35 + low * 0.9) * (1.0 - grey)),
            fog: 0.00011 + low * day * 0.00009 + rain * 0.0009 + cloud * 0.00006,
            cloud,
            wet,
            wind: 0.35 + rain * 0.8,
            night,
            indoor: 0.0,
            time,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Lamp {
    pub pos: V3,
    pub color: V3,
    pub range: f32,
    pub spot: Option<(V3, f32)>,
}
pub struct Trees {
    pub mesh: Shared,
    pub low: Shared,
    pub buffer: Rc<Buffer>,
    pub first: u32,
    pub count: u32,
    pub span: f32,
}
pub struct Buffer(pub u32);
impl Drop for Buffer {
    fn drop(&mut self) {
        ffi::buffer_free(self.0);
    }
}
/// Daylight that falls into the room the eye is in, window by window, in the frame of the building.
pub struct Daylight {
    pub frame: Xf,
    pub front: f32,
    pub panes: Vec<Pane>,
}
pub struct Pane {
    /// Sides, sill and lintel of what no curtain covers.
    pub gap: [f32; 4],
    /// Sides and depth of the room behind.
    pub room: [f32; 3],
    /// Shares of the sun and of the sky that get through, and how open the whole room stands.
    pub sun: f32,
    pub sky: f32,
    pub open: f32,
}
pub struct Object {
    pub mesh: Shared,
    pub xf: Xf,
    pub tint: [f32; 4],
    pub shadow: bool,
    pub emissive: f32,
}
pub struct Skin {
    pub mesh: Rc<SkinGpu>,
    pub xf: Xf,
    pub bones: Vec<[f32; 4]>,
    pub palette: [[f32; 4]; 16],
}
#[derive(Default)]
pub struct SkinGpu {
    pub vb: u32,
    pub ib: u32,
    pub count: u32,
}
impl Drop for SkinGpu {
    fn drop(&mut self) {
        ffi::buffer_free(self.vb);
        ffi::buffer_free(self.ib);
    }
}
#[derive(Clone, Copy)]
pub struct Puff {
    pub pos: V3,
    pub size: f32,
    pub color: [f32; 4],
    pub stretch: V3,
    pub soft: bool,
    pub add: bool,
}

#[derive(Default)]
pub struct Scene {
    pub cam: Xf,
    pub fov: f32,
    pub env: Env,
    pub statics: Vec<(Shared, V3)>,
    pub casters: Vec<(Shared, V3)>,
    pub terrain: Vec<(Shared, V3)>,
    pub water: Vec<(Shared, V3)>,
    pub trees: Vec<(Trees, V3, bool)>,
    pub objects: Vec<Object>,
    pub indoor: Vec<Object>,
    /// The part of the front with free windows; from indoors the street is seen only through it. Without any it has no width.
    pub opening: Option<[V3; 4]>,
    pub glass: Vec<Object>,
    /// Tulle and other cloth to be seen through, indoors.
    pub sheer: Vec<Object>,
    pub daylight: Option<Daylight>,
    /// Simplified stand-ins drawn only into the shadow map.
    pub shades: Vec<Object>,
    pub skins: Vec<Skin>,
    pub lamps: Vec<Lamp>,
    pub puffs: Vec<Puff>,
    pub fade: [f32; 4],
}

#[derive(Default, Clone, Copy)]
struct Programs {
    world: u32,
    cutout: u32,
    glaze: u32,
    terrain: u32,
    inst: u32,
    inst_cut: u32,
    skin: u32,
    sh_world: u32,
    sh_inst: u32,
    sh_inst_cut: u32,
    sh_skin: u32,
    sky: u32,
    water: u32,
    fx: u32,
    smoke: u32,
    bright: u32,
    blur: u32,
    resolve: u32,
    ui: u32,
    image: u32,
}

pub struct Renderer {
    pub backend: u32,
    pub size: [u32; 2],
    pub scale: f32,
    /// Size, sway and fade of the scene kept in the scene target.
    pub held: Option<([u32; 2], [f32; 2], [f32; 4])>,
    pub draws: u32,
    pub triangles: u32,
    pub textures: Vec<u32>,
    p: Programs,
    scene: u32,
    bloom: [u32; 2],
    shadow: u32,
    map: u32,
    /// The last shadow map of the street: its matrix, the eye it was drawn for and its depth.
    cast: Option<([[f32; 4]; 3], V3, f32)>,
    filter: u32,
    pub tv: u32,
    /// Made when somebody first enters an office.
    pub office: u32,
    /// The laptop's picture with the light cells of the gear below it.
    pub desk: u32,
    quad: (u32, u32),
    fx_vb: u32,
    quad_ib: u32,
    ui_vb: u32,
}

const SURFACE: &str = include_str!("../shaders/surface.sh");

/// Name, source, vertex layout and switches of one program.
type Recipe<'a> = (&'a str, &'a str, usize, &'a [&'a str]);

/// Builds every program, sharing the compiling among threads.
fn prepare(dialect: Dialect, lib: &str, list: &[Recipe]) -> Result<Vec<u32>, String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some((k, (name, src, layout, defs))) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|k| list.get(k).map(|r| (k, r))) {
            let (vs, ps) = build(&src.replace("SKYLIB", lib), *layout, dialect, defs);
            done.push((k, shader::code(name, dialect, &vs, &ps)));
        }
        done
    };
    let code: Vec<Result<[Vec<u8>; 2], String>> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..4).map(|_| s.spawn(work)).collect();
        let mut all: Vec<_> = hands.into_iter().filter_map(|h| h.join().ok()).flatten().collect();
        all.sort_by_key(|d| d.0);
        all.into_iter().map(|d| d.1).collect()
    });
    let make = |((name, _, layout, _), code): (&Recipe, Result<[Vec<u8>; 2], String>)| {
        let [vs, ps] = code.map_err(|e| format!("{name}: {e}"))?;
        match ffi::program(*layout as u32, &vs, &ps) {
            0 => Err(format!("{name}: {}", ffi::error())),
            p => Ok(p),
        }
    };
    list.iter().zip(code).map(make).collect()
}

impl Renderer {
    pub fn new(backend: u32, size: [u32; 2]) -> Result<Self, String> {
        let dialect = Dialect::from_backend(backend);
        let lib = SURFACE.split("//#").find_map(|s| s.strip_prefix("common")).unwrap_or_default();
        let shadow_src = include_str!("../shaders/shadow.sh");
        let post = include_str!("../shaders/post.sh");
        let fx = include_str!("../shaders/fx.sh");
        let ui = include_str!("../shaders/ui.sh");
        let list: [Recipe; 20] = [
            ("world", SURFACE, 0, &[]),
            ("cutout", SURFACE, 0, &["CUTOUT"]),
            ("glaze", SURFACE, 0, &["GLAZE"]),
            ("terrain", SURFACE, 0, &["TERRAIN"]),
            ("instanced", SURFACE, 2, &["INSTANCED"]),
            ("foliage", SURFACE, 2, &["INSTANCED", "CUTOUT"]),
            ("skin", SURFACE, 1, &["SKINNED"]),
            ("shadow", shadow_src, 0, &[]),
            ("shadow instanced", shadow_src, 2, &["INSTANCED"]),
            ("shadow foliage", shadow_src, 2, &["INSTANCED", "CUTOUT"]),
            ("shadow skin", shadow_src, 1, &["SKINNED"]),
            ("sky", include_str!("../shaders/sky.sh"), 0, &[]),
            ("water", include_str!("../shaders/water.sh"), 0, &[]),
            ("fx", fx, 0, &[]),
            ("smoke", fx, 0, &["SMOKE"]),
            ("bright", post, 0, &["BRIGHT"]),
            ("blur", post, 0, &["BLUR"]),
            ("resolve", post, 0, &[]),
            ("ui", ui, 0, &[]),
            ("image", ui, 0, &["IMAGE"]),
        ];
        let mut made = prepare(dialect, lib, &list)?.into_iter();
        let mut next = || made.next().unwrap_or_default();
        let p = Programs {
            world: next(),
            cutout: next(),
            glaze: next(),
            terrain: next(),
            inst: next(),
            inst_cut: next(),
            skin: next(),
            sh_world: next(),
            sh_inst: next(),
            sh_inst_cut: next(),
            sh_skin: next(),
            sky: next(),
            water: next(),
            fx: next(),
            smoke: next(),
            bright: next(),
            blur: next(),
            resolve: next(),
            ui: next(),
            image: next(),
        };
        let textures = tex::generate_all()
            .into_iter()
            .chain([0, 1, 2].map(|k| tex::finish(crate::cargo::boards(k), false)))
            .map(|(d, mips)| ffi::texture(tex::SIZE as u32, tex::SIZE as u32, 4, mips, Some(&d)))
            .collect();
        let v = |x: f32, y: f32| Vertex { pos: [x, y, 0.0], uv: [x * 0.5 + 0.5, 0.5 - y * 0.5], ..Default::default() };
        let quad = (ffi::buffer(0, &[v(-1.0, -1.0), v(1.0, -1.0), v(1.0, 1.0), v(-1.0, 1.0)]), ffi::buffer(1, &[0u16, 1, 2, 0, 2, 3]));
        let idx: Vec<u32> = (0..UI_QUADS as u32).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|k| q * 4 + k)).collect();
        let mut r = Self {
            backend,
            size,
            scale: 1.0,
            held: None,
            draws: 0,
            triangles: 0,
            textures,
            p,
            scene: 0,
            bloom: [0; 2],
            shadow: ffi::target(8, 8, 2),
            map: 8,
            cast: None,
            filter: 3,
            tv: ffi::target(crate::tv::PICTURE[0], crate::tv::PICTURE[1], 0),
            office: 0,
            desk: ffi::target(rig::TARGET[0], rig::TARGET[1], 0),
            quad,
            fx_vb: ffi::buffer_dynamic(0, (FX_QUADS * 4 * 28) as u32),
            quad_ib: ffi::buffer(2, &idx),
            ui_vb: ffi::buffer_dynamic(0, (UI_QUADS * 4 * 28) as u32),
        };
        r.targets();
        if r.scene == 0 || r.shadow == 0 || r.bloom.contains(&0) {
            return Err(ffi::error());
        }
        Ok(r)
    }

    fn targets(&mut self) {
        ffi::target_free(self.scene);
        self.bloom.into_iter().for_each(ffi::target_free);
        let [w, h] = self.size;
        self.scene = ffi::target(w.max(8), h.max(8), 0);
        self.bloom = [0, 1].map(|_| ffi::target((w / 4).max(4), (h / 4).max(4), 0));
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        self.held = None;
        if size != self.size && size[0] > 0 && size[1] > 0 {
            self.size = size;
            ffi::resize(size[0], size[1]);
            self.targets();
        }
    }

    fn call(&mut self, vb: u32, ib: u32, first: u32, count: u32, inst: (u32, u32, u32)) {
        self.draws += 1;
        self.triangles += count / 3 * inst.2.max(1);
        ffi::draw(&DrawArgs { vertices: vb, indices: ib, first, count, base: 0, instances: inst.0, instance_first: inst.1, instance_count: inst.2 });
    }

    fn material(&self, mat: u8) {
        let m = mat as usize;
        ffi::bind(0, self.textures.at(m), self.filter);
        let facade = matches!(m, tex::FACADE | tex::FACADE_OLD | tex::FACADE_WORK | tex::SHOP | tex::GLASS);
        let bump = match m {
            tex::FLAT | tex::GLASS | tex::NOISE => 0.0,
            tex::FABRIC => 0.15,
            tex::STONE | tex::ROCK | tex::COBBLE | tex::ROOF => 1.6,
            _ => 0.8,
        };
        ffi::constants(2, 8, &[[f32::from(facade), f32::from(m == tex::SHOP), 0.0, bump]]);
    }

    fn parts(&mut self, g: &Gpu, inst: (u32, u32, u32), plain: u32, cut: u32) {
        let mut cutting = false;
        for part in &g.parts {
            if is_cutout(part.mat) != cutting {
                cutting = !cutting;
                ffi::use_program(if cutting { cut } else { plain });
                ffi::state(0, 0, cutting.into());
            }
            self.material(part.mat);
            self.call(g.vb, g.ib, part.first, part.count, inst);
        }
        if cutting {
            ffi::use_program(plain);
            ffi::state(0, 0, 0);
        }
    }

    fn place(xf: Xf, eye: V3) {
        ffi::constants(0, 6, &Xf { t: xf.t - eye, ..xf }.rows());
    }

    fn shadow_pass(&mut self, s: &Scene, eye: V3, half: f32, planes: &[[f32; 4]; 5]) -> f32 {
        let z = s.env.sun;
        let x = UP.cross(z).norm();
        let y = z.cross(x);
        let texel = half * 2.0 / self.map as f32;
        let focus = eye - s.cam.z * (half * 0.62);
        let snap = |a: V3| (focus.dot(a) / texel).floor() * texel - eye.dot(a);
        let c = x * snap(x) + y * snap(y) + z * (focus - eye).dot(z);
        let depth = 260.0;
        let m = Mat4::ortho(Xf { x, y, z, t: c }, half, depth);
        let rows = [m.0[0], m.0[1], m.0[2]];
        ffi::constants(0, 9, &rows);
        self.cast = Some((rows, eye, depth));
        ffi::pass(self.shadow, 3, [1.0; 4]);
        let near = |p: V3, r: f32| {
            let d = p - eye - c;
            d.dot(x).abs() < half + r && d.dot(y).abs() < half + r
        };
        // Only what throws its shadow into the picture: `tall` metres stretch along the ground as the sun sinks.
        let stretch = z.xz().len() / z.y.max(0.05);
        let casts = |p: V3, r: f32, tall: f32| {
            let long = (tall * stretch).min(half);
            near(p, r) && sphere_visible(planes, p - eye - z.xz().norm().at(0.0) * (long * 0.5), r + long * 0.5)
        };
        ffi::state(0, 0, 1);
        ffi::use_program(self.p.sh_world);
        for (g, o) in &s.casters {
            if near(*o + g.center, g.radius) {
                Self::place(Xf::at(*o), eye);
                self.call(g.vb, g.ib, 0, g.count, (0, 0, 0));
            }
        }
        for o in s.objects.iter().chain(&s.shades).filter(|o| o.shadow && casts(o.xf.t, o.mesh.radius + 1.0, o.mesh.radius)) {
            Self::place(o.xf, eye);
            self.call(o.mesh.vb, o.mesh.ib, 0, o.mesh.count, (0, 0, 0));
        }
        ffi::use_program(self.p.sh_skin);
        for k in s.skins.iter().filter(|k| (k.xf.t - eye).len2() < 45.0 * 45.0 && casts(k.xf.t, 2.0, 1.9)) {
            Self::place(k.xf, eye);
            ffi::constants(1, 0, &k.bones);
            self.call(k.mesh.vb, k.mesh.ib, 0, k.mesh.count, (0, 0, 0));
        }
        for (t, o, cast) in &s.trees {
            let h = t.span * 0.5;
            if *cast && casts(v3(o.x + h, eye.y, o.z + h), h * 1.5, 9.0) {
                ffi::constants(0, 13, &[(*o - eye).w(0.0)]);
                for part in &t.low.parts {
                    ffi::use_program(if is_cutout(part.mat) { self.p.sh_inst_cut } else { self.p.sh_inst });
                    ffi::bind(0, self.textures.at(part.mat as usize), 0);
                    self.call(t.low.vb, t.low.ib, part.first, part.count, (t.buffer.0, t.first, t.count));
                }
            }
        }
        depth
    }

    /// Draws a frame. Without a scene the last one is shown again, which costs almost nothing.
    pub fn frame(&mut self, s: Option<&Scene>, quality: Quality) {
        let [w, h] = self.size;
        self.filter = [0, 3, 4].at(quality.filter as usize);
        let (map, reach) = SHADOWS.at(quality.shadow as usize);
        if map != self.map {
            ffi::target_free(self.shadow);
            self.shadow = ffi::target(map, map, 2);
            self.map = map;
            self.cast = None;
        }
        if let Some(s) = s {
            self.draws = 0;
            self.triangles = 0;
            let size = [((w as f32 * self.scale) as u32).clamp(8, w), ((h as f32 * self.scale) as u32).clamp(8, h)];
            self.view(s, self.scene, size, if self.shadow > 0 { reach } else { 0.0 });
            self.held = Some((size, [s.env.under * 0.0022, s.env.time], s.fade));
        }
        let Some(([vw, vh], [sway, time], fade)) = self.held else { return };
        let uv = [vw as f32 / w as f32, vh as f32 / h as f32, 1.0 / w as f32, 1.0 / h as f32];
        ffi::constants(2, 0, &[uv]);
        let quad = |r: &mut Self, target: u32, program: u32, texture: u32| {
            ffi::pass(target, 0, [0.0; 4]);
            ffi::state(0, 2, 1);
            ffi::use_program(program);
            ffi::bind(0, ffi::target_texture(texture), 1);
            r.call(r.quad.0, r.quad.1, 0, 6, (0, 0, 0));
        };
        let [ba, bb] = self.bloom;
        let (bw, bh) = (4.0 / w as f32, 4.0 / h as f32);
        if quality.bloom {
            quad(self, ba, self.p.bright, self.scene);
            for (a, b, t) in [(ba, bb, [bw, 0.0]), (bb, ba, [0.0, bh]), (ba, bb, [bw * 2.0, 0.0]), (bb, ba, [0.0, bh * 2.0])] {
                ffi::constants(2, 1, &[[t[0], t[1], 0.0, 0.0]]);
                quad(self, b, self.p.blur, a);
            }
        }
        ffi::constants(2, 2, &[[quality.sharpen, 1.06, sway, time], fade, [if quality.bloom { 0.85 } else { 0.0 }, 1.0 / quality.gamma.max(0.1), f32::from(quality.smooth), 0.0]]);
        ffi::bind(1, ffi::target_texture(ba), 1);
        ffi::pass(0, 0, [0.0; 4]);
        ffi::state(0, 2, 1);
        ffi::use_program(self.p.resolve);
        ffi::bind(0, ffi::target_texture(self.scene), 1);
        ffi::bind(1, ffi::target_texture(ba), 1);
        self.call(self.quad.0, self.quad.1, 0, 6, (0, 0, 0));
    }

    /// Renders the lit scene into a target viewport without post processing.
    pub fn shadows(&self) -> bool {
        self.map > 0
    }
    pub fn view(&mut self, s: &Scene, target: u32, [vw, vh]: [u32; 2], shadow: f32) {
        let eye = s.cam.t;
        let e = &s.env;
        let aspect = vw as f32 / vh as f32;
        let vp = Mat4::camera(s.cam, s.fov, aspect, 0.12, 16000.0);
        let planes = vp.planes();
        ffi::constants(0, 12, &[[e.time, e.wind, 0.0, 0.0]]);
        for i in 0..8 {
            ffi::bind(i, 0, 0);
        }
        let mut span = 1.0;
        let side = |p: &[f32; 4], c: V3| p[0] * c.x + p[1] * c.y + p[2] * c.z + p[3];
        // Nothing of the street shows with every curtain closed, or with his back to the windows.
        let shut = s.opening.is_some_and(|q| (q[1] - q[0]).len2() < 1e-4 || planes.iter().any(|p| q.iter().all(|c| side(p, *c - eye) < 0.0)));
        if shadow > 0.0 && e.indoor < 0.5 && e.sun_col.y > 0.08 && !shut {
            // Through a window every other shadow map is enough.
            let kept = self.cast.take().filter(|_| s.opening.is_some() && target == self.scene);
            if let Some((rows, at, depth)) = kept {
                let by = eye - at;
                ffi::constants(0, 9, &rows.map(|r| [r[0], r[1], r[2], r[3] + r[0] * by.x + r[1] * by.y + r[2] * by.z]));
                span = depth;
            } else {
                span = self.shadow_pass(s, eye, shadow, &planes);
                self.cast = self.cast.filter(|_| target == self.scene);
            }
        } else {
            ffi::constants(0, 9, &[[0.0, 0.0, 0.0, 9.0], [0.0; 4], [0.0; 4]]);
        }
        ffi::pass(target, 3, e.horizon.w(0.0));
        let depth = |range: [f32; 2]| ffi::viewport(vw as i32, vh as i32, range);
        depth([0.0, 1.0]);
        ffi::constants(0, 0, &vp.0);
        ffi::constants(0, 5, &[eye.w(1.0)]);
        let ty = (s.fov * 0.5).tan();
        ffi::constants(0, 15, &[(s.cam.x * (ty * aspect)).w(0.0), (s.cam.y * ty).w(0.0), (-s.cam.z).w(0.0)]);
        ffi::constants(0, 18, &[e.horizon.w(0.0), e.zenith.w(0.0), e.sun.w(0.0), e.glow.w(0.0)]);
        let mut pc = [[0.0f32; 4]; 36];
        for (i, v) in [
            e.sun.w(0.0),
            e.sun_col.w(0.0),
            e.zenith.w(0.0),
            e.bounce.w(0.0),
            e.horizon.w(e.fog),
            e.glow.w(0.0),
            eye.w(e.time),
            [e.wet, e.night, e.indoor, 1.0 + e.night * 0.35],
            [0.0; 4],
            [0.0; 4],
            e.ambient.w(0.0),
            [e.cloud, e.under, e.asleep, 0.0],
        ]
        .into_iter()
        .enumerate()
        {
            put(&mut pc, i, v);
        }
        for i in 0..8 {
            put(&mut pc, 12 + i * 2, [0.0, 0.0, 0.0, 1.0]);
        }
        for (i, l) in s.lamps.iter().take(8).enumerate() {
            put(&mut pc, 12 + i * 2, (l.pos - eye).w(1.0 / (l.range * l.range).max(0.01)));
            put(&mut pc, 13 + i * 2, l.color.w(l.spot.map_or(2.0, |c| c.1)));
            put(&mut pc, 28 + i, l.spot.map_or(UP, |c| c.0).w(0.0));
        }
        put(&mut pc, 9, [1.0 / self.map as f32, 0.05 / span, s.lamps.len().min(8) as f32, 0.0]);
        ffi::constants(2, 0, &pc);
        let seen = |p: V3, r: f32| sphere_visible(&planes, p - eye, r);
        ffi::bind(5, self.textures.at(tex::NOISE), 0);
        ffi::bind(6, ffi::target_texture(self.shadow), 2);
        // Rooms own the near half of the depth range, so walls reject the street behind them.
        let inside = !s.indoor.is_empty();
        if inside {
            depth([0.0, 0.5]);
            Self::roomlight(s, eye);
            ffi::state(0, 0, 0);
            self.objects(&s.indoor, &seen, eye);
            self.skins(&s.skins, &seen, eye);
            depth([0.5, 1.0]);
            ffi::constants(2, 0, &pc);
        }

        let sides: Vec<V3> = s.opening.map_or_else(Vec::new, |q| {
            let mid = (q[0] + q[2]) * 0.5 - eye;
            [(q[0], q[1]), (q[1], q[2]), (q[2], q[3]), (q[3], q[0])]
                .into_iter()
                .map(|(a, b)| {
                    let n = (a - eye).cross(b - eye).norm();
                    if n.dot(mid) < 0.0 { -n } else { n }
                })
                .collect()
        });
        let all = seen;
        let seen = |p: V3, r: f32| all(p, r) && ((p - eye).len2() < 400.0 || !shut && sides.iter().all(|n| (p - eye).dot(*n) > -r));
        ffi::state(0, 0, 0);
        ffi::use_program(self.p.world);
        self.objects(&s.objects, &seen, eye);
        if !inside {
            self.skins(&s.skins, &seen, eye);
        }
        ffi::use_program(self.p.world);
        let mut near: Vec<_> = s.statics.iter().filter(|(g, o)| !shut && seen(*o + g.center, g.radius)).map(|(g, o)| ((*o + g.center - eye).len() - g.radius * 0.7, g, *o)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, g, o) in near {
            Self::place(Xf::at(o), eye);
            self.parts(g, (0, 0, 0), self.p.world, self.p.cutout);
        }
        ffi::use_program(self.p.inst);
        for (t, o, _) in &s.trees {
            let h = t.span * 0.5;
            if seen(v3(o.x + h, eye.y, o.z + h), h * 1.45) {
                ffi::constants(0, 13, &[(*o - eye).w(0.0)]);
                self.parts(&t.mesh, (t.buffer.0, t.first, t.count), self.p.inst, self.p.inst_cut);
            }
        }
        ffi::use_program(self.p.terrain);
        ffi::state(0, 0, 0);
        for (slot, m) in [tex::GRASS, tex::ROCK, tex::SAND, tex::FIELD].into_iter().enumerate() {
            ffi::bind(slot as u32, self.textures.at(m), self.filter);
        }
        ffi::constants(2, 8, &[[0.0, 0.0, 0.0, 1.0]]);
        for (g, o) in &s.terrain {
            if !shut && seen(*o + g.center, g.radius) {
                Self::place(Xf::at(*o), eye);
                self.call(g.vb, g.ib, 0, g.count, (0, 0, 0));
            }
        }
        ffi::state(0, 1, 1);
        ffi::use_program(self.p.sky);
        if !shut {
            self.call(self.quad.0, self.quad.1, 0, 6, (0, 0, 0));
        }
        ffi::state(1, 0, u32::from(e.under < 0.5));
        ffi::use_program(self.p.water);
        for (g, o) in &s.water {
            if !shut && seen(*o + g.center, g.radius) {
                Self::place(Xf::at(*o), eye);
                self.call(g.vb, g.ib, 0, g.count, (0, 0, 0));
            }
        }
        if !s.glass.is_empty() {
            self.material(tex::FLAT as u8);
            ffi::bind(5, self.textures.at(tex::NOISE), 0);
            ffi::state(1, 1, 1);
            ffi::use_program(self.p.glaze);
            for o in &s.glass {
                if seen(o.xf.point(o.mesh.center), o.mesh.radius) {
                    Self::place(o.xf, eye);
                    self.call(o.mesh.vb, o.mesh.ib, 0, o.mesh.count, (0, 0, 0));
                }
            }
        }
        if inside {
            depth([0.0, 0.5]);
            Self::roomlight(s, eye);
            ffi::bind(0, self.textures.at(tex::FLAT), 1);
            ffi::state(1, 1, 0);
            ffi::use_program(self.p.glaze);
            for o in &s.sheer {
                if all(o.xf.point(o.mesh.center), o.mesh.radius) {
                    Self::place(o.xf, eye);
                    ffi::constants(2, 8, &[[0.0, 0.3, o.emissive, 0.0]]);
                    self.call(o.mesh.vb, o.mesh.ib, 0, o.mesh.count, (0, 0, 0));
                }
            }
            ffi::constants(2, 0, &pc);
        }
        self.puffs(s, eye);
    }
    /// Light indoors: a dim room, and what its windows let in.
    fn roomlight(s: &Scene, eye: V3) {
        let e = &s.env;
        ffi::constants(2, 7, &[[0.0, e.night, 1.0, 0.74]]);
        ffi::constants(2, 3, &[(e.bounce * 0.4 + v3(0.05, 0.047, 0.042)).w(0.0)]);
        ffi::constants(2, 10, &[(e.ambient * 0.42 + v3(0.05, 0.047, 0.042)).w(0.0)]);
        let mut d = [[0.0f32; 4]; 14];
        put(&mut d, 3, [0.0, 0.0, 1.0, 1.0]);
        if let Some(l) = &s.daylight {
            let at = eye - l.frame.t;
            put(&mut d, 0, l.frame.x.w(l.frame.x.dot(at)));
            put(&mut d, 1, l.frame.z.w(l.frame.z.dot(at) - l.front));
            put(&mut d, 2, (e.ambient * 1.9).w(at.y));
            put(&mut d, 3, l.frame.inv_dir(e.sun).w(lerp(0.72, 1.0, e.night)));
            for (i, p) in l.panes.iter().take(5).enumerate() {
                put(&mut d, 4 + i * 2, p.gap);
                put(&mut d, 5 + i * 2, [p.room[0], p.room[1], (p.room[2] - l.front).max(-90.0), (p.sun * 50.0).floor() * 64.0 + (p.sky * 63.0).floor() + p.open.clamp(0.0, 1.0) * 0.98]);
            }
        }
        ffi::constants(2, 36, &d);
    }

    fn objects(&mut self, list: &[Object], seen: &impl Fn(V3, f32) -> bool, eye: V3) {
        ffi::use_program(self.p.world);
        for o in list {
            if !seen(o.xf.point(o.mesh.center), o.mesh.radius) {
                continue;
            }
            Self::place(o.xf, eye);
            ffi::constants(0, 14, &[o.tint]);
            if o.emissive > 0.0 {
                let (texture, glow) = match o.emissive {
                    e if e >= crate::typist::SHOWS => (ffi::target_texture(self.office), 0.26),
                    e if e >= rig::SHOWS_LIGHT => (ffi::target_texture(self.desk), 2.6),
                    e if e >= rig::SHOWS_SCREEN => (ffi::target_texture(self.desk), 0.42),
                    e if e > 5.0 => (ffi::target_texture(self.tv), 0.4),
                    e => (self.textures.at(tex::FLAT), e),
                };
                ffi::bind(0, texture, 1);
                ffi::constants(2, 8, &[[0.0, 0.0, glow, 0.0]]);
                self.call(o.mesh.vb, o.mesh.ib, 0, o.mesh.count, (0, 0, 0));
            } else {
                self.parts(&o.mesh, (0, 0, 0), self.p.world, self.p.cutout);
            }
        }
    }

    fn skins(&mut self, list: &[Skin], seen: &impl Fn(V3, f32) -> bool, eye: V3) {
        ffi::use_program(self.p.skin);
        ffi::bind(0, self.textures.at(tex::FABRIC), self.filter);
        ffi::constants(2, 8, &[[0.0, 0.0, 0.0, 0.06]]);
        for k in list {
            if seen(k.xf.t + UP, 1.6) {
                Self::place(k.xf, eye);
                ffi::constants(1, 0, &k.bones);
                ffi::constants(1, people::BONES as u32 * 3, &k.palette);
                self.call(k.mesh.vb, k.mesh.ib, 0, k.mesh.count, (0, 0, 0));
            }
        }
    }

    fn puffs(&mut self, s: &Scene, eye: V3) {
        let mut sorted: Vec<&Puff> = s.puffs.iter().take(FX_QUADS).collect();
        sorted.sort_by(|a, b| a.add.cmp(&b.add).then((b.pos - eye).len2().total_cmp(&(a.pos - eye).len2())));
        let mut verts = Vec::with_capacity(sorted.len() * 4);
        for p in &sorted {
            let c = p.pos - eye;
            let (r, u) = if p.stretch.len2() > 1e-6 { ((c.cross(p.stretch)).norm() * p.size, p.stretch * 0.5) } else { (s.cam.x * p.size, s.cam.y * p.size) };
            let col = p.color.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                verts.push(Vertex { pos: (c + r * a + u * b).arr(), nrm: pack_n(if p.soft { v3(1.0, 0.0, 0.0) } else { v3(-1.0, 0.0, 0.0) }, 1.0), uv: [a * 0.5 + 0.5, b * 0.5 + 0.5], col });
            }
        }
        if verts.is_empty() {
            return;
        }
        ffi::buffer_update(self.fx_vb, 0, &verts);
        let smoke = sorted.iter().filter(|p| !p.add).count() as u32;
        let total = sorted.len() as u32;
        if smoke > 0 {
            ffi::state(1, 1, 1);
            ffi::use_program(self.p.smoke);
            self.call(self.fx_vb, self.quad_ib, 0, smoke * 6, (0, 0, 0));
        }
        if total > smoke {
            ffi::state(1, 1, 1);
            ffi::use_program(self.p.fx);
            self.call(self.fx_vb, self.quad_ib, smoke * 6, (total - smoke) * 6, (0, 0, 0));
        }
    }

    pub fn ui(&mut self, target: u32, size: [f32; 2], batches: &UiBatch, atlas: u32) {
        let n = batches.verts.len().min(UI_QUADS * 4);
        let Some(verts) = batches.verts.get(..n) else { return };
        if n == 0 {
            return;
        }
        ffi::pass(target, 0, [0.0; 4]);
        ffi::buffer_update(self.ui_vb, 0, verts);
        ffi::constants(0, 0, &[[2.0 / size[0], 2.0 / size[1], 0.0, 0.0]]);
        ffi::state(1, 2, 1);
        for (i, r) in batches.runs.iter().enumerate() {
            let end = batches.runs.get(i + 1).map_or(n, |x| x.start).min(n);
            if end <= r.start {
                continue;
            }
            ffi::use_program(if r.image == 0 { self.p.ui } else { self.p.image });
            ffi::bind(0, if r.image == 0 { atlas } else { r.image }, 1);
            let [x, y, w, h] = r.clip;
            ffi::scissor(x, y, w, h);
            self.call(self.ui_vb, self.quad_ib, (r.start / 4 * 6) as u32, ((end - r.start) / 4 * 6) as u32, (0, 0, 0));
        }
        ffi::scissor(0, 0, 0, 0);
    }
}

#[derive(Clone, Copy)]
pub struct Quality {
    pub shadow: u8,
    pub filter: u8,
    pub smooth: bool,
    pub bloom: bool,
    pub gamma: f32,
    pub sharpen: f32,
}
#[derive(Clone, Copy, PartialEq)]
pub struct Run {
    pub start: usize,
    pub image: u32,
    pub clip: [i32; 4],
}
#[derive(Default)]
pub struct UiBatch {
    pub verts: Vec<Vertex>,
    pub runs: Vec<Run>,
}

pub fn instances(list: &[Instance]) -> Rc<Buffer> {
    Rc::new(Buffer(ffi::buffer(0, list)))
}
