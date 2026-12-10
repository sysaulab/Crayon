//! Text rendering with an embedded variable font (`Noto Sans Mono`).
//!
//! Glyph masks are rasterized with `swash`, cached by character and quantized
//! style, then alpha-blended directly into the active [`CrayonCanvas`].
//! Terminal cursor state lives on [`crate::page::PageManager`] so it survives
//! `clear()` (which only resets the cursor) and double-buffer flips.

use std::collections::HashMap;
use std::rc::Rc;

use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Angle, Transform};
use swash::{CacheKey, FontRef, GlyphId};

use crate::canvas::CrayonCanvas;
use crate::config;

static FONT_BYTES: &[u8] = include_bytes!("../assets/NotoSansMono-VariableFont_wdth,wght.ttf");

/// Styling for one text run.
#[derive(Clone, Debug, PartialEq)]
pub struct TextAttributes {
    /// Font size in pixels per em.
    pub size: f32,
    /// Variable font `wght` axis.
    pub weight: f32,
    /// Variable font `wdth` axis.
    pub width: f32,
    /// Synthetic oblique slant.
    pub italic: bool,
    /// Draw a rule below the baseline.
    pub underline: bool,
    /// Multiplier applied to the font's natural line height.
    pub line_height: f32,
    /// Extra pixels between glyphs.
    pub letter_spacing: f32,
}

impl Default for TextAttributes {
    fn default() -> Self {
        Self {
            size: config::TEXT_DEFAULT_SIZE,
            weight: config::TEXT_DEFAULT_WEIGHT,
            width: config::TEXT_DEFAULT_WIDTH,
            italic: false,
            underline: false,
            line_height: config::TEXT_DEFAULT_LINE_HEIGHT,
            letter_spacing: config::TEXT_DEFAULT_LETTER_SPACING,
        }
    }
}

impl TextAttributes {
    /// Clamp every numeric field into the supported range.
    pub fn clamp(&mut self) {
        if !self.size.is_finite() {
            self.size = config::TEXT_DEFAULT_SIZE;
        }
        if !self.weight.is_finite() {
            self.weight = config::TEXT_DEFAULT_WEIGHT;
        }
        if !self.width.is_finite() {
            self.width = config::TEXT_DEFAULT_WIDTH;
        }
        if !self.line_height.is_finite() {
            self.line_height = config::TEXT_DEFAULT_LINE_HEIGHT;
        }
        if !self.letter_spacing.is_finite() {
            self.letter_spacing = config::TEXT_DEFAULT_LETTER_SPACING;
        }
        self.size = self
            .size
            .clamp(config::TEXT_MIN_SIZE, config::TEXT_MAX_SIZE);
        self.weight = self
            .weight
            .clamp(config::TEXT_MIN_WEIGHT, config::TEXT_MAX_WEIGHT);
        self.width = self
            .width
            .clamp(config::TEXT_MIN_WIDTH, config::TEXT_MAX_WIDTH);
        self.line_height = self
            .line_height
            .clamp(config::TEXT_MIN_LINE_HEIGHT, config::TEXT_MAX_LINE_HEIGHT);
        self.letter_spacing = self.letter_spacing.clamp(
            config::TEXT_MIN_LETTER_SPACING,
            config::TEXT_MAX_LETTER_SPACING,
        );
    }

    pub fn clamped(mut self) -> Self {
        self.clamp();
        self
    }
}

/// Persistent terminal cursor / default style for a page.
#[derive(Clone, Debug)]
pub struct TextState {
    pub cursor_x: f32,
    pub cursor_y: f32,
    /// Left margin restored by newline / println.
    pub line_x: f32,
    pub margin_x: f32,
    pub margin_y: f32,
    pub defaults: TextAttributes,
    /// `None` means "inherit the active pen color".
    pub default_color: Option<[u8; 3]>,
}

impl Default for TextState {
    fn default() -> Self {
        Self::new()
    }
}

impl TextState {
    pub fn new() -> Self {
        let margin_x = config::TEXT_MARGIN_X;
        let margin_y = config::TEXT_MARGIN_Y;
        Self {
            cursor_x: margin_x,
            cursor_y: margin_y,
            line_x: margin_x,
            margin_x,
            margin_y,
            defaults: TextAttributes::default(),
            default_color: None,
        }
    }

