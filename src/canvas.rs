pub struct CrayonCanvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>, // RGBA8, white = paper shows through (multiply)
}

/// One image composite into the crayon canvas. Source pixels are straight
/// RGBA8; `feather` is an optional one-byte-per-pixel alpha bleed mask.
pub struct ImageBlit<'a> {
    pub source: &'a [u8],
    pub source_width: u32,
    pub source_height: u32,
    pub feather: Option<&'a [u8]>,
    /// Source sub-rectangle in pixels: x, y, width, height.
    pub source_rect: (f32, f32, f32, f32),
    /// Destination rectangle in canvas pixels: x, y, width, height.
    pub destination: (f32, f32, f32, f32),
    /// Clockwise degrees around the pivot.
    pub rotation: f32,
    /// Normalized pivot inside the destination rectangle.
    pub pivot: (f32, f32),
    pub flip_x: bool,
    pub flip_y: bool,
    pub opacity: f32,
    pub tint: Option<[u8; 3]>,
}

struct ImageSample {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl CrayonCanvas {
    fn image_sample(&self, blit: &ImageBlit<'_>, x: f32, y: f32) -> ImageSample {
        let (sx, sy, sw, sh) = blit.source_rect;
        let sw = sw.max(1.0);
        let sh = sh.max(1.0);
        let x = x.clamp(0.0, sw - 1.0);
        let y = y.clamp(0.0, sh - 1.0);
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = (x0 + 1).min(sw as i32 - 1);
        let y1 = (y0 + 1).min(sh as i32 - 1);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let base_x = sx.floor() as i32;
        let base_y = sy.floor() as i32;
        let max_x = blit.source_width as i32 - 1;
        let max_y = blit.source_height as i32 - 1;

        let mut r = 0.0f32;
        let mut g = 0.0f32;
        let mut b = 0.0f32;
        let mut color_sum = 0.0f32;
        let mut alpha_sum = 0.0f32;
        for (px, py, weight) in [
            (x0, y0, (1.0 - fx) * (1.0 - fy)),
            (x1, y0, fx * (1.0 - fy)),
            (x0, y1, (1.0 - fx) * fy),
            (x1, y1, fx * fy),
        ] {
            if weight <= 0.0 {
                continue;
            }
            let sx = (base_x + px).clamp(0, max_x) as usize;
            let sy = (base_y + py).clamp(0, max_y) as usize;
            let index = (sy * blit.source_width as usize + sx) * 4;
            let source_alpha = blit.source[index + 3] as f32 / 255.0;
            let feather_alpha = blit
                .feather
                .and_then(|mask| mask.get(sy * blit.source_width as usize + sx))
                .map(|&a| a as f32 / 255.0)
                .unwrap_or(source_alpha);
            let color_weight = weight * source_alpha;
            r += blit.source[index] as f32 * color_weight;
            g += blit.source[index + 1] as f32 * color_weight;
            b += blit.source[index + 2] as f32 * color_weight;
            color_sum += color_weight;
            alpha_sum += weight * feather_alpha;
        }
        if color_sum <= 0.0001 || alpha_sum <= 0.0001 {
            return ImageSample {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
        }
        ImageSample {
            r: r / color_sum,
            g: g / color_sum,
            b: b / color_sum,
            a: alpha_sum,
        }
    }

    /// Composite one image into the canvas with source-over blending.
    /// Drawing order is the source order, so images interleave with strokes.
    pub fn blit_image(&mut self, blit: &ImageBlit<'_>) {
        if blit.source_width == 0
            || blit.source_height == 0
            || blit.destination.2 <= 0.0
            || blit.destination.3 <= 0.0
            || blit.opacity <= 0.0
        {
            return;
        }
        let (dx, dy, dw, dh) = blit.destination;
        let pivot_x = dx + dw * blit.pivot.0.clamp(0.0, 1.0);
        let pivot_y = dy + dh * blit.pivot.1.clamp(0.0, 1.0);
        let angle = -blit.rotation.to_radians();
        let (sin, cos) = angle.sin_cos();
        let corners = [(dx, dy), (dx + dw, dy), (dx, dy + dh), (dx + dw, dy + dh)];
        let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
        let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for (x, y) in corners {
            let rx = pivot_x + (x - pivot_x) * cos - (y - pivot_y) * sin;
            let ry = pivot_y + (x - pivot_x) * sin + (y - pivot_y) * cos;
            min_x = min_x.min(rx);
            min_y = min_y.min(ry);
            max_x = max_x.max(rx);
            max_y = max_y.max(ry);
        }
        let start_x = min_x.floor().max(0.0) as i32;
        let end_x = max_x.ceil().min(self.width as f32) as i32;
        let start_y = min_y.floor().max(0.0) as i32;
        let end_y = max_y.ceil().min(self.height as f32) as i32;
        if start_x >= end_x || start_y >= end_y {
            return;
        }

        for py in start_y..end_y {
            for px in start_x..end_x {
                let cx = px as f32 + 0.5;
                let cy = py as f32 + 0.5;
                let rx = pivot_x + (cx - pivot_x) * cos - (cy - pivot_y) * sin;
                let ry = pivot_y + (cx - pivot_x) * sin + (cy - pivot_y) * cos;
                let u = (rx - dx) / dw;
                let v = (ry - dy) / dh;
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let u = if blit.flip_x { 1.0 - u } else { u };
                let v = if blit.flip_y { 1.0 - v } else { v };
                let (sx, sy, sw, sh) = blit.source_rect;
                let sample = self.image_sample(blit, sx + u * sw - 0.5, sy + v * sh - 0.5);
                if sample.a <= 0.0 {
                    continue;
                }
                let mut r = sample.r;
                let mut g = sample.g;
                let mut b = sample.b;
                if let Some(tint) = blit.tint {
                    r *= tint[0] as f32 / 255.0;
                    g *= tint[1] as f32 / 255.0;
                    b *= tint[2] as f32 / 255.0;
                }
                let alpha = (sample.a * blit.opacity).clamp(0.0, 1.0);
                if alpha <= 0.0 {
                    continue;
                }
                let inv = 1.0 - alpha;
                let index = ((py as u32 * self.width + px as u32) * 4) as usize;
                self.pixels[index] = (r * alpha + self.pixels[index] as f32 * inv).round() as u8;
                self.pixels[index + 1] =
                    (g * alpha + self.pixels[index + 1] as f32 * inv).round() as u8;
                self.pixels[index + 2] =
                    (b * alpha + self.pixels[index + 2] as f32 * inv).round() as u8;
                self.pixels[index + 3] = 255;
            }
        }
    }
}

impl CrayonCanvas {
    pub fn new(w: u32, h: u32) -> Self {
        // Dimensions are validated at the API boundary (canvas.reset, the
        // editor page size, and the defaults). Use usize arithmetic so the
        // byte count cannot overflow as it did when this was a u32 expression.
        let len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .expect("canvas dimensions must be validated before allocation");
        Self {
            width: w,
            height: h,
            pixels: vec![255; len],
        }
    }
    pub fn clear(&mut self) {
        self.pixels.fill(255);
    }

