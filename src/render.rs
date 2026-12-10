use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use crate::audio::AudioEngine;
use crate::config as cfg;
use crate::input::InputState;
use crate::lua_api::install_lua_api;
use crate::menu::{MenuManager, UserEvent};
use crate::output::Output;
use crate::pacing::PacingState;
use crate::page::PageManager;
use crate::paper::{generate_paper, PaperStyle};
use crate::settings::SettingsStore;
use crate::shader::SHADER;

/// Print a Lua error the way a script author expects: one location line and
/// one plain-language message, without Rust types or C-stack noise.
fn print_lua_error(output: &Output, e: &mlua::Error) {
    match e {
        mlua::Error::SyntaxError { message, .. } => {
            output.error(format!("Syntax error: {message}"));
        }
        _ => output.error(format_lua_error(e)),
    }
}

fn format_lua_error(error: &mlua::Error) -> String {
    let (root, traceback) = root_error(error);
    let function = traceback.and_then(api_function);
    let location = traceback.and_then(script_location);
    let message = friendly_error(root, function.as_deref());
    match location {
        Some(location) => format!("{location}: {message}"),
        None => message,
    }
}

/// Find the original error and the most complete traceback mlua attached.
fn root_error(error: &mlua::Error) -> (&mlua::Error, Option<&str>) {
    match error {
        mlua::Error::CallbackError { traceback, cause } => {
            let (root, _) = root_error(cause.as_ref());
            (root, Some(traceback.as_str()))
        }
        mlua::Error::WithContext { cause, .. } => root_error(cause.as_ref()),
        other => (other, None),
    }
}

/// The first Rust callback in the stack (`[C]: in function 'line'`).
fn api_function(traceback: &str) -> Option<String> {
    for line in traceback.lines() {
        let line = line.trim();
        for prefix in ["[C]: in function '", "[C]: in field '", "[C]: in method '"] {
            if let Some(name) = line.strip_prefix(prefix) {
                return name.strip_suffix('\'').map(str::to_string);
            }
        }
    }
    None
}

/// First script frame: `file:line`, plus its function name when available.
fn script_location(traceback: &str) -> Option<String> {
    for line in traceback.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("stack traceback:")
            || line.starts_with("[C]:")
            || line.starts_with("(...")
        {
            continue;
        }
        let Some((head, tail)) = line.rsplit_once(": ") else {
            continue;
        };
        let Some((path, line_no)) = head.rsplit_once(':') else {
            continue;
        };
        if !line_no.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let name = tail
            .strip_prefix("in function '")
            .or_else(|| tail.strip_prefix("in method '"))
            .or_else(|| tail.strip_prefix("in field '"))
            .or_else(|| tail.strip_prefix("in local '"))
            .or_else(|| tail.strip_prefix("in upvalue '"))
            .and_then(|rest| rest.strip_suffix('\''));
        return Some(match name {
            Some(name) => format!("{path}:{line_no} ({name})"),
            None => format!("{path}:{line_no}"),
        });
    }
    None
}

fn friendly_error(root: &mlua::Error, function: Option<&str>) -> String {
    let display = function.map(api_display_name).unwrap_or_default();
    match root {
        mlua::Error::BadArgument {
            to,
            pos,
            name,
            cause,
        } => {
            let func = to
                .as_deref()
                .map(api_display_name)
                .filter(|name| !name.is_empty())
                .unwrap_or(display);
            let param = name
                .as_deref()
                .map(str::to_string)
                .or_else(|| function.and_then(|f| api_param(f, *pos).map(str::to_string)));
            let argument = match param {
                Some(param) => format!("argument {pos} ({param})"),
                None => format!("argument {pos}"),
            };
            let problem = friendly_cause(cause);
            if func.is_empty() {
                format!("{argument} {problem}")
            } else {
                format!("{func}: {argument} {problem}")
            }
        }
        mlua::Error::FromLuaConversionError { from, to, .. } => {
            let message = format!(
                "expected a {}, got {}",
                friendly_type(to),
                friendly_lua_type(from)
            );
            if display.is_empty() {
                message
            } else {
                format!("{display}: {message}")
            }
        }
        mlua::Error::RuntimeError(message) => clean_message(message),
        other => clean_message(&other.to_string()),
    }
}

