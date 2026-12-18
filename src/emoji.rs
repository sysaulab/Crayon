//! Color emoji support built on the embedded Noto Color Emoji font.
//!
//! swash (used by the main text pipeline) only understands COLR version 0 and
//! ignores the SVG table, while the bundled Noto Color Emoji font is COLRv1.
//! This module walks the COLRv1 paint graph with `skrifa` and rasterizes it
//! with `tiny-skia`, producing premultiplied RGBA bitmaps that the text engine
//! can blend into a [`crate::canvas::CrayonCanvas`].

use std::collections::HashMap;
use std::rc::Rc;

use skrifa::color::{
    Brush, ColorGlyphFormat, ColorPainter, ColorStop, CompositeMode, Extend,
    Transform as ColrTransform,
};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::TableProvider;
use skrifa::{FontRef as SkFontRef, GlyphId as SkGlyphId, MetadataProvider};
use swash::shape::ShapeContext;
use swash::text::cluster::{CharCluster, Parser, Token};
use swash::text::Script;
use swash::{CacheKey, FontRef as SwashFontRef};
use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pixmap, PixmapPaint, Point, RadialGradient, Rect, Shader, SpreadMode, Transform as TsTransform,
};

use crate::config;

static EMOJI_FONT_BYTES: &[u8] = include_bytes!("../assets/NotoColorEmoji-Regular.ttf");

/// Cache key for one rasterized color glyph.
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub(crate) struct ColorGlyphKey {
    pub glyph_id: u16,
    pub size_tenths: u16,
    pub italic: bool,
}

/// One shaped glyph in an emoji run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShapedGlyph {
    pub glyph_id: u16,
    pub x: f32,
    pub y: f32,
    pub advance: f32,
}

/// A shaped emoji cluster (one or more glyphs).
#[derive(Clone, Debug, Default)]
pub(crate) struct ShapedEmojiRun {
    pub glyphs: Vec<ShapedGlyph>,
    pub advance: f32,
}

/// A rasterized color glyph.
pub(crate) struct ColorBitmap {
    pub width: u32,
    pub height: u32,
    /// Pixels from the pen origin to the bitmap's left edge.
    pub left: i32,
    /// Distance from the baseline up to the bitmap's top edge.
    pub top: i32,
    /// Premultiplied RGBA8, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// Embedded color-emoji font plus its rasterizer state.
pub(crate) struct EmojiEngine {
    swash_data: &'static [u8],
    swash_offset: u32,
    swash_key: CacheKey,
    font: SkFontRef<'static>,
    upem: f32,
    palette: Vec<[u8; 4]>,
    paths: HashMap<u16, Rc<Path>>,
    shape_cx: ShapeContext,
}

impl EmojiEngine {
    pub(crate) fn new() -> Option<Self> {
        let swash_font = SwashFontRef::from_index(EMOJI_FONT_BYTES, 0)?;
        let font = SkFontRef::new(EMOJI_FONT_BYTES).ok()?;
        let upem = font.head().ok()?.units_per_em() as f32;
        if !upem.is_finite() || upem <= 0.0 {
            return None;
        }
        let palette = font
            .color_palettes()
            .get(0)
            .map(|palette| {
                palette
                    .colors()
                    .iter()
                    .map(|c| [c.red, c.green, c.blue, c.alpha])
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            swash_data: swash_font.data,
            swash_offset: swash_font.offset,
            swash_key: swash_font.key,
            font,
            upem,
            palette,
            paths: HashMap::new(),
            shape_cx: ShapeContext::new(),
        })
    }

    fn swash_font<'a>(&self) -> SwashFontRef<'a> {
        SwashFontRef {
            data: self.swash_data,
            offset: self.swash_offset,
            key: self.swash_key,
        }
    }

    /// The color glyph for `ch`, if the font maps it to a COLRv1 glyph.
    pub(crate) fn glyph_for(&self, ch: char) -> Option<u16> {
        let glyph = self.swash_font().charmap().map(ch);
        if glyph == 0 {
            return None;
        }
        self.font
            .color_glyphs()
            .get_with_format(SkGlyphId::new(glyph as u32), ColorGlyphFormat::ColrV1)?;
        Some(glyph)
    }