    /// Resize the pixel grid, reusing the existing allocation when possible.
    /// The contents are unspecified; callers clear before drawing.
    pub fn resize(&mut self, w: u32, h: u32) {
        if self.width == w && self.height == h {
            return;
        }
        let len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .expect("canvas dimensions must be validated before allocation");
        self.width = w;
        self.height = h;
        self.pixels.resize(len, 255);
    }

    /// Fill an axis-aligned rectangle, clipping it to the canvas.
    pub fn fill_rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, color: [u8; 3]) {
        if w <= 0 || h <= 0 {
            return;
        }
        let cw = self.width as i32;
        let ch = self.height as i32;
        let xs = x0.max(0);
        let xe = x0.saturating_add(w).min(cw);
        let ys = y0.max(0);
        let ye = y0.saturating_add(h).min(ch);
        if xs >= xe || ys >= ye {
            return;
        }
        let row_px = (xe - xs) as usize;
        let stride = self.width as usize * 4;
        let start_col = xs as usize * 4;
        let opacity = crate::config::FILL_OPACITY.clamp(0.0, 1.0);

        if opacity >= 1.0 {
            let row_bytes = row_px * 4;
            let mut row = vec![0u8; row_bytes];
            row[0..4].copy_from_slice(&[color[0], color[1], color[2], 255]);
            let mut filled = 4usize;
            while filled < row_bytes {
                let n = (row_bytes - filled).min(filled);
                row.copy_within(0..n, filled);
                filled += n;
            }
            for yy in ys..ye {
                let start = yy as usize * stride + start_col;
                self.pixels[start..start + row_bytes].copy_from_slice(&row);
            }
        } else if opacity > 0.0 {
            let a = (opacity * 255.0).round() as u32;
            let inv = 255 - a;
            for yy in ys..ye {
                let start = yy as usize * stride + start_col;
                for px in 0..row_px {
                    let i = start + px * 4;
                    for (ch, &component) in color.iter().enumerate() {
                        self.pixels[i + ch] =
                            ((self.pixels[i + ch] as u32 * inv + component as u32 * a) / 255) as u8;
                    }
                    self.pixels[i + 3] = 255;
                }
            }
        }
    }
    pub fn stamp(&mut self, cx: i32, cy: i32, brush: &crate::brush::Brush, color: [u8; 3]) {
        self.stamp_with(cx, cy, brush, &brush.alpha, color, 1.0);
    }

