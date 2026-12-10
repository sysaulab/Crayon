use std::cell::Cell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

use gilrs::{Axis, Button, Gilrs};
use std::cell::RefCell;

pub struct InputState {
    pub window_size: Cell<(u32, u32)>,
    pub scale_factor: Cell<f64>,
    pub screen_size: Cell<(f64, f64)>,
    pub focused: Cell<bool>,
    keys_down: RefCell<HashSet<String>>,
    keys_pressed: RefCell<HashSet<String>>,
    keys_released: RefCell<HashSet<String>>,
    mouse_pos: Cell<(f64, f64)>,
    mouse_down: RefCell<HashSet<String>>,
    mouse_clicked: RefCell<HashSet<String>>,
    gilrs: RefCell<Option<Gilrs>>,
    gamepad_connected: Cell<bool>,
    gamepad_buttons_down: RefCell<HashSet<String>>,
    gamepad_buttons_pressed: RefCell<HashSet<String>>,
    gamepad_buttons_released: RefCell<HashSet<String>>,
    gamepad_axes: RefCell<HashMap<String, f32>>,
    _marker: std::marker::PhantomData<Rc<()>>,
}

impl InputState {
    pub fn new(w: u32, h: u32) -> Self {
        let gilrs = Gilrs::new().ok();
        Self {
            window_size: Cell::new((w, h)),
            scale_factor: Cell::new(1.0),
            screen_size: Cell::new((0.0, 0.0)),
            focused: Cell::new(true),
            keys_down: RefCell::new(HashSet::new()),
            keys_pressed: RefCell::new(HashSet::new()),
            keys_released: RefCell::new(HashSet::new()),
            mouse_pos: Cell::new((0.0, 0.0)),
            mouse_down: RefCell::new(HashSet::new()),
            mouse_clicked: RefCell::new(HashSet::new()),
            gilrs: RefCell::new(gilrs),
            gamepad_connected: Cell::new(false),
            gamepad_buttons_down: RefCell::new(HashSet::new()),
            gamepad_buttons_pressed: RefCell::new(HashSet::new()),
            gamepad_buttons_released: RefCell::new(HashSet::new()),
            gamepad_axes: RefCell::new(HashMap::new()),
            _marker: std::marker::PhantomData,
        }
    }

    // ... keep all previous methods ...
    pub fn is_key_down(&self, name: &str) -> bool {
        self.keys_down.borrow().contains(&normalize(name))
    }
    pub fn was_key_pressed(&self, name: &str) -> bool {
        self.keys_pressed.borrow().contains(&normalize(name))
    }
    pub fn was_key_released(&self, name: &str) -> bool {
        self.keys_released.borrow().contains(&normalize(name))
    }
    pub fn mouse_pos_window(&self) -> (f64, f64) {
        self.mouse_pos.get()
    }
    pub fn is_mouse_down(&self, name: &str) -> bool {
        self.mouse_down.borrow().contains(&normalize_mouse(name))
    }
    pub fn was_mouse_clicked(&self, name: &str) -> bool {
        self.mouse_clicked.borrow().contains(&normalize_mouse(name))
    }
    pub fn press_key(&self, name: &str) {
        let n = normalize(name);
        if self.keys_down.borrow_mut().insert(n.clone()) {
            self.keys_pressed.borrow_mut().insert(n);
        }
    }
    pub fn release_key(&self, name: &str) {
        let n = normalize(name);
        if self.keys_down.borrow_mut().remove(&n) {
            self.keys_released.borrow_mut().insert(n);
        }
    }
    pub fn set_mouse_pos(&self, x: f64, y: f64) {
        self.mouse_pos.set((x, y));
    }
    pub fn press_mouse(&self, name: &str) {
        let n = normalize_mouse(name);
        if self.mouse_down.borrow_mut().insert(n.clone()) {
            self.mouse_clicked.borrow_mut().insert(n);
        }
    }
    pub fn release_mouse(&self, name: &str) {
        self.mouse_down.borrow_mut().remove(&normalize_mouse(name));
    }
    pub fn clear_keys(&self) {
        self.keys_down.borrow_mut().clear();
        self.keys_pressed.borrow_mut().clear();
        self.keys_released.borrow_mut().clear();
    }
    pub fn set_focused(&self, focused: bool) {
        self.focused.set(focused);
        if !focused {
            self.clear_keys();
            self.mouse_down.borrow_mut().clear();
            self.mouse_clicked.borrow_mut().clear();
        }
    }
    pub fn clear_edges(&self) {
        self.keys_pressed.borrow_mut().clear();
        self.keys_released.borrow_mut().clear();
        self.mouse_clicked.borrow_mut().clear();
        self.gamepad_buttons_pressed.borrow_mut().clear();
        self.gamepad_buttons_released.borrow_mut().clear();
    }

