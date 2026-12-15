use std::cell::Cell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

use gilrs::{Axis, Button, GamepadId, Gilrs};
use std::cell::RefCell;

use crate::preferences::{resolve_pad, GamepadChoice, GamepadPreference, PadIdentity};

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
    gamepad_connected: Cell<bool>,
    gamepad_preference: RefCell<Option<GamepadPreference>>,
    active_gamepad: Cell<Option<GamepadId>>,
    gamepad_buttons_down: RefCell<HashSet<String>>,
    gamepad_buttons_pressed: RefCell<HashSet<String>>,
    gamepad_buttons_released: RefCell<HashSet<String>>,
    gamepad_axes: RefCell<HashMap<String, f32>>,
    _marker: std::marker::PhantomData<Rc<()>>,
}

impl InputState {
    pub fn new(w: u32, h: u32) -> Self {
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
            gamepad_connected: Cell::new(false),
            gamepad_preference: RefCell::new(None),
            active_gamepad: Cell::new(None),
            gamepad_buttons_down: RefCell::new(HashSet::new()),
            gamepad_buttons_pressed: RefCell::new(HashSet::new()),
            gamepad_buttons_released: RefCell::new(HashSet::new()),
            gamepad_axes: RefCell::new(HashMap::new()),
            _marker: std::marker::PhantomData,
        }
    }

    // ... keep all previous methods ...
    pub fn is_key_down(&self, name: &str) -> bool {
        self.keys_down.borrow().contains(&normalize_key(name))
    }
    pub fn was_key_pressed(&self, name: &str) -> bool {
        self.keys_pressed.borrow().contains(&normalize_key(name))
    }
    pub fn was_key_released(&self, name: &str) -> bool {
        self.keys_released.borrow().contains(&normalize_key(name))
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
        let n = normalize_key(name);
        if self.keys_down.borrow_mut().insert(n.clone()) {
            self.keys_pressed.borrow_mut().insert(n);
        }
    }
    pub fn release_key(&self, name: &str) {
        let n = normalize_key(name);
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
            self.gamepad_connected.set(false);
            self.gamepad_buttons_down.borrow_mut().clear();
            self.gamepad_buttons_pressed.borrow_mut().clear();
            self.gamepad_buttons_released.borrow_mut().clear();
            self.gamepad_axes.borrow_mut().clear();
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
    pub fn set_gamepad_preference(&self, preference: Option<GamepadPreference>) {
        *self.gamepad_preference.borrow_mut() = preference;
        self.active_gamepad.set(None);
        self.clear_gamepad_state();
    }

    fn clear_gamepad_state(&self) {
        self.gamepad_buttons_down.borrow_mut().clear();
        self.gamepad_buttons_pressed.borrow_mut().clear();
        self.gamepad_buttons_released.borrow_mut().clear();
        self.gamepad_axes.borrow_mut().clear();
    }

    pub fn poll_gamepads(&self, gilrs: &mut Option<Gilrs>) {
        self.gamepad_connected.set(false);
        let Some(gilrs) = gilrs.as_mut() else {
            self.active_gamepad.set(None);
            return;
        };
        // Snapshot connected pads first (the event queue needs &mut Gilrs).
        let pads: Vec<(GamepadId, [u8; 16], String)> = gilrs
            .gamepads()
            .map(|(id, pad)| (id, pad.uuid(), pad.name().to_string()))
            .collect();
        let identities: Vec<PadIdentity<'_>> = pads
            .iter()
            .map(|(_, uuid, name)| PadIdentity {
                uuid: *uuid,
                name: name.as_str(),
            })
            .collect();
        let preference = self.gamepad_preference.borrow().clone();
        let resolved = resolve_pad(preference.as_ref(), &identities).map(|index| pads[index].0);
        if self.active_gamepad.get() != resolved {
            self.clear_gamepad_state();
            self.active_gamepad.set(resolved);
        }
        let active = self.active_gamepad.get();
        self.gamepad_connected.set(active.is_some());

        while let Some(ev) = gilrs.next_event() {
            match ev.event {
                gilrs::EventType::Connected => {}
                gilrs::EventType::Disconnected => {
                    if Some(ev.id) == active {
                        self.clear_gamepad_state();
                        self.active_gamepad.set(None);
                        self.gamepad_connected.set(false);
                    }
                }
                gilrs::EventType::ButtonPressed(btn, _) if Some(ev.id) == active => {
                    let name = button_name(btn);
                    self.gamepad_buttons_down.borrow_mut().insert(name.clone());
                    self.gamepad_buttons_pressed.borrow_mut().insert(name);
                }
                gilrs::EventType::ButtonReleased(btn, _) if Some(ev.id) == active => {
                    let name = button_name(btn);
                    if self.gamepad_buttons_down.borrow_mut().remove(&name) {
                        self.gamepad_buttons_released.borrow_mut().insert(name);
                    }
                }
                gilrs::EventType::AxisChanged(axis, val, _) if Some(ev.id) == active => {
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
            .contains(&normalize_button(name))
    }
    pub fn was_gamepad_pressed(&self, name: &str) -> bool {
        self.gamepad_buttons_pressed
            .borrow()
            .contains(&normalize_button(name))
    }
    pub fn was_gamepad_released(&self, name: &str) -> bool {
        self.gamepad_buttons_released
            .borrow()
            .contains(&normalize_button(name))
    }
    pub fn gamepad_axis(&self, name: &str) -> f64 {
        *self
            .gamepad_axes
            .borrow()
            .get(&normalize_axis(name))
            .unwrap_or(&0.0) as f64
    }
}

fn normalize_key(s: &str) -> String {
    let name = s.trim().to_lowercase();
    crate::i18n::script_locale().key_name(&name)
}

fn normalize_button(s: &str) -> String {
    let name = s.trim().to_lowercase();
    crate::i18n::script_locale().button_name(&name)
}

fn normalize_axis(s: &str) -> String {
    let name = s.trim().to_lowercase();
    crate::i18n::script_locale().axis_name(&name)
}

fn normalize_mouse(s: &str) -> String {
    let name = s.trim().to_lowercase();
    crate::i18n::script_locale().mouse_name(&name)
}

fn button_name(btn: Button) -> String {
    match btn {
        Button::South => "abutton".into(),
        Button::East => "bbutton".into(),
        Button::West => "xbutton".into(),
        Button::North => "ybutton".into(),
        Button::C => "cbutton".into(),
        Button::Z => "zbutton".into(),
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

/// Popup choices for the Settings window: Any Gamepad, connected pads, and the
/// saved pad when it is currently unavailable.
pub fn gamepad_choices(
    gilrs: Option<&Gilrs>,
    saved: Option<&GamepadPreference>,
) -> Vec<GamepadChoice> {
    let mut choices = vec![GamepadChoice {
        label: "Any Gamepad".to_string(),
        preference: None,
    }];
    let mut labels: HashMap<String, usize> = HashMap::new();
    let mut saved_found = false;
    if let Some(gilrs) = gilrs {
        for (_id, pad) in gilrs.gamepads() {
            let name = pad.name().to_string();
            let count = labels.entry(name.clone()).or_insert(0);
            *count += 1;
            let label = if *count == 1 {
                name.clone()
            } else {
                format!("{name} ({count})")
            };
            if saved.is_some_and(|saved| saved.matches(pad.uuid(), &name)) {
                saved_found = true;
            }
            choices.push(GamepadChoice {
                label,
                preference: Some(GamepadPreference::from_bytes(pad.uuid(), &name)),
            });
        }
    }
    if let Some(saved) = saved {
        if !saved_found {
            choices.push(GamepadChoice {
                label: format!("{} (Unavailable)", saved.name),
                preference: Some(saved.clone()),
            });
        }
    }
    choices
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
