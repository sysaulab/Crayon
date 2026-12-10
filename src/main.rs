mod audio;
mod brush;
mod canvas;
mod colors;
mod config;
mod console;
mod crayon_lang;
mod help;
mod input;
mod lua_api;
mod menu;
#[cfg(target_os = "macos")]
mod open_events;
mod output;
mod pacing;
mod page;
mod paper;
mod render;
mod settings;
mod shader;
mod text;

use std::io::IsTerminal;
use std::sync::mpsc;
use std::thread;

use clap::Parser;
use console::{ConsoleCommand, ConsoleWindow};
use menu::UserEvent;
use output::Output;
use paper::PaperStyle;
use render::{GpuContext, State};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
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
    /// Script to run (.lua or .crayon). Without one, the Crayon console opens.
    #[arg(value_name = "SCRIPT")]
    script: Option<String>,

    /// Paper style: subtle (default), parchment, or none.
    #[arg(long, value_enum, default_value = "subtle")]
    paper: PaperStyle,

    /// Open the Crayon console window even for script runs or non-terminal stdin.
    #[arg(long)]
    console: bool,

    /// Transpile a .crayon file to Lua and exit without opening a window.
    #[arg(
        long = "crayon-to-lua",
        value_names = ["SOURCE", "DESTINATION"],
        num_args = 2,
        conflicts_with = "script"
    )]
    crayon_to_lua: Option<Vec<String>>,
}