    pub(crate) fn advance(&self, glyph_id: u16, size: f32) -> f32 {
        let font = self.swash_font();
        font.glyph_metrics(&[]).scale(size).advance_width(glyph_id)
    }

    /// Shape one emoji unit (FE0E/FE0F already meaningful to the caller).
    pub(crate) fn shape(&mut self, text: &str, size: f32) -> ShapedEmojiRun {
        let filtered: String = text
            .chars()
            .filter(|ch| *ch != '\u{FE0E}' && *ch != '\u{FE0F}')
            .collect();
        if filtered.is_empty() || !size.is_finite() || size <= 0.0 {
            return ShapedEmojiRun::default();
        }

        let font = self.swash_font();
        let mut shaper = self.shape_cx.builder(font).size(size).build();
        let tokens: Vec<Token> = filtered
            .char_indices()
            .map(|(offset, ch)| Token {
                ch,
                offset: offset as u32,
                len: ch.len_utf8() as u8,
                info: ch.into(),
                data: 0,
            })
            .collect();
        let mut parser = Parser::new(Script::Latin, tokens.iter().copied());
        let mut cluster = CharCluster::new();
        let charmap = font.charmap();
        while parser.next(&mut cluster) {
            cluster.map(|ch| charmap.map(ch));
            shaper.add_cluster(&cluster);
        }

        let mut glyphs = Vec::new();
        shaper.shape_with(|glyph_cluster| {
            for glyph in glyph_cluster.glyphs {
                if glyph.id != 0 {
                    glyphs.push(ShapedGlyph {
                        glyph_id: glyph.id,
                        x: glyph.x,
                        y: glyph.y,
                        advance: glyph.advance,
                    });
                }
            }
        });

        if glyphs.is_empty() {
            if let Some(ch) = filtered.chars().find(|ch| self.glyph_for(*ch).is_some()) {
                if let Some(glyph_id) = self.glyph_for(ch) {
                    glyphs.push(ShapedGlyph {
                        glyph_id,
                        x: 0.0,
                        y: 0.0,
                        advance: self.advance(glyph_id, size),
                    });
                }
            }
        }

        let advance = glyphs.iter().map(|glyph| glyph.advance).sum();
        ShapedEmojiRun { glyphs, advance }
    }

    pub(crate) fn rasterize(
        &mut self,
        glyph_id: u16,
        size: f32,
        italic: bool,
    ) -> Option<ColorBitmap> {
        if !size.is_finite() || size <= 0.0 {
            return None;
        }
        let sk_glyph = SkGlyphId::new(glyph_id as u32);
        let color_glyph = self
            .font
            .color_glyphs()
            .get_with_format(sk_glyph, ColorGlyphFormat::ColrV1)?;
        let bbox = color_glyph.bounding_box(LocationRef::default(), Size::new(size))?;
        if !bbox.x_min.is_finite()
            || !bbox.y_min.is_finite()
            || !bbox.x_max.is_finite()
            || !bbox.y_max.is_finite()
        {
            return None;
        }

        let pad = config::EMOJI_RASTER_PADDING;
        let angle = config::TEXT_ITALIC_SKEW_DEGREES.to_radians();
        let skew = if italic { angle.tan() } else { 0.0 };
        let corners = [
            bbox.x_min + skew * bbox.y_min,
            bbox.x_min + skew * bbox.y_max,
            bbox.x_max + skew * bbox.y_min,
            bbox.x_max + skew * bbox.y_max,
        ];
        let min_x = corners.iter().copied().fold(f32::INFINITY, f32::min);
        let max_x = corners.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if !min_x.is_finite() || !max_x.is_finite() {
            return None;
        }

        let left = min_x.floor() as i32 - pad;
        let right = max_x.ceil() as i32 + pad;
        let top = bbox.y_max.ceil() as i32 + pad;
        let bottom = bbox.y_min.floor() as i32 - pad;
        let width = right.checked_sub(left)?;
        let height = top.checked_sub(bottom)?;
        if width <= 0
            || height <= 0
            || width as u32 > config::EMOJI_MAX_RASTER_DIMENSION
            || height as u32 > config::EMOJI_MAX_RASTER_DIMENSION
        {
            return None;
        }

        let mut pixmap = Pixmap::new(width as u32, height as u32)?;
        let scale = size / self.upem;
        let base = TsTransform::from_scale(scale, -scale)
            .pre_concat(TsTransform::from_row(1.0, skew, 0.0, 1.0, 0.0, 0.0))
            .post_translate(-(left as f32), top as f32);

        let mut painter = ColrPainter {
            font: self.font.clone(),
            palette: &self.palette,
            paths: &mut self.paths,
            width: width as u32,
            height: height as u32,
            base,
            ctm: TsTransform::identity(),
            ctm_stack: Vec::new(),
            clips: Vec::new(),
            pixmaps: vec![pixmap],
            layer_modes: Vec::new(),
            failed: false,
        };

        let ok = color_glyph
            .paint(LocationRef::default(), &mut painter)
            .is_ok()
            && !painter.failed;
        if !ok {
            return None;
        }
        pixmap = painter.pixmaps.pop()?;
        Some(ColorBitmap {
            width: width as u32,
            height: height as u32,
            left,
            top,
            rgba: pixmap.take(),
        })
    }
}

struct ColrPainter<'a> {
    font: SkFontRef<'static>,
    palette: &'a [[u8; 4]],
    paths: &'a mut HashMap<u16, Rc<Path>>,
    width: u32,
    height: u32,
    base: TsTransform,
    ctm: TsTransform,
    ctm_stack: Vec<TsTransform>,
    clips: Vec<Mask>,
    pixmaps: Vec<Pixmap>,
    layer_modes: Vec<BlendMode>,
    failed: bool,
}

