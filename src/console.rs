//! The Crayon-only interactive console window.
//!
//! This is deliberately not a terminal emulator: it is a small REPL with a
//! transcript, a single-line editor, history, scrolling, and clipboard support.
//! Rendering reuses the app's own `CrayonCanvas`, `TextEngine`, and paper
//! shader, so the console has the same paper/Noto look as the drawing window.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

use arboard::Clipboard;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Window};

use crate::canvas::CrayonCanvas;
use crate::config;
use crate::output::{LineKind, Output, OutputLine};
use crate::paper::{generate_paper, PaperStyle};
use crate::render::{
    build_bind_group, create_linear_sampler, create_paper_pipeline, create_texture, GpuContext,
};
use crate::text::{TextAttributes, TextEngine};

#[derive(Debug)]
pub enum ConsoleCommand {
    Submit(String),
    Cancel,
}

#[derive(Clone)]
struct VisualLine {
    text: String,
    kind: LineKind,
}

#[derive(Clone)]
struct ConsoleGeometry {
    margin: f32,
    padding: f32,
    attrs: TextAttributes,
    advance: f32,
    line_step: f32,
    transcript_top: f32,
    transcript_bottom: f32,
    input_y: f32,
    status_y: f32,
    input_x: f32,
    input_w: f32,
    visible_rows: usize,
    text_width: f32,
    scrollbar_x: f32,
    scrollbar_w: f32,
}

struct ConsoleModel {
    input: Vec<char>,
    caret: usize,
    anchor: Option<usize>,
    history: Vec<String>,
    history_pos: Option<usize>,
    draft: Vec<char>,
    scroll: usize,
    follow: bool,
    pending: bool,
    busy: bool,
    caret_visible: bool,
    lines: Vec<OutputLine>,
    visual: Vec<VisualLine>,
    layout_dirty: bool,
    layout_width: f32,
    layout_font_bits: u32,
}

impl ConsoleModel {
    fn new() -> Self {
        Self {
            input: Vec::new(),
            caret: 0,
            anchor: None,
            history: Vec::new(),
            history_pos: None,
            draft: Vec::new(),
            scroll: 0,
            follow: true,
            pending: false,
            busy: false,
            caret_visible: true,
            lines: Vec::new(),
            visual: Vec::new(),
            layout_dirty: true,
            layout_width: 0.0,
            layout_font_bits: 0,
        }
    }

