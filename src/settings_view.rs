//! In-app Settings window (Windows): a winit + wgpu window that reuses the paper
//! pipeline to draw localized controls. Every interaction sends a
//! `UserEvent::PreferencesChanged`, so `App::apply_preference` stays the single
//! mutation path (exactly like the macOS AppKit pane).

use std::rc::Rc;
use std::sync::Arc;

use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::Window;

use crate::canvas::CrayonCanvas;
use crate::config;
use crate::i18n::{LanguageChoice, LanguagePreference, LocaleData};
use crate::menu::UserEvent;
use crate::paper::PaperStyle;
use crate::preferences::{EditorTextSize, GamepadChoice, Preferences, PreferencesChange};
use crate::render::{
    build_bind_group, create_texture, page_viewport, quad_vertex_bytes, GpuContext, PaperPipeline,
};
use crate::text::{TextAttributes, TextEngine};

const QUAD_COUNT: u32 = 6;

// Layout in logical pixels. Rows are fixed-height; the window is sized to fit.
const MARGIN: f32 = 22.0;
const LABEL_X: f32 = 24.0;
const VALUE_X: f32 = 300.0;
const ROW_H: f32 = 38.0;
const TRACK_X0: f32 = 300.0;
const TRACK_W: f32 = 200.0;
const TRACK_H: f32 = 8.0;

const ROWS: usize = 8;

const ACCENT: [u8; 3] = [70, 110, 200];
const LABEL_COLOR: [u8; 3] = [45, 45, 45];
const VALUE_COLOR: [u8; 3] = [25, 25, 25];
const MUTED: [u8; 3] = [150, 150, 150];
const TRACK_COLOR: [u8; 3] = [210, 210, 210];

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Language,
    Paper,
    Gamepad,
    Audio,
    TextSize,
    Background,
    Music,
    Sfx,
}

const ROW_ORDER: [RowKind; ROWS] = [
    RowKind::Language,
    RowKind::Paper,
    RowKind::Gamepad,
    RowKind::Audio,
    RowKind::TextSize,
    RowKind::Background,
    RowKind::Music,
    RowKind::Sfx,
];

#[derive(Clone)]
pub struct SettingsSnapshot {
    pub paper: PaperStyle,
    pub preferences: Preferences,
    pub gamepads: Vec<GamepadChoice>,
    pub audio_outputs: Vec<String>,
    pub ui_locale: Arc<LocaleData>,
    pub languages: Vec<LanguageChoice>,
}

pub struct SettingsView {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    sampler: Arc<wgpu::Sampler>,
    pipeline: Rc<PaperPipeline>,
    bind_group: wgpu::BindGroup,
    paper_texture: wgpu::Texture,
    ink_texture: wgpu::Texture,
    uniform_buffer: wgpu::Buffer,
    quad_buffer: wgpu::Buffer,
    canvas: CrayonCanvas,
    text: TextEngine,
    proxy: EventLoopProxy<UserEvent>,
    snapshot: SettingsSnapshot,
    pointer: (f32, f32),
    dragging: Option<RowKind>,
}

