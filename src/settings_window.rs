//! Native macOS Settings window (AppKit). This file is only compiled on macOS.
//!
//! The window is a single auto-saving pane: every control sends a
//! `UserEvent::PreferencesChanged` immediately and there are no OK/Cancel
//! buttons, following Apple's guidelines. `App` is the single mutation path.

use std::cell::{OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSButton, NSControlStateValueOff, NSControlStateValueOn,
    NSFont, NSGridCellPlacement, NSGridView, NSLayoutConstraint, NSPopUpButton, NSSlider,
    NSStackView, NSTextAlignment, NSTextField, NSView, NSWindow, NSWindowDelegate,
    NSWindowStyleMask,
};
use objc2_foundation::{
    ns_string, MainThreadMarker, NSArray, NSNotification, NSObject, NSObjectProtocol, NSPoint,
    NSRange, NSRect, NSSize, NSString,
};
use winit::event_loop::EventLoopProxy;

use std::sync::Arc;

use crate::i18n::{LanguageChoice, LanguagePreference, LocaleData};
use crate::menu::UserEvent;
use crate::paper::PaperStyle;
use crate::preferences::{EditorTextSize, GamepadChoice, Preferences, PreferencesChange};

const CONTENT_WIDTH: f64 = 480.0;
const CONTENT_HEIGHT: f64 = 300.0;
const MARGIN: f64 = 20.0;
const ROW_SPACING: f64 = 10.0;
const POPUP_WIDTH: f64 = 260.0;
const SLIDER_WIDTH: f64 = 200.0;
const ROWS: isize = 9;
const FOOTNOTE_ROW: isize = 8;

pub struct SettingsSnapshot {
    pub paper: PaperStyle,
    pub preferences: Preferences,
    pub gamepads: Vec<GamepadChoice>,
    pub audio_outputs: Vec<String>,
    pub ui_locale: Arc<LocaleData>,
    pub languages: Vec<LanguageChoice>,
}

/// Ivars shared with the Objective-C action methods. The window and controls
/// are filled in right after the controller is allocated.
#[derive(Default)]
struct SettingsIvars {
    proxy: Option<EventLoopProxy<UserEvent>>,
    window: OnceCell<Retained<NSWindow>>,
    language: OnceCell<Retained<NSPopUpButton>>,
    language_choices: RefCell<Vec<LanguageChoice>>,
    labels: RefCell<Vec<(&'static str, Retained<NSTextField>)>>,
    footnote: OnceCell<Retained<NSTextField>>,
    paper: OnceCell<Retained<NSPopUpButton>>,
    gamepad: OnceCell<Retained<NSPopUpButton>>,
    audio: OnceCell<Retained<NSPopUpButton>>,
    text_size: OnceCell<Retained<NSPopUpButton>>,
    background: OnceCell<Retained<NSButton>>,
    music: OnceCell<Retained<NSSlider>>,
    music_label: OnceCell<Retained<NSTextField>>,
    sfx: OnceCell<Retained<NSSlider>>,
    sfx_label: OnceCell<Retained<NSTextField>>,
    gamepad_choices: RefCell<Vec<GamepadChoice>>,
    audio_choices: RefCell<Vec<Option<String>>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the controller does
    // not implement Drop (its ivars are released by the generated class).
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = SettingsIvars]
    struct SettingsController;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for SettingsController {}