    fn prompt(&self) -> &'static str {
        if self.pending {
            config::CONSOLE_CONTINUATION_PROMPT
        } else {
            config::CONSOLE_PROMPT
        }
    }

    fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        if anchor == self.caret {
            None
        } else if anchor < self.caret {
            Some((anchor, self.caret))
        } else {
            Some((self.caret, anchor))
        }
    }

    fn set_lines(&mut self, lines: Vec<OutputLine>) {
        self.lines = lines;
        self.layout_dirty = true;
    }

    fn insert_text(&mut self, text: &str) {
        if let Some((a, b)) = self.selection() {
            self.input.drain(a..b);
            self.caret = a;
            self.anchor = None;
        }
        let mut clean = Vec::with_capacity(text.len());
        for ch in text.chars() {
            match ch {
                '\r' => {}
                '\n' => clean.push(' '),
                '\t' => clean.extend([' '; 4]),
                c => clean.push(c),
            }
        }
        let at = self.caret;
        let added = clean.len();
        self.input.splice(at..at, clean);
        self.caret = at + added;
        self.anchor = None;
        self.history_pos = None;
        self.draft.clear();
    }

    fn backspace(&mut self) {
        if let Some((a, b)) = self.selection() {
            self.input.drain(a..b);
            self.caret = a;
            self.anchor = None;
        } else if self.caret > 0 {
            self.caret -= 1;
            self.input.remove(self.caret);
        }
        self.anchor = None;
        self.history_pos = None;
    }

    fn delete(&mut self) {
        if let Some((a, b)) = self.selection() {
            self.input.drain(a..b);
            self.caret = a;
        } else if self.caret < self.input.len() {
            self.input.remove(self.caret);
        }
        self.anchor = None;
        self.history_pos = None;
    }

    fn move_caret(&mut self, delta: isize, select: bool) {
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
        } else {
            self.anchor = None;
        }
        let next = (self.caret as isize + delta).clamp(0, self.input.len() as isize) as usize;
        self.caret = next;
        if self.anchor == Some(self.caret) {
            self.anchor = None;
        }
    }

    fn home(&mut self, select: bool) {
        if select && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        } else if !select {
            self.anchor = None;
        }
        self.caret = 0;
    }

    fn end(&mut self, select: bool) {
        if select && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        } else if !select {
            self.anchor = None;
        }
        self.caret = self.input.len();
    }

    fn select_all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.input.len();
    }

    fn clear_input(&mut self) {
        self.input.clear();
        self.caret = 0;
        self.anchor = None;
        self.history_pos = None;
        self.draft.clear();
    }

    fn take_input(&mut self) -> String {
        let line: String = self.input.iter().collect();
        if !line.trim().is_empty()
            && self
                .history
                .last()
                .map(|last| last != &line)
                .unwrap_or(true)
        {
            self.history.push(line.clone());
        }
        self.history_pos = None;
        self.draft.clear();
        self.input.clear();
        self.caret = 0;
        self.anchor = None;
        line
    }

    fn history_up(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let pos = match self.history_pos {
            None => {
                self.draft = self.input.clone();
                self.history.len() - 1
            }
            Some(0) => 0,
            Some(p) => p - 1,
        };
        self.history_pos = Some(pos);
        self.input = self.history[pos].chars().collect();
        self.caret = self.input.len();
        self.anchor = None;
    }

    fn history_down(&mut self) {
        let Some(pos) = self.history_pos else {
            return;
        };
        if pos + 1 < self.history.len() {
            let next = pos + 1;
            self.history_pos = Some(next);
            self.input = self.history[next].chars().collect();
        } else {
            self.history_pos = None;
            self.input = std::mem::take(&mut self.draft);
        }
        self.caret = self.input.len();
        self.anchor = None;
    }

    fn scroll_by(&mut self, delta: f32, total: usize, visible: usize) {
        let max_scroll = total.saturating_sub(visible) as f32;
        self.scroll = ((self.scroll as f32 + delta).clamp(0.0, max_scroll)).round() as usize;
        self.follow = self.scroll == 0;
    }

    fn ensure_layout(
        &mut self,
        text: &mut TextEngine,
        width: f32,
        attrs: &TextAttributes,
        advance: f32,
    ) {
        let font_bits = attrs.size.to_bits();
        if !self.layout_dirty
            && (self.layout_width - width).abs() < 0.5
            && self.layout_font_bits == font_bits
        {
            return;
        }

        self.visual.clear();
        let mut width_cache: HashMap<char, f32> = HashMap::new();
        for line in &self.lines {
            if line.text.is_empty() {
                self.visual.push(VisualLine {
                    text: String::new(),
                    kind: line.kind,
                });
                continue;
            }

            let mut current = String::new();
            let mut current_width = 0.0f32;
            for ch in line.text.chars() {
                let glyph_width = if ch == '\t' {
                    advance * 4.0
                } else {
                    *width_cache
                        .entry(ch)
                        .or_insert_with(|| text.advance(&ch.to_string(), attrs))
                };
                if !current.is_empty() && current_width + glyph_width > width {
                    self.visual.push(VisualLine {
                        text: std::mem::take(&mut current),
                        kind: line.kind,
                    });
                    current_width = 0.0;
                }
                if ch == '\t' {
                    current.push_str("    ");
                } else {
                    current.push(ch);
                }
                current_width += glyph_width;
            }
            self.visual.push(VisualLine {
                text: current,
                kind: line.kind,
            });
        }

        self.layout_width = width;
        self.layout_font_bits = font_bits;
        self.layout_dirty = false;
    }
}

pub struct ConsoleWindow {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    paper_texture: wgpu::Texture,
    crayon_texture: wgpu::Texture,
    canvas: CrayonCanvas,
    text: TextEngine,
    model: ConsoleModel,
    output: Output,
    output_version: u64,
    tx: Sender<ConsoleCommand>,
    clipboard: Option<Clipboard>,
    paper_style: PaperStyle,
    scale: f64,
    modifiers: ModifiersState,
    focused: bool,
    dirty_canvas: bool,
    next_blink: Option<Instant>,
    mouse_pos: (f64, f64),
    mouse_selecting: bool,
    transcript_anchor: Option<usize>,
    transcript_caret: Option<usize>,
    transcript_selecting: bool,
}

impl ConsoleWindow {
    pub fn new(
        gpu: &GpuContext,
        window: Arc<Window>,
        paper_style: PaperStyle,
        output: Output,
        tx: Sender<ConsoleCommand>,
    ) -> Self {
        let surface = gpu
            .instance
            .create_surface(window.clone())
            .expect("console surface");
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
            desired_maximum_frame_latency: config::MAX_FRAME_LATENCY,
        };
        surface.configure(&gpu.device, &config);