    /// Called by `clear()`: move back to the top-left margin but keep styling.
    pub fn reset_cursor(&mut self) {
        self.cursor_x = self.margin_x;
        self.cursor_y = self.margin_y;
        self.line_x = self.margin_x;
    }

    /// Called by `canvas.reset` / `text.reset`: restore style and cursor.
    pub fn reset_to_defaults(&mut self) {
        self.defaults = TextAttributes::default();
        self.default_color = None;
        self.reset_cursor();
    }

    pub fn set_at(&mut self, x: f32, y: f32) {
        self.cursor_x = x;
        self.cursor_y = y;
        self.line_x = x;
    }
}

/// Font metrics scaled for a particular style.
#[derive(Clone, Copy, Debug)]
pub struct LineMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub leading: f32,
}

impl LineMetrics {
    pub fn height(&self, line_height: f32) -> f32 {
        (self.ascent + self.descent + self.leading) * line_height
    }
}

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
struct GlyphKey {
    ch: char,
    size_tenths: u16,
    weight_int: u16,
    width_tenths: u16,
    italic: bool,
}

impl GlyphKey {
    fn new(ch: char, attrs: &TextAttributes) -> Self {
        Self {
            ch,
            size_tenths: (attrs.size * 10.0).round().clamp(0.0, u16::MAX as f32) as u16,
            weight_int: attrs.weight.round().clamp(0.0, u16::MAX as f32) as u16,
            width_tenths: (attrs.width * 10.0).round().clamp(0.0, u16::MAX as f32) as u16,
            italic: attrs.italic,
        }
    }

    /// Quantized style used to rasterize the glyph.
    fn attrs(&self) -> QuantizedStyle {
        QuantizedStyle {
            size: self.size_tenths as f32 / 10.0,
            weight: self.weight_int as f32,
            width: self.width_tenths as f32 / 10.0,
            italic: self.italic,
        }
    }
}

#[derive(Clone, Copy)]
struct QuantizedStyle {
    size: f32,
    weight: f32,
    width: f32,
    italic: bool,
}

struct CachedGlyph {
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    advance_x: f32,
    alpha: Vec<u8>,
}

/// Rasterizer + glyph cache shared by all text calls.
pub struct TextEngine {
    font_data: &'static [u8],
    font_offset: u32,
    font_key: CacheKey,
    scale_cx: ScaleContext,
    cache: HashMap<GlyphKey, Rc<CachedGlyph>>,
}

impl TextEngine {
    pub fn new() -> Self {
        let font = FontRef::from_index(FONT_BYTES, 0)
            .expect("embedded NotoSansMono variable font is valid");
        Self {
            font_data: font.data,
            font_offset: font.offset,
            font_key: font.key,
            scale_cx: ScaleContext::new(),
            cache: HashMap::new(),
        }
    }

    /// A font handle with a caller-chosen (usually short) lifetime over the
    /// embedded bytes. The cache key is stable so `ScaleContext` reuses it.
    fn font<'a>(&self) -> FontRef<'a> {
        FontRef {
            data: self.font_data,
            offset: self.font_offset,
            key: self.font_key,
        }
    }

    fn normalized_coords(font: &FontRef<'_>, attrs: &TextAttributes) -> Vec<i16> {
        font.variations()
            .normalized_coords([("wght", attrs.weight), ("wdth", attrs.width)])
            .collect()
    }

    pub fn line_metrics(&self, attrs: &TextAttributes) -> LineMetrics {
        let attrs = attrs.clone().clamped();
        let font = self.font();
        let coords = Self::normalized_coords(&font, &attrs);
        let m = font.metrics(&coords).scale(attrs.size);
        LineMetrics {
            ascent: m.ascent,
            descent: m.descent,
            leading: m.leading,
        }
    }

    pub fn line_step(&self, attrs: &TextAttributes) -> f32 {
        let attrs = attrs.clone().clamped();
        self.line_metrics(&attrs).height(attrs.line_height)
    }