    // SAFETY: NSWindowDelegate has no safety requirements.
    unsafe impl NSWindowDelegate for SettingsController {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            self.send_event(UserEvent::SettingsClosed);
        }
    }

    impl SettingsController {
        #[unsafe(method(paperChanged:))]
        fn paper_changed(&self, _sender: &AnyObject) {
            let Some(index) = self.selected_index(&self.ivars().paper) else {
                return;
            };
            if let Some(style) = PaperStyle::ALL.get(index) {
                self.send_change(PreferencesChange::Paper(*style));
            }
        }

        #[unsafe(method(gamepadChanged:))]
        fn gamepad_changed(&self, _sender: &AnyObject) {
            let Some(index) = self.selected_index(&self.ivars().gamepad) else {
                return;
            };
            let choices = self.ivars().gamepad_choices.borrow();
            let preference = if index == 0 {
                None
            } else {
                choices
                    .get(index - 1)
                    .and_then(|choice| choice.preference.clone())
            };
            drop(choices);
            self.send_change(PreferencesChange::Gamepad(preference));
        }

        #[unsafe(method(audioChanged:))]
        fn audio_changed(&self, _sender: &AnyObject) {
            let Some(index) = self.selected_index(&self.ivars().audio) else {
                return;
            };
            let device = self
                .ivars()
                .audio_choices
                .borrow()
                .get(index)
                .cloned()
                .flatten();
            self.send_change(PreferencesChange::AudioOutput(device));
        }

        #[unsafe(method(textSizeChanged:))]
        fn text_size_changed(&self, _sender: &AnyObject) {
            let Some(index) = self.selected_index(&self.ivars().text_size) else {
                return;
            };
            if let Some(size) = EditorTextSize::ALL.get(index) {
                self.send_change(PreferencesChange::EditorTextSize(*size));
            }
        }

        #[unsafe(method(backgroundChanged:))]
        fn background_changed(&self, _sender: &AnyObject) {
            let enabled = self
                .ivars()
                .background
                .get()
                .is_some_and(|check| check.state() == NSControlStateValueOn);
            self.send_change(PreferencesChange::BackgroundWindows(enabled));
        }

        #[unsafe(method(musicChanged:))]
        fn music_changed(&self, _sender: &AnyObject) {
            let Some(slider) = self.ivars().music.get() else {
                return;
            };
            let volume = slider.doubleValue() as f32;
            update_percent(&self.ivars().music_label, volume);
            self.send_change(PreferencesChange::MusicVolume(volume));
        }

        #[unsafe(method(sfxChanged:))]
        fn sfx_changed(&self, _sender: &AnyObject) {
            let Some(slider) = self.ivars().sfx.get() else {
                return;
            };
            let volume = slider.doubleValue() as f32;
            update_percent(&self.ivars().sfx_label, volume);
            self.send_change(PreferencesChange::SfxVolume(volume));
        }

        #[unsafe(method(languageChanged:))]
        fn language_changed(&self, _sender: &AnyObject) {
            let Some(index) = self.selected_index(&self.ivars().language) else {
                return;
            };
            let preference =
                language_preference_for_index(&self.ivars().language_choices.borrow(), index);
            self.send_change(PreferencesChange::Language(preference));
        }
    }
);

impl SettingsController {
    fn new(
        mtm: MainThreadMarker,
        proxy: EventLoopProxy<UserEvent>,
        snapshot: &SettingsSnapshot,
    ) -> Retained<Self> {
        let ivars = SettingsIvars {
            proxy: Some(proxy),
            ..Default::default()
        };
        let this = Self::alloc(mtm).set_ivars(ivars);
        // SAFETY: the signature of NSObject's init method is correct.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };

        let window = build_window(&this, snapshot);
        let _ = this.ivars().window.set(window);
        this
    }

    fn show(&self, snapshot: &SettingsSnapshot) {
        self.refresh(snapshot);
        if let Some(window) = self.ivars().window.get() {
            window.makeKeyAndOrderFront(None);
        }
    }

    fn close(&self) {
        if let Some(window) = self.ivars().window.get() {
            window.performClose(None);
        }
    }

    fn window_is_key(&self) -> bool {
        self.ivars()
            .window
            .get()
            .is_some_and(|window| window.isKeyWindow())
    }

    fn shutdown(&self) {
        if let Some(window) = self.ivars().window.get() {
            window.setDelegate(None);
            window.orderOut(None);
        }
    }

    fn send_event(&self, event: UserEvent) {
        if let Some(proxy) = &self.ivars().proxy {
            let _ = proxy.send_event(event);
        }
    }

    fn send_change(&self, change: PreferencesChange) {
        self.send_event(UserEvent::PreferencesChanged(change));
    }

    fn selected_index(&self, popup: &OnceCell<Retained<NSPopUpButton>>) -> Option<usize> {
        let index = popup.get()?.indexOfSelectedItem();
        (index >= 0).then_some(index as usize)
    }

