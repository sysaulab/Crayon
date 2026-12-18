//! Text rendering with an embedded variable font (`Noto Sans Mono`).
//!
//! Glyph masks are rasterized with `swash`, cached by character and quantized
//! style, then alpha-blended directly into the active [`CrayonCanvas`].
//! Terminal cursor state lives on [`crate::page::PageManager`] so it survives
//! `clear()` (which only resets the cursor) and double-buffer flips.

use std::collections::HashMap;
use std::rc::Rc;

use swash::scale::{Render, ScaleContext, Source};
use swash::text::cluster::{CharCluster, Emoji, Parser, Token};
use swash::text::Script;
use swash::zeno::{Angle, Transform};
use swash::{CacheKey, FontRef, GlyphId};

use crate::canvas::CrayonCanvas;
use crate::config;
use crate::emoji::{ColorBitmap, ColorGlyphKey, EmojiEngine, ShapedEmojiRun};

static FONT_BYTES: &[u8] = include_bytes!("../assets/NotoSansMono-VariableFont_wdth,wght.ttf");
static CJK_SC_BYTES: &[u8] = include_bytes!("../assets/NotoSansSC-VariableFont_wght.ttf");
static CJK_JP_BYTES: &[u8] = include_bytes!("../assets/NotoSansJP-VariableFont_wght.ttf");
static CJK_KR_BYTES: &[u8] = include_bytes!("../assets/NotoSansKR-VariableFont_wght.ttf");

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
pub(crate) enum FaceId {
    Mono,
    Sc,
    Jp,
    Kr,
}

impl FaceId {
    fn has_width(self) -> bool {
        matches!(self, FaceId::Mono)
    }
}

struct FontFace {
    data: &'static [u8],
    offset: u32,
    key: CacheKey,
    has_width: bool,
}

impl FontFace {
    fn load(data: &'static [u8]) -> Self {
        let font = FontRef::from_index(data, 0).expect("embedded font is valid");
        let has_width = font.variations().any(|v| v.tag().to_be_bytes() == *b"wdth");
        Self {
            data: font.data,
            offset: font.offset,
            key: font.key,
            has_width,
        }
    }