fn friendly_cause(cause: &mlua::Error) -> String {
    match cause {
        mlua::Error::FromLuaConversionError { from, to, .. } => {
            let expected = friendly_type(to);
            let got = friendly_lua_type(from);
            if got == "nil" {
                format!("is missing (expected a {expected})")
            } else {
                format!("must be a {expected}, got {got}")
            }
        }
        mlua::Error::BadArgument { .. } => friendly_error(cause, None),
        other => clean_message(&other.to_string()),
    }
}

fn clean_message(message: &str) -> String {
    let message = message.strip_prefix("runtime error: ").unwrap_or(message);
    message.lines().next().unwrap_or(message).trim().to_string()
}

fn friendly_type(rust_type: &str) -> &'static str {
    let lower = rust_type.to_ascii_lowercase();
    if [
        "f32", "f64", "i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64", "usize",
        "integer", "number",
    ]
    .iter()
    .any(|name| lower.contains(name))
    {
        "number"
    } else if lower.contains("string") || lower.contains("str") {
        "string"
    } else if lower.contains("bool") {
        "boolean"
    } else if lower.contains("table") {
        "table"
    } else if lower.contains("function") {
        "function"
    } else {
        "value"
    }
}

fn friendly_lua_type(lua_type: &str) -> &str {
    match lua_type {
        "integer" | "number" => "number",
        other => other,
    }
}

/// Turn bare table-field callbacks into their documented API names.
fn api_display_name(function: &str) -> String {
    match function {
        "print" | "println" | "draw" | "at" | "newline" | "attributes" | "measure" | "pos" => {
            format!("text.{function}")
        }
        "speed" | "w" | "h" => format!("canvas.{function}"),
        "reset" => "canvas.reset".into(),
        "add" | "submenu" | "item" | "separator" | "remove" | "set_enabled" | "set_checked"
        | "set_label" => format!("menu.{function}"),
        "loop" | "tempo" | "playing" | "pause" => format!("music.{function}"),
        "start" | "pitch" | "play" | "stop" => format!("sound.{function}"),
        other => other.to_string(),
    }
}

/// Parameter names for the common API functions, used to turn mlua's
/// "bad argument #3" into something a script author can act on.
fn api_param(function: &str, pos: usize) -> Option<&'static str> {
    let index = pos.checked_sub(1)?;
    let params: &[&str] = match function {
        "pen" => &["color", "radius"],
        "thickness" => &["radius"],
        "line" => &["x1", "y1", "x2", "y2"],
        "dot" | "plot" => &["x", "y", "color"],
        "blot" => &["x", "y"],
        "circle" => &["cx", "cy", "r"],
        "arc" => &["cx", "cy", "r", "start", "end"],
        "rect" | "fullrect" => &["x", "y", "w", "h"],
        "fullcircle" => &["cx", "cy", "r", "color"],
        "fullarc" => &["cx", "cy", "r", "start", "end", "color"],
        "flood_fill" => &["x", "y"],
        "flip_on" => &["fps"],
        "fps" => &["fps"],
        "save_png" => &["path"],
        "drawtext" => &["text", "attributes", "color"],
        "print" | "println" => &["text", "options"],
        "draw" => &["text", "x", "y", "options"],
        "at" => &["x", "y"],
        "newline" => &["count"],
        "attributes" => &["options"],
        "measure" => &["text", "options"],
        "speed" => &["speed"],
        "reset" => &["width", "height"],
        "key" | "keydown" | "keyup" | "mouse_down" | "mouse_click" | "gp" | "gpdown" | "gpup"
        | "gpaxis" => &["name"],
        "add" => &["title", "items"],
        "submenu" => &["parent", "title", "items"],
        "item" => &["parent", "label", "options"],
        "separator" | "remove" => &["handle"],
        "set_enabled" => &["handle", "enabled"],
        "set_checked" => &["handle", "checked"],
        "set_label" => &["handle", "label"],
        "playmusic" => &["path"],
        "playsound" => &["sound"],
        "playnote" => &["note", "duration"],
        "help" => &["topic"],
        "loop" => &["enabled"],
        "tempo" => &["tempo"],
        "volume" => &["value"],
        "play" | "start" => &["id", "options"],
        "pitch" => &["voice", "pitch"],
        "stop" => &["voice"],
        _ => return None,
    };
    params.get(index).copied()
}

