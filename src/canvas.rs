pub struct CrayonCanvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>, // RGBA8, white = paper shows through (multiply)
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
}
