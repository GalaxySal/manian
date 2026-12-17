use crate::core::geom::Frustum;
use crate::core::math::{Mat4, Quat, Vec3, smoothstep, vec3};
use crate::ffi;
use crate::gfx::{Bone, Draw, FrameConstants, Gfx, Instance, Light, MaterialId, MeshId, Pass};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub pos: Vec3,
    pub rot: Quat,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
    pub aspect: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Camera { pos: Vec3::ZERO, rot: Quat::IDENTITY, fov_y: 1.0, near: 0.2, far: 3500.0, aspect: 16.0 / 9.0 }
    }
}

impl Camera {
    pub fn forward(&self) -> Vec3 {
        self.rot.forward()
    }
    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.pos, self.pos + self.rot.forward(), self.rot.up())
    }
    pub fn proj(&self) -> Mat4 {
        Mat4::perspective_rh_zo(self.fov_y, self.aspect, self.near, self.far)
    }
    pub fn view_proj(&self) -> Mat4 {
        self.proj() * self.view()
    }
    pub fn frustum(&self) -> Frustum {
        Frustum::from_view_proj(&self.view_proj())
    }
    pub fn look_at(&mut self, target: Vec3) {
        self.rot = Quat::look_rotation(target - self.pos, Vec3::Y);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FrameEnv {
    pub time: f32,
    pub sun_dir: Vec3,
    pub sun_color: Vec3,
    pub sun_intensity: f32,
    pub sky_zenith: Vec3,
    pub sky_horizon: Vec3,
    pub ambient_ground: Vec3,
    pub fog_color: Vec3,
    pub fog_density: f32,
    pub fog_height_falloff: f32,
    pub fog_start: f32,
    pub exposure: f32,
    pub rain: f32,
    pub wetness: f32,
    pub cloud_cover: f32,
    pub wind: f32,
    pub night: f32,
}

impl Default for FrameEnv {
    fn default() -> Self {
        FrameEnv {
            time: 0.0,
            sun_dir: vec3(0.4, 0.8, 0.3).normalize_or(Vec3::Y),
            sun_color: vec3(1.0, 0.95, 0.85),
            sun_intensity: 3.0,
            sky_zenith: vec3(0.22, 0.42, 0.78),
            sky_horizon: vec3(0.70, 0.80, 0.90),
            ambient_ground: vec3(0.25, 0.23, 0.20),
            fog_color: vec3(0.68, 0.76, 0.85),
            fog_density: 0.00025,
            fog_height_falloff: 0.004,
            fog_start: 60.0,
            exposure: 1.0,
            rain: 0.0,
            wetness: 0.0,
            cloud_cover: 0.3,
            wind: 0.3,
            night: 0.0,
        }
    }
}

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

impl FrameEnv {
    pub fn at_hour(hour: f32, time: f32) -> FrameEnv {
        let ang = (hour.rem_euclid(24.0) / 24.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let sun = vec3(ang.cos() * 0.62, ang.sin(), 0.42).normalize_or(Vec3::Y);
        let day = smoothstep(-0.10, 0.22, sun.y);
        let dusk = (1.0 - (sun.y.abs() / 0.28).min(1.0)) * smoothstep(-0.25, 0.0, sun.y);
        let night = 1.0 - day;

        let zenith_day = vec3(0.20, 0.40, 0.76);
        let horizon_day = vec3(0.66, 0.77, 0.88);
        let zenith_night = vec3(0.010, 0.016, 0.035);
        let horizon_night = vec3(0.030, 0.040, 0.065);
        let horizon_dusk = vec3(0.95, 0.52, 0.28);
        let zenith_dusk = vec3(0.24, 0.22, 0.40);

        let mut zenith = mix3(zenith_night, zenith_day, day);
        let mut horizon = mix3(horizon_night, horizon_day, day);
        zenith = mix3(zenith, zenith_dusk, dusk * 0.7);
        horizon = mix3(horizon, horizon_dusk, dusk);

        let sun_warm = vec3(1.0, 0.56, 0.30);
        let sun_white = vec3(1.0, 0.95, 0.87);
        let low = 1.0 - smoothstep(0.05, 0.45, sun.y);
        let moon = vec3(-sun.x, (-sun.y).max(0.25), -sun.z).normalize_or(Vec3::Y);
        let (dir, color, intensity) =
            if sun.y > -0.05 { (sun, mix3(sun_white, sun_warm, low), 3.2 * day) } else { (moon, vec3(0.55, 0.65, 0.90), 0.18) };

        FrameEnv {
            time,
            sun_dir: dir,
            sun_color: color,
            sun_intensity: intensity,
            sky_zenith: zenith,
            sky_horizon: horizon,
            ambient_ground: mix3(vec3(0.020, 0.022, 0.030), vec3(0.25, 0.23, 0.20), day),
            fog_color: mix3(horizon * 0.9, horizon_dusk * 0.8, dusk * 0.5),
            night,
            exposure: 1.0 + night * 1.6,
            ..FrameEnv::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub tint: [u8; 4],
    pub params: [u8; 4],
    pub shadow: bool,
}

impl Style {
    pub const DEFAULT: Style = Style { tint: [255; 4], params: [0; 4], shadow: true };
    pub fn tint(tint: [u8; 4]) -> Style {
        Style { tint, ..Style::DEFAULT }
    }
    pub fn params(mut self, params: [u8; 4]) -> Style {
        self.params = params;
        self
    }
    pub fn shadow(mut self, on: bool) -> Style {
        self.shadow = on;
        self
    }
}

impl Default for Style {
    fn default() -> Self {
        Style::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Opaque,
    Transparent,
}

#[derive(Clone, Copy)]
struct Item {
    key: u64,
    mesh: MeshId,
    material: MaterialId,
    caster: bool,
    inst: Instance,
}

#[derive(Clone, Copy)]
struct SkinnedItem {
    mesh: MeshId,
    material: MaterialId,
    caster: bool,
    bone_first: u32,
    bone_count: u32,
}

#[derive(Default)]
pub struct RenderList {
    opaque: Vec<Item>,
    transparent: Vec<Item>,
    skinned: Vec<SkinnedItem>,
    bones: Vec<Bone>,
    lights: Vec<(f32, Light)>,
    ui: Vec<Draw>,
    instances: Vec<Instance>,
    draws_opaque: Vec<Draw>,
    draws_shadow: Vec<Draw>,
    draws_transparent: Vec<Draw>,
    draws_skinned: Vec<Draw>,
    draws_skinned_shadow: Vec<Draw>,
    camera_pos: Vec3,
}

pub fn instance_from(m: &Mat4, tint: [u8; 4], params: [u8; 4]) -> Instance {
    Instance { rows: m.to_rows3x4(), tint, params }
}

pub fn bone_from(m: &Mat4) -> Bone {
    Bone { rows: m.to_rows3x4() }
}

fn sort_key(material: MaterialId, mesh: MeshId) -> u64 {
    (u64::from(material.0) << 32) | u64::from(mesh.0)
}

impl RenderList {
    pub fn new() -> RenderList {
        RenderList::default()
    }

    pub fn begin(&mut self, camera: &Camera) {
        self.opaque.clear();
        self.transparent.clear();
        self.skinned.clear();
        self.bones.clear();
        self.lights.clear();
        self.ui.clear();
        self.camera_pos = camera.pos;
    }

    pub fn push(&mut self, mesh: MeshId, material: MaterialId, layer: Layer, world: &Mat4, style: Style) {
        if !mesh.is_valid() || !material.is_valid() {
            return;
        }
        let cast_shadow = style.shadow;
        let inst = instance_from(world, style.tint, style.params);
        match layer {
            Layer::Opaque => self.opaque.push(Item { key: sort_key(material, mesh), mesh, material, caster: cast_shadow, inst }),
            Layer::Transparent => {
                let p = vec3(world.c[3][0], world.c[3][1], world.c[3][2]);
                let d = p.distance_sq(self.camera_pos);
                let key = u64::MAX - u64::from(d.to_bits());
                self.transparent.push(Item { key, mesh, material, caster: false, inst });
            }
        }
    }

    pub fn push_skinned(&mut self, mesh: MeshId, material: MaterialId, bones: &[Mat4], cast_shadow: bool) {
        if !mesh.is_valid() || !material.is_valid() || bones.is_empty() {
            return;
        }
        let first = self.bones.len() as u32;
        let count = bones.len().min(ffi::MAX_BONES_PER_DRAW);
        self.bones.extend(bones.iter().take(count).map(bone_from));
        self.skinned.push(SkinnedItem { mesh, material, caster: cast_shadow, bone_first: first, bone_count: count as u32 });
    }

    pub fn push_light(&mut self, pos: Vec3, radius: f32, color: Vec3) {
        let d = pos.distance(self.camera_pos) - radius;
        let l = Light { pos_radius: [pos.x, pos.y, pos.z, radius], color: [color.x, color.y, color.z, 1.0] };
        self.lights.push((d.max(0.0) / radius.max(0.01), l));
    }

    pub fn push_ui(&mut self, draw: Draw) {
        self.ui.push(draw);
    }

    pub fn item_count(&self) -> usize {
        self.opaque.len() + self.transparent.len() + self.skinned.len()
    }

    fn batch(items: &mut [Item], instances: &mut Vec<Instance>, out: &mut Vec<Draw>, shadow_out: Option<&mut Vec<Draw>>, sort: bool) {
        if sort {
            items.sort_unstable_by_key(|i| (i.key, !i.caster));
        }
        let mut shadow = shadow_out;
        let mut idx = 0usize;
        while let Some(first) = items.get(idx) {
            let (mesh, material, caster) = (first.mesh, first.material, first.caster);
            let start = instances.len() as u32;
            let mut n = 0u32;
            while let Some(it) = items.get(idx) {
                if it.mesh != mesh || it.material != material || it.caster != caster || (!sort && n > 0) {
                    break;
                }
                instances.push(it.inst);
                n += 1;
                idx += 1;
            }
            let d = Draw {
                mesh: mesh.0,
                material: material.0,
                first_index: 0,
                index_count: 0,
                instance_first: start,
                instance_count: n,
                bone_first: 0,
                bone_count: 0,
            };
            out.push(d);
            if caster && let Some(s) = shadow.as_deref_mut() {
                s.push(d);
            }
        }
    }

    pub fn submit(&mut self, gfx: &mut Gfx, camera: &Camera, env: &FrameEnv, screen: (u32, u32), shadows: bool) -> bool {
        self.instances.clear();
        self.draws_opaque.clear();
        self.draws_shadow.clear();
        self.draws_transparent.clear();
        self.draws_skinned.clear();
        self.draws_skinned_shadow.clear();

        Self::batch(&mut self.opaque, &mut self.instances, &mut self.draws_opaque, Some(&mut self.draws_shadow), true);
        self.transparent.sort_unstable_by_key(|i| i.key);
        Self::batch(&mut self.transparent, &mut self.instances, &mut self.draws_transparent, None, false);
        for s in &self.skinned {
            let d = Draw {
                mesh: s.mesh.0,
                material: s.material.0,
                first_index: 0,
                index_count: 0,
                instance_first: 0,
                instance_count: 1,
                bone_first: s.bone_first,
                bone_count: s.bone_count,
            };
            self.draws_skinned.push(d);
            if s.caster {
                self.draws_skinned_shadow.push(d);
            }
        }

        let fc = self.frame_constants(camera, env, screen, shadows);
        let mut ok = gfx.begin_frame(&fc);
        ok &= gfx.set_instances(&self.instances);
        ok &= gfx.set_bones(&self.bones);
        if shadows {
            for pass in [Pass::Shadow0, Pass::Shadow1] {
                ok &= gfx.begin_pass(pass);
                ok &= gfx.draw(&self.draws_shadow);
                ok &= gfx.draw(&self.draws_skinned_shadow);
            }
        }
        ok &= gfx.begin_pass(Pass::Opaque);
        ok &= gfx.draw(&self.draws_opaque);
        ok &= gfx.draw(&self.draws_skinned);
        ok &= gfx.begin_pass(Pass::Transparent);
        ok &= gfx.draw(&self.draws_transparent);
        ok &= gfx.begin_pass(Pass::Ui);
        ok &= gfx.draw(&self.ui);
        ok
    }

    fn cascade(camera: &Camera, sun: Vec3, near: f32, far: f32, res: f32) -> Mat4 {
        let fwd = camera.forward();
        let tan = (camera.fov_y * 0.5).tan();
        let far_h = far * tan;
        let far_w = far_h * camera.aspect;
        let mid = (near + far) * 0.5;
        let center = camera.pos + fwd * mid;
        let corner = camera.pos + fwd * far + camera.rot.right() * far_w + camera.rot.up() * far_h;
        let radius = corner.distance(center).max(1.0).ceil();
        let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let eye = center + sun * (radius + 400.0);
        let view = Mat4::look_at_rh(eye, center, up);
        let texel = (2.0 * radius) / res.max(1.0);
        let origin = view.transform_point(center);
        let sx = (origin.x / texel).round() * texel - origin.x;
        let sy = (origin.y / texel).round() * texel - origin.y;
        let proj = Mat4::orthographic_rh_zo(-radius + sx, radius + sx, -radius + sy, radius + sy, 1.0, 2.0 * radius + 800.0);
        proj * view
    }

    fn frame_constants(&mut self, camera: &Camera, env: &FrameEnv, screen: (u32, u32), shadows: bool) -> FrameConstants {
        let view = camera.view();
        let proj = camera.proj();
        let vp = proj * view;
        let sun = env.sun_dir.normalize_or(Vec3::Y);
        let mut fc = FrameConstants {
            view: view.to_cols_array(),
            proj: proj.to_cols_array(),
            view_proj: vp.to_cols_array(),
            inv_view_proj: vp.inverse().to_cols_array(),
            ..FrameConstants::default()
        };
        let splits = [camera.near, 28.0, 160.0];
        if shadows {
            fc.shadow_view_proj = [
                Self::cascade(camera, sun, splits[0], splits[1], 2048.0).to_cols_array(),
                Self::cascade(camera, sun, splits[1], splits[2], 2048.0).to_cols_array(),
            ];
        }
        fc.camera_pos = [camera.pos.x, camera.pos.y, camera.pos.z, env.time];
        fc.sun_dir = [sun.x, sun.y, sun.z, env.sun_intensity];
        fc.sun_color = [env.sun_color.x, env.sun_color.y, env.sun_color.z, env.exposure];
        fc.sky_zenith = [env.sky_zenith.x, env.sky_zenith.y, env.sky_zenith.z, env.cloud_cover];
        fc.sky_horizon = [env.sky_horizon.x, env.sky_horizon.y, env.sky_horizon.z, env.night];
        fc.ambient_ground = [env.ambient_ground.x, env.ambient_ground.y, env.ambient_ground.z, 0.0];
        fc.fog = [env.fog_color.x, env.fog_color.y, env.fog_color.z, env.fog_density];
        fc.fog_params = [env.fog_height_falloff, env.fog_start, camera.near, camera.far];
        fc.weather = [env.rain, env.wetness, env.cloud_cover, env.wind];
        fc.shadow_params = [splits[1], splits[2], if shadows { 1.0 } else { 0.0 }, 0.0];
        let (w, h) = (screen.0.max(1) as f32, screen.1.max(1) as f32);
        fc.screen = [w, h, 1.0 / w, 1.0 / h];
        fc.misc = [camera.fov_y, camera.aspect, 0.0, 0.0];

        self.lights.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let n = self.lights.len().min(ffi::MAX_LIGHTS);
        for (dst, (_, l)) in fc.lights.iter_mut().zip(self.lights.iter().take(n)) {
            *dst = *l;
        }
        fc.light_count = n as u32;
        fc
    }
}