/// GPU objects shared by the drawing window and the console window.
pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
}

/// Build the paper-multiply pipeline used by both windows.
pub fn create_paper_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bgl"),
        entries: &[
            tex_entry(0),
            tex_entry(1),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("pl"),
        bind_group_layouts: &[&bind_group_layout],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: "vs_main",
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: "fs_main",
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    (pipeline, bind_group_layout)
}

pub fn create_linear_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

pub struct State {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub config: wgpu::SurfaceConfiguration,
    pub pipeline: wgpu::RenderPipeline,
    pub bind_group_layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    pub paper_texture: wgpu::Texture,
    pub crayon_texture: wgpu::Texture,
    /// Owns native menus and the Lua registry keys behind their callbacks.
    pub menu: Rc<RefCell<MenuManager>>,
    pub lua: mlua::Lua,
    /// Restricted globals used for `.crayon` chunks (`io`/`os`/`load`/`dofile`
    /// and friends are absent). `.lua` chunks use the real globals.
    pub crayon_env: mlua::Table,
    pub pages: Rc<RefCell<PageManager>>,
    pub pacing: Rc<PacingState>,
    pub input: Rc<InputState>,
    pub audio: Rc<AudioEngine>,
    /// Persistent values for the script currently open (`<console>` otherwise).
    pub settings: Rc<RefCell<crate::settings::SettingsStore>>,
    pub active_thread: Option<mlua::Thread>,
    pub pending_reset: Rc<RefCell<Option<(u32, u32)>>>,
    pub paper_style: PaperStyle,
    /// Interactive `.crayon` input collected while a `loop`/`if` block is open.
    pub pending: String,
    /// Console/terminal output sink.
    pub output: Output,
}