    /// Rebuild the dynamic popups and reset every control to the current
    /// values. Programmatic selection does not trigger actions.
    fn refresh(&self, snapshot: &SettingsSnapshot) {
        let preferences = &snapshot.preferences;
        let locale = &snapshot.ui_locale;

        if let Some(window) = self.ivars().window.get() {
            window.setTitle(&NSString::from_str(&locale.app_text("settings.title")));
        }
        for (key, label) in self.ivars().labels.borrow().iter() {
            label.setStringValue(&NSString::from_str(&locale.app_text(key)));
        }
        if let Some(check) = self.ivars().background.get() {
            check.setTitle(&NSString::from_str(&locale.app_text("settings.background")));
            check.setState(if preferences.background_windows {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
        }
        if let Some(footnote) = self.ivars().footnote.get() {
            footnote.setStringValue(&NSString::from_str(&locale.app_text("settings.footnote")));
        }

        if let Some(popup) = self.ivars().language.get() {
            popup.removeAllItems();
            for choice in &snapshot.languages {
                let label = if choice.code.is_none() {
                    locale.app_text("settings.system_default")
                } else if choice.available {
                    choice.name.clone()
                } else {
                    format!(
                        "{} ({})",
                        choice.name.trim_end_matches(" (Unavailable)"),
                        locale.app_text("settings.unavailable")
                    )
                };
                popup.addItemWithTitle(&NSString::from_str(&label));
            }
            let selected = match &preferences.language {
                LanguagePreference::System => 0,
                LanguagePreference::Code(code) => snapshot
                    .languages
                    .iter()
                    .position(|choice| choice.code.as_deref() == Some(code.as_str()))
                    .unwrap_or(0),
            };
            popup.selectItemAtIndex(selected as isize);
            *self.ivars().language_choices.borrow_mut() = snapshot.languages.clone();
        }

        if let Some(popup) = self.ivars().paper.get() {
            popup.removeAllItems();
            for style in PaperStyle::ALL {
                popup.addItemWithTitle(&NSString::from_str(&paper_text(style, locale)));
            }
            let index = PaperStyle::ALL
                .iter()
                .position(|style| *style == snapshot.paper)
                .unwrap_or(0);
            popup.selectItemAtIndex(index as isize);
        }

        if let Some(popup) = self.ivars().gamepad.get() {
            popup.removeAllItems();
            let unavailable = format!("({})", locale.app_text("settings.unavailable"));
            for (index, choice) in snapshot.gamepads.iter().enumerate() {
                let label = if index == 0 {
                    locale.app_text("settings.any_gamepad")
                } else {
                    choice.label.replace("(Unavailable)", unavailable.as_str())
                };
                popup.addItemWithTitle(&NSString::from_str(&label));
            }
            let index = snapshot
                .gamepads
                .iter()
                .position(|choice| choice.preference == preferences.gamepad)
                .unwrap_or(0);
            popup.selectItemAtIndex(index as isize);
            *self.ivars().gamepad_choices.borrow_mut() = snapshot.gamepads.clone();
        }

        if let Some(popup) = self.ivars().audio.get() {
            let mut entries: Vec<Option<String>> = vec![None];
            for name in &snapshot.audio_outputs {
                if !entries
                    .iter()
                    .any(|entry| entry.as_deref() == Some(name.as_str()))
                {
                    entries.push(Some(name.clone()));
                }
            }
            if let Some(saved) = &preferences.audio_output {
                if !entries
                    .iter()
                    .any(|entry| entry.as_deref() == Some(saved.as_str()))
                {
                    entries.push(Some(saved.clone()));
                }
            }

            popup.removeAllItems();
            for (index, entry) in entries.iter().enumerate() {
                let label = match entry {
                    None => locale.app_text("settings.system_audio"),
                    Some(name) => {
                        let available = snapshot.audio_outputs.iter().any(|item| item == name);
                        if index > 0 && !available {
                            format!("{name} ({})", locale.app_text("settings.unavailable"))
                        } else {
                            name.clone()
                        }
                    }
                };
                popup.addItemWithTitle(&NSString::from_str(&label));
            }
            let selected = entries
                .iter()
                .position(|entry| *entry == preferences.audio_output)
                .unwrap_or(0);
            popup.selectItemAtIndex(selected as isize);
            *self.ivars().audio_choices.borrow_mut() = entries;
        }

        if let Some(popup) = self.ivars().text_size.get() {
            popup.removeAllItems();
            for size in EditorTextSize::ALL {
                popup.addItemWithTitle(&NSString::from_str(&text_size_text(size, locale)));
            }
            let index = EditorTextSize::ALL
                .iter()
                .position(|size| *size == preferences.editor_text_size)
                .unwrap_or(1);
            popup.selectItemAtIndex(index as isize);
        }

        if let Some(slider) = self.ivars().music.get() {
            slider.setDoubleValue(preferences.music_volume as f64);
            update_percent(&self.ivars().music_label, preferences.music_volume);
        }
        if let Some(slider) = self.ivars().sfx.get() {
            slider.setDoubleValue(preferences.sfx_volume as f64);
            update_percent(&self.ivars().sfx_label, preferences.sfx_volume);
        }
    }
}

fn paper_text(style: PaperStyle, locale: &LocaleData) -> String {
    let key = match style {
        PaperStyle::Subtle => "settings.paper_subtle",
        PaperStyle::Parchment => "settings.paper_parchment",
        PaperStyle::None => "settings.paper_none",
    };
    locale.app_text(key)
}

fn text_size_text(size: EditorTextSize, locale: &LocaleData) -> String {
    let key = match size {
        EditorTextSize::Small => "settings.text_small",
        EditorTextSize::Medium => "settings.text_medium",
        EditorTextSize::Large => "settings.text_large",
    };
    locale.app_text(key)
}

fn language_preference_for_index(choices: &[LanguageChoice], index: usize) -> LanguagePreference {
    choices
        .get(index)
        .and_then(|choice| choice.code.clone())
        .map(LanguagePreference::Code)
        .unwrap_or(LanguagePreference::System)
}

pub struct SettingsWindow {
    controller: Retained<SettingsController>,
}

impl SettingsWindow {
    pub fn new(
        marker: MainThreadMarker,
        proxy: EventLoopProxy<UserEvent>,
        snapshot: &SettingsSnapshot,
    ) -> Self {
        Self {
            controller: SettingsController::new(marker, proxy, snapshot),
        }
    }

    pub fn show(&self, snapshot: &SettingsSnapshot) {
        self.controller.show(snapshot);
    }

    pub fn close(&self) {
        self.controller.close();
    }

    pub fn is_key(&self) -> bool {
        self.controller.window_is_key()
    }

    pub fn shutdown(self) {
        self.controller.shutdown();
    }
}

pub fn application_is_active() -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return true;
    };
    NSApplication::sharedApplication(mtm).isActive()
}