impl SettingsView {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Rc<GpuContext>,
        proxy: EventLoopProxy<UserEvent>,
        snapshot: &SettingsSnapshot,
    ) -> Option<Self> {
        let window = event_loop
            .create_window(
                winit::window::WindowAttributes::default()
                    .with_title(snapshot.ui_locale.app_text("settings.title"))
                    .with_inner_size(winit::dpi::LogicalSize::new(700.0, 460.0))
                    .with_resizable(false),
            )
            .ok()?;
        let window = Arc::new(window);

        let surface = gpu.instance.create_surface(window.clone()).ok()?;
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
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&gpu.device, &config);

        let device = gpu.device.clone();
        let queue = gpu.queue.clone();
        let sampler = Arc::new(crate::render::create_linear_sampler(&device));

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("settings uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform_buffer, 0, &[0u8; 32]);

        let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("settings quad"),
            size: (QUAD_COUNT * 16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&quad_buffer, 0, &quad_vertex_bytes());

        let pipeline = gpu.pipeline(&device, format);

        let (w, h) = (config.width.max(1), config.height.max(1));
        let white = vec![255u8; (w * h * 4) as usize];
        let paper_texture = create_texture(&device, &queue, w, h, &white, "settings paper");
        let ink_texture = create_texture(&device, &queue, w, h, &white, "settings ink");
        let bind_group = build_bind_group(
            &device,
            &pipeline.bind_group_layout,
            &paper_texture,
            &ink_texture,
            &sampler,
            &uniform_buffer,
        );

        let mut view = Self {
            window,
            surface,
            config,
            device,
            queue,
            sampler,
            pipeline,
            bind_group,
            paper_texture,
            ink_texture,
            uniform_buffer,
            quad_buffer,
            canvas: CrayonCanvas::new(w, h),
            text: TextEngine::new(),
            proxy,
            snapshot: snapshot.clone(),
            pointer: (0.0, 0.0),
            dragging: None,
        };
        view.redraw();
        view.window.request_redraw();
        Some(view)
    }

    pub fn window_id(&self) -> winit::window::WindowId {
        self.window.id()
    }

    pub fn show(&self) {
        self.window.set_visible(true);
        self.window.focus_window();
    }

    /// Replace the displayed values with a fresh snapshot (used after a language
    /// change, which re-resolves every label).
    pub fn refresh(&mut self, snapshot: &SettingsSnapshot) {
        self.window
            .set_title(&snapshot.ui_locale.app_text("settings.title"));
        self.snapshot = snapshot.clone();
        self.redraw();
        self.window.request_redraw();
    }

    // ── interaction ──────────────────────────────────────────────────────

    fn send(&self, change: PreferencesChange) {
        let _ = self.proxy.send_event(UserEvent::PreferencesChanged(change));
    }

    fn row_kind_at(&self, y: f32) -> Option<RowKind> {
        if y < MARGIN {
            return None;
        }
        ROW_ORDER.get(((y - MARGIN) / ROW_H) as usize).copied()
    }

    fn cycle(&mut self, kind: RowKind) {
        match kind {
            RowKind::Language => {
                let langs = &self.snapshot.languages;
                let idx = language_index(langs, &self.snapshot.preferences.language);
                let next = (idx + 1) % langs.len();
                let pref = language_preference_for_index(langs, next);
                self.snapshot.preferences.language = pref.clone();
                self.send(PreferencesChange::Language(pref));
            }
            RowKind::Paper => {
                let idx = PaperStyle::ALL
                    .iter()
                    .position(|style| *style == self.snapshot.paper)
                    .unwrap_or(0);
                let next = PaperStyle::ALL[(idx + 1) % PaperStyle::ALL.len()];
                self.snapshot.paper = next;
                self.send(PreferencesChange::Paper(next));
            }
            RowKind::Gamepad => {
                let pads = &self.snapshot.gamepads;
                let idx = pads
                    .iter()
                    .position(|choice| choice.preference == self.snapshot.preferences.gamepad)
                    .unwrap_or(0);
                let next = (idx + 1) % pads.len();
                let pref = pads[next].preference.clone();
                self.snapshot.preferences.gamepad = pref.clone();
                self.send(PreferencesChange::Gamepad(pref));
            }
            RowKind::Audio => {
                let entries = self.audio_entries();
                let idx = entries
                    .iter()
                    .position(|entry| *entry == self.snapshot.preferences.audio_output)
                    .unwrap_or(0);
                let next = (idx + 1) % entries.len();
                let device = entries[next].clone();
                self.snapshot.preferences.audio_output = device.clone();
                self.send(PreferencesChange::AudioOutput(device));
            }
            RowKind::TextSize => {
                let idx = EditorTextSize::ALL
                    .iter()
                    .position(|size| *size == self.snapshot.preferences.editor_text_size)
                    .unwrap_or(1);
                let next = EditorTextSize::ALL[(idx + 1) % EditorTextSize::ALL.len()];
                self.snapshot.preferences.editor_text_size = next;
                self.send(PreferencesChange::EditorTextSize(next));
            }
            RowKind::Background | RowKind::Music | RowKind::Sfx => {}
        }
        self.redraw();
        self.window.request_redraw();
    }

    fn toggle_background(&mut self) {
        let enabled = !self.snapshot.preferences.background_windows;
        self.snapshot.preferences.background_windows = enabled;
        self.send(PreferencesChange::BackgroundWindows(enabled));
        self.redraw();
        self.window.request_redraw();
    }

    fn set_slider_from_x(&mut self, kind: RowKind, x: f32) {
        let value = ((x - TRACK_X0) / TRACK_W).clamp(0.0, 1.0);
        match kind {
            RowKind::Music => {
                self.snapshot.preferences.music_volume = value;
                self.send(PreferencesChange::MusicVolume(value));
            }
            RowKind::Sfx => {
                self.snapshot.preferences.sfx_volume = value;
                self.send(PreferencesChange::SfxVolume(value));
            }
            _ => return,
        }
        self.redraw();
        self.window.request_redraw();
    }

    fn audio_entries(&self) -> Vec<Option<String>> {
        let mut entries: Vec<Option<String>> = vec![None];
        for name in &self.snapshot.audio_outputs {
            if !entries
                .iter()
                .any(|entry| entry.as_deref() == Some(name.as_str()))
            {
                entries.push(Some(name.clone()));
            }
        }
        if let Some(saved) = &self.snapshot.preferences.audio_output {
            if !entries
                .iter()
                .any(|entry| entry.as_deref() == Some(saved.as_str()))
            {
                entries.push(Some(saved.clone()));
            }
        }
        entries
    }

    // ── drawing ─────────────────────────────────────────────────────────

    fn redraw(&mut self) {
        self.canvas.clear();
        let locale = self.snapshot.ui_locale.clone();
        let attrs = TextAttributes::default();

        for (index, kind) in ROW_ORDER.iter().enumerate() {
            let y = MARGIN + index as f32 * ROW_H;
            let label = row_label(*kind, &locale);
            self.text
                .draw(&mut self.canvas, &label, LABEL_X, y, &attrs, LABEL_COLOR);
            match kind {
                RowKind::Background => self.draw_checkbox(y),
                RowKind::Music | RowKind::Sfx => self.draw_slider(*kind, y),
                _ => {
                    let value = row_value(*kind, &self.snapshot, &locale);
                    self.text
                        .draw(&mut self.canvas, &value, VALUE_X, y, &attrs, VALUE_COLOR);
                }
            }
        }

        let footnote_y = MARGIN + ROWS as f32 * ROW_H + 4.0;
        let small = TextAttributes {
            size: config::TEXT_DEFAULT_SIZE * 0.8,
            ..TextAttributes::default()
        };
        self.text.draw(
            &mut self.canvas,
            &locale.app_text("settings.footnote"),
            LABEL_X,
            footnote_y,
            &small,
            MUTED,
        );
    }

    fn draw_checkbox(&mut self, y: f32) {
        let checked = self.snapshot.preferences.background_windows;
        let x0 = VALUE_X as i32;
        let y0 = (y + ROW_H / 2.0 - 8.0) as i32;
        self.canvas.fill_rect(x0, y0, 16, 16, [120, 120, 120]);
        self.canvas
            .fill_rect(x0 + 1, y0 + 1, 14, 14, [255, 255, 255]);
        if checked {
            self.canvas.fill_rect(x0 + 3, y0 + 3, 10, 10, ACCENT);
        }
    }

    fn draw_slider(&mut self, kind: RowKind, y: f32) {
        let value = match kind {
            RowKind::Music => self.snapshot.preferences.music_volume,
            _ => self.snapshot.preferences.sfx_volume,
        };
        let x0 = TRACK_X0 as i32;
        let y0 = (y + ROW_H / 2.0 - TRACK_H / 2.0) as i32;
        self.canvas
            .fill_rect(x0, y0, TRACK_W as i32, TRACK_H as i32, TRACK_COLOR);
        let filled = (TRACK_W * value).round() as i32;
        if filled > 0 {
            self.canvas
                .fill_rect(x0, y0, filled, TRACK_H as i32, ACCENT);
        }
        let percent = format!("{}%", (value * 100.0).round() as i32);
        let attrs = TextAttributes::default();
        self.text.draw(
            &mut self.canvas,
            &percent,
            TRACK_X0 + TRACK_W + 14.0,
            y,
            &attrs,
            VALUE_COLOR,
        );
    }

    // ── GPU plumbing (same shape as the viewer) ──────────────────────────

    fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(1);
        let h = h.max(1);
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.canvas = CrayonCanvas::new(w, h);
        let white = vec![255u8; (w * h * 4) as usize];
        self.paper_texture =
            create_texture(&self.device, &self.queue, w, h, &white, "settings paper");
        self.ink_texture = create_texture(&self.device, &self.queue, w, h, &white, "settings ink");
        self.bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.ink_texture,
            &self.sampler,
            &self.uniform_buffer,
        );
    }

    fn upload(&mut self) {
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.ink_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.canvas.pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(self.canvas.width * 4),
                rows_per_image: Some(self.canvas.height),
            },
            wgpu::Extent3d {
                width: self.canvas.width,
                height: self.canvas.height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn render(&mut self) {
        self.upload();
        let output = match self.surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::Lost) | Err(wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        let view = output.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("settings pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let (vw, vh) = (self.config.width as f32, self.config.height as f32);
            let (vp_x, vp_y, vp_w, vp_h) =
                page_viewport(vw, vh, self.canvas.width as f32, self.canvas.height as f32);
            pass.set_pipeline(&self.pipeline.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.quad_buffer.slice(..));
            pass.set_viewport(vp_x, vp_y, vp_w.max(1.0), vp_h.max(1.0), 0.0, 1.0);
            pass.draw(0..QUAD_COUNT, 0..1);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }

    /// Handle a window event; returns `true` when the settings window should
    /// close (and be dropped by `App`).
    pub fn on_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CloseRequested => true,
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: Key::Named(NamedKey::Escape),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => true,
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (position.x as f32, position.y as f32);
                if let Some(kind) = self.dragging {
                    self.set_slider_from_x(kind, self.pointer.0);
                }
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if let Some(kind) = self.row_kind_at(y) {
                    match kind {
                        RowKind::Background => self.toggle_background(),
                        RowKind::Music | RowKind::Sfx => {
                            self.dragging = Some(kind);
                            self.set_slider_from_x(kind, x);
                        }
                        _ => self.cycle(kind),
                    }
                }
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.dragging = None;
                false
            }
            WindowEvent::Resized(size) => {
                self.resize(size.width, size.height);
                self.redraw();
                self.window.request_redraw();
                false
            }
            WindowEvent::RedrawRequested => {
                self.render();
                false
            }
            _ => false,
        }
    }
}