        let (pipeline, bind_group_layout) = create_paper_pipeline(&gpu.device, format);
        // The console draws into a canvas the size of the window; clamp it to
        // the same limit as canvas.reset so a very large multi-monitor window
        // cannot ask wgpu for an invalid texture.
        let canvas_w = config::clamp_canvas_dimension(config.width);
        let canvas_h = config::clamp_canvas_dimension(config.height);
        let canvas = CrayonCanvas::new(canvas_w, canvas_h);
        let paper_data = generate_paper(paper_style, canvas_w, canvas_h);
        let paper_texture = create_texture(
            &gpu.device,
            &gpu.queue,
            canvas_w,
            canvas_h,
            &paper_data,
            "console paper",
        );
        let crayon_texture = create_texture(
            &gpu.device,
            &gpu.queue,
            canvas_w,
            canvas_h,
            &canvas.pixels,
            "console crayon",
        );
        let sampler = create_linear_sampler(&gpu.device);
        let bind_group = build_bind_group(
            &gpu.device,
            &bind_group_layout,
            &paper_texture,
            &crayon_texture,
            &sampler,
        );

        let mut model = ConsoleModel::new();
        let output_version = output.version();
        model.set_lines(output.snapshot());

        let scale = window.scale_factor();
        window.set_ime_allowed(true);
        window.set_cursor(CursorIcon::Text);

