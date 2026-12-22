//! Liman's looks: light and dark themes, and the blurred glass behind windows and menus.
use crate::desk::{BAR, Desk, H, TONES, W, wallpaper};
use crate::ffi;
use crate::game::Game;
use crate::hud::Atlas;
use crate::math::*;
use crate::photo::Album;
use crate::render::Renderer;
use crate::ui::{Col, Ui, tr};

pub const THEMES: usize = 3;
const SHARP: [u32; 2] = [288, 180];
const SOFT: [u32; 2] = [144, 90];
/// Seconds between pictures of the open windows, and of the wallpaper alone.
const PACE: [f32; 2] = [0.1, 4.0];

pub fn theme_name(k: usize) -> &'static str {
    [tr("Açık", "Light"), tr("Koyu", "Dark"), tr("Otomatik", "Automatic")].at(k)
}

/// The blurred pictures: the desktop with its windows, and the wallpaper alone.
#[derive(Default)]
pub struct Frost {
    sharp: u32,
    /// Two for blurring back and forth, and the finished one of each kind.
    soft: [u32; 4],
    wait: [f32; 2],
    wall: Option<(usize, String, bool)>,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool,
    pub tone: Col,
    pub ink: Col,
    pub dim: Col,
    pub page: Col,
    pub card: Col,
    pub line: Col,
    /// Textures of the blurred windows and the blurred wallpaper; zero means plain colour.
    pub acrylic: u32,
    pub mica: u32,
}
impl Look {
    pub fn of(g: &Game, f: &Frost) -> Self {
        let tone = TONES.at(g.rig.tone % TONES.len());
        let [acrylic, mica] = if g.rig.glass && f.wall.is_some() { [2, 3].map(|k| ffi::target_texture(f.soft.at(k))) } else { [0; 2] };
        let base = Self { dark: false, tone, ink: [26, 28, 32, 255], dim: [98, 104, 112, 255], page: [244, 245, 247, 255], card: [255, 255, 255, 255], line: [222, 225, 229, 255], acrylic, mica };
        if !g.rig.dark {
            return base;
        }
        let [r, gr, b, _] = tone;
        let up = |v: u8| v.saturating_add(46);
        Self { dark: true, tone: [up(r), up(gr), up(b), 255], ink: [240, 242, 244, 255], dim: [164, 170, 178, 255], page: [32, 34, 38, 255], card: [45, 48, 53, 255], line: [66, 70, 76, 255], ..base }
    }
    /// Colour laid over the blurred picture `tex`, thin enough to let it through.
    pub fn veil(&self, tex: u32, c: Col, a: u8) -> Col {
        let [r, g, b, k] = c;
        [r, g, b, if tex == 0 { k } else { a }]
    }
}

impl Ui {
    /// A rounded rectangle cut into flat strips.
    pub fn strips([x, y, w, h]: [f32; 4], r: f32) -> Vec<[V2; 4]> {
        let r = r.min(w * 0.5).min(h * 0.5);
        let n = if r > 1.0 { 7 } else { 0 };
        let row = |k: i32| {
            let a = k as f32 / n.max(1) as f32 * PI * 0.5;
            (r * (1.0 - a.sin()), r * (1.0 - a.cos()))
        };
        let slab = |(ax, ay): (f32, f32), (bx, by): (f32, f32)| [v2(x + ax, ay), v2(x + w - ax, ay), v2(x + w - bx, by), v2(x + bx, by)];
        let mut out = Vec::with_capacity(n as usize * 2 + 1);
        for k in 0..n {
            let ((ax, ay), (bx, by)) = (row(k), row(k + 1));
            out.push(slab((ax, y + ay), (bx, y + by)));
            out.push(slab((bx, y + h - by), (ax, y + h - ay)));
        }
        out.push(slab((0.0, y + r), (0.0, y + h - r)));
        out
    }
    /// What a rounded rectangle leaves uncovered in the corners of its frame.
    pub fn nooks([x, y, w, h]: [f32; 4], r: f32) -> Vec<[V2; 4]> {
        let n = 7;
        let mut out = Vec::with_capacity(n * 4);
        for (cx, cy, sx, sy) in [(x, y, 1.0, 1.0), (x + w, y, -1.0, 1.0), (x + w, y + h, -1.0, -1.0), (x, y + h, 1.0, -1.0)] {
            let at = |k: usize| {
                let a = k as f32 / n as f32 * PI * 0.5;
                v2(cx + sx * r * (1.0 - a.sin()), cy + sy * r * (1.0 - a.cos()))
            };
            for k in 0..n {
                let (a, b) = (at(k), at(k + 1));
                out.push([v2(cx, a.y), a, b, v2(cx, b.y)]);
            }
        }
        out
    }
    /// Shapes filled with the part of a desktop-wide picture that lies behind them.
    pub fn glass(&mut self, shapes: &[[V2; 4]], tex: u32) {
        for q in shapes {
            self.quad(*q, q.map(|p| [p.x / W, p.y / H]), [255; 4], tex);
        }
    }
    /// A pane of glass: the blurred picture under a thin colour, or the colour alone.
    pub fn pane(&mut self, r: [f32; 4], round: f32, tex: u32, veil: Col) {
        if tex > 0 {
            self.glass(&Self::strips(r, round), tex);
        }
        self.round(r, round, veil);
    }
}