    fn rasterize(&mut self, key: GlyphKey) -> CachedGlyph {
        let style = key.attrs();
        let font = self.font();
        let attrs = TextAttributes {
            size: style.size,
            weight: style.weight,
            width: style.width,
            italic: style.italic,
            ..TextAttributes::default()
        };
        let coords = Self::normalized_coords(&font, &attrs);
        let glyph_id: GlyphId = font.charmap().map(key.ch);
        let advance_x = font
            .glyph_metrics(&coords)
            .scale(style.size)
            .advance_width(glyph_id);

        let mut scaler = self
            .scale_cx
            .builder(font)
            .size(style.size)
            .hint(true)
            .variations([("wght", style.weight), ("wdth", style.width)])
            .build();

        let sources = [Source::Outline];
        let mut render = Render::new(&sources);
        if style.italic {
            render.transform(Some(Transform::skew(
                Angle::from_degrees(config::TEXT_ITALIC_SKEW_DEGREES),
                Angle::ZERO,
            )));
        }

        match render.render(&mut scaler, glyph_id) {
            Some(image) => {
                let p = image.placement;
                CachedGlyph {
                    width: p.width,
                    height: p.height,
                    left: p.left,
                    top: p.top,
                    advance_x,
                    alpha: image.data,
                }
            }
            None => CachedGlyph {
                width: 0,
                height: 0,
                left: 0,
                top: 0,
                advance_x,
                alpha: Vec::new(),
            },
        }
    }

    fn glyph(&mut self, key: GlyphKey) -> Rc<CachedGlyph> {
        if let Some(g) = self.cache.get(&key) {
            return g.clone();
        }
        let glyph = Rc::new(self.rasterize(key));
        if self.cache.len() >= config::TEXT_GLYPH_CACHE_MAX {
            self.cache.clear();
        }
        self.cache.insert(key, glyph.clone());
        glyph
    }

    fn blit(
        canvas: &mut CrayonCanvas,
        glyph: &CachedGlyph,
        dst_x: i32,
        dst_y: i32,
        color: [u8; 3],
        clip: Option<(i32, i32, i32, i32)>,
    ) {
        if glyph.width == 0 || glyph.height == 0 {
            return;
        }
        let cw = canvas.width as i32;
        let ch = canvas.height as i32;

        // Clip the glyph rectangle up front. This keeps text drawn far outside
        // the canvas (or the console input clip) cheap, and avoids i32 overflow
        // when a cursor has grown to an extreme value.
        let gw = glyph.width as i32;
        let gh = glyph.height as i32;
        let mut x0 = dst_x.max(0);
        let mut y0 = dst_y.max(0);
        let mut x1 = dst_x.saturating_add(gw).min(cw);
        let mut y1 = dst_y.saturating_add(gh).min(ch);
        if let Some((cx0, cy0, cx1, cy1)) = clip {
            x0 = x0.max(cx0);
            y0 = y0.max(cy0);
            x1 = x1.min(cx1);
            y1 = y1.min(cy1);
        }
        if x0 >= x1 || y0 >= y1 {
            return;
        }

        for py in y0..y1 {
            let row = (py as i64 - dst_y as i64) as u32;
            for px in x0..x1 {
                let col = (px as i64 - dst_x as i64) as u32;
                let idx = (row * glyph.width + col) as usize;
                let cov = glyph.alpha[idx] as u32;
                if cov == 0 {
                    continue;
                }
                let inv = 255 - cov;
                let i = ((py as u32 * canvas.width + px as u32) * 4) as usize;
                canvas.pixels[i] =
                    ((canvas.pixels[i] as u32 * inv + color[0] as u32 * cov) / 255) as u8;
                canvas.pixels[i + 1] =
                    ((canvas.pixels[i + 1] as u32 * inv + color[1] as u32 * cov) / 255) as u8;
                canvas.pixels[i + 2] =
                    ((canvas.pixels[i + 2] as u32 * inv + color[2] as u32 * cov) / 255) as u8;
                canvas.pixels[i + 3] = 255;
            }
        }
    }

