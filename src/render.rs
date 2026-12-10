use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::window::{CursorIcon, Window};

use crate::audio::AudioEngine;
use crate::config as cfg;
use crate::editor::{Editor, Language};
use crate::i18n::{enter_script, LocaleData, LocaleRegistry, ScriptKind};
use crate::input::InputState;
use crate::lua_api::install_lua_api;
use crate::menu::{AppAction, MenuManager, MenuMode};
use crate::output::Output;
use crate::pacing::PacingState;
use crate::page::PageManager;
use crate::paper::{generate_paper, PaperStyle};
use crate::settings::SettingsStore;
use crate::shader::SHADER;

/// Print a Lua error the way a script author expects: one location line and
/// one plain-language message, without Rust types or C-stack noise.
fn print_lua_error(output: &Output, e: &mlua::Error, locale: &LocaleData) {
    match e {
        mlua::Error::SyntaxError { message, .. } => {
            output.error(locale.error("format.syntax", &[("message", message)]));
        }
        _ => output.error(format_lua_error_for(e, locale)),
    }
}

fn is_locale_directive(line: &str) -> bool {
    line.strip_prefix("--")
        .map(|rest| {
            rest.split_whitespace()
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case("locale"))
        })
        .unwrap_or(false)
}

fn format_lua_error(error: &mlua::Error) -> String {
    let locale = crate::i18n::LocaleRegistry::embedded().english();
    format_lua_error_for(error, &locale)
}

fn format_lua_error_for(error: &mlua::Error, locale: &LocaleData) -> String {
    let (root, traceback) = root_error(error);
    let function = traceback.and_then(api_function);
    let location = traceback.and_then(script_location);
    let message = friendly_error(root, function.as_deref(), locale);
    match location {
        Some(location) => format!("{location}: {message}"),
        None => message,
    }
}

/// The source line a Lua error refers to, when it can be recovered.
fn lua_error_line(error: &mlua::Error) -> Option<usize> {
    let (root, traceback) = root_error(error);
    if let Some(location) = traceback.and_then(script_location) {
        let head = location.split(" (").next().unwrap_or(&location);
        if let Some((_, line)) = head.rsplit_once(':') {
            if let Ok(line) = line.parse::<usize>() {
                return Some(line);
            }
        }
    }
    let text = match root {
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        _ => format_lua_error(error),
    };
    scan_line_number(&text)
}

/// Find the first `:123` that looks like a source location.
fn scan_line_number(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b':' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 {
                if let Ok(line) = text[i + 1..j].parse::<usize>() {
                    let delimiter_ok =
                        j == bytes.len() || matches!(bytes[j], b':' | b' ' | b'(' | b')' | b',');
                    if delimiter_ok {
                        return Some(line);
                    }
                }
            }
        }
        i += 1;
    }
    None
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

