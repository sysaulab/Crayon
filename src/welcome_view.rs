//! Cross-platform welcome window (winit + wgpu).
//!
//! A kids-friendly list of projects drawn on the real paper background, with a
//! details pane and Play/Edit/Share/Delete actions. The shared snapshot lives
//! in `welcome`; clicks emit `WelcomeAction`s for `App` to perform.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::Window;

use crate::canvas::CrayonCanvas;
use crate::menu::UserEvent;
use crate::paper::{generate_paper, PaperStyle};
use crate::render::{
    build_bind_group, create_texture, page_viewport, quad_vertex_bytes, GpuContext, PaperPipeline,
};
use crate::text::{TextAttributes, TextEngine};
use crate::welcome::{WelcomeAction, WelcomeEntry, WelcomeRow, WelcomeSnapshot};
use crate::welcome_layout::{self, Rect};

const QUAD_COUNT: u32 = 6;

const TEXT: [u8; 3] = [44, 40, 35];
const MUTED: [u8; 3] = [116, 108, 96];
const ACCENT: [u8; 3] = [214, 92, 38];
const ACCENT_DARK: [u8; 3] = [176, 70, 26];
const CARD: [u8; 3] = [252, 249, 242];
const CARD_SELECTED: [u8; 3] = [255, 243, 214];
const BUTTON_BG: [u8; 3] = [246, 241, 230];
const BUTTON_BORDER: [u8; 3] = [202, 194, 178];
const DISABLED: [u8; 3] = [205, 200, 190];
const SCROLLBAR: [u8; 3] = [190, 183, 170];

pub struct WelcomeView {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    sampler: wgpu::Sampler,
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
    rows: Vec<WelcomeRow>,
    selected: Option<(String, usize)>,
    scroll: f32,
    geometry: Option<welcome_layout::WelcomeGeometry>,
    pointer: (f32, f32),
    scale: f32,
    paper: PaperStyle,
    last_click: Option<(Instant, String, usize)>,
    hand: bool,
}

