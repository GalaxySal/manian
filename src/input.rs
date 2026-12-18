use crate::ffi::{self, Event, Gamepad};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    Accelerate,
    Brake,
    SteerLeft,
    SteerRight,
    Handbrake,
    Horn,
    Headlights,
    LookBehind,
    NextRadio,
    Map,
    Phone,
    Pause,
    Confirm,
    Back,
    MenuUp,
    MenuDown,
    MenuLeft,
    MenuRight,
}

pub const ACTIONS: [Action; 32] = [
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
    Action::Accelerate,
    Action::Brake,
    Action::SteerLeft,
    Action::SteerRight,
    Action::Handbrake,
    Action::Horn,
    Action::Headlights,
    Action::LookBehind,
    Action::NextRadio,
    Action::Map,
    Action::Phone,
    Action::Pause,
    Action::Confirm,
    Action::Back,
    Action::MenuUp,
    Action::MenuDown,
    Action::MenuLeft,
    Action::MenuRight,
];

impl Action {
    pub fn index(self) -> usize {
        self as usize
    }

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
            Action::Accelerate => "accelerate",
            Action::Brake => "brake",
            Action::SteerLeft => "steer_left",
            Action::SteerRight => "steer_right",
            Action::Handbrake => "handbrake",
            Action::Horn => "horn",
            Action::Headlights => "headlights",
            Action::LookBehind => "look_behind",
            Action::NextRadio => "next_radio",
            Action::Map => "map",
            Action::Phone => "phone",
            Action::Pause => "pause",
            Action::Confirm => "confirm",
            Action::Back => "back",
            Action::MenuUp => "menu_up",
            Action::MenuDown => "menu_down",
            Action::MenuLeft => "menu_left",
            Action::MenuRight => "menu_right",
        }
    }

    pub fn from_id(s: &str) -> Option<Action> {
        ACTIONS.iter().copied().find(|a| a.id() == s)
    }
}

pub const VK_BACK: u8 = 0x08;
pub const VK_TAB: u8 = 0x09;
pub const VK_RETURN: u8 = 0x0D;
pub const VK_SHIFT: u8 = 0x10;
pub const VK_CONTROL: u8 = 0x11;
pub const VK_MENU: u8 = 0x12;
pub const VK_ESCAPE: u8 = 0x1B;
pub const VK_SPACE: u8 = 0x20;
pub const VK_LEFT: u8 = 0x25;
pub const VK_UP: u8 = 0x26;
pub const VK_RIGHT: u8 = 0x27;
pub const VK_DOWN: u8 = 0x28;
pub const VK_F12: u8 = 0x7B;

pub const MOUSE_LEFT: u8 = 0;
pub const MOUSE_RIGHT: u8 = 1;
pub const MOUSE_MIDDLE: u8 = 2;
pub const MOUSE_X1: u8 = 3;
pub const MOUSE_X2: u8 = 4;
pub const WHEEL_UP: u8 = 5;
pub const WHEEL_DOWN: u8 = 6;

pub const PAD_DPAD_UP: u16 = 0x0001;
pub const PAD_DPAD_DOWN: u16 = 0x0002;
pub const PAD_DPAD_LEFT: u16 = 0x0004;
pub const PAD_DPAD_RIGHT: u16 = 0x0008;
pub const PAD_START: u16 = 0x0010;
pub const PAD_BACK: u16 = 0x0020;
pub const PAD_LTHUMB: u16 = 0x0040;
pub const PAD_RTHUMB: u16 = 0x0080;
pub const PAD_LB: u16 = 0x0100;
pub const PAD_RB: u16 = 0x0200;
pub const PAD_A: u16 = 0x1000;
pub const PAD_B: u16 = 0x2000;
pub const PAD_X: u16 = 0x4000;
pub const PAD_Y: u16 = 0x8000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadAxis {
    LeftUp,
    LeftDown,
    LeftLeft,
    LeftRight,
    LeftTrigger,
    RightTrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Key(u8),
    Mouse(u8),
    Pad(u16),
    Axis(PadAxis),
}