/// Transpile `source` and write the Lua to `destination`.
fn crayon_to_lua(source: &str, destination: &str) -> Result<(), String> {
    let src =
        std::fs::read_to_string(source).map_err(|e| format!("cannot read '{source}': {e}"))?;
    let mut lua = crate::crayon_lang::transpile(&src);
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

struct App {
    state: Option<State>,
    gpu: Option<GpuContext>,
    output: Output,
    console: Option<ConsoleWindow>,
    console_tx: mpsc::Sender<ConsoleCommand>,
    console_rx: mpsc::Receiver<ConsoleCommand>,
    stdin_rx: mpsc::Receiver<String>,
    file: Option<String>,
    paper: PaperStyle,
    interactive: bool,
    /// `--console` was passed, so opening a document keeps the console.
    console_forced: bool,
    proxy: EventLoopProxy<UserEvent>,
}

/// Cue for the interactive `.crayon` prompt.
fn print_prompt(continuation: bool) {
    use std::io::Write;
    print!("{}", if continuation { "...> " } else { "crayon> " });
    let _ = std::io::stdout().flush();
}

impl App {
    /// Create the console window once the app is up and no document took over.
    /// Deferring it from `resumed` means a Finder document launch is seen by
    /// `about_to_wait` first and never creates a console that closes instantly.
    fn ensure_console(&mut self, event_loop: &ActiveEventLoop) {
        if !self.interactive || self.console.is_some() || self.state.is_none() {
            return;
        }
        let console_window = std::sync::Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title(config::CONSOLE_TITLE)
                        .with_inner_size(LogicalSize::new(
                            config::CONSOLE_WINDOW_WIDTH,
                            config::CONSOLE_WINDOW_HEIGHT,
                        ))
                        .with_min_inner_size(LogicalSize::new(
                            config::CONSOLE_MIN_WIDTH,
                            config::CONSOLE_MIN_HEIGHT,
                        )),
                )
                .expect("console window"),
        );
        let console = {
            let gpu = self.gpu.as_ref().expect("gpu context");
            ConsoleWindow::new(
                gpu,
                console_window.clone(),
                self.paper,
                self.output.clone(),
                self.console_tx.clone(),
            )
        };
        self.console = Some(console);
        console_window.focus_window();
        console_window.request_redraw();
    }

    fn request_exit(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(s) = self.state.as_mut() {
            s.menu.borrow_mut().shutdown();
            s.audio.stop_all();
        }
        event_loop.exit();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Wayland and some platforms do not report a primary monitor.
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
                .expect("window"),
        );
        if self.interactive {
            self.output
                .line("Crayon console — type .crayon commands or `help`.");
        }

        let (state, gpu) = State::new(
            window,
            self.file.clone(),
            self.paper,
            self.proxy.clone(),
            self.output.clone(),
        );
        state.input.scale_factor.set(scale);
        state
            .input
            .screen_size
            .set(monitor_logical.unwrap_or((win_w, win_h)));
        state.input.focused.set(true);
        self.gpu = Some(gpu);
        self.state = Some(state);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let is_console = self
            .console
            .as_ref()
            .is_some_and(|console| console.window.id() == id);
        if is_console {
            if matches!(&event, WindowEvent::CloseRequested) {
                self.request_exit(event_loop);
                return;
            }
            if let Some(console) = self.console.as_mut() {
                match &event {
                    WindowEvent::RedrawRequested => console.render(),
                    other => {
                        if console.handle_event(other) {
                            console.window.request_redraw();
                        }
                    }
                }
            }
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                self.request_exit(event_loop);
            }

            WindowEvent::KeyboardInput { event: ref ke, .. } => {
                if let Some(s) = self.state.as_ref() {
                    if let Some(name) = key_name(&ke.logical_key, &ke.physical_key) {
                        match ke.state {
                            ElementState::Pressed if !ke.repeat => s.input.press_key(&name),
                            ElementState::Released => s.input.release_key(&name),
                            _ => {}
                        }
                    }
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                if let Some(s) = self.state.as_ref() {
                    s.input.set_mouse_pos(position.x, position.y);
                }
            }

            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(s) = self.state.as_ref() {
                    if let Some(name) = mouse_name(button) {
                        match state {
                            ElementState::Pressed => s.input.press_mouse(name),
                            ElementState::Released => s.input.release_mouse(name),
                        }
                    }
                }
            }

            WindowEvent::Focused(focused) => {
                if let Some(s) = self.state.as_ref() {
                    s.input.set_focused(focused);
                }
            }

            WindowEvent::Resized(size) => {
                if let Some(s) = self.state.as_mut() {
                    if size.width > 0 && size.height > 0 {
                        s.config.width = size.width;
                        s.config.height = size.height;
                        s.surface.configure(&s.device, &s.config);
                        s.input.window_size.set((size.width, size.height));
                    }
                }
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(s) = self.state.as_ref() {
                    s.input.scale_factor.set(scale_factor);
                }
            }

            WindowEvent::RedrawRequested => {
                if let Some(s) = self.state.as_mut() {
                    s.render();
                }
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        if let Some(s) = self.state.as_mut() {
            match event {
                UserEvent::Menu(event) => s.menu.borrow_mut().queue_event(&event),
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // One line per event-loop turn: a complete command gets a chance to
        // start and finish (or yield) before the next line is interpreted.
        // This also lets a multi-line block accumulate without being mistaken
        // for input to a currently-running chunk.
        let mut handled = false;
        // Finder "Open With" documents arrive as Apple Events, which can land
        // before or after the startup script. An open document replaces the
        // current scene.
        // Leave queued documents for later if the app is not up yet:
        // `take_opened_files` consumes them, and a pre-`resumed` turn has no
        // state to load them into.
        #[cfg(target_os = "macos")]
        if self.state.is_some() {
            for path in open_events::take_opened_files() {
                if let Some(s) = self.state.as_mut() {
                    s.open_script(&path);
                    handled = true;
                }
                // A document launch opens the console only because Finder's
                // stdin is not a terminal; once a script arrives, treat it like
                // a script run and hide the console (unless `--console` forced it).
                if !self.console_forced {
                    self.console = None;
                    self.interactive = false;
                }
            }
        }
        // A plain interactive launch gets its console here, a turn after
        // `resumed`, so a startup document is seen first.
        self.ensure_console(event_loop);
        if let Ok(command) = self.console_rx.try_recv() {
            if let Some(s) = self.state.as_mut() {
                match command {
                    ConsoleCommand::Submit(line) => s.handle_line(line),
                    ConsoleCommand::Cancel => s.handle_line("cancel".into()),
                }
                handled = true;
            }
        }
        if let Ok(line) = self.stdin_rx.try_recv() {
            if let Some(s) = self.state.as_mut() {
                s.handle_line(line);
                handled = true;
            }
        }
        if let Some(s) = self.state.as_mut() {
            s.input.poll_gamepads();
            s.apply_pending_reset();
            s.tick_lua();
            s.pump_menu_events();
        }
        if let (Some(console), Some(state)) = (self.console.as_mut(), self.state.as_ref()) {
            let mut redraw =
                console.set_state(state.active_thread.is_some(), !state.pending.is_empty());
            redraw |= console.poll();
            redraw |= console.tick();
            if redraw || console.needs_redraw() {
                console.window.request_redraw();
            }
        }
        if handled && self.interactive && self.console.is_none() {
            if let Some(s) = self.state.as_ref() {
                print_prompt(!s.pending.is_empty());
            }
        }

        let Some(s) = self.state.as_ref() else {
            return;
        };
        let main_deadline = s.pacing.wait_until();
        let console_deadline = self.console.as_ref().and_then(|c| c.next_deadline());
        let dirty = s.pages.borrow().dirty;
        let wake = match (main_deadline, console_deadline) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };

        match wake {
            Some(t) => {
                if dirty {
                    s.window.request_redraw();
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(t));
            }
            None => {
                s.window.request_redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
            }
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

    let file = cli.script;
    // The console window is the interactive REPL, and `--console` can force it
    // for script runs or non-TTY launches.
    let interactive = cli.console
        || (file.is_none() && (std::io::stdin().is_terminal() || launched_from_app_bundle()));

    let (tx, rx) = mpsc::channel::<String>();
    if interactive {
        // The console window owns input; do not read the terminal.
        drop(tx);
    } else {
        thread::spawn(move || {
            use std::io::{self, BufRead};
            let stdin = io::stdin();
            for line in stdin.lock().lines() {
                match line {
                    Ok(l) => {
                        if tx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    let (console_tx, console_rx) = mpsc::channel::<ConsoleCommand>();
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .expect("event loop");
    // Register after the event loop exists (so NSApplication is initialized)
    // but before it runs, which is when Launch Services delivers the pending
    // "open document" Apple Event.
    #[cfg(target_os = "macos")]
    open_events::install();
    event_loop.set_control_flow(ControlFlow::Poll);
    let proxy = event_loop.create_proxy();
    let mut app = App {
        state: None,
        gpu: None,
        output: if interactive {
            Output::console()
        } else {
            Output::terminal()
        },
        console: None,
        console_tx,
        console_rx,
        stdin_rx: rx,
        file,
        paper: cli.paper,
        interactive,
        console_forced: cli.console,
        proxy,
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
}