impl ColrPainter<'_> {
    fn device_transform(&self) -> TsTransform {
        self.base.pre_concat(self.ctm)
    }

    fn map_transform(transform: ColrTransform) -> TsTransform {
        TsTransform::from_row(
            transform.xx,
            transform.yx,
            transform.xy,
            transform.yy,
            transform.dx,
            transform.dy,
        )
    }

    fn color(&self, palette_index: u16, alpha: f32) -> Color {
        let [r, g, b, a] = if palette_index == u16::MAX {
            [0, 0, 0, 255]
        } else {
            self.palette
                .get(palette_index as usize)
                .copied()
                .unwrap_or([0, 0, 0, 255])
        };
        let alpha = (a as f32 / 255.0) * alpha.clamp(0.0, 1.0);
        Color::from_rgba8(r, g, b, (alpha * 255.0).round() as u8)
    }

    fn outline_path(&mut self, glyph_id: u16) -> Option<Rc<Path>> {
        if let Some(path) = self.paths.get(&glyph_id) {
            return Some(path.clone());
        }
        let outline = self
            .font
            .outline_glyphs()
            .get(SkGlyphId::new(glyph_id as u32))?;
        let mut pen = PathPen {
            builder: PathBuilder::new(),
            any: false,
            open: false,
        };
        outline
            .draw(
                DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                &mut pen,
            )
            .ok()?;
        let path = Rc::new(pen.finish()?);
        if self.paths.len() >= config::EMOJI_OUTLINE_CACHE_MAX {
            self.paths.clear();
        }
        self.paths.insert(glyph_id, path.clone());
        Some(path)
    }

    fn push_clip_path(&mut self, path: Option<&Path>) {
        let mut mask = match self.clips.last() {
            Some(current) => current.clone(),
            None => full_mask(self.width, self.height),
        };
        match path {
            Some(path) => {
                mask.intersect_path(path, FillRule::Winding, true, self.device_transform())
            }
            None => mask.clear(),
        }
        self.clips.push(mask);
    }

    fn shader(&self, brush: Brush<'_>) -> Option<Shader<'static>> {
        match brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => Some(Shader::SolidColor(self.color(palette_index, alpha))),
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                extend,
            } => {
                let pairs = self.stops(color_stops);
                let last = pairs.last().map(|(_, color)| *color)?;
                if pairs.len() == 1 {
                    return Some(Shader::SolidColor(last));
                }
                let stops = gradient_stops(pairs);
                LinearGradient::new(
                    Point::from_xy(p0.x, p0.y),
                    Point::from_xy(p1.x, p1.y),
                    stops,
                    spread(extend),
                    self.device_transform(),
                )
            }
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                extend,
            } => {
                let pairs = self.stops(color_stops);
                let last = pairs.last().map(|(_, color)| *color)?;
                if r1 <= 0.0 || r0 > 0.0 || pairs.len() == 1 {
                    // tiny-skia models a two-point conical gradient with a
                    // zero-radius start; the bundled font only uses r0 == 0.
                    return Some(Shader::SolidColor(last));
                }
                let stops = gradient_stops(pairs);
                RadialGradient::new(
                    Point::from_xy(c0.x, c0.y),
                    Point::from_xy(c1.x, c1.y),
                    r1,
                    stops,
                    spread(extend),
                    self.device_transform(),
                )
            }
            Brush::SweepGradient { color_stops, .. } => {
                let last = self
                    .stops(color_stops)
                    .last()
                    .map(|(_, color)| *color)
                    .unwrap_or(Color::BLACK);
                Some(Shader::SolidColor(last))
            }
        }
    }

    fn stops(&self, stops: &[ColorStop]) -> Vec<(f32, Color)> {
        let mut out: Vec<(f32, Color)> = stops
            .iter()
            .filter(|stop| stop.offset.is_finite() && stop.alpha.is_finite())
            .map(|stop| {
                (
                    stop.offset.clamp(0.0, 1.0),
                    self.color(stop.palette_index, stop.alpha),
                )
            })
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

impl ColorPainter for ColrPainter<'_> {
    fn push_transform(&mut self, transform: ColrTransform) {
        self.ctm_stack.push(self.ctm);
        self.ctm = self.ctm.pre_concat(Self::map_transform(transform));
    }

    fn pop_transform(&mut self) {
        if let Some(transform) = self.ctm_stack.pop() {
            self.ctm = transform;
        }
    }

    fn push_clip_glyph(&mut self, glyph_id: SkGlyphId) {
        let path = self.outline_path(glyph_id.to_u32() as u16);
        self.push_clip_path(path.as_deref());
    }

    fn push_clip_box(&mut self, clip_box: skrifa::raw::types::BoundingBox<f32>) {
        let rect = Rect::from_ltrb(
            clip_box.x_min,
            clip_box.y_min,
            clip_box.x_max,
            clip_box.y_max,
        );
        let path = rect.map(PathBuilder::from_rect);
        self.push_clip_path(path.as_ref());
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        if self.failed {
            return;
        }
        let Some(shader) = self.shader(brush) else {
            return;
        };
        let Some(rect) = Rect::from_xywh(0.0, 0.0, self.width as f32, self.height as f32) else {
            return;
        };
        let paint = Paint {
            shader,
            blend_mode: BlendMode::SourceOver,
            anti_alias: true,
            force_hq_pipeline: false,
        };
        let mask = self.clips.last();
        let Some(pixmap) = self.pixmaps.last_mut() else {
            return;
        };
        pixmap.fill_rect(rect, &paint, TsTransform::identity(), mask);
    }

    fn push_layer(&mut self, mode: CompositeMode) {
        if self.failed {
            return;
        }
        if self.pixmaps.len() > config::EMOJI_LAYER_DEPTH_MAX {
            self.failed = true;
            return;
        }
        let Some(pixmap) = Pixmap::new(self.width, self.height) else {
            self.failed = true;
            return;
        };
        self.pixmaps.push(pixmap);
        self.layer_modes.push(blend_mode(mode));
    }

    fn pop_layer(&mut self) {
        let Some(mode) = self.layer_modes.pop() else {
            return;
        };
        self.pop_layer_impl(mode);
    }

    fn pop_layer_with_mode(&mut self, mode: CompositeMode) {
        // Keep the stack in sync with whichever callback the traversal uses.
        self.layer_modes.pop();
        self.pop_layer_impl(blend_mode(mode));
    }
}

