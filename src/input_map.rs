use crate::ffi;
use crate::platform::{Input, pad, vk};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    Sprint,
    Jump,
    Crouch,
    Interact,
    Attack,
    Aim,
    Reload,
    NextWeapon,
    PrevWeapon,
    ToggleCamera,
    Handbrake,
    Horn,
    LookBehind,
    Map,
    Pause,
    Accept,
    Back,
    Up,
    Down,
    Left,
    Right,
}

impl Action {
    pub const ALL: [Action; 25] = [
        Action::MoveForward,
        Action::MoveBack,
        Action::MoveLeft,
        Action::MoveRight,
        Action::Sprint,
        Action::Jump,
        Action::Crouch,
        Action::Interact,
        Action::Attack,
        Action::Aim,
        Action::Reload,
        Action::NextWeapon,
        Action::PrevWeapon,
        Action::ToggleCamera,
        Action::Handbrake,
        Action::Horn,
        Action::LookBehind,
        Action::Map,
        Action::Pause,
        Action::Accept,
        Action::Back,
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Action::MoveForward => "move_forward",
            Action::MoveBack => "move_back",
            Action::MoveLeft => "move_left",
            Action::MoveRight => "move_right",
            Action::Sprint => "sprint",
            Action::Jump => "jump",
            Action::Crouch => "crouch",
            Action::Interact => "interact",
            Action::Attack => "attack",
            Action::Aim => "aim",
            Action::Reload => "reload",
            Action::NextWeapon => "next_weapon",
            Action::PrevWeapon => "prev_weapon",
            Action::ToggleCamera => "toggle_camera",
            Action::Handbrake => "handbrake",
            Action::Horn => "horn",
            Action::LookBehind => "look_behind",
            Action::Map => "map",
            Action::Pause => "pause",
            Action::Accept => "accept",
            Action::Back => "back",
            Action::Up => "up",
            Action::Down => "down",
            Action::Left => "left",
            Action::Right => "right",
        }
    }

    pub fn rebindable(self) -> bool {
        !matches!(self, Action::Accept | Action::Back | Action::Up | Action::Down | Action::Left | Action::Right | Action::Pause)
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    None,
    Key(u8),
    Mouse(u32),
    WheelUp,
    WheelDown,
}

impl Binding {
    pub fn encode(self) -> String {
        match self {
            Binding::None => "none".into(),
            Binding::Key(k) => format!("key:{k}"),
            Binding::Mouse(m) => format!("mouse:{m}"),
            Binding::WheelUp => "wheel:up".into(),
            Binding::WheelDown => "wheel:down".into(),
        }
    }
    pub fn decode(s: &str) -> Option<Binding> {
        let (kind, v) = s.split_once(':').unwrap_or((s, ""));
        match kind {
            "none" => Some(Binding::None),
            "key" => v.parse().ok().map(Binding::Key),
            "mouse" => v.parse().ok().map(Binding::Mouse),
            "wheel" => match v {
                "up" => Some(Binding::WheelUp),
                "down" => Some(Binding::WheelDown),
                _ => None,
            },
            _ => None,
        }
    }
    pub fn label(self) -> String {
        match self {
            Binding::None => "-".into(),
            Binding::Key(k) => key_name(k),
            Binding::Mouse(ffi::MOUSE_LEFT) => "LMB".into(),
            Binding::Mouse(ffi::MOUSE_RIGHT) => "RMB".into(),
            Binding::Mouse(ffi::MOUSE_MIDDLE) => "MMB".into(),
            Binding::Mouse(m) => format!("M{m}"),
            Binding::WheelUp => "Wheel+".into(),
            Binding::WheelDown => "Wheel-".into(),
        }
    }
}

