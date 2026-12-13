//! Searchable X11 named-color palette (Windows): a winit + wgpu window that
//! reuses the paper pipeline. Type to filter, click or arrow-key to select,
//! Enter/Insert to commit (sends `ColorNamePicked`), Escape/Cancel to close.

use std::rc::Rc;
use std::sync::Arc;

use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::Window;

use crate::canvas::CrayonCanvas;
use crate::colors::{filter_colors, ColorTable, NamedColor};
use crate::i18n::LocaleData;
use crate::menu::UserEvent;
use crate::render::{
    build_bind_group, create_texture, page_viewport, quad_vertex_bytes, GpuContext, PaperPipeline,
};
use crate::text::{TextAttributes, TextEngine};

const QUAD_COUNT: u32 = 6;

// Layout in logical pixels.
const MARGIN: f32 = 20.0;
const SEARCH_H: f32 = 32.0;
const SEARCH_GAP: f32 = 12.0;
const LIST_ROW_H: f32 = 26.0;
const BUTTON_W: f32 = 100.0;
const BUTTON_H: f32 = 30.0;
const SWATCH: f32 = 14.0;

const TEXT: [u8; 3] = [30, 30, 30];
const MUTED: [u8; 3] = [150, 150, 150];
const BORDER: [u8; 3] = [160, 160, 160];
const SELECT: [u8; 3] = [220, 230, 250];
const BUTTON: [u8; 3] = [235, 235, 235];
const ACCENT: [u8; 3] = [70, 110, 200];

pub struct ColorPaletteView {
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
    locale: Arc<LocaleData>,
    target_key: u64,
    colors: Vec<NamedColor>,
    filtered: Vec<usize>,
    query: String,
    selection: usize,
    scroll: f32,
    modifiers: ModifiersState,
    pointer: (f32, f32),
}