// ── label/value helpers (mirror the macOS pane's formatting) ─────────────

fn row_label(kind: RowKind, locale: &LocaleData) -> String {
    let key = match kind {
        RowKind::Language => "settings.language",
        RowKind::Paper => "settings.paper",
        RowKind::Gamepad => "settings.gamepad",
        RowKind::Audio => "settings.audio_output",
        RowKind::TextSize => "settings.editor_text_size",
        RowKind::Background => "settings.background",
        RowKind::Music => "settings.music",
        RowKind::Sfx => "settings.sound_effects",
    };
    locale.app_text(key)
}

fn row_value(kind: RowKind, snapshot: &SettingsSnapshot, locale: &LocaleData) -> String {
    match kind {
        RowKind::Language => {
            let idx = language_index(&snapshot.languages, &snapshot.preferences.language);
            snapshot
                .languages
                .get(idx)
                .map(|choice| language_label(choice, locale))
                .unwrap_or_else(|| locale.app_text("settings.system_default"))
        }
        RowKind::Paper => paper_label(snapshot.paper, locale),
        RowKind::Gamepad => {
            let idx = snapshot
                .gamepads
                .iter()
                .position(|choice| choice.preference == snapshot.preferences.gamepad)
                .unwrap_or(0);
            snapshot
                .gamepads
                .get(idx)
                .map(|choice| gamepad_label(choice, idx, locale))
                .unwrap_or_else(|| locale.app_text("settings.any_gamepad"))
        }
        RowKind::Audio => {
            let entries = audio_entries(snapshot);
            let idx = entries
                .iter()
                .position(|entry| *entry == snapshot.preferences.audio_output)
                .unwrap_or(0);
            match entries.get(idx) {
                Some(Some(name)) => {
                    let available = snapshot.audio_outputs.iter().any(|item| item == name);
                    if idx > 0 && !available {
                        format!("{name} ({})", locale.app_text("settings.unavailable"))
                    } else {
                        name.clone()
                    }
                }
                _ => locale.app_text("settings.system_audio"),
            }
        }
        RowKind::TextSize => text_size_label(snapshot.preferences.editor_text_size, locale),
        RowKind::Background | RowKind::Music | RowKind::Sfx => String::new(),
    }
}