    // Gamepad
    pub fn poll_gamepads(&self) {
        self.gamepad_connected.set(false);
        let mut g = self.gilrs.borrow_mut();
        let Some(gilrs) = g.as_mut() else {
            return;
        };
        for (_id, _gp) in gilrs.gamepads() {
            self.gamepad_connected.set(true);
            // ensure axis defaults
        }
        while let Some(ev) = gilrs.next_event() {
            match ev.event {
                gilrs::EventType::Connected => {
                    self.gamepad_connected.set(true);
                }
                gilrs::EventType::Disconnected => {
                    self.gamepad_connected
                        .set(gilrs.gamepads().next().is_some());
                }
                gilrs::EventType::ButtonPressed(btn, _) => {
                    let name = button_name(btn);
                    self.gamepad_buttons_down.borrow_mut().insert(name.clone());
                    self.gamepad_buttons_pressed.borrow_mut().insert(name);
                }
                gilrs::EventType::ButtonReleased(btn, _) => {
                    let name = button_name(btn);
                    if self.gamepad_buttons_down.borrow_mut().remove(&name) {
                        self.gamepad_buttons_released.borrow_mut().insert(name);
                    }
                }
                gilrs::EventType::AxisChanged(axis, val, _) => {
                    self.gamepad_axes.borrow_mut().insert(axis_name(axis), val);
                }
                _ => {}
            }
        }
    }

    pub fn gamepad_connected(&self) -> bool {
        self.gamepad_connected.get()
    }
    pub fn is_gamepad_down(&self, name: &str) -> bool {
        self.gamepad_buttons_down
            .borrow()
            .contains(&normalize(name))
    }
    pub fn was_gamepad_pressed(&self, name: &str) -> bool {
        self.gamepad_buttons_pressed
            .borrow()
            .contains(&normalize(name))
    }
    pub fn was_gamepad_released(&self, name: &str) -> bool {
        self.gamepad_buttons_released
            .borrow()
            .contains(&normalize(name))
    }
    pub fn gamepad_axis(&self, name: &str) -> f64 {
        *self
            .gamepad_axes
            .borrow()
            .get(&normalize(name))
            .unwrap_or(&0.0) as f64
    }
}

fn normalize(s: &str) -> String {
    s.trim().to_lowercase()
}
fn normalize_mouse(s: &str) -> String {
    s.trim().to_lowercase()
}

fn button_name(btn: Button) -> String {
    match btn {
        Button::South => "a".into(),
        Button::East => "b".into(),
        Button::West => "x".into(),
        Button::North => "y".into(),
        Button::C => "c".into(),
        Button::Z => "z".into(),
        Button::LeftTrigger => "lt".into(),
        Button::LeftTrigger2 => "lt2".into(),
        Button::RightTrigger => "rt".into(),
        Button::RightTrigger2 => "rt2".into(),
        Button::Select => "select".into(),
        Button::Start => "start".into(),
        Button::Mode => "mode".into(),
        Button::LeftThumb => "lthumb".into(),
        Button::RightThumb => "rthumb".into(),
        Button::DPadUp => "up".into(),
        Button::DPadDown => "down".into(),
        Button::DPadLeft => "left".into(),
        Button::DPadRight => "right".into(),
        _ => "unknown".into(),
    }
}

fn axis_name(axis: Axis) -> String {
    match axis {
        Axis::LeftStickX => "leftx".into(),
        Axis::LeftStickY => "lefty".into(),
        Axis::RightStickX => "rightx".into(),
        Axis::RightStickY => "righty".into(),
        Axis::LeftZ => "lt".into(),
        Axis::RightZ => "rt".into(),
        _ => "unknown".into(),
    }
}

pub fn letterbox_vp(ww: f64, wh: f64, cw: f64, ch: f64) -> (f64, f64, f64, f64) {
    if cw <= 0.0 || ch <= 0.0 || ww <= 0.0 || wh <= 0.0 {
        return (0.0, 0.0, ww.max(1.0), wh.max(1.0));
    }
    let scale = (ww / cw).min(wh / ch);
    let vw = cw * scale;
    let vh = ch * scale;
    let vx = (ww - vw) * 0.5;
    let vy = (wh - vh) * 0.5;
    (vx, vy, vw, vh)
}

pub fn window_to_canvas(wx: f64, wy: f64, ww: f64, wh: f64, cw: f64, ch: f64) -> (f64, f64) {
    let (vx, vy, vw, _vh) = letterbox_vp(ww, wh, cw, ch);
    let scale = if cw > 0.0 { vw / cw } else { 1.0 };
    ((wx - vx) / scale.max(1e-9), (wy - vy) / scale.max(1e-9))
}