impl ColorPaletteView {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Rc<GpuContext>,
        proxy: EventLoopProxy<UserEvent>,
        locale: Arc<LocaleData>,
        target_key: u64,
    ) -> Option<Self> {
        let window = event_loop
            .create_window(
                winit::window::WindowAttributes::default()
                    .with_title(locale.app_text("picker.color_by_name"))
                    .with_inner_size(winit::dpi::LogicalSize::new(480.0, 560.0)),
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
            label: Some("palette uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform_buffer, 0, &[0u8; 32]);

        let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("palette quad"),
            size: (QUAD_COUNT * 16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&quad_buffer, 0, &quad_vertex_bytes());

        let pipeline = gpu.pipeline(&device, format);

        let (w, h) = (config.width.max(1), config.height.max(1));
        let white = vec![255u8; (w * h * 4) as usize];
        let paper_texture = create_texture(&device, &queue, w, h, &white, "palette paper");
        let ink_texture = create_texture(&device, &queue, w, h, &white, "palette ink");
        let bind_group = build_bind_group(
            &device,
            &pipeline.bind_group_layout,
            &paper_texture,
            &ink_texture,
            &sampler,
            &uniform_buffer,
        );

        let colors = ColorTable::load()
            .map(|table| table.unique_named_colors())
            .unwrap_or_default();
        let filtered = filter_colors(&colors, "");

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
            locale,
            target_key,
            colors,
            filtered,
            query: String::new(),
            selection: 0,
            scroll: 0.0,
            modifiers: ModifiersState::empty(),
            pointer: (0.0, 0.0),
        };
        view.redraw();
        view.window.request_redraw();
        view.window.focus_window();
        Some(view)
    }

    pub fn window_id(&self) -> winit::window::WindowId {
        self.window.id()
    }

    // ── interaction ──────────────────────────────────────────────────────

    fn apply_filter(&mut self) {
        self.filtered = filter_colors(&self.colors, &self.query);
        self.selection = 0;
        self.scroll = 0.0;
        self.redraw();
        self.window.request_redraw();
    }

    fn commit(&mut self) -> bool {
        if let Some(&index) = self.filtered.get(self.selection) {
            if let Some(color) = self.colors.get(index) {
                let _ = self.proxy.send_event(UserEvent::ColorNamePicked {
                    window_key: self.target_key,
                    name: color.name.clone(),
                });
                return true;
            }
        }
        false
    }

    fn move_selection(&mut self, delta: i32) {
        let len = self.filtered.len() as i32;
        if len == 0 {
            return;
        }
        self.selection = (self.selection as i32 + delta).rem_euclid(len) as usize;
        self.ensure_selection_visible();
        self.redraw();
        self.window.request_redraw();
    }

    fn move_selection_by_page(&mut self, direction: i32) {
        let page = (self.list_height() / LIST_ROW_H).max(1.0) as i32;
        self.move_selection(direction * page);
    }

    fn ensure_selection_visible(&mut self) {
        let top = self.selection as f32 * LIST_ROW_H;
        let bottom = top + LIST_ROW_H;
        if top < self.scroll {
            self.scroll = top;
        } else if bottom > self.scroll + self.list_height() {
            self.scroll = bottom - self.list_height();
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }

    // ── layout ───────────────────────────────────────────────────────────

    fn search_rect(&self) -> (f32, f32, f32, f32) {
        let w = self.canvas.width as f32;
        (MARGIN, MARGIN, w - 2.0 * MARGIN, SEARCH_H)
    }

    fn list_top(&self) -> f32 {
        MARGIN + SEARCH_H + SEARCH_GAP
    }

    fn list_bottom(&self) -> f32 {
        self.canvas.height as f32 - MARGIN - BUTTON_H - 12.0
    }

    fn list_height(&self) -> f32 {
        (self.list_bottom() - self.list_top()).max(0.0)
    }

    fn max_scroll(&self) -> f32 {
        (self.filtered.len() as f32 * LIST_ROW_H - self.list_height()).max(0.0)
    }

    fn cancel_rect(&self) -> (f32, f32, f32, f32) {
        let h = self.canvas.height as f32;
        (MARGIN, h - MARGIN - BUTTON_H, BUTTON_W, BUTTON_H)
    }

    fn insert_rect(&self) -> (f32, f32, f32, f32) {
        let w = self.canvas.width as f32;
        let h = self.canvas.height as f32;
        (
            w - MARGIN - BUTTON_W,
            h - MARGIN - BUTTON_H,
            BUTTON_W,
            BUTTON_H,
        )
    }

    fn in_rect(x: f32, y: f32, rect: (f32, f32, f32, f32)) -> bool {
        x >= rect.0 && x <= rect.0 + rect.2 && y >= rect.1 && y <= rect.1 + rect.3
    }

    fn in_list(&self, y: f32) -> bool {
        y >= self.list_top() && y <= self.list_bottom()
    }

    // ── drawing ─────────────────────────────────────────────────────────

    fn redraw(&mut self) {
        self.canvas.clear();
        let attrs = TextAttributes::default();
        let width = self.canvas.width as f32;

        // Search box.
        let (sx, sy, sw, sh) = self.search_rect();
        self.canvas
            .fill_rect(sx as i32, sy as i32, sw as i32, sh as i32, BORDER);
        self.canvas.fill_rect(
            (sx + 1.0) as i32,
            (sy + 1.0) as i32,
            (sw - 2.0) as i32,
            (sh - 2.0) as i32,
            [255, 255, 255],
        );
        if self.query.is_empty() {
            self.text.draw(
                &mut self.canvas,
                &self.locale.app_text("picker.search"),
                sx + 8.0,
                sy + 6.0,
                &attrs,
                MUTED,
            );
        } else {
            self.text.draw(
                &mut self.canvas,
                &self.query,
                sx + 8.0,
                sy + 6.0,
                &attrs,
                TEXT,
            );
            let caret_x = sx + 8.0 + self.text.advance(&self.query, &attrs);
            self.canvas.fill_rect(
                caret_x as i32,
                (sy + 6.0) as i32,
                1,
                (sh - 12.0) as i32,
                TEXT,
            );
        }

        // List rows.
        let list_top = self.list_top();
        let list_bottom = self.list_bottom();
        for (row, &index) in self.filtered.iter().enumerate() {
            let y = list_top + row as f32 * LIST_ROW_H - self.scroll;
            if y + LIST_ROW_H < list_top {
                continue;
            }
            if y > list_bottom {
                break;
            }
            let color = &self.colors[index];
            if row == self.selection {
                self.canvas.fill_rect(
                    MARGIN as i32,
                    y as i32,
                    (width - 2.0 * MARGIN) as i32,
                    LIST_ROW_H as i32,
                    SELECT,
                );
            }
            let swatch_y = y + (LIST_ROW_H - SWATCH) / 2.0;
            let swatch_x = MARGIN + 6.0;
            self.canvas.fill_rect(
                swatch_x as i32,
                swatch_y as i32,
                SWATCH as i32,
                SWATCH as i32,
                BORDER,
            );
            self.canvas.fill_rect(
                (swatch_x + 1.0) as i32,
                (swatch_y + 1.0) as i32,
                (SWATCH - 2.0) as i32,
                (SWATCH - 2.0) as i32,
                color.rgb,
            );
            self.text.draw(
                &mut self.canvas,
                &color.label(),
                MARGIN + 28.0,
                y + 2.0,
                &attrs,
                TEXT,
            );
        }

        // Buttons.
        self.draw_button(
            &self.cancel_rect(),
            &self.locale.app_text("picker.cancel"),
            false,
        );
        self.draw_button(
            &self.insert_rect(),
            &self.locale.app_text("picker.insert"),
            true,
        );
    }

    fn draw_button(&mut self, rect: &(f32, f32, f32, f32), label: &str, primary: bool) {
        let (rx, ry, rw, rh) = *rect;
        let fill = if primary { ACCENT } else { BUTTON };
        self.canvas
            .fill_rect(rx as i32, ry as i32, rw as i32, rh as i32, fill);
        let attrs = TextAttributes::default();
        let text_width = self.text.advance(label, &attrs);
        let tx = rx + (rw - text_width) / 2.0;
        let ty = ry + (rh - self.text.line_step(&attrs)) / 2.0;
        let color = if primary { [255, 255, 255] } else { TEXT };
        self.text
            .draw(&mut self.canvas, label, tx, ty, &attrs, color);
    }

    // ── GPU plumbing (same shape as the viewer/settings) ─────────────────

    fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(1);
        let h = h.max(1);
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.canvas = CrayonCanvas::new(w, h);
        let white = vec![255u8; (w * h * 4) as usize];
        self.paper_texture =
            create_texture(&self.device, &self.queue, w, h, &white, "palette paper");
        self.ink_texture = create_texture(&self.device, &self.queue, w, h, &white, "palette ink");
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
                label: Some("palette pass"),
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

    /// Handle a window event; returns `true` when the palette should close
    /// (and be dropped by `App`).
    pub fn on_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CloseRequested => true,
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                false
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (position.x as f32, position.y as f32);
                false
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y * 40.0,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                self.scroll = (self.scroll - dy).clamp(0.0, self.max_scroll());
                self.redraw();
                self.window.request_redraw();
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                if Self::in_rect(x, y, self.insert_rect()) {
                    return self.commit();
                }
                if Self::in_rect(x, y, self.cancel_rect()) {
                    return true;
                }
                if self.in_list(y) {
                    let row = ((y - self.list_top() + self.scroll) / LIST_ROW_H) as usize;
                    if row < self.filtered.len() {
                        self.selection = row;
                        self.redraw();
                        self.window.request_redraw();
                    }
                }
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => false,
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        text,
                        ..
                    },
                ..
            } => {
                let primary = self.modifiers.super_key()
                    || (self.modifiers.control_key() && !self.modifiers.alt_key());
                match logical_key {
                    Key::Named(NamedKey::Escape) => return true,
                    Key::Named(NamedKey::Enter) => return self.commit(),
                    Key::Named(NamedKey::Backspace) => {
                        if !primary {
                            self.query.pop();
                            self.apply_filter();
                        }
                    }
                    Key::Named(NamedKey::ArrowUp) => self.move_selection(-1),
                    Key::Named(NamedKey::ArrowDown) => self.move_selection(1),
                    Key::Named(NamedKey::PageUp) => self.move_selection_by_page(-1),
                    Key::Named(NamedKey::PageDown) => self.move_selection_by_page(1),
                    Key::Named(NamedKey::Home) => {
                        if !self.filtered.is_empty() {
                            self.selection = 0;
                            self.ensure_selection_visible();
                            self.redraw();
                            self.window.request_redraw();
                        }
                    }
                    Key::Named(NamedKey::End) => {
                        if !self.filtered.is_empty() {
                            self.selection = self.filtered.len() - 1;
                            self.ensure_selection_visible();
                            self.redraw();
                            self.window.request_redraw();
                        }
                    }
                    Key::Character(_) if !primary => {
                        if let Some(text) = text {
                            self.query.push_str(text.as_str());
                            self.apply_filter();
                        }
                    }
                    _ => {}
                }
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