impl ColrPainter<'_> {
    fn pop_layer_impl(&mut self, mode: BlendMode) {
        if self.pixmaps.len() <= 1 {
            return;
        }
        let Some(layer) = self.pixmaps.pop() else {
            return;
        };
        let Some(parent) = self.pixmaps.last_mut() else {
            return;
        };
        let paint = PixmapPaint {
            blend_mode: mode,
            ..PixmapPaint::default()
        };
        let mask = self.clips.last();
        parent.draw_pixmap(0, 0, layer.as_ref(), &paint, TsTransform::identity(), mask);
    }
}

struct PathPen {
    builder: PathBuilder,
    any: bool,
    open: bool,
}

impl PathPen {
    fn finish(mut self) -> Option<Path> {
        if self.open {
            self.builder.close();
        }
        if !self.any {
            return None;
        }
        self.builder.finish()
    }
}

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        if self.open {
            self.builder.close();
        }
        self.builder.move_to(x, y);
        self.any = true;
        self.open = true;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.builder.line_to(x, y);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.builder.quad_to(cx0, cy0, x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.builder.cubic_to(cx0, cy0, cx1, cy1, x, y);
    }

    fn close(&mut self) {
        self.builder.close();
        self.open = false;
    }
}

fn full_mask(width: u32, height: u32) -> Mask {
    let mut mask = Mask::new(width, height).expect("emoji bitmap dimensions are valid");
    mask.data_mut().fill(255);
    mask
}