fn friendly_error(root: &mlua::Error, function: Option<&str>, locale: &LocaleData) -> String {
    let display = function
        .map(|function| api_display_name(locale, function))
        .unwrap_or_default();
    match root {
        mlua::Error::BadArgument {
            to,
            pos,
            name,
            cause,
        } => {
            let func = to
                .as_deref()
                .map(|function| api_display_name(locale, function))
                .filter(|name| !name.is_empty())
                .unwrap_or(display);
            let param = name
                .as_deref()
                .map(str::to_string)
                .or_else(|| function.and_then(|f| api_param(f, *pos).map(str::to_string)));
            let pos_text = pos.to_string();
            let argument = match param {
                Some(param) => locale.error(
                    "format.bad_argument_named",
                    &[("pos", &pos_text), ("param", &param)],
                ),
                None => locale.error("format.bad_argument", &[("pos", &pos_text)]),
            };
            let problem = friendly_cause(cause, locale);
            if func.is_empty() {
                format!("{argument} {problem}")
            } else {
                format!("{func}: {argument} {problem}")
            }
        }
        mlua::Error::FromLuaConversionError { from, to, .. } => {
            let message = locale.error(
                "format.conversion",
                &[
                    ("expected", friendly_type(locale, to)),
                    ("got", friendly_lua_type(locale, from)),
                ],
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

fn friendly_cause(cause: &mlua::Error, locale: &LocaleData) -> String {
    match cause {
        mlua::Error::FromLuaConversionError { from, to, .. } => {
            let expected = friendly_type(locale, to);
            let got = friendly_lua_type(locale, from);
            if got == locale.type_text("nil") {
                locale.error("format.missing", &[("expected", expected)])
            } else {
                locale.error("format.must_be", &[("expected", expected), ("got", got)])
            }
        }
        mlua::Error::BadArgument { .. } => friendly_error(cause, None, locale),
        other => clean_message(&other.to_string()),
    }
}

fn clean_message(message: &str) -> String {
    let message = message.strip_prefix("runtime error: ").unwrap_or(message);
    message.lines().next().unwrap_or(message).trim().to_string()
}

fn friendly_type<'a>(locale: &'a LocaleData, rust_type: &str) -> &'a str {
    let lower = rust_type.to_ascii_lowercase();
    let canonical = if [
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
    };
    locale.type_text(canonical)
}

fn friendly_lua_type<'a>(locale: &'a LocaleData, lua_type: &'a str) -> &'a str {
    let canonical = match lua_type {
        "integer" | "number" => "number",
        other => other,
    };
    locale.type_text(canonical)
}

/// Turn bare table-field callbacks into their documented API names.
fn api_display_name(locale: &LocaleData, function: &str) -> String {
    if !locale.is_english() {
        if let Some(localized) = locale.command_local.get(function) {
            return localized.clone();
        }
        if let Some(command) = locale.canonical_command(function) {
            return locale.localized_command(command).to_string();
        }
    }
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
        other => locale
            .command_local
            .get(other)
            .cloned()
            .or_else(|| {
                locale
                    .canonical_command(other)
                    .map(|command| locale.localized_command(command).to_string())
            })
            .unwrap_or_else(|| other.to_string()),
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

/// The paper-multiply pipeline is format-dependent and reused by every window
/// that has the same surface format.
pub struct PaperPipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub bind_group_layout: wgpu::BindGroupLayout,
}

/// GPU objects shared by every window. Surfaces, textures and bind groups stay
/// per window; the device, queue, sampler and pipeline cache are app-global.
pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub sampler: wgpu::Sampler,
    pipelines: RefCell<HashMap<wgpu::TextureFormat, Rc<PaperPipeline>>>,
}

impl GpuContext {
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .ok_or("no compatible GPU adapter")?;
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("device"),
                required_limits: limits,
                ..Default::default()
            },
            None,
        ))
        .map_err(|error| format!("cannot create GPU device: {error}"))?;
        let sampler = create_linear_sampler(&device);
        Ok(Self {
            instance,
            adapter,
            device: Arc::new(device),
            queue: Arc::new(queue),
            sampler,
            pipelines: RefCell::new(HashMap::new()),
        })
    }

    pub fn pipeline(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Rc<PaperPipeline> {
        if let Some(pipeline) = self.pipelines.borrow().get(&format) {
            return pipeline.clone();
        }
        let (pipeline, bind_group_layout) = create_paper_pipeline(device, format);
        let pipeline = Rc::new(PaperPipeline {
            pipeline,
            bind_group_layout,
        });
        self.pipelines.borrow_mut().insert(format, pipeline.clone());
        pipeline
    }
}

/// Build the paper-multiply pipeline for a surface format.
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
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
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
            buffers: &[quad_vertex_layout()],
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

const QUAD_ATTRIBUTES: [wgpu::VertexAttribute; 2] = [
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: 0,
        shader_location: 0,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: 8,
        shader_location: 1,
    },
];

fn quad_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: 16,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &QUAD_ATTRIBUTES,
    }
}

/// Two triangles covering NDC [-1, 1]² with their page UVs.
const QUAD_VERTICES: [[f32; 4]; 6] = [
    [-1.0, -1.0, 0.0, 1.0],
    [1.0, -1.0, 1.0, 1.0],
    [-1.0, 1.0, 0.0, 0.0],
    [-1.0, 1.0, 0.0, 0.0],
    [1.0, -1.0, 1.0, 1.0],
    [1.0, 1.0, 1.0, 0.0],
];

fn quad_vertex_bytes() -> Vec<u8> {
    QUAD_VERTICES
        .iter()
        .flat_map(|v| v.iter().flat_map(|f| f.to_le_bytes()))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Front,
    Back,
}

struct FlipAnim {
    from: f32,
    to: f32,
    start: Instant,
}

