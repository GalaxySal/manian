use super::draw::Ui;
use crate::input_map::Actions;
use crate::platform::Input;
use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    NewGame,
    Continue,
    Load(u32),
    Save(u32),
    Resume,
    ToMainMenu,
    SettingsChanged,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuScreen {
    Main,
    Pause,
    Settings,
    Load,
    Save,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MenuContext {
    pub in_game: bool,
    pub has_save: bool,
    pub time: f32,
}

pub struct Menu {
    pub screen: MenuScreen,
}

impl Menu {
    pub fn new() -> Menu {
        Menu { screen: MenuScreen::Main }
    }
    pub fn open(&mut self, screen: MenuScreen) {
        self.screen = screen;
    }
    pub fn is_open(&self) -> bool {
        self.screen != MenuScreen::Hidden
    }
    pub fn update(&mut self, ui: &mut Ui, input: &Input, actions: &Actions, settings: &mut Settings, ctx: MenuContext) -> MenuAction {
        let _ = (ui, input, actions, settings, ctx);
        MenuAction::None
    }
}

impl Default for Menu {
    fn default() -> Self {
        Menu::new()
    }
}