impl WelcomeView {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Rc<GpuContext>,
        proxy: EventLoopProxy<UserEvent>,
        snapshot: &WelcomeSnapshot,
        paper: PaperStyle,
    ) -> Option<Self> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title(&snapshot.title)
                        .with_inner_size(winit::dpi::LogicalSize::new(900.0, 680.0))
                        .with_min_inner_size(winit::dpi::LogicalSize::new(620.0, 480.0)),
                )
                .ok()?,
        );
        let surface = gpu.instance.create_surface(window.clone()).ok()?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&gpu.device, &config);
        let device = gpu.device.clone();
        let queue = gpu.queue.clone();
        let sampler = crate::render::create_linear_sampler(&device);
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("welcome uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform_buffer, 0, &[0u8; 32]);
        let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("welcome quad"),
            size: 96,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&quad_buffer, 0, &quad_vertex_bytes());
        let pipeline = gpu.pipeline(&device, format);
        let paper_data = generate_paper(paper, config.width, config.height);
        let paper_texture = create_texture(
            &device,
            &queue,
            config.width,
            config.height,
            &paper_data,
            "welcome paper",
        );
        let ink_data = vec![255u8; (config.width * config.height * 4) as usize];
        let ink_texture = create_texture(
            &device,
            &queue,
            config.width,
            config.height,
            &ink_data,
            "welcome ink",
        );
        let bind_group = build_bind_group(
            &device,
            &pipeline.bind_group_layout,
            &paper_texture,
            &ink_texture,
            &gpu.sampler,
            &uniform_buffer,
        );
        let scale = window.scale_factor() as f32;
        let canvas = CrayonCanvas::new(config.width, config.height);
        let rows = snapshot.rows();
        let selected = first_entry(&rows);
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
            canvas,
            text: TextEngine::with_color_emoji(),
            proxy,
            snapshot: snapshot.clone(),
            rows,
            selected,
            scroll: 0.0,
            geometry: None,
            pointer: (0.0, 0.0),
            scale,
            paper,
            last_click: None,
            hand: false,
        };
        view.relayout();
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
        self.rows = snapshot.rows();
        if self
            .selected
            .as_ref()
            .is_none_or(|(group, index)| snapshot.entry(group, *index).is_none())
        {
            self.selected = first_entry(&self.rows);
        }
        self.window.set_title(&snapshot.title);
        self.relayout();
        self.redraw();
        self.window.request_redraw();
    }

    pub fn set_paper_style(&mut self, paper: PaperStyle) {
        if self.paper == paper {
            return;
        }
        self.paper = paper;
        self.rebuild_paper();
        self.redraw();
        self.window.request_redraw();
    }

    pub fn on_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CloseRequested => return true,
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    self.resize(size.width, size.height);
                    self.window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.scale = self.window.scale_factor() as f32;
                let size = self.window.inner_size();
                if size.width > 0 && size.height > 0 {
                    self.resize(size.width, size.height);
                    self.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (position.x as f32, position.y as f32);
                let hand = self.is_hot(self.pointer.0, self.pointer.1);
                if hand != self.hand {
                    self.hand = hand;
                    self.update_cursor();
                }
                self.window.request_redraw();
            }
            WindowEvent::Focused(true) => {
                let _ = self.proxy.send_event(UserEvent::WelcomeRefresh);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.click(self.pointer.0, self.pointer.1);
                self.redraw();
                self.window.request_redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 60.0 * self.scale,
                    MouseScrollDelta::PixelDelta(pos) => -pos.y as f32,
                };
                if let Some(geometry) = &self.geometry {
                    let max = geometry.max_scroll;
                    self.scroll = (self.scroll + dy).clamp(0.0, max);
                    self.redraw();
                    self.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match &event.logical_key {
                    Key::Named(NamedKey::Escape) => return true,
                    Key::Named(NamedKey::ArrowDown) => {
                        self.move_selection(1);
                        self.redraw();
                        self.window.request_redraw();
                    }
                    Key::Named(NamedKey::ArrowUp) => {
                        self.move_selection(-1);
                        self.redraw();
                        self.window.request_redraw();
                    }
                    Key::Named(NamedKey::Enter) => {
                        if let Some(entry) = self.selected_entry() {
                            let _ = self
                                .proxy
                                .send_event(UserEvent::Welcome(entry.open_action()));
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => self.render(),
            _ => {}
        }
        false
    }

    fn selected_entry(&self) -> Option<&WelcomeEntry> {
        let (group, index) = self.selected.as_ref()?;
        self.snapshot.entry(group, *index)
    }

    fn move_selection(&mut self, delta: i32) {
        let entries: Vec<(String, usize)> = self
            .rows
            .iter()
            .filter_map(|row| match row {
                WelcomeRow::Entry { label, index, .. } => Some((label.clone(), *index)),
                WelcomeRow::Heading(_) => None,
            })
            .collect();
        if entries.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|selected| entries.iter().position(|entry| entry == selected))
            .unwrap_or(0) as i32;
        let next = (current + delta).clamp(0, entries.len() as i32 - 1) as usize;
        self.selected = Some(entries[next].clone());
        self.scroll_selected_into_view();
    }

    fn scroll_selected_into_view(&mut self) {
        let (Some(geometry), Some(selected)) = (&self.geometry, &self.selected) else {
            return;
        };
        let Some(row) = geometry
            .rows
            .iter()
            .find(|row| !row.heading && &row.group == &selected.0 && row.index == selected.1)
        else {
            return;
        };
        let top = row.rect.1 - geometry.list_viewport.1;
        let bottom = top + (row.rect.3 - row.rect.1);
        let view_h = geometry.list_viewport.3 - geometry.list_viewport.1;
        if top < self.scroll {
            self.scroll = top;
        } else if bottom > self.scroll + view_h {
            self.scroll = bottom - view_h;
        }
        self.scroll = self.scroll.clamp(0.0, geometry.max_scroll);
    }

    fn click(&mut self, x: f32, y: f32) {
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        for (index, rect) in geometry.actions.iter().enumerate() {
            if point_in(*rect, x, y) {
                let action = match index {
                    0 => WelcomeAction::NewProject,
                    1 => WelcomeAction::Open,
                    2 => WelcomeAction::Settings,
                    _ => WelcomeAction::OpenFolder,
                };
                let _ = self.proxy.send_event(UserEvent::Welcome(action));
                return;
            }
        }
        if let Some(action) = self.details_action_at(x, y) {
            let _ = self.proxy.send_event(UserEvent::Welcome(action));
            return;
        }
        let hit = welcome_layout::row_at(&geometry, x, y, self.scroll)
            .map(|row| (row.heading, row.group.clone(), row.index, row.rect));
        let Some((heading, group, index, _)) = hit else {
            return;
        };
        if heading {
            return;
        }
        let now = Instant::now();
        let double = self
            .last_click
            .as_ref()
            .is_some_and(|(at, g, i)| at.elapsed().as_millis() < 400 && g == &group && *i == index);
        self.selected = Some((group.clone(), index));
        self.last_click = Some((now, group, index));
        if double {
            if let Some(entry) = self
                .snapshot
                .entry(&self.selected.as_ref().unwrap().0, index)
            {
                let action = entry.open_action();
                let _ = self.proxy.send_event(UserEvent::Welcome(action));
            }
            self.last_click = None;
        }
        self.scroll_selected_into_view();
    }

    fn details_action_at(&self, x: f32, y: f32) -> Option<WelcomeAction> {
        let geometry = self.geometry.as_ref()?;
        let entry = self.selected_entry()?;
        details_action(geometry, entry, x, y)
    }

    fn relayout(&mut self) {
        let rows = self.snapshot.rows();
        let mut geometry = welcome_layout::layout(
            self.canvas.width as f32,
            self.canvas.height as f32,
            self.scale,
            &rows,
        );
        // Place the header actions immediately right of the measured title.
        let mut title_attrs = TextAttributes::default();
        title_attrs.size = 34.0 * self.scale;
        title_attrs.weight = 700.0;
        let title_w = self.text.measure(&self.snapshot.title, &title_attrs).0;
        let pad = 16.0 * self.scale;
        let gap = 8.0 * self.scale;
        let mut small = TextAttributes::default();
        small.size = 14.5 * self.scale;
        let top_labels = [
            self.snapshot.new_project.clone(),
            self.snapshot.open.clone(),
            self.snapshot.settings.clone(),
            self.snapshot.open_folder.clone(),
        ];
        let widths: Vec<f32> = top_labels
            .iter()
            .map(|label| {
                (self.text.measure(label, &small).0 + 22.0 * self.scale).max(64.0 * self.scale)
            })
            .collect();
        let start = pad + title_w + 24.0 * self.scale;
        let available = (self.canvas.width as f32 - pad - start).max(1.0);
        let total: f32 = widths.iter().sum::<f32>() + gap * 3.0;
        let shrink = if total > available {
            available / total
        } else {
            1.0
        };
        let mut x = start;
        for (i, w) in widths.iter().enumerate() {
            let w = (w * shrink).max(1.0);
            geometry.actions[i] = (x, geometry.actions[i].1, x + w, geometry.actions[i].3);
            x += w + gap * shrink;
        }
        self.scroll = self.scroll.clamp(0.0, geometry.max_scroll);
        self.geometry = Some(geometry);
        self.rows = rows;
        self.hand = self.is_hot(self.pointer.0, self.pointer.1);
        self.update_cursor();
    }

    fn redraw(&mut self) {
        let Some(geometry) = self.geometry.clone() else {
            return;
        };
        let width = self.canvas.width as f32;
        self.canvas.clear();

        let pad = 16.0 * self.scale;
        let mut title = TextAttributes::default();
        title.size = 34.0 * self.scale;
        title.weight = 700.0;
        let mut action = TextAttributes::default();
        action.size = 14.5 * self.scale;
        action.weight = 600.0;
        let mut heading = TextAttributes::default();
        heading.size = 14.0 * self.scale;
        heading.weight = 700.0;
        let mut row_label = TextAttributes::default();
        row_label.size = 20.0 * self.scale;
        let mut row_label_bold = row_label.clone();
        row_label_bold.weight = 700.0;
        let mut row_summary = TextAttributes::default();
        row_summary.size = 14.0 * self.scale;
        let mut detail_title = TextAttributes::default();
        detail_title.size = 30.0 * self.scale;
        detail_title.weight = 700.0;
        let mut detail = TextAttributes::default();
        detail.size = 17.0 * self.scale;
        let mut meta = TextAttributes::default();
        meta.size = 15.0 * self.scale;
        let mut badge = TextAttributes::default();
        badge.size = 14.0 * self.scale;

        self.text.draw(
            &mut self.canvas,
            &self.snapshot.title,
            pad,
            15.0 * self.scale,
            &title,
            TEXT,
        );

        let actions = [
            (self.snapshot.new_project.clone(), true),
            (self.snapshot.open.clone(), false),
            (self.snapshot.settings.clone(), false),
            (self.snapshot.open_folder.clone(), false),
        ];
        for (index, (label, primary)) in actions.iter().enumerate() {
            self.draw_button(geometry.actions[index], label, *primary, true, &action);
        }

        self.text.draw(
            &mut self.canvas,
            &self.snapshot.list_label,
            geometry.list_heading.0,
            geometry.list_heading.1 + 2.0,
            &heading,
            MUTED,
        );

        if self.snapshot.user_projects.is_empty()
            && self.snapshot.bundled_projects.is_empty()
            && self.snapshot.learn.is_empty()
        {
            self.text.draw(
                &mut self.canvas,
                &self.snapshot.empty,
                pad,
                geometry.list_viewport.1 + 8.0,
                &row_summary,
                MUTED,
            );
        }
        let clip = (
            geometry.list_viewport.0 as i32,
            geometry.list_viewport.1 as i32,
            geometry.list_viewport.2 as i32,
            geometry.list_viewport.3 as i32,
        );
        for row in &geometry.rows {
            let top = row.rect.1 - self.scroll;
            let bottom = row.rect.3 - self.scroll;
            if bottom < geometry.list_viewport.1 || top > geometry.list_viewport.3 {
                continue;
            }
            if row.heading {
                self.text.draw_clipped(
                    &mut self.canvas,
                    &row.group,
                    row.rect.0,
                    top + 6.0 * self.scale,
                    &heading,
                    MUTED,
                    clip,
                );
                continue;
            }
            let selected = self
                .selected
                .as_ref()
                .is_some_and(|(group, index)| group == &row.group && *index == row.index);
            let rect = row.rect;
            // Clip the row surface to the list viewport: a partly scrolled row
            // must not paint its background over the headings or the header.
            let fill_top = top.max(geometry.list_viewport.1);
            let fill_bottom = (top + (rect.3 - rect.1)).min(geometry.list_viewport.3);
            if fill_bottom > fill_top {
                self.canvas.fill_rect(
                    rect.0 as i32,
                    fill_top as i32,
                    (rect.2 - rect.0) as i32,
                    (fill_bottom - fill_top) as i32,
                    if selected { CARD_SELECTED } else { CARD },
                );
                if selected {
                    self.canvas.fill_rect(
                        rect.0 as i32,
                        fill_top as i32,
                        4,
                        (fill_bottom - fill_top) as i32,
                        ACCENT,
                    );
                }
            }
            let Some(entry) = self.snapshot.entry(&row.group, row.index) else {
                continue;
            };
            let summary = entry.summary();
            let name_y = if summary.is_empty() {
                top + 18.0 * self.scale
            } else {
                top + 9.0 * self.scale
            };
            self.text.draw_clipped(
                &mut self.canvas,
                &entry.label,
                rect.0 + pad,
                name_y,
                if selected {
                    &row_label_bold
                } else {
                    &row_label
                },
                TEXT,
                clip,
            );
            if !summary.is_empty() {
                self.text.draw_clipped(
                    &mut self.canvas,
                    &summary,
                    rect.0 + pad,
                    top + 36.0 * self.scale,
                    &row_summary,
                    MUTED,
                    clip,
                );
            }
            if let Some(stem) = &entry.stem {
                let glyph = if entry.kind == crate::welcome::WelcomeEntryKind::Tutorial {
                    "📘"
                } else {
                    "📦"
                };
                self.text.draw_clipped(
                    &mut self.canvas,
                    glyph,
                    rect.2 - 34.0 * self.scale,
                    top + 10.0 * self.scale,
                    &row_label,
                    TEXT,
                    clip,
                );
                let _ = stem;
            } else if entry.kind == crate::welcome::WelcomeEntryKind::Manual {
                self.text.draw_clipped(
                    &mut self.canvas,
                    "❓",
                    rect.2 - 34.0 * self.scale,
                    top + 10.0 * self.scale,
                    &row_label,
                    TEXT,
                    clip,
                );
            }
        }
        if geometry.max_scroll > 0.0 {
            let view_h = geometry.list_viewport.3 - geometry.list_viewport.1;
            let thumb_h = (view_h * view_h / geometry.content_height).max(24.0 * self.scale);
            let thumb_top =
                geometry.list_viewport.1 + (view_h - thumb_h) * (self.scroll / geometry.max_scroll);
            self.canvas.fill_rect(
                (geometry.list_viewport.2 - 6.0) as i32,
                geometry.list_viewport.1 as i32,
                4,
                view_h as i32,
                [235, 231, 222],
            );
            self.canvas.fill_rect(
                (geometry.list_viewport.2 - 6.0) as i32,
                thumb_top as i32,
                4,
                thumb_h as i32,
                SCROLLBAR,
            );
        }

        // Details pane: no frame, generous type.
        let details_x = geometry.details.0;
        self.canvas.fill_rect(
            (details_x - 1.0) as i32,
            geometry.details.1 as i32,
            1,
            (geometry.details.3 - geometry.details.1) as i32,
            BUTTON_BORDER,
        );
        let body_x = details_x + 28.0 * self.scale;
        self.text.draw(
            &mut self.canvas,
            &self.snapshot.details_label,
            body_x,
            geometry.details_heading.1 + 6.0 * self.scale,
            &heading,
            MUTED,
        );
        if let Some(entry) = self.selected_entry().cloned() {
            self.draw_details(
                &entry,
                &geometry,
                body_x,
                &detail_title,
                &detail,
                &meta,
                &badge,
            );
        } else {
            self.text.draw(
                &mut self.canvas,
                &self.snapshot.details_hint,
                body_x,
                geometry.details_heading.1 + 40.0 * self.scale,
                &detail,
                MUTED,
            );
        }

        let labels = [
            self.snapshot.play.clone(),
            self.snapshot.edit.clone(),
            self.snapshot.share.clone(),
            self.snapshot.delete.clone(),
        ];
        let enabled = [
            true,
            true,
            self.selected_entry().is_some_and(WelcomeEntry::can_share),
            self.selected_entry().is_some_and(WelcomeEntry::can_delete),
        ];
        let mut action_attrs = TextAttributes::default();
        action_attrs.size = 18.0 * self.scale;
        action_attrs.weight = 600.0;
        for (index, rect) in geometry.details_actions.iter().enumerate() {
            if index > 0 {
                self.canvas.fill_rect(
                    rect.0 as i32,
                    rect.1 as i32,
                    1,
                    (rect.3 - rect.1) as i32,
                    BUTTON_BORDER,
                );
            }
            self.draw_button(
                *rect,
                &labels[index],
                index == 0,
                enabled[index],
                &action_attrs,
            );
        }

        let _ = width;
        self.upload();
    }

    fn draw_details(
        &mut self,
        entry: &WelcomeEntry,
        geometry: &welcome_layout::WelcomeGeometry,
        x: f32,
        detail_title: &TextAttributes,
        detail: &TextAttributes,
        meta: &TextAttributes,
        badge: &TextAttributes,
    ) {
        let mut y = geometry.details_heading.1 + 34.0 * self.scale;
        let max_w = geometry.details.2 - x - 28.0 * self.scale;
        self.text
            .draw(&mut self.canvas, &entry.label, x, y, detail_title, TEXT);
        y += self.text.line_step(detail_title) + 4.0 * self.scale;
        if entry.read_only {
            self.text.draw(
                &mut self.canvas,
                &self.snapshot.read_only,
                x,
                y,
                badge,
                ACCENT,
            );
            y += self.text.line_step(badge) + 8.0 * self.scale;
        }

        if !entry.description.is_empty() {
            y = self.draw_wrapped(&entry.description, x, y, max_w, detail, TEXT);
            y += 12.0 * self.scale;
        }
        let mut lines = Vec::new();
        if !entry.version.is_empty() {
            lines.push(format!("v{}", entry.version));
        }
        if !entry.authors.is_empty() {
            lines.push(entry.authors.join(", "));
        }
        if !entry.entry.is_empty() {
            lines.push(format!("{}: {}", self.snapshot.entry_label, entry.entry));
        }
        if !entry.tags.is_empty() {
            lines.push(entry.tags.join(" · "));
        }
        for line in lines {
            y = self.draw_wrapped(&line, x, y, max_w, meta, MUTED);
            y += 4.0 * self.scale;
        }
    }

    fn draw_wrapped(
        &mut self,
        text: &str,
        x: f32,
        mut y: f32,
        max_w: f32,
        attrs: &TextAttributes,
        color: [u8; 3],
    ) -> f32 {
        let mut line = String::new();
        for word in text.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if self.text.measure(&candidate, attrs).0 > max_w && !line.is_empty() {
                self.text.draw(&mut self.canvas, &line, x, y, attrs, color);
                y += self.text.line_step(attrs);
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        if !line.is_empty() {
            self.text.draw(&mut self.canvas, &line, x, y, attrs, color);
            y += self.text.line_step(attrs);
        }
        y
    }

    fn draw_button(
        &mut self,
        rect: Rect,
        label: &str,
        primary: bool,
        enabled: bool,
        attrs: &TextAttributes,
    ) {
        let x0 = rect.0.max(0.0) as i32;
        let y0 = rect.1.max(0.0) as i32;
        let x1 = rect.2.min(self.canvas.width as f32) as i32;
        let y1 = rect.3.min(self.canvas.height as f32) as i32;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let fill = if !enabled {
            [240, 237, 230]
        } else if primary {
            ACCENT
        } else {
            BUTTON_BG
        };
        self.canvas.fill_rect(x0, y0, x1 - x0, y1 - y0, fill);
        let border = if primary { ACCENT_DARK } else { BUTTON_BORDER };
        if !primary {
            self.canvas.fill_rect(x0, y1 - 1, x1 - x0, 1, border);
        }
        let (w, h) = self.text.measure(label, attrs);
        let h = h.max(self.text.line_step(attrs));
        self.text.draw_clipped(
            &mut self.canvas,
            label,
            rect.0 + (rect.2 - rect.0 - w) * 0.5,
            rect.1 + (rect.3 - rect.1 - h) * 0.5,
            attrs,
            if !enabled {
                DISABLED
            } else if primary {
                [255, 255, 255]
            } else {
                TEXT
            },
            (x0, y0, x1, y1),
        );
    }

    fn is_hot(&self, x: f32, y: f32) -> bool {
        let Some(geometry) = self.geometry.as_ref() else {
            return false;
        };
        let inside = |rect: Rect| x >= rect.0 && x <= rect.2 && y >= rect.1 && y <= rect.3;
        if geometry.actions.iter().any(|rect| inside(*rect)) {
            return true;
        }
        if welcome_layout::row_at(geometry, x, y, self.scroll).is_some_and(|row| !row.heading) {
            return true;
        }
        let enabled = [
            self.selected_entry().is_some(),
            self.selected_entry().is_some(),
            self.selected_entry().is_some_and(WelcomeEntry::can_share),
            self.selected_entry().is_some_and(WelcomeEntry::can_delete),
        ];
        geometry
            .details_actions
            .iter()
            .enumerate()
            .any(|(index, rect)| enabled[index] && inside(*rect))
    }

    fn update_cursor(&self) {
        self.window.set_cursor(if self.hand {
            winit::window::CursorIcon::Pointer
        } else {
            winit::window::CursorIcon::Default
        });
    }

    fn rebuild_paper(&mut self) {
        let data = generate_paper(self.paper, self.config.width, self.config.height);
        self.paper_texture = create_texture(
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            &data,
            "welcome paper",
        );
        self.bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.ink_texture,
            &self.sampler,
            &self.uniform_buffer,
        );
    }

    fn resize(&mut self, w: u32, h: u32) {
        self.config.width = w.max(1);
        self.config.height = h.max(1);
        self.surface.configure(&self.device, &self.config);
        self.canvas = CrayonCanvas::new(self.config.width, self.config.height);
        let paper = generate_paper(self.paper, self.config.width, self.config.height);
        self.paper_texture = create_texture(
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            &paper,
            "welcome paper",
        );
        let ink = vec![255u8; (self.config.width * self.config.height * 4) as usize];
        self.ink_texture = create_texture(
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            &ink,
            "welcome ink",
        );
        self.bind_group = build_bind_group(
            &self.device,
            &self.pipeline.bind_group_layout,
            &self.paper_texture,
            &self.ink_texture,
            &self.sampler,
            &self.uniform_buffer,
        );
        self.relayout();
        self.redraw();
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
                bytes_per_row: Some(4 * self.config.width),
                rows_per_image: Some(self.config.height),
            },
            wgpu::Extent3d {
                width: self.config.width,
                height: self.config.height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn render(&mut self) {
        self.upload();
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("welcome encoder"),
            });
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
            let (x, y, w, h) = page_viewport(
                self.config.width as f32,
                self.config.height as f32,
                self.canvas.width as f32,
                self.canvas.height as f32,
            );
            pass.set_pipeline(&self.pipeline.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.quad_buffer.slice(..));
            pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
            pass.draw(0..QUAD_COUNT, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
    }
}