    fn fill_rect(
        canvas: &mut CrayonCanvas,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: [u8; 3],
        clip: Option<(i32, i32, i32, i32)>,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (mut x0, mut y0) = (x.max(0), y.max(0));
        let (mut x1, mut y1) = (
            x.saturating_add(w).min(canvas.width as i32),
            y.saturating_add(h).min(canvas.height as i32),
        );
        if let Some((cx0, cy0, cx1, cy1)) = clip {
            x0 = x0.max(cx0);
            y0 = y0.max(cy0);
            x1 = x1.min(cx1);
            y1 = y1.min(cy1);
        }
        for py in y0..y1 {
            for px in x0..x1 {
                let i = ((py as u32 * canvas.width + px as u32) * 4) as usize;
                canvas.pixels[i] = color[0];
                canvas.pixels[i + 1] = color[1];
                canvas.pixels[i + 2] = color[2];
                canvas.pixels[i + 3] = 255;
            }
        }
    }

    /// Draw one line (no newlines) and return the pen X after the run.
    #[allow(clippy::too_many_arguments)] // style, position, color, and clip
    fn draw_run_impl(
        &mut self,
        canvas: &mut CrayonCanvas,
        text: &str,
        x: f32,
        y: f32,
        attrs: &TextAttributes,
        color: [u8; 3],
        clip: Option<(i32, i32, i32, i32)>,
    ) -> f32 {
        let attrs = attrs.clone().clamped();
        let baseline = y + self.line_metrics(&attrs).ascent;
        let start_x = x;
        let mut pen_x = x;

        for ch in text.chars() {
            if ch == '\n' {
                break;
            }
            let key = GlyphKey::new(ch, &attrs);
            let glyph = self.glyph(key);
            let dst_x = (pen_x + glyph.left as f32).round() as i32;
            let dst_y = (baseline - glyph.top as f32).round() as i32;
            Self::blit(canvas, &glyph, dst_x, dst_y, color, clip);
            pen_x += glyph.advance_x + attrs.letter_spacing;
        }

        if attrs.underline && pen_x > start_x {
            let thickness = if attrs.size >= 20.0 { 2 } else { 1 };
            let uy = (baseline + config::TEXT_UNDERLINE_OFFSET).round() as i32;
            Self::fill_rect(
                canvas,
                start_x.round() as i32,
                uy,
                (pen_x - start_x).round() as i32,
                thickness,
                color,
                clip,
            );
        }
        pen_x
    }

    /// Draw one line without clipping.
    pub fn draw_run(
        &mut self,
        canvas: &mut CrayonCanvas,
        text: &str,
        x: f32,
        y: f32,
        attrs: &TextAttributes,
        color: [u8; 3],
    ) -> f32 {
        self.draw_run_impl(canvas, text, x, y, attrs, color, None)
    }

    /// Draw text (including embedded newlines) clipped to a pixel rectangle.
    #[allow(clippy::too_many_arguments)] // style, position, color, and clip
    pub fn draw_clipped(
        &mut self,
        canvas: &mut CrayonCanvas,
        text: &str,
        x: f32,
        y: f32,
        attrs: &TextAttributes,
        color: [u8; 3],
        clip: (i32, i32, i32, i32),
    ) -> f32 {
        let attrs = attrs.clone().clamped();
        let step = self.line_step(&attrs);
        let mut line_y = y;
        let mut end = x;
        for line in text.split('\n') {
            end = self.draw_run_impl(canvas, line, x, line_y, &attrs, color, Some(clip));
            line_y += step;
        }
        end
    }

    fn run_width(&mut self, text: &str, attrs: &TextAttributes) -> f32 {
        let mut width = 0.0;
        for ch in text.chars() {
            if ch == '\n' {
                break;
            }
            let key = GlyphKey::new(ch, attrs);
            width += self.glyph(key).advance_x + attrs.letter_spacing;
        }
        width
    }

    /// Terminal-style print: draws from the current cursor and advances it,
    /// handling embedded newlines.
    pub fn print(
        &mut self,
        state: &mut TextState,
        canvas: &mut CrayonCanvas,
        text: &str,
        attrs: &TextAttributes,
        color: [u8; 3],
    ) {
        let attrs = attrs.clone().clamped();
        let step = self.line_step(&attrs);
        let mut first = true;
        for line in text.split('\n') {
            if !first {
                state.cursor_x = state.line_x;
                state.cursor_y += step;
            }
            first = false;
            state.cursor_x =
                self.draw_run(canvas, line, state.cursor_x, state.cursor_y, &attrs, color);
        }
    }