fn build_window(
    controller: &SettingsController,
    snapshot: &SettingsSnapshot,
) -> Retained<NSWindow> {
    let mtm = controller.mtm();
    let target: &AnyObject = controller.as_super();
    // SAFETY: NSWindow's designated initializer; the window is kept alive by
    // the controller and released manually, so it must not auto-release.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(CONTENT_WIDTH, CONTENT_HEIGHT),
            ),
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: the window is owned by the controller for the app's lifetime.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str(
        &snapshot.ui_locale.app_text("settings.title"),
    ));
    window.setDelegate(Some(ProtocolObject::from_ref(controller)));

    let content = window
        .contentView()
        .expect("a settings window must have a content view");

    let grid = NSGridView::gridViewWithNumberOfColumns_rows(2, ROWS, mtm);
    grid.setRowSpacing(ROW_SPACING);
    grid.setColumnSpacing(14.0);
    grid.columnAtIndex(0)
        .setXPlacement(NSGridCellPlacement::Trailing);
    grid.columnAtIndex(1)
        .setXPlacement(NSGridCellPlacement::Leading);
    grid.setTranslatesAutoresizingMaskIntoConstraints(false);

    let controls = build_controls(target, mtm);
    let volume = build_volume_rows(target, mtm);
    let mut labels: Vec<(&'static str, Retained<NSTextField>)> = Vec::new();

    // Row 0: UI language.
    labels.push(("settings.language", field_label("", mtm)));
    set_cell(&grid, 0, 0, &labels.last().unwrap().1);
    set_cell(&grid, 1, 0, &controls.language);
    // Row 1: paper texture.
    labels.push(("settings.paper", field_label("", mtm)));
    set_cell(&grid, 0, 1, &labels.last().unwrap().1);
    set_cell(&grid, 1, 1, &controls.paper);
    // Row 2: gamepad.
    labels.push(("settings.gamepad", field_label("", mtm)));
    set_cell(&grid, 0, 2, &labels.last().unwrap().1);
    set_cell(&grid, 1, 2, &controls.gamepad);
    // Row 3: audio output.
    labels.push(("settings.audio_output", field_label("", mtm)));
    set_cell(&grid, 0, 3, &labels.last().unwrap().1);
    set_cell(&grid, 1, 3, &controls.audio);
    // Row 4: editor text size.
    labels.push(("settings.editor_text_size", field_label("", mtm)));
    set_cell(&grid, 0, 4, &labels.last().unwrap().1);
    set_cell(&grid, 1, 4, &controls.text_size);
    // Row 5: background windows.
    set_cell(&grid, 1, 5, &controls.background);
    // Rows 6 and 7: master volumes.
    labels.push(("settings.music", field_label("", mtm)));
    set_cell(&grid, 0, 6, &labels.last().unwrap().1);
    set_cell(
        &grid,
        1,
        6,
        &volume_stack(&volume.music, &volume.music_label, mtm),
    );
    labels.push(("settings.sound_effects", field_label("", mtm)));
    set_cell(&grid, 0, 7, &labels.last().unwrap().1);
    set_cell(
        &grid,
        1,
        7,
        &volume_stack(&volume.sfx, &volume.sfx_label, mtm),
    );

    // Row 8: footnote spanning both columns.
    let footnote = NSTextField::labelWithString(
        &NSString::from_str(&snapshot.ui_locale.app_text("settings.footnote")),
        mtm,
    );
    footnote.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    footnote.setTextColor(Some(&objc2_app_kit::NSColor::secondaryLabelColor()));
    set_cell(&grid, 0, FOOTNOTE_ROW, &footnote);
    grid.mergeCellsInHorizontalRange_verticalRange(
        NSRange::new(0, 2),
        NSRange::new(FOOTNOTE_ROW as usize, 1),
    );
    grid.cellAtColumnIndex_rowIndex(0, FOOTNOTE_ROW)
        .setXPlacement(NSGridCellPlacement::Leading);

    content.addSubview(&grid);

    // The grid is centered at its intrinsic width; stretching it would push the
    // labels far from the controls.
    let center = grid
        .centerXAnchor()
        .constraintEqualToAnchor(&content.centerXAnchor());
    let top = grid
        .topAnchor()
        .constraintEqualToAnchor_constant(&content.topAnchor(), MARGIN);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*center, &*top]));

    let _ = controller.ivars().language.set(controls.language);
    let _ = controller.ivars().paper.set(controls.paper);
    let _ = controller.ivars().gamepad.set(controls.gamepad);
    let _ = controller.ivars().audio.set(controls.audio);
    let _ = controller.ivars().text_size.set(controls.text_size);
    let _ = controller.ivars().background.set(controls.background);
    let _ = controller.ivars().music.set(volume.music);
    let _ = controller.ivars().music_label.set(volume.music_label);
    let _ = controller.ivars().sfx.set(volume.sfx);
    let _ = controller.ivars().sfx_label.set(volume.sfx_label);
    let _ = controller.ivars().footnote.set(footnote);
    *controller.ivars().labels.borrow_mut() = labels;

    window.center();
    window
}