fn spread(extend: Extend) -> SpreadMode {
    match extend {
        Extend::Repeat => SpreadMode::Repeat,
        Extend::Reflect => SpreadMode::Reflect,
        _ => SpreadMode::Pad,
    }
}

fn gradient_stops(pairs: Vec<(f32, Color)>) -> Vec<GradientStop> {
    pairs
        .into_iter()
        .map(|(offset, color)| GradientStop::new(offset, color))
        .collect()
}

fn blend_mode(mode: CompositeMode) -> BlendMode {
    match mode {
        CompositeMode::Clear => BlendMode::Clear,
        CompositeMode::Src => BlendMode::Source,
        CompositeMode::Dest => BlendMode::Destination,
        CompositeMode::SrcOver => BlendMode::SourceOver,
        CompositeMode::DestOver => BlendMode::DestinationOver,
        CompositeMode::SrcIn => BlendMode::SourceIn,
        CompositeMode::DestIn => BlendMode::DestinationIn,
        CompositeMode::SrcOut => BlendMode::SourceOut,
        CompositeMode::DestOut => BlendMode::DestinationOut,
        CompositeMode::SrcAtop => BlendMode::SourceAtop,
        CompositeMode::DestAtop => BlendMode::DestinationAtop,
        CompositeMode::Xor => BlendMode::Xor,
        CompositeMode::Plus => BlendMode::Plus,
        CompositeMode::Screen => BlendMode::Screen,
        CompositeMode::Overlay => BlendMode::Overlay,
        CompositeMode::Darken => BlendMode::Darken,
        CompositeMode::Lighten => BlendMode::Lighten,
        CompositeMode::ColorDodge => BlendMode::ColorDodge,
        CompositeMode::ColorBurn => BlendMode::ColorBurn,
        CompositeMode::HardLight => BlendMode::HardLight,
        CompositeMode::SoftLight => BlendMode::SoftLight,
        CompositeMode::Difference => BlendMode::Difference,
        CompositeMode::Exclusion => BlendMode::Exclusion,
        CompositeMode::Multiply => BlendMode::Multiply,
        CompositeMode::HslHue => BlendMode::Hue,
        CompositeMode::HslSaturation => BlendMode::Saturation,
        CompositeMode::HslColor => BlendMode::Color,
        CompositeMode::HslLuminosity => BlendMode::Luminosity,
        CompositeMode::Unknown => BlendMode::SourceOver,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_loads_and_maps_emoji() {
        let engine = EmojiEngine::new().expect("embedded emoji font");
        assert!(engine.glyph_for('😀').is_some());
        assert!(engine.glyph_for('©').is_some());
        assert!(engine.glyph_for('🇨').is_some());
        assert!(engine.glyph_for('A').is_none());
    }

    #[test]
    fn smiley_rasterizes_color() {
        let mut engine = EmojiEngine::new().expect("embedded emoji font");
        let glyph = engine.glyph_for('😀').unwrap();
        let bitmap = engine.rasterize(glyph, 32.0, false).expect("rasterized");
        assert!(bitmap.width > 0 && bitmap.height > 0);
        assert_eq!(
            bitmap.rgba.len(),
            (bitmap.width * bitmap.height * 4) as usize
        );
        let spread = bitmap
            .rgba
            .chunks(4)
            .map(|p| {
                let max = p[0].max(p[1]).max(p[2]);
                let min = p[0].min(p[1]).min(p[2]);
                (max - min) as u32
            })
            .max()
            .unwrap_or(0);
        assert!(spread > 40, "emoji is not colored");
    }
}