    /// A stamp for filled shapes, scaled by the configured fill opacity.
    pub fn stamp_fill(&mut self, cx: i32, cy: i32, brush: &crate::brush::Brush, color: [u8; 3]) {
        let opacity = crate::config::FILL_OPACITY.clamp(0.0, 1.0);
        if opacity >= 1.0 {
            self.stamp(cx, cy, brush, color);
        } else if opacity > 0.0 {
            self.stamp_with(cx, cy, brush, &brush.alpha, color, opacity);
        }
    }

    /// A single smooth dot at the configured dot opacity.
    /// Unlike `stamp`, this does not use the faint grainy brush mask.
    pub fn stamp_solid(&mut self, cx: i32, cy: i32, brush: &crate::brush::Brush, color: [u8; 3]) {
        let r = brush.radius as f32;
        let feather = crate::config::BRUSH_FEATHER.min(r * crate::config::SOLID_FEATHER_RATIO);
        let peak = crate::config::DOT_OPACITY.clamp(0.0, 1.0) * 255.0;
        let ri = brush.radius;
        let w = self.width as i32;
        let h = self.height as i32;
        for dy in -ri..=ri {
            let py = cy + dy;
            if py < 0 || py >= h {
                continue;
            }
            for dx in -ri..=ri {
                let px = cx + dx;
                if px < 0 || px >= w {
                    continue;
                }
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                let edge = if d < r - feather {
                    1.0
                } else if d > r {
                    0.0
                } else {
                    1.0 - (d - (r - feather)) / feather
                };
                let a = (peak * edge).round() as u32;
                if a == 0 {
                    continue;
                }
                let i = ((py as u32 * self.width + px as u32) * 4) as usize;
                let inv = 255 - a;
                self.pixels[i] = ((self.pixels[i] as u32 * inv + color[0] as u32 * a) / 255) as u8;
                self.pixels[i + 1] =
                    ((self.pixels[i + 1] as u32 * inv + color[1] as u32 * a) / 255) as u8;
                self.pixels[i + 2] =
                    ((self.pixels[i + 2] as u32 * inv + color[2] as u32 * a) / 255) as u8;
                self.pixels[i + 3] = 255;
            }
        }
    }