pub struct State {
    pub key: u64,
    pub pointer: (f32, f32),
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub gpu: Rc<GpuContext>,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub config: wgpu::SurfaceConfiguration,
    pub pipeline: Rc<PaperPipeline>,
    pub bind_group: wgpu::BindGroup,
    pub paper_texture: wgpu::Texture,
    pub crayon_texture: wgpu::Texture,
    /// Editor on the back of the page.
    pub editor: Editor,
    /// 0 = front, PI = back; animates between the two.
    pub angle: f32,
    /// True when the editor side is the destination side.
    pub back_visible: bool,
    flip: Option<FlipAnim>,
    texture_side: Option<Side>,
    uniform_buffer: wgpu::Buffer,
    quad_buffer: wgpu::Buffer,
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
    /// Persistent values for the current script (`<console>` for the untitled one).
    pub settings: Rc<RefCell<crate::settings::SettingsStore>>,
    pub active_thread: Option<mlua::Thread>,
    pub pending_reset: Rc<RefCell<Option<(u32, u32)>>>,
    pub paper_style: PaperStyle,
    pub locales: Arc<LocaleRegistry>,
    pub ui_locale: Arc<LocaleData>,
    /// Locale of the currently running script (English for `.lua`).
    pub script_locale: Arc<LocaleData>,
    /// A directive line remembered for interactive stdin.
    pub stdin_directive: Option<String>,
    /// Interactive `.crayon` input collected while a `loop`/`if` block is open.
    pub pending: String,
    /// Transcript/terminal output sink shown in the editor footer or the terminal.
    pub output: Output,
    /// True while the running chunk came from the editor buffer, so errors can
    /// be highlighted there.
    running_from_editor: bool,
    title_key: (String, bool),
}

impl State {
    #[allow(clippy::too_many_arguments)] // per-window setup is one call site
    pub fn new(
        window: Arc<Window>,
        gpu: Rc<GpuContext>,
        key: u64,
        file: Option<String>,
        new_language: Option<Language>,
        paper_style: PaperStyle,
        locales: Arc<LocaleRegistry>,
        ui_locale: Arc<LocaleData>,
        output: Output,
        start_back: bool,
        audio: Rc<AudioEngine>,
    ) -> Self {
        let surface = gpu
            .instance
            .create_surface(window.clone())
            .expect("surface");
        let size = window.inner_size();
        let caps = surface.get_capabilities(&gpu.adapter);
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
        surface.configure(&gpu.device, &config);

        let device = gpu.device.clone();
        let queue = gpu.queue.clone();

        let pages = Rc::new(RefCell::new(PageManager::new(
            cfg::DEFAULT_CANVAS_WIDTH.max(cfg::MIN_CANVAS_DIMENSION),
            cfg::DEFAULT_CANVAS_HEIGHT.max(cfg::MIN_CANVAS_DIMENSION),
        )));
        let pacing = Rc::new(PacingState::new());
        let pending_reset: Rc<RefCell<Option<(u32, u32)>>> = Rc::new(RefCell::new(None));
        let input = Rc::new(InputState::new(config.width, config.height));

        // The editor is the back of the page. It is loaded from the startup
        // script, or begins with the small starter program.
        let startup_source = file
            .as_deref()
            .and_then(|path| match std::fs::read_to_string(path) {
                Ok(src) => Some(src),
                Err(error) => {
                    output.error(crate::i18n::fill(
                        &ui_locale.app_text("warnings.read_failed"),
                        &[("path", path), ("detail", &error.to_string())],
                    ));
                    None
                }
            });
        let mut editor = match (&file, startup_source) {
            (Some(path), Some(source)) => Editor::new(
                Some(path.clone()),
                &source,
                output.clone(),
                locales.clone(),
                ui_locale.clone(),
            ),
            (Some(path), None) => Editor::new(
                Some(path.clone()),
                "",
                output.clone(),
                locales.clone(),
                ui_locale.clone(),
            ),
            (None, _) => Editor::starter(output.clone(), locales.clone(), ui_locale.clone()),
        };
        if let Some(language) = new_language {
            editor.new_document(language);
        }

        let start_angle = if start_back {
            std::f32::consts::PI
        } else {
            0.0
        };
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flip uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut uniform_data = [0u8; 32];
        uniform_data[..4].copy_from_slice(&start_angle.to_le_bytes());
        queue.write_buffer(&uniform_buffer, 0, &uniform_data);
        let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("page quad"),
            size: (QUAD_VERTICES.len() * 16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&quad_buffer, 0, &quad_vertex_bytes());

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

        let pipeline = gpu.pipeline(&device, format);
        let bind_group = build_bind_group(
            &device,
            &pipeline.bind_group_layout,
            &paper_texture,
            &crayon_texture,
            &gpu.sampler,
            &uniform_buffer,
        );

        let menu = Rc::new(RefCell::new(MenuManager::new(Some(&window), key)));
        menu.borrow_mut().set_locale(ui_locale.clone());
        if let Err(error) = menu.borrow_mut().prepare() {
            output.error(error);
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
            key,
            pointer: (0.0, 0.0),
            window,
            surface,
            gpu,
            device,
            queue,
            config,
            pipeline,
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
            script_locale: locales.english(),
            locales,
            ui_locale,
            stdin_directive: None,
            pending: String::new(),
            output,
            running_from_editor: false,
            title_key: (String::new(), false),
            editor,
            angle: start_angle,
            back_visible: start_back,
            flip: None,
            texture_side: if start_back { None } else { Some(Side::Front) },
            uniform_buffer,
            quad_buffer,
        };

        if file.is_some() {
            // A passed script runs immediately with the drawing side up. If it
            // does not compile, start on the editor with the error highlighted.
            if state.run_editor() {
                state.back_visible = false;
                state.angle = 0.0;
                state.flip = None;
                state.texture_side = None;
                state.window.set_ime_allowed(false);
                state.window.set_cursor(CursorIcon::Default);
            } else {
                state.back_visible = true;
                state.angle = std::f32::consts::PI;
                state.flip = None;
                state.texture_side = None;
                state.window.set_ime_allowed(true);
                state.window.set_cursor(CursorIcon::Text);
            }
        } else {
            state.window.set_ime_allowed(start_back);
            state.window.set_cursor(if start_back {
                CursorIcon::Text
            } else {
                CursorIcon::Default
            });
        }
        let menu_mode = if state.back_visible {
            MenuMode::Editor
        } else {
            MenuMode::Runner
        };
        state.menu.borrow_mut().set_mode(menu_mode);
        state.sync_window_title();
        state
    }