impl Desk {
    /// Turns the theme over for good, or lets the hour choose it.
    pub fn follow_sun(g: &mut Game) {
        g.rig.dark = match g.rig.theme {
            0 => false,
            1 => true,
            _ => !(7.0..19.0).contains(&g.hour),
        };
    }
    /// Renews the blurred pictures behind the glass a few times a second.
    pub fn frost(&mut self, u: &mut Ui, g: &Game, atlas: &Atlas, set: &crate::config::Settings, album: &Album, r: &mut Renderer, dt: f32) {
        self.frost.wait = self.frost.wait.map(|w| w - dt);
        if !g.rig.on || !g.rig.glass || !self.running() {
            return;
        }
        if self.frost.sharp == 0 {
            self.frost.sharp = ffi::target(SHARP[0], SHARP[1], 0);
            self.frost.soft = [(); 4].map(|()| ffi::target(SOFT[0], SOFT[1], 0));
        }
        let now = (g.rig.wall, g.rig.photo.clone(), g.rig.dark);
        if self.frost.wait.at(1) <= 0.0 || self.frost.wall.as_ref() != Some(&now) {
            u.begin(SHARP, H);
            wallpaper(u, g, album);
            r.ui(self.frost.sharp, SHARP.map(|v| v as f32), &u.batch, u.atlas);
            self.blur(u, r, 3, 5.0);
            self.frost.wall = Some(now);
            self.frost.wait = [0.0, PACE[1]];
        }
        if self.frost.wait.at(0) <= 0.0 {
            u.begin(SHARP, H);
            self.under(u, g, set, atlas, album);
            r.ui(self.frost.sharp, SHARP.map(|v| v as f32), &u.batch, u.atlas);
            self.blur(u, r, 2, 1.7);
            put(&mut self.frost.wait, 0, PACE[0]);
        }
    }
    /// Averages samples on widening rings, three times over.
    fn blur(&self, u: &mut Ui, r: &mut Renderer, to: usize, wide: f32) {
        let f = &self.frost;
        let [a, b] = [f.soft.at(0), f.soft.at(1)];
        for (from, to, reach) in [(f.sharp, a, 1.0), (a, b, 2.2), (b, f.soft.at(to), 1.5)] {
            u.begin(SOFT, SOFT[1] as f32);
            let tex = ffi::target_texture(from);
            let n = 12;
            for k in 0..n {
                let (turn, out) = (k as f32 * 2.399_963, (k as f32 / n as f32).sqrt() * reach * wide);
                let (dx, dy) = (turn.cos() * out / SOFT[0] as f32, turn.sin() * out / SOFT[1] as f32);
                u.image(0.0, 0.0, SOFT[0] as f32, SOFT[1] as f32, tex, [dx, dy, 1.0 + dx, 1.0 + dy], [255, 255, 255, (255 / (k + 1)) as u8]);
            }
            r.ui(to, SOFT.map(|v| v as f32), &u.batch, u.atlas);
        }
    }
}

/// Part of the desktop left to windows.
pub const ROOM: [f32; 4] = [0.0, 0.0, W, H - BAR];
