//! Pause overlay. Other systems extend it with `PauseMenu::add` and handle `MenuAction::Custom`.

use crate::ffi::Platform;
use crate::i18n::t;
use crate::input::{Action, Input};
use crate::render::{Canvas, FontKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Resume,
    Quit,
    Custom(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItem {
    /// i18n key of the label.
    pub label: &'static str,
    pub action: MenuAction,
}

pub struct PauseMenu {
    pub open: bool,
    pub items: Vec<MenuItem>,
    pub selected: usize,
}

const ITEM_H: f32 = 40.0;

impl Default for PauseMenu {
    fn default() -> Self {
        PauseMenu { open: false, items: vec![MenuItem { label: "menu.resume", action: MenuAction::Resume }, MenuItem { label: "menu.quit", action: MenuAction::Quit }], selected: 0 }
    }
}

impl PauseMenu {
    /// Inserts an item above "Quit".
    pub fn add(&mut self, label: &'static str, action: MenuAction) {
        let at = self.items.iter().position(|i| i.action == MenuAction::Quit).unwrap_or(self.items.len());
        self.items.insert(at, MenuItem { label, action });
    }

    pub fn show(&mut self) {
        self.open = true;
        self.selected = 0;
    }

    fn layout(scale: f32, h: u32) -> (f32, f32) {
        let x = 96.0 * scale;
        let y = (h as f32 * 0.38).max(140.0 * scale);
        (x, y)
    }

    fn item_rect(&self, i: usize, scale: f32, h: u32) -> (f32, f32, f32, f32) {
        let (x, y) = Self::layout(scale, h);
        (x - 16.0 * scale, y + i as f32 * ITEM_H * scale, 360.0 * scale, ITEM_H * scale)
    }

    /// Navigation with keys, pad and mouse. Returns the chosen action.
    pub fn update(&mut self, input: &Input, scale: f32, h: u32) -> Option<MenuAction> {
        if !self.open {
            return None;
        }
        let n = self.items.len().max(1);
        if input.pressed(Action::MenuDown) {
            self.selected = (self.selected + 1) % n;
        }
        if input.pressed(Action::MenuUp) {
            self.selected = (self.selected + n - 1) % n;
        }
        let (cx, cy) = (input.cursor.0 as f32, input.cursor.1 as f32);
        let mut hover = None;
        for i in 0..self.items.len() {
            let (x, y, w, hh) = self.item_rect(i, scale, h);
            if cx >= x && cx < x + w && cy >= y && cy < y + hh {
                hover = Some(i);
            }
        }
        if let Some(i) = hover
            && input.mouse_delta != (0.0, 0.0)
        {
            self.selected = i;
        }
        if input.pressed(Action::Back) {
            return Some(MenuAction::Resume);
        }
        let click = input.pressed(Action::Attack) && hover.is_some();
        if input.pressed(Action::Confirm) || click {
            if let Some(i) = hover.filter(|_| click) {
                self.selected = i;
            }
            return self.items.get(self.selected).map(|i| i.action);
        }
        None
    }

    pub fn draw(&self, c: &mut Canvas, p: &Platform, w: u32, h: u32, scale: f32) {
        if !self.open {
            return;
        }
        c.fill_rect(0.0, 0.0, w as f32, h as f32, [10, 11, 13, 178]);
        let (x, y) = Self::layout(scale, h);
        let title = FontKey::serif((40.0 * scale) as u16, 400);
        let ty = y - 92.0 * scale;
        c.text(p, title, x, ty, t("menu.paused"), [238, 232, 220, 255]);
        c.fill_rect(x, ty + 58.0 * scale, 220.0 * scale, 1.0, [238, 232, 220, 120]);
        let font = FontKey::sans((21.0 * scale) as u16, 400);
        for (i, item) in self.items.iter().enumerate() {
            let (_, iy, _, ih) = self.item_rect(i, scale, h);
            let sel = i == self.selected;
            let col = if sel { [246, 242, 234, 255] } else { [190, 186, 178, 200] };
            if sel {
                c.fill_rect(x - 16.0 * scale, iy + ih * 0.3, 3.0 * scale, ih * 0.4, [206, 120, 64, 255]);
            }
            c.text(p, font, x, iy + ih * 0.22, t(item.label), col);
        }
    }
}