    fn stamp_with(
        &mut self,
        cx: i32,
        cy: i32,
        brush: &crate::brush::Brush,
        alpha: &[u8],
        color: [u8; 3],
        opacity: f32,
    ) {
        let r = brush.radius;
        let size = brush.size;
        let w = self.width as i32;
        let h = self.height as i32;
        for sy in 0..size {
            let py = cy + sy as i32 - r;
            if py < 0 || py >= h {
                continue;
            }
            for sx in 0..size {
                let a = (alpha[sy * size + sx] as f32 * opacity).round() as u32;
                if a == 0 {
                    continue;
                }
                let px = cx + sx as i32 - r;
                if px < 0 || px >= w {
                    continue;
                }
                let i = ((py as u32 * self.width + px as u32) * 4) as usize;
                let inv = 255 - a;
                self.pixels[i] = ((self.pixels[i] as u32 * inv + color[0] as u32 * a) / 255) as u8;
                self.pixels[i + 1] =
                    ((self.pixels[i + 1] as u32 * inv + color[1] as u32 * a) / 255) as u8;
                self.pixels[i + 2] =
                    ((self.pixels[i + 2] as u32 * inv + color[2] as u32 * a) / 255) as u8;
                self.pixels[i + 3] = 255;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Brush;

    fn px(c: &CrayonCanvas, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * c.width + x) * 4) as usize;
        [
            c.pixels[i],
            c.pixels[i + 1],
            c.pixels[i + 2],
            c.pixels[i + 3],
        ]
    }

    #[test]
    fn a_solid_stamp_is_stronger_than_a_weak_stamp() {
        let brush = Brush::generate(4);
        let mut weak = CrayonCanvas::new(21, 21);
        let mut solid = CrayonCanvas::new(21, 21);
        weak.stamp(10, 10, &brush, [255, 0, 0]);
        solid.stamp_solid(10, 10, &brush, [255, 0, 0]);

        let w = px(&weak, 10, 10);
        let s = px(&solid, 10, 10);
        assert_eq!(s[0], 255);
        assert!(
            s[1] < w[1],
            "solid dot ({s:?}) should beat weak dot ({w:?})"
        );
        assert!(s[1] < 120, "solid dot should be visibly opaque, got {s:?}");
        assert_eq!(px(&solid, 15, 10), [255, 255, 255, 255], "outside the dot");
        assert!(s[3] == 255 && w[3] == 255);
    }

    #[test]
    fn resize_updates_dimensions_and_buffer_length() {
        let mut c = CrayonCanvas::new(10, 5);
        c.resize(7, 9);
        assert_eq!((c.width, c.height), (7, 9));
        assert_eq!(c.pixels.len(), 7 * 9 * 4);
        let capacity = c.pixels.capacity();
        c.resize(7, 9);
        assert_eq!(c.pixels.capacity(), capacity, "same size is a no-op");
    }

    #[test]
    fn image_blit_preserves_source_order_and_alpha() {
        let source = vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 128];
        let mut c = CrayonCanvas::new(2, 2);
        c.blit_image(&ImageBlit {
            source: &source,
            source_width: 2,
            source_height: 2,
            feather: None,
            source_rect: (0.0, 0.0, 2.0, 2.0),
            destination: (0.0, 0.0, 2.0, 2.0),
            rotation: 0.0,
            pivot: (0.5, 0.5),
            flip_x: false,
            flip_y: false,
            opacity: 1.0,
            tint: None,
        });
        assert_eq!(px(&c, 0, 0), [255, 0, 0, 255]);
        assert_eq!(px(&c, 1, 0), [0, 255, 0, 255]);
        assert_eq!(px(&c, 0, 1), [0, 0, 255, 255]);
        assert_eq!(px(&c, 1, 1), [127, 127, 127, 255]);
    }

    #[test]
    fn image_blit_is_clipped_and_tinted() {
        let source = vec![255, 255, 255, 255];
        let mut c = CrayonCanvas::new(3, 3);
        c.blit_image(&ImageBlit {
            source: &source,
            source_width: 1,
            source_height: 1,
            feather: None,
            source_rect: (0.0, 0.0, 1.0, 1.0),
            destination: (-1.0, -1.0, 2.0, 2.0),
            rotation: 0.0,
            pivot: (0.5, 0.5),
            flip_x: false,
            flip_y: false,
            opacity: 1.0,
            tint: Some([255, 0, 0]),
        });
        assert_eq!(px(&c, 0, 0), [255, 0, 0, 255]);
        assert_eq!(px(&c, 1, 1), [255, 255, 255, 255]);
    }
}