        Self {
            window,
            surface,
            config,
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
            pipeline,
            bind_group_layout,
            bind_group,
            paper_texture,
            crayon_texture,
            canvas,
            text: TextEngine::new(),
            model,
            output,
            output_version,
            tx,
            clipboard: Clipboard::new().ok(),
            paper_style,
            scale,
            modifiers: ModifiersState::empty(),
            focused: true,
            dirty_canvas: true,
            next_blink: Some(Instant::now() + blink_interval()),
            mouse_pos: (0.0, 0.0),
            mouse_selecting: false,
            transcript_anchor: None,
            transcript_caret: None,
            transcript_selecting: false,
        }
    }

    pub fn set_state(&mut self, busy: bool, pending: bool) -> bool {
        let changed = self.model.busy != busy || self.model.pending != pending;
        self.model.busy = busy;
        self.model.pending = pending;
        if changed {
            self.dirty_canvas = true;
        }
        changed
    }

    /// Pick up new transcript lines produced by Lua, errors, or `save_png`.
    pub fn poll(&mut self) -> bool {
        let version = self.output.version();
        if version == self.output_version {
            return false;
        }
        self.output_version = version;
        self.model.set_lines(self.output.snapshot());
        if self.model.follow {
            self.model.scroll = 0;
        }
        self.dirty_canvas = true;
        true
    }

    pub fn needs_redraw(&self) -> bool {
        self.dirty_canvas
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.next_blink
    }

    /// Advance the caret blink; returns true when a redraw is needed.
    pub fn tick(&mut self) -> bool {
        if !self.focused {
            return false;
        }
        let Some(deadline) = self.next_blink else {
            return false;
        };
        if Instant::now() < deadline {
            return false;
        }
        self.model.caret_visible = !self.model.caret_visible;
        self.next_blink = Some(Instant::now() + blink_interval());
        self.dirty_canvas = true;
        true
    }

    pub fn handle_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CloseRequested => false,
            WindowEvent::Resized(size) => {
                if size.width == 0 || size.height == 0 {
                    return false;
                }
                self.config.width = size.width;
                self.config.height = size.height;
                self.surface.configure(&self.device, &self.config);
                self.resize_canvas();
                true
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.scale = *scale_factor;
                let size = self.window.inner_size();
                if size.width > 0
                    && size.height > 0
                    && (size.width != self.config.width || size.height != self.config.height)
                {
                    self.config.width = size.width;
                    self.config.height = size.height;
                    self.surface.configure(&self.device, &self.config);
                    self.resize_canvas();
                } else {
                    self.model.layout_dirty = true;
                    self.clear_transcript_selection();
                    self.dirty_canvas = true;
                }
                true
            }
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                self.model.caret_visible = *focused;
                self.next_blink = if *focused {
                    Some(Instant::now() + blink_interval())
                } else {
                    None
                };
                self.dirty_canvas = true;
                true
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                false
            }
            WindowEvent::KeyboardInput { event, .. } => self.handle_key(event),
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.model.insert_text(text);
                self.after_edit();
                true
            }
            WindowEvent::Ime(_) => false,
            WindowEvent::MouseWheel { delta, .. } => {
                self.ensure_layout();
                let total = self.model.visual.len();
                let visible = self.geometry().visible_rows;
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y * 3.0,
                    MouseScrollDelta::PixelDelta(pos) => {
                        let step = self.geometry().line_step.max(1.0);
                        (pos.y as f32 / step) * 2.0
                    }
                };
                self.model.scroll_by(lines, total, visible);
                self.dirty_canvas = true;
                true
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse_pos = (position.x, position.y);
                if self.transcript_selecting {
                    if let Some(idx) = self.transcript_index_at(position.y as f32) {
                        self.transcript_caret = Some(idx);
                        self.dirty_canvas = true;
                    }
                    true
                } else if self.mouse_selecting {
                    self.set_caret_from_mouse();
                    self.dirty_canvas = true;
                    true
                } else {
                    false
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.window.focus_window();
                let geo = self.ensure_layout();
                if (self.mouse_pos.1 as f32) >= geo.input_y - geo.padding
                    && (self.mouse_pos.1 as f32) <= geo.input_y + geo.line_step
                {
                    self.clear_transcript_selection();
                    self.set_caret_from_mouse();
                    self.model.anchor = Some(self.model.caret);
                    self.mouse_selecting = true;
                    self.model.caret_visible = true;
                    self.reset_blink();
                    self.dirty_canvas = true;
                    return true;
                }
                if (self.mouse_pos.1 as f32) >= geo.transcript_top
                    && (self.mouse_pos.1 as f32) <= geo.transcript_bottom
                {
                    if let Some(idx) = self.transcript_index_at(self.mouse_pos.1 as f32) {
                        self.clear_transcript_selection();
                        self.transcript_anchor = Some(idx);
                        self.transcript_caret = Some(idx);
                        self.transcript_selecting = true;
                        self.model.anchor = None;
                        self.dirty_canvas = true;
                        return true;
                    }
                }
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                let mut redraw = false;
                if self.mouse_selecting {
                    self.mouse_selecting = false;
                    if self.model.selection().is_none() {
                        self.model.anchor = None;
                    }
                    redraw = true;
                }
                if self.transcript_selecting {
                    self.transcript_selecting = false;
                    redraw = true;
                }
                if redraw {
                    self.dirty_canvas = true;
                }
                redraw
            }
            _ => false,
        }
    }

    pub fn render(&mut self) {
        self.poll();
        if self.dirty_canvas {
            self.redraw_canvas();
            self.upload_canvas();
            self.dirty_canvas = false;
        }

        let output = match self.surface.get_current_texture() {
            Ok(texture) => texture,
            Err(wgpu::SurfaceError::Lost) | Err(wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                self.dirty_canvas = true;
                self.window.request_redraw();
                return;
            }
            Err(_) => return,
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("console encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("console pass"),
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_viewport(
                0.0,
                0.0,
                self.config.width as f32,
                self.config.height as f32,
                0.0,
                1.0,
            );
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }

    fn handle_key(&mut self, event: &winit::event::KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }
        let shift = self.modifiers.shift_key();
        // Treat AltGr (Ctrl+Alt) as text input, not as a command modifier.
        let primary = self.modifiers.super_key()
            || (self.modifiers.control_key() && !self.modifiers.alt_key());

        if primary {
            if let Key::Character(chars) = &event.logical_key {
                match chars.to_lowercase().as_str() {
                    "c" => {
                        self.copy_or_cancel();
                        return true;
                    }
                    "v" => {
                        self.paste();
                        return true;
                    }
                    "x" => {
                        self.cut();
                        return true;
                    }
                    "a" => {
                        if self.model.input.is_empty() {
                            self.ensure_layout();
                            let total = self.model.visual.len();
                            self.clear_transcript_selection();
                            if total > 0 {
                                self.transcript_anchor = Some(0);
                                self.transcript_caret = Some(total - 1);
                            }
                        } else {
                            self.clear_transcript_selection();
                            self.model.select_all();
                        }
                        self.dirty_canvas = true;
                        return true;
                    }
                    "l" => {
                        self.output.clear();
                        self.clear_transcript_selection();
                        self.model.set_lines(self.output.snapshot());
                        self.output_version = self.output.version();
                        self.dirty_canvas = true;
                        return true;
                    }
                    "u" => {
                        self.model.clear_input();
                        self.after_edit();
                        return true;
                    }
                    _ => {}
                }
            }
        }

        match &event.logical_key {
            Key::Named(NamedKey::Enter) => {
                if !event.repeat {
                    self.submit();
                }
                true
            }
            Key::Named(NamedKey::Backspace) => {
                self.model.backspace();
                self.after_edit();
                true
            }
            Key::Named(NamedKey::Delete) => {
                self.model.delete();
                self.after_edit();
                true
            }
            Key::Named(NamedKey::ArrowLeft) => {
                self.model.move_caret(-1, shift);
                self.after_edit();
                true
            }
            Key::Named(NamedKey::ArrowRight) => {
                self.model.move_caret(1, shift);
                self.after_edit();
                true
            }
            Key::Named(NamedKey::Home) => {
                self.model.home(shift);
                self.after_edit();
                true
            }
            Key::Named(NamedKey::End) => {
                self.model.end(shift);
                self.after_edit();
                true
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.model.history_up();
                self.after_edit();
                true
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.model.history_down();
                self.after_edit();
                true
            }
            Key::Named(NamedKey::PageUp) => {
                self.ensure_layout();
                let total = self.model.visual.len();
                let visible = self.geometry().visible_rows;
                self.model.scroll_by(visible as f32, total, visible);
                self.dirty_canvas = true;
                true
            }
            Key::Named(NamedKey::PageDown) => {
                self.ensure_layout();
                let total = self.model.visual.len();
                let visible = self.geometry().visible_rows;
                self.model.scroll_by(-(visible as f32), total, visible);
                self.dirty_canvas = true;
                true
            }
            Key::Named(NamedKey::Space) => {
                if primary {
                    false
                } else {
                    self.model.insert_text(" ");
                    self.after_edit();
                    true
                }
            }
            Key::Named(NamedKey::Tab) => {
                self.model.insert_text("    ");
                self.after_edit();
                true
            }
            Key::Named(NamedKey::Escape) => {
                self.model.clear_input();
                self.after_edit();
                true
            }
            Key::Character(_) => {
                if !primary {
                    if let Some(text) = &event.text {
                        self.model.insert_text(text);
                        self.after_edit();
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn submit(&mut self) {
        if self.model.input.iter().all(|c| c.is_whitespace()) {
            self.model.clear_input();
            self.dirty_canvas = true;
            return;
        }
        if self.model.busy {
            self.output.error("(busy drawing — wait or close window)");
            self.dirty_canvas = true;
            return;
        }
        let prompt = self.model.prompt();
        let line = self.model.take_input();
        self.output.echo(format!("{prompt}{line}"));
        self.model.follow = true;
        self.model.scroll = 0;
        if self.tx.send(ConsoleCommand::Submit(line)).is_err() {
            self.output.error("console command channel closed");
        }
        self.model.caret_visible = true;
        self.reset_blink();
        self.dirty_canvas = true;
    }

    fn transcript_selection(&self) -> Option<(usize, usize)> {
        let a = self.transcript_anchor?;
        let b = self.transcript_caret?;
        Some(if a <= b { (a, b) } else { (b, a) })
    }

    fn clear_transcript_selection(&mut self) {
        self.transcript_anchor = None;
        self.transcript_caret = None;
        self.transcript_selecting = false;
    }

    /// Map a window Y coordinate to a visual transcript row.
    fn transcript_index_at(&mut self, y: f32) -> Option<usize> {
        let geo = self.ensure_layout();
        if y < geo.transcript_top || y > geo.transcript_bottom {
            return None;
        }
        let total = self.model.visual.len();
        if total == 0 {
            return None;
        }
        let visible = geo.visible_rows;
        let max_scroll = total.saturating_sub(visible);
        let scroll = self.model.scroll.min(max_scroll);
        let start = total.saturating_sub(visible).saturating_sub(scroll);
        let row = ((y - geo.transcript_top) / geo.line_step).floor() as usize;
        let idx = start + row.min(visible.saturating_sub(1));
        (idx < total).then_some(idx)
    }

    fn copy_transcript(&mut self) -> bool {
        let Some((a, b)) = self.transcript_selection() else {
            return false;
        };
        let mut parts = Vec::new();
        for idx in a..=b {
            if let Some(line) = self.model.visual.get(idx) {
                parts.push(line.text.clone());
            }
        }
        if let Some(clipboard) = &mut self.clipboard {
            let _ = clipboard.set_text(parts.join("\n"));
        }
        self.clear_transcript_selection();
        self.dirty_canvas = true;
        true
    }

    fn copy_or_cancel(&mut self) {
        if self.transcript_selection().is_some() {
            self.copy_transcript();
            return;
        }
        if self.model.selection().is_some() {
            self.copy_selection();
            return;
        }
        if !self.model.input.is_empty() {
            self.model.clear_input();
            self.after_edit();
            return;
        }
        if self.model.pending {
            let _ = self.tx.send(ConsoleCommand::Cancel);
        }
    }

    fn copy_selection(&mut self) {
        let Some((a, b)) = self.model.selection() else {
            return;
        };
        let text: String = self.model.input[a..b].iter().collect();
        if let Some(clipboard) = &mut self.clipboard {
            let _ = clipboard.set_text(text);
        }
        self.model.anchor = None;
        self.dirty_canvas = true;
    }

    fn paste(&mut self) {
        let text = self
            .clipboard
            .as_mut()
            .and_then(|clipboard| clipboard.get_text().ok());
        if let Some(text) = text {
            self.model.insert_text(&text);
            self.after_edit();
        }
    }

    fn cut(&mut self) {
        let Some((a, b)) = self.model.selection() else {
            return;
        };
        let text: String = self.model.input[a..b].iter().collect();
        if let Some(clipboard) = &mut self.clipboard {
            let _ = clipboard.set_text(text);
        }
        self.model.input.drain(a..b);
        self.model.caret = a;
        self.model.anchor = None;
        self.after_edit();
    }

    fn after_edit(&mut self) {
        self.model.caret_visible = true;
        self.reset_blink();
        self.dirty_canvas = true;
    }

    fn reset_blink(&mut self) {
        self.next_blink = if self.focused {
            Some(Instant::now() + blink_interval())
        } else {
            None
        };
    }

    fn font_attrs(&self) -> TextAttributes {
        let mut attrs = TextAttributes {
            size: (config::CONSOLE_FONT_SIZE * self.scale as f32).max(1.0),
            weight: 400.0,
            width: config::TEXT_DEFAULT_WIDTH,
            italic: false,
            underline: false,
            line_height: config::CONSOLE_LINE_HEIGHT,
            letter_spacing: 0.0,
        };
        attrs.clamp();
        attrs
    }

    fn geometry(&mut self) -> ConsoleGeometry {
        let margin = (config::CONSOLE_MARGIN * self.scale) as f32;
        let padding = (config::CONSOLE_PADDING * self.scale) as f32;
        let attrs = self.font_attrs();
        let line_step = self.text.line_step(&attrs);
        let advance = self.text.advance("M", &attrs).max(1.0);
        let prompt_w = self.text.advance(self.model.prompt(), &attrs);
        let scrollbar_w = (8.0 * self.scale as f32).max(4.0);
        let width = self.canvas.width as f32;
        let height = self.canvas.height as f32;
        let status_y = height - margin - line_step;
        let input_y = status_y - line_step - padding;
        let transcript_top = margin;
        let transcript_bottom = input_y - padding;
        let input_x = margin + prompt_w;
        let input_w = (width - margin - input_x - scrollbar_w).max(advance);
        let text_width = (width - 2.0 * margin - scrollbar_w).max(advance);
        let visible_rows =
            (((transcript_bottom - transcript_top) / line_step).floor() as usize).max(1);

        ConsoleGeometry {
            margin,
            padding,
            attrs,
            advance,
            line_step,
            transcript_top,
            transcript_bottom,
            input_y,
            status_y,
            input_x,
            input_w,
            visible_rows,
            text_width,
            scrollbar_x: width - margin * 0.5 - scrollbar_w,
            scrollbar_w,
        }
    }

    fn ensure_layout(&mut self) -> ConsoleGeometry {
        let geo = self.geometry();
        self.model
            .ensure_layout(&mut self.text, geo.text_width, &geo.attrs, geo.advance);
        geo
    }

    fn input_offset(&mut self, geo: &ConsoleGeometry) -> f32 {
        let prefix: String = self.model.input[..self.model.caret].iter().collect();
        let caret_x = self.text.advance(&prefix, &geo.attrs);
        (caret_x + geo.advance - geo.input_w).max(0.0)
    }

    fn set_caret_from_mouse(&mut self) {
        let geo = self.ensure_layout();
        let offset = self.input_offset(&geo);
        let x = self.mouse_pos.0 as f32 - geo.input_x + offset;
        let idx = (x / geo.advance)
            .round()
            .clamp(0.0, self.model.input.len() as f32) as usize;
        self.model.caret = idx;
        if self.model.anchor == Some(idx) {
            self.model.anchor = None;
        }
    }

    fn redraw_canvas(&mut self) {
        self.poll();
        let geo = self.ensure_layout();

        self.canvas.clear();

        if let Some((a, b)) = self.model.selection() {
            let before: String = self.model.input[..a].iter().collect();
            let to_end: String = self.model.input[..b].iter().collect();
            let offset = self.input_offset(&geo);
            let left = geo.input_x;
            let right = geo.input_x + geo.input_w;
            let x0 =
                (geo.input_x + self.text.advance(&before, &geo.attrs) - offset).clamp(left, right);
            let x1 =
                (geo.input_x + self.text.advance(&to_end, &geo.attrs) - offset).clamp(left, right);
            let y = geo.input_y + geo.line_step * 0.08;
            if x1 > x0 {
                self.canvas.fill_rect(
                    x0 as i32,
                    y as i32,
                    (x1 - x0) as i32,
                    (geo.line_step * 0.84) as i32,
                    config::CONSOLE_SELECTION_COLOR,
                );
            }
        }

        let total = self.model.visual.len();
        let visible = geo.visible_rows;
        let max_scroll = total.saturating_sub(visible);
        if self.model.scroll > max_scroll {
            self.model.scroll = max_scroll;
        }
        let start = total
            .saturating_sub(visible)
            .saturating_sub(self.model.scroll);

        let transcript_selection = self.transcript_selection();
        for (row, line) in self
            .model
            .visual
            .iter()
            .skip(start)
            .take(visible)
            .enumerate()
        {
            let y = geo.transcript_top + row as f32 * geo.line_step;
            let index = start + row;
            if let Some((a, b)) = transcript_selection {
                if index >= a && index <= b {
                    self.canvas.fill_rect(
                        geo.margin as i32,
                        y as i32,
                        geo.text_width as i32,
                        (geo.line_step * 0.84) as i32,
                        config::CONSOLE_SELECTION_COLOR,
                    );
                }
            }
            let color = match line.kind {
                LineKind::Normal => config::CONSOLE_TEXT_COLOR,
                LineKind::Error => config::CONSOLE_ERROR_COLOR,
                LineKind::Echo => config::CONSOLE_ECHO_COLOR,
            };
            if !line.text.is_empty() {
                self.text.draw(
                    &mut self.canvas,
                    &line.text,
                    geo.margin,
                    y,
                    &geo.attrs,
                    color,
                );
            }
        }

        if max_scroll > 0 {
            let track = (geo.transcript_bottom - geo.transcript_top).max(1.0);
            let thumb = (track * visible as f32 / total.max(1) as f32).clamp(20.0, track);
            let ratio = start as f32 / max_scroll as f32;
            let y = geo.transcript_top + (track - thumb) * ratio;
            self.canvas.fill_rect(
                geo.scrollbar_x as i32,
                y as i32,
                geo.scrollbar_w as i32,
                thumb as i32,
                config::CONSOLE_SCROLLBAR_COLOR,
            );
        }

        let sep_y = (geo.input_y - geo.padding * 0.6) as i32;
        self.canvas.fill_rect(
            geo.margin as i32,
            sep_y,
            (self.canvas.width as f32 - 2.0 * geo.margin) as i32,
            (self.scale.max(1.0)) as i32,
            config::CONSOLE_SEPARATOR_COLOR,
        );

        self.text.draw(
            &mut self.canvas,
            self.model.prompt(),
            geo.margin,
            geo.input_y,
            &geo.attrs,
            config::CONSOLE_PROMPT_COLOR,
        );

        let offset = self.input_offset(&geo);
        let input: String = self.model.input.iter().collect();
        let input_clip = (
            geo.input_x as i32,
            geo.input_y as i32,
            (geo.input_x + geo.input_w) as i32,
            (geo.input_y + geo.line_step) as i32,
        );
        self.text.draw_clipped(
            &mut self.canvas,
            &input,
            geo.input_x - offset,
            geo.input_y,
            &geo.attrs,
            config::CONSOLE_TEXT_COLOR,
            input_clip,
        );

        let caret_prefix: String = self.model.input[..self.model.caret].iter().collect();
        let caret_x = (geo.input_x + self.text.advance(&caret_prefix, &geo.attrs) - offset)
            .clamp(geo.input_x, geo.input_x + geo.input_w);
        if self.focused && self.model.caret_visible {
            self.canvas.fill_rect(
                caret_x as i32,
                (geo.input_y + geo.line_step * 0.08) as i32,
                (2.0 * self.scale as f32).max(1.0) as i32,
                (geo.line_step * 0.84) as i32,
                config::CONSOLE_CARET_COLOR,
            );
        }
        self.window.set_ime_cursor_area(
            winit::dpi::PhysicalPosition::new(caret_x as f64, geo.input_y as f64),
            winit::dpi::PhysicalSize::new(geo.advance as f64, geo.line_step as f64),
        );

        let status = if self.model.busy {
            "drawing — wait for the script to finish"
        } else if self.model.pending {
            "block open — Enter adds a line, Ctrl+C cancels"
        } else if !self.focused {
            "click to focus"
        } else {
            "Enter run   Up/Down history   Ctrl+L clear   Ctrl+C cancel"
        };
        self.text.draw(
            &mut self.canvas,
            status,
            geo.margin,
            geo.status_y,
            &geo.attrs,
            config::CONSOLE_STATUS_COLOR,
        );

        self.dirty_canvas = false;
    }

    fn resize_canvas(&mut self) {
        let w = config::clamp_canvas_dimension(self.config.width);
        let h = config::clamp_canvas_dimension(self.config.height);
        self.canvas = CrayonCanvas::new(w, h);
        let paper_data = generate_paper(self.paper_style, w, h);
        self.paper_texture = create_texture(
            &self.device,
            &self.queue,
            w,
            h,
            &paper_data,
            "console paper",
        );
        self.crayon_texture = create_texture(
            &self.device,
            &self.queue,
            w,
            h,
            &self.canvas.pixels,
            "console crayon",
        );
        let sampler = create_linear_sampler(&self.device);
        self.bind_group = build_bind_group(
            &self.device,
            &self.bind_group_layout,
            &self.paper_texture,
            &self.crayon_texture,
            &sampler,
        );
        self.model.layout_dirty = true;
        self.clear_transcript_selection();
        self.dirty_canvas = true;
    }

    fn upload_canvas(&mut self) {
        let w = self.canvas.width;
        let h = self.canvas.height;
        if self.crayon_texture.width() != w || self.crayon_texture.height() != h {
            return;
        }
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.crayon_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.canvas.pixels,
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
    }
}

fn blink_interval() -> Duration {
    Duration::from_millis(config::CONSOLE_CARET_BLINK_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input_text(model: &ConsoleModel) -> String {
        model.input.iter().collect()
    }

    #[test]
    fn editing_inserts_deletes_and_moves_the_caret() {
        let mut model = ConsoleModel::new();
        model.insert_text("abc");
        assert_eq!(input_text(&model), "abc");
        assert_eq!(model.caret, 3);
        model.backspace();
        assert_eq!(input_text(&model), "ab");
        assert_eq!(model.caret, 2);
        model.move_caret(-1, false);
        assert_eq!(model.caret, 1);
        model.insert_text("X");
        assert_eq!(input_text(&model), "aXb");
        assert_eq!(model.caret, 2);
        model.delete();
        assert_eq!(input_text(&model), "aX");
    }

    #[test]
    fn typing_replaces_the_selection() {
        let mut model = ConsoleModel::new();
        model.insert_text("hello");
        model.home(false);
        model.move_caret(2, true);
        assert_eq!(model.selection(), Some((0, 2)));
        model.insert_text("X");
        assert_eq!(input_text(&model), "Xllo");
        assert_eq!(model.caret, 1);
        assert_eq!(model.selection(), None);
    }

    #[test]
    fn history_walks_back_and_restores_the_draft() {
        let mut model = ConsoleModel::new();
        model.insert_text("one");
        let _ = model.take_input();
        model.insert_text("two");
        let _ = model.take_input();

        model.history_up();
        assert_eq!(input_text(&model), "two");
        model.history_up();
        assert_eq!(input_text(&model), "one");
        model.history_down();
        assert_eq!(input_text(&model), "two");
        model.history_down();
        assert_eq!(input_text(&model), "");
    }

    #[test]
    fn pending_blocks_use_the_continuation_prompt() {
        let mut model = ConsoleModel::new();
        assert_eq!(model.prompt(), "crayon> ");
        model.pending = true;
        assert_eq!(model.prompt(), "...> ");
    }

    #[test]
    fn scrolling_is_clamped_to_the_transcript() {
        let mut model = ConsoleModel::new();
        model.scroll_by(99.0, 5, 3);
        assert_eq!(model.scroll, 2);
        assert!(!model.follow);
        model.scroll_by(-99.0, 5, 3);
        assert_eq!(model.scroll, 0);
        assert!(model.follow);
    }

    #[test]
    fn long_lines_wrap_into_visual_lines() {
        let mut model = ConsoleModel::new();
        model.set_lines(vec![OutputLine {
            kind: LineKind::Normal,
            text: "abcdefghij".into(),
        }]);
        let mut text = TextEngine::new();
        let attrs = TextAttributes::default();
        let advance = text.advance("M", &attrs).max(1.0);
        model.ensure_layout(&mut text, advance * 4.0, &attrs, advance);
        assert!(model.visual.len() >= 3, "{:?}", model.visual.len());
    }
}
