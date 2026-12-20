use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::window::Window;

use crate::audio::AudioEngine;
use crate::clock::RunClock;
use crate::config as cfg;
use crate::cursor::CursorState;
use crate::editor::{Editor, Language};
use crate::i18n::{enter_script, LocaleData, LocaleRegistry, ScriptKind};
use crate::input::InputState;
use crate::lua_api::install_lua_api;
use crate::menu::{AppAction, MenuManager, MenuMode, UserEvent};
use crate::output::Output;
use crate::pacing::PacingState;
use crate::page::PageManager;
use crate::paper::{generate_paper, PaperStyle};
use crate::settings::SettingsStore;
use crate::shader::SHADER;
use crate::text::{TextAttributes, TextEngine};
use crate::timers::TimerStore;
use crate::watchdog::{is_timeout_error, Timeout, Watchdog};

/// Print a Lua error the way a script author expects: one location line and
/// one plain-language message, without Rust types or C-stack noise.
fn print_lua_error(
    output: &Output,
    e: &mlua::Error,
    locale: &LocaleData,
    variable_names: &HashMap<String, String>,
) {
    match e {
        mlua::Error::SyntaxError { message, .. } => {
            let text = locale.error("format.syntax", &[("message", message)]);
            output.error(crate::crayon_lang::restore_variable_names(
                &text,
                variable_names,
            ));
        }
        _ => output.error(format_lua_error_for(e, locale, variable_names)),
    }
}

fn format_lua_error(error: &mlua::Error) -> String {
    let locale = crate::i18n::LocaleRegistry::embedded().english();
    format_lua_error_for(error, &locale, &HashMap::new())
}