impl Binding {
    pub fn encode(self) -> String {
        match self {
            Binding::Key(k) => format!("key:{k}"),
            Binding::Mouse(m) => format!("mouse:{m}"),
            Binding::Pad(p) => format!("pad:{p}"),
            Binding::Axis(a) => format!(
                "axis:{}",
                match a {
                    PadAxis::LeftUp => "lu",
                    PadAxis::LeftDown => "ld",
                    PadAxis::LeftLeft => "ll",
                    PadAxis::LeftRight => "lr",
                    PadAxis::LeftTrigger => "lt",
                    PadAxis::RightTrigger => "rt",
                }
            ),
        }
    }

    pub fn decode(s: &str) -> Option<Binding> {
        let (kind, val) = s.split_once(':')?;
        match kind {
            "key" => val.parse().ok().map(Binding::Key),
            "mouse" => val.parse().ok().map(Binding::Mouse),
            "pad" => val.parse().ok().map(Binding::Pad),
            "axis" => Some(Binding::Axis(match val {
                "lu" => PadAxis::LeftUp,
                "ld" => PadAxis::LeftDown,
                "ll" => PadAxis::LeftLeft,
                "lr" => PadAxis::LeftRight,
                "lt" => PadAxis::LeftTrigger,
                "rt" => PadAxis::RightTrigger,
                _ => return None,
            })),
            _ => None,
        }
    }

