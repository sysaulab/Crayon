//! Cross-platform welcome window (winit + wgpu) for Windows and Linux.
//!
//! It mirrors the macOS AppKit welcome window: a shared `WelcomeSnapshot` is
//! drawn into a CPU canvas, and clicks emit `WelcomeAction`s for `App` to run.

use std::rc::Rc;
use std::sync::Arc;

use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::Window;

use crate::canvas::CrayonCanvas;
use crate::menu::UserEvent;
use crate::render::{
    build_bind_group, create_texture, page_viewport, quad_vertex_bytes, GpuContext, PaperPipeline,
};
use crate::text::{TextAttributes, TextEngine};
use crate::welcome::{WelcomeAction, WelcomeEntry, WelcomeSnapshot};
use crate::welcome_layout::{self, row_index_at, ColumnGeometry, Rect, WelcomeGeometry};

const QUAD_COUNT: u32 = 6;

const BG: [u8; 3] = [250, 246, 236];
const TEXT: [u8; 3] = [40, 40, 40];
const MUTED: [u8; 3] = [112, 106, 96];
const PRIMARY_FILL: [u8; 3] = [214, 92, 38];
const PRIMARY_HOVER: [u8; 3] = [230, 108, 52];
const PRIMARY_BORDER: [u8; 3] = [176, 70, 26];
const SECONDARY_FILL: [u8; 3] = [238, 232, 220];
const SECONDARY_HOVER: [u8; 3] = [247, 243, 234];
const SECONDARY_BORDER: [u8; 3] = [194, 186, 170];
const ROW_FILL: [u8; 3] = [244, 239, 228];
const ROW_HOVER: [u8; 3] = [255, 249, 226];
const DISABLED: [u8; 3] = [208, 204, 196];
const WHITE: [u8; 3] = [255, 255, 255];
const SCROLLBAR: [u8; 3] = [204, 198, 186];

#[derive(Clone)]
struct Button {
    label: String,
    action: Option<WelcomeAction>,
    primary: bool,
}

struct ColumnView {
    geometry: ColumnGeometry,
    entries: Vec<Button>,
    scroll: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Action(usize),
    Row { column: usize, index: usize },
}

pub struct WelcomeView {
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
    snapshot: WelcomeSnapshot,
    pointer: (f32, f32),
    scale: f32,
    buttons: Vec<Button>,
    left: Option<ColumnView>,
    right: Option<ColumnView>,
    geometry: Option<WelcomeGeometry>,
    hover: Option<Hit>,
}

