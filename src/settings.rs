use crate::gfx::{Backend, GfxSettings};
use crate::input_map::Bindings;
use crate::ui::i18n::Lang;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub backend: Backend,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub vsync: bool,
    pub quality: u32,
    pub render_scale: f32,
    pub shadows: bool,
    pub view_distance: f32,
    pub bloom: bool,
    pub fxaa: bool,
    pub fov_deg: f32,
    pub lang: Lang,
    pub master_volume: f32,
    pub sfx_volume: f32,
    pub ambience_volume: f32,
    pub mouse_sensitivity: f32,
    pub invert_y: bool,
    pub bindings: Bindings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            backend: Backend::Auto,
            width: 1280,
            height: 720,
            fullscreen: false,
            vsync: true,
            quality: 1,
            render_scale: 1.0,
            shadows: true,
            view_distance: 1500.0,
            bloom: true,
            fxaa: true,
            fov_deg: 65.0,
            lang: Lang::Tr,
            master_volume: 0.8,
            sfx_volume: 1.0,
            ambience_volume: 0.7,
            mouse_sensitivity: 1.0,
            invert_y: false,
            bindings: Bindings::default(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Manian")
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.trim() {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    }
}

impl Settings {
    pub fn quality_preset(&mut self, q: u32) {
        self.quality = q.min(3);
        match self.quality {
            0 => {
                self.shadows = false;
                self.view_distance = 700.0;
                self.bloom = false;
                self.fxaa = false;
                self.render_scale = 0.75;
            }
            1 => {
                self.shadows = true;
                self.view_distance = 1200.0;
                self.bloom = false;
                self.fxaa = true;
                self.render_scale = 1.0;
            }
            2 => {
                self.shadows = true;
                self.view_distance = 2000.0;
                self.bloom = true;
                self.fxaa = true;
                self.render_scale = 1.0;
            }
            _ => {
                self.shadows = true;
                self.view_distance = 3200.0;
                self.bloom = true;
                self.fxaa = true;
                self.render_scale = 1.0;
            }
        }
    }

    pub fn gfx(&self, width: u32, height: u32) -> GfxSettings {
        GfxSettings {
            width,
            height,
            vsync: self.vsync,
            msaa: 0,
            shadow_size: if self.shadows { [1024, 1024, 2048, 2048].get(self.quality as usize).copied().unwrap_or(1024) } else { 0 },
            quality: self.quality,
            render_scale: self.render_scale,
            bloom: self.bloom,
            fxaa: self.fxaa,
            soft_shadows: self.quality >= 2,
        }
    }

    pub fn load() -> Settings {
        let mut s = Settings::default();
        let path = data_dir().join("settings.ini");
        let Ok(text) = std::fs::read_to_string(path) else { return s };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "backend" => s.backend = Backend::parse(v).unwrap_or(Backend::Auto),
                "width" => s.width = v.parse().unwrap_or(s.width).clamp(640, 7680),
                "height" => s.height = v.parse().unwrap_or(s.height).clamp(360, 4320),
                "fullscreen" => s.fullscreen = parse_bool(v).unwrap_or(s.fullscreen),
                "vsync" => s.vsync = parse_bool(v).unwrap_or(s.vsync),
                "quality" => s.quality = v.parse().unwrap_or(s.quality).min(3),
                "render_scale" => s.render_scale = v.parse().unwrap_or(s.render_scale).clamp(0.5, 1.0),
                "shadows" => s.shadows = parse_bool(v).unwrap_or(s.shadows),
                "view_distance" => s.view_distance = v.parse().unwrap_or(s.view_distance).clamp(400.0, 6000.0),
                "bloom" => s.bloom = parse_bool(v).unwrap_or(s.bloom),
                "fxaa" => s.fxaa = parse_bool(v).unwrap_or(s.fxaa),
                "fov" => s.fov_deg = v.parse().unwrap_or(s.fov_deg).clamp(50.0, 100.0),
                "lang" => s.lang = Lang::parse(v).unwrap_or(s.lang),
                "master_volume" => s.master_volume = v.parse().unwrap_or(s.master_volume).clamp(0.0, 1.0),
                "sfx_volume" => s.sfx_volume = v.parse().unwrap_or(s.sfx_volume).clamp(0.0, 1.0),
                "ambience_volume" => s.ambience_volume = v.parse().unwrap_or(s.ambience_volume).clamp(0.0, 1.0),
                "mouse_sensitivity" => s.mouse_sensitivity = v.parse().unwrap_or(s.mouse_sensitivity).clamp(0.1, 5.0),
                "invert_y" => s.invert_y = parse_bool(v).unwrap_or(s.invert_y),
                key => {
                    if let Some(action) = key.strip_prefix("bind.") {
                        s.bindings.parse_entry(action, v);
                    }
                }
            }
        }
        s
    }

    pub fn save(&self) -> bool {
        let dir = data_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return false;
        }
        let mut out = String::new();
        let b = |v: bool| if v { "1" } else { "0" };
        out.push_str(&format!("backend={}\n", self.backend.name()));
        out.push_str(&format!("width={}\nheight={}\n", self.width, self.height));
        out.push_str(&format!("fullscreen={}\nvsync={}\n", b(self.fullscreen), b(self.vsync)));
        out.push_str(&format!("quality={}\nrender_scale={}\n", self.quality, self.render_scale));
        out.push_str(&format!("shadows={}\nview_distance={}\n", b(self.shadows), self.view_distance));
        out.push_str(&format!("bloom={}\nfxaa={}\nfov={}\n", b(self.bloom), b(self.fxaa), self.fov_deg));
        out.push_str(&format!("lang={}\n", self.lang.code()));
        out.push_str(&format!("master_volume={}\nsfx_volume={}\nambience_volume={}\n", self.master_volume, self.sfx_volume, self.ambience_volume));
        out.push_str(&format!("mouse_sensitivity={}\ninvert_y={}\n", self.mouse_sensitivity, b(self.invert_y)));
        for (action, value) in self.bindings.entries() {
            out.push_str(&format!("bind.{action}={value}\n"));
        }
        std::fs::write(dir.join("settings.ini"), out).is_ok()
    }
}