pub fn key_name(k: u8) -> String {
    match k {
        vk::SPACE => "Space".into(),
        vk::SHIFT | vk::LSHIFT => "Shift".into(),
        vk::CONTROL | vk::LCONTROL => "Ctrl".into(),
        vk::MENU => "Alt".into(),
        vk::TAB => "Tab".into(),
        vk::RETURN => "Enter".into(),
        vk::ESCAPE => "Esc".into(),
        vk::BACK => "Backspace".into(),
        vk::UP => "Up".into(),
        vk::DOWN => "Down".into(),
        vk::LEFT => "Left".into(),
        vk::RIGHT => "Right".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from(k).to_string(),
        0x70..=0x7B => format!("F{}", k - 0x6F),
        _ => format!("#{k}"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bindings {
    slots: Vec<[Binding; 2]>,
    pads: Vec<u32>,
}

fn default_binding(a: Action) -> ([Binding; 2], u32) {
    use Binding::{Key, Mouse};
    let n = Binding::None;
    match a {
        Action::MoveForward => ([Key(vk::letter(b'W')), Key(vk::UP)], 0),
        Action::MoveBack => ([Key(vk::letter(b'S')), Key(vk::DOWN)], 0),
        Action::MoveLeft => ([Key(vk::letter(b'A')), Key(vk::LEFT)], 0),
        Action::MoveRight => ([Key(vk::letter(b'D')), Key(vk::RIGHT)], 0),
        Action::Sprint => ([Key(vk::SHIFT), n], pad::A),
        Action::Jump => ([Key(vk::SPACE), n], pad::X),
        Action::Crouch => ([Key(vk::CONTROL), Key(vk::letter(b'C'))], pad::LEFT_THUMB),
        Action::Interact => ([Key(vk::letter(b'F')), Key(vk::RETURN)], pad::Y),
        Action::Attack => ([Mouse(ffi::MOUSE_LEFT), n], 0),
        Action::Aim => ([Mouse(ffi::MOUSE_RIGHT), n], 0),
        Action::Reload => ([Key(vk::letter(b'R')), n], pad::B),
        Action::NextWeapon => ([Binding::WheelUp, Key(vk::letter(b'E'))], pad::RIGHT_SHOULDER),
        Action::PrevWeapon => ([Binding::WheelDown, Key(vk::letter(b'Q'))], pad::LEFT_SHOULDER),
        Action::ToggleCamera => ([Key(vk::letter(b'V')), n], pad::BACK),
        Action::Handbrake => ([Key(vk::SPACE), n], pad::RIGHT_SHOULDER),
        Action::Horn => ([Key(vk::letter(b'H')), n], pad::LEFT_THUMB),
        Action::LookBehind => ([Key(vk::letter(b'C')), Mouse(ffi::MOUSE_MIDDLE)], pad::RIGHT_THUMB),
        Action::Map => ([Key(vk::letter(b'M')), n], 0),
        Action::Pause => ([Key(vk::ESCAPE), n], pad::START),
        Action::Accept => ([Key(vk::RETURN), Key(vk::SPACE)], pad::A),
        Action::Back => ([Key(vk::ESCAPE), Key(vk::BACK)], pad::B),
        Action::Up => ([Key(vk::UP), Key(vk::letter(b'W'))], pad::DPAD_UP),
        Action::Down => ([Key(vk::DOWN), Key(vk::letter(b'S'))], pad::DPAD_DOWN),
        Action::Left => ([Key(vk::LEFT), Key(vk::letter(b'A'))], pad::DPAD_LEFT),
        Action::Right => ([Key(vk::RIGHT), Key(vk::letter(b'D'))], pad::DPAD_RIGHT),
    }
}

impl Default for Bindings {
    fn default() -> Self {
        let mut slots = Vec::with_capacity(Action::ALL.len());
        let mut pads = Vec::with_capacity(Action::ALL.len());
        for a in Action::ALL {
            let (s, p) = default_binding(a);
            slots.push(s);
            pads.push(p);
        }
        Bindings { slots, pads }
    }
}

impl Bindings {
    pub fn get(&self, a: Action) -> [Binding; 2] {
        self.slots.get(a.index()).copied().unwrap_or([Binding::None; 2])
    }
    pub fn set(&mut self, a: Action, slot: usize, b: Binding) {
        if let Some(s) = self.slots.get_mut(a.index())
            && let Some(x) = s.get_mut(slot)
        {
            *x = b;
        }
    }
    pub fn pad(&self, a: Action) -> u32 {
        self.pads.get(a.index()).copied().unwrap_or(0)
    }
    pub fn entries(&self) -> Vec<(String, String)> {
        Action::ALL
            .iter()
            .filter(|a| a.rebindable())
            .map(|a| {
                let [p, s] = self.get(*a);
                (a.id().to_string(), format!("{},{}", p.encode(), s.encode()))
            })
            .collect()
    }
    pub fn parse_entry(&mut self, id: &str, value: &str) {
        let Some(a) = Action::ALL.iter().copied().find(|a| a.id() == id) else { return };
        for (slot, part) in value.split(',').take(2).enumerate() {
            if let Some(b) = Binding::decode(part.trim()) {
                self.set(a, slot, b);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Actions {
    down: [bool; 25],
    pressed: [bool; 25],
    pub move_x: f32,
    pub move_y: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub using_pad: bool,
}

fn binding_state(input: &Input, b: Binding) -> (bool, bool) {
    match b {
        Binding::None => (false, false),
        Binding::Key(k) => (input.key_down(k), input.key_pressed(k)),
        Binding::Mouse(m) => (input.mouse_down(m), input.mouse_pressed(m)),
        Binding::WheelUp => (input.wheel() > 0.0, input.wheel() > 0.0),
        Binding::WheelDown => (input.wheel() < 0.0, input.wheel() < 0.0),
    }
}

fn deadzone(v: f32, dz: f32) -> f32 {
    if v.abs() < dz { 0.0 } else { (v - dz * v.signum()) / (1.0 - dz) }
}

impl Actions {
    pub fn down(&self, a: Action) -> bool {
        self.down.get(a.index()).copied().unwrap_or(false)
    }
    pub fn pressed(&self, a: Action) -> bool {
        self.pressed.get(a.index()).copied().unwrap_or(false)
    }

    pub fn update(&mut self, input: &Input, bindings: &Bindings, sensitivity: f32, invert_y: bool) {
        let pad_state = input.pad();
        let pad_on = pad_state.connected != 0;
        for a in Action::ALL {
            let mut d = false;
            let mut p = false;
            for b in bindings.get(a) {
                let (bd, bp) = binding_state(input, b);
                d |= bd;
                p |= bp;
            }
            let pb = bindings.pad(a);
            if pb != 0 {
                d |= input.pad_down(pb);
                p |= input.pad_pressed(pb);
            }
            if let Some(x) = self.down.get_mut(a.index()) {
                *x = d;
            }
            if let Some(x) = self.pressed.get_mut(a.index()) {
                *x = p;
            }
        }
        let axis = |pos: Action, neg: Action, s: &Actions| f32::from(u8::from(s.down(pos))) - f32::from(u8::from(s.down(neg)));
        let mut mx = axis(Action::MoveRight, Action::MoveLeft, self);
        let mut my = axis(Action::MoveForward, Action::MoveBack, self);
        let (mdx, mdy) = input.mouse_delta();
        let ys = if invert_y { -1.0 } else { 1.0 };
        let mut lx = mdx * 0.0022 * sensitivity;
        let mut ly = mdy * 0.0022 * sensitivity * ys;
        let mut throttle = f32::from(u8::from(self.down(Action::MoveForward)));
        let mut brake = f32::from(u8::from(self.down(Action::MoveBack)));
        self.using_pad = false;
        if pad_on {
            let sx = deadzone(pad_state.lx, 0.24);
            let sy = deadzone(pad_state.ly, 0.24);
            if sx != 0.0 || sy != 0.0 {
                mx = sx;
                my = sy;
                self.using_pad = true;
            }
            let rx = deadzone(pad_state.rx, 0.2);
            let ry = deadzone(pad_state.ry, 0.2);
            if rx != 0.0 || ry != 0.0 {
                lx += rx * 0.045 * sensitivity;
                ly -= ry * 0.045 * sensitivity * ys;
                self.using_pad = true;
            }
            if pad_state.rt > 0.05 || pad_state.lt > 0.05 {
                throttle = throttle.max(pad_state.rt);
                brake = brake.max(pad_state.lt);
                self.using_pad = true;
            }
            if let Some(x) = self.down.get_mut(Action::Attack.index()) {
                *x |= pad_state.rt > 0.5;
            }
            if let Some(x) = self.down.get_mut(Action::Aim.index()) {
                *x |= pad_state.lt > 0.5;
            }
        }
        let len = (mx * mx + my * my).sqrt();
        if len > 1.0 {
            mx /= len;
            my /= len;
        }
        self.move_x = mx;
        self.move_y = my;
        self.look_x = lx;
        self.look_y = ly;
        self.throttle = throttle.clamp(0.0, 1.0);
        self.brake = brake.clamp(0.0, 1.0);
        self.steer = mx;
    }
}