    pub fn is_pad(self) -> bool {
        matches!(self, Binding::Pad(_) | Binding::Axis(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bindings {
    pub map: Vec<(Action, Vec<Binding>)>,
}

impl Default for Bindings {
    fn default() -> Self {
        use Action as A;
        use Binding::{Axis, Key, Mouse, Pad};
        let k = |c: char| Key(c as u8);
        let map = vec![
            (A::MoveForward, vec![k('W'), Axis(PadAxis::LeftUp)]),
            (A::MoveBack, vec![k('S'), Axis(PadAxis::LeftDown)]),
            (A::MoveLeft, vec![k('A'), Axis(PadAxis::LeftLeft)]),
            (A::MoveRight, vec![k('D'), Axis(PadAxis::LeftRight)]),
            (A::Sprint, vec![Key(VK_SHIFT), Pad(PAD_A)]),
            (A::Jump, vec![Key(VK_SPACE), Pad(PAD_X)]),
            (A::Crouch, vec![Key(VK_CONTROL), Pad(PAD_LTHUMB)]),
            (A::Interact, vec![k('F'), Pad(PAD_Y)]),
            (A::Attack, vec![Mouse(MOUSE_LEFT), Axis(PadAxis::RightTrigger)]),
            (A::Aim, vec![Mouse(MOUSE_RIGHT), Axis(PadAxis::LeftTrigger)]),
            (A::Reload, vec![k('R'), Pad(PAD_B)]),
            (A::NextWeapon, vec![Mouse(WHEEL_DOWN), Pad(PAD_RB)]),
            (A::PrevWeapon, vec![Mouse(WHEEL_UP), Pad(PAD_LB)]),
            (A::ToggleCamera, vec![k('V'), Pad(PAD_BACK)]),
            (A::Accelerate, vec![k('W'), Axis(PadAxis::RightTrigger)]),
            (A::Brake, vec![k('S'), Axis(PadAxis::LeftTrigger)]),
            (A::SteerLeft, vec![k('A'), Axis(PadAxis::LeftLeft)]),
            (A::SteerRight, vec![k('D'), Axis(PadAxis::LeftRight)]),
            (A::Handbrake, vec![Key(VK_SPACE), Pad(PAD_RB)]),
            (A::Horn, vec![k('H'), Pad(PAD_LTHUMB)]),
            (A::Headlights, vec![k('L'), Pad(PAD_DPAD_RIGHT)]),
            (A::LookBehind, vec![k('C'), Pad(PAD_RTHUMB)]),
            (A::NextRadio, vec![k('Q'), Pad(PAD_DPAD_LEFT)]),
            (A::Map, vec![k('M'), Pad(PAD_BACK)]),
            (A::Phone, vec![Key(VK_UP), Pad(PAD_DPAD_UP)]),
            (A::Pause, vec![Key(VK_ESCAPE), Pad(PAD_START)]),
            (A::Confirm, vec![Key(VK_RETURN), Pad(PAD_A)]),
            (A::Back, vec![Key(VK_ESCAPE), Key(VK_BACK), Pad(PAD_B)]),
            (A::MenuUp, vec![Key(VK_UP), k('W'), Pad(PAD_DPAD_UP), Axis(PadAxis::LeftUp)]),
            (A::MenuDown, vec![Key(VK_DOWN), k('S'), Pad(PAD_DPAD_DOWN), Axis(PadAxis::LeftDown)]),
            (A::MenuLeft, vec![Key(VK_LEFT), k('A'), Pad(PAD_DPAD_LEFT), Axis(PadAxis::LeftLeft)]),
            (A::MenuRight, vec![Key(VK_RIGHT), k('D'), Pad(PAD_DPAD_RIGHT), Axis(PadAxis::LeftRight)]),
        ];
        Bindings { map }
    }
}

impl Bindings {
    pub fn get(&self, a: Action) -> &[Binding] {
        self.map.iter().find(|(x, _)| *x == a).map_or(&[], |(_, b)| b.as_slice())
    }

    pub fn set(&mut self, a: Action, slot_pad: bool, b: Binding) {
        if let Some((_, list)) = self.map.iter_mut().find(|(x, _)| *x == a) {
            if let Some(pos) = list.iter().position(|x| x.is_pad() == slot_pad) {
                if let Some(e) = list.get_mut(pos) {
                    *e = b;
                }
            } else {
                list.push(b);
            }
        } else {
            self.map.push((a, vec![b]));
        }
    }
}

const STICK_DEADZONE: f32 = 0.22;
const TRIGGER_DEADZONE: f32 = 0.08;

fn deadzone(v: f32, dz: f32) -> f32 {
    let a = v.abs();
    if a <= dz { 0.0 } else { v.signum() * ((a - dz) / (1.0 - dz)).min(1.0) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    KeyboardMouse,
    Gamepad,
}

pub struct Input {
    pub bindings: Bindings,
    keys: [bool; 256],
    mouse: [bool; 7],
    wheel_pulse: [bool; 2],
    pad: Gamepad,
    pad_prev_buttons: u32,
    values: [f32; ACTIONS.len()],
    prev: [f32; ACTIONS.len()],
    pub mouse_delta: (f32, f32),
    pub cursor: (i32, i32),
    pub look_pad: (f32, f32),
    pub text: Vec<char>,
    pub last_device: Device,
    pub focused: bool,
    pub pressed_raw: Option<Binding>,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            bindings: Bindings::default(),
            keys: [false; 256],
            mouse: [false; 7],
            wheel_pulse: [false; 2],
            pad: Gamepad::default(),
            pad_prev_buttons: 0,
            values: [0.0; ACTIONS.len()],
            prev: [0.0; ACTIONS.len()],
            mouse_delta: (0.0, 0.0),
            cursor: (0, 0),
            look_pad: (0.0, 0.0),
            text: Vec::new(),
            last_device: Device::KeyboardMouse,
            focused: true,
            pressed_raw: None,
        }
    }
}

impl Input {
    pub fn begin_frame(&mut self) {
        self.prev = self.values;
        self.mouse_delta = (0.0, 0.0);
        self.wheel_pulse = [false; 2];
        self.text.clear();
        self.pressed_raw = None;
    }

    pub fn handle(&mut self, e: &Event) {
        match e.kind {
            ffi::EV_KEY_DOWN => {
                if let Some(k) = self.keys.get_mut((e.a & 0xFF) as usize) {
                    if !*k {
                        self.pressed_raw = Some(Binding::Key((e.a & 0xFF) as u8));
                    }
                    *k = true;
                }
                self.last_device = Device::KeyboardMouse;
            }
            ffi::EV_KEY_UP => {
                if let Some(k) = self.keys.get_mut((e.a & 0xFF) as usize) {
                    *k = false;
                }
            }
            ffi::EV_CHAR => {
                if let Some(c) = char::from_u32(e.a as u32).filter(|c| !c.is_control()) {
                    self.text.push(c);
                }
            }
            ffi::EV_MOUSE_DELTA => {
                self.mouse_delta.0 += e.a as f32;
                self.mouse_delta.1 += e.b as f32;
                self.last_device = Device::KeyboardMouse;
            }
            ffi::EV_MOUSE_BUTTON => {
                if let Some(m) = self.mouse.get_mut(e.a.clamp(0, 4) as usize) {
                    if e.b != 0 && !*m {
                        self.pressed_raw = Some(Binding::Mouse(e.a.clamp(0, 4) as u8));
                    }
                    *m = e.b != 0;
                }
                self.last_device = Device::KeyboardMouse;
            }
            ffi::EV_WHEEL => {
                let idx = if e.a > 0 { 0 } else { 1 };
                if let Some(w) = self.wheel_pulse.get_mut(idx) {
                    *w = true;
                }
                self.pressed_raw = Some(Binding::Mouse(if e.a > 0 { WHEEL_UP } else { WHEEL_DOWN }));
            }
            ffi::EV_CURSOR => self.cursor = (e.a, e.b),
            ffi::EV_FOCUS => {
                self.focused = e.a != 0;
                if !self.focused {
                    self.keys = [false; 256];
                    self.mouse = [false; 7];
                }
            }
            _ => {}
        }
    }

    pub fn update_pad(&mut self, pad: Option<Gamepad>) {
        let p = pad.unwrap_or_default();
        let changed = p.buttons & !self.pad_prev_buttons;
        if changed != 0 {
            self.last_device = Device::Gamepad;
            let bit = changed.isolate_lowest_one();
            self.pressed_raw = Some(Binding::Pad(bit as u16));
        }
        if p.lx.abs() > 0.5 || p.ly.abs() > 0.5 || p.rx.abs() > 0.5 || p.ry.abs() > 0.5 || p.lt > 0.5 || p.rt > 0.5 {
            self.last_device = Device::Gamepad;
        }
        self.pad_prev_buttons = p.buttons;
        self.pad = p;
        self.look_pad = (deadzone(p.rx, STICK_DEADZONE), deadzone(p.ry, STICK_DEADZONE));
        for a in ACTIONS {
            let v = self.bindings.get(a).iter().map(|b| self.binding_value(*b)).fold(0.0f32, f32::max);
            if let Some(slot) = self.values.get_mut(a.index()) {
                *slot = v;
            }
        }
    }

    fn binding_value(&self, b: Binding) -> f32 {
        let on = |x: bool| if x { 1.0 } else { 0.0 };
        match b {
            Binding::Key(k) => on(self.keys.get(k as usize).copied().unwrap_or(false)),
            Binding::Mouse(m) if m == WHEEL_UP => on(self.wheel_pulse[0]),
            Binding::Mouse(m) if m == WHEEL_DOWN => on(self.wheel_pulse[1]),
            Binding::Mouse(m) => on(self.mouse.get(m as usize).copied().unwrap_or(false)),
            Binding::Pad(mask) => on(self.pad.buttons & u32::from(mask) != 0),
            Binding::Axis(a) => {
                let lx = deadzone(self.pad.lx, STICK_DEADZONE);
                let ly = deadzone(self.pad.ly, STICK_DEADZONE);
                match a {
                    PadAxis::LeftUp => ly.max(0.0),
                    PadAxis::LeftDown => (-ly).max(0.0),
                    PadAxis::LeftLeft => (-lx).max(0.0),
                    PadAxis::LeftRight => lx.max(0.0),
                    PadAxis::LeftTrigger => deadzone(self.pad.lt, TRIGGER_DEADZONE),
                    PadAxis::RightTrigger => deadzone(self.pad.rt, TRIGGER_DEADZONE),
                }
            }
        }
    }

    pub fn value(&self, a: Action) -> f32 {
        self.values.get(a.index()).copied().unwrap_or(0.0)
    }

    pub fn held(&self, a: Action) -> bool {
        self.value(a) > 0.5
    }

    pub fn pressed(&self, a: Action) -> bool {
        self.value(a) > 0.5 && self.prev.get(a.index()).copied().unwrap_or(0.0) <= 0.5
    }

    pub fn released(&self, a: Action) -> bool {
        self.value(a) <= 0.5 && self.prev.get(a.index()).copied().unwrap_or(0.0) > 0.5
    }

    pub fn axis(&self, neg: Action, pos: Action) -> f32 {
        (self.value(pos) - self.value(neg)).clamp(-1.0, 1.0)
    }

    pub fn key_down(&self, vk: u8) -> bool {
        self.keys.get(vk as usize).copied().unwrap_or(false)
    }
}

pub fn binding_label(b: Binding) -> String {
    match b {
        Binding::Key(k) => match k {
            VK_SHIFT => "Shift".into(),
            VK_CONTROL => "Ctrl".into(),
            VK_MENU => "Alt".into(),
            VK_SPACE => "Space".into(),
            VK_RETURN => "Enter".into(),
            VK_ESCAPE => "Esc".into(),
            VK_BACK => "Backspace".into(),
            VK_TAB => "Tab".into(),
            VK_UP => "↑".into(),
            VK_DOWN => "↓".into(),
            VK_LEFT => "←".into(),
            VK_RIGHT => "→".into(),
            0x70..=0x7B => format!("F{}", k - 0x6F),
            b'0'..=b'9' | b'A'..=b'Z' => char::from(k).to_string(),
            _ => format!("#{k}"),
        },
        Binding::Mouse(m) => match m {
            MOUSE_LEFT => "Mouse L".into(),
            MOUSE_RIGHT => "Mouse R".into(),
            MOUSE_MIDDLE => "Mouse M".into(),
            MOUSE_X1 => "Mouse 4".into(),
            MOUSE_X2 => "Mouse 5".into(),
            WHEEL_UP => "Wheel ↑".into(),
            _ => "Wheel ↓".into(),
        },
        Binding::Pad(p) => match p {
            PAD_A => "A".into(),
            PAD_B => "B".into(),
            PAD_X => "X".into(),
            PAD_Y => "Y".into(),
            PAD_LB => "LB".into(),
            PAD_RB => "RB".into(),
            PAD_START => "Start".into(),
            PAD_BACK => "Back".into(),
            PAD_LTHUMB => "LS".into(),
            PAD_RTHUMB => "RS".into(),
            PAD_DPAD_UP => "D-pad ↑".into(),
            PAD_DPAD_DOWN => "D-pad ↓".into(),
            PAD_DPAD_LEFT => "D-pad ←".into(),
            _ => "D-pad →".into(),
        },
        Binding::Axis(a) => match a {
            PadAxis::LeftUp => "LS ↑".into(),
            PadAxis::LeftDown => "LS ↓".into(),
            PadAxis::LeftLeft => "LS ←".into(),
            PadAxis::LeftRight => "LS →".into(),
            PadAxis::LeftTrigger => "LT".into(),
            PadAxis::RightTrigger => "RT".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_roundtrip() {
        for (_, list) in Bindings::default().map {
            for b in list {
                assert_eq!(Binding::decode(&b.encode()), Some(b));
            }
        }
        for a in ACTIONS {
            assert_eq!(Action::from_id(a.id()), Some(a));
        }
    }

    #[test]
    fn deadzone_shape() {
        assert_eq!(deadzone(0.1, 0.2), 0.0);
        assert!((deadzone(1.0, 0.2) - 1.0).abs() < 1e-6);
        assert!(deadzone(-0.6, 0.2) < 0.0);
    }

    #[test]
    fn pressed_edges() {
        let mut i = Input::default();
        i.handle(&Event { kind: ffi::EV_KEY_DOWN, a: 'F' as i32, b: 0, c: 0 });
        i.update_pad(None);
        assert!(i.pressed(Action::Interact));
        i.begin_frame();
        i.update_pad(None);
        assert!(!i.pressed(Action::Interact) && i.held(Action::Interact));
    }
}