fn first_entry(rows: &[WelcomeRow]) -> Option<(String, usize)> {
    rows.iter().find_map(|row| match row {
        WelcomeRow::Entry { label, index, .. } => Some((label.clone(), *index)),
        WelcomeRow::Heading(_) => None,
    })
}

fn point_in(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.0 && x <= rect.2 && y >= rect.1 && y <= rect.3
}

/// Which details action a click on `geometry` selects, if any.
fn details_action(
    geometry: &welcome_layout::WelcomeGeometry,
    entry: &WelcomeEntry,
    x: f32,
    y: f32,
) -> Option<WelcomeAction> {
    for (index, rect) in geometry.details_actions.iter().enumerate() {
        if !point_in(*rect, x, y) {
            continue;
        }
        return match index {
            0 => Some(entry.open_action()),
            1 => Some(entry.edit_action()),
            2 if entry.can_share() => entry.path.clone().map(WelcomeAction::Share),
            3 if entry.can_delete() => entry.path.clone().map(WelcomeAction::Delete),
            _ => None,
        };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::welcome::{WelcomeEntryKind, WelcomeRow};

    fn entry(kind: WelcomeEntryKind) -> WelcomeEntry {
        WelcomeEntry {
            label: "Game".to_string(),
            path: (kind == WelcomeEntryKind::UserProject).then(|| "/tmp/Game.crapp".to_string()),
            stem: (kind != WelcomeEntryKind::UserProject).then(|| "Game".to_string()),
            kind,
            description: String::new(),
            version: "1.0.0".to_string(),
            authors: Vec::new(),
            tags: Vec::new(),
            entry: "main.crayon".to_string(),
            read_only: kind != WelcomeEntryKind::UserProject,
        }
    }

    fn geometry() -> welcome_layout::WelcomeGeometry {
        let rows = vec![
            WelcomeRow::Heading("Mine".to_string()),
            WelcomeRow::Entry {
                label: "Mine".to_string(),
                index: 0,
                entry: entry(WelcomeEntryKind::UserProject),
            },
        ];
        welcome_layout::layout(900.0, 680.0, 1.0, &rows)
    }

    #[test]
    fn every_details_button_hit_tests() {
        let geometry = geometry();
        let user = entry(WelcomeEntryKind::UserProject);
        let bundled = entry(WelcomeEntryKind::BundledProject);
        let point = |rect: Rect| (rect.0 + 2.0, rect.1 + 2.0);
        let (play_x, play_y) = point(geometry.details_actions[0]);
        let (edit_x, edit_y) = point(geometry.details_actions[1]);
        let (share_x, share_y) = point(geometry.details_actions[2]);
        let (delete_x, delete_y) = point(geometry.details_actions[3]);
        assert_eq!(
            details_action(&geometry, &user, play_x, play_y),
            Some(WelcomeAction::PlayProject("/tmp/Game.crapp".to_string()))
        );
        assert_eq!(
            details_action(&geometry, &user, edit_x, edit_y),
            Some(WelcomeAction::OpenProject("/tmp/Game.crapp".to_string()))
        );
        assert_eq!(
            details_action(&geometry, &user, share_x, share_y),
            Some(WelcomeAction::Share("/tmp/Game.crapp".to_string()))
        );
        assert_eq!(
            details_action(&geometry, &user, delete_x, delete_y),
            Some(WelcomeAction::Delete("/tmp/Game.crapp".to_string()))
        );
        // Bundled projects are read-only: Share/Delete stay disabled.
        assert_eq!(details_action(&geometry, &bundled, share_x, share_y), None);
        assert_eq!(
            details_action(&geometry, &bundled, delete_x, delete_y),
            None
        );
    }
}
