#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod audio;
mod brush;
mod bundled;
mod canvas;
#[cfg(target_os = "macos")]
mod color_palette;
#[cfg(not(target_os = "macos"))]
mod color_palette_view;
#[cfg(target_os = "macos")]
mod color_picker;
mod colors;
mod config;
mod cram;
mod crapp;
mod crayon_lang;
mod cursor;
mod editor;
mod editor_state;
mod emoji;
mod file_ops;
mod folder_access;
mod hash;
mod help;
mod i18n;
mod input;
mod insert;
mod lang_spec;
mod lua_api;
mod manual;
#[cfg(target_os = "macos")]
mod manual_window;
#[cfg(target_os = "macos")]
mod markdown;
mod menu;
#[cfg(target_os = "macos")]
mod open_events;
mod output;
mod pacing;
mod page;
mod paper;
mod preferences;
mod project_run;
mod render;
mod settings;
#[cfg(not(target_os = "macos"))]
mod settings_view;
#[cfg(target_os = "macos")]
mod settings_window;
mod shader;
#[cfg(target_os = "macos")]
mod share;
mod storage;
mod text;
#[cfg(any(target_os = "windows", target_os = "linux"))]
mod tray;
#[cfg(not(target_os = "macos"))]
mod viewer;
mod watchdog;
mod welcome;
mod welcome_layout;
mod welcome_view;

use std::collections::HashMap;
#[cfg(all(not(target_os = "windows"), not(unix)))]
use std::io::IsTerminal;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use audio::AudioEngine;
use clap::Parser;
use editor::Language;
use i18n::{resolve_ui_locale, LocaleData, LocaleRegistry};
use menu::{AppAction, MenuManager, UserEvent};
use output::Output;
use paper::PaperStyle;
use preferences::{Preferences, PreferencesChange};
use render::{GpuContext, State};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// Command-line interface.
#[derive(Parser)]
#[command(
    name = "crayon",
    version,
    about = "Draw crayon-style pictures on textured paper with Lua or .crayon scripts."
)]
struct Cli {
    /// Script to run (.lua or .crayon). Without one, the editor opens on the
    /// back of the page.
    #[arg(value_name = "SCRIPT")]
    script: Option<String>,

    /// Paper style override: subtle, parchment, or none. Omitted uses the
    /// saved preference (default subtle).
    #[arg(long, value_enum)]
    paper: Option<PaperStyle>,
    /// UI language for this launch (for example fr). Scripts use their own
    /// `-- version` and `-- translate` header comments.
    #[arg(long, value_name = "CODE")]
    locale: Option<String>,

    /// Transpile a .crayon file to Lua and exit without opening a window.
    #[arg(
        long = "crayon-to-lua",
        value_names = ["SOURCE", "DESTINATION"],
        num_args = 2,
        conflicts_with = "script"
    )]
    crayon_to_lua: Option<Vec<String>>,

    /// Package a `.crapp` source directory (manifest.toml + files) into a
    /// container and exit. Used to build bundled projects.
    #[arg(
        long = "pack-crapp",
        value_names = ["SOURCE_DIR", "DESTINATION"],
        num_args = 2,
        conflicts_with_all = ["script", "crayon_to_lua"]
    )]
    pack_crapp: Option<Vec<String>>,
}

fn pack_crapp(source: &str, destination: &str) -> Result<(), String> {
    let loaded = crate::crapp::load_project_dir(std::path::Path::new(source))
        .map_err(|error| error.to_string())?;
    let bytes = loaded
        .project
        .to_bytes()
        .map_err(|error| error.to_string())?;
    crate::crapp::write_atomic(std::path::Path::new(destination), &bytes)
        .map_err(|error| error.to_string())
}

/// Transpile `source` and write the Lua to `destination`.
fn crayon_to_lua(source: &str, destination: &str) -> Result<(), String> {
    let src =
        std::fs::read_to_string(source).map_err(|e| format!("cannot read '{source}': {e}"))?;
    let user_locales = crate::storage::locales_dir();
    let locales = LocaleRegistry::load(user_locales.as_deref());
    let mut lua = crate::crayon_lang::transpile(&src, &locales, None)
        .map_err(|error| format!("{source}:{}: {}", error.line, error.message))?
        .lua_with_name_header();
    if !lua.ends_with('\n') {
        lua.push('\n');
    }
    std::fs::write(destination, lua).map_err(|e| format!("cannot write '{destination}': {e}"))?;
    Ok(())
}

fn key_name(k: &Key, phys: &winit::keyboard::PhysicalKey) -> Option<String> {
    if let winit::keyboard::PhysicalKey::Code(code) = phys {
        use winit::keyboard::KeyCode;
        match code {
            KeyCode::Digit0 => return Some("0".into()),
            KeyCode::Digit1 => return Some("1".into()),
            KeyCode::Digit2 => return Some("2".into()),
            KeyCode::Digit3 => return Some("3".into()),
            KeyCode::Digit4 => return Some("4".into()),
            KeyCode::Digit5 => return Some("5".into()),
            KeyCode::Digit6 => return Some("6".into()),
            KeyCode::Digit7 => return Some("7".into()),
            KeyCode::Digit8 => return Some("8".into()),
            KeyCode::Digit9 => return Some("9".into()),
            KeyCode::KeyA => return Some("a".into()),
            KeyCode::KeyB => return Some("b".into()),
            KeyCode::KeyC => return Some("c".into()),
            KeyCode::KeyD => return Some("d".into()),
            KeyCode::KeyE => return Some("e".into()),
            KeyCode::KeyF => return Some("f".into()),
            KeyCode::KeyG => return Some("g".into()),
            KeyCode::KeyH => return Some("h".into()),
            KeyCode::KeyI => return Some("i".into()),
            KeyCode::KeyJ => return Some("j".into()),
            KeyCode::KeyK => return Some("k".into()),
            KeyCode::KeyL => return Some("l".into()),
            KeyCode::KeyM => return Some("m".into()),
            KeyCode::KeyN => return Some("n".into()),
            KeyCode::KeyO => return Some("o".into()),
            KeyCode::KeyP => return Some("p".into()),
            KeyCode::KeyQ => return Some("q".into()),
            KeyCode::KeyR => return Some("r".into()),
            KeyCode::KeyS => return Some("s".into()),
            KeyCode::KeyT => return Some("t".into()),
            KeyCode::KeyU => return Some("u".into()),
            KeyCode::KeyV => return Some("v".into()),
            KeyCode::KeyW => return Some("w".into()),
            KeyCode::KeyX => return Some("x".into()),
            KeyCode::KeyY => return Some("y".into()),
            KeyCode::KeyZ => return Some("z".into()),
            _ => {}
        }
    }
    Some(match k {
        Key::Named(NamedKey::ArrowLeft) => "left".into(),
        Key::Named(NamedKey::ArrowRight) => "right".into(),
        Key::Named(NamedKey::ArrowUp) => "up".into(),
        Key::Named(NamedKey::ArrowDown) => "down".into(),
        Key::Named(NamedKey::Space) => "space".into(),
        Key::Named(NamedKey::Enter) => "enter".into(),
        Key::Named(NamedKey::Escape) => "escape".into(),
        Key::Named(NamedKey::Tab) => "tab".into(),
        Key::Named(NamedKey::Backspace) => "backspace".into(),
        Key::Named(NamedKey::Shift) => "shift".into(),
        Key::Named(NamedKey::Control) => "ctrl".into(),
        Key::Named(NamedKey::Alt) => "alt".into(),
        Key::Character(s) => s.to_lowercase(),
        _ => return None,
    })
}

fn mouse_name(b: MouseButton) -> Option<&'static str> {
    match b {
        MouseButton::Left => Some("left"),
        MouseButton::Right => Some("right"),
        MouseButton::Middle => Some("middle"),
        _ => None,
    }
}

/// Pick a logical window size that displays the physical canvas at a decent
/// size: 1:1 when it fits, enlarged to the minimum when tiny, and shrunk to
/// the monitor when huge. The canvas aspect ratio is preserved.
fn initial_window_size(
    canvas_w: u32,
    canvas_h: u32,
    scale: f64,
    monitor: Option<(f64, f64)>,
) -> (f64, f64) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let base_w = canvas_w.max(1) as f64 / scale;
    let base_h = canvas_h.max(1) as f64 / scale;

    // Grow only enough to reach the minimum usable window.
    let grow = (config::MIN_WINDOW_WIDTH as f64 / base_w)
        .max(config::MIN_WINDOW_HEIGHT as f64 / base_h)
        .max(1.0);

    // Shrink only enough to fit inside the monitor's usable area.
    let fit = monitor
        .map(|(mw, mh)| {
            (mw * config::MAX_WINDOW_SCREEN_FRACTION / base_w)
                .min(mh * config::MAX_WINDOW_SCREEN_FRACTION / base_h)
        })
        .unwrap_or(f64::INFINITY);

    // On a monitor smaller than the minimum, fitting wins.
    let factor = grow.min(fit).max(0.1);
    (base_w * factor, base_h * factor)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProjectOpenMode {
    Edit,
    /// Open the editor with Application Details visible.
    EditManifest,
    Run,
}

impl ProjectOpenMode {
    fn surface(self) -> crate::crapp::session::ProjectSurface {
        match self {
            ProjectOpenMode::EditManifest => crate::crapp::session::ProjectSurface::Details,
            _ => crate::crapp::session::ProjectSurface::Files,
        }
    }

    fn starts_back(self) -> bool {
        !matches!(self, ProjectOpenMode::Run)
    }
}

#[derive(Clone)]
struct WindowSpec {
    file: Option<String>,
    project: Option<render::ProjectSpec>,
    new_language: Option<Language>,
    start_back: bool,
    focus: bool,
    print_help: bool,
    reusable: bool,
}

struct App {
    windows: HashMap<WindowId, State>,
    order: Vec<WindowId>,
    focused: Option<WindowId>,
    last_focused: Option<WindowId>,
    /// Window whose music was paused because it lost focus (same-window
    /// refocus resumes it; a different window clears it like before).
    paused_music_window: Option<WindowId>,
    /// macOS: the window whose menu root currently owns the app's menu bar;
    /// `None` while the fallback (welcome/no-window) menu owns it.
    installed_menu: Option<WindowId>,
    fallback_menu: Option<MenuManager>,
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    tray: Option<crate::tray::Tray>,
    #[cfg(not(target_os = "macos"))]
    viewer: Option<crate::viewer::Viewer>,
    #[cfg(not(target_os = "macos"))]
    settings: Option<crate::settings_view::SettingsView>,
    #[cfg(not(target_os = "macos"))]
    color_palette: Option<crate::color_palette_view::ColorPaletteView>,
    welcome_view: Option<welcome_view::WelcomeView>,
    next_key: u64,
    bootstrapped: bool,
    initial_file: Option<String>,
    interactive: bool,
    startup_file: Option<(String, Instant)>,
    pristine: Option<WindowId>,
    gpu: Option<Rc<GpuContext>>,
    audio: Rc<AudioEngine>,
    gamepads: Option<gilrs::Gilrs>,
    paper: PaperStyle,
    locales: Arc<LocaleRegistry>,
    ui_locale: Arc<LocaleData>,
    preferences: Preferences,
    preferences_save_deadline: Option<Instant>,
    startup_warning: Option<String>,
    app_was_active: bool,
    proxy: EventLoopProxy<UserEvent>,
    #[cfg(target_os = "macos")]
    settings_window: Option<settings_window::SettingsWindow>,
    #[cfg(target_os = "macos")]
    manual_window: Option<manual_window::ManualWindow>,
    #[cfg(target_os = "macos")]
    reference_window: Option<manual_window::ManualWindow>,
    #[cfg(target_os = "macos")]
    color_picker: Option<color_picker::ColorPickerWindow>,
    #[cfg(target_os = "macos")]
    color_palette: Option<color_palette::ColorPaletteWindow>,
    #[cfg(target_os = "macos")]
    color_target: Option<u64>,
    #[cfg(target_os = "macos")]
    share_picker: Option<share::SharePicker>,
    #[cfg(target_os = "macos")]
    pending_share: Option<std::path::PathBuf>,
    /// The `.cram` archive behind the current share sheet, removed when the
    /// next share replaces it.
    #[cfg(target_os = "macos")]
    share_archive: Option<std::path::PathBuf>,
    pending_stdin: Vec<String>,
    quitting: bool,
}