impl WelcomeView {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Rc<GpuContext>,
        proxy: EventLoopProxy<UserEvent>,
        snapshot: &WelcomeSnapshot,
    ) -> Option<Self> {
        let window = event_loop
            .create_window(
                winit::window::WindowAttributes::default()
                    .with_title(snapshot.title.clone())
                    .with_inner_size(winit::dpi::LogicalSize::new(900.0, 680.0))
                    .with_min_inner_size(winit::dpi::LogicalSize::new(600.0, 480.0))
                    .with_resizable(true),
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
            label: Some("welcome uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform_buffer, 0, &[0u8; 32]);
        let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("welcome quad"),
            size: (QUAD_COUNT * 16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&quad_buffer, 0, &quad_vertex_bytes());
        let pipeline = gpu.pipeline(&device, format);

        let (w, h) = (config.width.max(1), config.height.max(1));
        let white = vec![255u8; (w * h * 4) as usize];
        let paper_texture = create_texture(&device, &queue, w, h, &white, "welcome paper");
        let ink_texture = create_texture(&device, &queue, w, h, &white, "welcome ink");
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
            scale: 1.0,
            buttons: Vec::new(),
            left: None,
            right: None,
            geometry: None,
            hover: None,
        };
        view.layout();
        view.redraw();
        view.window.request_redraw();
        Some(view)
    }

    pub fn window_id(&self) -> winit::window::WindowId {
        self.window.id()
    }

    pub fn show(&self) {
        self.window.focus_window();
        self.window.request_redraw();
    }

    pub fn refresh(&mut self, snapshot: &WelcomeSnapshot) {
        self.snapshot = snapshot.clone();
        self.window.set_title(&snapshot.title);
        self.layout();
        self.redraw();
        self.window.request_redraw();
    }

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
                let hover = self.hit_test(self.pointer.0, self.pointer.1);
                if hover != self.hover {
                    self.hover = hover;
                    self.redraw();
                    self.window.request_redraw();
                }
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(action) = self.action_at(self.pointer.0, self.pointer.1) {
                    let _ = self.proxy.send_event(UserEvent::Welcome(action));
                }
                false
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y * 48.0 * self.scale,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                let pointer = self.pointer;
                if let Some(left) = self.left.as_mut() {
                    if point_in(pointer, left.geometry.viewport) {
                        left.scroll = (left.scroll - dy).clamp(0.0, left.geometry.max_scroll);
                        self.redraw();
                        self.window.request_redraw();
                        return false;
                    }
                }
                if let Some(right) = self.right.as_mut() {
                    if point_in(pointer, right.geometry.viewport) {
                        right.scroll = (right.scroll - dy).clamp(0.0, right.geometry.max_scroll);
                        self.redraw();
                        self.window.request_redraw();
                    }
                }
                false
            }
            WindowEvent::Resized(size) => {
                self.resize(size.width, size.height);
                self.layout();
                self.redraw();
                self.window.request_redraw();
                false
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                let size = self.window.inner_size();
                if size.width != self.config.width || size.height != self.config.height {
                    self.resize(size.width, size.height);
                }
                self.layout();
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

    // ── layout and drawing ──────────────────────────────────────────────

    fn layout(&mut self) {
        self.scale = self.window.scale_factor() as f32;
        let geo = welcome_layout::layout(
            self.canvas.width as f32,
            self.canvas.height as f32,
            self.scale,
            self.snapshot.user_scripts.len(),
            self.snapshot.included.len(),
        );

        self.buttons = vec![
            Button {
                label: self.snapshot.new_crayon.clone(),
                action: Some(WelcomeAction::New(crate::editor::Language::Crayon)),
                primary: true,
            },
            Button {
                label: self.snapshot.new_lua.clone(),
                action: Some(WelcomeAction::New(crate::editor::Language::Lua)),
                primary: true,
            },
            Button {
                label: self.snapshot.open.clone(),
                action: Some(WelcomeAction::Open),
                primary: false,
            },
            Button {
                label: self.snapshot.settings.clone(),
                action: Some(WelcomeAction::Settings),
                primary: false,
            },
            Button {
                label: self.snapshot.open_folder.clone(),
                action: Some(WelcomeAction::OpenFolder),
                primary: false,
            },
        ];

        let left_scroll = self.left.as_ref().map_or(0.0, |view| view.scroll);
        let right_scroll = self.right.as_ref().map_or(0.0, |view| view.scroll);
        let left = ColumnView {
            entries: self
                .snapshot
                .user_scripts
                .iter()
                .map(entry_button)
                .collect(),
            scroll: left_scroll.clamp(0.0, geo.left.max_scroll),
            geometry: geo.left.clone(),
        };
        let right = ColumnView {
            entries: self.snapshot.included.iter().map(entry_button).collect(),
            scroll: right_scroll.clamp(0.0, geo.right.max_scroll),
            geometry: geo.right.clone(),
        };
        self.left = Some(left);
        self.right = Some(right);
        self.geometry = Some(geo);
        self.hover = self.hit_test(self.pointer.0, self.pointer.1);
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<Hit> {
        let geo = self.geometry.as_ref()?;
        for (index, action) in self.buttons.iter().enumerate() {
            if action.action.is_some() && point_in((x, y), geo.actions[index]) {
                return Some(Hit::Action(index));
            }
        }
        if let Some(left) = self.left.as_ref() {
            if let Some(index) = row_index_at(&left.geometry, x, y, left.scroll) {
                return Some(Hit::Row { column: 0, index });
            }
        }
        if let Some(right) = self.right.as_ref() {
            if let Some(index) = row_index_at(&right.geometry, x, y, right.scroll) {
                return Some(Hit::Row { column: 1, index });
            }
        }
        None
    }

    fn action_at(&self, x: f32, y: f32) -> Option<WelcomeAction> {
        match self.hit_test(x, y)? {
            Hit::Action(index) => self.buttons.get(index)?.action.clone(),
            Hit::Row { column, index } => {
                let view = if column == 0 {
                    self.left.as_ref()?
                } else {
                    self.right.as_ref()?
                };
                view.entries.get(index)?.action.clone()
            }
        }
    }

    fn redraw(&mut self) {
        let scale = self.scale;
        let w = self.canvas.width as i32;
        let h = self.canvas.height as i32;
        self.canvas.clear();
        self.canvas.fill_rect(0, 0, w, h, BG);
        let Some(geo) = self.geometry.clone() else {
            return;
        };

        let title_attrs = TextAttributes {
            size: 31.0 * scale,
            weight: 700.0,
            line_height: 1.1,
            ..TextAttributes::default()
        };
        let subtitle_attrs = TextAttributes {
            size: 15.0 * scale,
            line_height: 1.2,
            ..TextAttributes::default()
        };
        let button_attrs = TextAttributes {
            size: 15.0 * scale,
            weight: 600.0,
            line_height: 1.1,
            ..TextAttributes::default()
        };
        let row_attrs = TextAttributes {
            size: 14.0 * scale,
            line_height: 1.1,
            ..TextAttributes::default()
        };
        let small_attrs = TextAttributes {
            size: 12.0 * scale,
            line_height: 1.1,
            ..TextAttributes::default()
        };

        let margin = 30.0 * scale;
        let top = welcome_layout::TOP_MARGIN * scale;
        let clip = (0, 0, self.canvas.width as i32, self.canvas.height as i32);
        self.text.draw_clipped(
            &mut self.canvas,
            &self.snapshot.title,
            margin,
            top,
            &title_attrs,
            TEXT,
            clip,
        );
        self.text.draw_clipped(
            &mut self.canvas,
            &self.snapshot.subtitle,
            margin,
            top + 40.0 * scale,
            &subtitle_attrs,
            MUTED,
            clip,
        );

        for (index, button) in self.buttons.clone().iter().enumerate() {
            let hovered = matches!(self.hover, Some(Hit::Action(i)) if i == index);
            self.draw_button(geo.actions[index], button, hovered, &button_attrs);
        }

        if self.left.is_some() {
            let heading = self.snapshot.user_scripts_label.clone();
            let empty = self.snapshot.user_scripts_empty.clone();
            self.draw_column(0, &heading, &empty, &subtitle_attrs, &row_attrs);
        }
        if self.right.is_some() {
            let heading = self.snapshot.included_label.clone();
            self.draw_column(1, &heading, "", &subtitle_attrs, &row_attrs);
        }

        self.text.draw_clipped(
            &mut self.canvas,
            &self.snapshot.copy_hint,
            geo.copy_hint.0,
            geo.copy_hint.1,
            &small_attrs,
            MUTED,
            clip,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_column(
        &mut self,
        column: usize,
        heading: &str,
        empty: &str,
        heading_attrs: &TextAttributes,
        row_attrs: &TextAttributes,
    ) {
        let Some((heading_rect, viewport, rects, max_scroll, content_height, scroll, entries)) =
            (|| {
                let view = if column == 0 {
                    self.left.as_ref()?
                } else {
                    self.right.as_ref()?
                };
                Some((
                    view.geometry.heading,
                    view.geometry.viewport,
                    view.geometry.rows.clone(),
                    view.geometry.max_scroll,
                    view.geometry.content_height,
                    view.scroll,
                    view.entries.clone(),
                ))
            })()
        else {
            return;
        };

        let canvas_height = self.canvas.height as i32;
        self.text.draw_clipped(
            &mut self.canvas,
            heading,
            heading_rect.0,
            heading_rect.1,
            heading_attrs,
            TEXT,
            (
                heading_rect.0 as i32,
                0,
                (heading_rect.0 + heading_rect.2) as i32,
                canvas_height,
            ),
        );
        if entries.is_empty() {
            if !empty.is_empty() {
                self.text.draw_clipped(
                    &mut self.canvas,
                    empty,
                    viewport.0 + 4.0,
                    viewport.1 + 4.0,
                    row_attrs,
                    MUTED,
                    (
                        viewport.0 as i32,
                        viewport.1 as i32,
                        (viewport.0 + viewport.2) as i32,
                        (viewport.1 + viewport.3) as i32,
                    ),
                );
            }
            return;
        }

        let (vx, vy, vw, vh) = viewport;
        let bottom = vy + vh;
        for (index, button) in entries.iter().enumerate() {
            let Some(rect) = rects.get(index).copied() else {
                continue;
            };
            let y = rect.1 - scroll;
            let row_bottom = y + rect.3;
            if row_bottom < vy || y > bottom {
                continue;
            }
            let top = y.max(vy);
            let clipped_bottom = row_bottom.min(bottom);
            if clipped_bottom <= top {
                continue;
            }
            let hovered = matches!(
                self.hover,
                Some(Hit::Row { column: c, index: i }) if c == column && i == index
            );
            self.canvas.fill_rect(
                rect.0 as i32,
                top as i32,
                rect.2 as i32,
                (clipped_bottom - top) as i32,
                if hovered { ROW_HOVER } else { ROW_FILL },
            );
            let label_y = y + (rect.3 - 16.0 * self.scale) * 0.5;
            self.text.draw_clipped(
                &mut self.canvas,
                &button.label,
                rect.0 + 10.0 * self.scale,
                label_y,
                row_attrs,
                TEXT,
                (vx as i32, vy as i32, (vx + vw) as i32, bottom as i32),
            );
        }

        if max_scroll > 0.0 {
            let thumb_h = (vh * vh / content_height.max(1.0)).max(16.0);
            let travel = (vh - thumb_h).max(0.0);
            let frac = (scroll / max_scroll).clamp(0.0, 1.0);
            self.canvas.fill_rect(
                (vx + vw - 4.0) as i32,
                (vy + frac * travel) as i32,
                3,
                thumb_h as i32,
                SCROLLBAR,
            );
        }
    }

    fn draw_button(&mut self, rect: Rect, button: &Button, hovered: bool, attrs: &TextAttributes) {
        let (x, y, w, h) = rect;
        let enabled = button.action.is_some();
        let (fill, border, text) = if !enabled {
            (DISABLED, DISABLED, MUTED)
        } else if button.primary {
            (
                if hovered { PRIMARY_HOVER } else { PRIMARY_FILL },
                PRIMARY_BORDER,
                WHITE,
            )
        } else {
            (
                if hovered {
                    SECONDARY_HOVER
                } else {
                    SECONDARY_FILL
                },
                SECONDARY_BORDER,
                TEXT,
            )
        };
        self.canvas
            .fill_rect(x as i32, y as i32, w as i32, h as i32, border);
        self.canvas.fill_rect(
            x as i32 + 2,
            y as i32 + 2,
            (w as i32 - 4).max(1),
            (h as i32 - 4).max(1),
            fill,
        );
        let (tw, th) = self.text.measure(&button.label, attrs);
        self.text.draw(
            &mut self.canvas,
            &button.label,
            x + (w - tw) * 0.5,
            y + (h - th) * 0.5,
            attrs,
            text,
        );
    }

    // ── GPU plumbing ────────────────────────────────────────────────────

    fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(1);
        let h = h.max(1);
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.canvas = CrayonCanvas::new(w, h);
        let white = vec![255u8; (w * h * 4) as usize];
        self.paper_texture =
            create_texture(&self.device, &self.queue, w, h, &white, "welcome paper");
        self.ink_texture = create_texture(&self.device, &self.queue, w, h, &white, "welcome ink");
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
            Ok(texture) => texture,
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
                label: Some("welcome pass"),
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
}

fn entry_button(entry: &WelcomeEntry) -> Button {
    Button {
        label: entry.label.clone(),
        action: entry.action(),
        primary: false,
    }
}

fn point_in((x, y): (f32, f32), rect: Rect) -> bool {
    x >= rect.0 && x <= rect.0 + rect.2 && y >= rect.1 && y <= rect.1 + rect.3
}