    pub fn set_ui_locale(&mut self, locale: Arc<LocaleData>) {
        self.ui_locale = locale.clone();
        self.editor.set_ui_locale(locale.clone());
        self.menu.borrow_mut().apply_language(locale);
        self.sync_window_title();
        self.window.request_redraw();
    }

    /// Load `path` into the editor, run it, and show the drawing side.
    pub fn open_script(&mut self, path: &str) {
        match std::fs::read_to_string(path) {
            Ok(src) => {
                self.editor.load(Some(path.to_string()), &src);
                if self.run_editor() {
                    self.show_front_now();
                } else {
                    self.show_back_now();
                }
            }
            Err(error) => self.output.error(crate::i18n::fill(
                &self.ui_locale.app_text("warnings.read_failed"),
                &[("path", path), ("detail", &error.to_string())],
            )),
        }
    }

    /// Stop the drawing thread without touching shared audio.
    fn halt_script(&mut self) {
        self.active_thread = None;
        self.pacing.next_frame.set(None);
        self.input.clear_keys();
        self.pending.clear();
        self.pages.borrow_mut().flip_off();
    }

    /// Stop the drawing thread and the app's shared audio.
    fn stop_script(&mut self) {
        self.halt_script();
        self.audio.stop_all();
    }

    /// Tear down a window that is being closed. Shared audio is stopped by the
    /// app only when the focused window closes.
    pub fn shutdown(&mut self) {
        self.halt_script();
        self.menu.borrow_mut().shutdown();
    }

    /// Pause a window that lost focus.
    pub fn pause(&mut self) {
        self.input.set_focused(false);
        self.editor.set_focused(false);
        self.window.set_ime_allowed(false);
    }

    /// Resume a window that gained focus.
    pub fn resume(&mut self) {
        self.input.set_focused(true);
        if self.back_visible {
            self.window.set_ime_allowed(true);
            self.window.set_cursor(CursorIcon::Text);
            self.editor.set_focused(true);
        } else {
            self.window.set_ime_allowed(false);
            self.window.set_cursor(CursorIcon::Default);
        }
        self.window.request_redraw();
    }