/// Popups and the checkbox laid out in the settings grid.
struct Controls {
    language: Retained<NSPopUpButton>,
    paper: Retained<NSPopUpButton>,
    gamepad: Retained<NSPopUpButton>,
    audio: Retained<NSPopUpButton>,
    text_size: Retained<NSPopUpButton>,
    background: Retained<NSButton>,
}

/// The two master-volume sliders and their percent labels.
struct VolumeRows {
    music: Retained<NSSlider>,
    music_label: Retained<NSTextField>,
    sfx: Retained<NSSlider>,
    sfx_label: Retained<NSTextField>,
}

fn build_controls(target: &AnyObject, mtm: MainThreadMarker) -> Controls {
    let language = popup(target, sel!(languageChanged:), mtm);
    let paper = popup(target, sel!(paperChanged:), mtm);
    let gamepad = popup(target, sel!(gamepadChanged:), mtm);
    let audio = popup(target, sel!(audioChanged:), mtm);
    let text_size = popup(target, sel!(textSizeChanged:), mtm);
    // SAFETY: the target outlives the button and the selector is implemented.
    let background = unsafe {
        NSButton::checkboxWithTitle_target_action(
            ns_string!("Keep running when unfocused"),
            Some(target),
            Some(sel!(backgroundChanged:)),
            mtm,
        )
    };
    Controls {
        language,
        paper,
        gamepad,
        audio,
        text_size,
        background,
    }
}