    /// Print then move to the next line.
    pub fn println(
        &mut self,
        state: &mut TextState,
        canvas: &mut CrayonCanvas,
        text: &str,
        attrs: &TextAttributes,
        color: [u8; 3],
    ) {
        let attrs = attrs.clone().clamped();
        self.print(state, canvas, text, &attrs, color);
        state.cursor_x = state.line_x;
        state.cursor_y += self.line_step(&attrs);
    }

    /// Draw at explicit coordinates without touching the cursor.
    pub fn draw(
        &mut self,
        canvas: &mut CrayonCanvas,
        text: &str,
        x: f32,
        y: f32,
        attrs: &TextAttributes,
        color: [u8; 3],
    ) {
        let attrs = attrs.clone().clamped();
        let step = self.line_step(&attrs);
        let mut line_y = y;
        for line in text.split('\n') {
            self.draw_run(canvas, line, x, line_y, &attrs, color);
            line_y += step;
        }
    }

    pub fn newline(&self, state: &mut TextState, attrs: &TextAttributes, count: f32) {
        state.cursor_x = state.line_x;
        state.cursor_y += self.line_step(attrs) * count;
    }

    /// Width/height of a run or multi-line block, in pixels.
    /// Width of a single-line run, useful for carets, selection, and wrapping.
    pub fn advance(&mut self, text: &str, attrs: &TextAttributes) -> f32 {
        let attrs = attrs.clone().clamped();
        self.run_width(text, &attrs)
    }

    pub fn measure(&mut self, text: &str, attrs: &TextAttributes) -> (f32, f32) {
        let attrs = attrs.clone().clamped();
        let step = self.line_step(&attrs);
        let mut width: f32 = 0.0;
        let mut lines = 0u32;
        for line in text.split('\n') {
            lines += 1;
            width = width.max(self.run_width(line, &attrs));
        }
        (width, lines as f32 * step)
    }

    #[cfg(test)]
    fn cache_len(&self) -> usize {
        self.cache.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_attrs(size: f32) -> TextAttributes {
        TextAttributes {
            size,
            ..TextAttributes::default()
        }
    }

    fn ink_count(canvas: &CrayonCanvas) -> usize {
        canvas
            .pixels
            .chunks_exact(4)
            .filter(|p| p[0] != 255 || p[1] != 255 || p[2] != 255)
            .count()
    }

    #[test]
    fn embedded_font_has_weight_and_width_axes() {
        let engine = TextEngine::new();
        let font = engine.font();
        let mut tags = Vec::new();
        for v in font.variations() {
            tags.push(String::from_utf8_lossy(&v.tag().to_be_bytes()).to_string());
        }
        assert!(tags.iter().any(|t| t == "wght"), "axes: {tags:?}");
        assert!(tags.iter().any(|t| t == "wdth"), "axes: {tags:?}");
    }

    #[test]
    fn glyph_placement_sits_above_the_baseline() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(40.0);
        let glyph = engine.glyph(GlyphKey::new('A', &attrs));
        assert!(glyph.height > 0);
        assert!(glyph.top > 0, "top={}", glyph.top);
        assert!(glyph.advance_x > 0.0);
    }