impl State {
    pub fn new(
        window: Arc<Window>,
        file: Option<String>,
        paper_style: PaperStyle,
        proxy: EventLoopProxy<UserEvent>,
        output: Output,
    ) -> (Self, GpuContext) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("adapter");
        // Request the adapter's real limits (rather than the conservative
        // WebGPU defaults) so a window spanning several monitors still has
        // headroom for its surface texture. Canvas textures are separately
        // clamped to MAX_CANVAS_DIMENSION.
        let adapter_limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("device"),
                required_limits: adapter_limits,
                ..Default::default()
            },
            None,
        ))
        .expect("device");

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: cfg::MAX_FRAME_LATENCY,
        };
        surface.configure(&device, &config);

        let gpu = GpuContext {
            instance,
            adapter,
            device: Arc::new(device),
            queue: Arc::new(queue),
        };
        let device = gpu.device.clone();
        let queue = gpu.queue.clone();

        let pages = Rc::new(RefCell::new(PageManager::new(
            cfg::DEFAULT_CANVAS_WIDTH.max(cfg::MIN_CANVAS_DIMENSION),
            cfg::DEFAULT_CANVAS_HEIGHT.max(cfg::MIN_CANVAS_DIMENSION),
        )));
        let pacing = Rc::new(PacingState::new());
        let pending_reset: Rc<RefCell<Option<(u32, u32)>>> = Rc::new(RefCell::new(None));
        let input = Rc::new(InputState::new(config.width, config.height));
        let audio = Rc::new(AudioEngine::new());

        // Textures follow the canvas, not the window surface: the canvas may
        // be a different size (and is scaled to fit during rendering).
        let (canvas_w, canvas_h) = {
            let pm = pages.borrow();
            let c = pm.displayed_ref().expect("initial canvas");
            (c.width, c.height)
        };
        let paper_data = generate_paper(paper_style, canvas_w, canvas_h);
        let paper_texture =
            create_texture(&device, &queue, canvas_w, canvas_h, &paper_data, "paper");
        let crayon_texture = {
            let pm = pages.borrow();
            let c = pm.displayed_ref().expect("initial canvas");
            create_texture(&device, &queue, canvas_w, canvas_h, &c.pixels, "crayon")
        };

        let (pipeline, bind_group_layout) = create_paper_pipeline(&device, format);
        let sampler = create_linear_sampler(&device);

        let bind_group = build_bind_group(
            &device,
            &bind_group_layout,
            &paper_texture,
            &crayon_texture,
            &sampler,
        );

        let menu = Rc::new(RefCell::new(MenuManager::new(Some(&window))));

        // Route native menu clicks through winit so `ControlFlow::Wait` wakes
        // up and Lua callbacks run between frames, not inside AppKit/Win32.
        // The mutex makes the handler `Sync` on Windows, where winit's
        // `EventLoopProxy` is only `Send`.
        {
            let proxy = Mutex::new(proxy);
            let _ = muda::MenuEvent::set_event_handler(Some(Arc::new(move |event| {
                if let Ok(proxy) = proxy.lock() {
                    let _ = proxy.send_event(UserEvent::Menu(event));
                }
            })));
        }

        let lua = mlua::Lua::new();
        let settings = Rc::new(RefCell::new(SettingsStore::load(file.as_deref())));
        if let Some(error) = settings.borrow_mut().take_error() {
            output.error(error);
        }
        install_lua_api(
            &lua,
            pages.clone(),
            pacing.clone(),
            input.clone(),
            pending_reset.clone(),
            audio.clone(),
            menu.clone(),
            settings.clone(),
            output.clone(),
        )
        .expect("lua setup");
        let crayon_env =
            crate::lua_api::install_crayon_sandbox(&lua).expect("crayon sandbox setup");

        let mut state = Self {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            bind_group_layout,
            bind_group,
            paper_texture,
            crayon_texture,
            menu,
            lua,
            crayon_env,
            pages,
            pacing,
            input,
            audio,
            settings,
            active_thread: None,
            pending_reset,
            paper_style,
            pending: String::new(),
            output,
        };

        if let Some(path) = file {
            state.load_script_file(&path);
        } else if !state.output.is_console() {
            // The console has its own welcome and scrollback; piped/terminal
            // users still get the full reference printed up front.
            state.output.line(crate::help::help_text());
        }
        (state, gpu)
    }

    /// Read `path` and run it as a Lua or `.crayon` chunk.
    fn load_script_file(&mut self, path: &str) {
        match std::fs::read_to_string(path) {
            Ok(src) => {
                let is_crayon = std::path::Path::new(path)
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("crayon"))
                    .unwrap_or(false);
                // Name the Lua chunk after the script so errors and
                // tracebacks point at the user's file, not Rust call sites.
                let chunk_name = format!("@{path}");
                if is_crayon {
                    let lua_src = crate::crayon_lang::transpile(&src);
                    self.start_chunk(&lua_src, &chunk_name, true);
                } else {
                    self.start_chunk(&src, &chunk_name, false);
                }
            }
            Err(e) => self
                .output
                .error(format!("Could not read script '{path}': {e}")),
        }
    }

    /// Open `path` as a new document: a clean canvas and menu bar, its own
    /// persistent settings, and then the script itself.
    pub fn open_script(&mut self, path: &str) {
        let mut settings = crate::settings::SettingsStore::load(Some(path));
        if let Some(error) = settings.take_error() {
            self.output.error(error);
        }
        *self.settings.borrow_mut() = settings;

        self.pages.borrow_mut().reset(
            crate::config::DEFAULT_CANVAS_WIDTH,
            crate::config::DEFAULT_CANVAS_HEIGHT,
        );
        self.menu.borrow_mut().clear();
        self.audio.stop_all();
        *self.pending_reset.borrow_mut() = None;
        self.pending.clear();
        self.pacing.speed.set(crate::config::DEFAULT_SPEED);
        self.active_thread = None;
        self.load_script_file(path);
    }

    pub fn start_chunk(&mut self, src: &str, name: &str, sandboxed: bool) {
        let chunk = self.lua.load(src).set_name(name);
        let chunk = if sandboxed {
            chunk.set_environment(self.crayon_env.clone())
        } else {
            chunk
        };
        match chunk.into_function() {
            Ok(f) => match self.lua.create_thread(f) {
                Ok(t) => self.active_thread = Some(t),
                Err(e) => print_lua_error(&self.output, &e),
            },
            Err(e) => print_lua_error(&self.output, &e),
        }
    }

    pub fn apply_pending_reset(&mut self) {
        let want = *self.pending_reset.borrow();
        if let Some((w, h)) = want {
            self.pages.borrow_mut().reset(w.max(1), h.max(1));
            *self.pending_reset.borrow_mut() = None;
        }
    }

    pub fn tick_lua(&mut self) {
        if !self.pacing.ready() {
            return;
        }
        self.pacing.reset_frame();
        let Some(t) = self.active_thread.take() else {
            return;
        };
        let result = t.resume::<()>(());
        self.input.clear_edges();
        match result {
            Ok(_) => {
                if t.status() == mlua::ThreadStatus::Resumable {
                    self.active_thread = Some(t);
                } else {
                    self.pacing.next_frame.set(None);
                }
            }
            Err(e) => {
                print_lua_error(&self.output, &e);
                self.pacing.next_frame.set(None);
            }
        }
    }

    /// Call Lua callbacks for native menu clicks queued by the event loop.
    ///
    /// The menu borrow is released before each call so a callback may add,
    /// remove, or clear menus (including its own entry).
    pub fn pump_menu_events(&mut self) {
        let handles = self.menu.borrow_mut().drain_events();
        for handle in handles {
            let callback = self.menu.borrow().callback(&self.lua, handle);
            if let Some(callback) = callback {
                if let Err(e) = callback.call::<()>(()) {
                    print_lua_error(&self.output, &e);
                }
            }
        }
    }

    pub fn handle_line(&mut self, line: String) {
        let trimmed = line.trim();

        // While a block is open, `cancel` discards the unfinished input.
        if !self.pending.is_empty() && trimmed.eq_ignore_ascii_case("cancel") {
            self.pending.clear();
            self.output.line("(input cancelled)");
            return;
        }
        if self.pending.is_empty() && trimmed.eq_ignore_ascii_case("cancel") {
            self.output.line("(nothing to cancel)");
            return;
        }

        // A fresh line is a command; blank lines are ignored. Inside an open
        // block, blank lines are kept as part of the source.
        if self.pending.is_empty() {
            if trimmed.is_empty() {
                return;
            }
            if trimmed == "help" {
                self.output.line(crate::help::help_text());
                return;
            }
            if self.active_thread.is_some() {
                self.output.error("(busy drawing — wait or close window)");
                return;
            }
        }

        if !self.pending.is_empty() {
            self.pending.push('\n');
        }
        self.pending.push_str(&line);

        // Multi-line `.crayon` blocks are collected until every `loop`/`if`
        // has its matching `end`. Single complete commands run immediately.
        if !crate::crayon_lang::is_complete(&self.pending) {
            return;
        }

        let src = std::mem::take(&mut self.pending);
        let lua_src = crate::crayon_lang::transpile(&src);
        let chunk_name = if self.output.is_console() {
            "=console"
        } else {
            "=stdin"
        };
        self.start_chunk(&lua_src, chunk_name, true);
    }

    pub fn ensure_textures(&mut self) {
        let (w, h) = {
            let pm = self.pages.borrow();
            let Some(c) = pm.displayed_ref() else { return };
            (c.width, c.height)
        };
        if self.crayon_texture.width() == w && self.crayon_texture.height() == h {
            return;
        }
        let paper_data = generate_paper(self.paper_style, w, h);
        self.paper_texture = create_texture(&self.device, &self.queue, w, h, &paper_data, "paper");
        let crayon_pixels = {
            let pm = self.pages.borrow();
            pm.displayed_ref().unwrap().pixels.clone()
        };
        self.crayon_texture =
            create_texture(&self.device, &self.queue, w, h, &crayon_pixels, "crayon");
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        self.bind_group = build_bind_group(
            &self.device,
            &self.bind_group_layout,
            &self.paper_texture,
            &self.crayon_texture,
            &sampler,
        );
    }

    pub fn upload_crayon(&mut self) {
        let (need, w, h) = {
            let pm = self.pages.borrow();
            let Some(c) = pm.displayed_ref() else { return };
            (pm.dirty, c.width, c.height)
        };
        if !need {
            return;
        }
        if self.crayon_texture.width() != w || self.crayon_texture.height() != h {
            return;
        }
        {
            let pm = self.pages.borrow();
            let c = pm.displayed_ref().unwrap();
            self.queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &self.crayon_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &c.pixels,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(c.width * 4),
                    rows_per_image: Some(c.height),
                },
                wgpu::Extent3d {
                    width: c.width,
                    height: c.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.pages.borrow_mut().dirty = false;
    }

    pub fn render(&mut self) {
        self.ensure_textures();
        self.upload_crayon();

        let output = match self.surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::Lost) | Err(wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("enc") });

        let (canvas_w, canvas_h) = {
            let pm = self.pages.borrow();
            match pm.displayed_ref() {
                Some(c) => (c.width as f32, c.height as f32),
                None => (1.0, 1.0),
            }
        };
        let target_w = self.config.width as f32;
        let target_h = self.config.height as f32;
        let canvas_aspect = canvas_w / canvas_h;
        let target_aspect = target_w / target_h;
        let (vp_w, vp_h) = if target_aspect > canvas_aspect {
            (target_h * canvas_aspect, target_h)
        } else {
            (target_w, target_w / canvas_aspect)
        };
        let vp_x = (target_w - vp_w) * 0.5;
        let vp_y = (target_h - vp_h) * 0.5;

        let letterbox = wgpu::Color {
            r: cfg::LETTERBOX_COLOR[0],
            g: cfg::LETTERBOX_COLOR[1],
            b: cfg::LETTERBOX_COLOR[2],
            a: 1.0,
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(letterbox),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_viewport(vp_x, vp_y, vp_w.max(1.0), vp_h.max(1.0), 0.0, 1.0);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }
}

