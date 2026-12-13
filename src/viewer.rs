//! A minimal scrollable plain-text viewer window (Windows), used to show the
//! built-in Manual and Lua API reference in-app.

use std::rc::Rc;
use std::sync::Arc;

use winit::event::{ElementState, KeyEvent, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::window::Window;

use crate::canvas::CrayonCanvas;
use crate::render::{
    build_bind_group, create_texture, page_viewport, quad_vertex_bytes, GpuContext, PaperPipeline,
};
use crate::text::{TextAttributes, TextEngine};

const QUAD_COUNT: u32 = 6;

pub struct Viewer {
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
    scroll: f32,
    lines: Vec<String>,
}

impl Viewer {
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Rc<GpuContext>,
        title: &str,
        source: &str,
    ) -> Option<Self> {
        let window = event_loop
            .create_window(
                winit::window::WindowAttributes::default()
                    .with_title(title)
                    .with_inner_size(winit::dpi::LogicalSize::new(760.0, 560.0)),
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
            label: Some("viewer uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform_buffer, 0, &[0u8; 32]);

        let quad_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewer quad"),
            size: (QUAD_COUNT * 16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&quad_buffer, 0, &quad_vertex_bytes());

        let pipeline = gpu.pipeline(&device, format);

        let (w, h) = (config.width.max(1), config.height.max(1));
        let white = vec![255u8; (w * h * 4) as usize];
        let paper_texture = create_texture(&device, &queue, w, h, &white, "viewer paper");
        let ink_texture = create_texture(&device, &queue, w, h, &white, "viewer ink");
        let bind_group = build_bind_group(
            &device,
            &pipeline.bind_group_layout,
            &paper_texture,
            &ink_texture,
            &sampler,
            &uniform_buffer,
        );

        let mut viewer = Self {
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
            scroll: 0.0,
            lines: source.lines().map(str::to_string).collect(),
        };
        viewer.redraw_text();
        viewer.window.request_redraw();
        Some(viewer)
    }

    pub fn window_id(&self) -> winit::window::WindowId {
        self.window.id()
    }

    fn line_step(&self) -> f32 {
        self.text.line_step(&TextAttributes::default())
    }

    fn max_scroll(&self) -> f32 {
        (self.lines.len() as f32 * self.line_step() - self.canvas.height as f32).max(0.0)
    }

    fn redraw_text(&mut self) {
        self.canvas.clear();
        let attrs = TextAttributes::default();
        let step = self.line_step();
        let margin = 16.0;
        let mut y = margin - self.scroll;
        for line in &self.lines {
            if y > self.canvas.height as f32 {
                break;
            }
            if y + step > 0.0 {
                self.text
                    .draw(&mut self.canvas, line, margin, y, &attrs, [30, 30, 30]);
            }
            y += step;
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(1);
        let h = h.max(1);
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.canvas = CrayonCanvas::new(w, h);
        let white = vec![255u8; (w * h * 4) as usize];
        self.paper_texture =
            create_texture(&self.device, &self.queue, w, h, &white, "viewer paper");
        self.ink_texture = create_texture(&self.device, &self.queue, w, h, &white, "viewer ink");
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
                label: Some("viewer pass"),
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

    /// Handle a window event; returns `true` when the viewer should close.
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
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y * 40.0,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                self.scroll = (self.scroll - dy).clamp(0.0, self.max_scroll());
                self.redraw_text();
                self.window.request_redraw();
                false
            }
            WindowEvent::Resized(size) => {
                self.resize(size.width, size.height);
                self.redraw_text();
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