fn build_volume_rows(target: &AnyObject, mtm: MainThreadMarker) -> VolumeRows {
    VolumeRows {
        music: volume_slider(target, sel!(musicChanged:), mtm),
        music_label: percent_label(mtm),
        sfx: volume_slider(target, sel!(sfxChanged:), mtm),
        sfx_label: percent_label(mtm),
    }
}

fn volume_stack(
    slider: &NSSlider,
    label: &NSTextField,
    mtm: MainThreadMarker,
) -> Retained<NSStackView> {
    let views: &[&NSView] = &[slider, label];
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setSpacing(8.0);
    stack
}

fn volume_slider(target: &AnyObject, action: Sel, mtm: MainThreadMarker) -> Retained<NSSlider> {
    // SAFETY: the target outlives the slider and the selector is implemented.
    let slider = unsafe {
        NSSlider::sliderWithValue_minValue_maxValue_target_action(
            1.0,
            0.0,
            1.0,
            Some(target),
            Some(action),
            mtm,
        )
    };
    slider.setContinuous(true);
    let width = slider.widthAnchor().constraintEqualToConstant(SLIDER_WIDTH);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*width]));
    slider
}

fn percent_label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(ns_string!("100%"), mtm);
    label.setAlignment(NSTextAlignment::Right);
    let width = label
        .widthAnchor()
        .constraintGreaterThanOrEqualToConstant(42.0);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*width]));
    label
}

fn popup(target: &AnyObject, action: Sel, mtm: MainThreadMarker) -> Retained<NSPopUpButton> {
    let popup = NSPopUpButton::initWithFrame_pullsDown(
        NSPopUpButton::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(POPUP_WIDTH, 25.0)),
        false,
    );
    // SAFETY: the target outlives the popup and the selector is implemented.
    unsafe {
        popup.setTarget(Some(target));
        popup.setAction(Some(action));
    }
    let width = popup
        .widthAnchor()
        .constraintGreaterThanOrEqualToConstant(POPUP_WIDTH);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*width]));
    popup
}

fn field_label(text: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    label.setAlignment(NSTextAlignment::Right);
    label
}

fn set_cell(grid: &NSGridView, column: isize, row: isize, view: &NSView) {
    grid.cellAtColumnIndex_rowIndex(column, row)
        .setContentView(Some(view));
}

fn update_percent(cell: &OnceCell<Retained<NSTextField>>, volume: f32) {
    if let Some(label) = cell.get() {
        let percent = (volume.clamp(0.0, 1.0) * 100.0).round() as i32;
        label.setStringValue(&NSString::from_str(&format!("{percent}%")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_index_matches_the_displayed_choices() {
        let choices = vec![
            LanguageChoice::system(),
            LanguageChoice {
                code: Some("en".into()),
                name: "English".into(),
                available: true,
            },
            LanguageChoice {
                code: Some("fr_CA".into()),
                name: "Français (Canada)".into(),
                available: true,
            },
        ];
        assert_eq!(
            language_preference_for_index(&choices, 0),
            LanguagePreference::System
        );
        assert_eq!(
            language_preference_for_index(&choices, 1),
            LanguagePreference::Code("en".into())
        );
        assert_eq!(
            language_preference_for_index(&choices, 2),
            LanguagePreference::Code("fr_CA".into())
        );
    }
}