fn same_file(a: &str, b: &str) -> bool {
    crate::file_ops::same_file(std::path::Path::new(a), std::path::Path::new(b))
}

impl App {
    fn window_by_key(&self, key: u64) -> Option<WindowId> {
        self.windows
            .iter()
            .find_map(|(id, state)| (state.key == key).then_some(*id))
    }

    fn window_with_path(&self, path: &std::path::Path) -> Option<WindowId> {
        self.windows.iter().find_map(|(id, state)| {
            state
                .editor
                .path()
                .is_some_and(|open| crate::file_ops::same_file(std::path::Path::new(open), path))
                .then_some(*id)
        })
    }

    fn is_startup_duplicate(&self, path: &str) -> bool {
        matches!(
            &self.startup_file,
            Some((startup, at)) if same_file(startup, path) && at.elapsed() < Duration::from_secs(3)
        )
    }

    fn create_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        spec: WindowSpec,
    ) -> Option<WindowId> {
        self.close_welcome();
        let monitor = event_loop
            .primary_monitor()
            .or_else(|| event_loop.available_monitors().next());
        let scale = monitor.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
        let monitor_logical = monitor.as_ref().map(|m| {
            let s = m.scale_factor();
            (m.size().width as f64 / s, m.size().height as f64 / s)
        });
        let (win_w, win_h) = initial_window_size(
            config::DEFAULT_CANVAS_WIDTH,
            config::DEFAULT_CANVAS_HEIGHT,
            scale,
            monitor_logical,
        );
        let window = std::sync::Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title(config::WINDOW_TITLE)
                        .with_inner_size(winit::dpi::LogicalSize::new(win_w, win_h)),
                )
                .ok()?,
        );
        let gpu = self.ensure_gpu()?;
        let key = self.next_key;
        self.next_key += 1;
        let output = if self.interactive {
            Output::windowed()
        } else {
            Output::terminal()
        };
        let mut state = State::new(
            window.clone(),
            gpu,
            key,
            spec.file.clone(),
            spec.project.clone(),
            spec.new_language,
            self.paper,
            self.locales.clone(),
            self.ui_locale.clone(),
            output,
            spec.start_back,
            self.audio.clone(),
        );
        state.input.scale_factor.set(scale);
        state
            .input
            .screen_size
            .set(monitor_logical.unwrap_or((win_w, win_h)));
        state.input.focused.set(spec.focus);
        state
            .editor
            .set_text_size(self.preferences.editor_text_size);
        state
            .input
            .set_gamepad_preference(self.preferences.gamepad.clone());
        if spec.print_help {
            state.output.line(crate::help::help_text());
        }
        if let Some(warning) = self.startup_warning.take() {
            state.output.error(warning);
        }
        state.sync_window_title();

        let id = window.id();
        self.windows.insert(id, state);
        self.order.push(id);
        if spec.focus {
            self.focus_window(id);
        } else if let Some(state) = self.windows.get_mut(&id) {
            state.pause();
        }

        // `focus_window` installs through `on_focus_gained`; this also covers
        // `spec.focus == false` and reconciles whatever `close_welcome` left.
        #[cfg(target_os = "macos")]
        self.install_focused_menus();

        #[cfg(not(target_os = "macos"))]
        {
            if let Some(state) = self.windows.get(&id) {
                if let Err(error) = state.menu.borrow_mut().attach() {
                    state.output.error(error);
                }
            }
        }

        if spec.reusable && spec.file.is_none() && spec.new_language.is_none() && spec.start_back {
            self.pristine = Some(id);
        }
        if let Some(state) = self.windows.get(&id) {
            state.window.request_redraw();
        }
        Some(id)
    }

    fn focus_window(&mut self, id: WindowId) {
        if !self.windows.contains_key(&id) {
            return;
        }
        if self.focused != Some(id) {
            self.on_focus_gained(id);
        }
        if let Some(state) = self.windows.get(&id) {
            state.window.focus_window();
            state.window.request_redraw();
        }
    }

    fn on_focus_gained(&mut self, id: WindowId) {
        if self.focused == Some(id) || !self.windows.contains_key(&id) {
            return;
        }
        if let Some(previous) = self.focused {
            if let Some(state) = self.windows.get_mut(&previous) {
                state.pause();
            }
        }
        if !self.preferences.background_windows {
            if self.paused_music_window == Some(id) {
                // The same window is focused again (for example after the app
                // was deactivated): resume the song where it paused.
                self.audio.music_focus_gained();
            } else {
                // A different window takes focus: drop the previous window's
                // paused song instead of playing it in this one.
                self.audio.stop_all();
            }
            self.paused_music_window = None;
        }
        self.focused = Some(id);
        self.last_focused = Some(id);
        if let Some(position) = self.order.iter().position(|window| *window == id) {
            let window = self.order.remove(position);
            self.order.push(window);
        }
        if let Some(state) = self.windows.get_mut(&id) {
            state.resume();
            // The bundled games directory may have changed while another app
            // had focus; keep File > Games in sync with it.
            state.menu.borrow_mut().refresh_games();
            // Catch chmod/external deletes while unfocused.
            state.refresh_file_actions();
        }
        // The focused window owns the app's menu bar.
        #[cfg(target_os = "macos")]
        self.install_focused_menus();
    }

    fn on_focus_lost(&mut self, id: WindowId) {
        if self.focused != Some(id) {
            return;
        }
        if let Some(state) = self.windows.get_mut(&id) {
            state.pause();
        }
        self.focused = None;
        self.last_focused = Some(id);
        if !self.preferences.background_windows {
            // Pause the song rather than dropping it; refocusing this same
            // window resumes from the same position. Sound effects are still
            // stopped, as before.
            let paused = self.audio.music_focus_lost();
            self.audio.sound_stop(None);
            self.paused_music_window = if paused { Some(id) } else { None };
        }
        // Do not swap the menu here: switching windows produces lost -> gained
        // (gained installs the new root, and a late lost is ignored above),
        // while app deactivation or an auxiliary NSWindow becoming key must
        // keep the document's root.
    }

    #[cfg(target_os = "macos")]
    fn ensure_fallback_menu(&mut self) {
        if self.fallback_menu.is_some() {
            return;
        }
        let mut menu = MenuManager::new(None, 0);
        menu.set_locale(self.ui_locale.clone());
        if let Err(error) = menu.prepare() {
            eprintln!("{error}");
        }
        self.fallback_menu = Some(menu);
    }

    /// The menu root that should own the macOS menu bar: the focused (or last
    /// focused) document, or `None` for the fallback while the welcome screen
    /// — or no window at all — is key.
    #[cfg(target_os = "macos")]
    fn desired_menu_owner(&self) -> Option<WindowId> {
        if self.welcome_view.is_some() && self.focused.is_none() {
            return None;
        }
        self.focused
            .or(self.last_focused)
            .filter(|id| self.windows.contains_key(id))
    }

    /// Make exactly one menu root own the macOS menu bar.
    ///
    /// The platform has a single main menu, so a manager that merely believes
    /// it is attached can clear whichever root is displayed. Detach every
    /// non-owner explicitly, then force a re-init when anything was displaced.
    #[cfg(target_os = "macos")]
    fn install_focused_menus(&mut self) {
        let desired = self.desired_menu_owner();
        let mut displaced = false;

        for (id, state) in self.windows.iter_mut() {
            if Some(*id) == desired {
                continue;
            }
            let mut menu = state.menu.borrow_mut();
            if menu.is_attached() {
                menu.detach();
                displaced = true;
            }
        }
        if desired.is_some() {
            if let Some(fallback) = self.fallback_menu.as_mut() {
                if fallback.is_attached() {
                    fallback.detach();
                    displaced = true;
                }
            }
        }

        match desired {
            Some(id) => {
                if let Some(state) = self.windows.get_mut(&id) {
                    let mut menu = state.menu.borrow_mut();
                    // `remove_for_nsapp` nils the shared root regardless of
                    // which manager owns it, so a stale `attached` flag on the
                    // desired manager must be cleared before re-attaching.
                    if displaced {
                        menu.detach();
                    }
                    if let Err(error) = menu.attach() {
                        eprintln!("{error}");
                    }
                }
                self.installed_menu = Some(id);
            }
            None => {
                self.ensure_fallback_menu();
                if let Some(fallback) = self.fallback_menu.as_mut() {
                    if displaced {
                        fallback.detach();
                    }
                    if let Err(error) = fallback.attach() {
                        eprintln!("{error}");
                    }
                }
                self.installed_menu = None;
            }
        }
    }

    /// Clear every manager's attachment flag, then install exactly one root.
    /// Closing a window shuts its manager down, which nils the shared NSApp
    /// menu even when another manager still reports itself attached.
    #[cfg(target_os = "macos")]
    fn reinstall_focused_menus(&mut self) {
        for state in self.windows.values_mut() {
            state.menu.borrow_mut().detach();
        }
        if let Some(fallback) = self.fallback_menu.as_mut() {
            fallback.detach();
        }
        self.install_focused_menus();
    }

    fn pump_menus(&mut self, event_loop: &ActiveEventLoop) {
        let mut actions: Vec<(Option<WindowId>, AppAction)> = Vec::new();
        let mut game_paths: Vec<String> = Vec::new();
        let mut redraw: Vec<WindowId> = Vec::new();
        for (id, state) in self.windows.iter_mut() {
            if !state.menu.borrow().has_pending() {
                continue;
            }
            let (ran, window_actions) = state.pump_menu_events();
            if ran {
                redraw.push(*id);
            }
            for action in window_actions {
                actions.push((Some(*id), action));
            }
            game_paths.extend(state.menu.borrow_mut().drain_games());
        }
        if let Some(fallback) = self.fallback_menu.as_mut() {
            for action in fallback.drain_app_actions() {
                actions.push((None, action));
            }
            game_paths.extend(fallback.drain_games());
        }
        for id in redraw {
            if let Some(state) = self.windows.get(&id) {
                state.window.request_redraw();
            }
        }
        for (owner, action) in actions {
            self.handle_app_action(event_loop, owner, action);
        }
        for path in game_paths {
            self.open_path(event_loop, &path);
        }
    }

    fn handle_app_action(
        &mut self,
        event_loop: &ActiveEventLoop,
        owner: Option<WindowId>,
        action: AppAction,
    ) {
        match action {
            AppAction::NewCrayon => self.new_script(event_loop, Language::Crayon),
            AppAction::NewLua => self.new_script(event_loop, Language::Lua),
            AppAction::NewCrapp => self.new_project(event_loop),
            AppAction::Open => self.open_dialog(event_loop),
            AppAction::ImportCram => self.import_dialog(event_loop),
            AppAction::ImportFiles => {}
            AppAction::ExportCram => {}
            AppAction::Replace => {
                if let Some(id) = owner.or(self.focused) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.open_replace_from_menu();
                    }
                }
            }
            AppAction::Save => {
                if let Some(id) = owner.or(self.focused) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.save_from_menu();
                    }
                }
            }
            AppAction::SaveAs => {
                if let Some(id) = owner.or(self.focused) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.save_as_from_menu();
                    }
                }
            }
            #[cfg(target_os = "macos")]
            AppAction::Share => {
                if let Some(id) = owner.or(self.focused) {
                    let path = self
                        .windows
                        .get_mut(&id)
                        .and_then(|state| state.share_request());
                    if let Some(path) = path {
                        // Present on the next event-loop turn: the picker is
                        // documented as needing a mouseDown context, and this
                        // action arrives from a menu event.
                        self.pending_share = Some(path);
                        if let Some(state) = self.windows.get(&id) {
                            state.window.request_redraw();
                        }
                    }
                }
            }
            #[cfg(not(target_os = "macos"))]
            AppAction::Share => {}
            AppAction::Rename => {
                if let Some(id) = owner.or(self.focused) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.rename_from_menu();
                    }
                }
            }
            AppAction::Delete => {
                if let Some(id) = owner.or(self.focused) {
                    self.delete_window_script(event_loop, id);
                }
            }
            AppAction::CloseWindow => {
                #[cfg(target_os = "macos")]
                if self
                    .color_picker
                    .as_ref()
                    .is_some_and(|window| window.is_key())
                {
                    if let Some(window) = self.color_picker.as_ref() {
                        window.cancel();
                    }
                    return;
                }
                #[cfg(target_os = "macos")]
                if self
                    .color_palette
                    .as_ref()
                    .is_some_and(|window| window.is_key())
                {
                    if let Some(window) = self.color_palette.as_ref() {
                        window.cancel();
                    }
                    return;
                }
                #[cfg(target_os = "macos")]
                if self
                    .reference_window
                    .as_ref()
                    .is_some_and(|window| window.is_key())
                {
                    if let Some(window) = self.reference_window.as_ref() {
                        window.close();
                    }
                    if let Some(id) = self
                        .last_focused
                        .filter(|id| self.windows.contains_key(id))
                        .or_else(|| self.order.last().copied())
                    {
                        self.focus_window(id);
                    }
                    return;
                }
                #[cfg(target_os = "macos")]
                if self
                    .manual_window
                    .as_ref()
                    .is_some_and(|window| window.is_key())
                {
                    if let Some(window) = self.manual_window.as_ref() {
                        window.close();
                    }
                    if let Some(id) = self
                        .last_focused
                        .filter(|id| self.windows.contains_key(id))
                        .or_else(|| self.order.last().copied())
                    {
                        self.focus_window(id);
                    }
                    return;
                }
                #[cfg(target_os = "macos")]
                if self
                    .settings_window
                    .as_ref()
                    .is_some_and(|window| window.is_key())
                {
                    if let Some(window) = self.settings_window.as_ref() {
                        window.close();
                    }
                    return;
                }
                if self.focused.is_none() && self.welcome_view.is_some() {
                    self.close_welcome();
                    return;
                }
                if let Some(id) = owner.or(self.focused) {
                    self.close_window(event_loop, id);
                }
            }
            AppAction::Quit => self.quit(event_loop),
            AppAction::Settings => self.show_settings(event_loop),
            AppAction::Manual => {
                #[cfg(target_os = "macos")]
                self.show_manual();
                #[cfg(not(target_os = "macos"))]
                self.show_manual(event_loop);
            }
            AppAction::Reference => {
                #[cfg(target_os = "macos")]
                self.show_reference();
                #[cfg(not(target_os = "macos"))]
                self.show_reference(event_loop);
            }
            AppAction::Tutorial => {
                if let Some(project) = crate::bundled::tutorial_for(&self.ui_locale.code) {
                    self.open_bundled(event_loop, &project, ProjectOpenMode::Run);
                }
            }
            AppAction::ToggleTelemetry => {
                if let Some(id) = owner.or(self.focused) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        let on = state.toggle_telemetry();
                        state.menu.borrow_mut().set_telemetry_checked(on);
                    }
                }
            }
            AppAction::SelectAll => {
                if let Some(id) = owner.or(self.focused) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.select_all_from_menu();
                    }
                }
            }
            AppAction::Find => {
                if let Some(id) = owner.or(self.focused) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.open_find_from_menu();
                    }
                }
            }
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            AppAction::InsertColorPicker => self.show_color_picker(owner),
            #[cfg(target_os = "macos")]
            AppAction::InsertColorByName => self.show_color_palette(owner),
            #[cfg(not(target_os = "macos"))]
            AppAction::InsertColorByName => self.show_color_palette(event_loop, owner),
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            AppAction::InsertColorPicker => {}
        }
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    fn handle_tray_action(
        &mut self,
        event_loop: &ActiveEventLoop,
        action: crate::tray::TrayAction,
    ) {
        use crate::tray::TrayAction;
        match action {
            TrayAction::ShowHide => self.toggle_window_visibility(event_loop),
            TrayAction::NewProject => self.new_project(event_loop),
            TrayAction::Open => self.handle_app_action(event_loop, None, AppAction::Open),
            TrayAction::ImportCram => {
                self.handle_app_action(event_loop, None, AppAction::ImportCram)
            }
            TrayAction::Rename => {
                if let Some(id) = self
                    .focused
                    .or(self.last_focused)
                    .or_else(|| self.order.last().copied())
                {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.rename_from_menu();
                    }
                }
            }
            TrayAction::Delete => {
                if let Some(id) = self
                    .focused
                    .or(self.last_focused)
                    .or_else(|| self.order.last().copied())
                {
                    self.delete_window_script(event_loop, id);
                }
            }
            TrayAction::Settings => self.handle_app_action(event_loop, None, AppAction::Settings),
            TrayAction::Quit => self.quit(event_loop),
        }
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    fn toggle_window_visibility(&mut self, event_loop: &ActiveEventLoop) {
        let id = self
            .last_focused
            .filter(|id| self.windows.contains_key(id))
            .or_else(|| self.order.last().copied());
        if let Some(id) = id {
            if let Some(state) = self.windows.get(&id) {
                let visible = state.window.is_visible().unwrap_or(true);
                state.window.set_visible(!visible);
                if !visible {
                    self.focus_window(id);
                }
                return;
            }
        }
        self.show_welcome(event_loop);
    }

    fn application_active(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            settings_window::application_is_active()
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.focused.is_some()
        }
    }

    fn report_preference_error(&self, message: &str) {
        if let Some(id) = self.focused {
            if let Some(state) = self.windows.get(&id) {
                state.output.error(message);
                return;
            }
        }
        eprintln!("{message}");
    }

    fn save_preferences(&mut self) {
        if let Err(error) = self.preferences.save() {
            self.report_preference_error(&error);
        }
    }

    fn flush_preferences(&mut self) {
        if self.preferences_save_deadline.take().is_some() {
            self.save_preferences();
        }
    }

    fn schedule_preferences_save(&mut self, immediate: bool) {
        if immediate {
            self.preferences_save_deadline = None;
            self.save_preferences();
        } else {
            self.preferences_save_deadline = Some(Instant::now() + Duration::from_millis(250));
        }
    }

    fn apply_preference(&mut self, event_loop: &ActiveEventLoop, change: PreferencesChange) {
        match change {
            PreferencesChange::Paper(style) => {
                self.paper = style;
                self.preferences.paper = style;
                for state in self.windows.values_mut() {
                    state.set_paper_style(style);
                }
                if let Some(view) = self.welcome_view.as_mut() {
                    view.set_paper_style(style);
                }
                self.schedule_preferences_save(true);
            }
            PreferencesChange::Gamepad(preference) => {
                self.preferences.gamepad = preference.clone();
                for state in self.windows.values_mut() {
                    state.input.set_gamepad_preference(preference.clone());
                }
                self.schedule_preferences_save(true);
            }
            PreferencesChange::AudioOutput(requested) => {
                match self.audio.set_output_device(requested.as_deref()) {
                    Ok(actual) => {
                        self.preferences.audio_output = requested.clone();
                        if requested.is_some() && actual != requested {
                            let name = requested.clone().unwrap_or_default();
                            let message = crate::i18n::fill(
                                &self.ui_locale.app_text("dialogs.audio_missing"),
                                &[("name", &name)],
                            );
                            self.report_preference_error(&message);
                            let _ = rfd::MessageDialog::new()
                                .set_title(self.ui_locale.app_text("dialogs.audio_title"))
                                .set_description(&message)
                                .set_buttons(rfd::MessageButtons::Ok)
                                .show();
                            self.show_settings(event_loop);
                        }
                        self.schedule_preferences_save(true);
                    }
                    Err(error) => {
                        self.report_preference_error(&error);
                        let _ = rfd::MessageDialog::new()
                            .set_title(self.ui_locale.app_text("dialogs.audio_title"))
                            .set_description(&error)
                            .set_buttons(rfd::MessageButtons::Ok)
                            .show();
                        self.show_settings(event_loop);
                    }
                }
            }
            PreferencesChange::Language(preference) => {
                self.preferences.language = preference;
                let (locale, warnings) =
                    resolve_ui_locale(None, &self.preferences.language, &self.locales);
                for warning in warnings {
                    let message = warning.render(&locale);
                    self.report_preference_error(&message);
                }
                self.ui_locale = locale.clone();
                for state in self.windows.values_mut() {
                    state.set_ui_locale(locale.clone());
                }
                if let Some(menu) = self.fallback_menu.as_mut() {
                    menu.apply_language(locale.clone());
                }
                if let Some(view) = self.welcome_view.as_mut() {
                    view.refresh(&crate::welcome::WelcomeSnapshot::new(&self.ui_locale));
                }
                #[cfg(target_os = "macos")]
                if let Some(marker) = objc2::MainThreadMarker::new() {
                    if let Some(window) = self.manual_window.as_ref() {
                        window.set_title(&self.ui_locale.app_text("menu.manual"));
                        window.set_content(manual_window::manual_text(&self.ui_locale), marker);
                    }
                    if let Some(window) = self.reference_window.as_ref() {
                        window.set_title(&self.ui_locale.app_text("menu.reference"));
                        window.set_content(manual_window::reference_text(&self.ui_locale), marker);
                    }
                    if let Some(window) = self.color_picker.as_ref() {
                        window.set_locale(&self.ui_locale);
                    }
                    if let Some(window) = self.color_palette.as_ref() {
                        window.set_locale(&self.ui_locale);
                    }
                }
                self.schedule_preferences_save(true);
                self.show_settings(event_loop);
            }
            PreferencesChange::EditorTextSize(size) => {
                self.preferences.editor_text_size = size;
                for state in self.windows.values_mut() {
                    state.editor.set_text_size(size);
                    state.window.request_redraw();
                }
                self.schedule_preferences_save(true);
            }
            PreferencesChange::BackgroundWindows(enabled) => {
                self.preferences.background_windows = enabled;
                if !enabled {
                    self.audio.stop_all();
                    self.paused_music_window = None;
                    let focused = self.focused;
                    for (id, state) in self.windows.iter_mut() {
                        if Some(*id) != focused {
                            state.pause();
                        }
                    }
                }
                self.schedule_preferences_save(true);
            }
            PreferencesChange::MusicVolume(volume) => {
                let volume = volume.clamp(config::MIN_MASTER_VOLUME, config::MAX_MASTER_VOLUME);
                self.preferences.music_volume = volume;
                self.audio.set_master_music_volume(volume);
                self.schedule_preferences_save(false);
            }
            PreferencesChange::SfxVolume(volume) => {
                let volume = volume.clamp(config::MIN_MASTER_VOLUME, config::MAX_MASTER_VOLUME);
                self.preferences.sfx_volume = volume;
                self.audio.set_master_sfx_volume(volume);
                self.schedule_preferences_save(false);
            }
        }
    }

    fn show_settings(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        {
            let _ = event_loop;
            let Some(marker) = objc2::MainThreadMarker::new() else {
                eprintln!("settings: not on the main thread");
                return;
            };
            let gamepads =
                input::gamepad_choices(self.gamepads.as_ref(), self.preferences.gamepad.as_ref());
            let audio_outputs = self.audio.output_devices().unwrap_or_else(|error| {
                eprintln!("{error}");
                Vec::new()
            });
            let snapshot = settings_window::SettingsSnapshot {
                paper: self.paper,
                preferences: self.preferences.clone(),
                gamepads,
                audio_outputs,
                ui_locale: self.ui_locale.clone(),
                languages: self.locales.choices(&self.preferences.language),
            };
            if let Some(window) = self.settings_window.as_ref() {
                window.show(&snapshot);
            } else {
                let window =
                    settings_window::SettingsWindow::new(marker, self.proxy.clone(), &snapshot);
                window.show(&snapshot);
                self.settings_window = Some(window);
            }
        }

        #[cfg(not(target_os = "macos"))]
        {
            let snapshot = self.settings_snapshot();
            if let Some(view) = self.settings.as_mut() {
                view.refresh(&snapshot);
                view.show();
            } else if let Some(gpu) = self.gpu.clone() {
                match crate::settings_view::SettingsView::new(
                    event_loop,
                    &gpu,
                    self.proxy.clone(),
                    &snapshot,
                ) {
                    Some(view) => self.settings = Some(view),
                    None => eprintln!("settings: could not create the window"),
                }
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn settings_snapshot(&self) -> crate::settings_view::SettingsSnapshot {
        let gamepads =
            input::gamepad_choices(self.gamepads.as_ref(), self.preferences.gamepad.as_ref());
        let audio_outputs = self.audio.output_devices().unwrap_or_else(|error| {
            eprintln!("{error}");
            Vec::new()
        });
        crate::settings_view::SettingsSnapshot {
            paper: self.paper,
            preferences: self.preferences.clone(),
            gamepads,
            audio_outputs,
            ui_locale: self.ui_locale.clone(),
            languages: self.locales.choices(&self.preferences.language),
        }
    }

    #[cfg(target_os = "macos")]
    fn show_manual(&mut self) {
        let Some(marker) = objc2::MainThreadMarker::new() else {
            eprintln!("manual: not on the main thread");
            return;
        };
        let title = self.ui_locale.app_text("menu.manual");
        let content = manual_window::manual_text(&self.ui_locale);
        if let Some(window) = self.manual_window.as_ref() {
            window.set_title(&title);
            window.set_content(content, marker);
            window.show();
        } else {
            let window = manual_window::ManualWindow::new(marker, &title, content);
            window.show();
            self.manual_window = Some(window);
        }
    }

    #[cfg(target_os = "macos")]
    fn show_reference(&mut self) {
        let Some(marker) = objc2::MainThreadMarker::new() else {
            eprintln!("reference: not on the main thread");
            return;
        };
        let title = self.ui_locale.app_text("menu.reference");
        let content = manual_window::reference_text(&self.ui_locale);
        if let Some(window) = self.reference_window.as_ref() {
            window.set_title(&title);
            window.set_content(content, marker);
            window.show();
        } else {
            let window = manual_window::ManualWindow::new(marker, &title, content);
            window.show();
            self.reference_window = Some(window);
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn show_manual(&mut self, event_loop: &ActiveEventLoop) {
        self.open_viewer(
            event_loop,
            &self.ui_locale.app_text("menu.manual"),
            crate::manual::manual_text(&self.ui_locale),
        );
    }

    #[cfg(not(target_os = "macos"))]
    fn show_reference(&mut self, event_loop: &ActiveEventLoop) {
        self.open_viewer(
            event_loop,
            &self.ui_locale.app_text("menu.reference"),
            crate::manual::reference_text(&self.ui_locale),
        );
    }

    #[cfg(not(target_os = "macos"))]
    fn open_viewer(&mut self, event_loop: &ActiveEventLoop, title: &str, content: &str) {
        let Some(gpu) = self.gpu.clone() else {
            return;
        };
        match crate::viewer::Viewer::new(event_loop, &gpu, title, content) {
            Some(viewer) => self.viewer = Some(viewer),
            None => eprintln!("viewer: could not create the window"),
        }
    }

    #[cfg(target_os = "macos")]
    fn show_color_picker(&mut self, owner: Option<WindowId>) {
        let Some(id) = owner.or(self.focused) else {
            return;
        };
        let Some(state) = self.windows.get(&id) else {
            return;
        };
        let key = state.key;
        let Some(marker) = objc2::MainThreadMarker::new() else {
            eprintln!("color picker: not on the main thread");
            return;
        };
        if let Some(palette) = self.color_palette.take() {
            palette.shutdown();
        }
        let locale = self.ui_locale.clone();
        if self.color_picker.is_none() {
            self.color_picker = Some(color_picker::ColorPickerWindow::new(
                marker,
                self.proxy.clone(),
                &locale,
            ));
        }
        if let Some(picker) = self.color_picker.as_ref() {
            picker.show(&locale, key);
        }
        self.color_target = Some(key);
    }

    #[cfg(target_os = "windows")]
    fn show_color_picker(&mut self, owner: Option<WindowId>) {
        use windows_sys::Win32::Foundation::COLORREF;
        use windows_sys::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CHOOSECOLORW};

        let Some(id) = owner.or(self.focused) else {
            return;
        };
        let Some(state) = self.windows.get(&id) else {
            return;
        };
        let key = state.key;

        let mut custom: [COLORREF; 16] = [0; 16];
        let mut cc: CHOOSECOLORW = unsafe { std::mem::zeroed() };
        cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = std::ptr::null_mut();
        cc.lpCustColors = custom.as_mut_ptr();
        cc.Flags = CC_FULLOPEN;

        let ok = unsafe { ChooseColorW(&mut cc) };
        if ok != 0 {
            // COLORREF is 0x00BBGGRR.
            let c = cc.rgbResult;
            let rgb = [
                (c & 0xff) as u8,
                ((c >> 8) & 0xff) as u8,
                ((c >> 16) & 0xff) as u8,
            ];
            let _ = self.proxy.send_event(UserEvent::ColorPicked {
                window_key: key,
                rgb,
            });
        }
    }

    #[cfg(target_os = "macos")]
    fn show_color_palette(&mut self, owner: Option<WindowId>) {
        let Some(id) = owner.or(self.focused) else {
            return;
        };
        let Some(state) = self.windows.get(&id) else {
            return;
        };
        let key = state.key;
        let Some(marker) = objc2::MainThreadMarker::new() else {
            eprintln!("color palette: not on the main thread");
            return;
        };
        if let Some(picker) = self.color_picker.take() {
            picker.shutdown();
        }
        let locale = self.ui_locale.clone();
        if self.color_palette.is_none() {
            self.color_palette = Some(color_palette::ColorPaletteWindow::new(
                marker,
                self.proxy.clone(),
                &locale,
            ));
        }
        if let Some(palette) = self.color_palette.as_ref() {
            palette.show(&locale, key);
        }
        self.color_target = Some(key);
    }

    #[cfg(not(target_os = "macos"))]
    fn show_color_palette(&mut self, event_loop: &ActiveEventLoop, owner: Option<WindowId>) {
        let Some(id) = owner.or(self.focused) else {
            return;
        };
        let Some(state) = self.windows.get(&id) else {
            return;
        };
        let key = state.key;
        if let Some(gpu) = self.gpu.clone() {
            match crate::color_palette_view::ColorPaletteView::new(
                event_loop,
                &gpu,
                self.proxy.clone(),
                self.ui_locale.clone(),
                key,
            ) {
                Some(palette) => self.color_palette = Some(palette),
                None => eprintln!("color palette: could not create the window"),
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn on_color_window_closed(&mut self) {
        let target = self.color_target.take();
        if let Some(id) = target
            .and_then(|key| self.window_by_key(key))
            .or(self.last_focused)
            .or_else(|| self.order.last().copied())
        {
            self.focus_window(id);
        }
    }

    fn on_settings_closed(&mut self) {
        self.flush_preferences();
        if let Some(id) = self
            .last_focused
            .filter(|id| self.windows.contains_key(id))
            .or_else(|| self.order.last().copied())
        {
            self.focus_window(id);
        }
    }

    fn tick_window(&mut self, id: WindowId, poll_gamepads: bool) -> Option<Instant> {
        let state = self.windows.get_mut(&id)?;
        if poll_gamepads {
            state.input.poll_gamepads(&mut self.gamepads);
        }
        state.apply_pending_reset();
        state.tick_lua();
        state.sync_cursor();
        if !state.back_visible {
            state.draw_telemetry();
        }
        let mut redraw = state.tick_editor();
        if state.tick_animation() {
            redraw = true;
        }
        state.sync_window_title();
        state.sync_file_actions();
        let dirty = state.pages.borrow().dirty;
        if redraw || dirty {
            state.window.request_redraw();
        }
        [
            state.pacing.wait_until(),
            state.editor_deadline(),
            state.animation_deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn ensure_gpu(&mut self) -> Option<Rc<GpuContext>> {
        if let Some(gpu) = &self.gpu {
            return Some(gpu.clone());
        }
        match GpuContext::new() {
            Ok(gpu) => {
                let gpu = Rc::new(gpu);
                self.gpu = Some(gpu.clone());
                Some(gpu)
            }
            Err(error) => {
                eprintln!("{error}");
                None
            }
        }
    }

    fn welcome_visible(&self) -> bool {
        self.welcome_view.is_some()
    }

    fn show_welcome(&mut self, event_loop: &ActiveEventLoop) {
        let snapshot = crate::welcome::WelcomeSnapshot::new(&self.ui_locale);
        let Some(gpu) = self.ensure_gpu() else {
            return;
        };
        if self.welcome_view.is_none() {
            self.welcome_view = welcome_view::WelcomeView::new(
                event_loop,
                &gpu,
                self.proxy.clone(),
                &snapshot,
                self.paper,
            );
        }
        if let Some(view) = &mut self.welcome_view {
            view.refresh(&snapshot);
            view.show();
        }
        // No document owns the menu bar; attach the fallback File/Help menu
        // so Cmd+N/Cmd+O/Settings still work from the welcome screen.
        self.focused = None;
        #[cfg(target_os = "macos")]
        self.install_focused_menus();
    }

    fn close_welcome(&mut self) {
        // Most callers run this before creating a window. With no welcome
        // visible, leave focus and the installed menu untouched.
        if self.welcome_view.take().is_none() {
            return;
        }
        self.focused = None;
        #[cfg(target_os = "macos")]
        self.install_focused_menus();
    }

    fn handle_welcome(
        &mut self,
        event_loop: &ActiveEventLoop,
        action: crate::welcome::WelcomeAction,
    ) {
        use crate::welcome::WelcomeAction;
        match action {
            WelcomeAction::NewProject => self.new_project(event_loop),
            WelcomeAction::Open => self.open_dialog(event_loop),
            WelcomeAction::OpenProject(path) => {
                self.open_project_path(
                    event_loop,
                    std::path::Path::new(&path),
                    ProjectOpenMode::EditManifest,
                );
            }
            WelcomeAction::PlayProject(path) => {
                self.open_project_path(
                    event_loop,
                    std::path::Path::new(&path),
                    ProjectOpenMode::Run,
                );
            }
            WelcomeAction::OpenBundled(stem) => {
                if let Some(project) = bundled_project_by_stem(&stem) {
                    self.open_bundled(event_loop, &project, ProjectOpenMode::EditManifest);
                }
            }
            WelcomeAction::PlayBundled(stem) => {
                if let Some(project) = bundled_project_by_stem(&stem) {
                    self.open_bundled(event_loop, &project, ProjectOpenMode::Run);
                }
            }
            WelcomeAction::Tutorial => {
                if let Some(project) = crate::bundled::tutorial_for(&self.ui_locale.code) {
                    self.open_bundled(event_loop, &project, ProjectOpenMode::Run);
                }
            }
            WelcomeAction::Manual => {
                #[cfg(target_os = "macos")]
                self.show_manual();
                #[cfg(not(target_os = "macos"))]
                self.show_manual(event_loop);
            }
            WelcomeAction::Reference => {
                #[cfg(target_os = "macos")]
                self.show_reference();
                #[cfg(not(target_os = "macos"))]
                self.show_reference(event_loop);
            }
            WelcomeAction::Settings => self.show_settings(event_loop),
            WelcomeAction::OpenFolder => self.open_scripts_folder(),
            WelcomeAction::Share(path) => self.share_project(&path),
            WelcomeAction::Delete(path) => self.delete_welcome_project(event_loop, &path),
        }
    }

    fn share_project(&mut self, path: &str) {
        let path = std::path::PathBuf::from(path);
        #[cfg(target_os = "macos")]
        {
            self.pending_share = Some(path);
        }
        #[cfg(not(target_os = "macos"))]
        {
            if let Some(parent) = path.parent() {
                let program = if cfg!(target_os = "windows") {
                    "explorer"
                } else {
                    "xdg-open"
                };
                let _ = std::process::Command::new(program).arg(parent).spawn();
            }
        }
    }

    fn delete_welcome_project(&mut self, event_loop: &ActiveEventLoop, path: &str) {
        let path = std::path::PathBuf::from(path);
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_string();
        let description = crate::i18n::fill(
            &self.ui_locale.app_text("dialogs.delete_text"),
            &[("name", &name)],
        );
        let answer = rfd::MessageDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.delete_title"))
            .set_description(description)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if !matches!(answer, rfd::MessageDialogResult::Yes) {
            return;
        }
        if let Some(id) = self.window_with_path(&path) {
            self.close_window_inner(event_loop, id);
        }
        if let Err(error) = std::fs::remove_file(&path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                self.show_alert(crate::i18n::fill(
                    &self.ui_locale.app_text("file.delete_failed"),
                    &[("name", &name), ("detail", &error.to_string())],
                ));
                return;
            }
        }
        let _ = crate::settings::remove_settings_file(&path);
        let key = path.to_string_lossy().into_owned();
        crate::editor_state::remove_state(&key);
        crate::project_run::cleanup(&key);
        self.refresh_welcome();
    }

    fn refresh_welcome(&mut self) {
        if let Some(view) = self.welcome_view.as_mut() {
            view.refresh(&crate::welcome::WelcomeSnapshot::new(&self.ui_locale));
        }
    }

    /// Show Documents/Crayon (or the sandbox container's Documents) in the
    /// platform file manager.
    fn open_scripts_folder(&self) {
        if let Err(detail) = crate::storage::open_scripts_dir() {
            let description = crate::i18n::fill(
                &self.ui_locale.app_text("welcome.open_failed"),
                &[("detail", &detail)],
            );
            let _ = rfd::MessageDialog::new()
                .set_description(description)
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
    }

    /// Create a real file in `Documents/Crayon` and open it in the editor.
    /// Sandboxed and iPad builds cannot rely on a Save As dialog, so new
    /// documents always start with a path on disk.
    fn new_script(&mut self, event_loop: &ActiveEventLoop, language: Language) {
        let source = crate::editor::new_file_source(language, &self.ui_locale);
        match crate::storage::create_default_script(language, &source) {
            Ok(path) => {
                let path = path.to_string_lossy().into_owned();
                self.create_window(
                    event_loop,
                    WindowSpec {
                        file: Some(path),
                        project: None,
                        new_language: None,
                        start_back: true,
                        focus: true,
                        print_help: false,
                        reusable: false,
                    },
                );
            }
            Err(error) => {
                eprintln!("crayon: {error}");
                // Fall back to an in-memory starter so the user can still work
                // and save through the dialog.
                self.create_window(
                    event_loop,
                    WindowSpec {
                        file: None,
                        project: None,
                        new_language: Some(language),
                        start_back: true,
                        focus: true,
                        print_help: false,
                        reusable: false,
                    },
                );
            }
        }
    }

    fn new_project(&mut self, event_loop: &ActiveEventLoop) {
        let project = match crate::crapp::default_project(&self.ui_locale) {
            Ok(project) => project,
            Err(error) => {
                self.show_alert(error.message(&self.ui_locale));
                return;
            }
        };
        let bytes = match project.to_bytes() {
            Ok(bytes) => bytes,
            Err(error) => {
                self.show_alert(error.message(&self.ui_locale));
                return;
            }
        };
        let path = match crate::storage::create_unique_application_named(&bytes, "untitled") {
            Ok(path) => path,
            Err(error) => {
                self.show_alert(error);
                return;
            }
        };
        self.open_project_path(event_loop, &path, ProjectOpenMode::Edit);
    }

    /// Open a `.crapp` (or a synthesized project) in a new window, focusing an
    /// existing window for the same project.
    fn open_project_path(
        &mut self,
        event_loop: &ActiveEventLoop,
        path: &std::path::Path,
        mode: ProjectOpenMode,
    ) -> bool {
        if let Some(id) = self.window_with_path(path) {
            self.focus_window(id);
            if let Some(state) = self.windows.get_mut(&id) {
                if mode == ProjectOpenMode::Run {
                    state.run_now();
                } else {
                    state.pause_for_edit();
                    state.show_project_surface(mode.surface());
                }
            }
            return true;
        }
        let loaded = match crate::crapp::load(path) {
            Ok(loaded) => loaded,
            Err(error) => {
                self.show_alert(error.message(&self.ui_locale));
                return false;
            }
        };
        for warning in &loaded.warnings {
            eprintln!("crayon: {}", warning.0);
        }
        let key = path.to_string_lossy().into_owned();
        let spec = render::ProjectSpec {
            document: crate::crapp::CrappDocument::new(loaded.project, Some(path.to_path_buf())),
            key,
            read_only: false,
            warnings: loaded
                .warnings
                .iter()
                .map(|warning| warning.0.clone())
                .collect(),
            surface: mode.surface(),
        };
        self.close_welcome();
        self.create_window(
            event_loop,
            WindowSpec {
                file: None,
                project: Some(spec),
                new_language: None,
                start_back: mode.starts_back(),
                focus: true,
                print_help: false,
                reusable: false,
            },
        );
        true
    }

    /// Open a read-only bundled project (Play) or copy it into Documents and
    /// open the editable copy (Edit).
    fn open_bundled(
        &mut self,
        event_loop: &ActiveEventLoop,
        project: &crate::bundled::BundledProject,
        mode: ProjectOpenMode,
    ) -> bool {
        if mode == ProjectOpenMode::Edit {
            return match crate::bundled::copy_to_user(project) {
                Ok(path) => self.open_project_path(event_loop, &path, ProjectOpenMode::Edit),
                Err(error) => {
                    self.show_alert(error);
                    false
                }
            };
        }
        if let Some(id) = self.window_with_path(&project.dir) {
            self.focus_window(id);
            if let Some(state) = self.windows.get_mut(&id) {
                state.run_now();
            }
            return true;
        }
        let loaded = match crate::bundled::load(project) {
            Ok(project) => project,
            Err(error) => {
                self.show_alert(error.message(&self.ui_locale));
                return false;
            }
        };
        let spec = render::ProjectSpec {
            document: crate::crapp::CrappDocument::new(loaded, None),
            key: project.dir.to_string_lossy().into_owned(),
            read_only: true,
            warnings: Vec::new(),
            surface: mode.surface(),
        };
        self.close_welcome();
        self.create_window(
            event_loop,
            WindowSpec {
                file: None,
                project: Some(spec),
                new_language: None,
                start_back: false,
                focus: true,
                print_help: false,
                reusable: false,
            },
        );
        true
    }

    fn open_dialog(&mut self, event_loop: &ActiveEventLoop) {
        let dialog = rfd::FileDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.open_title"))
            .add_filter(self.ui_locale.app_text("dialogs.filter_crapp"), &["crapp"]);
        let mut dialog = dialog;
        if let Ok(dir) = crate::storage::ensure_scripts_dir() {
            dialog = dialog.set_directory(dir);
        }
        let picked = dialog.pick_file();
        if let Some(path) = picked.and_then(|path| path.to_str().map(str::to_string)) {
            self.open_path(event_loop, &path);
        }
    }

    fn open_path(&mut self, event_loop: &ActiveEventLoop, path: &str) {
        let path_ref = std::path::Path::new(path);
        if crate::crapp::is_crapp_path(path_ref) {
            self.open_project_path(event_loop, path_ref, ProjectOpenMode::Run);
            return;
        }
        if crate::cram::is_cram_path(path_ref) {
            self.import_cram(event_loop, path_ref);
            return;
        }
        self.close_welcome();
        if let Some(id) = self.window_with_path(std::path::Path::new(path)) {
            self.focus_window(id);
            return;
        }
        if let Some(id) = self.pristine.take() {
            let reusable = self.windows.get(&id).is_some_and(|state| {
                state.editor.path().is_none()
                    && !state.editor.is_modified()
                    && state.active_thread.is_none()
            });
            if reusable {
                if let Some(state) = self.windows.get_mut(&id) {
                    state.open_script(path);
                    state.sync_window_title();
                }
                self.focus_window(id);
                return;
            }
        }
        self.create_window(
            event_loop,
            WindowSpec {
                file: Some(path.to_string()),
                project: None,
                new_language: None,
                start_back: false,
                focus: true,
                print_help: false,
                reusable: false,
            },
        );
    }

    fn import_dialog(&mut self, event_loop: &ActiveEventLoop) {
        let mut dialog = rfd::FileDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.import_cram_title"))
            .add_filter(self.ui_locale.app_text("dialogs.filter_cram"), &["cram"]);
        if let Ok(dir) = crate::storage::ensure_scripts_dir() {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.import_cram(event_loop, &path);
        }
    }

    fn cram_names(&self, names: &[String]) -> String {
        const MAX_SHOWN: usize = 12;
        let mut list = names
            .iter()
            .take(MAX_SHOWN)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        if names.len() > MAX_SHOWN {
            let count = (names.len() - MAX_SHOWN).to_string();
            list.push('\n');
            list.push_str(&crate::i18n::fill(
                &self.ui_locale.app_text("cram.more"),
                &[("count", &count)],
            ));
        }
        list
    }

    /// Validate, optionally ask about collisions, extract, and open a `.cram`.
    /// Convert a legacy `.cram` archive into a `.crapp` in `Documents/Crayon`,
    /// then open and run it.
    fn import_cram(&mut self, event_loop: &ActiveEventLoop, input: &std::path::Path) -> bool {
        let project = match crate::cram::import_to_project(input, &self.ui_locale) {
            Ok(project) => project,
            Err(error) => {
                self.show_alert(error.message(&self.ui_locale));
                return false;
            }
        };
        let stem = input
            .file_stem()
            .and_then(|value| value.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| "imported".to_string());
        let dir = match crate::storage::ensure_scripts_dir() {
            Ok(dir) => dir,
            Err(detail) => {
                self.show_alert(crate::i18n::fill(
                    &self.ui_locale.app_text("cram.import_failed"),
                    &[("detail", &detail)],
                ));
                return false;
            }
        };
        let target = dir.join(format!("{stem}.crapp"));
        let mut mode = crate::storage::AppInstallMode::Replace;
        if target.exists() {
            let open = self.window_with_path(&target).is_some();
            let answer = if open {
                let answer = rfd::MessageDialog::new()
                    .set_title(self.ui_locale.app_text("cram.collision_title"))
                    .set_description(crate::i18n::fill(
                        &self.ui_locale.app_text("cram.collision_open"),
                        &[("names", &format!("{stem}.crapp"))],
                    ))
                    .set_buttons(rfd::MessageButtons::OkCancel)
                    .show();
                if !matches!(answer, rfd::MessageDialogResult::Ok) {
                    return false;
                }
                rfd::MessageDialogResult::No
            } else {
                rfd::MessageDialog::new()
                    .set_title(self.ui_locale.app_text("cram.collision_title"))
                    .set_description(crate::i18n::fill(
                        &self.ui_locale.app_text("cram.collision_text"),
                        &[("names", &format!("{stem}.crapp"))],
                    ))
                    .set_buttons(rfd::MessageButtons::YesNoCancel)
                    .show()
            };
            match answer {
                rfd::MessageDialogResult::Yes => mode = crate::storage::AppInstallMode::Replace,
                rfd::MessageDialogResult::No => mode = crate::storage::AppInstallMode::KeepBoth,
                _ => return false,
            }
        }
        let bytes = match project.to_bytes() {
            Ok(bytes) => bytes,
            Err(error) => {
                self.show_alert(error.message(&self.ui_locale));
                return false;
            }
        };
        let path = match crate::storage::install_application(&bytes, &stem, &dir, mode) {
            Ok(path) => path,
            Err(error) => {
                self.show_alert(error);
                return false;
            }
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| stem.clone());
        let message = crate::i18n::fill(
            &self.ui_locale.app_text("cram.imported"),
            &[("name", &name)],
        );
        if !self.open_project_path(event_loop, &path, ProjectOpenMode::Run) {
            return false;
        }
        if let Some(id) = self.focused {
            if let Some(state) = self.windows.get(&id) {
                state.output.line(message);
            }
        }
        true
    }

    fn route_stdin(&mut self, line: String) {
        let target = self
            .focused
            .or(self.last_focused)
            .or_else(|| self.order.last().copied());
        if let Some(id) = target {
            if let Some(state) = self.windows.get_mut(&id) {
                state.handle_line(line);
                return;
            }
        }
        self.pending_stdin.push(line);
    }

    fn flush_stdin(&mut self) {
        if self.pending_stdin.is_empty() {
            return;
        }
        let target = self
            .focused
            .or(self.last_focused)
            .or_else(|| self.order.last().copied());
        let Some(id) = target else {
            return;
        };
        if let Some(state) = self.windows.get_mut(&id) {
            let lines = std::mem::take(&mut self.pending_stdin);
            for line in lines {
                state.handle_line(line);
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn share_user_script(&mut self, path: &std::path::Path) {
        // Close any open sheet before its archive is replaced or removed.
        self.share_picker = None;
        if let Some(previous) = self.share_archive.take() {
            let _ = std::fs::remove_file(previous);
        }
        if crate::crapp::is_crapp_path(path) {
            if let Some(id) = self.window_with_path(path) {
                if let Some(state) = self.windows.get_mut(&id) {
                    if state.is_modified() && !state.save_project() {
                        return;
                    }
                }
            }
            match crate::share::share_paths(&[path.to_path_buf()]) {
                Ok(picker) => self.share_picker = Some(picker),
                Err(detail) => {
                    self.show_share_error(crate::i18n::fill(
                        &self.ui_locale.app_text("share.failed"),
                        &[("detail", &detail)],
                    ));
                }
            }
            return;
        }
        // Loose scripts are a compatibility path; share the file itself.
        match crate::share::share_paths(&[path.to_path_buf()]) {
            Ok(picker) => self.share_picker = Some(picker),
            Err(detail) => {
                self.show_share_error(crate::i18n::fill(
                    &self.ui_locale.app_text("share.failed"),
                    &[("detail", &detail)],
                ));
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn show_share_error(&self, message: String) {
        let _ = rfd::MessageDialog::new()
            .set_description(message)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }

    fn show_alert(&self, message: String) {
        let _ = rfd::MessageDialog::new()
            .set_description(message)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }

    fn apply_rename(&mut self, id: WindowId, name: &str) {
        let Some(path) = self
            .windows
            .get(&id)
            .and_then(|state| state.editor.path().map(std::path::PathBuf::from))
        else {
            if let Some(state) = self.windows.get_mut(&id) {
                state.rename_failed(crate::file_ops::FileOpError::Untitled);
            }
            return;
        };
        let plan = match crate::file_ops::plan_rename(&path, name) {
            Ok(plan) => plan,
            Err(error) => {
                if let Some(state) = self.windows.get_mut(&id) {
                    state.rename_failed(error);
                }
                return;
            }
        };
        if let Some(other) = self.window_with_path(&plan.destination) {
            if other != id {
                if let Some(state) = self.windows.get_mut(&id) {
                    state.rename_failed(crate::file_ops::FileOpError::DestinationOpen {
                        name: plan.file_name.clone(),
                    });
                }
                return;
            }
        }
        match crate::file_ops::apply_rename(&plan) {
            Ok(outcome) => {
                if let Some(state) = self.windows.get_mut(&id) {
                    state.apply_renamed_path(outcome);
                }
            }
            Err(error) => {
                if let Some(state) = self.windows.get_mut(&id) {
                    state.rename_failed(error);
                }
            }
        }
    }

    fn delete_window_script(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        if let Some(path) = self
            .windows
            .get(&id)
            .filter(|state| state.editor.is_hosted())
            .and_then(|state| state.editor.path().map(str::to_string))
        {
            self.delete_welcome_project(event_loop, &path);
            return;
        }
        let Some(path) = self
            .windows
            .get_mut(&id)
            .and_then(|state| state.delete_request())
        else {
            return;
        };
        match crate::file_ops::delete_user_script(&path) {
            Ok(outcome) => {
                let mut warnings = Vec::new();
                if let Some(detail) = outcome.settings_error {
                    warnings.push(crate::i18n::fill(
                        &self.ui_locale.app_text("file.settings_warning"),
                        &[("detail", &detail)],
                    ));
                }
                if let Some(detail) = outcome.assets_error {
                    warnings.push(crate::i18n::fill(
                        &self.ui_locale.app_text("file.assets_warning"),
                        &[("detail", &detail)],
                    ));
                }
                self.close_window_inner(event_loop, id);
                if !warnings.is_empty() {
                    self.show_alert(warnings.join("\n\n"));
                }
            }
            Err(error) => {
                if let Some(state) = self.windows.get_mut(&id) {
                    state.output.error(error.message(&state.ui_locale));
                    state.window.request_redraw();
                }
            }
        }
    }

    fn close_window(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        let _ = event_loop;
        let proceed = match self.windows.get_mut(&id) {
            Some(state) => state.confirm_discard(),
            None => return,
        };
        if !proceed {
            return;
        }
        self.close_window_inner(event_loop, id);
    }

    /// Remove a window without the unsaved-changes prompt. Delete uses this
    /// after removing the file so a "Save" cannot recreate it.
    fn close_window_inner(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        let _ = event_loop;
        let was_focused = self.focused == Some(id);
        let was_installed = self.installed_menu == Some(id);
        // Capture this before `shutdown` detaches the manager.
        #[cfg(target_os = "macos")]
        let was_attached = self
            .windows
            .get(&id)
            .is_some_and(|state| state.menu.borrow().is_attached());
        #[cfg(not(target_os = "macos"))]
        let _ = was_installed;
        if was_focused && !self.preferences.background_windows {
            self.audio.stop_all();
        }
        if self.paused_music_window == Some(id) {
            self.paused_music_window = None;
        }
        if let Some(mut state) = self.windows.remove(&id) {
            state.shutdown();
        }
        self.order.retain(|window| *window != id);
        if self.installed_menu == Some(id) {
            self.installed_menu = None;
        }
        if self.focused == Some(id) {
            self.focused = None;
        }
        if self.last_focused == Some(id) {
            self.last_focused = self.order.last().copied();
        }
        if self.pristine == Some(id) {
            self.pristine = None;
        }

        #[cfg(target_os = "macos")]
        {
            if self.windows.is_empty() {
                self.show_welcome(event_loop);
                self.install_focused_menus();
            } else if was_focused {
                if let Some(next) = self.order.last().copied() {
                    // `focused` was cleared above, so this installs the next
                    // window's root through `on_focus_gained`.
                    self.focus_window(next);
                } else {
                    self.reinstall_focused_menus();
                }
            } else if was_installed || was_attached {
                // Shutting this manager down nilled the shared NSApp root;
                // clear any stale flags and install a valid root.
                self.reinstall_focused_menus();
            }
        }

        #[cfg(any(target_os = "windows", target_os = "linux"))]
        {
            // Keep running in the tray; a later "Show" (or New) recreates a
            // window via `handle_tray_action`.
            if was_focused {
                if let Some(next) = self.order.last().copied() {
                    self.focus_window(next);
                }
            }
        }

        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        {
            if self.windows.is_empty() {
                event_loop.exit();
            } else if was_focused {
                if let Some(next) = self.order.last().copied() {
                    self.focus_window(next);
                }
            }
        }
    }

    fn quit(&mut self, event_loop: &ActiveEventLoop) {
        for id in self.order.clone() {
            let proceed = match self.windows.get_mut(&id) {
                Some(state) => state.confirm_discard(),
                None => true,
            };
            if !proceed {
                return;
            }
        }
        self.flush_preferences();
        #[cfg(target_os = "macos")]
        if let Some(window) = self.settings_window.take() {
            window.shutdown();
        }
        #[cfg(target_os = "macos")]
        if let Some(window) = self.manual_window.take() {
            window.shutdown();
        }
        #[cfg(target_os = "macos")]
        if let Some(window) = self.reference_window.take() {
            window.shutdown();
        }
        #[cfg(target_os = "macos")]
        if let Some(window) = self.color_picker.take() {
            window.shutdown();
        }
        #[cfg(target_os = "macos")]
        if let Some(window) = self.color_palette.take() {
            window.shutdown();
        }
        self.welcome_view = None;
        self.audio.stop_all();
        for (_, mut state) in self.windows.drain() {
            state.shutdown();
        }
        if let Some(mut fallback) = self.fallback_menu.take() {
            fallback.shutdown();
        }
        self.quitting = true;
        event_loop.exit();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.bootstrapped {
            return;
        }
        self.bootstrapped = true;
        crate::storage::clear_run_cache();
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        if self.tray.is_none() {
            self.tray = Some(crate::tray::install(self.proxy.clone(), &self.ui_locale));
        }
        let file = self.initial_file.take();
        let interactive = self.interactive;
        if let Some(path) = &file {
            let path_ref = std::path::Path::new(path);
            if crate::crapp::is_crapp_path(path_ref) {
                self.startup_file = Some((path.clone(), Instant::now()));
                if !self.open_project_path(event_loop, path_ref, ProjectOpenMode::Run) {
                    self.show_welcome(event_loop);
                }
                if self.windows.is_empty() && !self.welcome_visible() {
                    event_loop.exit();
                }
                return;
            }
            if crate::cram::is_cram_path(path_ref) {
                self.startup_file = Some((path.clone(), Instant::now()));
                if !self.import_cram(event_loop, path_ref) {
                    self.show_welcome(event_loop);
                }
                if self.windows.is_empty() && !self.welcome_visible() {
                    event_loop.exit();
                }
                return;
            }
        }
        if file.is_none() && interactive {
            // A fresh interactive launch lands on the welcome screen instead of
            // an untitled document.
            self.show_welcome(event_loop);
        } else {
            let start_back = file.is_none() && interactive;
            let print_help = !interactive && file.is_none();
            if let Some(path) = &file {
                self.startup_file = Some((path.clone(), Instant::now()));
            }
            self.create_window(
                event_loop,
                WindowSpec {
                    file,
                    project: None,
                    new_language: None,
                    start_back,
                    focus: true,
                    print_help,
                    reusable: true,
                },
            );
        }
        if self.windows.is_empty() && !self.welcome_visible() {
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let welcome_event = self
            .welcome_view
            .as_ref()
            .is_some_and(|welcome| welcome.window_id() == id);
        if welcome_event {
            let close = self
                .welcome_view
                .as_mut()
                .is_some_and(|welcome| welcome.on_event(&event));
            if close {
                self.close_welcome();
                if self.windows.is_empty() {
                    #[cfg(any(target_os = "windows", target_os = "linux"))]
                    {
                        if self.tray.is_none() {
                            event_loop.exit();
                        }
                    }
                }
            }
            return;
        }

        #[cfg(not(target_os = "macos"))]
        if let Some(viewer) = self.viewer.as_mut() {
            if viewer.window_id() == id {
                if viewer.on_event(&event) {
                    self.viewer = None;
                }
                return;
            }
        }

        #[cfg(not(target_os = "macos"))]
        if let Some(settings) = self.settings.as_mut() {
            if settings.window_id() == id {
                if settings.on_event(&event) {
                    self.settings = None;
                }
                return;
            }
        }

        #[cfg(not(target_os = "macos"))]
        if let Some(palette) = self.color_palette.as_mut() {
            if palette.window_id() == id {
                if palette.on_event(&event) {
                    self.color_palette = None;
                }
                return;
            }
        }

        match &event {
            WindowEvent::CloseRequested => {
                #[cfg(any(target_os = "windows", target_os = "linux"))]
                {
                    // Closing a window hides it to the tray instead of
                    // destroying it; Quit from the tray does a real exit.
                    if let Some(state) = self.windows.get(&id) {
                        state.window.set_visible(false);
                        return;
                    }
                }
                self.close_window(event_loop, id);
                return;
            }
            WindowEvent::Focused(focused) => {
                if *focused {
                    self.on_focus_gained(id);
                } else {
                    self.on_focus_lost(id);
                }
                if let Some(state) = self.windows.get_mut(&id) {
                    state.input.set_focused(*focused);
                }
                return;
            }
            _ => {}
        }

        let Some(state) = self.windows.get_mut(&id) else {
            return;
        };
        match &event {
            WindowEvent::KeyboardInput { event: key, .. } => {
                if key.state == ElementState::Pressed
                    && !key.repeat
                    && matches!(&key.logical_key, Key::Named(NamedKey::Escape))
                {
                    if state.editor_visible() {
                        if state.editor_is_composing() {
                            return;
                        }
                        if state.editor_cancel_overlay() {
                            return;
                        }
                    }
                    state.toggle_page();
                    return;
                }
                if state.editor_visible() {
                    if state.editor_event(&event) {
                        state.window.request_redraw();
                    }
                    return;
                }
                if state.is_animating() {
                    return;
                }
                if let Some(name) = key_name(&key.logical_key, &key.physical_key) {
                    match key.state {
                        ElementState::Pressed if !key.repeat => state.input.press_key(&name),
                        ElementState::Released => state.input.release_key(&name),
                        _ => {}
                    }
                }
            }
            WindowEvent::Ime(_) => {
                if state.editor_visible() && state.editor_event(&event) {
                    state.window.request_redraw();
                }
            }
            WindowEvent::ModifiersChanged(_) => {
                if state.editor_visible() {
                    state.editor_event(&event);
                }
            }
            WindowEvent::HoveredFile(_) => {
                if state.editor_visible() && state.editor_drop_hovered(true) {
                    state.window.request_redraw();
                }
            }
            WindowEvent::HoveredFileCancelled => {
                if state.editor_visible() && state.editor_drop_hovered(false) {
                    state.window.request_redraw();
                }
            }
            WindowEvent::DroppedFile(path) => {
                if state.editor_visible() && state.editor_drop_file(path) {
                    state.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                state.pointer = (position.x as f32, position.y as f32);
                if state.editor_visible() {
                    if state.editor_mouse_move(position.x as f32, position.y as f32) {
                        state.window.request_redraw();
                    }
                } else {
                    state.input.set_mouse_pos(position.x, position.y);
                }
            }
            WindowEvent::MouseInput {
                state: element,
                button,
                ..
            } => {
                let (x, y) = state.pointer;
                if state.editor_visible() {
                    if *button == MouseButton::Left {
                        let changed = match element {
                            ElementState::Pressed => state.editor_mouse_press(x, y),
                            ElementState::Released => state.editor_mouse_release(),
                        };
                        if changed {
                            state.window.request_redraw();
                        }
                    } else if *button == MouseButton::Right && *element == ElementState::Pressed {
                        if state.editor_mouse_right_press(x, y) {
                            state.window.request_redraw();
                        }
                    }
                } else if let Some(name) = mouse_name(*button) {
                    match element {
                        ElementState::Pressed => state.input.press_mouse(name),
                        ElementState::Released => state.input.release_mouse(name),
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if state.editor_visible() {
                    let pointer_x = state.pointer.0;
                    let pointer_y = state.pointer.1;
                    let changed = match delta {
                        MouseScrollDelta::LineDelta(_, y) => {
                            state.editor_wheel_lines(*y, pointer_x, pointer_y)
                        }
                        MouseScrollDelta::PixelDelta(pos) => {
                            state.editor_wheel_pixels(pos.y as f32, pointer_x, pointer_y)
                        }
                    };
                    if changed {
                        state.window.request_redraw();
                    }
                }
            }
            WindowEvent::Resized(size) => {
                state.resize_surface(size.width, size.height);
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                state.input.scale_factor.set(*scale_factor);
                let size = state.window.inner_size();
                state.resize_surface(size.width, size.height);
            }
            WindowEvent::RedrawRequested => state.render(),
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Menu(event) => {
                let Some(key) = MenuManager::parse_owner(&event.id) else {
                    return;
                };
                if key == 0 {
                    if let Some(fallback) = self.fallback_menu.as_mut() {
                        fallback.queue_event(&event);
                    }
                } else if let Some(id) = self.window_by_key(key) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.menu.borrow_mut().queue_event(&event);
                    }
                }
            }
            #[cfg(any(target_os = "windows", target_os = "linux"))]
            UserEvent::Tray(action) => self.handle_tray_action(event_loop, action),
            UserEvent::Reopen => {
                if let Some(id) = self
                    .last_focused
                    .filter(|id| self.windows.contains_key(id))
                    .or_else(|| self.order.last().copied())
                {
                    self.focus_window(id);
                } else {
                    self.show_welcome(event_loop);
                }
            }
            UserEvent::Stdin(line) => self.route_stdin(line),
            UserEvent::PreferencesChanged(change) => self.apply_preference(event_loop, change),
            UserEvent::SettingsClosed => self.on_settings_closed(),
            UserEvent::Welcome(action) => self.handle_welcome(event_loop, action),
            UserEvent::WelcomeRefresh => self.refresh_welcome(),
            UserEvent::WelcomeClosed => {}
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            UserEvent::ColorPicked { window_key, rgb } => {
                if let Some(id) = self.window_by_key(window_key) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.insert_color_from_picker(rgb);
                    }
                    self.focus_window(id);
                }
                #[cfg(target_os = "macos")]
                {
                    self.color_target = None;
                }
            }
            UserEvent::ColorNamePicked { window_key, name } => {
                if let Some(id) = self.window_by_key(window_key) {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.insert_color_name(&name);
                    }
                    self.focus_window(id);
                }
                #[cfg(target_os = "macos")]
                {
                    self.color_target = None;
                }
            }
            #[cfg(target_os = "macos")]
            UserEvent::ColorPickerClosed => self.on_color_window_closed(),
            #[cfg(target_os = "macos")]
            UserEvent::ColorPaletteClosed => self.on_color_window_closed(),
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            UserEvent::ColorPicked { .. } => {}
            #[cfg(not(target_os = "macos"))]
            UserEvent::ColorPickerClosed | UserEvent::ColorPaletteClosed => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        if let Some(path) = self.pending_share.take() {
            self.share_user_script(&path);
        }
        #[cfg(target_os = "macos")]
        for path in open_events::take_opened_files() {
            if self.is_startup_duplicate(&path) {
                continue;
            }
            self.open_path(event_loop, &path);
        }
        self.flush_stdin();
        self.pump_menus(event_loop);
        if self.quitting {
            return;
        }
        let renames: Vec<(WindowId, String)> = self
            .windows
            .iter_mut()
            .filter_map(|(id, state)| state.take_pending_rename().map(|name| (*id, name)))
            .collect();
        for (id, name) in renames {
            self.apply_rename(id, &name);
        }

        let active = self.application_active();
        if self.preferences.background_windows {
            if self.app_was_active && !active {
                // Keep background scripts paused while the app is inactive,
                // but pause music instead of dropping it so it can resume.
                if self.audio.music_focus_lost() {
                    self.paused_music_window = self.focused.or(self.last_focused);
                }
                self.audio.sound_stop(None);
                for state in self.windows.values_mut() {
                    state.pause();
                }
            } else if !self.app_was_active && active {
                if self.paused_music_window.is_some() {
                    self.audio.music_focus_gained();
                    self.paused_music_window = None;
                }
                if let Some(id) = self.focused {
                    if let Some(state) = self.windows.get_mut(&id) {
                        state.resume();
                    }
                }
            }
        }
        self.app_was_active = active;

        let targets: Vec<WindowId> = if self.preferences.background_windows {
            if active {
                self.order.clone()
            } else {
                Vec::new()
            }
        } else if let Some(id) = self.focused {
            vec![id]
        } else {
            Vec::new()
        };
        let mut wake: Option<Instant> = None;
        for id in targets {
            let poll_gamepads = self.focused == Some(id);
            let deadline = self.tick_window(id, poll_gamepads);
            wake = match (wake, deadline) {
                (Some(current), Some(next)) => Some(current.min(next)),
                (None, Some(next)) => Some(next),
                (current, None) => current,
            };
        }
        if let Some(deadline) = self.preferences_save_deadline {
            if Instant::now() >= deadline {
                self.preferences_save_deadline = None;
                self.save_preferences();
            } else {
                wake = Some(wake.map_or(deadline, |current| current.min(deadline)));
            }
        }
        match wake {
            Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

/// True when the binary runs from inside an app bundle (`Crayon.app/Contents/
/// MacOS/crayon`). Finder starts apps with stdin on `/dev/null`, not a terminal,
/// so a double-click would otherwise be mistaken for a piped script launch.
fn launched_from_app_bundle() -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        exe.components()
            .any(|part| part.as_os_str().to_string_lossy().ends_with(".app"))
    })
}

/// True when a no-argument launch should open the editor rather than read a
/// script from stdin.
#[cfg(target_os = "windows")]
fn is_interactive_launch() -> bool {
    // An Explorer double-click or a console launch opens the editor; only a
    // genuinely piped stdin means "run a script from stdin".
    !stdin_is_pipe()
}

#[cfg(target_os = "windows")]
fn stdin_is_pipe() -> bool {
    use windows_sys::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_PIPE};
    use windows_sys::Win32::System::Console::{GetStdHandle, STD_INPUT_HANDLE};
    unsafe { GetFileType(GetStdHandle(STD_INPUT_HANDLE)) == FILE_TYPE_PIPE }
}

#[cfg(not(target_os = "windows"))]
fn is_interactive_launch() -> bool {
    // A desktop/Finder launch has no usable script on stdin; only a genuine
    // pipe or redirected file means "run the script from stdin".
    !stdin_is_pipe() || launched_from_app_bundle()
}

#[cfg(unix)]
fn stdin_is_pipe() -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::metadata("/dev/stdin")
        .map(|meta| {
            let kind = meta.file_type();
            kind.is_fifo() || kind.is_file()
        })
        .unwrap_or(false)
}

#[cfg(all(not(target_os = "windows"), not(unix)))]
fn stdin_is_pipe() -> bool {
    !std::io::stdin().is_terminal()
}

/// A bundled project source directory by its stem.
pub(crate) fn bundled_project_by_stem(stem: &str) -> Option<crate::bundled::BundledProject> {
    crate::bundled::list()
        .into_iter()
        .find(|project| project.stem == stem)
}

/// The directory holding the bundled (or checked-out) `examples/` scripts.
pub(crate) fn examples_dir() -> Option<std::path::PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join("../Resources/examples"),    // macOS app bundle
                dir.join("examples"),                 // Windows: examples beside the exe
                dir.join("../../examples"),           // cargo run (target/debug -> repo)
                dir.join("../share/crayon/examples"), // Linux: bin/crayon + share/crayon/examples
            ] {
                if candidate.is_dir() {
                    return Some(candidate);
                }
            }
        }
    }
    let dev = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/examples"));
    dev.is_dir().then_some(dev)
}

/// The bundled `.lua` games as `(label, path)` pairs.
///
/// Scans `<examples>/games` non-recursively at call time. Files whose stem
/// contains a dot (for example `trail.gui.lua`) are per-game assets or
/// libraries, not games. Subdirectories are ignored.
pub(crate) fn list_games() -> Vec<(String, String)> {
    let Some(dir) = examples_dir() else {
        return Vec::new();
    };
    let mut games: Vec<(String, String)> = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir.join("games")) else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("lua") {
            continue;
        }
        let label = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        // `trail.gui.lua` is an asset of `trail.lua`, not a game.
        if label.contains('.') {
            continue;
        }
        if let Some(p) = path.to_str() {
            games.push((label, p.to_string()));
        }
    }
    games.sort();
    games
}

/// The language-localized tutorial file, falling back to a stray `.crayon.txt`
/// spelling left by a rename.
pub(crate) fn tutorial_path(code: &str) -> Option<std::path::PathBuf> {
    let dir = examples_dir()?;
    let base = dir.join(format!("tutorial.{code}.crayon"));
    if base.exists() {
        return Some(base);
    }
    let legacy = dir.join(format!("tutorial.{code}.crayon.txt"));
    legacy.exists().then_some(legacy)
}

fn main() {
    let cli = Cli::parse();

    if let Some(paths) = cli.crayon_to_lua {
        let (source, destination) = (&paths[0], &paths[1]);
        if let Err(e) = crayon_to_lua(source, destination) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        println!("transpiled {source} -> {destination}");
        return;
    }

    if let Some(paths) = cli.pack_crapp {
        let (source, destination) = (&paths[0], &paths[1]);
        if let Err(e) = pack_crapp(source, destination) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        println!("packed {source} -> {destination}");
        return;
    }

    let file = cli.script;
    // Interactive launches show the editor's back side when there is no
    // script; this also decides whether the transcript sink or the terminal
    // receives output.
    let interactive = file.is_none() && is_interactive_launch();

    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let proxy = event_loop.create_proxy();
    // One process-wide menu-event handler; it only wakes the event loop.
    {
        let proxy = Mutex::new(proxy.clone());
        let _ = muda::MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            if let Ok(proxy) = proxy.lock() {
                let _ = proxy.send_event(UserEvent::Menu(event));
            }
        })));
    }
    if !interactive {
        let proxy = proxy.clone();
        thread::spawn(move || {
            use std::io::{self, BufRead};
            let stdin = io::stdin();
            for line in stdin.lock().lines() {
                match line {
                    Ok(line) => {
                        if proxy.send_event(UserEvent::Stdin(line)).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }
    // Register after the event loop exists (so NSApplication is initialized)
    // but before it runs, which is when Launch Services delivers the pending
    // "open document" Apple Event.
    #[cfg(target_os = "macos")]
    open_events::install(proxy.clone());

    let (preferences, preference_warning) = Preferences::load();
    let user_locales = crate::storage::locales_dir();
    let locales = Arc::new(LocaleRegistry::load(user_locales.as_deref()));
    let (ui_locale, locale_warnings) =
        resolve_ui_locale(cli.locale.as_deref(), &preferences.language, &locales);
    let mut startup_warning = preference_warning.map(|warning| warning.render(&ui_locale));
    for warning in locale_warnings.iter().chain(locales.warnings.iter()) {
        let message = warning.render(&ui_locale);
        startup_warning = Some(match startup_warning {
            Some(existing) => format!("{existing}; {message}"),
            None => message,
        });
    }
    let effective_paper = cli.paper.unwrap_or(preferences.paper);
    let audio = Rc::new(AudioEngine::new_with_output(
        preferences.audio_output.as_deref(),
    ));
    if let Some(requested) = preferences.audio_output.as_deref() {
        if let Some(actual) = audio.current_output_device() {
            if actual != requested {
                let message = crate::i18n::fill(
                    &ui_locale.app_text("warnings.audio_unavailable"),
                    &[("requested", requested), ("actual", &actual)],
                );
                startup_warning = Some(match startup_warning {
                    Some(existing) => format!("{existing}; {message}"),
                    None => message,
                });
            }
        }
    }
    audio.set_master_music_volume(preferences.music_volume);
    audio.set_master_sfx_volume(preferences.sfx_volume);

    let startup_file = file.clone().map(|path| (path, Instant::now()));
    let mut app = App {
        windows: HashMap::new(),
        order: Vec::new(),
        focused: None,
        last_focused: None,
        paused_music_window: None,
        installed_menu: None,
        fallback_menu: None,
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        tray: None,
        #[cfg(not(target_os = "macos"))]
        viewer: None,
        #[cfg(not(target_os = "macos"))]
        settings: None,
        #[cfg(not(target_os = "macos"))]
        color_palette: None,
        welcome_view: None,
        next_key: 1,
        bootstrapped: false,
        initial_file: file,
        interactive,
        startup_file,
        pristine: None,
        gpu: None,
        audio,
        gamepads: gilrs::Gilrs::new().ok(),
        paper: effective_paper,
        locales,
        ui_locale,
        preferences,
        preferences_save_deadline: None,
        startup_warning,
        app_was_active: true,
        proxy,
        #[cfg(target_os = "macos")]
        settings_window: None,
        #[cfg(target_os = "macos")]
        manual_window: None,
        #[cfg(target_os = "macos")]
        reference_window: None,
        #[cfg(target_os = "macos")]
        color_picker: None,
        #[cfg(target_os = "macos")]
        color_palette: None,
        #[cfg(target_os = "macos")]
        color_target: None,
        #[cfg(target_os = "macos")]
        share_picker: None,
        #[cfg(target_os = "macos")]
        pending_share: None,
        #[cfg(target_os = "macos")]
        share_archive: None,
        pending_stdin: Vec::new(),
        quitting: false,
    };
    event_loop.run_app(&mut app).expect("run");
}

#[cfg(test)]
mod tests {
    use super::initial_window_size;
    use crate::config;

    #[test]
    fn retina_display_maps_the_canvas_one_to_one() {
        // 1600x1200 physical on a 2x display = 800x600 logical points.
        let (w, h) = initial_window_size(1600, 1200, 2.0, Some((1280.0, 800.0)));
        assert_eq!((w, h), (800.0, 600.0));
    }

    #[test]
    fn tiny_canvas_gets_a_decent_window() {
        let (w, h) = initial_window_size(320, 240, 1.0, Some((1280.0, 800.0)));
        assert!((w - config::MIN_WINDOW_WIDTH as f64).abs() < 1e-6, "{w}");
        assert!((h - config::MIN_WINDOW_HEIGHT as f64).abs() < 1e-6, "{h}");
    }

    #[test]
    fn huge_canvas_fits_the_monitor_and_keeps_aspect() {
        let (w, h) = initial_window_size(8000, 6000, 1.0, Some((1280.0, 800.0)));
        let max_w = 1280.0 * config::MAX_WINDOW_SCREEN_FRACTION;
        let max_h = 800.0 * config::MAX_WINDOW_SCREEN_FRACTION;
        assert!(w <= max_w + 1e-6 && h <= max_h + 1e-6, "{w}x{h}");
        assert!((w / h - 8000.0 / 6000.0).abs() < 1e-9, "{w}x{h}");
    }

    #[test]
    fn games_are_scanned_from_the_directory_without_recursing() {
        let games = crate::list_games();
        assert!(
            games
                .iter()
                .any(|(label, _)| label.eq_ignore_ascii_case("f1")),
            "{games:?}"
        );
        assert!(
            games
                .iter()
                .any(|(label, _)| label.eq_ignore_ascii_case("trail")),
            "{games:?}"
        );
        // `trail.gui.lua` is an asset/library, not a game; only top-level
        // single-dot `.lua` files count.
        assert!(
            !games
                .iter()
                .any(|(label, _)| label.eq_ignore_ascii_case("trail.gui")),
            "{games:?}"
        );

        let dir = crate::examples_dir().expect("examples dir").join("games");
        for (_, path) in &games {
            let parent = std::path::Path::new(path).parent().expect("parent");
            assert_eq!(parent, dir, "{path}");
        }
    }
}