    /// Regenerate this window's paper texture after a preference change.
    pub fn set_paper_style(&mut self, style: PaperStyle) {
        if self.paper_style == style {
            return;
        }
        let (w, h) = {
            let pm = self.pages.borrow();
            let Some(canvas) = pm.displayed_ref() else {
                self.paper_style = style;
                return;
            };
            (canvas.width, canvas.height)
        };
        self.paper_style = style;
        let paper = generate_paper(style, w, h);
        self.paper_texture = create_texture(&self.device, &self.queue, w, h, &paper, "paper");
        self.bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.crayon_texture,
            &self.gpu.sampler,
            &self.uniform_buffer,
        );
        self.window.request_redraw();
    }

    /// Update the native title from the editor's file name and modified flag.
    pub fn sync_window_title(&mut self) {
        let key = (self.editor.display_name(), self.editor.is_modified());
        if key != self.title_key {
            let title = format!("{}{} — Crayon", key.0, if key.1 { " *" } else { "" });
            self.window.set_title(&title);
            self.title_key = key;
        }
    }

    /// Run the editor buffer on a fresh page with the current script's
    /// settings. Returns false when the source does not compile.
    pub fn run_editor(&mut self) -> bool {
        self.stop_script();
        self.editor.clear_error();
        self.running_from_editor = true;
        let source = self.editor.source();
        let path = self.editor.path().map(str::to_string);
        let mut settings = SettingsStore::load(path.as_deref());
        if let Some(error) = settings.take_error() {
            self.output.error(error);
        }
        *self.settings.borrow_mut() = settings;

        self.pages
            .borrow_mut()
            .reset(cfg::DEFAULT_CANVAS_WIDTH, cfg::DEFAULT_CANVAS_HEIGHT);
        self.menu.borrow_mut().clear();
        self.audio.stop_all();
        *self.pending_reset.borrow_mut() = None;
        self.pending.clear();
        self.pacing.speed.set(cfg::DEFAULT_SPEED);
        self.active_thread = None;
        if source.trim().is_empty() {
            self.menu.borrow_mut().set_mode(MenuMode::Runner);
            return true;
        }
        let name = path.unwrap_or_else(|| self.editor.untitled_name());
        let chunk_name = format!("@{name}");
        let result = if self.editor.language().is_crayon() {
            match crate::crayon_lang::transpile(&source, &self.locales, None) {
                Ok(transpiled) => {
                    self.script_locale = transpiled.locale.clone();
                    let _guard = enter_script(transpiled.locale, ScriptKind::Crayon);
                    self.start_chunk(&transpiled.lua, &chunk_name, true)
                }
                Err(error) => {
                    self.report_transpile_error(&name, &error);
                    return false;
                }
            }
        } else {
            self.script_locale = self.locales.english();
            let _guard = enter_script(self.script_locale.clone(), ScriptKind::Lua);
            self.start_chunk(&source, &chunk_name, false)
        };
        match result {
            Ok(()) => {
                self.menu.borrow_mut().set_mode(MenuMode::Runner);
                true
            }
            Err(error) => {
                self.report_script_error(&error);
                false
            }
        }
    }

    /// Show the editor back immediately (no animation).
    pub fn show_back_now(&mut self) {
        self.menu.borrow_mut().set_mode(MenuMode::Editor);
        self.back_visible = true;
        self.angle = std::f32::consts::PI;
        self.flip = None;
        self.texture_side = None;
        self.window.set_ime_allowed(true);
        self.window.set_cursor(CursorIcon::Text);
        self.editor.set_focused(true);
        self.window.request_redraw();
    }

    /// Surface a Lua error on the editor, highlighting its line, and flip the
    /// page to the editor. Scripts started elsewhere (piped stdin) only report
    /// to their output sink.
    pub fn report_script_error(&mut self, error: &mlua::Error) {
        let message = format_lua_error_for(error, &self.script_locale);
        let line = lua_error_line(error);
        self.output.error(message.clone());
        if !self.running_from_editor {
            return;
        }
        self.editor.set_error(line, message);
        self.editor.mark_dirty();
        let focused = self.input.focused.get();
        if !self.back_visible {
            self.halt_script();
            if focused {
                self.audio.stop_all();
            }
            self.menu.borrow_mut().set_mode(MenuMode::Editor);
            self.back_visible = true;
            if focused {
                self.window.set_ime_allowed(true);
                self.window.set_cursor(CursorIcon::Text);
                self.editor.set_focused(true);
            }
            self.start_flip(std::f32::consts::PI);
        }
        self.window.request_redraw();
    }

    fn report_transpile_error(&mut self, name: &str, error: &crate::crayon_lang::TranspileError) {
        let message = format!("{name}:{}: {}", error.line, error.message);
        self.output.error(message.clone());
        if !self.running_from_editor {
            return;
        }
        self.editor.set_error(Some(error.line), message);
        self.editor.mark_dirty();
        let focused = self.input.focused.get();
        if !self.back_visible {
            self.halt_script();
            if focused {
                self.audio.stop_all();
            }
            self.menu.borrow_mut().set_mode(MenuMode::Editor);
            self.back_visible = true;
            if focused {
                self.window.set_ime_allowed(true);
                self.window.set_cursor(CursorIcon::Text);
                self.editor.set_focused(true);
            }
            self.start_flip(std::f32::consts::PI);
        }
        self.window.request_redraw();
    }

    /// True when the editor back is showing and the flip has settled.
    pub fn editor_visible(&self) -> bool {
        self.back_visible && self.flip.is_none()
    }

    pub fn is_animating(&self) -> bool {
        self.flip.is_some()
    }

    /// ESC: flip the page. Leaving the editor runs the buffer first.
    pub fn toggle_page(&mut self) {
        if self.flip.is_some() {
            return;
        }
        if self.back_visible {
            if self.run_editor() {
                self.back_visible = false;
                self.window.set_ime_allowed(false);
                self.window.set_cursor(CursorIcon::Default);
                self.texture_side = None;
                self.start_flip(0.0);
            } else {
                // Compile error: stay on the editor with the line highlighted.
                self.show_back_now();
            }
        } else {
            self.stop_script();
            self.menu.borrow_mut().set_mode(MenuMode::Editor);
            self.back_visible = true;
            self.window.set_ime_allowed(true);
            self.window.set_cursor(CursorIcon::Text);
            self.editor.mark_dirty();
            self.start_flip(std::f32::consts::PI);
        }
        self.editor.set_focused(true);
        self.window.request_redraw();
    }

    fn show_front_now(&mut self) {
        self.menu.borrow_mut().set_mode(MenuMode::Runner);
        self.back_visible = false;
        self.angle = 0.0;
        self.flip = None;
        self.texture_side = None;
        self.window.set_ime_allowed(false);
        self.window.set_cursor(CursorIcon::Default);
        self.window.request_redraw();
    }

    fn start_flip(&mut self, to: f32) {
        if (self.angle - to).abs() < 0.001 {
            self.angle = to;
            self.flip = None;
            return;
        }
        self.flip = Some(FlipAnim {
            from: self.angle,
            to,
            start: Instant::now(),
        });
    }

    /// Advance the page flip; returns true while animating.
    pub fn tick_animation(&mut self) -> bool {
        let Some((from, to, start)) = self.flip.as_ref().map(|a| (a.from, a.to, a.start)) else {
            return false;
        };
        let seconds = Duration::from_millis(cfg::FLIP_DURATION_MS).as_secs_f32();
        let t = (start.elapsed().as_secs_f32() / seconds).clamp(0.0, 1.0);
        let eased = t * t * (3.0 - 2.0 * t);
        self.angle = from + (to - from) * eased;
        if t >= 1.0 {
            self.angle = to;
            self.flip = None;
        }
        true
    }

    pub fn animation_deadline(&self) -> Option<Instant> {
        self.flip
            .as_ref()
            .map(|_| Instant::now() + Duration::from_millis(16))
    }

    pub fn editor_deadline(&self) -> Option<Instant> {
        if self.back_visible {
            self.editor.next_deadline()
        } else {
            None
        }
    }

    /// Blink the caret and pick up transcript changes while the back is up.
    pub fn tick_editor(&mut self) -> bool {
        if !self.back_visible {
            return false;
        }
        self.editor.tick()
    }

    pub fn editor_event(&mut self, event: &winit::event::WindowEvent) -> bool {
        self.editor.handle_event(event)
    }

    pub fn editor_is_composing(&self) -> bool {
        self.editor.is_composing()
    }

    pub fn editor_mouse_move(&mut self, x: f32, y: f32) -> bool {
        match self.canvas_point(x, y) {
            Some((cx, cy)) => self.editor.mouse_moved(cx, cy),
            None => false,
        }
    }

    pub fn editor_mouse_press(&mut self, x: f32, y: f32) -> bool {
        match self.canvas_point(x, y) {
            Some((cx, cy)) => self.editor.mouse_pressed(cx, cy),
            None => false,
        }
    }

    pub fn editor_mouse_release(&mut self) -> bool {
        self.editor.mouse_released()
    }

    pub fn editor_wheel(&mut self, lines: f32) -> bool {
        self.editor.wheel(lines)
    }

    /// Map a window position to canvas pixels, accounting for letterboxing.
    pub fn canvas_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (cw, ch) = {
            let pm = self.pages.borrow();
            let c = pm.displayed_ref()?;
            (c.width as f32, c.height as f32)
        };
        let tw = self.config.width as f32;
        let th = self.config.height as f32;
        let canvas_aspect = cw / ch;
        let target_aspect = tw / th;
        let (vw, vh) = if target_aspect > canvas_aspect {
            (th * canvas_aspect, th)
        } else {
            (tw, tw / canvas_aspect)
        };
        let vx = (tw - vw) * 0.5;
        let vy = (th - vh) * 0.5;
        if x < vx || y < vy || x > vx + vw || y > vy + vh {
            return None;
        }
        Some(((x - vx) / vw * cw, (y - vy) / vh * ch))
    }

    /// Ask to save unsaved edits. Returns false when the action should abort.
    pub fn confirm_discard(&mut self) -> bool {
        if !self.editor.is_modified() {
            return true;
        }
        let answer = rfd::MessageDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.unsaved_title"))
            .set_description(crate::i18n::fill(
                &self.ui_locale.app_text("dialogs.unsaved_text"),
                &[("name", &self.editor.display_name())],
            ))
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show();
        match answer {
            rfd::MessageDialogResult::Yes => {
                if self.editor.path().is_some() {
                    self.editor.save()
                } else {
                    self.save_dialog()
                }
            }
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    pub fn save_from_menu(&mut self) {
        if self.editor.path().is_some() {
            self.editor.save();
        } else {
            self.save_dialog();
        }
        self.sync_window_title();
    }

    pub fn save_as_from_menu(&mut self) {
        self.save_dialog();
        self.sync_window_title();
    }

    fn save_dialog(&mut self) -> bool {
        let picked = rfd::FileDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.save_title"))
            .set_file_name(self.editor.suggested_file_name())
            .add_filter(
                self.ui_locale.app_text("dialogs.filter_crayon"),
                &["crayon"],
            )
            .add_filter(self.ui_locale.app_text("dialogs.filter_lua"), &["lua"])
            .save_file();
        if let Some(path) = picked.and_then(|p| p.to_str().map(str::to_string)) {
            return self.editor.save_as(path);
        }
        false
    }

    pub fn start_chunk(
        &mut self,
        src: &str,
        name: &str,
        sandboxed: bool,
    ) -> Result<(), mlua::Error> {
        let chunk = self.lua.load(src).set_name(name);
        let chunk = if sandboxed {
            chunk.set_environment(self.crayon_env.clone())
        } else {
            chunk
        };
        let function = chunk.into_function()?;
        let thread = self.lua.create_thread(function)?;
        self.active_thread = Some(thread);
        Ok(())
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
        let kind = if self.editor.language().is_crayon() {
            ScriptKind::Crayon
        } else {
            ScriptKind::Lua
        };
        let _guard = enter_script(self.script_locale.clone(), kind);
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
                self.pacing.next_frame.set(None);
                self.report_script_error(&e);
            }
        }
    }

    /// Call Lua callbacks for native menu clicks queued by the event loop.
    ///
    /// The menu borrow is released before each call so a callback may add,
    /// remove, or clear menus (including its own entry).
    pub fn pump_menu_events(&mut self) -> (bool, Vec<AppAction>) {
        let handles = self.menu.borrow_mut().drain_events();
        let mut ran = false;
        for handle in handles {
            let callback = self.menu.borrow().callback(&self.lua, handle);
            if let Some(callback) = callback {
                let kind = if self.editor.language().is_crayon() {
                    ScriptKind::Crayon
                } else {
                    ScriptKind::Lua
                };
                let _guard = enter_script(self.script_locale.clone(), kind);
                if let Err(e) = callback.call::<()>(()) {
                    self.report_script_error(&e);
                }
                ran = true;
            }
        }
        let actions = self.menu.borrow_mut().drain_app_actions();
        (ran, actions)
    }

    pub fn handle_line(&mut self, line: String) {
        let trimmed = line.trim();

        // While a block is open, `cancel` discards the unfinished input.
        if !self.pending.is_empty() && trimmed.eq_ignore_ascii_case("cancel") {
            self.pending.clear();
            self.output
                .line(self.ui_locale.app_text("warnings.input_cancelled"));
            return;
        }
        if self.pending.is_empty() && trimmed.eq_ignore_ascii_case("cancel") {
            self.output
                .line(self.ui_locale.app_text("warnings.nothing_to_cancel"));
            return;
        }

        // A fresh line is a command; blank lines are ignored. Inside an open
        // block, blank lines are kept as part of the source.
        if self.pending.is_empty() {
            if trimmed.is_empty() {
                return;
            }
            if is_locale_directive(trimmed) {
                self.stdin_directive = Some(trimmed.to_string());
                return;
            }
            if trimmed == "help" {
                // Stdin is always `.crayon`; use its directive, if any.
                let locale = crate::crayon_lang::source_locale(
                    self.stdin_directive.as_deref().unwrap_or(""),
                    &self.locales,
                );
                self.output.line(crate::help::crayon_help_text_for(&locale));
                return;
            }
            if self.active_thread.is_some() {
                self.output.error(self.ui_locale.app_text("warnings.busy"));
                return;
            }
        }

        if self.pending.is_empty() {
            if let Some(directive) = &self.stdin_directive {
                self.pending.push_str(directive);
                self.pending.push('\n');
            }
        } else {
            self.pending.push('\n');
        }
        self.pending.push_str(&line);

        // Multi-line `.crayon` blocks are collected until every `loop`/`if`
        // has its matching `end`. Single complete commands run immediately.
        if !crate::crayon_lang::is_complete(&self.pending, &self.locales, None) {
            return;
        }

        let src = std::mem::take(&mut self.pending);
        let transpiled = match crate::crayon_lang::transpile(&src, &self.locales, None) {
            Ok(transpiled) => transpiled,
            Err(error) => {
                self.output
                    .error(format!("stdin:{}: {}", error.line, error.message));
                return;
            }
        };
        self.script_locale = transpiled.locale.clone();
        let _guard = enter_script(transpiled.locale, ScriptKind::Crayon);
        self.running_from_editor = false;
        if let Err(error) = self.start_chunk(&transpiled.lua, "=stdin", true) {
            print_lua_error(&self.output, &error, &self.script_locale);
        }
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
        self.bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.crayon_texture,
            &self.gpu.sampler,
            &self.uniform_buffer,
        );
        // New textures start blank; the next render uploads the active side.
        self.texture_side = None;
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

        let (canvas_w, canvas_h) = {
            let pm = self.pages.borrow();
            match pm.displayed_ref() {
                Some(c) => (c.width, c.height),
                None => (1, 1),
            }
        };
        self.editor.resize(canvas_w, canvas_h);

        // Whichever face is toward the viewer owns the ink texture.
        let back = self.angle > FRAC_PI_2;
        if back {
            let redrew = self.editor.render_if_dirty();
            if redrew || self.texture_side != Some(Side::Back) {
                {
                    let editor = self.editor.canvas();
                    self.queue.write_texture(
                        wgpu::ImageCopyTexture {
                            texture: &self.crayon_texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &editor.pixels,
                        wgpu::ImageDataLayout {
                            offset: 0,
                            bytes_per_row: Some(editor.width * 4),
                            rows_per_image: Some(editor.height),
                        },
                        wgpu::Extent3d {
                            width: editor.width,
                            height: editor.height,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                self.texture_side = Some(Side::Back);
            }
        } else {
            if self.texture_side != Some(Side::Front) {
                self.pages.borrow_mut().dirty = true;
            }
            self.upload_crayon();
            self.texture_side = Some(Side::Front);
        }

        let mut flip_data = [0u8; 32];
        flip_data[..4].copy_from_slice(&self.angle.to_le_bytes());
        self.queue.write_buffer(&self.uniform_buffer, 0, &flip_data);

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
            pass.set_pipeline(&self.pipeline.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.quad_buffer.slice(..));
            pass.set_viewport(vp_x, vp_y, vp_w.max(1.0), vp_h.max(1.0), 0.0, 1.0);
            pass.draw(0..QUAD_VERTICES.len() as u32, 0..1);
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
    uniform: &wgpu::Buffer,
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
            wgpu::BindGroupEntry {
                binding: 3,
                resource: uniform.as_entire_binding(),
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