fn paper_label(style: PaperStyle, locale: &LocaleData) -> String {
    let key = match style {
        PaperStyle::Subtle => "settings.paper_subtle",
        PaperStyle::Parchment => "settings.paper_parchment",
        PaperStyle::None => "settings.paper_none",
    };
    locale.app_text(key)
}

fn text_size_label(size: EditorTextSize, locale: &LocaleData) -> String {
    let key = match size {
        EditorTextSize::Small => "settings.text_small",
        EditorTextSize::Medium => "settings.text_medium",
        EditorTextSize::Large => "settings.text_large",
    };
    locale.app_text(key)
}

fn language_label(choice: &LanguageChoice, locale: &LocaleData) -> String {
    if choice.code.is_none() {
        locale.app_text("settings.system_default")
    } else if choice.available {
        choice.name.clone()
    } else {
        format!(
            "{} ({})",
            choice.name.trim_end_matches(" (Unavailable)"),
            locale.app_text("settings.unavailable")
        )
    }
}

fn gamepad_label(choice: &GamepadChoice, index: usize, locale: &LocaleData) -> String {
    if index == 0 {
        locale.app_text("settings.any_gamepad")
    } else {
        choice.label.replace(
            "(Unavailable)",
            &format!("({})", locale.app_text("settings.unavailable")),
        )
    }
}

fn language_index(choices: &[LanguageChoice], current: &LanguagePreference) -> usize {
    match current {
        LanguagePreference::System => 0,
        LanguagePreference::Code(code) => choices
            .iter()
            .position(|choice| choice.code.as_deref() == Some(code.as_str()))
            .unwrap_or(0),
    }
}

fn language_preference_for_index(choices: &[LanguageChoice], index: usize) -> LanguagePreference {
    choices
        .get(index)
        .and_then(|choice| choice.code.clone())
        .map(LanguagePreference::Code)
        .unwrap_or(LanguagePreference::System)
}

fn audio_entries(snapshot: &SettingsSnapshot) -> Vec<Option<String>> {
    let mut entries: Vec<Option<String>> = vec![None];
    for name in &snapshot.audio_outputs {
        if !entries
            .iter()
            .any(|entry| entry.as_deref() == Some(name.as_str()))
        {
            entries.push(Some(name.clone()));
        }
    }
    if let Some(saved) = &snapshot.preferences.audio_output {
        if !entries
            .iter()
            .any(|entry| entry.as_deref() == Some(saved.as_str()))
        {
            entries.push(Some(saved.clone()));
        }
    }
    entries
}