    #[test]
    fn draw_produces_ink_and_clips_safely() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(32.0);
        let mut canvas = CrayonCanvas::new(240, 100);
        engine.draw_run(&mut canvas, "Hello", 10.0, 10.0, &attrs, [0, 0, 0]);
        assert!(ink_count(&canvas) > 50, "no visible ink");
        let mut clipped = CrayonCanvas::new(80, 40);
        engine.draw_run(&mut clipped, "Hello", -20.0, -20.0, &attrs, [0, 0, 0]);
        // It must not panic; some portion of the run may still be visible.
        assert!(clipped.width == 80 && clipped.height == 40);
    }

    #[test]
    fn variable_axes_change_glyph_masks() {
        let mut engine = TextEngine::new();
        let light = TextAttributes {
            weight: 100.0,
            ..test_attrs(48.0)
        };
        let heavy = TextAttributes {
            weight: 900.0,
            ..test_attrs(48.0)
        };
        let a = engine.glyph(GlyphKey::new('M', &light));
        let b = engine.glyph(GlyphKey::new('M', &heavy));
        assert!(
            a.alpha != b.alpha || a.width != b.width || a.height != b.height,
            "weight axis did not change the glyph"
        );

        let condensed = TextAttributes {
            width: 62.5,
            ..test_attrs(48.0)
        };
        let wide = TextAttributes {
            width: 100.0,
            ..test_attrs(48.0)
        };
        let c = engine.glyph(GlyphKey::new('M', &condensed));
        let d = engine.glyph(GlyphKey::new('M', &wide));
        assert!(
            c.alpha != d.alpha || c.width != d.width || c.height != d.height,
            "width axis did not change the glyph"
        );
    }

    #[test]
    fn glyph_cache_is_reused() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(20.0);
        let key = GlyphKey::new('Q', &attrs);
        let a = engine.glyph(key);
        let len = engine.cache_len();
        let b = engine.glyph(key);
        assert!(Rc::ptr_eq(&a, &b));
        assert_eq!(engine.cache_len(), len);
    }

    #[test]
    fn measure_and_terminal_cursor_follow_line_height() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(20.0);
        let step = engine.line_step(&attrs);
        let (w1, h1) = engine.measure("ABC", &attrs);
        let (w2, h2) = engine.measure("ABC\nDEF", &attrs);
        assert!(w1 > 0.0 && w2 >= w1);
        assert!((h1 - step).abs() < 0.01);
        assert!((h2 - step * 2.0).abs() < 0.01);

        let mut state = TextState::new();
        let mut canvas = CrayonCanvas::new(300, 120);
        engine.println(&mut state, &mut canvas, "Hi", &attrs, [0, 0, 0]);
        assert!((state.cursor_x - state.line_x).abs() < 0.01);
        assert!((state.cursor_y - (state.margin_y + step)).abs() < 0.01);
        let before = (state.cursor_x, state.cursor_y);
        engine.draw(&mut canvas, "HUD", 50.0, 50.0, &attrs, [0, 0, 0]);
        assert_eq!((state.cursor_x, state.cursor_y), before);
    }

    #[test]
    fn underline_draws_below_the_baseline() {
        let mut engine = TextEngine::new();
        let attrs = TextAttributes {
            underline: true,
            ..test_attrs(24.0)
        };
        let mut canvas = CrayonCanvas::new(200, 100);
        engine.draw_run(&mut canvas, "Hi", 10.0, 10.0, &attrs, [0, 0, 0]);
        let baseline = 10.0 + engine.line_metrics(&attrs).ascent;
        let y = (baseline + config::TEXT_UNDERLINE_OFFSET).round() as u32;
        let mut found = false;
        for x in 10..80 {
            let i = ((y * canvas.width + x) * 4) as usize;
            if canvas.pixels[i] < 255 {
                found = true;
                break;
            }
        }
        assert!(found, "underline not found at y={y}");
    }
}

#[cfg(test)]
mod clip_tests {
    use super::*;

    #[test]
    fn clipped_draw_does_not_paint_outside_the_clip() {
        let mut text = TextEngine::new();
        let mut canvas = CrayonCanvas::new(220, 48);
        let attrs = TextAttributes::default();
        let clip = (60, 0, 140, 48);
        text.draw_clipped(
            &mut canvas,
            "MMMMMMMMMMMMMMMMMMMM",
            -20.0,
            4.0,
            &attrs,
            [0, 0, 0],
            clip,
        );

        let mut inside = 0;
        for y in 0..48u32 {
            for x in 0..220u32 {
                let i = ((y * canvas.width + x) * 4) as usize;
                let ink = canvas.pixels[i] != 255;
                if (60..140).contains(&x) {
                    if ink {
                        inside += 1;
                    }
                } else {
                    assert!(!ink, "ink at {x},{y} outside clip");
                }
            }
        }
        assert!(inside > 0, "clipped draw produced no ink");
    }
}
