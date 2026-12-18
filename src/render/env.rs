use crate::math::{Vec3, smoothstep, vec3};

/// Weather and time inputs. All amounts are 0..1; `wind_dir` is radians about +Y from +X.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Environment {
    pub time_of_day_hours: f32,
    pub overcast: f32,
    pub rain: f32,
    pub fog: f32,
    pub wind: f32,
    pub wind_dir: f32,
}

impl Default for Environment {
    fn default() -> Self {
        Environment { time_of_day_hours: 18.5, overcast: 0.1, rain: 0.0, fog: 0.0, wind: 0.3, wind_dir: 0.6 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub lift: Vec3,
    pub gain: Vec3,
    pub saturation: f32,
    pub contrast: f32,
    pub vignette: f32,
}

/// Everything the shaders need from an `Environment`. Colours are linear HDR.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    /// Direction toward the dominant light (sun by day, moon by night).
    pub light_dir: Vec3,
    pub light_color: Vec3,
    pub sun_dir: Vec3,
    pub sun_elevation_deg: f32,
    pub moon_dir: Vec3,
    pub zenith: Vec3,
    pub horizon: Vec3,
    pub ambient_sky: Vec3,
    pub ambient_ground: Vec3,
    pub fog_color: Vec3,
    pub fog_sun: Vec3,
    pub fog_density: f32,
    pub fog_falloff: f32,
    pub fog_base: f32,
    pub exposure: f32,
    pub night: f32,
    pub street_lights: f32,
    pub window_lights: f32,
    pub wet: f32,
    pub overcast: f32,
    pub cloud_cover: f32,
    pub stars: f32,
    pub shadow_strength: f32,
    pub sun_disk_cos: f32,
    pub wind: Vec3,
    pub grade: Grade,
}

const LATITUDE_DEG: f32 = 39.5;
const DECLINATION_DEG: f32 = 16.0;

fn keys(k: &[(f32, Vec3)], x: f32) -> Vec3 {
    let mut prev: Option<(f32, Vec3)> = None;
    for &(kx, kv) in k {
        if x <= kx {
            return match prev {
                Some((px, pv)) => pv.lerp(kv, smoothstep(px, kx, x)),
                None => kv,
            };
        }
        prev = Some((kx, kv));
    }
    prev.map_or(Vec3::ZERO, |p| p.1)
}

fn sun_direction(hours: f32) -> Vec3 {
    let lat = LATITUDE_DEG.to_radians();
    let dec = DECLINATION_DEG.to_radians();
    let h = (hours - 12.6) * 15f32.to_radians();
    let up = lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos();
    let east = -dec.cos() * h.sin();
    let north = lat.cos() * dec.sin() - lat.sin() * dec.cos() * h.cos();
    vec3(east, up, -north).normalize_or(Vec3::Y)
}

impl Environment {
    pub fn lighting(&self) -> Lighting {
        let oc = self.overcast.clamp(0.0, 1.0);
        let rain = self.rain.clamp(0.0, 1.0);
        let gloom = oc.max(rain * 0.9);
        let sun = sun_direction(self.time_of_day_hours.rem_euclid(24.0));
        let e = sun.y.clamp(-1.0, 1.0).asin().to_degrees();
        let moon = sun_direction((self.time_of_day_hours + 11.2).rem_euclid(24.0));

        let em = e.max(-1.5);
        let air = 1.0 / ((em.to_radians()).sin().max(0.0) + 0.50572 * (em + 6.07995).max(0.1).powf(-1.6364));
        let beta = vec3(0.055, 0.115, 0.28);
        let trans = vec3((-beta.x * air).exp(), (-beta.y * air).exp(), (-beta.z * air).exp() * 1.1);
        let sun_fade = smoothstep(-2.0, 2.5, e);
        let sun_col = trans * (3.4 * sun_fade * (1.0 - gloom * 0.85));
        let moon_fade = smoothstep(-3.0, -9.0, e) * smoothstep(-0.1, 0.15, moon.y);
        let moon_col = vec3(0.11, 0.14, 0.22) * (0.55 * moon_fade * (1.0 - gloom * 0.7));
        let use_sun = e > -3.0;
        let (light_dir, light_color) = if use_sun { (sun, sun_col) } else { (moon, moon_col) };

        let zenith = keys(
            &[
                (-16.0, vec3(0.004, 0.006, 0.014)),
                (-6.0, vec3(0.03, 0.045, 0.11)),
                (0.0, vec3(0.12, 0.15, 0.32)),
                (8.0, vec3(0.16, 0.22, 0.48)),
                (25.0, vec3(0.15, 0.3, 0.72)),
            ],
            e,
        );
        let horizon = keys(
            &[
                (-16.0, vec3(0.012, 0.016, 0.03)),
                (-6.0, vec3(0.1, 0.08, 0.12)),
                (-1.0, vec3(0.6, 0.3, 0.22)),
                (4.0, vec3(1.3, 0.62, 0.3)),
                (12.0, vec3(1.15, 0.74, 0.46)),
                (22.0, vec3(0.85, 0.84, 0.8)),
                (35.0, vec3(0.66, 0.8, 0.98)),
            ],
            e,
        );
        let grey = |c: Vec3, k: f32| {
            let l = c.x * 0.3 + c.y * 0.55 + c.z * 0.15;
            c.lerp(Vec3::splat(l * 0.8), k)
        };
        let zenith = grey(zenith, gloom * 0.85);
        let horizon = grey(horizon, gloom * 0.75);
        let sun_up = sun.y.max(0.0);
        let ambient_sky = (zenith * 0.65 + horizon * 0.35) * (1.0 + gloom * 0.3);
        let ambient_ground = horizon * 0.18 + sun_col * (0.06 * sun_up) + vec3(0.004, 0.004, 0.006);
        let golden = smoothstep(-2.0, 3.0, e) * smoothstep(18.0, 6.0, e);
        let fog_color = grey(horizon * 0.92, gloom * 0.4);
        let fog_sun = fog_color.lerp(sun_col * 0.55 + horizon * 0.5, (0.35 + golden * 0.65) * sun_fade * (1.0 - gloom));
        let fog_density = 1.0 / 11000.0 + golden / 9000.0 + self.fog.clamp(0.0, 1.0) / 220.0 + rain / 2500.0 + oc / 9000.0;
        let night = smoothstep(2.0, -8.0, e);
        let exposure = 1.0 + night * 1.2 + golden * 0.15 + gloom * 0.25;
        let street_lights = smoothstep(5.0, -1.0, e).max(smoothstep(0.7, 0.9, gloom) * smoothstep(12.0, 4.0, e));
        let window_lights = smoothstep(8.0, -4.0, e);
        let day = 1.0 - night;
        let grade = Grade {
            lift: vec3(0.012, 0.0, 0.03) * golden + vec3(0.0, 0.008, 0.025) * night,
            gain: Vec3::ONE.lerp(vec3(1.06, 0.98, 0.88), golden).lerp(vec3(0.9, 0.96, 1.1), night).lerp(vec3(0.96, 0.98, 1.02), gloom * day),
            saturation: 1.0 + golden * 0.12 - night * 0.2 - gloom * 0.2,
            contrast: 1.04 + golden * 0.04 - gloom * 0.06,
            vignette: 0.16 + night * 0.06,
        };
        let wa = self.wind_dir;
        Lighting {
            light_dir,
            light_color,
            sun_dir: sun,
            sun_elevation_deg: e,
            moon_dir: moon,
            zenith,
            horizon,
            ambient_sky,
            ambient_ground,
            fog_color,
            fog_sun,
            fog_density,
            fog_falloff: 1.0 / 320.0,
            fog_base: 0.0,
            exposure,
            night,
            street_lights,
            window_lights,
            wet: rain,
            overcast: gloom,
            cloud_cover: (0.3 + oc * 0.7).min(1.0),
            stars: night * (1.0 - gloom),
            shadow_strength: (if use_sun { 1.0 } else { 0.6 }) * (1.0 - gloom * 0.8),
            sun_disk_cos: 0.99993,
            wind: vec3(wa.cos(), self.wind.clamp(0.0, 1.0), wa.sin()),
            grade,
        }
    }
}