    fn font<'a>(&self) -> FontRef<'a> {
        FontRef {
            data: self.data,
            offset: self.offset,
            key: self.key,
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
struct GlyphKey {
    face: FaceId,
    ch: char,
    size_tenths: u16,
    weight_int: u16,
    width_tenths: u16,
    italic: bool,
}

impl GlyphKey {
    fn new(ch: char, attrs: &TextAttributes) -> Self {
        Self::with_face(FaceId::Mono, ch, attrs)
    }

    fn with_face(face: FaceId, ch: char, attrs: &TextAttributes) -> Self {
        Self {
            face,
            ch,
            size_tenths: (attrs.size * 10.0).round().clamp(0.0, u16::MAX as f32) as u16,
            weight_int: attrs.weight.round().clamp(0.0, u16::MAX as f32) as u16,
            width_tenths: if face.has_width() {
                (attrs.width * 10.0).round().clamp(0.0, u16::MAX as f32) as u16
            } else {
                0
            },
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

/// One drawable/layout unit: either a single monochrome character or a shaped
/// color-emoji cluster. `start`/`end` are character indices in the line.
#[derive(Clone)]
pub(crate) struct TextUnit {
    pub start: usize,
    pub end: usize,
    pub advance: f32,
    pub kind: TextUnitKind,
}

#[derive(Clone)]
pub(crate) enum TextUnitKind {
    Glyph { ch: char, face: FaceId },
    Emoji(Rc<ShapedEmojiRun>),
    ZeroWidth,
}

/// Cluster-aware horizontal layout for one editor line.
#[derive(Clone, Default)]
pub(crate) struct LineLayout {
    units: Vec<TextUnit>,
}

impl LineLayout {
    pub(crate) fn len(&self) -> usize {
        self.units.last().map_or(0, |unit| unit.end)
    }

    /// Pen X at `col`, interpolating inside multi-character emoji clusters.
    pub(crate) fn x_at(&self, col: usize) -> f32 {
        let mut x = 0.0;
        for unit in &self.units {
            if col <= unit.start {
                return x;
            }
            if col >= unit.end {
                x += unit.advance;
                continue;
            }
            let span = (unit.end - unit.start) as f32;
            let within = (col - unit.start) as f32 / span;
            return x + unit.advance * within;
        }
        x
    }

    /// Nearest character column for a pen X position.
    pub(crate) fn col_at(&self, x: f32) -> usize {
        if x <= 0.0 {
            return 0;
        }
        let mut start_x = 0.0;
        for unit in &self.units {
            let end_x = start_x + unit.advance;
            if x < end_x {
                if unit.end <= unit.start + 1 || !unit.advance.is_finite() || unit.advance <= 0.0 {
                    return if x < start_x + unit.advance * 0.5 {
                        unit.start
                    } else {
                        unit.end
                    };
                }
                let within = ((x - start_x) / unit.advance).clamp(0.0, 1.0);
                let col = unit.start + (within * (unit.end - unit.start) as f32).round() as usize;
                return col.min(unit.end);
            }
            start_x = end_x;
        }
        self.len()
    }

    /// Horizontal span covering the character range `from..to`, extended to
    /// whole clusters.
    pub(crate) fn span(&self, from: usize, to: usize) -> (f32, f32) {
        if to <= from {
            let x = self.x_at(from);
            return (x, x);
        }
        let mut x = 0.0;
        let mut start = None;
        let mut end = x;
        for unit in &self.units {
            let unit_end = x + unit.advance;
            if unit.end > from && unit.start < to {
                start.get_or_insert(x);
                end = unit_end;
            }
            x = unit_end;
        }
        (start.unwrap_or_else(|| self.x_at(from)), end)
    }

    /// Snap a draw range to cluster boundaries. A token starting inside a
    /// multi-character unit is moved past it (an earlier token already drew
    /// that cluster); an end inside a unit is extended to its end.
    pub(crate) fn token_bounds(&self, start: usize, end: usize) -> Option<(usize, usize)> {
        let mut start = start;
        let mut end = end;
        for unit in &self.units {
            if start > unit.start && start < unit.end {
                start = unit.end;
            }
            if end > unit.start && end < unit.end {
                end = unit.end;
            }
        }
        (end > start).then_some((start, end))
    }
}

/// Rasterizer + glyph caches shared by all text calls.
pub struct TextEngine {
    faces: [FontFace; 4],
    scale_cx: ScaleContext,
    cache: HashMap<GlyphKey, Rc<CachedGlyph>>,
    fallback_cache: HashMap<GlyphKey, Rc<CachedGlyph>>,
    emoji: Option<EmojiEngine>,
    emoji_runs: HashMap<(String, u16), Rc<ShapedEmojiRun>>,
    color_cache: HashMap<ColorGlyphKey, Rc<ColorBitmap>>,
    color_cache_bytes: usize,
}

impl TextEngine {
    pub fn new() -> Self {
        Self::build(false)
    }

    /// A text engine that can render color emoji (drawing API and editor).
    pub fn with_color_emoji() -> Self {
        Self::build(true)
    }

    fn build(with_emoji: bool) -> Self {
        let faces = [
            FontFace::load(FONT_BYTES),
            FontFace::load(CJK_SC_BYTES),
            FontFace::load(CJK_JP_BYTES),
            FontFace::load(CJK_KR_BYTES),
        ];
        Self {
            faces,
            scale_cx: ScaleContext::new(),
            cache: HashMap::new(),
            fallback_cache: HashMap::new(),
            emoji: with_emoji.then(EmojiEngine::new).flatten(),
            emoji_runs: HashMap::new(),
            color_cache: HashMap::new(),
            color_cache_bytes: 0,
        }
    }

    fn face(&self, face: FaceId) -> &FontFace {
        &self.faces[face as usize]
    }

    /// A font handle with a caller-chosen (usually short) lifetime over the
    /// embedded bytes. The cache key is stable so `ScaleContext` reuses it.
    fn font<'a>(&self) -> FontRef<'a> {
        self.face(FaceId::Mono).font()
    }

    fn normalized_coords(face: &FontFace, attrs: &TextAttributes) -> Vec<i16> {
        let font = face.font();
        if face.has_width {
            font.variations()
                .normalized_coords([("wght", attrs.weight), ("wdth", attrs.width)])
                .collect()
        } else {
            font.variations()
                .normalized_coords([("wght", attrs.weight)])
                .collect()
        }
    }

    pub fn line_metrics(&self, attrs: &TextAttributes) -> LineMetrics {
        let attrs = attrs.clone().clamped();
        let face = self.face(FaceId::Mono);
        let font = face.font();
        let coords = Self::normalized_coords(face, &attrs);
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
        let face = self.face(key.face);
        let has_width = face.has_width;
        let font = face.font();
        let attrs = TextAttributes {
            size: style.size,
            weight: style.weight,
            width: style.width,
            italic: style.italic,
            ..TextAttributes::default()
        };
        let coords = Self::normalized_coords(face, &attrs);
        let glyph_id: GlyphId = font.charmap().map(key.ch);
        let advance_x = font
            .glyph_metrics(&coords)
            .scale(style.size)
            .advance_width(glyph_id);

        let mut variations = vec![("wght", style.weight)];
        if has_width {
            variations.push(("wdth", style.width));
        }
        let mut scaler = self
            .scale_cx
            .builder(font)
            .size(style.size)
            .hint(true)
            .variations(variations)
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
        let primary = key.face == FaceId::Mono;
        let cached = if primary {
            self.cache.get(&key).cloned()
        } else {
            self.fallback_cache.get(&key).cloned()
        };
        if let Some(glyph) = cached {
            return glyph;
        }
        let glyph = Rc::new(self.rasterize(key));
        let max = if primary {
            config::TEXT_GLYPH_CACHE_MAX
        } else {
            config::TEXT_FALLBACK_GLYPH_CACHE_MAX
        };
        let cache = if primary {
            &mut self.cache
        } else {
            &mut self.fallback_cache
        };
        if cache.len() >= max {
            cache.clear();
        }
        cache.insert(key, glyph.clone());
        glyph
    }

    fn mono_units(&mut self, text: &str, attrs: &TextAttributes) -> Vec<TextUnit> {
        let mut units = Vec::new();
        for (index, ch) in text.chars().enumerate() {
            if ch == '\n' {
                break;
            }
            let key = GlyphKey::new(ch, attrs);
            let advance = self.glyph(key).advance_x + attrs.letter_spacing;
            units.push(TextUnit {
                start: index,
                end: index + 1,
                advance,
                kind: TextUnitKind::Glyph {
                    ch,
                    face: FaceId::Mono,
                },
            });
        }
        units
    }

    fn char_units(
        &mut self,
        text: &str,
        base_index: usize,
        attrs: &TextAttributes,
    ) -> Vec<TextUnit> {
        let mut units = Vec::new();
        let mut index = base_index;
        for ch in text.chars() {
            if ch == '\n' {
                break;
            }
            if is_default_ignorable(ch) {
                units.push(TextUnit {
                    start: index,
                    end: index + 1,
                    advance: 0.0,
                    kind: TextUnitKind::ZeroWidth,
                });
                index += 1;
                continue;
            }
            let face = self.unit_face(ch);
            let key = GlyphKey::with_face(face, ch, attrs);
            let advance = self.glyph(key).advance_x + attrs.letter_spacing;
            units.push(TextUnit {
                start: index,
                end: index + 1,
                advance,
                kind: TextUnitKind::Glyph { ch, face },
            });
            index += 1;
        }
        units
    }

    fn face_maps(&self, face: FaceId, ch: char) -> bool {
        self.face(face).font().charmap().map(ch) != 0
    }

    fn first_face(&self, ch: char, candidates: &[FaceId]) -> FaceId {
        candidates
            .iter()
            .copied()
            .find(|face| self.face_maps(*face, ch))
            .unwrap_or(FaceId::Mono)
    }

    fn unit_face(&self, ch: char) -> FaceId {
        if is_kana(ch) {
            return self.first_face(ch, &[FaceId::Jp, FaceId::Sc, FaceId::Kr]);
        }
        if is_hangul(ch) {
            return self.first_face(ch, &[FaceId::Kr, FaceId::Sc, FaceId::Jp]);
        }
        if is_han_or_shared_cjk(ch) {
            return self.first_face(ch, &[FaceId::Sc, FaceId::Jp, FaceId::Kr]);
        }
        self.first_face(ch, &[FaceId::Mono, FaceId::Sc, FaceId::Jp, FaceId::Kr])
    }

    fn emoji_run(&mut self, text: &str, attrs: &TextAttributes) -> Option<Rc<ShapedEmojiRun>> {
        let size_tenths = (attrs.size * 10.0).round().clamp(0.0, u16::MAX as f32) as u16;
        let key = (text.to_string(), size_tenths);
        if let Some(run) = self.emoji_runs.get(&key) {
            return Some(run.clone());
        }
        let size = size_tenths as f32 / 10.0;
        let run = self.emoji.as_mut()?.shape(text, size);
        if run.glyphs.is_empty() {
            return None;
        }
        let run = Rc::new(run);
        if self.emoji_runs.len() >= config::EMOJI_SHAPED_RUN_CACHE_MAX {
            self.emoji_runs.clear();
        }
        self.emoji_runs.insert(key, run.clone());
        Some(run)
    }

    fn color_glyph(&mut self, glyph_id: u16, attrs: &TextAttributes) -> Option<Rc<ColorBitmap>> {
        let size_tenths = (attrs.size * 10.0).round().clamp(0.0, u16::MAX as f32) as u16;
        let key = ColorGlyphKey {
            glyph_id,
            size_tenths,
            italic: attrs.italic,
        };
        if let Some(glyph) = self.color_cache.get(&key) {
            return Some(glyph.clone());
        }
        let size = size_tenths as f32 / 10.0;
        let bitmap = self
            .emoji
            .as_mut()?
            .rasterize(glyph_id, size, attrs.italic)?;
        let bitmap = Rc::new(bitmap);
        if self.color_cache.len() >= config::EMOJI_COLOR_GLYPH_CACHE_MAX
            || self.color_cache_bytes + bitmap.rgba.len() > config::EMOJI_COLOR_CACHE_MAX_BYTES
        {
            self.color_cache.clear();
            self.color_cache_bytes = 0;
        }
        self.color_cache_bytes += bitmap.rgba.len();
        self.color_cache.insert(key, bitmap.clone());
        Some(bitmap)
    }

    /// Split a line into monochrome characters and shaped emoji clusters.
    fn units(&mut self, text: &str, attrs: &TextAttributes) -> Vec<TextUnit> {
        if text.is_ascii() {
            return self.mono_units(text, attrs);
        }
        if self.emoji.is_none() {
            return self.char_units(text, 0, attrs);
        }

        let chars: Vec<char> = text.chars().collect();
        let mut tokens = Vec::new();
        for (index, ch) in chars.iter().copied().enumerate() {
            if ch == '\n' {
                break;
            }
            tokens.push(Token {
                ch,
                offset: index as u32,
                len: 1,
                info: ch.into(),
                data: 0,
            });
        }
        if tokens.is_empty() {
            return Vec::new();
        }

        let mut ranges = Vec::new();
        {
            let mut parser = Parser::new(Script::Latin, tokens.iter().copied());
            let mut cluster = CharCluster::new();
            while parser.next(&mut cluster) {
                let range = cluster.range();
                let start = range.start as usize;
                let end = (range.end as usize).min(chars.len());
                if start < end {
                    ranges.push((start, end, cluster.info().emoji()));
                }
            }
        }

        // swash emits a regional-indicator pair as two clusters and may split
        // keycap sequences; merge both so GSUB can form their ligatures.
        let mut merged: Vec<(usize, usize, Emoji)> = Vec::new();
        let mut index = 0;
        while index < ranges.len() {
            let (start, end, info) = ranges[index];
            if end == start + 1 && is_regional_indicator(chars[start]) {
                if let Some(&(next_start, next_end, _)) = ranges.get(index + 1) {
                    if next_end == next_start + 1 && is_regional_indicator(chars[next_start]) {
                        merged.push((start, next_end, Emoji::Color));
                        index += 2;
                        continue;
                    }
                }
            }
            if let Some(keycap_end) = keycap_end(&chars, start) {
                let mut covered = end;
                let mut next = index + 1;
                while next < ranges.len() && ranges[next].0 < keycap_end {
                    covered = covered.max(ranges[next].1);
                    next += 1;
                }
                if covered >= keycap_end {
                    merged.push((start, covered.max(keycap_end), Emoji::Color));
                    index = next;
                    continue;
                }
            }
            merged.push((start, end, info));
            index += 1;
        }

        let mut units = Vec::new();
        for (start, end, info) in merged {
            let slice: String = chars[start..end].iter().collect();
            if self.classify_emoji(&slice, info).is_some() {
                if let Some(run) = self.emoji_run(&slice, attrs) {
                    units.push(TextUnit {
                        start,
                        end,
                        advance: run.advance + attrs.letter_spacing,
                        kind: TextUnitKind::Emoji(run),
                    });
                    continue;
                }
            }
            units.extend(self.char_units(&slice, start, attrs));
        }
        units
    }

    fn classify_emoji(&self, slice: &str, info: Emoji) -> Option<()> {
        let engine = self.emoji.as_ref()?;
        if info == Emoji::Text || slice.contains('\u{FE0E}') {
            return None;
        }
        if !slice.chars().any(|ch| engine.glyph_for(ch).is_some()) {
            return None;
        }
        let forced =
            info == Emoji::Color || slice.contains('\u{FE0F}') || slice.contains('\u{20E3}');
        if forced {
            return Some(());
        }
        let primary = self.font();
        let primary_ok = slice.chars().all(|ch| {
            matches!(ch, '\u{FE0E}' | '\u{FE0F}' | '\u{200D}') || primary.charmap().map(ch) != 0
        });
        if primary_ok {
            None
        } else {
            Some(())
        }
    }

    /// Cluster-aware layout for the editor.
    pub(crate) fn layout(&mut self, text: &str, attrs: &TextAttributes) -> LineLayout {
        let attrs = attrs.clone().clamped();
        LineLayout {
            units: self.units(text, &attrs),
        }
    }

    fn blit_color(
        canvas: &mut CrayonCanvas,
        glyph: &ColorBitmap,
        dst_x: i32,
        dst_y: i32,
        clip: Option<(i32, i32, i32, i32)>,
    ) {
        if glyph.width == 0 || glyph.height == 0 {
            return;
        }
        let cw = canvas.width as i32;
        let ch = canvas.height as i32;
        let mut x0 = dst_x.max(0);
        let mut y0 = dst_y.max(0);
        let mut x1 = dst_x.saturating_add(glyph.width as i32).min(cw);
        let mut y1 = dst_y.saturating_add(glyph.height as i32).min(ch);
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
                let src = ((row * glyph.width + col) * 4) as usize;
                let alpha = glyph.rgba[src + 3] as u32;
                if alpha == 0 {
                    continue;
                }
                let inv = 255 - alpha;
                let dst = ((py as u32 * canvas.width + px as u32) * 4) as usize;
                for channel in 0..3 {
                    let blended = glyph.rgba[src + channel] as u32
                        + (canvas.pixels[dst + channel] as u32 * inv + 127) / 255;
                    canvas.pixels[dst + channel] = blended.min(255) as u8;
                }
                canvas.pixels[dst + 3] = 255;
            }
        }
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
        // the canvas (or the editor clip) cheap, and avoids i32 overflow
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

    #[allow(clippy::too_many_arguments)] // style, position, color, and clip
    fn draw_run_mono(
        &mut self,
        canvas: &mut CrayonCanvas,
        text: &str,
        x: f32,
        baseline: f32,
        attrs: &TextAttributes,
        color: [u8; 3],
        clip: Option<(i32, i32, i32, i32)>,
    ) -> f32 {
        let mut pen_x = x;
        for ch in text.chars() {
            if ch == '\n' {
                break;
            }
            let key = GlyphKey::new(ch, attrs);
            let glyph = self.glyph(key);
            let dst_x = (pen_x + glyph.left as f32).round() as i32;
            let dst_y = (baseline - glyph.top as f32).round() as i32;
            Self::blit(canvas, &glyph, dst_x, dst_y, color, clip);
            pen_x += glyph.advance_x + attrs.letter_spacing;
        }
        pen_x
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

        let pen_x = if text.is_ascii() {
            self.draw_run_mono(canvas, text, x, baseline, &attrs, color, clip)
        } else {
            let mut pen = x;
            for unit in self.units(text, &attrs) {
                match &unit.kind {
                    TextUnitKind::Glyph { ch, face } => {
                        let glyph = self.glyph(GlyphKey::with_face(*face, *ch, &attrs));
                        let dst_x = (pen + glyph.left as f32).round() as i32;
                        let dst_y = (baseline - glyph.top as f32).round() as i32;
                        Self::blit(canvas, &glyph, dst_x, dst_y, color, clip);
                    }
                    TextUnitKind::Emoji(run) => {
                        for shaped in &run.glyphs {
                            let Some(glyph) = self.color_glyph(shaped.glyph_id, &attrs) else {
                                continue;
                            };
                            let dst_x = (pen + shaped.x + glyph.left as f32).round() as i32;
                            let dst_y = (baseline - shaped.y - glyph.top as f32).round() as i32;
                            Self::blit_color(canvas, &glyph, dst_x, dst_y, clip);
                        }
                    }
                    TextUnitKind::ZeroWidth => {}
                }
                pen += unit.advance;
            }
            pen
        };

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

    fn run_width_mono(&mut self, text: &str, attrs: &TextAttributes) -> f32 {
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

    fn run_width(&mut self, text: &str, attrs: &TextAttributes) -> f32 {
        if text.is_ascii() {
            return self.run_width_mono(text, attrs);
        }
        let attrs = attrs.clone().clamped();
        self.units(text, &attrs)
            .iter()
            .map(|unit| unit.advance)
            .sum()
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

    #[cfg(test)]
    fn fallback_cache_len(&self) -> usize {
        self.fallback_cache.len()
    }
}

fn is_regional_indicator(ch: char) -> bool {
    matches!(ch, '\u{1F1E6}'..='\u{1F1FF}')
}

fn is_kana(ch: char) -> bool {
    matches!(
        ch,
        '\u{3031}'..='\u{3035}'
            | '\u{303C}'
            | '\u{3040}'..='\u{309F}'
            | '\u{30A0}'..='\u{30FF}'
            | '\u{31F0}'..='\u{31FF}'
            | '\u{1AFF0}'..='\u{1AFFF}'
            | '\u{1B000}'..='\u{1B16F}'
            | '\u{FF61}'..='\u{FF9F}'
    )
}

fn is_hangul(ch: char) -> bool {
    matches!(
        ch,
        '\u{1100}'..='\u{11FF}'
            | '\u{3130}'..='\u{318F}'
            | '\u{A960}'..='\u{A97F}'
            | '\u{AC00}'..='\u{D7A3}'
            | '\u{D7B0}'..='\u{D7FF}'
            | '\u{FFA0}'..='\u{FFDC}'
    )
}

fn is_han_or_shared_cjk(ch: char) -> bool {
    matches!(
        ch,
        '\u{2E80}'..='\u{2FFF}'
            | '\u{3000}'..='\u{303F}'
            | '\u{3100}'..='\u{312F}'
            | '\u{3190}'..='\u{31EF}'
            | '\u{3200}'..='\u{33FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FE10}'..='\u{FE1F}'
            | '\u{FE30}'..='\u{FE6F}'
            | '\u{FF01}'..='\u{FF60}'
            | '\u{FFE0}'..='\u{FFEE}'
            | '\u{1F200}'..='\u{1F2FF}'
            | '\u{20000}'..='\u{2FA1F}'
            | '\u{30000}'..='\u{3134F}'
    )
}

/// Default-ignorable code points that must not draw a glyph or advance.
fn is_default_ignorable(ch: char) -> bool {
    matches!(
        ch,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// End (exclusive) of a keycap sequence starting at `start`, if any.
fn keycap_end(chars: &[char], start: usize) -> Option<usize> {
    let base = *chars.get(start)?;
    if !matches!(base, '0'..='9' | '#' | '*') {
        return None;
    }
    let mut index = start + 1;
    if matches!(chars.get(index), Some('\u{FE0E}' | '\u{FE0F}')) {
        index += 1;
    }
    if chars.get(index) == Some(&'\u{20E3}') {
        Some(index + 1)
    } else {
        None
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

    fn color_spread(canvas: &CrayonCanvas) -> u32 {
        canvas
            .pixels
            .chunks(4)
            .map(|p| {
                let max = p[0].max(p[1]).max(p[2]);
                let min = p[0].min(p[1]).min(p[2]);
                (max - min) as u32
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn emoji_draws_in_its_own_colors() {
        let mut engine = TextEngine::with_color_emoji();
        let attrs = test_attrs(32.0);
        let mut canvas = CrayonCanvas::new(300, 120);
        engine.draw(&mut canvas, "😀", 10.0, 10.0, &attrs, [0, 0, 255]);
        assert!(color_spread(&canvas) > 40, "emoji was tinted mono");
        assert!(engine.measure("😀", &attrs).0 > engine.measure("M", &attrs).0);
    }

    #[test]
    fn emoji_sequences_shape_as_one_unit() {
        let mut engine = TextEngine::with_color_emoji();
        let attrs = test_attrs(32.0);
        let one = engine.measure("😀", &attrs).0;
        for sequence in ["👨‍👩‍👧‍👦", "🇨🇦", "1️⃣", "👍🏽"] {
            let width = engine.measure(sequence, &attrs).0;
            assert!(
                (width - one).abs() < 1.5,
                "{sequence}: width {width} vs {one}"
            );
            let layout = engine.layout(sequence, &attrs);
            assert_eq!(layout.len(), sequence.chars().count());
            assert_eq!(
                layout.units.len(),
                1,
                "{sequence}: expected one cluster, got {}",
                layout.units.len()
            );
        }
    }

    #[test]
    fn emoji_presentation_uses_color() {
        let mut engine = TextEngine::with_color_emoji();
        let attrs = test_attrs(32.0);
        let mono = engine.layout("©", &attrs);
        assert!(matches!(
            mono.units[0].kind,
            TextUnitKind::Glyph {
                ch: '©',
                face: FaceId::Mono
            }
        ));
        let color = engine.layout("©\u{FE0F}", &attrs);
        assert!(matches!(color.units[0].kind, TextUnitKind::Emoji(_)));
        assert!(color.units[0].advance > mono.units[0].advance * 1.4);
    }

    fn unit_face(kind: &TextUnitKind) -> Option<FaceId> {
        match kind {
            TextUnitKind::Glyph { face, .. } => Some(*face),
            _ => None,
        }
    }

    #[test]
    fn cjk_faces_follow_script() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(32.0);
        for (text, expected) in [
            ("中", FaceId::Sc),
            ("こ", FaceId::Jp),
            ("한", FaceId::Kr),
            ("，", FaceId::Sc),
            ("　", FaceId::Sc),
            ("ｶ", FaceId::Jp),
            ("①", FaceId::Sc),
            ("\u{20BB7}", FaceId::Jp),
            ("é", FaceId::Mono),
            ("д", FaceId::Mono),
            ("©", FaceId::Mono),
            ("Ω", FaceId::Mono),
        ] {
            let layout = engine.layout(text, &attrs);
            assert_eq!(layout.units.len(), 1, "{text}: {:?}", layout.units.len());
            assert_eq!(unit_face(&layout.units[0].kind), Some(expected), "{text}");
        }
    }

    #[test]
    fn cjk_draws_ink_and_uses_full_width_advances() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(32.0);
        let han = engine.measure("中", &attrs).0;
        let hangul = engine.measure("안", &attrs).0;
        let latin = engine.measure("M", &attrs).0;
        assert!((han - 32.0).abs() < 1.5, "han advance {han}");
        assert!(
            (hangul - 32.0 * 0.92).abs() < 1.5,
            "hangul advance {hangul}"
        );
        assert!(han > latin && hangul > latin);

        let mut canvas = CrayonCanvas::new(640, 120);
        engine.draw(
            &mut canvas,
            "你好 こんにちは 안녕하세요",
            10.0,
            10.0,
            &attrs,
            [0, 0, 0],
        );
        assert!(ink_count(&canvas) > 200, "CJK produced no ink");
    }

    #[test]
    fn cjk_cache_is_face_specific() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(32.0);
        let sc = engine.glyph(GlyphKey::with_face(FaceId::Sc, '中', &attrs));
        let jp = engine.glyph(GlyphKey::with_face(FaceId::Jp, '中', &attrs));
        assert!(!Rc::ptr_eq(&sc, &jp), "faces shared a cached glyph");
        let again = engine.glyph(GlyphKey::with_face(FaceId::Sc, '中', &attrs));
        assert!(Rc::ptr_eq(&sc, &again));
        assert_eq!(engine.fallback_cache_len(), 2);
    }

    #[test]
    fn cjk_width_axis_is_ignored() {
        let mut engine = TextEngine::new();
        let narrow = TextAttributes {
            width: 62.5,
            ..test_attrs(32.0)
        };
        let wide = TextAttributes {
            width: 100.0,
            ..test_attrs(32.0)
        };
        let a = engine.advance("中", &narrow);
        let b = engine.advance("中", &wide);
        assert!((a - b).abs() < 0.01);
        assert_eq!(engine.fallback_cache_len(), 1);
    }

    #[test]
    fn cjk_weight_changes_glyph_masks() {
        let mut engine = TextEngine::new();
        let light = TextAttributes {
            weight: 100.0,
            ..test_attrs(40.0)
        };
        let heavy = TextAttributes {
            weight: 900.0,
            ..test_attrs(40.0)
        };
        let a = engine.glyph(GlyphKey::with_face(FaceId::Sc, '中', &light));
        let b = engine.glyph(GlyphKey::with_face(FaceId::Sc, '中', &heavy));
        assert!(
            a.alpha != b.alpha || a.width != b.width || a.height != b.height,
            "wght did not change the CJK glyph"
        );
    }

    #[test]
    fn default_ignorables_are_zero_width() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(32.0);
        let layout = engine.layout("中\u{200B}\u{E0100}文", &attrs);
        assert_eq!(layout.units.len(), 4);
        assert!(matches!(layout.units[1].kind, TextUnitKind::ZeroWidth));
        assert!(matches!(layout.units[2].kind, TextUnitKind::ZeroWidth));
        assert_eq!(layout.units[1].advance, 0.0);
        assert_eq!(layout.units[2].advance, 0.0);
        assert!((layout.x_at(2) - layout.x_at(1)).abs() < 0.01);
        let with = engine.advance("中\u{200B}\u{E0100}文", &attrs);
        let without = engine.advance("中文", &attrs);
        assert!((with - without).abs() < 0.01);

        let joined = engine.layout("a\u{200D}b", &attrs);
        assert_eq!(joined.units.len(), 3);
        assert!(matches!(joined.units[1].kind, TextUnitKind::ZeroWidth));
    }

    #[test]
    fn cjk_measure_height_uses_primary_line_step() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(24.0);
        let step = engine.line_step(&attrs);
        let (_, height) = engine.measure("中\n文", &attrs);
        assert!((height - step * 2.0).abs() < 0.01);
    }

    #[test]
    fn plain_engine_skips_ignorables_without_emoji() {
        let mut engine = TextEngine::new();
        let attrs = test_attrs(32.0);
        let layout = engine.layout("©\u{FE0E}", &attrs);
        assert_eq!(layout.units.len(), 2);
        assert!(matches!(
            layout.units[0].kind,
            TextUnitKind::Glyph {
                ch: '©',
                face: FaceId::Mono
            }
        ));
        assert!(matches!(layout.units[1].kind, TextUnitKind::ZeroWidth));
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
