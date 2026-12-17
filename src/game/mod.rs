use crate::app::{Args, Engine};
use crate::input_map::Action;
use crate::render::{Camera, FrameEnv};
use crate::ui::draw::Align;
use crate::ui::i18n::tr;

pub struct Game {
    seed: u64,
}

impl Game {
    pub fn new(e: &mut Engine, args: &Args) -> Game {
        let _ = e;
        Game { seed: args.seed }
    }

    pub fn frame(&mut self, e: &mut Engine, camera: &mut Camera, env: &mut FrameEnv) {
        let _ = (env, self.seed);
        if e.actions.pressed(Action::Pause) {
            e.quit = true;
        }
        e.list.begin(camera);
        let (w, h) = (e.width as f32, e.height as f32);
        e.ui.text(w * 0.5, h * 0.45, 64.0, [240, 236, 228, 255], Align::Center, &tr("game.title"));
    }

    pub fn shutdown(&mut self, e: &mut Engine) {
        let _ = e;
    }
}