fn format_lua_error_for(
    error: &mlua::Error,
    locale: &LocaleData,
    variable_names: &HashMap<String, String>,
) -> String {
    let (root, traceback) = root_error(error);
    let function = traceback.and_then(api_function);
    let location = traceback.and_then(script_location);
    let message = friendly_error(root, function.as_deref(), locale);
    let text = match location {
        Some(location) => format!("{location}: {message}"),
        None => message,
    };
    crate::crayon_lang::restore_variable_names(&text, variable_names)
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
    // Version-gated calls live under hidden globals; errors should name the
    // public spelling.
    let function = match function {
        "_cursor" => "cursor",
        "_language" => "language",
        other => other,
    };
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
        "line" => &["x1", "y1", "x2", "y2", "color"],
        "dot" | "plot" => &["x", "y", "color"],
        "blot" => &["x", "y", "color"],
        "circle" => &["cx", "cy", "r", "color"],
        "ellipse" | "oval" => &["cx", "cy", "rx", "ry", "color"],
        "arc" => &["cx", "cy", "r", "start", "end", "color"],
        "rectangle" | "rect" | "fullrectangle" | "fullrect" => &["x", "y", "w", "h", "color"],
        "fullcircle" => &["cx", "cy", "r", "color"],
        "fullellipse" | "fulloval" => &["cx", "cy", "rx", "ry", "color"],
        "fullarc" => &["cx", "cy", "r", "start", "end", "color"],
        "floodfill" => &["x", "y", "color"],
        "flipon" => &["fps"],
        "fps" => &["fps"],
        "savepng" => &["path"],
        "drawtext" => &["text", "attributes", "color"],
        "print" | "println" => &["text", "options"],
        "draw" => &["text", "x", "y", "options"],
        "at" => &["x", "y"],
        "newline" => &["count"],
        "attributes" => &["options"],
        "measure" => &["text", "options"],
        "speed" => &["speed"],
        "reset" => &["width", "height"],
        "key" | "keydown" | "keyup" | "mousedown" | "mouseclick" | "gp" | "gpdown" | "gpup"
        | "gpaxis" => &["name"],
        "cursor" | "_cursor" => &["name"],
        "add" => &["title", "items"],
        "submenu" => &["parent", "title", "items"],
        "item" => &["parent", "label", "options"],
        "separator" | "remove" => &["handle"],
        "set_enabled" => &["handle", "enabled"],
        "set_checked" => &["handle", "checked"],
        "set_label" => &["handle", "label"],
        "playmusic" => &["path"],
        "playsound" => &["sound"],
        "playnote" => &["note", "duration", "volume", "attack", "release"],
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

pub(crate) fn quad_vertex_bytes() -> Vec<u8> {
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
    /// Bind group for the back face, whose ink texture matches the window.
    pub editor_bind_group: wgpu::BindGroup,
    pub paper_texture: wgpu::Texture,
    pub crayon_texture: wgpu::Texture,
    /// Editor ink texture, sized to the window's physical pixels.
    pub editor_texture: wgpu::Texture,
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
    /// Per-version restricted globals for `.crayon` chunks (`io`/`os`/`load`/
    /// `dofile` and friends are absent). `.lua` chunks use the real globals.
    crayon_envs: HashMap<u32, mlua::Table>,
    /// Per-version `.lua` environments (proxy over the real globals).
    lua_envs: HashMap<u32, mlua::Table>,
    pub pages: Rc<RefCell<PageManager>>,
    pub pacing: Rc<PacingState>,
    /// Active runtime for `time()`, `wait()`, and `timers.*`.
    pub clock: Rc<RunClock>,
    pub timers: Rc<RefCell<TimerStore>>,
    pub input: Rc<InputState>,
    /// Pointer style requested by the running script (drawing side only).
    pub cursor: Rc<CursorState>,
    pub audio: Rc<AudioEngine>,
    /// Persistent values for the current script (`<console>` for the untitled one).
    pub settings: Rc<RefCell<crate::settings::SettingsStore>>,
    pub active_thread: Option<mlua::Thread>,
    /// Aborts a script that runs too long without yielding (see `watchdog`).
    pub watchdog: Rc<Watchdog>,
    pub pending_reset: Rc<RefCell<Option<(u32, u32)>>>,
    pub paper_style: PaperStyle,
    pub locales: Arc<LocaleRegistry>,
    pub ui_locale: Arc<LocaleData>,
    /// Live UI language code shared with the Lua `language()` function.
    ui_language: Rc<RefCell<String>>,
    /// Locale of the currently running script (English for `.lua`).
    pub script_locale: Arc<LocaleData>,
    /// Declared API version of the currently running script.
    pub script_version: u32,
    /// Generated Lua names -> native `.crayon` spellings for error messages.
    pub variable_names: HashMap<String, String>,
    /// Interactive `.crayon` input collected while a `loop`/`if` block is open.
    pub pending: String,
    /// Output sink: terminal runs print; windowed runs record errors for the
    /// editor's bottom panel and discard normal output.
    pub output: Output,
    /// True while the running chunk came from the editor buffer, so errors can
    /// be highlighted there.
    running_from_editor: bool,
    /// Project member whose entry is running (project windows only).
    running_member: Option<String>,
    /// Language of the running entry (project windows only), so `tick_lua`
    /// does not confuse the active editor file with the running script.
    running_kind: Language,
    /// Telemetry overlay (measured/intended fps + draw ops/sec), toggled from
    /// the menu.
    pub telemetry: bool,
    overlay_text: TextEngine,
    fps_measured: f32,
    ops_per_sec: f32,
    last_frame: Instant,
    /// Directory of the running script; relative filenames resolve against it.
    script_dir: Rc<RefCell<Option<PathBuf>>>,
    /// Decoded image registry for this window.
    pub images: Rc<RefCell<crate::image_cache::ImageCache>>,
    /// Materialized project root, when the current run is hosted.
    project_root: Rc<RefCell<Option<PathBuf>>>,
    /// True only for a hosted project whose manifest API version is 2.
    image_api_allowed: Rc<Cell<bool>>,
    /// The default Lua `package.path`, so `.lua` `require` can prepend the
    /// script directory.
    base_package_path: String,
    title_key: (String, bool),
    /// Last document identity used to enable/disable File menu actions.
    file_actions_key: Option<FileActionsKey>,
}

/// The document state that affects File menu enablement. The manifest entry
/// can change without the window path changing (Details form, conversion).
#[derive(Clone, PartialEq, Eq)]
struct FileActionsKey {
    path: Option<String>,
    convert_to_lua: bool,
}

/// A project to open in a new window. `key` is the `.crapp` path or bundled
/// source directory used for settings and the run cache.
#[derive(Clone)]
pub struct ProjectSpec {
    pub document: crate::crapp::CrappDocument,
    pub key: String,
    pub read_only: bool,
    pub warnings: Vec<String>,
    pub surface: crate::crapp::session::ProjectSurface,
}

/// The absolute parent directory of a script file, used to resolve relative
/// filenames a script references. Falls back to the path's parent as written
/// when the file cannot be canonicalized.
fn script_dir(path: Option<&str>) -> Option<PathBuf> {
    let p = path?;
    std::fs::canonicalize(p)
        .ok()
        .and_then(|abs| abs.parent().map(Path::to_path_buf))
        .or_else(|| Path::new(p).parent().map(Path::to_path_buf))
}

fn status_error(status: crate::file_ops::ScriptStatus) -> crate::file_ops::FileOpError {
    use crate::file_ops::{FileOpError, ScriptStatus};
    match status {
        ScriptStatus::User => FileOpError::NotUserScript,
        ScriptStatus::Untitled => FileOpError::Untitled,
        ScriptStatus::Bundled => FileOpError::Bundled,
        ScriptStatus::NotUserScript => FileOpError::NotUserScript,
        ScriptStatus::ReadOnly => FileOpError::ReadOnly,
    }
}

impl State {
    #[allow(clippy::too_many_arguments)] // per-window setup is one call site
    pub fn new(
        window: Arc<Window>,
        gpu: Rc<GpuContext>,
        key: u64,
        proxy: winit::event_loop::EventLoopProxy<UserEvent>,
        file: Option<String>,
        project: Option<ProjectSpec>,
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
        let clock = Rc::new(RunClock::new());
        let timers = Rc::new(RefCell::new(TimerStore::new()));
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
            _ if project.is_some() => {
                let mut editor =
                    Editor::starter(output.clone(), locales.clone(), ui_locale.clone());
                if let Some(project) = &project {
                    editor.open_project(
                        project.document.clone(),
                        project.key.clone(),
                        project.read_only,
                        project.warnings.clone(),
                        None,
                        project.surface,
                    );
                    if project.surface != crate::crapp::session::ProjectSurface::Files {
                        editor.show_project_surface(project.surface);
                    }
                }
                editor
            }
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
        // The editor is the back of the sheet and fills the window instead of
        // sharing the drawing canvas resolution.
        editor.resize(config.width.max(1), config.height.max(1));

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
        let editor_texture = create_uninit_texture(
            &device,
            config.width.max(1),
            config.height.max(1),
            "editor ink",
        );

        let pipeline = gpu.pipeline(&device, format);
        let bind_group = build_bind_group(
            &device,
            &pipeline.bind_group_layout,
            &paper_texture,
            &crayon_texture,
            &gpu.sampler,
            &uniform_buffer,
        );
        let editor_bind_group = build_bind_group(
            &device,
            &pipeline.bind_group_layout,
            &paper_texture,
            &editor_texture,
            &gpu.sampler,
            &uniform_buffer,
        );

        let menu = Rc::new(RefCell::new(MenuManager::new(Some(&window), key)));
        menu.borrow_mut().set_locale(ui_locale.clone());
        menu.borrow_mut().set_insert_context(
            editor.language(),
            editor.script_locale(),
            editor.script_version(),
            editor.profile_revision(),
        );
        if let Err(error) = menu.borrow_mut().prepare() {
            output.error(error);
        }

        let lua = mlua::Lua::new();
        // Install the watchdog before any thread is created: mlua threads
        // inherit the global hook at creation time. It also covers menu
        // callbacks, which run on the main Lua state.
        let watchdog = Watchdog::new(
            Duration::from_millis(cfg::SCRIPT_TIMEOUT_MS),
            cfg::SCRIPT_WATCHDOG_INSTRUCTIONS,
        );
        watchdog.install(&lua).expect("lua watchdog setup");
        let settings_key = project
            .as_ref()
            .map(|project| project.key.clone())
            .or_else(|| file.clone());
        let settings = Rc::new(RefCell::new(SettingsStore::load(settings_key.as_deref())));
        if let Some(error) = settings.borrow_mut().take_error() {
            output.error(error);
        }
        let script_dir: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
        let images = Rc::new(RefCell::new(crate::image_cache::ImageCache::new(
            key,
            Some(proxy),
        )));
        let project_root: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
        let image_api_allowed = Rc::new(Cell::new(false));
        let image_context = crate::image_cache::ImageApiContext {
            cache: images.clone(),
            project_root: project_root.clone(),
            allowed: image_api_allowed.clone(),
        };
        let ui_language = Rc::new(RefCell::new(ui_locale.code.clone()));
        let cursor = Rc::new(CursorState::new());
        install_lua_api(
            &lua,
            pages.clone(),
            pacing.clone(),
            clock.clone(),
            timers.clone(),
            input.clone(),
            cursor.clone(),
            pending_reset.clone(),
            audio.clone(),
            menu.clone(),
            settings.clone(),
            script_dir.clone(),
            image_context,
            ui_language.clone(),
            output.clone(),
        )
        .expect("lua setup");
        let base_package_path = lua
            .globals()
            .get::<mlua::Table>("package")
            .and_then(|p| p.get::<String>("path"))
            .unwrap_or_default();
        let initial_kind = editor.language();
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
            editor_bind_group,
            paper_texture,
            crayon_texture,
            editor_texture,
            menu,
            lua,
            crayon_envs: HashMap::new(),
            lua_envs: HashMap::new(),
            pages,
            pacing,
            clock,
            timers,
            input,
            cursor,
            audio,
            settings,
            active_thread: None,
            watchdog,
            pending_reset,
            paper_style,
            script_locale: locales.english(),
            script_version: crate::lang_spec::DEFAULT_API_VERSION,
            variable_names: HashMap::new(),
            locales,
            ui_locale,
            ui_language,
            pending: String::new(),
            output,
            running_from_editor: false,
            running_member: None,
            running_kind: initial_kind,
            telemetry: false,
            overlay_text: TextEngine::new(),
            fps_measured: 0.0,
            ops_per_sec: 0.0,
            last_frame: Instant::now(),
            script_dir,
            images,
            project_root,
            image_api_allowed,
            base_package_path,
            title_key: (String::new(), false),
            file_actions_key: None,
            editor,
            angle: start_angle,
            back_visible: start_back,
            flip: None,
            texture_side: if start_back { None } else { Some(Side::Front) },
            uniform_buffer,
            quad_buffer,
        };

        if (file.is_some() || project.is_some()) && !start_back {
            // A passed script runs immediately with the drawing side up. If it
            // does not compile, start on the editor with the error highlighted.
            if state.run_editor() {
                state.back_visible = false;
                state.angle = 0.0;
                state.flip = None;
                state.texture_side = None;
                state.window.set_ime_allowed(false);
                state.apply_front_cursor();
            } else {
                state.back_visible = true;
                state.angle = std::f32::consts::PI;
                state.flip = None;
                state.texture_side = None;
                state.window.set_ime_allowed(true);
                state.apply_editor_cursor();
            }
        } else {
            state.window.set_ime_allowed(start_back);
            if start_back {
                state.apply_editor_cursor();
            } else {
                state.apply_front_cursor();
            }
        }
        let menu_mode = if state.back_visible {
            MenuMode::Editor
        } else {
            MenuMode::Runner
        };
        state.menu.borrow_mut().set_mode(menu_mode);
        state.sync_window_title();
        state.sync_file_actions();
        state
    }

    pub fn set_ui_locale(&mut self, locale: Arc<LocaleData>) {
        *self.ui_language.borrow_mut() = locale.code.clone();
        self.ui_locale = locale.clone();
        self.editor.set_ui_locale(locale.clone());
        self.menu.borrow_mut().apply_language(locale);
        self.sync_window_title();
        self.refresh_file_actions();
        self.window.request_redraw();
    }

    /// Load `path` into the editor, run it, and show the drawing side.
    pub fn open_script(&mut self, path: &str) {
        match std::fs::read_to_string(path) {
            Ok(src) => {
                self.editor.load(Some(path.to_string()), &src);
                self.sync_insert_context();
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
        self.watchdog.reset();
        self.pacing.next_frame.set(None);
        self.clock.reset();
        self.timers.borrow_mut().reset(&self.lua);
        self.input.clear_keys();
        self.pending.clear();
        self.pages.borrow_mut().flipoff();
        self.cursor.reset();
    }

    /// Stop the drawing thread and the app's shared audio.
    fn stop_script(&mut self) {
        self.halt_script();
        self.audio.stop_all();
    }

    /// Show the script's pointer on the drawing front (`none` hides it).
    fn apply_front_cursor(&self) {
        let cursor = self.cursor.want();
        self.window.set_cursor_visible(cursor.visible());
        self.window.set_cursor(cursor.icon());
    }

    /// The editor always shows its text caret and a visible pointer, even if
    /// the script hid the mouse.
    fn apply_editor_cursor(&self) {
        self.window.set_cursor_visible(true);
        self.window.set_cursor(self.editor.cursor_icon());
    }

    /// Apply a cursor requested by Lua on the next event-loop pass.
    pub fn sync_cursor(&mut self) {
        if !self.cursor.take_dirty() {
            return;
        }
        if self.back_visible {
            self.apply_editor_cursor();
        } else {
            self.apply_front_cursor();
        }
    }

    /// Tear down a window that is being closed. Shared audio is stopped by the
    /// app only when the focused window closes.
    pub fn shutdown(&mut self) {
        self.halt_script();
        self.images.borrow_mut().clear();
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
            self.apply_editor_cursor();
            self.editor.set_focused(true);
        } else {
            self.window.set_ime_allowed(false);
            self.apply_front_cursor();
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
        self.editor_bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.editor_texture,
            &self.gpu.sampler,
            &self.uniform_buffer,
        );
        self.window.request_redraw();
    }

    /// Update the native title from the document name and modified flag.
    pub fn sync_window_title(&mut self) {
        let name = self
            .editor
            .project()
            .map(|project| project.display_name())
            .unwrap_or_else(|| self.editor.display_name());
        let key = (name, self.is_modified());
        if key != self.title_key {
            let title = format!("{}{} — Crayon", key.0, if key.1 { " *" } else { "" });
            self.window.set_title(&title);
            self.title_key = key;
        }
    }

    /// The active document differs from its saved form.
    pub fn is_modified(&self) -> bool {
        self.editor.is_modified()
            || self
                .editor
                .project()
                .is_some_and(|project| project.is_dirty())
    }

    /// Enable Share/Rename/Delete and Convert to Lua for the current document.
    pub fn sync_file_actions(&mut self) {
        let path = self.editor.path().map(str::to_string);
        let convert = self.editor.can_convert_to_lua();
        let key = FileActionsKey {
            path: path.clone(),
            convert_to_lua: convert,
        };
        if self.file_actions_key.as_ref() == Some(&key) {
            return;
        }
        let can = if self.editor.is_hosted() {
            let project_path = self.editor.path().map(Path::new);
            project_path.is_some_and(|path| {
                crate::crapp::is_crapp_path(path)
                    && crate::storage::scripts_dir()
                        .is_some_and(|dir| crate::storage::is_within(&dir, path))
            })
        } else {
            crate::file_ops::script_status(self.editor.path().map(Path::new)).is_user()
        };
        if self.editor.is_hosted() {
            // Project files are renamed/deleted from the welcome screen (or the
            // file manager); Share stays available for user projects.
            self.menu
                .borrow_mut()
                .set_document_actions_enabled(false, false, can);
        } else {
            self.menu
                .borrow_mut()
                .set_document_actions_enabled(can, can, can);
        }
        self.menu.borrow_mut().set_convert_to_lua_enabled(convert);
        self.file_actions_key = Some(key);
    }

    /// Force a menu re-check (focus gain catches chmod/external deletes).
    pub fn refresh_file_actions(&mut self) {
        self.file_actions_key = None;
        self.sync_file_actions();
    }

    /// Close Rename first, then Find. Returns true when an overlay consumed Esc.
    pub fn editor_cancel_overlay(&mut self) -> bool {
        if self.editor.cancel_project_overlay() {
            self.window.request_redraw();
            return true;
        }
        if self.editor.close_rename() {
            self.window.request_redraw();
            return true;
        }
        if self.editor.close_find() {
            self.window.request_redraw();
            return true;
        }
        false
    }

    pub fn rename_from_menu(&mut self) -> bool {
        if self.editor.is_hosted() {
            if !self.editor_visible() {
                self.show_back_now();
            }
            let _ = crate::storage::open_scripts_dir();
            self.output
                .line("Rename the .crapp file in the project folder.".to_string());
            self.window.request_redraw();
            return false;
        }
        let status = crate::file_ops::script_status(self.editor.path().map(std::path::Path::new));
        if !status.is_user() {
            if !self.editor_visible() {
                self.show_back_now();
            }
            let error = status_error(status);
            self.output.error(error.message(&self.ui_locale));
            self.window.request_redraw();
            return false;
        }
        if !self.editor_visible() {
            self.show_back_now();
        }
        let opened = self.editor.open_rename();
        if opened {
            self.window.request_redraw();
        }
        opened
    }

    pub fn take_pending_rename(&mut self) -> Option<String> {
        self.editor.take_pending_rename()
    }

    pub fn rename_failed(&mut self, error: crate::file_ops::FileOpError) {
        self.editor.rename_failed(error);
        self.window.request_redraw();
    }

    pub fn apply_renamed_path(&mut self, outcome: crate::file_ops::RenameOutcome) {
        let old = self.editor.path().unwrap_or("").to_string();
        let new = outcome.path.to_string_lossy().into_owned();
        self.editor.renamed_to(new.clone());
        let mut settings = SettingsStore::load(Some(&new));
        if let Some(error) = settings.take_error() {
            self.output.error(error);
        }
        *self.settings.borrow_mut() = settings;
        *self.script_dir.borrow_mut() = script_dir(Some(&new));
        self.sync_insert_context();
        self.sync_window_title();
        self.refresh_file_actions();
        if let Some(detail) = outcome.settings_error {
            self.output.error(crate::i18n::fill(
                &self.ui_locale.app_text("file.settings_warning"),
                &[("detail", &detail)],
            ));
        }
        self.output.line(crate::i18n::fill(
            &self.ui_locale.app_text("editor.renamed"),
            &[("old", &old), ("new", &new)],
        ));
        self.window.request_redraw();
    }

    /// Validate and confirm a delete. Returns the path only on Yes.
    pub fn delete_request(&mut self) -> Option<std::path::PathBuf> {
        let status = crate::file_ops::script_status(self.editor.path().map(std::path::Path::new));
        if !status.is_user() {
            if !self.editor_visible() {
                self.show_back_now();
            }
            let error = status_error(status);
            self.output.error(error.message(&self.ui_locale));
            self.window.request_redraw();
            return None;
        }
        let path = std::path::PathBuf::from(self.editor.path()?);
        let key = if self.editor.is_modified() {
            "dialogs.delete_unsaved_text"
        } else {
            "dialogs.delete_text"
        };
        let description = crate::i18n::fill(
            &self.ui_locale.app_text(key),
            &[("name", &self.editor.display_name())],
        );
        let answer = rfd::MessageDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.delete_title"))
            .set_description(description)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        matches!(answer, rfd::MessageDialogResult::Yes).then_some(path)
    }

    /// Validate the active script and, when it has unsaved edits, ask to save
    /// before returning the path to share. Cancel or a failed save returns None.
    #[cfg(target_os = "macos")]
    pub fn share_request(&mut self) -> Option<PathBuf> {
        if self.editor.is_hosted() {
            let path = self.editor.path().map(PathBuf::from)?;
            let user = crate::storage::scripts_dir()
                .is_some_and(|dir| crate::storage::is_within(&dir, &path));
            if !user {
                self.output.error(self.ui_locale.app_text("share.not_user"));
                self.window.request_redraw();
                return None;
            }
            if self.is_modified() && !self.save_project() {
                self.window.request_redraw();
                return None;
            }
            return Some(path);
        }
        let status = crate::file_ops::script_status(self.editor.path().map(Path::new));
        if !status.is_user() {
            if !self.editor_visible() {
                self.show_back_now();
            }
            self.output.error(self.ui_locale.app_text("share.not_user"));
            self.window.request_redraw();
            return None;
        }
        if self.editor.is_modified() {
            let description = crate::i18n::fill(
                &self.ui_locale.app_text("dialogs.share_save_text"),
                &[("name", &self.editor.display_name())],
            );
            let answer = rfd::MessageDialog::new()
                .set_title(self.ui_locale.app_text("dialogs.unsaved_title"))
                .set_description(description)
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show();
            if !matches!(answer, rfd::MessageDialogResult::Ok) {
                return None;
            }
            if !self.editor.save() {
                self.window.request_redraw();
                return None;
            }
            self.sync_window_title();
            self.window.request_redraw();
        }
        let path = PathBuf::from(self.editor.path()?);
        if !crate::file_ops::script_status(Some(path.as_path())).is_user() {
            self.output.error(self.ui_locale.app_text("share.not_user"));
            self.window.request_redraw();
            return None;
        }
        Some(path)
    }

    /// Save every open project buffer into the `.crapp` container.
    pub fn save_project(&mut self) -> bool {
        if self.editor.is_read_only() {
            let message = "This bundled project is read-only. Use Edit to make a copy.";
            self.output.error(message.to_string());
            self.editor.set_error(None, message.to_string());
            self.window.request_redraw();
            return false;
        }
        self.editor.commit_active_buffer();
        let now = crate::crapp::now_timestamp();
        let result = {
            let Some(project) = self.editor.project_mut() else {
                return false;
            };
            if let Err(error) = project.sync_buffers_into_entries() {
                Err(error)
            } else if let Some(path) = project.document.path.clone() {
                project
                    .document
                    .save(&path, &now)
                    .map_err(|error| error.to_string())
            } else {
                Err("the project has no file path; use Save As".to_string())
            }
        };
        match result {
            Ok(()) => {
                self.editor.mark_project_saved();
                self.sync_window_title();
                self.window.request_redraw();
                true
            }
            Err(error) => {
                self.output.error(error.clone());
                self.editor.set_error(None, error);
                self.window.request_redraw();
                false
            }
        }
    }

    /// Save the project to a new `.crapp` path and switch the window to it.
    pub fn save_project_as(&mut self, path: String) -> bool {
        if self.editor.is_read_only() {
            return self.save_project();
        }
        self.editor.commit_active_buffer();
        let now = crate::crapp::now_timestamp();
        let result = {
            let Some(project) = self.editor.project_mut() else {
                return false;
            };
            if let Err(error) = project.sync_buffers_into_entries() {
                Err(error)
            } else {
                match project.document.bytes_for_save(&now) {
                    Err(error) => Err(error.to_string()),
                    Ok(bytes) => match crate::crapp::write_atomic(Path::new(&path), &bytes) {
                        Err(error) => Err(error.to_string()),
                        Ok(()) => {
                            project.document.path = Some(PathBuf::from(&path));
                            project.document.dirty = false;
                            project.key = path.clone();
                            Ok(())
                        }
                    },
                }
            }
        };
        match result {
            Ok(()) => {
                self.editor.set_project_key(path);
                self.editor.mark_project_saved();
                self.sync_window_title();
                self.window.request_redraw();
                true
            }
            Err(error) => {
                self.output.error(error.clone());
                self.editor.set_error(None, error);
                self.window.request_redraw();
                false
            }
        }
    }

    /// Transpile the project entry to Lua, switch the editor to it, and save.
    pub fn convert_to_lua(&mut self) -> bool {
        match self.editor.convert_entry_to_lua() {
            Ok(_) => {
                self.sync_insert_context();
                let saved = self.save_project();
                self.refresh_file_actions();
                self.sync_window_title();
                self.window.request_redraw();
                saved
            }
            Err(error) => {
                let message = error.message();
                self.output.error(message.clone());
                self.editor.set_error(None, message);
                self.refresh_file_actions();
                self.window.request_redraw();
                false
            }
        }
    }

    /// Run the project entry (or a loose script) on a fresh page with the
    /// current script's settings. Returns false when the source does not
    /// compile or the project cannot be materialized.
    pub fn run_editor(&mut self) -> bool {
        self.stop_script();
        self.editor.clear_error();
        self.running_from_editor = true;
        self.running_member = None;

        let source;
        let name;
        let language;
        let from_project;
        let project_version: Option<u32>;
        let project_aliases: Vec<(String, String)>;

        if self.editor.is_hosted() {
            self.editor.commit_active_buffer();
            let key = self.editor.path().map(str::to_string).unwrap_or_default();
            let prepared = (|| -> Result<(String, String, PathBuf, PathBuf), String> {
                let Some(project) = self.editor.project_mut() else {
                    return Err("the project is not open".to_string());
                };
                project.sync_buffers_into_entries()?;
                let report = project.document.project.validate_loaded();
                if let Some(issue) = report.first_error() {
                    return Err(format!("{}: {}", issue.field, issue.message));
                }
                let entry = project.entry().to_string();
                let text = project.member_text(&entry)?;
                let dir = crate::project_run::run_dir(&key)
                    .ok_or_else(|| "no private data directory is available".to_string())?;
                let materialized =
                    crate::project_run::materialize(&project.document.project, &dir)?;
                Ok((entry, text, materialized.entry, dir))
            })();
            let (entry, text, entry_path, project_dir) = match prepared {
                Ok(value) => value,
                Err(error) => {
                    self.output.error(error.clone());
                    self.editor.set_error(None, error);
                    return false;
                }
            };
            source = text;
            let project = self
                .editor
                .project()
                .map(|project| &project.document.project);
            project_version = project.map(|project| project.manifest.api_version);
            project_aliases = project
                .and_then(|project| project.manifest.localization.as_ref())
                .map(|localization| {
                    localization
                        .language
                        .iter()
                        .map(|(canonical, alias)| (canonical.clone(), alias.clone()))
                        .collect()
                })
                .unwrap_or_default();
            name = entry.clone();
            language = Language::from_path(Some(&entry));
            self.running_member = Some(entry);
            self.running_kind = language;
            *self.script_dir.borrow_mut() = entry_path.parent().map(Path::to_path_buf);
            *self.project_root.borrow_mut() = Some(project_dir);
            let mut settings = SettingsStore::load(Some(&key));
            if let Some(error) = settings.take_error() {
                self.output.error(error);
            }
            *self.settings.borrow_mut() = settings;
            from_project = true;
        } else {
            project_version = None;
            project_aliases = Vec::new();
            source = self.editor.source();
            let path = self.editor.path().map(str::to_string);
            *self.script_dir.borrow_mut() = script_dir(path.as_deref());
            *self.project_root.borrow_mut() = None;
            let mut settings = SettingsStore::load(path.as_deref());
            if let Some(error) = settings.take_error() {
                self.output.error(error);
            }
            *self.settings.borrow_mut() = settings;
            name = path.unwrap_or_else(|| self.editor.untitled_name());
            language = self.editor.language();
            self.running_kind = language;
            from_project = false;
        }

        self.pages
            .borrow_mut()
            .reset(cfg::DEFAULT_CANVAS_WIDTH, cfg::DEFAULT_CANVAS_HEIGHT);
        self.menu.borrow_mut().clear();
        self.audio.stop_all();
        *self.pending_reset.borrow_mut() = None;
        self.pending.clear();
        self.pacing.speed.set(cfg::DEFAULT_SPEED);
        self.active_thread = None;
        self.images.borrow_mut().begin_run();
        self.image_api_allowed.set(false);
        if source.trim().is_empty() {
            self.menu.borrow_mut().set_mode(MenuMode::Runner);
            return true;
        }
        // A sandboxed macOS build gets access to a Finder-opened script's file
        // only. Ask once for its folder (and remember the grant) so `require`,
        // `dofile`, and relative asset paths can read files beside the script.
        // Project runs use the private cache, which needs no grant.
        if !from_project {
            let dir = self.script_dir.borrow().clone();
            if let Some(dir) = dir {
                let dir_text = dir.display().to_string();
                let title = crate::i18n::fill(
                    &self.ui_locale.app_text("sandbox.folder_title"),
                    &[("dir", &dir_text)],
                );
                if !crate::folder_access::ensure_script_folder(&dir, &title) {
                    self.output.error(crate::i18n::fill(
                        &self.ui_locale.app_text("sandbox.folder_denied"),
                        &[("dir", &dir_text)],
                    ));
                }
            }
        }
        let chunk_name = format!("@{name}");
        self.variable_names.clear();
        let result = if language.is_crayon() {
            let result = match project_version {
                Some(version) => crate::crayon_lang::transpile_project(
                    &source,
                    &self.locales,
                    version,
                    &project_aliases,
                ),
                None => crate::crayon_lang::transpile(&source, &self.locales, None),
            };
            match result {
                Ok(crate::crayon_lang::Transpiled {
                    lua,
                    locale,
                    version,
                    variable_names,
                }) => {
                    self.script_locale = locale.clone();
                    self.script_version = version;
                    self.image_api_allowed.set(from_project && version >= 2);
                    self.variable_names = variable_names;
                    let _guard = enter_script(locale, ScriptKind::Crayon, version);
                    self.start_chunk(&lua, &chunk_name, true)
                }
                Err(error) => {
                    self.report_transpile_error(&name, &error);
                    return false;
                }
            }
        } else {
            let version = project_version.unwrap_or(crate::lang_spec::DEFAULT_API_VERSION);
            self.script_locale = self.locales.english();
            self.script_version = version;
            self.image_api_allowed.set(from_project && version >= 2);
            self.apply_package_path();
            let _guard = enter_script(self.script_locale.clone(), ScriptKind::Lua, version);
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

    /// Prepend the running script's directory to Lua's `package.path` so
    /// `.lua` `require` resolves relative modules next to the script.
    fn apply_package_path(&mut self) {
        let path = match self.script_dir.borrow().as_deref() {
            Some(dir) => format!(
                "{}/?.lua;{}/?/init.lua;{}",
                dir.display(),
                dir.display(),
                self.base_package_path
            ),
            None => self.base_package_path.clone(),
        };
        if let Err(e) = self
            .lua
            .globals()
            .get::<mlua::Table>("package")
            .and_then(|p| p.set("path", path))
        {
            self.output
                .error(format!("could not set package.path: {e}"));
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
        self.apply_editor_cursor();
        self.editor.set_focused(true);
        self.window.request_redraw();
    }

    /// Stop a running project/script and show its editor.
    pub fn pause_for_edit(&mut self) {
        if !self.back_visible {
            self.halt_script();
            self.audio.stop_all();
        }
        self.show_back_now();
    }

    /// Show a hosted project surface (Files or Application Details).
    pub fn show_project_surface(&mut self, surface: crate::crapp::session::ProjectSurface) {
        self.editor.show_project_surface(surface);
        self.window.request_redraw();
    }

    /// Surface a Lua error on the editor, highlighting its line, and flip the
    /// page to the editor. Scripts started elsewhere (piped stdin) only report
    /// to their output sink.
    pub fn report_script_error(&mut self, error: &mlua::Error) {
        if let Some(timeout) = self.watchdog.take_timeout() {
            let message = self.timeout_message(&timeout);
            self.report_error_at(timeout.line, message);
            return;
        }
        if is_timeout_error(error) {
            // Defensive fallback: the trip flag was already consumed, but the
            // error still identifies itself as a watchdog abort.
            let line = lua_error_line(error);
            let timeout = Timeout {
                source: None,
                line,
                limit: self.watchdog.limit(),
            };
            let message = self.timeout_message(&timeout);
            self.report_error_at(line, message);
            return;
        }
        let message = format_lua_error_for(error, &self.script_locale, &self.variable_names);
        let line = lua_error_line(error);
        self.report_error_at(line, message);
    }

    /// Report the timeout recorded by the watchdog during the last Lua entry.
    fn report_script_timeout(&mut self) {
        let Some(timeout) = self.watchdog.take_timeout() else {
            return;
        };
        let message = self.timeout_message(&timeout);
        self.report_error_at(timeout.line, message);
    }

    /// The localized message for a watchdog abort, prefixed with the script
    /// location when the hook captured one.
    fn timeout_message(&self, timeout: &Timeout) -> String {
        let seconds = if timeout.limit.subsec_millis() == 0 {
            timeout.limit.as_secs().to_string()
        } else {
            format!("{:.1}", timeout.limit.as_secs_f64())
        };
        let message = self
            .ui_locale
            .error("script.timeout", &[("seconds", &seconds)]);
        match (timeout.source.as_deref(), timeout.line) {
            (Some(source), Some(line)) => format!("{source}:{line}: {message}"),
            (None, Some(line)) => format!("{line}: {message}"),
            _ => message,
        }
    }

    /// Surface a Lua failure on the editor (inline when a line is known),
    /// halting the script and flipping to the editor when it came from there.
    fn report_error_at(&mut self, line: Option<usize>, message: String) {
        self.output.error(message.clone());
        if !self.running_from_editor {
            return;
        }
        if let Some(member) = self.running_member.clone() {
            self.editor.activate_member(&member);
            self.sync_insert_context();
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
            self.apply_editor_cursor();
            if focused {
                self.window.set_ime_allowed(true);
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
        if let Some(member) = self.running_member.clone() {
            self.editor.activate_member(&member);
            self.sync_insert_context();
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
            self.apply_editor_cursor();
            if focused {
                self.window.set_ime_allowed(true);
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
                self.editor.release_pointer();
                self.window.set_ime_allowed(false);
                self.apply_front_cursor();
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
            self.apply_editor_cursor();
            self.editor.mark_dirty();
            self.start_flip(std::f32::consts::PI);
        }
        self.editor.set_focused(true);
        self.window.request_redraw();
    }

    /// Re-run the project/script and show the drawing, or stay on the editor
    /// when it does not compile.
    pub fn run_now(&mut self) {
        if self.run_editor() {
            self.show_front_now();
        } else {
            self.show_back_now();
        }
    }

    fn show_front_now(&mut self) {
        self.menu.borrow_mut().set_mode(MenuMode::Runner);
        self.back_visible = false;
        self.editor.dismiss_find();
        self.editor.release_pointer();
        self.angle = 0.0;
        self.flip = None;
        self.texture_side = None;
        self.window.set_ime_allowed(false);
        self.apply_front_cursor();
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

    /// Blink the caret and pick up new errors while the back is up.
    pub fn tick_editor(&mut self) -> bool {
        if !self.back_visible {
            return false;
        }
        self.editor.tick()
    }

    pub fn editor_event(&mut self, event: &winit::event::WindowEvent) -> bool {
        let changed = self.editor.handle_event(event);
        if self.editor.take_host_save_as_request() {
            self.save_project_dialog();
        } else if self.editor.take_host_save_request() {
            self.save_project();
        }
        if changed {
            self.sync_insert_context();
        }
        changed
    }

    pub fn editor_is_composing(&self) -> bool {
        self.editor.is_composing()
    }

    pub fn editor_mouse_move(&mut self, x: f32, y: f32) -> bool {
        // The editor fills the window, so window physical coordinates are
        // already editor coordinates.
        self.editor.update_pointer(x, y);
        let changed = self.editor.mouse_moved(x, y);
        self.apply_editor_cursor();
        changed
    }

    pub fn editor_mouse_press(&mut self, x: f32, y: f32) -> bool {
        self.editor.update_pointer(x, y);
        let changed = self.editor.mouse_pressed(x, y);
        self.editor.refresh_pointer();
        self.apply_editor_cursor();
        if changed {
            self.sync_insert_context();
        }
        changed
    }

    pub fn editor_mouse_release(&mut self) -> bool {
        let changed = self.editor.mouse_released();
        self.editor.refresh_pointer();
        self.apply_editor_cursor();
        changed
    }

    pub fn editor_drop_hovered(&mut self, hovering: bool) -> bool {
        self.editor.drop_hovered(hovering)
    }

    pub fn editor_drop_file(&mut self, path: &std::path::Path) -> bool {
        self.editor.import_dropped_path(path)
    }

    pub fn editor_mouse_right_press(&mut self, x: f32, y: f32) -> bool {
        let changed = self.editor.mouse_right_pressed(x, y);
        self.editor.refresh_pointer();
        self.apply_editor_cursor();
        changed
    }

    pub fn editor_wheel_lines(&mut self, lines: f32, pointer_x: f32, pointer_y: f32) -> bool {
        self.editor.wheel_lines_at(lines, pointer_x, pointer_y)
    }

    pub fn editor_wheel_pixels(&mut self, dy: f32, pointer_x: f32, pointer_y: f32) -> bool {
        self.editor.wheel_pixels_at(dy, pointer_x, pointer_y)
    }

    /// Apply a window resize to the surface and the editor page.
    pub fn resize_surface(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.input.window_size.set((w, h));
        self.editor.resize(w, h);
        self.window.request_redraw();
    }

    /// Ask to save unsaved edits. Returns false when the action should abort.
    pub fn confirm_discard(&mut self) -> bool {
        if !self.is_modified() {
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
                if self.editor.is_hosted() {
                    self.save_project()
                } else if self.editor.path().is_some() {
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
        if self.editor.is_hosted() {
            self.save_project();
        } else if self.editor.path().is_some() {
            self.editor.save();
        } else {
            self.save_dialog();
        }
        self.sync_window_title();
        // A save failure may have produced a global error panel.
        self.window.request_redraw();
    }

    pub fn save_as_from_menu(&mut self) {
        if self.editor.is_hosted() {
            self.save_project_dialog();
        } else {
            self.save_dialog();
        }
        self.sync_window_title();
        self.window.request_redraw();
    }

    pub fn open_find_from_menu(&mut self) {
        if !self.editor_visible() {
            self.show_back_now();
        }
        self.editor.open_find();
        self.window.request_redraw();
    }

    pub fn open_replace_from_menu(&mut self) {
        if !self.editor_visible() {
            self.show_back_now();
        }
        self.editor.open_replace();
        self.window.request_redraw();
    }

    pub fn select_all_from_menu(&mut self) {
        if !self.editor_visible() {
            self.show_back_now();
        }
        self.editor.select_all();
        self.window.request_redraw();
    }

    fn save_dialog(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.save_title"))
            .set_file_name(self.editor.suggested_file_name())
            .add_filter(
                self.ui_locale.app_text("dialogs.filter_crayon"),
                &["crayon"],
            )
            .add_filter(self.ui_locale.app_text("dialogs.filter_lua"), &["lua"]);
        if let Ok(dir) = crate::storage::ensure_scripts_dir() {
            dialog = dialog.set_directory(dir);
        }
        let picked = dialog.save_file();
        if let Some(path) = picked.and_then(|p| p.to_str().map(str::to_string)) {
            let saved = self.editor.save_as(path);
            if saved {
                self.sync_insert_context();
            }
            return saved;
        }
        false
    }

    fn save_project_dialog(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new()
            .set_title(self.ui_locale.app_text("dialogs.save_title"))
            .set_file_name(self.editor.suggested_file_name())
            .add_filter(self.ui_locale.app_text("dialogs.filter_crapp"), &["crapp"]);
        if let Ok(dir) = crate::storage::ensure_scripts_dir() {
            dialog = dialog.set_directory(dir);
        }
        let Some(mut path) = dialog
            .save_file()
            .and_then(|p| p.to_str().map(str::to_string))
        else {
            return false;
        };
        if !crate::crapp::is_crapp_path(Path::new(&path)) {
            path.push_str(".crapp");
        }
        self.save_project_as(path)
    }

    pub fn start_chunk(
        &mut self,
        src: &str,
        name: &str,
        sandboxed: bool,
    ) -> Result<(), mlua::Error> {
        let chunk = self.lua.load(src).set_name(name);
        let chunk = if sandboxed {
            let version = self.script_version;
            if !self.crayon_envs.contains_key(&version) {
                let env = crate::lua_api::install_crayon_sandbox(&self.lua, version)?;
                self.crayon_envs.insert(version, env);
            }
            chunk.set_environment(self.crayon_envs[&version].clone())
        } else {
            let env = self.lua_env()?;
            chunk.set_environment(env)
        };
        let function = chunk.into_function()?;
        let thread = self.lua.create_thread(function)?;
        self.active_thread = Some(thread);
        Ok(())
    }

    /// A version-aware global environment for `.lua` chunks. It proxies the
    /// real globals (`__index = _G`) so the full standard library stays
    /// available, while removed/renamed API names raise a migration error
    /// instead of a nil call. `load`/`require`/`dofile` can still bypass this;
    /// `.lua` is deliberately arbitrary code.
    fn lua_env(&mut self) -> Result<mlua::Table, mlua::Error> {
        let version = self.script_version;
        if let Some(env) = self.lua_envs.get(&version) {
            return Ok(env.clone());
        }
        let env = crate::lua_api::install_lua_proxy(&self.lua, version)?;
        self.lua_envs.insert(version, env.clone());
        Ok(env)
    }

    pub fn apply_pending_reset(&mut self) {
        let want = *self.pending_reset.borrow();
        if let Some((w, h)) = want {
            self.pages.borrow_mut().reset(w.max(1), h.max(1));
            *self.pending_reset.borrow_mut() = None;
        }
    }

    /// Drain completed image decodes. Safe to call before `tick_lua`; it only
    /// wakes a parked flipbook and requests a repaint, never restarts a script.
    pub fn poll_image_results(&mut self) {
        let events = self.images.borrow_mut().poll();
        let mut wake = false;
        for event in events {
            if let Some(error) = event.error {
                self.output.error(format!("image: {error}"));
            }
            if event.wanted {
                wake = true;
            }
        }
        if wake {
            self.pages.borrow_mut().dirty = true;
            self.pacing.next_frame.set(None);
            self.window.request_redraw();
        }
    }

    pub fn tick_lua(&mut self) {
        if !self.pacing.ready() {
            return;
        }
        if self.active_thread.is_none() {
            self.clock.clear_wait();
            return;
        }
        // `wait()` suspends the coroutine on an active-time target; do not
        // spend a frame budget or resume before it is reached.
        if !self.clock.wait_ready() {
            return;
        }
        self.update_telemetry_metrics();
        self.pacing.reset_frame();
        let Some(t) = self.active_thread.take() else {
            return;
        };
        self.clock.clear_wait();
        let kind = if self.running_kind.is_crayon() {
            ScriptKind::Crayon
        } else {
            ScriptKind::Lua
        };
        let _guard = enter_script(self.script_locale.clone(), kind, self.script_version);
        // The budget covers only this entry into Lua; flip() yields and ends it.
        let result = {
            let _armed = self.watchdog.arm();
            t.resume::<()>(())
        };
        self.input.clear_edges();
        // Check the watchdog before the result: a script that catches the
        // abort with pcall and then yields would return Ok, but it must still
        // be stopped.
        if self.watchdog.timed_out() {
            self.pacing.next_frame.set(None);
            self.report_script_timeout();
            return;
        }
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

    /// Wall-clock instant at which a pending `wait()` or the next timer must
    /// resume the script. `None` once the clock is frozen or nothing is pending.
    pub fn script_wake(&self, now: Instant) -> Option<Instant> {
        let pacing_ready = self.pacing.wait_until().is_none();
        let wait = self.clock.wait_wall_deadline(now, pacing_ready);
        let timer = self
            .timers
            .borrow()
            .next_deadline()
            .and_then(|deadline| self.clock.wall_deadline(now, deadline));
        match (wait, timer) {
            (Some(wait), Some(timer)) => Some(wait.min(timer)),
            (Some(wait), None) => Some(wait),
            (None, timer) => timer,
        }
    }

    /// Update the smoothed telemetry metrics at a frame boundary. Reads the
    /// per-frame op counter before `reset_frame()` clears it.
    fn update_telemetry_metrics(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().max(1e-4);
        self.last_frame = now;
        let fps = 1.0 / dt;
        self.fps_measured = if self.fps_measured == 0.0 {
            fps
        } else {
            self.fps_measured + (fps - self.fps_measured) * 0.1
        };
        let ops_rate = self.pacing.ops.get() as f32 * fps;
        self.ops_per_sec = if self.ops_per_sec == 0.0 {
            ops_rate
        } else {
            self.ops_per_sec + (ops_rate - self.ops_per_sec) * 0.1
        };
    }

    /// Draw the telemetry overlay into the presented buffer (lower-left).
    pub fn draw_telemetry(&mut self) {
        if !self.telemetry {
            return;
        }
        let intended = 1.0 / self.pacing.interval.get().as_secs_f32();
        let line = format!(
            "fps {:.0}/{:.0}  ops {:.0}/s",
            self.fps_measured, intended, self.ops_per_sec
        );
        let attrs = TextAttributes::default();
        let step = self.overlay_text.line_step(&attrs);
        let y = {
            let pm = self.pages.borrow();
            let c = pm.displayed_ref().expect("displayed canvas");
            c.height as f32 - cfg::TEXT_MARGIN_Y - step
        };
        let mut pm = self.pages.borrow_mut();
        let canvas = pm.displayed_mut();
        self.overlay_text
            .draw(canvas, &line, cfg::TEXT_MARGIN_X, y, &attrs, [40, 40, 40]);
    }

    /// Toggle the telemetry overlay; returns the new on/off state.
    pub fn toggle_telemetry(&mut self) -> bool {
        self.telemetry = !self.telemetry;
        self.telemetry
    }

    /// Run one stored Lua callback on the main state with the same per-entry
    /// watchdog budget and error reporting as a chunk resume.
    fn run_lua_callback(&mut self, callback: mlua::Function) -> bool {
        let kind = if self.running_kind.is_crayon() {
            ScriptKind::Crayon
        } else {
            ScriptKind::Lua
        };
        let _guard = enter_script(self.script_locale.clone(), kind, self.script_version);
        let result = {
            let _armed = self.watchdog.arm();
            callback.call::<()>(())
        };
        if self.watchdog.timed_out() {
            self.report_script_timeout();
            false
        } else if let Err(e) = result {
            self.report_script_error(&e);
            false
        } else {
            true
        }
    }

    /// Fire due `timers.*` callbacks. Runs before `tick_lua` so a callback sees
    /// the same clock reading the script would. No store borrow is held while a
    /// callback runs, so it may create, pause, cancel, or clear timers.
    pub fn poll_timers(&mut self) {
        if !self.clock.is_running() {
            return;
        }
        let now = self.clock.active();
        let due = self.timers.borrow().due_ids(now);
        for id in due {
            let Some(callback) = self.timers.borrow().function(&self.lua, id) else {
                continue;
            };
            // Account for the fire before running it: one-shots are removed and
            // repeaters reschedule from `now`, so a callback sees an up-to-date id.
            if !self.timers.borrow_mut().prepare_fire(id, now, &self.lua) {
                continue;
            }
            if !self.run_lua_callback(callback) {
                // Disable a failing timer instead of repeating its error every frame.
                self.timers.borrow_mut().cancel(&self.lua, id);
            }
        }
    }

    /// Call Lua callbacks for native menu clicks queued by the event loop.
    ///
    /// The menu borrow is released before each call so a callback may add,
    /// remove, or clear menus (including its own entry).
    pub fn pump_menu_events(&mut self) -> (bool, Vec<AppAction>) {
        let (handles, inserts) = {
            let mut menu = self.menu.borrow_mut();
            (menu.drain_events(), menu.drain_insert_commands())
        };
        let mut ran = false;
        for handle in handles {
            let callback = self.menu.borrow().callback(&self.lua, handle);
            if let Some(callback) = callback {
                self.run_lua_callback(callback);
                ran = true;
            }
        }
        if !inserts.is_empty() {
            let language = self.editor.language();
            let locale = self.editor.script_locale();
            let mut inserted = false;
            for command in inserts {
                let snippet = match command {
                    crate::insert::InsertCommand::Language(item) => {
                        crate::insert::language_snippet(item, language, &locale)
                    }
                    crate::insert::InsertCommand::Api(item) => {
                        crate::insert::api_snippet(item, language, &locale)
                    }
                };
                if self.editor.insert_snippet(&snippet) {
                    inserted = true;
                }
            }
            if inserted {
                ran = true;
                self.sync_insert_context();
                self.sync_window_title();
                self.window.request_redraw();
            }
        }
        let actions = self.menu.borrow_mut().drain_app_actions();
        (ran, actions)
    }

    /// Refresh the Language/API menu items for the current document context.
    pub fn sync_insert_context(&mut self) {
        let language = self.editor.language();
        let locale = self.editor.script_locale();
        let version = self.editor.script_version();
        let revision = self.editor.profile_revision();
        self.menu
            .borrow_mut()
            .set_insert_context(language, locale, version, revision);
    }

    /// Insert an `#RRGGBB` color chosen in the native picker.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn insert_color_from_picker(&mut self, rgb: [u8; 3]) -> bool {
        let language = self.editor.language();
        let snippet = crate::editor::Snippet::new(crate::insert::hex_literal(language, rgb));
        let inserted = self.editor.insert_snippet(&snippet);
        if inserted {
            self.sync_insert_context();
            self.sync_window_title();
            self.window.request_redraw();
        }
        inserted
    }

    /// Insert a named X11 color chosen in the searchable palette.
    pub fn insert_color_name(&mut self, name: &str) -> bool {
        let language = self.editor.language();
        let snippet = crate::editor::Snippet::new(crate::insert::color_literal(language, name));
        let inserted = self.editor.insert_snippet(&snippet);
        if inserted {
            self.sync_insert_context();
            self.sync_window_title();
            self.window.request_redraw();
        }
        inserted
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
            if trimmed == "help" {
                let locale = self.locales.english();
                self.output.line(crate::help::crayon_help_text_for(&locale));
                return;
            }
            if self.active_thread.is_some() {
                self.output.error(self.ui_locale.app_text("warnings.busy"));
                return;
            }
        }

        if !self.pending.is_empty() {
            self.pending.push('\n');
        }
        self.pending.push_str(&line);

        // Multi-line `.crayon` blocks are collected until every `loop`/`if`
        // has its matching `end`. Single complete commands run immediately.
        if !crate::crayon_lang::is_complete(&self.pending, &self.locales, None) {
            return;
        }

        let src = std::mem::take(&mut self.pending);
        self.variable_names.clear();
        let crate::crayon_lang::Transpiled {
            lua,
            locale,
            version,
            variable_names,
        } = match crate::crayon_lang::transpile(&src, &self.locales, None) {
            Ok(transpiled) => transpiled,
            Err(error) => {
                self.output
                    .error(format!("stdin:{}: {}", error.line, error.message));
                return;
            }
        };
        self.script_locale = locale.clone();
        self.script_version = version;
        self.variable_names = variable_names;
        let _guard = enter_script(locale, ScriptKind::Crayon, version);
        self.running_from_editor = false;
        if let Err(error) = self.start_chunk(&lua, "=stdin", true) {
            print_lua_error(
                &self.output,
                &error,
                &self.script_locale,
                &self.variable_names,
            );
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
        // The back face shares the paper texture, so its bind group must be
        // rebuilt too.
        self.editor_bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.editor_texture,
            &self.gpu.sampler,
            &self.uniform_buffer,
        );
        // New textures start blank; the next render uploads the active side.
        self.texture_side = None;
    }

    /// Keep the back face's ink texture at the editor canvas (window) size.
    fn ensure_editor_texture(&mut self) {
        let w = self.editor.canvas().width.max(1);
        let h = self.editor.canvas().height.max(1);
        if self.editor_texture.width() == w && self.editor_texture.height() == h {
            return;
        }
        self.editor_texture = create_uninit_texture(&self.device, w, h, "editor ink");
        self.editor_bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.editor_texture,
            &self.gpu.sampler,
            &self.uniform_buffer,
        );
        // The new texture is blank until the next upload.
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
        self.editor
            .resize(self.config.width.max(1), self.config.height.max(1));

        // Whichever face is toward the viewer owns its ink texture. The editor
        // fills the window, so its texture matches the window surface.
        let back = self.angle > FRAC_PI_2;
        if back {
            self.ensure_editor_texture();
            let redrew = self.editor.render_if_dirty();
            if redrew || self.texture_side != Some(Side::Back) {
                {
                    let editor = self.editor.canvas();
                    self.queue.write_texture(
                        wgpu::ImageCopyTexture {
                            texture: &self.editor_texture,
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
        let (vp_x, vp_y, vp_w, vp_h) = if back {
            (0.0, 0.0, target_w.max(1.0), target_h.max(1.0))
        } else {
            page_viewport(target_w, target_h, canvas_w, canvas_h)
        };
        let ink_group = if back {
            &self.editor_bind_group
        } else {
            &self.bind_group
        };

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
            pass.set_bind_group(0, ink_group, &[]);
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

/// Aspect-fit, centered viewport for the drawing page inside the surface.
pub(crate) fn page_viewport(
    target_w: f32,
    target_h: f32,
    canvas_w: f32,
    canvas_h: f32,
) -> (f32, f32, f32, f32) {
    let w = target_w.max(1.0);
    let h = target_h.max(1.0);
    let canvas_aspect = (canvas_w / canvas_h.max(0.001)).max(0.001);
    let target_aspect = w / h;
    let (vp_w, vp_h) = if target_aspect > canvas_aspect {
        (h * canvas_aspect, h)
    } else {
        (w, w / canvas_aspect)
    };
    ((w - vp_w) * 0.5, (h - vp_h) * 0.5, vp_w, vp_h)
}

pub fn create_uninit_texture(device: &wgpu::Device, w: u32, h: u32, label: &str) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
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
    })
}

pub fn create_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    w: u32,
    h: u32,
    data: &[u8],
    label: &str,
) -> wgpu::Texture {
    let tex = create_uninit_texture(device, w, h, label);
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
    use super::{
        api_display_name, api_param, format_lua_error, format_lua_error_for, page_viewport,
    };
    use mlua::Error;
    use std::collections::HashMap;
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

    fn names() -> HashMap<String, String> {
        let mut names = HashMap::new();
        names.insert("_cz_1".to_string(), "счёт".to_string());
        names.insert("_cz_2".to_string(), "центр_x".to_string());
        names
    }

    #[test]
    fn generated_names_are_restored_in_runtime_errors() {
        let english = crate::i18n::LocaleRegistry::embedded().english();
        let error = lua_callback(Error::RuntimeError(
            "attempt to call a nil value (global '_cz_1')".into(),
        ));
        assert_eq!(
            format_lua_error_for(&error, &english, &names()),
            "/tmp/example.lua:4 (draw): attempt to call a nil value (global 'счёт')"
        );
    }

    #[test]
    fn generated_names_are_restored_in_location_function_names() {
        let english = crate::i18n::LocaleRegistry::embedded().english();
        let error = Error::CallbackError {
            traceback: "stack traceback:\n\t/tmp/example.lua:4: in local '_cz_2'\n".into(),
            cause: Arc::new(Error::RuntimeError("boom".into())),
        };
        assert_eq!(
            format_lua_error_for(&error, &english, &names()),
            "/tmp/example.lua:4 (центр_x): boom"
        );
    }

    #[test]
    fn hashes_in_paths_are_not_rewritten() {
        let english = crate::i18n::LocaleRegistry::embedded().english();
        let error = lua_callback(Error::RuntimeError(
            "cannot open /tmp/_cz_1.lua or _cz_2.lua".into(),
        ));
        assert_eq!(
            format_lua_error_for(&error, &english, &names()),
            "/tmp/example.lua:4 (draw): cannot open /tmp/_cz_1.lua or _cz_2.lua"
        );
    }

    #[test]
    fn empty_name_map_preserves_lua_error_text() {
        let english = crate::i18n::LocaleRegistry::embedded().english();
        let error = lua_callback(Error::RuntimeError(
            "attempt to call a nil value (global '_cz_1')".into(),
        ));
        assert_eq!(
            format_lua_error_for(&error, &english, &HashMap::new()),
            "/tmp/example.lua:4 (draw): attempt to call a nil value (global '_cz_1')"
        );
    }

    #[test]
    fn front_viewport_is_letterboxed_to_the_canvas() {
        let (x, y, w, h) = page_viewport(1000.0, 800.0, 1600.0, 1200.0);
        assert!(x.abs() < 0.01);
        assert!((y - 25.0).abs() < 0.01);
        assert!((w - 1000.0).abs() < 0.01);
        assert!((h - 750.0).abs() < 0.01);
    }

    #[test]
    fn tall_surface_letterboxes_vertically() {
        let (x, y, w, h) = page_viewport(800.0, 1000.0, 1600.0, 1200.0);
        assert!(x.abs() < 0.01);
        assert!((y - 200.0).abs() < 0.01);
        assert!((w - 800.0).abs() < 0.01);
        assert!((h - 600.0).abs() < 0.01);
    }

    #[test]
    fn api_params_use_the_renamed_commands() {
        assert_eq!(api_param("floodfill", 1), Some("x"));
        assert_eq!(api_param("flipon", 1), Some("fps"));
        assert_eq!(api_param("savepng", 1), Some("path"));
        assert_eq!(api_param("mousedown", 1), Some("name"));
        assert_eq!(api_param("mouseclick", 1), Some("name"));
        assert_eq!(api_param("cursor", 1), Some("name"));
        assert_eq!(api_param("_cursor", 1), Some("name"));
        // Version-gated calls are hidden globals; errors name the public word.
        let english = crate::i18n::LocaleData::english();
        assert_eq!(api_display_name(&english, "_cursor"), "cursor");
        assert_eq!(api_display_name(&english, "_language"), "language");
        for old in [
            "flood_fill",
            "flip_on",
            "save_png",
            "mouse_down",
            "mouse_click",
        ] {
            assert_eq!(api_param(old, 1), None, "{old}");
        }
    }
}
