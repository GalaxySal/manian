use crate::ffi;
use crate::input::{Action, Binding, Bindings};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::Ultra];

    pub fn id(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
            Quality::Ultra => "ultra",
        }
    }

    pub fn from_id(s: &str) -> Option<Quality> {
        Quality::ALL.into_iter().find(|q| q.id() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Turkish,
    English,
}

impl Language {
    pub fn id(self) -> &'static str {
        match self {
            Language::Turkish => "tr",
            Language::English => "en",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub backend: u32,
    pub width: u32,
    pub height: u32,
    pub borderless: bool,
    pub vsync: bool,
    pub fps_limit: u32,
    pub render_scale: f32,
    pub quality: Quality,
    pub view_distance: f32,
    pub shadows: Quality,
    pub fov: f32,
    pub mouse_sensitivity: f32,
    pub invert_y: bool,
    pub pad_sensitivity: f32,
    pub vibration: bool,
    pub master_volume: f32,
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub dialogue_volume: f32,
    pub language: Language,
    pub subtitles: bool,
    pub first_person_default: bool,
    pub hud_scale: f32,
    pub bindings: Bindings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            backend: ffi::BACKEND_AUTO,
            width: 1280,
            height: 720,
            borderless: false,
            vsync: true,
            fps_limit: 0,
            render_scale: 1.0,
            quality: Quality::Medium,
            view_distance: 1.0,
            shadows: Quality::Medium,
            fov: 70.0,
            mouse_sensitivity: 1.0,
            invert_y: false,
            pad_sensitivity: 1.0,
            vibration: true,
            master_volume: 0.9,
            music_volume: 0.6,
            sfx_volume: 0.9,
            dialogue_volume: 1.0,
            language: Language::Turkish,
            subtitles: true,
            first_person_default: false,
            hud_scale: 1.0,
            bindings: Bindings::default(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Manian")
}

fn backend_id(b: u32) -> &'static str {
    match b {
        ffi::BACKEND_D3D10 => "d3d10",
        ffi::BACKEND_GL33 => "gl33",
        ffi::BACKEND_D3D9 => "d3d9",
        _ => "auto",
    }
}

fn backend_from(s: &str) -> u32 {
    match s {
        "d3d10" => ffi::BACKEND_D3D10,
        "gl33" => ffi::BACKEND_GL33,
        "d3d9" => ffi::BACKEND_D3D9,
        _ => ffi::BACKEND_AUTO,
    }
}

impl Settings {
    pub fn apply_preset(&mut self, q: Quality) {
        self.quality = q;
        let (scale, dist, shadows) = match q {
            Quality::Low => (0.67, 0.6, Quality::Low),
            Quality::Medium => (0.85, 0.85, Quality::Medium),
            Quality::High => (1.0, 1.0, Quality::High),
            Quality::Ultra => (1.0, 1.3, Quality::Ultra),
        };
        self.render_scale = scale;
        self.view_distance = dist;
        self.shadows = shadows;
    }

    pub fn serialize(&self) -> String {
        let b = |v: bool| if v { "1" } else { "0" };
        let mut s = String::new();
        let mut kv = |k: &str, v: String| {
            s.push_str(k);
            s.push('=');
            s.push_str(&v);
            s.push('\n');
        };
        kv("backend", backend_id(self.backend).into());
        kv("width", self.width.to_string());
        kv("height", self.height.to_string());
        kv("borderless", b(self.borderless).into());
        kv("vsync", b(self.vsync).into());
        kv("fps_limit", self.fps_limit.to_string());
        kv("render_scale", self.render_scale.to_string());
        kv("quality", self.quality.id().into());
        kv("view_distance", self.view_distance.to_string());
        kv("shadows", self.shadows.id().into());
        kv("fov", self.fov.to_string());
        kv("mouse_sensitivity", self.mouse_sensitivity.to_string());
        kv("invert_y", b(self.invert_y).into());
        kv("pad_sensitivity", self.pad_sensitivity.to_string());
        kv("vibration", b(self.vibration).into());
        kv("master_volume", self.master_volume.to_string());
        kv("music_volume", self.music_volume.to_string());
        kv("sfx_volume", self.sfx_volume.to_string());
        kv("dialogue_volume", self.dialogue_volume.to_string());
        kv("language", self.language.id().into());
        kv("subtitles", b(self.subtitles).into());
        kv("first_person_default", b(self.first_person_default).into());
        kv("hud_scale", self.hud_scale.to_string());
        for (a, list) in &self.bindings.map {
            let v: Vec<String> = list.iter().map(|x| x.encode()).collect();
            kv(&format!("bind.{}", a.id()), v.join(","));
        }
        s
    }

    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let f = |v: &str, lo: f32, hi: f32, d: f32| v.trim().parse::<f32>().map(|x| x.clamp(lo, hi)).unwrap_or(d);
        let u = |v: &str, lo: u32, hi: u32, d: u32| v.trim().parse::<u32>().map(|x| x.clamp(lo, hi)).unwrap_or(d);
        let flag = |v: &str| v.trim() == "1";
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            match k {
                "backend" => s.backend = backend_from(v.trim()),
                "width" => s.width = u(v, 640, 7680, s.width),
                "height" => s.height = u(v, 360, 4320, s.height),
                "borderless" => s.borderless = flag(v),
                "vsync" => s.vsync = flag(v),
                "fps_limit" => s.fps_limit = u(v, 0, 360, 0),
                "render_scale" => s.render_scale = f(v, 0.5, 1.0, s.render_scale),
                "quality" => s.quality = Quality::from_id(v.trim()).unwrap_or(s.quality),
                "view_distance" => s.view_distance = f(v, 0.4, 1.5, s.view_distance),
                "shadows" => s.shadows = Quality::from_id(v.trim()).unwrap_or(s.shadows),
                "fov" => s.fov = f(v, 55.0, 100.0, s.fov),
                "mouse_sensitivity" => s.mouse_sensitivity = f(v, 0.1, 5.0, s.mouse_sensitivity),
                "invert_y" => s.invert_y = flag(v),
                "pad_sensitivity" => s.pad_sensitivity = f(v, 0.1, 5.0, s.pad_sensitivity),
                "vibration" => s.vibration = flag(v),
                "master_volume" => s.master_volume = f(v, 0.0, 1.0, s.master_volume),
                "music_volume" => s.music_volume = f(v, 0.0, 1.0, s.music_volume),
                "sfx_volume" => s.sfx_volume = f(v, 0.0, 1.0, s.sfx_volume),
                "dialogue_volume" => s.dialogue_volume = f(v, 0.0, 1.0, s.dialogue_volume),
                "language" => s.language = if v.trim() == "en" { Language::English } else { Language::Turkish },
                "subtitles" => s.subtitles = flag(v),
                "first_person_default" => s.first_person_default = flag(v),
                "hud_scale" => s.hud_scale = f(v, 0.75, 1.5, s.hud_scale),
                _ => {
                    if let Some(a) = k.strip_prefix("bind.").and_then(Action::from_id) {
                        let list: Vec<Binding> = v.split(',').filter_map(|x| Binding::decode(x.trim())).collect();
                        if !list.is_empty()
                            && let Some((_, slot)) = s.bindings.map.iter_mut().find(|(x, _)| *x == a)
                        {
                            *slot = list;
                        }
                    }
                }
            }
        }
        s
    }

    pub fn load() -> Settings {
        std::fs::read_to_string(data_dir().join("settings.cfg")).map(|t| Settings::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = data_dir();
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join("settings.cfg.tmp");
        std::fs::write(&tmp, self.serialize())?;
        std::fs::rename(tmp, dir.join("settings.cfg"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut s = Settings::default();
        s.apply_preset(Quality::Low);
        s.language = Language::English;
        s.invert_y = true;
        s.bindings.set(Action::Jump, false, Binding::Key(b'J'));
        let back = Settings::parse(&s.serialize());
        assert_eq!(back, s);
    }

    #[test]
    fn garbage_is_safe() {
        let s = Settings::parse("width=abc\nfov=9999\n=\nbind.jump=nope\nrandom");
        assert_eq!(s.width, 1280);
        assert_eq!(s.fov, 100.0);
    }
}