pub fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub fn create_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    w: u32,
    h: u32,
    data: &[u8],
    label: &str,
) -> wgpu::Texture {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::ImageCopyTexture {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::ImageDataLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    tex
}

pub fn build_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    paper: &wgpu::Texture,
    crayon: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let pv = paper.create_view(&Default::default());
    let cv = crayon.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&pv),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&cv),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

#[cfg(test)]
#[allow(clippy::arc_with_non_send_sync)] // mlua's error type stores Arc internally
mod tests {
    use super::format_lua_error;
    use mlua::Error;
    use std::sync::Arc;

    fn conversion(from: &'static str, to: &str) -> Error {
        Error::BadArgument {
            to: None,
            pos: 3,
            name: None,
            cause: Arc::new(Error::FromLuaConversionError {
                from,
                to: to.to_string(),
                message: None,
            }),
        }
    }

    fn callback(cause: Error) -> Error {
        Error::CallbackError {
            traceback: "stack traceback:\n\t[C]: in function 'line'\n\t/tmp/example.lua:4: in local 'draw'\n\t/tmp/example.lua:9: in main chunk\n".into(),
            cause: Arc::new(cause),
        }
    }

    fn lua_callback(cause: Error) -> Error {
        Error::CallbackError {
            traceback: "stack traceback:\n\t/tmp/example.lua:4: in local 'draw'\n\t/tmp/example.lua:9: in main chunk\n".into(),
            cause: Arc::new(cause),
        }
    }

    #[test]
    fn bad_argument_names_the_function_and_parameter() {
        assert_eq!(
            format_lua_error(&callback(conversion("string", "f64"))),
            "/tmp/example.lua:4 (draw): line: argument 3 (x2) must be a number, got string"
        );
    }

    #[test]
    fn missing_argument_is_reported_as_missing() {
        assert_eq!(
            format_lua_error(&callback(conversion("nil", "f64"))),
            "/tmp/example.lua:4 (draw): line: argument 3 (x2) is missing (expected a number)"
        );
    }

    #[test]
    fn custom_api_messages_keep_their_prefix() {
        let error = callback(Error::RuntimeError(
            "pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)".into(),
        ));
        assert_eq!(
            format_lua_error(&error),
            "/tmp/example.lua:4 (draw): pen: unknown color 'blurple' (use an X11 name or #RGB/#RRGGBB)"
        );
    }

    #[test]
    fn plain_lua_errors_keep_the_script_location() {
        let error = lua_callback(Error::RuntimeError(
            "attempt to call a nil value (global 'nope')".into(),
        ));
        assert_eq!(
            format_lua_error(&error),
            "/tmp/example.lua:4 (draw): attempt to call a nil value (global 'nope')"
        );
    }
}
