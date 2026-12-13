//! The editor on the back of the page.
//!
//! The window is a single sheet of paper. The front is the drawing; the back
//! is this text editor, revealed by a 3D flip. The editor is intentionally a
//! complete little code editor (line numbers, syntax colors, selection, undo,
//! clipboard, mouse and IME) but it only ever authors one file: the current
//! script.

use std::sync::Arc;
use std::time::{Duration, Instant};

use arboard::Clipboard;
use winit::event::{ElementState, Ime, WindowEvent};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::canvas::CrayonCanvas;
use crate::config;
use crate::i18n::{fill, LocaleData, LocaleRegistry};
use crate::output::Output;
use crate::preferences::EditorTextSize;
use crate::text::{TextAttributes, TextEngine};

const TAB: &str = "    ";

/// Maximum gap between two presses that still counts as a multi-click.
const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(400);

const GUTTER_BG: [u8; 3] = [242, 240, 234];
const CURRENT_LINE: [u8; 3] = [255, 249, 214];
const SELECTION: [u8; 3] = [203, 224, 250];
const HEADER_BG: [u8; 3] = [234, 231, 222];
const HEADER_TEXT: [u8; 3] = [58, 56, 50];
const HEADER_HINT: [u8; 3] = [118, 114, 103];
const RULE: [u8; 3] = [206, 202, 191];
const LINE_NO: [u8; 3] = [150, 146, 136];
const LINE_NO_CURRENT: [u8; 3] = [95, 90, 80];
const TEXT: [u8; 3] = [40, 40, 40];
const COMMENT: [u8; 3] = [110, 135, 105];
const STRING: [u8; 3] = [160, 80, 25];
const NUMBER: [u8; 3] = [35, 95, 190];
const KEYWORD: [u8; 3] = [145, 45, 160];
const COMMAND: [u8; 3] = [10, 122, 122];
const CARET: [u8; 3] = [25, 25, 25];
const ERROR_LINE: [u8; 3] = [255, 225, 218];
const ERROR_TEXT: [u8; 3] = [176, 34, 28];
const ERROR_PANEL_BG: [u8; 3] = [255, 238, 232];
const SCROLLBAR_TRACK: [u8; 3] = [232, 229, 220];
const SCROLLBAR_THUMB: [u8; 3] = [178, 173, 161];

const STARTER: &str = "\
-- My Crayon picture!
-- Press ESC to flip the page and run it.

pen red 8
circle 800 600 220
";

const LUA_STARTER: &str = "\
-- My Crayon picture (Lua)
-- Press ESC to flip the page and run it.

pen(\"red\", 8)
circle(800, 600, 220)
";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Crayon,
    Lua,
}

/// Text to insert from the Insert menu, optionally placing the caret inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub text: String,
    /// Caret offset in Unicode scalar values from the start of `text`.
    pub caret: Option<usize>,
}

impl Snippet {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            caret: None,
        }
    }

    pub fn with_caret(text: impl Into<String>, caret: usize) -> Self {
        Self {
            text: text.into(),
            caret: Some(caret),
        }
    }
}

impl Language {
    fn from_path(path: Option<&str>) -> Self {
        match path.and_then(|p| std::path::Path::new(p).extension()) {
            Some(ext) if ext.eq_ignore_ascii_case("lua") => Language::Lua,
            _ => Language::Crayon,
        }
    }

    pub fn is_crayon(self) -> bool {
        matches!(self, Language::Crayon)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Language::Crayon => "crayon",
            Language::Lua => "lua",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Pos {
    line: usize,
    col: usize,
}

#[derive(Clone)]
struct Snapshot {
    lines: Vec<String>,
    cursor: Pos,
    anchor: Option<Pos>,
}

/// An eased scroll between two pixel offsets.
#[derive(Clone, Copy)]
struct ScrollAnim {
    from: f32,
    to: f32,
    start: Instant,
}

/// Drawn scrollbar geometry for the current frame.
struct Scrollbar {
    x: f32,
    track_top: f32,
    track_h: f32,
    thumb_top: f32,
    thumb_h: f32,
    max_scroll: f32,
}

/// A wrapped, full-size error panel inserted under the failing line.
struct PanelLayout {
    /// 0-based line the panel follows.
    anchor: usize,
    /// Content-space top of the panel, `(anchor + 1) * line_step`.
    top: f32,
    /// `2 * pad_y + lines.len() * line_step`.
    height: f32,
    /// Wrapped message lines (never contain `\n`).
    lines: Vec<String>,
}

/// A wrapped, full-size error panel docked at the bottom of the page.
struct BottomPanel {
    /// Page-space top of the reserved rectangle.
    top: f32,
    /// Visible height (capped); longer content scrolls inside it.
    height: f32,
    /// Full wrapped-content height (`2 * pad_y + lines.len() * line_step`).
    natural_height: f32,
    /// Wrapped message lines.
    lines: Vec<String>,
    /// Internal scroll offset in pixels.
    scroll: f32,
}

/// Drawn geometry for the bottom panel's own scrollbar.
struct PanelScrollbar {
    x: f32,
    track_top: f32,
    track_h: f32,
    thumb_top: f32,
    thumb_h: f32,
    max_scroll: f32,
}

struct Geo {
    margin: f32,
    header: f32,
    gutter: f32,
    text_x: f32,
    /// Right edge of the code column (the scrollbar lane is excluded).
    text_right: f32,
    code_top: f32,
    code_bottom: f32,
    line_step: f32,
    advance: f32,
    visible: usize,
    width: f32,
    attrs: TextAttributes,
    small: TextAttributes,
    small_step: f32,
    /// Inline error panel, when an error is pinned to a source line.
    panel: Option<PanelLayout>,
    /// Bottom-docked panel for errors not shown inline.
    global_panel: Option<BottomPanel>,
}

impl Geo {
    fn panel_height(&self) -> f32 {
        self.panel.as_ref().map_or(0.0, |panel| panel.height)
    }

    /// Content-space height of all rows plus the inline panel.
    fn content_height(&self, line_count: usize) -> f32 {
        line_count as f32 * self.line_step + self.panel_height()
    }

    /// Content-space top of line `line`, before scrolling. Lines after the
    /// error panel are shifted down by its height.
    fn line_top(&self, line: usize) -> f32 {
        let shift = match &self.panel {
            Some(panel) if line > panel.anchor => panel.height,
            _ => 0.0,
        };
        line as f32 * self.line_step + shift
    }

    /// Map a content-space y back to a line. The panel band maps to the line
    /// that follows the error line, which keeps selection drags continuous.
    fn line_at_offset(&self, offset: f32, line_count: usize) -> usize {
        let last = line_count.saturating_sub(1);
        let offset = offset.max(0.0);
        if let Some(panel) = &self.panel {
            if offset >= panel.top && offset < panel.top + panel.height {
                return (panel.anchor + 1).min(last);
            }
            if offset >= panel.top + panel.height {
                return (((offset - panel.height) / self.line_step).floor() as usize).min(last);
            }
        }
        ((offset / self.line_step).floor() as usize).min(last)
    }
}

fn starter_source(locale: &LocaleData) -> String {
    if locale.is_english() {
        return STARTER.to_string();
    }
    let mut out = format!("-- locale {}\n", locale.code);
    if let Some(body) = &locale.starter {
        out.push_str(body.trim_start_matches('\n'));
        if !out.ends_with('\n') {
            out.push('\n');
        }
    } else {
        out.push_str(&format!("-- {}\n", locale.app_text("editor.empty_hint")));
    }
    out
}

pub struct Editor {
    path: Option<String>,
    language: Language,
    lines: Vec<String>,
    cursor: Pos,
    anchor: Option<Pos>,
    /// Pixels from the top of the code area to the first visible row.
    scroll: f32,
    /// Where eased scrolling is heading.
    scroll_target: f32,
    scroll_anim: Option<ScrollAnim>,
    /// One-shot request from an edit or caret move to reveal the cursor.
    follow_cursor: bool,
    /// While dragging the scrollbar, the pointer's offset inside the thumb.
    scroll_drag: Option<f32>,
    /// Internal scroll offset of the bottom error panel.
    panel_scroll: f32,
    /// While dragging the bottom panel's scrollbar, the pointer's grab offset.
    panel_drag: Option<f32>,
    preferred_col: Option<usize>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    clipboard: Option<Clipboard>,
    modifiers: ModifiersState,
    focused: bool,
    caret_visible: bool,
    next_blink: Option<Instant>,
    canvas: CrayonCanvas,
    text: TextEngine,
    output: Output,
    /// Highest Output error sequence already consumed.
    seen_error_seq: u64,
    /// Latest error that is not shown inline; rendered in a bottom panel.
    global_error: Option<String>,
    dirty: bool,
    text_size: EditorTextSize,
    locales: Arc<LocaleRegistry>,
    ui_locale: Arc<LocaleData>,
    /// The buffer differs from the file on disk (or was never saved).
    modified: bool,
    mouse_selecting: bool,
    /// Rapid-press counter driving double/triple-click selection.
    click_count: u32,
    last_click: Option<Instant>,
    last_click_pos: Option<Pos>,
    ime_composing: bool,
    error_line: Option<usize>,
    error_message: Option<String>,
}

impl Editor {
    pub fn new(
        path: Option<String>,
        source: &str,
        output: Output,
        locales: Arc<LocaleRegistry>,
        ui_locale: Arc<LocaleData>,
    ) -> Self {
        let language = Language::from_path(path.as_deref());
        let lines = split_source(source);
        let mut editor = Self {
            path,
            language,
            lines,
            cursor: Pos::default(),
            anchor: None,
            scroll: 0.0,
            scroll_target: 0.0,
            scroll_anim: None,
            follow_cursor: false,
            scroll_drag: None,
            panel_scroll: 0.0,
            panel_drag: None,
            preferred_col: None,
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: Clipboard::new().ok(),
            modifiers: ModifiersState::empty(),
            focused: true,
            caret_visible: true,
            next_blink: None,
            canvas: CrayonCanvas::new(config::DEFAULT_CANVAS_WIDTH, config::DEFAULT_CANVAS_HEIGHT),
            text: TextEngine::new(),
            output,
            seen_error_seq: 0,
            global_error: None,
            dirty: true,
            text_size: EditorTextSize::default(),
            locales,
            ui_locale,
            modified: false,
            mouse_selecting: false,
            click_count: 0,
            last_click: None,
            last_click_pos: None,
            ime_composing: false,
            error_line: None,
            error_message: None,
        };
        editor.poll_errors();
        editor.reset_blink();
        editor
    }

    pub fn starter(
        output: Output,
        locales: Arc<LocaleRegistry>,
        ui_locale: Arc<LocaleData>,
    ) -> Self {
        let source = starter_source(&ui_locale);
        Self::new(None, &source, output, locales, ui_locale)
    }

    pub fn set_ui_locale(&mut self, locale: Arc<LocaleData>) {
        self.ui_locale = locale;
        self.dirty = true;
    }

    pub fn script_locale(&self) -> Arc<LocaleData> {
        // `.lua` is always English-only; a comment there is not a directive.
        if !self.language.is_crayon() {
            return self.locales.english();
        }
        // The directive is the first non-empty line; avoid joining the whole
        // buffer on every redraw.
        match self.lines.iter().find(|line| !line.trim().is_empty()) {
            Some(first) => crate::crayon_lang::source_locale(first, &self.locales),
            None => self.locales.english(),
        }
    }

    pub fn display_name(&self) -> String {
        match self.path.as_deref() {
            Some(path) => std::path::Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string()),
            None => fill(
                &self.ui_locale.app_text("editor.untitled"),
                &[("ext", self.language.extension())],
            ),
        }
    }

    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn source(&self) -> String {
        self.lines.join("\n")
    }

    pub fn is_composing(&self) -> bool {
        self.ime_composing
    }

    pub fn load(&mut self, path: Option<String>, source: &str) {
        self.path = path;
        self.language = Language::from_path(self.path.as_deref());
        self.lines = split_source(source);
        self.cursor = Pos::default();
        self.anchor = None;
        self.scroll = 0.0;
        self.scroll_target = 0.0;
        self.scroll_anim = None;
        self.follow_cursor = false;
        self.scroll_drag = None;
        self.panel_scroll = 0.0;
        self.panel_drag = None;
        self.preferred_col = None;
        self.undo.clear();
        self.redo.clear();
        self.error_line = None;
        self.error_message = None;
        self.global_error = None;
        self.seen_error_seq = self.output.error_watermark();
        self.modified = false;
        self.dirty = true;
        self.reset_blink();
    }

    /// Start a blank document of the chosen language on the editor page.
    pub fn new_document(&mut self, language: Language) {
        let source = match language {
            Language::Crayon => starter_source(&self.ui_locale),
            Language::Lua => LUA_STARTER.to_string(),
        };
        self.load(None, &source);
        self.language = language;
        self.modified = false;
        self.dirty = true;
    }

    pub fn is_modified(&self) -> bool {
        self.modified
    }

    pub fn set_text_size(&mut self, size: EditorTextSize) {
        if self.text_size != size {
            self.text_size = size;
            self.follow_cursor = true;
            self.dirty = true;
            self.reset_blink();
        }
    }

    pub fn file_label(&self) -> String {
        match self.path.as_deref() {
            Some(path) => std::path::Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string()),
            None => format!("untitled.{}", self.language.extension()),
        }
    }

    pub fn suggested_file_name(&self) -> String {
        self.file_label()
    }

    pub fn untitled_name(&self) -> String {
        format!("untitled.{}", self.language.extension())
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let w = w.max(1);
        let h = h.max(1);
        if self.canvas.width == w && self.canvas.height == h {
            return;
        }
        self.canvas.resize(w, h);
        let geo = self.geometry();
        let max = self.max_scroll_px(&geo);
        self.scroll = self.scroll.clamp(0.0, max);
        self.scroll_target = self.scroll_target.clamp(0.0, max);
        if let Some(anim) = &mut self.scroll_anim {
            anim.from = anim.from.clamp(0.0, max);
            anim.to = anim.to.clamp(0.0, max);
        }
        self.dirty = true;
    }

    pub fn canvas(&self) -> &CrayonCanvas {
        &self.canvas
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Highlight an inline error line, or set a global error when no line is
    /// known. Inline errors are shown under their source line; global errors
    /// appear in the bottom panel.
    pub fn set_error(&mut self, line: Option<usize>, message: String) {
        match line {
            Some(line) => {
                self.error_message = Some(message);
                // Callers report 1-based source lines; the buffer indexes from zero.
                let index = line
                    .saturating_sub(1)
                    .min(self.lines.len().saturating_sub(1));
                self.error_line = Some(index);
                self.cursor = Pos {
                    line: index,
                    col: 0,
                };
                self.anchor = None;
                self.preferred_col = None;
                self.follow_cursor = true;
            }
            None => {
                if message.trim().is_empty() {
                    self.global_error = None;
                    self.seen_error_seq = self.output.error_watermark();
                } else {
                    self.global_error = Some(message);
                    self.follow_cursor = true;
                }
                self.panel_scroll = 0.0;
                self.panel_drag = None;
            }
        }
        self.dirty = true;
        self.reset_blink();
        // Consume the matching Output record immediately; otherwise an edit
        // could clear the inline error before the next tick and the record
        // would resurface as a global error.
        self.poll_errors();
    }

    pub fn clear_error(&mut self) {
        let had_inline = self.error_line.take().is_some() || self.error_message.take().is_some();
        let had_global = self.global_error.take().is_some();
        self.panel_scroll = 0.0;
        self.panel_drag = None;
        self.seen_error_seq = self.output.error_watermark();
        if had_inline || had_global {
            self.dirty = true;
        }
    }

    /// Pick up new errors for the bottom panel. Errors that match the current
    /// inline error are consumed without being shown again.
    pub fn poll_errors(&mut self) -> bool {
        let errors = self.output.errors_since(self.seen_error_seq);
        if errors.is_empty() {
            return false;
        }
        let inline = if self.error_line.is_some() {
            self.error_message.clone()
        } else {
            None
        };
        let mut changed = false;
        for error in errors {
            self.seen_error_seq = error.seq;
            if error.text.trim().is_empty() {
                continue;
            }
            if inline.as_deref() == Some(error.text.as_str()) {
                continue;
            }
            if self.global_error.as_deref() == Some(error.text.as_str()) {
                continue;
            }
            self.global_error = Some(error.text);
            self.panel_scroll = 0.0;
            self.panel_drag = None;
            self.follow_cursor = true;
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
        changed
    }

    pub fn tick(&mut self) -> bool {
        let mut redraw = self.poll_errors();
        if let Some(deadline) = self.next_blink {
            if Instant::now() >= deadline {
                self.caret_visible = !self.caret_visible;
                self.reset_blink();
                self.dirty = true;
                redraw = true;
            }
        }
        if self.advance_scroll_at(Instant::now()) {
            redraw = true;
        }
        redraw
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        let scroll = self
            .scroll_anim
            .as_ref()
            .map(|_| Instant::now() + Duration::from_millis(config::EDITOR_SCROLL_FRAME_MS));
        match (self.next_blink, scroll) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        self.caret_visible = focused;
        if focused {
            self.reset_blink();
        } else {
            self.next_blink = None;
            self.scroll_drag = None;
            self.panel_drag = None;
            self.mouse_selecting = false;
        }
        self.dirty = true;
    }

    fn reset_blink(&mut self) {
        self.caret_visible = true;
        self.next_blink = if self.focused {
            Some(Instant::now() + Duration::from_millis(config::EDITOR_CARET_BLINK_MS))
        } else {
            None
        };
    }

    fn after_edit(&mut self) {
        self.error_line = None;
        self.error_message = None;
        self.global_error = None;
        self.panel_scroll = 0.0;
        self.panel_drag = None;
        self.seen_error_seq = self.output.error_watermark();
        self.modified = true;
        self.dirty = true;
        self.reset_blink();
        self.follow_cursor = true;
        self.preferred_col = None;
    }

    // ── Geometry and rendering ───────────────────────────────────────────

    fn attrs(&self) -> TextAttributes {
        let mut attrs = TextAttributes {
            size: self.text_size.code_size(),
            weight: 450.0,
            width: config::TEXT_DEFAULT_WIDTH,
            line_height: config::EDITOR_LINE_HEIGHT,
            ..TextAttributes::default()
        };
        attrs.clamp();
        attrs
    }

    fn small_attrs(&self) -> TextAttributes {
        let mut attrs = TextAttributes {
            size: self.text_size.small_size(),
            weight: 400.0,
            width: config::TEXT_DEFAULT_WIDTH,
            line_height: 1.15,
            ..TextAttributes::default()
        };
        attrs.clamp();
        attrs
    }

    fn geometry(&mut self) -> Geo {
        let width = self.canvas.width as f32;
        let height = self.canvas.height as f32;
        let attrs = self.attrs();
        let small = self.small_attrs();
        let line_step = self.text.line_step(&attrs).max(1.0);
        let small_step = self.text.line_step(&small).max(1.0);
        let advance = self.text.advance("M", &attrs).max(1.0);
        let margin = config::EDITOR_MARGIN;
        let header = config::EDITOR_HEADER_HEIGHT;
        let digits = {
            let mut digits: f32 = 1.0;
            let mut lines = self.lines.len().max(1);
            while lines >= 10 {
                digits += 1.0;
                lines /= 10;
            }
            digits.max(4.0)
        };
        let gutter = (advance * digits + 20.0).max(56.0);
        let code_top = header + 10.0;
        let text_x = margin + gutter;
        let text_left = text_x - 4.0;
        let text_right = (width - config::EDITOR_SCROLLBAR_LANE).max(text_left + 1.0);
        let max_w = (text_right - text_x).max(1.0);
        // The bottom panel reserves a lane for its own scrollbar.
        let global_w = (text_right - text_x - config::EDITOR_SCROLLBAR_LANE).max(1.0);
        let panel = if let Some(line) = self.error_line {
            let anchor = line.min(self.lines.len().saturating_sub(1));
            let message = self.error_message.clone().unwrap_or_default();
            let wrapped = wrap_panel_message(&mut self.text, &message, max_w, &attrs);
            let height = config::EDITOR_ERROR_PANEL_PAD_Y * 2.0 + wrapped.len() as f32 * line_step;
            Some(PanelLayout {
                anchor,
                top: (anchor + 1) as f32 * line_step,
                height,
                lines: wrapped,
            })
        } else {
            None
        };
        let min_code_bottom = code_top + line_step;
        let (global_panel, code_bottom) = if let Some(message) =
            self.global_error.clone().filter(|m| !m.trim().is_empty())
        {
            let wrapped = wrap_panel_message(&mut self.text, &message, global_w, &attrs);
            let natural = config::EDITOR_ERROR_PANEL_PAD_Y * 2.0 + wrapped.len() as f32 * line_step;
            let available = (height - config::EDITOR_BOTTOM_INSET).max(1.0);
            let half = available * config::EDITOR_GLOBAL_PANEL_MAX_FRACTION;
            // Never let the panel consume the last code line, even in a very
            // short window.
            let leave_one_line =
                (height - config::EDITOR_BOTTOM_INSET - config::EDITOR_PANEL_GAP - min_code_bottom)
                    .max(0.0);
            let max_panel_h = half.min(leave_one_line);
            let panel_h = natural.min(max_panel_h);
            if panel_h <= 0.0 {
                self.panel_scroll = 0.0;
                self.panel_drag = None;
                (
                    None,
                    (height - config::EDITOR_BOTTOM_INSET).max(min_code_bottom),
                )
            } else {
                let max_scroll = (natural - panel_h).max(0.0);
                self.panel_scroll = self.panel_scroll.clamp(0.0, max_scroll);
                let top = height - config::EDITOR_BOTTOM_INSET - panel_h;
                let code_bottom = (top - config::EDITOR_PANEL_GAP).max(min_code_bottom);
                (
                    Some(BottomPanel {
                        top,
                        height: panel_h,
                        natural_height: natural,
                        lines: wrapped,
                        scroll: self.panel_scroll,
                    }),
                    code_bottom,
                )
            }
        } else {
            self.panel_scroll = 0.0;
            self.panel_drag = None;
            (
                None,
                (height - config::EDITOR_BOTTOM_INSET).max(min_code_bottom),
            )
        };
        let visible = (((code_bottom - code_top) / line_step).floor() as usize).max(1);
        Geo {
            margin,
            header,
            gutter,
            text_x,
            text_right,
            code_top,
            code_bottom,
            line_step,
            advance,
            visible,
            width,
            attrs,
            small,
            small_step,
            panel,
            global_panel,
        }
    }

    fn max_scroll_px(&self, geo: &Geo) -> f32 {
        let view_h = (geo.code_bottom - geo.code_top).max(1.0);
        (geo.content_height(self.lines.len()) - view_h).max(0.0)
    }

    /// Move the view toward `target`, easing short distances and snapping
    /// jumps larger than a screen or two. Returns whether the view changed.
    fn scroll_to_target(&mut self, target: f32, geo: &Geo, animate: bool) -> bool {
        let target = target.clamp(0.0, self.max_scroll_px(geo));
        let changed =
            (target - self.scroll_target).abs() > 0.001 || (target - self.scroll).abs() > 0.001;
        self.scroll_target = target;
        if (target - self.scroll).abs() <= config::EDITOR_SCROLL_SNAP_PX {
            self.scroll = target;
            self.scroll_anim = None;
            self.dirty |= changed;
            return changed;
        }
        let view_h = (geo.code_bottom - geo.code_top).max(1.0);
        if animate && (target - self.scroll).abs() <= config::EDITOR_SCROLL_INSTANT_VIEWS * view_h {
            self.scroll_anim = Some(ScrollAnim {
                from: self.scroll,
                to: target,
                start: Instant::now(),
            });
        } else {
            self.scroll = target;
            self.scroll_anim = None;
        }
        self.dirty |= changed;
        changed
    }

    /// Advance an active eased scroll. Returns true when the canvas needs
    /// repainting.
    fn advance_scroll_at(&mut self, now: Instant) -> bool {
        let Some(anim) = self.scroll_anim else {
            return false;
        };
        let duration = (config::EDITOR_SCROLL_ANIM_MS as f32 / 1000.0).max(0.001);
        let t = ((now - anim.start).as_secs_f32() / duration).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let geo = self.geometry();
        let max = self.max_scroll_px(&geo);
        self.scroll = (anim.from + (anim.to - anim.from) * eased).clamp(0.0, max);
        if t >= 1.0 {
            self.scroll = anim.to.clamp(0.0, max);
            self.scroll_target = self.scroll;
            self.scroll_anim = None;
        }
        self.dirty = true;
        true
    }

    /// Scroll just enough to keep the caret inside the code area.
    fn reveal_cursor(&mut self, geo: &Geo) {
        let max = self.max_scroll_px(geo);
        let view_h = (geo.code_bottom - geo.code_top).max(1.0);
        let margin = (geo.line_step * 0.5).min(view_h * 0.2);
        let top = geo.line_top(self.cursor.line);
        let mut bottom = top + geo.line_step;
        if let Some(panel) = &geo.panel {
            if self.cursor.line == panel.anchor {
                bottom = panel.top + panel.height;
            }
        }
        let mut target = self.scroll_target.clamp(0.0, max);
        if top < target + margin {
            target = top - margin;
        } else if bottom > target + view_h - margin {
            target = if bottom - top > view_h - 2.0 * margin {
                top - margin
            } else {
                bottom - view_h + margin
            };
        }
        let target = target.clamp(0.0, max);
        if (target - self.scroll_target).abs() > 0.01 {
            self.scroll_to_target(target, geo, true);
        }
    }

    fn scrollbar_geometry(&self, geo: &Geo) -> Option<Scrollbar> {
        let code_h = (geo.code_bottom - geo.code_top).max(1.0);
        let content_h = geo.content_height(self.lines.len());
        if content_h <= code_h + 0.5 {
            return None;
        }
        let track_top = geo.code_top + 4.0;
        let track_h = (code_h - 8.0).max(1.0);
        let min_thumb = config::EDITOR_SCROLLBAR_MIN_THUMB.min(track_h);
        let thumb_h = (track_h * code_h / content_h).clamp(min_thumb, track_h);
        let max_scroll = (content_h - code_h).max(0.001);
        let frac = (self.scroll / max_scroll).clamp(0.0, 1.0);
        let thumb_top = track_top + frac * (track_h - thumb_h);
        let x = geo.width - config::EDITOR_SCROLLBAR_INSET - config::EDITOR_SCROLLBAR_WIDTH;
        Some(Scrollbar {
            x,
            track_top,
            track_h,
            thumb_top,
            thumb_h,
            max_scroll,
        })
    }

    fn panel_scrollbar_geometry(&self, geo: &Geo) -> Option<PanelScrollbar> {
        let panel = geo.global_panel.as_ref()?;
        let max_scroll = (panel.natural_height - panel.height).max(0.0);
        if max_scroll <= 0.5 {
            return None;
        }
        let track_top = panel.top + config::EDITOR_ERROR_PANEL_PAD_Y;
        let track_h = (panel.height - config::EDITOR_ERROR_PANEL_PAD_Y * 2.0).max(1.0);
        let min_thumb = config::EDITOR_SCROLLBAR_MIN_THUMB.min(track_h);
        let thumb_h = (track_h * panel.height / panel.natural_height).clamp(min_thumb, track_h);
        let frac = (panel.scroll / max_scroll).clamp(0.0, 1.0);
        let thumb_top = track_top + frac * (track_h - thumb_h);
        let x =
            geo.text_right - config::EDITOR_SCROLLBAR_WIDTH - config::EDITOR_PANEL_SCROLLBAR_INSET;
        Some(PanelScrollbar {
            x,
            track_top,
            track_h,
            thumb_top,
            thumb_h,
            max_scroll,
        })
    }

    /// Redraw the editor page if anything changed. Returns true when the
    /// canvas was repainted (and therefore needs uploading).
    pub fn render_if_dirty(&mut self) -> bool {
        self.poll_errors();
        if !self.dirty {
            return false;
        }
        self.redraw();
        self.dirty = false;
        true
    }

    fn redraw(&mut self) {
        let geo = self.geometry();
        if self.follow_cursor {
            self.follow_cursor = false;
            self.reveal_cursor(&geo);
        }
        let max_scroll = self.max_scroll_px(&geo);
        self.scroll = self.scroll.clamp(0.0, max_scroll);
        self.scroll_target = self.scroll_target.clamp(0.0, max_scroll);
        let width = geo.width as i32;
        self.canvas.clear();

        // Page furniture.
        self.canvas
            .fill_rect(0, 0, width, geo.header as i32, HEADER_BG);
        self.canvas
            .fill_rect(0, geo.header as i32 - 2, width, 2, RULE);
        self.canvas.fill_rect(
            (geo.margin * 0.4) as i32,
            (geo.header + 4.0) as i32,
            geo.gutter as i32,
            (geo.code_bottom - geo.code_top) as i32,
            GUTTER_BG,
        );

        let selection = self.selection();
        let text_left = geo.text_x - 4.0;
        let text_right = geo.text_right;
        let text_w = (text_right - text_left).max(1.0);
        let clip = (
            geo.text_x as i32 - 2,
            geo.code_top as i32,
            text_right as i32,
            geo.code_bottom as i32,
        );
        let gutter_clip = (
            (geo.margin * 0.4) as i32,
            geo.code_top as i32,
            geo.text_x as i32,
            geo.code_bottom as i32,
        );

        let first = geo.line_at_offset(self.scroll, self.lines.len());
        let script_locale = self.script_locale();
        let mut idx = first;
        while idx < self.lines.len() {
            let y = geo.code_top + geo.line_top(idx) - self.scroll;
            if y >= geo.code_bottom {
                break;
            }
            let text_y = y + 2.0;
            let row_top = y.max(geo.code_top);
            let row_bottom = (y + geo.line_step).min(geo.code_bottom);
            let row_h = row_bottom - row_top;
            if row_h <= 0.0 {
                idx += 1;
                continue;
            }

            let error_here = self.error_line == Some(idx);
            if error_here {
                self.canvas.fill_rect(
                    text_left as i32,
                    row_top as i32,
                    text_w as i32,
                    row_h as i32,
                    ERROR_LINE,
                );
            } else if idx == self.cursor.line {
                self.canvas.fill_rect(
                    text_left as i32,
                    row_top as i32,
                    text_w as i32,
                    row_h as i32,
                    CURRENT_LINE,
                );
            }

            if let Some((a, b)) = selection {
                if idx >= a.line && idx <= b.line {
                    let chars = self.line_len(idx);
                    let from = if idx == a.line { a.col } else { 0 };
                    let to = if idx == b.line { b.col } else { chars };
                    if to > from {
                        let sel_top = (y + geo.line_step * 0.08).max(geo.code_top);
                        let sel_bottom = (y + geo.line_step * 0.92).min(geo.code_bottom);
                        if sel_bottom > sel_top {
                            self.canvas.fill_rect(
                                (geo.text_x + from as f32 * geo.advance) as i32,
                                sel_top as i32,
                                ((to - from) as f32 * geo.advance) as i32,
                                (sel_bottom - sel_top) as i32,
                                SELECTION,
                            );
                        }
                    }
                }
            }

            let line = self.lines[idx].clone();
            let number = (idx + 1).to_string();
            let number_w = number.chars().count() as f32 * geo.advance;
            let number_color = if error_here {
                ERROR_TEXT
            } else if idx == self.cursor.line {
                LINE_NO_CURRENT
            } else {
                LINE_NO
            };
            self.text.draw_clipped(
                &mut self.canvas,
                &number,
                geo.text_x - geo.advance * 0.8 - number_w,
                text_y,
                &geo.attrs,
                number_color,
                gutter_clip,
            );

            for (start, end, kind) in tokenize(&line, &script_locale) {
                let piece: String = line.chars().skip(start).take(end - start).collect();
                if piece.is_empty() {
                    continue;
                }
                let x = geo.text_x + start as f32 * geo.advance;
                self.text.draw_clipped(
                    &mut self.canvas,
                    &piece,
                    x,
                    text_y,
                    &geo.attrs,
                    token_color(kind),
                    clip,
                );
            }
            idx += 1;
        }

        self.draw_error_panel(&geo);

        // Caret.
        if self.caret_visible {
            let y = geo.code_top + geo.line_top(self.cursor.line) - self.scroll;
            let top = (y + geo.line_step * 0.12).max(geo.code_top);
            let bottom = (y + geo.line_step * 0.88).min(geo.code_bottom);
            let x = geo.text_x + self.cursor.col as f32 * geo.advance;
            if bottom > top && x < geo.width - config::EDITOR_SCROLLBAR_INSET {
                self.canvas
                    .fill_rect(x as i32 - 1, top as i32, 3, (bottom - top) as i32, CARET);
            }
        }

        if let Some(sb) = self.scrollbar_geometry(&geo) {
            self.canvas.fill_rect(
                sb.x as i32,
                sb.track_top as i32,
                config::EDITOR_SCROLLBAR_WIDTH as i32,
                sb.track_h as i32,
                SCROLLBAR_TRACK,
            );
            self.canvas.fill_rect(
                sb.x as i32,
                sb.thumb_top as i32,
                config::EDITOR_SCROLLBAR_WIDTH as i32,
                sb.thumb_h as i32,
                SCROLLBAR_THUMB,
            );
        }

        self.draw_header(&geo);
        self.draw_global_panel(&geo);
    }

    /// Draw the full-size error panel under the failing line. Rows after the
    /// panel are already shifted down by `line_top`, so this only owns the
    /// panel band itself.
    fn draw_error_panel(&mut self, geo: &Geo) {
        let Some(panel) = geo.panel.as_ref() else {
            return;
        };
        let text_left = geo.text_x - 4.0;
        let text_right = geo.text_right;
        let text_w = (text_right - text_left).max(1.0);
        let panel_top = geo.code_top + panel.top - self.scroll;
        let panel_bottom = panel_top + panel.height;
        let vis_top = panel_top.max(geo.code_top);
        let vis_bottom = panel_bottom.min(geo.code_bottom);
        if vis_bottom <= vis_top {
            return;
        }
        self.canvas.fill_rect(
            text_left as i32,
            vis_top as i32,
            text_w as i32,
            (vis_bottom - vis_top) as i32,
            ERROR_PANEL_BG,
        );
        self.canvas.fill_rect(
            text_left as i32,
            vis_top as i32,
            config::EDITOR_ERROR_PANEL_ACCENT as i32,
            (vis_bottom - vis_top) as i32,
            ERROR_TEXT,
        );
        let clip = (
            geo.text_x as i32,
            vis_top as i32,
            text_right as i32,
            vis_bottom as i32,
        );
        let mut y = panel_top + config::EDITOR_ERROR_PANEL_PAD_Y + 2.0;
        let first_visible = ((vis_top - y) / geo.line_step).floor().max(0.0) as usize;
        y += first_visible as f32 * geo.line_step;
        for line in panel.lines.iter().skip(first_visible) {
            if y >= vis_bottom {
                break;
            }
            self.text.draw_clipped(
                &mut self.canvas,
                line,
                geo.text_x,
                y,
                &geo.attrs,
                ERROR_TEXT,
                clip,
            );
            y += geo.line_step;
        }
    }

    fn draw_header(&mut self, geo: &Geo) {
        let title = self.display_name();
        let y = (geo.header - geo.small_step) * 0.5;
        let mut title_attrs = geo.attrs.clone();
        title_attrs.size = 24.0;
        title_attrs.weight = 700.0;
        self.text.draw(
            &mut self.canvas,
            &title,
            geo.margin,
            y + 2.0,
            &title_attrs,
            HEADER_TEXT,
        );

        let line = (self.cursor.line + 1).to_string();
        let col = (self.cursor.col + 1).to_string();
        let hint = fill(
            &self.ui_locale.app_text("editor.header"),
            &[("line", &line), ("col", &col)],
        );
        let hint_w = self.text.advance(&hint, &geo.small);
        self.text.draw(
            &mut self.canvas,
            &hint,
            geo.width - geo.margin - hint_w,
            y,
            &geo.small,
            HEADER_HINT,
        );
    }

    /// Draw the docked panel for errors that have no inline source line.
    fn draw_global_panel(&mut self, geo: &Geo) {
        let Some(panel) = geo.global_panel.as_ref() else {
            return;
        };
        let text_left = geo.text_x - 4.0;
        let text_right = geo.text_right;
        let text_w = (text_right - text_left).max(1.0);
        let text_area_right = (text_right - config::EDITOR_SCROLLBAR_LANE).max(geo.text_x + 1.0);
        let bottom = panel.top + panel.height;
        self.canvas.fill_rect(
            text_left as i32,
            panel.top as i32,
            text_w as i32,
            panel.height as i32,
            ERROR_PANEL_BG,
        );
        self.canvas.fill_rect(
            text_left as i32,
            panel.top as i32,
            config::EDITOR_ERROR_PANEL_ACCENT as i32,
            panel.height as i32,
            ERROR_TEXT,
        );
        let clip = (
            geo.text_x as i32,
            panel.top as i32,
            text_area_right as i32,
            bottom as i32,
        );
        let text_top = panel.top + config::EDITOR_ERROR_PANEL_PAD_Y + 2.0 - panel.scroll;
        let first_visible = ((panel.top - text_top) / geo.line_step).floor().max(0.0) as usize;
        let mut y = text_top + first_visible as f32 * geo.line_step;
        for line in panel.lines.iter().skip(first_visible) {
            if y >= bottom {
                break;
            }
            self.text.draw_clipped(
                &mut self.canvas,
                line,
                geo.text_x,
                y,
                &geo.attrs,
                ERROR_TEXT,
                clip,
            );
            y += geo.line_step;
        }
        if let Some(sb) = self.panel_scrollbar_geometry(geo) {
            self.canvas.fill_rect(
                sb.x as i32,
                sb.track_top as i32,
                config::EDITOR_SCROLLBAR_WIDTH as i32,
                sb.track_h as i32,
                SCROLLBAR_TRACK,
            );
            self.canvas.fill_rect(
                sb.x as i32,
                sb.thumb_top as i32,
                config::EDITOR_SCROLLBAR_WIDTH as i32,
                sb.thumb_h as i32,
                SCROLLBAR_THUMB,
            );
        }
    }

    // ── Buffer helpers ──────────────────────────────────────────────────

    fn line_len(&self, line: usize) -> usize {
        self.lines.get(line).map(|l| l.chars().count()).unwrap_or(0)
    }

    fn chars(&self, line: usize) -> Vec<char> {
        self.lines
            .get(line)
            .map(|l| l.chars().collect())
            .unwrap_or_default()
    }

    /// The character span (start..end columns) of the word under `pos`, or the
    /// single character at `pos` when it is not part of an identifier.
    fn word_span(&self, pos: Pos) -> (usize, usize) {
        let chars = self.chars(pos.line);
        let len = chars.len();
        if len == 0 || pos.col >= len {
            return (len, len);
        }
        let col = pos.col.min(len - 1);
        if !crate::crayon_lang::is_word_continue(chars[col]) {
            return (col, col + 1);
        }
        let mut start = col;
        while start > 0 && crate::crayon_lang::is_word_continue(chars[start - 1]) {
            start -= 1;
        }
        let mut end = col + 1;
        while end < len && crate::crayon_lang::is_word_continue(chars[end]) {
            end += 1;
        }
        (start, end)
    }

    fn clamp_pos(&self, pos: Pos) -> Pos {
        let line = pos.line.min(self.lines.len().saturating_sub(1));
        Pos {
            line,
            col: pos.col.min(self.line_len(line)),
        }
    }

    fn selection(&self) -> Option<(Pos, Pos)> {
        let anchor = self.anchor?;
        if anchor == self.cursor {
            return None;
        }
        Some(if anchor < self.cursor {
            (anchor, self.cursor)
        } else {
            (self.cursor, anchor)
        })
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            lines: self.lines.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
        }
    }

    fn push_undo(&mut self) {
        self.undo.push(self.snapshot());
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn restore(&mut self, snap: Snapshot) {
        self.lines = snap.lines;
        self.cursor = snap.cursor;
        self.anchor = snap.anchor;
        self.modified = true;
        self.dirty = true;
        self.reset_blink();
        self.follow_cursor = true;
    }

    fn undo(&mut self) {
        if let Some(snap) = self.undo.pop() {
            let current = self.snapshot();
            self.redo.push(current);
            self.restore(snap);
        }
    }

    fn redo(&mut self) {
        if let Some(snap) = self.redo.pop() {
            let current = self.snapshot();
            self.undo.push(current);
            self.restore(snap);
        }
    }

    /// Insert text from the Insert menu, optionally placing the caret at a
    /// character offset inside the inserted text. The insertion replaces any
    /// selection and is a single undo step.
    pub fn insert_snippet(&mut self, snippet: &Snippet) -> bool {
        if snippet.text.is_empty() {
            return false;
        }
        let start = self
            .selection()
            .map(|(a, _)| a)
            .unwrap_or_else(|| self.clamp_pos(self.cursor));
        self.insert_text(&snippet.text);
        if let Some(caret) = snippet.caret {
            self.cursor = pos_after(
                start,
                &snippet.text,
                caret.min(snippet.text.chars().count()),
            );
        }
        self.anchor = None;
        self.preferred_col = None;
        self.follow_cursor = true;
        self.dirty = true;
        self.reset_blink();
        true
    }

    fn insert_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.push_undo();
        self.delete_selection_no_undo();
        let parts: Vec<&str> = text.split('\n').collect();
        let line = self.cursor.line;
        let col = self.cursor.col;
        let chars = self.chars(line);
        let prefix: String = chars[..col.min(chars.len())].iter().collect();
        let suffix: String = chars[col.min(chars.len())..].iter().collect();
        if parts.len() == 1 {
            self.lines[line] = format!("{prefix}{}{suffix}", parts[0]);
            self.cursor.col += parts[0].chars().count();
        } else {
            self.lines[line] = format!("{prefix}{}", parts[0]);
            let mut at = line + 1;
            for middle in &parts[1..parts.len() - 1] {
                self.lines.insert(at, (*middle).to_string());
                at += 1;
            }
            let last = parts[parts.len() - 1];
            self.lines.insert(at, format!("{last}{suffix}"));
            self.cursor = Pos {
                line: at,
                col: last.chars().count(),
            };
        }
        self.cursor = self.clamp_pos(self.cursor);
        self.after_edit();
    }

    fn newline(&mut self) {
        self.push_undo();
        self.delete_selection_no_undo();
        let line = self.cursor.line;
        let col = self.cursor.col;
        let chars = self.chars(line);
        let prefix: String = chars[..col.min(chars.len())].iter().collect();
        let suffix: String = chars[col.min(chars.len())..].iter().collect();
        let indent: String = chars.iter().take_while(|c| **c == ' ').collect();
        let trimmed = prefix.trim_end();
        let locale = self.script_locale();
        let openers = ["then", "loop", "else", "do", "repeat", "function"];
        let extra = if openers
            .iter()
            .any(|keyword| trimmed.ends_with(locale.localized_keyword(keyword)))
        {
            TAB
        } else {
            ""
        };
        self.lines[line] = prefix;
        let next = format!("{indent}{extra}{suffix}");
        self.cursor = Pos {
            line: line + 1,
            col: indent.chars().count() + extra.chars().count(),
        };
        self.lines.insert(line + 1, next);
        self.after_edit();
    }

    fn delete_selection_no_undo(&mut self) -> bool {
        let Some((a, b)) = self.selection() else {
            return false;
        };
        if a.line == b.line {
            let mut chars = self.chars(a.line);
            let end = b.col.min(chars.len());
            chars.drain(a.col.min(end)..end);
            self.lines[a.line] = chars.into_iter().collect();
        } else {
            let first = self.chars(a.line);
            let last = self.chars(b.line);
            let mut merged: String = first[..a.col.min(first.len())].iter().collect();
            merged.extend(&last[b.col.min(last.len())..]);
            self.lines[a.line] = merged;
            self.lines
                .drain(a.line + 1..=b.line.min(self.lines.len() - 1));
        }
        self.cursor = a;
        self.anchor = None;
        true
    }

    fn backspace(&mut self) {
        if self.selection().is_some() {
            self.push_undo();
            self.delete_selection_no_undo();
            self.after_edit();
            return;
        }
        if self.cursor.col > 0 {
            self.push_undo();
            let mut chars = self.chars(self.cursor.line);
            chars.remove(self.cursor.col - 1);
            self.lines[self.cursor.line] = chars.into_iter().collect();
            self.cursor.col -= 1;
        } else if self.cursor.line > 0 {
            self.push_undo();
            let prev = self.cursor.line - 1;
            let prev_len = self.line_len(prev);
            let current = self.lines.remove(self.cursor.line);
            self.lines[prev].push_str(&current);
            self.cursor = Pos {
                line: prev,
                col: prev_len,
            };
        }
        self.after_edit();
    }

    fn delete_forward(&mut self) {
        if self.selection().is_some() {
            self.push_undo();
            self.delete_selection_no_undo();
            self.after_edit();
            return;
        }
        if self.cursor.col < self.line_len(self.cursor.line) {
            self.push_undo();
            let mut chars = self.chars(self.cursor.line);
            chars.remove(self.cursor.col);
            self.lines[self.cursor.line] = chars.into_iter().collect();
        } else if self.cursor.line + 1 < self.lines.len() {
            self.push_undo();
            let next = self.lines.remove(self.cursor.line + 1);
            self.lines[self.cursor.line].push_str(&next);
        }
        self.after_edit();
    }

    fn selected_text(&self) -> Option<String> {
        let (a, b) = self.selection()?;
        if a.line == b.line {
            let chars = self.chars(a.line);
            return Some(
                chars[a.col.min(chars.len())..b.col.min(chars.len())]
                    .iter()
                    .collect(),
            );
        }
        let mut out = String::new();
        for line in a.line..=b.line {
            let chars = self.chars(line);
            let from = if line == a.line { a.col } else { 0 };
            let to = if line == b.line { b.col } else { chars.len() };
            out.extend(&chars[from.min(chars.len())..to.min(chars.len())]);
            if line != b.line {
                out.push('\n');
            }
        }
        Some(out)
    }

    fn copy(&mut self) {
        if let Some(text) = self.selected_text() {
            if let Some(clipboard) = &mut self.clipboard {
                let _ = clipboard.set_text(text);
            }
        }
    }

    fn cut(&mut self) {
        if self.selection().is_none() {
            return;
        }
        self.copy();
        self.push_undo();
        self.delete_selection_no_undo();
        self.after_edit();
    }

    fn paste(&mut self) {
        let text = self
            .clipboard
            .as_mut()
            .and_then(|clipboard| clipboard.get_text().ok());
        if let Some(text) = text {
            self.insert_text(&text);
        }
    }

    fn select_all(&mut self) {
        self.anchor = Some(Pos { line: 0, col: 0 });
        let last = self.lines.len().saturating_sub(1);
        self.cursor = Pos {
            line: last,
            col: self.line_len(last),
        };
        self.dirty = true;
        self.reset_blink();
        self.follow_cursor = true;
    }

    /// Save to a menu-chosen path and switch the authored file to it.
    pub fn save_as(&mut self, path: String) -> bool {
        let mut text = self.source();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        match std::fs::write(&path, text) {
            Ok(()) => {
                self.language = Language::from_path(Some(&path));
                self.path = Some(path.clone());
                self.modified = false;
                self.output.line(fill(
                    &self.ui_locale.app_text("editor.saved"),
                    &[("path", &path)],
                ));
                self.dirty = true;
                true
            }
            Err(error) => {
                self.output.error(fill(
                    &self.ui_locale.app_text("editor.save_failed"),
                    &[("path", &path), ("detail", &error.to_string())],
                ));
                self.poll_errors();
                false
            }
        }
    }

    pub fn save(&mut self) -> bool {
        let Some(path) = self.path.clone() else {
            self.output.error(self.ui_locale.app_text("editor.no_path"));
            self.poll_errors();
            return false;
        };
        let mut text = self.source();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        match std::fs::write(&path, text) {
            Ok(()) => {
                self.modified = false;
                self.output.line(fill(
                    &self.ui_locale.app_text("editor.saved"),
                    &[("path", &path)],
                ));
                true
            }
            Err(error) => {
                self.output.error(fill(
                    &self.ui_locale.app_text("editor.save_failed"),
                    &[("path", &path), ("detail", &error.to_string())],
                ));
                self.poll_errors();
                false
            }
        }
    }

    // ── Caret movement ──────────────────────────────────────────────────

    fn move_to(&mut self, pos: Pos, extend: bool) {
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = self.clamp_pos(pos);
        self.preferred_col = None;
        self.dirty = true;
        self.reset_blink();
        self.follow_cursor = true;
    }

    fn move_horizontal(&mut self, delta: i32, extend: bool) {
        if !extend {
            if let Some((a, b)) = self.selection() {
                self.move_to(if delta < 0 { a } else { b }, false);
                return;
            }
        }
        let mut pos = self.cursor;
        if delta < 0 {
            if pos.col > 0 {
                pos.col -= 1;
            } else if pos.line > 0 {
                pos.line -= 1;
                pos.col = self.line_len(pos.line);
            }
        } else if pos.col < self.line_len(pos.line) {
            pos.col += 1;
        } else if pos.line + 1 < self.lines.len() {
            pos.line += 1;
            pos.col = 0;
        }
        self.move_to(pos, extend);
    }

    fn move_vertical(&mut self, delta: i32, extend: bool) {
        let col = self.preferred_col.unwrap_or(self.cursor.col);
        let line = if delta < 0 {
            self.cursor.line.saturating_sub((-delta) as usize)
        } else {
            (self.cursor.line + delta as usize).min(self.lines.len().saturating_sub(1))
        };
        let pos = Pos {
            line,
            col: col.min(self.line_len(line)),
        };
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = pos;
        self.preferred_col = Some(col);
        self.dirty = true;
        self.reset_blink();
        self.follow_cursor = true;
    }

    fn move_home(&mut self, extend: bool) {
        let line = self.cursor.line;
        self.move_to(Pos { line, col: 0 }, extend);
    }

    fn move_end(&mut self, extend: bool) {
        let line = self.cursor.line;
        let col = self.line_len(line);
        self.move_to(Pos { line, col }, extend);
    }

    fn move_word(&mut self, delta: i32, extend: bool) {
        let chars = self.chars(self.cursor.line);
        let mut col = self.cursor.col;
        if delta < 0 {
            while col > 0 && chars[col - 1].is_whitespace() {
                col -= 1;
            }
            while col > 0 && !chars[col - 1].is_whitespace() {
                col -= 1;
            }
        } else {
            while col < chars.len() && !chars[col].is_whitespace() {
                col += 1;
            }
            while col < chars.len() && chars[col].is_whitespace() {
                col += 1;
            }
        }
        let line = self.cursor.line;
        self.move_to(Pos { line, col }, extend);
    }

    // ── Input ───────────────────────────────────────────────────────────

    pub fn handle_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                false
            }
            WindowEvent::KeyboardInput { event, .. } => self.handle_key(event),
            WindowEvent::Ime(Ime::Preedit(..)) => {
                self.ime_composing = true;
                true
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.ime_composing = false;
                self.insert_text(text);
                true
            }
            WindowEvent::Ime(Ime::Disabled) => {
                self.ime_composing = false;
                false
            }
            WindowEvent::Ime(_) => false,
            _ => false,
        }
    }

    fn handle_key(&mut self, event: &winit::event::KeyEvent) -> bool {
        if event.state != ElementState::Pressed {
            return false;
        }
        let shift = self.modifiers.shift_key();
        let primary = self.modifiers.super_key()
            || (self.modifiers.control_key() && !self.modifiers.alt_key());

        if primary {
            if let Key::Character(chars) = &event.logical_key {
                match chars.to_lowercase().as_str() {
                    "c" => {
                        self.copy();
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
                        self.select_all();
                        return true;
                    }
                    "z" => {
                        if shift {
                            self.redo();
                        } else {
                            self.undo();
                        }
                        return true;
                    }
                    "y" => {
                        self.redo();
                        return true;
                    }
                    "s" => {
                        self.save();
                        return true;
                    }
                    _ => {}
                }
            }
        }

        match &event.logical_key {
            Key::Named(NamedKey::Enter) => {
                if !event.repeat {
                    self.newline();
                }
                true
            }
            Key::Named(NamedKey::Backspace) => {
                self.backspace();
                true
            }
            Key::Named(NamedKey::Delete) => {
                self.delete_forward();
                true
            }
            Key::Named(NamedKey::Tab) => {
                self.insert_text(TAB);
                true
            }
            Key::Named(NamedKey::ArrowLeft) => {
                if primary {
                    self.move_word(-1, shift);
                } else {
                    self.move_horizontal(-1, shift);
                }
                true
            }
            Key::Named(NamedKey::ArrowRight) => {
                if primary {
                    self.move_word(1, shift);
                } else {
                    self.move_horizontal(1, shift);
                }
                true
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.move_vertical(-1, shift);
                true
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.move_vertical(1, shift);
                true
            }
            Key::Named(NamedKey::Home) => {
                if primary {
                    self.move_to(Pos { line: 0, col: 0 }, shift);
                } else {
                    self.move_home(shift);
                }
                true
            }
            Key::Named(NamedKey::End) => {
                if primary {
                    let last = self.lines.len().saturating_sub(1);
                    self.move_to(
                        Pos {
                            line: last,
                            col: self.line_len(last),
                        },
                        shift,
                    );
                } else {
                    self.move_end(shift);
                }
                true
            }
            Key::Named(NamedKey::PageUp) => {
                let step = self.geometry().visible.saturating_sub(1) as i32;
                self.move_vertical(-step, shift);
                true
            }
            Key::Named(NamedKey::PageDown) => {
                let step = self.geometry().visible.saturating_sub(1) as i32;
                self.move_vertical(step, shift);
                true
            }
            Key::Named(NamedKey::Space) => {
                if primary {
                    false
                } else {
                    self.insert_text(" ");
                    true
                }
            }
            Key::Character(_) => {
                if !primary {
                    if let Some(text) = &event.text {
                        self.insert_text(text);
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    pub fn mouse_moved(&mut self, x: f32, y: f32) -> bool {
        if let Some(grab) = self.panel_drag {
            let geo = self.geometry();
            let Some(sb) = self.panel_scrollbar_geometry(&geo) else {
                return false;
            };
            let travel = (sb.track_h - sb.thumb_h).max(0.001);
            let thumb_top = (y - grab).clamp(sb.track_top, sb.track_top + travel);
            let scroll =
                ((thumb_top - sb.track_top) / travel * sb.max_scroll).clamp(0.0, sb.max_scroll);
            self.panel_scroll = scroll;
            self.dirty = true;
            return true;
        }
        if let Some(grab) = self.scroll_drag {
            let geo = self.geometry();
            let Some(sb) = self.scrollbar_geometry(&geo) else {
                return false;
            };
            let travel = (sb.track_h - sb.thumb_h).max(0.001);
            let thumb_top = (y - grab).clamp(sb.track_top, sb.track_top + travel);
            let scroll =
                ((thumb_top - sb.track_top) / travel * sb.max_scroll).clamp(0.0, sb.max_scroll);
            self.scroll = scroll;
            self.scroll_target = scroll;
            self.scroll_anim = None;
            self.follow_cursor = false;
            self.dirty = true;
            return true;
        }
        if !self.mouse_selecting {
            return false;
        }
        let geo = self.geometry();
        let pos = self.pos_at(&geo, x, y);
        if let Some(anchor) = self.anchor {
            self.cursor = pos;
            if anchor == self.cursor {
                self.anchor = None;
            }
        } else {
            self.anchor = Some(self.cursor);
            self.cursor = pos;
        }
        self.follow_cursor = false;
        self.dirty = true;
        self.reset_blink();
        true
    }

    pub fn mouse_pressed(&mut self, x: f32, y: f32) -> bool {
        let geo = self.geometry();
        if let Some(sb) = self.panel_scrollbar_geometry(&geo) {
            let pad = config::EDITOR_SCROLLBAR_HIT_PAD;
            let x0 = sb.x - pad;
            let x1 = sb.x + config::EDITOR_SCROLLBAR_WIDTH + pad;
            let y0 = sb.track_top - pad;
            let y1 = sb.track_top + sb.track_h + pad;
            if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
                let on_thumb = y >= sb.thumb_top && y <= sb.thumb_top + sb.thumb_h;
                let travel = (sb.track_h - sb.thumb_h).max(0.001);
                let thumb_top = if on_thumb {
                    sb.thumb_top
                } else {
                    (y - sb.thumb_h * 0.5).clamp(sb.track_top, sb.track_top + travel)
                };
                let scroll =
                    ((thumb_top - sb.track_top) / travel * sb.max_scroll).clamp(0.0, sb.max_scroll);
                self.panel_scroll = scroll;
                self.panel_drag = Some((y - thumb_top).clamp(0.0, sb.thumb_h));
                self.dirty = true;
                return true;
            }
        }
        if self.panel_contains(&geo, y) {
            // The panel body is not text; a click there changes nothing.
            return false;
        }
        if y < config::EDITOR_HEADER_HEIGHT || y > geo.code_bottom {
            return false;
        }
        if let Some(sb) = self.scrollbar_geometry(&geo) {
            let pad = config::EDITOR_SCROLLBAR_HIT_PAD;
            let x0 = sb.x - pad;
            let x1 = sb.x + config::EDITOR_SCROLLBAR_WIDTH + pad;
            if x >= x0 && x <= x1 {
                let on_thumb = y >= sb.thumb_top && y <= sb.thumb_top + sb.thumb_h;
                let thumb_top = if on_thumb {
                    sb.thumb_top
                } else {
                    (y - sb.thumb_h * 0.5).clamp(
                        sb.track_top,
                        sb.track_top + (sb.track_h - sb.thumb_h).max(0.0),
                    )
                };
                let travel = (sb.track_h - sb.thumb_h).max(0.001);
                let scroll =
                    ((thumb_top - sb.track_top) / travel * sb.max_scroll).clamp(0.0, sb.max_scroll);
                self.scroll = scroll;
                self.scroll_target = scroll;
                self.scroll_anim = None;
                self.scroll_drag = Some((y - thumb_top).clamp(0.0, sb.thumb_h));
                self.mouse_selecting = false;
                self.follow_cursor = false;
                self.dirty = true;
                return true;
            }
        }
        if let Some(panel) = &geo.panel {
            let band_top = geo.code_top + panel.top - self.scroll;
            let band_bottom = band_top + panel.height;
            if y >= band_top && y < band_bottom {
                // The panel is not text; a click there changes nothing.
                return false;
            }
        }
        let pos = self.pos_at(&geo, x, y);
        let now = Instant::now();
        let same = self.last_click_pos == Some(pos)
            && self
                .last_click
                .is_some_and(|t| now.duration_since(t) < DOUBLE_CLICK_INTERVAL);
        self.click_count = if same {
            (self.click_count + 1).min(3)
        } else {
            1
        };
        self.last_click = Some(now);
        self.last_click_pos = Some(pos);
        match self.click_count {
            1 => {
                self.cursor = pos;
                self.anchor = Some(pos);
            }
            2 => {
                let (start, end) = self.word_span(pos);
                self.anchor = Some(Pos {
                    line: pos.line,
                    col: start,
                });
                self.cursor = Pos {
                    line: pos.line,
                    col: end,
                };
            }
            _ => {
                self.anchor = Some(Pos {
                    line: pos.line,
                    col: 0,
                });
                self.cursor = Pos {
                    line: pos.line,
                    col: self.line_len(pos.line),
                };
            }
        }
        // Arm drag-selection only for a plain single click; a double/triple
        // click has already produced a complete selection that a stray mouse
        // move during the press must not truncate.
        self.mouse_selecting = self.click_count == 1;
        self.follow_cursor = false;
        self.preferred_col = None;
        self.dirty = true;
        self.reset_blink();
        true
    }

    pub fn mouse_released(&mut self) -> bool {
        let mut changed = self.scroll_drag.take().is_some();
        if self.panel_drag.take().is_some() {
            changed = true;
        }
        if self.mouse_selecting {
            self.mouse_selecting = false;
            if self.anchor == Some(self.cursor) {
                self.anchor = None;
            }
            changed = true;
        }
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// Drop any mouse drag/selection that was active when the page flipped or
    /// the window lost focus.
    pub fn release_pointer(&mut self) {
        let dragged = self.scroll_drag.take().is_some();
        let panel_dragged = self.panel_drag.take().is_some();
        let selecting = self.mouse_selecting;
        self.mouse_selecting = false;
        self.click_count = 0;
        self.last_click = None;
        self.last_click_pos = None;
        if dragged || panel_dragged || selecting {
            self.dirty = true;
        }
    }

    #[cfg(test)]
    pub fn wheel_lines(&mut self, lines: f32) -> bool {
        self.wheel_lines_at(lines, -1.0)
    }

    /// Wheel scrolling for line-based devices. When the pointer is over the
    /// bottom error panel and it can scroll, the panel scrolls instead.
    pub fn wheel_lines_at(&mut self, lines: f32, pointer_y: f32) -> bool {
        if lines == 0.0 {
            return false;
        }
        let geo = self.geometry();
        if self.panel_contains(&geo, pointer_y) {
            let dy = lines * config::EDITOR_WHEEL_LINES_PER_NOTCH * geo.line_step;
            if self.scroll_panel_by(&geo, dy) {
                return true;
            }
        }
        let target =
            self.scroll_target - lines * config::EDITOR_WHEEL_LINES_PER_NOTCH * geo.line_step;
        self.follow_cursor = false;
        self.scroll_to_target(target, &geo, true)
    }

    #[cfg(test)]
    pub fn wheel_pixels(&mut self, dy: f32) -> bool {
        self.wheel_pixels_at(dy, -1.0)
    }

    /// Pixel-precise wheel scrolling (trackpad momentum). The bottom error
    /// panel scrolls when the pointer is over it and it has overflow.
    pub fn wheel_pixels_at(&mut self, dy: f32, pointer_y: f32) -> bool {
        if dy == 0.0 {
            return false;
        }
        let geo = self.geometry();
        if self.panel_contains(&geo, pointer_y) && self.scroll_panel_by(&geo, dy) {
            return true;
        }
        let max = self.max_scroll_px(&geo);
        let next = (self.scroll - dy).clamp(0.0, max);
        self.follow_cursor = false;
        if (next - self.scroll).abs() < 0.01 {
            return false;
        }
        self.scroll = next;
        self.scroll_target = next;
        self.scroll_anim = None;
        self.dirty = true;
        true
    }

    fn panel_contains(&self, geo: &Geo, y: f32) -> bool {
        geo.global_panel
            .as_ref()
            .is_some_and(|panel| y >= panel.top && y <= panel.top + panel.height)
    }

    /// Scroll the bottom panel by `dy` pixels (wheel semantics: positive
    /// scrolls up). Returns false when the panel has no overflow or is already
    /// at that end, so the wheel can fall through to the code.
    fn scroll_panel_by(&mut self, geo: &Geo, dy: f32) -> bool {
        let Some(panel) = geo.global_panel.as_ref() else {
            return false;
        };
        let max_scroll = (panel.natural_height - panel.height).max(0.0);
        if max_scroll <= 0.5 {
            return false;
        }
        let next = (panel.scroll - dy).clamp(0.0, max_scroll);
        if (next - panel.scroll).abs() < 0.01 {
            return false;
        }
        self.panel_scroll = next;
        self.dirty = true;
        true
    }

    fn pos_at(&self, geo: &Geo, x: f32, y: f32) -> Pos {
        let content_y = (y - geo.code_top + self.scroll).max(0.0);
        let line = geo.line_at_offset(content_y, self.lines.len());
        let chars = self.line_len(line);
        let col = ((x - geo.text_x) / geo.advance).round().max(0.0) as usize;
        Pos {
            line,
            col: col.min(chars),
        }
    }
}

/// Wrap an error message to the code width using the same glyph advances as
/// the renderer. Long tokens are split; embedded newlines start new lines.
fn wrap_panel_message(
    text: &mut TextEngine,
    message: &str,
    max_w: f32,
    attrs: &TextAttributes,
) -> Vec<String> {
    let max_w = max_w.max(1.0);
    let mut out = Vec::new();
    for paragraph in message.split('\n') {
        let chars: Vec<char> = paragraph.chars().collect();
        if chars.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut widths = Vec::with_capacity(chars.len());
        let mut buf = [0u8; 4];
        for ch in &chars {
            widths.push(text.advance((*ch).encode_utf8(&mut buf), attrs));
        }
        let mut start = 0;
        while start < chars.len() {
            while start < chars.len() && chars[start].is_whitespace() {
                start += 1;
            }
            if start >= chars.len() {
                break;
            }
            let mut end = start;
            let mut width = 0.0;
            let mut last_space = None;
            while end < chars.len() {
                let w = widths[end];
                if end > start && width + w > max_w {
                    break;
                }
                width += w;
                if chars[end].is_whitespace() {
                    last_space = Some(end);
                }
                end += 1;
            }
            let break_at = if end < chars.len() {
                match last_space {
                    Some(space) if space > start => space,
                    _ => end,
                }
            } else {
                end
            };
            let break_at = break_at.max(start + 1).min(chars.len());
            let line: String = chars[start..break_at].iter().collect();
            out.push(line.trim_end().to_string());
            start = break_at;
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Advance `start` by `chars` characters of `text`, following newlines.
fn pos_after(start: Pos, text: &str, chars: usize) -> Pos {
    let mut pos = start;
    for ch in text.chars().take(chars) {
        if ch == '\n' {
            pos.line += 1;
            pos.col = 0;
        } else {
            pos.col += 1;
        }
    }
    pos
}

fn split_source(source: &str) -> Vec<String> {
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    if normalized.is_empty() {
        return vec![String::new()];
    }
    normalized.split('\n').map(str::to_string).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tok {
    Plain,
    Comment,
    Str,
    Number,
    Keyword,
    Command,
}

fn token_color(kind: Tok) -> [u8; 3] {
    match kind {
        Tok::Plain => TEXT,
        Tok::Comment => COMMENT,
        Tok::Str => STRING,
        Tok::Number => NUMBER,
        Tok::Keyword => KEYWORD,
        Tok::Command => COMMAND,
    }
}

fn classify_word(word: &str, locale: &LocaleData) -> Tok {
    let lower = word.to_lowercase();
    if locale.canonical_keyword(&lower).is_some() {
        Tok::Keyword
    } else if locale.canonical_command(&lower).is_some() {
        Tok::Command
    } else {
        Tok::Plain
    }
}

fn tokenize(line: &str, locale: &LocaleData) -> Vec<(usize, usize, Tok)> {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let c = chars[i];
        if c == '-' && i + 1 < n && chars[i + 1] == '-' {
            out.push((i, n, Tok::Comment));
            break;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            let start = i;
            i += 1;
            while i < n {
                let ch = chars[i];
                i += 1;
                if ch == '\\' {
                    if i < n {
                        i += 1;
                    }
                } else if ch == quote {
                    break;
                }
            }
            out.push((start, i, Tok::Str));
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < n
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '.'
                    || chars[i] == '_'
                    || chars[i] == 'x'
                    || chars[i] == 'X')
            {
                i += 1;
            }
            out.push((start, i, Tok::Number));
            continue;
        }
        if crate::crayon_lang::is_word_start(c) {
            let start = i;
            i += 1;
            while i < n && crate::crayon_lang::is_word_continue(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            out.push((start, i, classify_word(&word, locale)));
            continue;
        }
        let start = i;
        i += 1;
        while i < n {
            let ch = chars[i];
            if (ch == '-' && i + 1 < n && chars[i + 1] == '-')
                || ch == '"'
                || ch == '\''
                || ch.is_ascii_digit()
                || crate::crayon_lang::is_word_start(ch)
            {
                break;
            }
            i += 1;
        }
        out.push((start, i, Tok::Plain));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        Editor::new(
            None,
            "line one\nline two",
            Output::windowed(),
            locales,
            english,
        )
    }

    #[test]
    fn word_span_selects_identifiers_and_single_punctuation() {
        let mut ed = editor();
        ed.lines = vec!["foo bar_baz 123 (x)".into()];
        assert_eq!(ed.word_span(Pos { line: 0, col: 1 }), (0, 3));
        assert_eq!(ed.word_span(Pos { line: 0, col: 6 }), (4, 11));
        assert_eq!(ed.word_span(Pos { line: 0, col: 13 }), (12, 15));
        assert_eq!(ed.word_span(Pos { line: 0, col: 16 }), (16, 17));
    }

    #[test]
    fn double_click_selection_survives_a_stray_mouse_move() {
        let mut ed = editor();
        let geo = ed.geometry();
        let y = geo.code_top + 0.5 * geo.line_step;
        let x = |col: usize| geo.text_x + col as f32 * geo.advance;
        // First click places the caret, second selects the word "line" (cols 0..4).
        ed.mouse_pressed(x(2), y);
        ed.mouse_released();
        ed.mouse_pressed(x(2), y);
        let word = (Pos { line: 0, col: 0 }, Pos { line: 0, col: 4 });
        assert_eq!(ed.selection(), Some(word));
        // A stray move mid-press must not truncate the selection.
        ed.mouse_moved(x(3), y);
        assert_eq!(ed.selection(), Some(word));
    }

    #[test]
    fn typing_enters_and_wraps_lines() {
        let mut ed = editor();
        ed.insert_text("hello ");
        assert_eq!(ed.lines[0], "hello line one");
        ed.newline();
        assert_eq!(ed.lines[0], "hello ");
        assert_eq!(ed.lines[1], "line one");
        assert_eq!(ed.lines[2], "line two");
        assert_eq!(ed.cursor, Pos { line: 1, col: 0 });
    }

    #[test]
    fn newline_copies_indentation() {
        let mut ed = editor();
        ed.lines = vec!["    loop".into()];
        ed.cursor = Pos { line: 0, col: 8 };
        ed.newline();
        assert_eq!(ed.lines[1], "        ");
        assert_eq!(ed.cursor.col, 8);
    }

    #[test]
    fn backspace_joins_lines() {
        let mut ed = editor();
        ed.cursor = Pos { line: 1, col: 0 };
        ed.backspace();
        assert_eq!(ed.lines, vec!["line oneline two".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 8 });
    }

    #[test]
    fn selection_cut_and_undo_restore() {
        let mut ed = editor();
        ed.anchor = Some(Pos { line: 0, col: 5 });
        ed.cursor = Pos { line: 0, col: 8 };
        assert_eq!(ed.selected_text().as_deref(), Some("one"));
        ed.push_undo();
        ed.delete_selection_no_undo();
        assert_eq!(ed.lines[0], "line ");
        ed.undo();
        assert_eq!(ed.lines[0], "line one");
    }

    #[test]
    fn new_documents_use_the_chosen_language() {
        let mut ed = editor();
        ed.insert_text("x");
        assert!(ed.is_modified());
        ed.new_document(Language::Lua);
        assert_eq!(ed.path(), None);
        assert!(matches!(ed.language(), Language::Lua));
        assert_eq!(ed.suggested_file_name(), "untitled.lua");
        assert!(ed.source().contains("pen(\"red\", 8)"), "{}", ed.source());
        assert!(!ed.is_modified());
        ed.new_document(Language::Crayon);
        assert!(matches!(ed.language(), Language::Crayon));
        assert_eq!(ed.suggested_file_name(), "untitled.crayon");
    }

    #[test]
    fn saving_clears_the_modified_flag() {
        let mut ed = editor();
        let dir = std::env::temp_dir().join(format!("crayon-editor-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("saved.lua");
        let path_text = path.to_string_lossy().into_owned();
        ed.insert_text("x");
        assert!(ed.is_modified());
        assert!(ed.save_as(path_text));
        assert!(!ed.is_modified());
        ed.insert_text("y");
        assert!(ed.is_modified());
        assert!(ed.save());
        assert!(!ed.is_modified());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_as_switches_the_authored_path() {
        let mut ed = editor();
        let dir = std::env::temp_dir().join(format!("crayon-editor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("saved.crayon");
        let path_text = path.to_string_lossy().into_owned();
        ed.save_as(path_text.clone());
        assert_eq!(ed.path(), Some(path_text.as_str()));
        assert!(matches!(ed.language(), Language::Crayon));
        let saved = std::fs::read_to_string(&path).expect("saved file");
        assert!(saved.contains("line one"), "{saved}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn error_line_is_highlighted_until_the_next_edit() {
        let mut ed = editor();
        ed.resize(1600, 1200);
        assert!(ed.render_if_dirty());
        let has = |canvas: &CrayonCanvas, color: [u8; 3]| {
            canvas
                .pixels
                .chunks_exact(4)
                .any(|p| p[0] == color[0] && p[1] == color[1] && p[2] == color[2])
        };
        assert!(!has(ed.canvas(), ERROR_LINE));
        ed.set_error(Some(2), "line two: oops".into());
        assert!(ed.render_if_dirty());
        assert!(has(ed.canvas(), ERROR_LINE), "error row should be tinted");
        ed.insert_text("x");
        assert!(ed.render_if_dirty());
        assert!(
            !has(ed.canvas(), ERROR_LINE),
            "editing clears the highlight"
        );
    }

    #[test]
    fn editor_renders_chrome_and_code() {
        let mut ed = editor();
        ed.resize(1600, 1200);
        assert!(ed.render_if_dirty());
        let c = ed.canvas();
        let pixel = |x: usize, y: usize| {
            let i = (y * 1600 + x) * 4;
            [c.pixels[i], c.pixels[i + 1], c.pixels[i + 2]]
        };
        assert_eq!(pixel(20, 20), HEADER_BG, "header strip");
        assert_eq!(pixel(20, 1190), [255, 255, 255], "no footer strip");
        let mut ink = false;
        'scan: for y in 70..600 {
            for x in 60..800 {
                let p = pixel(x, y);
                if p[0] < 120 && p[1] < 120 {
                    ink = true;
                    break 'scan;
                }
            }
        }
        assert!(ink, "code text should be rasterized");
    }

    #[test]
    fn tokenizer_marks_comments_strings_and_commands() {
        let locales = LocaleRegistry::embedded();
        let locale = locales.english();
        let kinds = tokenize("pen red -- hi", &locale);
        assert_eq!(kinds[0].2, Tok::Command);
        assert_eq!(kinds.last().unwrap().2, Tok::Comment);
        assert_eq!(tokenize("x = \"hey\"", &locale).last().unwrap().2, Tok::Str);
        assert_eq!(tokenize("loop", &locale).last().unwrap().2, Tok::Keyword);
    }

    #[test]
    fn source_round_trips() {
        let ed = editor();
        assert_eq!(ed.source(), "line one\nline two");
    }

    #[test]
    fn french_starter_carries_the_directive() {
        let registry = LocaleRegistry::embedded();
        let french = registry.resolve("fr").expect("french");
        let editor = Editor::starter(
            Output::windowed(),
            Arc::new(LocaleRegistry::load(None)),
            french,
        );
        assert!(
            editor.lines[0].starts_with("-- locale fr"),
            "{:?}",
            editor.lines[0]
        );
        assert!(
            editor.lines.iter().any(|line| line.contains("cercle")),
            "{:?}",
            editor.lines
        );
    }

    #[test]
    fn french_words_are_highlighted_from_the_directive_locale() {
        let registry = LocaleRegistry::embedded();
        let french = registry.resolve("fr").expect("french");
        assert_eq!(tokenize("si", &french).last().unwrap().2, Tok::Keyword);
        assert_eq!(tokenize("cercle", &french).last().unwrap().2, Tok::Command);
        assert_eq!(tokenize("pen", &french).last().unwrap().2, Tok::Plain);
    }

    #[test]
    fn accented_words_are_highlighted_from_the_directive_locale() {
        let registry = LocaleRegistry::embedded();
        let french = registry.resolve("fr").expect("french");
        let spanish = registry.resolve("es").expect("spanish");
        let german = registry.resolve("de").expect("german");
        assert_eq!(
            tokenize("épaisseur", &french).last().unwrap().2,
            Tok::Command
        );
        assert_eq!(tokenize("arrêter", &french).last().unwrap().2, Tok::Keyword);
        assert_eq!(tokenize("lápiz", &spanish).last().unwrap().2, Tok::Command);
        assert_eq!(
            tokenize("gefülltes_rechteck", &german).last().unwrap().2,
            Tok::Command
        );
    }

    #[test]
    fn russian_words_are_highlighted_from_the_directive_locale() {
        let registry = LocaleRegistry::embedded();
        let russian = registry.resolve("ru").expect("russian");
        assert_eq!(tokenize("если", &russian).last().unwrap().2, Tok::Keyword);
        assert_eq!(tokenize("круг", &russian).last().unwrap().2, Tok::Command);
        assert_eq!(tokenize("pen", &russian).last().unwrap().2, Tok::Plain);
        let spans = tokenize("если x", &russian);
        assert_eq!(spans[0], (0, 4, Tok::Keyword), "{spans:?}");
    }

    #[test]
    fn russian_starter_carries_the_directive() {
        let registry = Arc::new(LocaleRegistry::load(None));
        let russian = registry.resolve("ru").expect("russian");
        let editor = Editor::starter(Output::windowed(), registry, russian);
        assert!(
            editor.lines[0].starts_with("-- locale ru"),
            "{:?}",
            editor.lines[0]
        );
        assert!(
            editor.lines.iter().any(|line| line.contains("круг")),
            "{:?}",
            editor.lines
        );
        assert!(
            crate::crayon_lang::transpile(&editor.source(), LocaleRegistry::embedded(), None)
                .is_ok(),
            "{:?}",
            editor.lines
        );
    }

    #[test]
    fn newline_indents_after_russian_block_openers() {
        let registry = Arc::new(LocaleRegistry::load(None));
        let russian = registry.resolve("ru").expect("russian");
        let cases = [
            ("    цикл", "        "),
            ("если истина тогда", "    "),
            ("иначе", "    "),
            ("конец", ""),
        ];
        for (line, expected) in cases {
            let mut editor = Editor::new(
                None,
                &format!("-- locale ru\n{line}"),
                Output::windowed(),
                registry.clone(),
                russian.clone(),
            );
            let last = editor.lines.len() - 1;
            editor.cursor = Pos {
                line: last,
                col: editor.lines[last].chars().count(),
            };
            editor.newline();
            let next = &editor.lines[last + 1];
            assert!(next.starts_with(expected), "{line:?} -> {next:?}");
            assert_eq!(next.trim_start().len(), 0, "{line:?} -> {next:?}");
        }
    }

    #[test]
    fn lua_editor_ignores_a_locale_directive() {
        let registry = Arc::new(LocaleRegistry::load(None));
        let editor = Editor::new(
            Some("test.lua".into()),
            "-- locale ru\nкарандаш red",
            Output::windowed(),
            registry,
            Arc::new(LocaleRegistry::load(None)).english(),
        );
        assert_eq!(editor.script_locale().code, "en");
    }

    // ── Scrolling ────────────────────────────────────────────────────────

    fn long_editor(lines: usize) -> Editor {
        let mut ed = editor();
        ed.lines = (0..lines).map(|i| format!("line {i}")).collect();
        ed.resize(1000, 760);
        ed
    }

    fn settle(ed: &mut Editor) {
        let later = Instant::now() + Duration::from_millis(config::EDITOR_SCROLL_ANIM_MS + 5);
        ed.advance_scroll_at(later);
    }

    fn max_scroll(ed: &mut Editor) -> f32 {
        let geo = ed.geometry();
        ed.max_scroll_px(&geo)
    }

    #[test]
    fn wheel_lines_ease_and_clamp() {
        let mut ed = long_editor(300);
        let max = max_scroll(&mut ed);
        assert!(max > 0.0);
        assert!(ed.wheel_lines(-5.0));
        assert!(ed.scroll_anim.is_some(), "a line-notch should ease");
        assert_eq!(ed.scroll, 0.0, "it should not jump immediately");
        settle(&mut ed);
        assert!(ed.scroll > 0.0);
        assert!((ed.scroll - ed.scroll_target).abs() < 0.01);

        assert!(ed.wheel_lines(-1000.0));
        assert!((ed.scroll - max).abs() < 0.01, "huge jumps snap to the end");
        settle(&mut ed);
        assert!((ed.scroll - max).abs() < 0.01);
    }

    #[test]
    fn wheel_pixels_are_one_to_one_and_precise() {
        let mut ed = long_editor(100);
        let step = ed.geometry().line_step;
        ed.scroll = 3.0 * step;
        ed.scroll_target = ed.scroll;
        assert!(ed.wheel_pixels(37.5));
        assert!((ed.scroll - (3.0 * step - 37.5)).abs() < 0.01);
        assert!(ed.scroll_anim.is_none(), "trackpad deltas stay direct");
    }

    #[test]
    fn wheel_scrolling_does_not_snap_back_to_the_caret() {
        let mut ed = long_editor(100);
        ed.wheel_lines(-3.0);
        settle(&mut ed);
        let before = ed.scroll;
        assert!(before > 0.0);
        assert!(ed.render_if_dirty());
        assert!((ed.scroll - before).abs() < 0.01);
    }

    #[test]
    fn pos_at_handles_a_partial_top_row() {
        let mut ed = long_editor(50);
        let geo = ed.geometry();
        let step = geo.line_step;
        ed.scroll = 0.5 * step;
        let top = ed.pos_at(&geo, geo.text_x + 5.0, geo.code_top + 0.1 * step);
        assert_eq!(top.line, 0);
        let below = ed.pos_at(&geo, geo.text_x + 5.0, geo.code_top + 0.6 * step);
        assert_eq!(below.line, 1);
    }

    #[test]
    fn caret_follow_eases_into_view() {
        let mut ed = long_editor(100);
        let visible = ed.geometry().visible;
        ed.cursor = Pos {
            line: visible + 5,
            col: 0,
        };
        ed.follow_cursor = true;
        ed.dirty = true;
        assert!(ed.render_if_dirty());
        assert!(ed.scroll_anim.is_some(), "a nearby caret should ease");
        settle(&mut ed);
        let geo = ed.geometry();
        let step = geo.line_step;
        let view_h = geo.code_bottom - geo.code_top;
        let cursor = ed.cursor.line as f32;
        assert!(ed.scroll <= cursor * step + 0.01);
        assert!(ed.scroll + view_h >= (cursor + 1.0) * step - 0.01);
    }

    #[test]
    fn resize_clamps_scroll_and_keeps_the_cursor() {
        let mut ed = long_editor(100);
        ed.scroll = 1_000_000.0;
        ed.scroll_target = ed.scroll;
        ed.cursor = Pos { line: 42, col: 3 };
        ed.resize(600, 400);
        let max = max_scroll(&mut ed);
        assert!(ed.scroll <= max + 0.01);
        assert!(ed.scroll_target <= max + 0.01);
        assert_eq!(ed.cursor, Pos { line: 42, col: 3 });
    }

    #[test]
    fn scrollbar_drags_without_editing() {
        let mut ed = long_editor(200);
        ed.modified = false;
        let geo = ed.geometry();
        let sb = ed
            .scrollbar_geometry(&geo)
            .expect("long file has a scrollbar");
        let x = sb.x + config::EDITOR_SCROLLBAR_WIDTH * 0.5;
        let low = sb.track_top + sb.track_h - 1.0;
        assert!(ed.mouse_pressed(x, low));
        assert!(ed.scroll_drag.is_some());
        assert!(!ed.mouse_selecting);
        assert!(ed.scroll > 0.0);
        assert!(!ed.is_modified());
        assert!(ed.mouse_moved(x, sb.track_top));
        assert_eq!(ed.scroll, 0.0);
        assert!(ed.mouse_released());
        assert!(ed.scroll_drag.is_none());
        assert!(!ed.is_modified());
    }

    #[test]
    fn clicking_text_does_not_mark_the_document_modified() {
        let mut ed = long_editor(10);
        ed.modified = false;
        let geo = ed.geometry();
        assert!(ed.mouse_pressed(geo.text_x + 5.0, geo.code_top + 5.0));
        assert!(!ed.is_modified());
        assert!(ed.mouse_selecting);
    }

    #[test]
    fn short_buffers_have_no_scrollbar_and_do_not_scroll() {
        let mut ed = editor();
        ed.resize(1000, 760);
        let geo = ed.geometry();
        assert!(ed.scrollbar_geometry(&geo).is_none());
        assert!(!ed.wheel_lines(-3.0));
        assert!(!ed.wheel_pixels(20.0));
    }

    #[test]
    fn text_size_change_clamps_scroll_and_reveals_the_caret() {
        let mut ed = long_editor(200);
        let max = max_scroll(&mut ed);
        ed.scroll = max;
        ed.scroll_target = max;
        ed.cursor = Pos { line: 20, col: 0 };
        ed.set_text_size(EditorTextSize::Large);
        assert!(ed.render_if_dirty());
        settle(&mut ed);
        let geo = ed.geometry();
        let step = geo.line_step;
        let view_h = geo.code_bottom - geo.code_top;
        assert!(ed.scroll <= ed.max_scroll_px(&geo) + 0.01);
        assert!(ed.scroll <= 20.0 * step + 0.01);
        assert!(ed.scroll + view_h >= 21.0 * step - 0.01);
    }

    #[test]
    fn normal_output_is_not_shown_in_the_editor() {
        let mut ed = editor();
        ed.resize(1600, 1200);
        ed.output.line("hello from the window");
        assert!(ed.render_if_dirty());
        let geo = ed.geometry();
        assert!(geo.global_panel.is_none());
        assert!(ed.global_error.is_none());
        assert!(!canvas_has(&ed, ERROR_PANEL_BG));
    }

    fn canvas_has(ed: &Editor, color: [u8; 3]) -> bool {
        ed.canvas
            .pixels
            .chunks_exact(4)
            .any(|p| [p[0], p[1], p[2]] == color)
    }

    fn band_has(ed: &Editor, top: f32, bottom: f32, color: [u8; 3]) -> bool {
        let width = ed.canvas.width as usize;
        let height = ed.canvas.height as usize;
        let top = top.max(0.0) as usize;
        let bottom = (bottom.max(0.0) as usize).min(height);
        if top >= bottom {
            return false;
        }
        (top..bottom).any(|y| {
            (0..width).any(|x| {
                let i = (y * width + x) * 4;
                [
                    ed.canvas.pixels[i],
                    ed.canvas.pixels[i + 1],
                    ed.canvas.pixels[i + 2],
                ] == color
            })
        })
    }

    fn bottom_band_has(ed: &mut Editor, color: [u8; 3]) -> bool {
        let (top, bottom) = {
            let geo = ed.geometry();
            geo.global_panel
                .as_ref()
                .map(|panel| (panel.top, panel.top + panel.height))
                .unwrap_or((0.0, 0.0))
        };
        band_has(ed, top, bottom, color)
    }

    fn inline_band_has(ed: &mut Editor, color: [u8; 3]) -> bool {
        let (top, bottom) = {
            let geo = ed.geometry();
            match &geo.panel {
                Some(panel) => {
                    let top = geo.code_top + panel.top - ed.scroll;
                    (top, (top + panel.height).min(geo.code_bottom))
                }
                None => (0.0, 0.0),
            }
        };
        band_has(ed, top, bottom, color)
    }

    #[test]
    fn error_panel_wraps_to_the_code_width() {
        let mut ed = editor();
        ed.resize(640, 600);
        ed.set_error(Some(1), "word ".repeat(80));
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let max_w = geo.text_right - geo.text_x;
        assert!(panel.lines.len() > 1);
        for line in &panel.lines {
            assert!(!line.ends_with(' '), "{line:?}");
            let width = ed.text.advance(line, &geo.attrs);
            assert!(width <= max_w + 0.5, "{line:?} is {width} px wide");
        }
    }

    #[test]
    fn error_panel_splits_overlong_tokens() {
        let mut ed = editor();
        ed.resize(400, 600);
        ed.set_error(Some(1), "x".repeat(400));
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let max_w = geo.text_right - geo.text_x;
        assert!(panel.lines.len() > 1);
        let total: usize = panel.lines.iter().map(|line| line.chars().count()).sum();
        assert_eq!(total, 400);
        for line in &panel.lines {
            assert!(ed.text.advance(line, &geo.attrs) <= max_w + 0.5);
        }
    }

    #[test]
    fn error_panel_preserves_message_newlines() {
        let mut ed = editor();
        ed.resize(1000, 800);
        ed.set_error(Some(1), "first\nsecond".into());
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        assert_eq!(panel.lines, vec!["first".to_string(), "second".to_string()]);
    }

    #[test]
    fn error_panel_reflows_following_lines() {
        let mut ed = long_editor(20);
        ed.set_error(Some(3), "word ".repeat(60));
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let step = geo.line_step;
        let height = panel.height;
        assert!((geo.line_top(2) - 2.0 * step).abs() < 0.01);
        assert!((geo.line_top(3) - (3.0 * step + height)).abs() < 0.01);
        assert!((geo.line_top(4) - (4.0 * step + height)).abs() < 0.01);
        assert!((geo.content_height(20) - (20.0 * step + height)).abs() < 0.01);
        assert_eq!(geo.line_at_offset(geo.line_top(2) + 1.0, 20), 2);
        assert_eq!(geo.line_at_offset(geo.line_top(3) + 1.0, 20), 3);
        assert_eq!(geo.line_at_offset(panel.top + 1.0, 20), 3);
        assert!(ed.render_if_dirty());
        assert!(canvas_has(&ed, ERROR_PANEL_BG));
        let top = (geo.code_top + panel.top - ed.scroll).max(0.0) as usize;
        let bottom = (top + panel.height as usize).min(ed.canvas.height as usize);
        let left = geo.text_x as usize;
        let right = geo.text_right as usize;
        let width = ed.canvas.width as usize;
        let has_text = (top..bottom).any(|py| {
            (left..right).any(|px| {
                let i = (py * width + px) * 4;
                [
                    ed.canvas.pixels[i],
                    ed.canvas.pixels[i + 1],
                    ed.canvas.pixels[i + 2],
                ] == ERROR_TEXT
            })
        });
        assert!(
            has_text,
            "panel message should be drawn in full-size red text"
        );
    }

    #[test]
    fn error_panel_contributes_to_scroll_and_scrollbar() {
        let mut ed = long_editor(50);
        let before = max_scroll(&mut ed);
        ed.set_error(Some(1), "word ".repeat(200));
        let geo = ed.geometry();
        let height = geo.panel.as_ref().expect("error panel").height;
        let after = ed.max_scroll_px(&geo);
        assert!(before > 0.0);
        assert!((after - (before + height)).abs() < 0.1);
        let sb = ed.scrollbar_geometry(&geo).expect("scrollbar");
        assert!((sb.max_scroll - after).abs() < 0.01);
    }

    #[test]
    fn setting_an_error_reveals_its_panel() {
        let mut ed = long_editor(80);
        ed.resize(1000, 500);
        let last = ed.lines.len() - 1;
        ed.set_error(Some(last + 1), "short failure".into());
        assert!(ed.render_if_dirty());
        settle(&mut ed);
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let view_h = geo.code_bottom - geo.code_top;
        let top = geo.line_top(last) - ed.scroll;
        let bottom = panel.top + panel.height - ed.scroll;
        assert!(top >= -0.01);
        assert!(bottom <= view_h + 0.01);
    }

    #[test]
    fn oversized_error_panel_reveals_its_top() {
        let mut ed = long_editor(80);
        ed.resize(1000, 360);
        let last = ed.lines.len() - 1;
        ed.set_error(Some(last + 1), "word ".repeat(400));
        assert!(ed.render_if_dirty());
        settle(&mut ed);
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let view_h = geo.code_bottom - geo.code_top;
        assert!(panel.height > view_h);
        let top = geo.line_top(last) - ed.scroll;
        let panel_top = panel.top - ed.scroll;
        assert!(top >= 0.0 && top < view_h);
        assert!(panel_top >= 0.0 && panel_top < view_h);
    }

    #[test]
    fn error_panel_rewraps_on_resize_and_text_size() {
        let mut ed = long_editor(40);
        ed.resize(1200, 800);
        ed.set_error(Some(1), "word ".repeat(120));
        let wide = ed.geometry().panel.as_ref().expect("panel").lines.len();
        ed.resize(600, 800);
        let narrow = ed.geometry().panel.as_ref().expect("panel").lines.len();
        assert!(narrow > wide);
        ed.set_text_size(EditorTextSize::Large);
        let large = ed.geometry().panel.as_ref().expect("panel").lines.len();
        assert!(large >= narrow);
    }

    #[test]
    fn clicking_the_error_panel_is_ignored() {
        let mut ed = long_editor(20);
        ed.set_error(Some(3), "word ".repeat(60));
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let band_mid = geo.code_top + panel.top - ed.scroll + panel.height * 0.5;
        let before_cursor = ed.cursor;
        let before_anchor = ed.anchor;
        assert!(!ed.mouse_pressed(geo.text_x + 10.0, band_mid));
        assert_eq!(ed.cursor, before_cursor);
        assert_eq!(ed.anchor, before_anchor);
        assert_eq!(ed.pos_at(&geo, geo.text_x + 10.0, band_mid).line, 3);
        let line_y = geo.code_top + geo.line_top(2) - ed.scroll + 5.0;
        assert!(ed.mouse_pressed(geo.text_x + 10.0, line_y));
        assert_eq!(ed.cursor.line, 2);
    }

    #[test]
    fn inline_errors_are_not_duplicated_in_the_bottom_panel() {
        let mut ed = editor();
        ed.resize(1600, 1200);
        let message = "untitled.crayon:2: something went wrong".to_string();
        ed.output.error(message.clone());
        ed.set_error(Some(2), message);
        assert!(ed.render_if_dirty());
        let geo = ed.geometry();
        assert!(geo.panel.is_some());
        assert!(geo.global_panel.is_none());
        let code_bottom = geo.code_bottom;
        assert!(inline_band_has(&mut ed, ERROR_PANEL_BG));
        assert!(!band_has(
            &ed,
            code_bottom,
            ed.canvas.height as f32,
            ERROR_PANEL_BG
        ));
    }

    #[test]
    fn line_less_errors_appear_in_the_bottom_panel() {
        let mut ed = editor();
        ed.resize(1600, 1200);
        ed.set_error(None, "no line available".into());
        assert!(ed.render_if_dirty());
        let geo = ed.geometry();
        assert!(geo.panel.is_none());
        let panel = geo.global_panel.as_ref().expect("bottom panel");
        assert!(panel.top >= geo.code_bottom);
        assert!(bottom_band_has(&mut ed, ERROR_PANEL_BG));
        assert!(bottom_band_has(&mut ed, ERROR_TEXT));
    }

    // ── Global error panel ────────────────────────────────────────────────

    #[test]
    fn global_panel_wraps_to_the_code_width() {
        let mut ed = editor();
        ed.resize(640, 600);
        ed.set_error(None, "word ".repeat(80));
        let geo = ed.geometry();
        let panel = geo.global_panel.as_ref().expect("global panel");
        let max_w = geo.text_right - geo.text_x - config::EDITOR_SCROLLBAR_LANE;
        assert!(panel.lines.len() > 1);
        for line in &panel.lines {
            assert!(!line.ends_with(' '), "{line:?}");
            let width = ed.text.advance(line, &geo.attrs);
            assert!(width <= max_w + 0.5, "{line:?} is {width} px wide");
        }
    }

    #[test]
    fn global_panel_preserves_newlines() {
        let mut ed = editor();
        ed.resize(1000, 800);
        ed.set_error(None, "first\nsecond".into());
        let geo = ed.geometry();
        assert_eq!(
            geo.global_panel.as_ref().expect("global panel").lines,
            vec!["first".to_string(), "second".to_string()]
        );
    }

    #[test]
    fn global_panel_shrinks_and_restores_the_code_area() {
        let mut ed = long_editor(60);
        ed.resize(1000, 700);
        let (full_bottom, full_visible) = {
            let geo = ed.geometry();
            (geo.code_bottom, geo.visible)
        };
        ed.set_error(None, "global failure".into());
        assert!(ed.render_if_dirty());
        let geo = ed.geometry();
        let panel = geo.global_panel.as_ref().expect("global panel");
        assert!(geo.code_bottom <= full_bottom - panel.height);
        assert!(geo.visible <= full_visible);
        assert!((geo.code_bottom - (panel.top - config::EDITOR_PANEL_GAP)).abs() < 0.01);
        ed.insert_text("x");
        assert!(ed.render_if_dirty());
        let geo = ed.geometry();
        assert!(geo.global_panel.is_none());
        assert!((geo.code_bottom - full_bottom).abs() < 0.01);
    }

    #[test]
    fn global_panel_is_capped_at_half_the_editor_height() {
        let mut ed = editor();
        ed.resize(800, 400);
        ed.set_error(None, "word ".repeat(2000));
        let geo = ed.geometry();
        let panel = geo.global_panel.as_ref().expect("global panel");
        assert!(geo.code_bottom >= geo.code_top + geo.line_step - 0.01);
        let available = ed.canvas.height as f32 - config::EDITOR_BOTTOM_INSET;
        let max_h = available * config::EDITOR_GLOBAL_PANEL_MAX_FRACTION;
        assert!((panel.height - max_h).abs() < 0.01, "capped at half");
        let natural =
            config::EDITOR_ERROR_PANEL_PAD_Y * 2.0 + panel.lines.len() as f32 * geo.line_step;
        assert!(natural > panel.height, "a huge message should scroll");
        assert!(panel.natural_height > panel.height);
    }

    #[test]
    fn global_panel_scrolls_under_the_pointer() {
        let mut ed = long_editor(60);
        ed.resize(1000, 700);
        ed.set_error(None, "word ".repeat(400));
        let geo = ed.geometry();
        let panel = geo.global_panel.as_ref().expect("global panel");
        assert!(panel.natural_height > panel.height);
        let panel_y = panel.top + panel.height * 0.5;
        let code_y = geo.code_top + 5.0;
        let code_scroll = ed.scroll;
        assert!(ed.wheel_pixels_at(-40.0, panel_y));
        assert!(ed.panel_scroll > 0.0);
        assert_eq!(ed.scroll, code_scroll);

        let panel_scroll = ed.panel_scroll;
        assert!(ed.wheel_pixels_at(-40.0, code_y));
        assert_eq!(ed.panel_scroll, panel_scroll);
        assert!(ed.scroll > code_scroll);

        assert!(ed.render_if_dirty());
        assert!(
            bottom_band_has(&mut ed, SCROLLBAR_THUMB),
            "the panel scrollbar should be drawn when it overflows"
        );
    }

    #[test]
    fn global_panel_scroll_clamps_and_resets() {
        let mut ed = long_editor(60);
        ed.resize(1000, 700);
        ed.set_error(None, "word ".repeat(400));
        let geo = ed.geometry();
        let panel = geo.global_panel.as_ref().expect("global panel");
        let max_scroll = panel.natural_height - panel.height;
        assert!(max_scroll > 0.0);
        assert!(ed.wheel_pixels_at(-1_000_000.0, panel.top + 10.0));
        let geo = ed.geometry();
        let panel = geo.global_panel.as_ref().expect("global panel");
        assert!((ed.panel_scroll - (panel.natural_height - panel.height)).abs() < 0.01);

        ed.set_error(None, "another failure".into());
        assert_eq!(ed.panel_scroll, 0.0);
    }

    #[test]
    fn global_panel_scrollbar_drags() {
        let mut ed = long_editor(60);
        ed.resize(1000, 700);
        ed.set_error(None, "word ".repeat(400));
        let geo = ed.geometry();
        let sb = ed.panel_scrollbar_geometry(&geo).expect("panel scrollbar");
        assert!(sb.max_scroll > 0.0);
        let cursor = ed.cursor;
        let x = sb.x + config::EDITOR_SCROLLBAR_WIDTH * 0.5;
        let low = sb.track_top + sb.track_h - 1.0;
        assert!(ed.mouse_pressed(x, low));
        assert!(ed.panel_drag.is_some());
        assert!(!ed.mouse_selecting);
        assert_eq!(ed.cursor, cursor);
        assert!(ed.panel_scroll > 0.0);
        let before = ed.panel_scroll;
        assert!(ed.mouse_moved(x, sb.track_top));
        assert!(ed.panel_scroll < before);
        assert!(ed.mouse_released());
        assert!(ed.panel_drag.is_none());
    }

    #[test]
    fn global_panel_rewraps_on_resize_and_text_size() {
        let mut ed = editor();
        ed.resize(1200, 800);
        ed.set_error(None, "word ".repeat(120));
        let wide = ed
            .geometry()
            .global_panel
            .as_ref()
            .expect("global panel")
            .lines
            .len();
        ed.resize(600, 800);
        let narrow = ed
            .geometry()
            .global_panel
            .as_ref()
            .expect("global panel")
            .lines
            .len();
        assert!(narrow > wide);
        ed.set_text_size(EditorTextSize::Large);
        let large = ed
            .geometry()
            .global_panel
            .as_ref()
            .expect("global panel")
            .lines
            .len();
        assert!(large >= narrow);
    }

    #[test]
    fn newest_non_inline_error_is_shown() {
        let mut ed = editor();
        ed.resize(1000, 700);
        ed.output.error("first warning");
        ed.output.error("second failure");
        assert!(ed.render_if_dirty());
        assert_eq!(ed.global_error.as_deref(), Some("second failure"));
        assert!(ed.geometry().global_panel.is_some());
    }

    #[test]
    fn inline_and_global_errors_coexist() {
        let mut ed = editor();
        ed.resize(1000, 700);
        ed.output.error("settings warning");
        ed.output.error("inline failure");
        ed.set_error(Some(1), "inline failure".into());
        assert!(ed.render_if_dirty());
        let geo = ed.geometry();
        assert!(geo.panel.is_some());
        assert!(geo.global_panel.is_some());
        assert_eq!(ed.global_error.as_deref(), Some("settings warning"));
    }

    #[test]
    fn editing_clears_the_global_panel_without_resurfacing() {
        let mut ed = editor();
        ed.resize(1000, 700);
        ed.output.error("global failure");
        assert!(ed.render_if_dirty());
        assert!(ed.global_error.is_some());
        ed.insert_text("x");
        assert!(ed.render_if_dirty());
        assert!(ed.global_error.is_none());
        assert!(ed.geometry().global_panel.is_none());
        assert!(!ed.poll_errors());
        assert!(ed.geometry().global_panel.is_none());
    }

    #[test]
    fn save_without_a_path_reports_a_global_error() {
        let mut ed = editor();
        ed.resize(1000, 700);
        assert!(!ed.save());
        assert!(ed.global_error.is_some());
        assert!(ed.render_if_dirty());
        assert!(ed.geometry().global_panel.is_some());
    }

    #[test]
    fn errors_logged_before_the_editor_are_visible() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let output = Output::windowed();
        output.error("read failed before the editor");
        let mut ed = Editor::new(None, "line one", output, locales, english);
        assert!(ed.global_error.is_some());
        ed.resize(1000, 700);
        assert!(ed.render_if_dirty());
        assert!(ed.geometry().global_panel.is_some());
    }

    #[test]
    fn empty_global_errors_are_ignored() {
        let mut ed = editor();
        ed.resize(1000, 700);
        ed.output.error("   ");
        assert!(ed.render_if_dirty());
        assert!(ed.global_error.is_none());
        assert!(ed.geometry().global_panel.is_none());
        ed.set_error(None, String::new());
        assert!(ed.global_error.is_none());
    }

    #[test]
    fn clicking_the_global_panel_is_ignored() {
        let mut ed = editor();
        ed.resize(1000, 700);
        ed.set_error(None, "global failure".into());
        let geo = ed.geometry();
        let panel = geo.global_panel.as_ref().expect("global panel");
        let y = panel.top + panel.height * 0.5;
        let before = ed.cursor;
        assert!(!ed.mouse_pressed(geo.text_x + 10.0, y));
        assert_eq!(ed.cursor, before);
    }

    #[test]
    fn caret_stays_revealed_when_the_global_panel_appears() {
        let mut ed = long_editor(100);
        ed.resize(1000, 500);
        let visible = ed.geometry().visible;
        ed.cursor = Pos {
            line: visible.saturating_sub(1),
            col: 0,
        };
        ed.follow_cursor = true;
        ed.dirty = true;
        assert!(ed.render_if_dirty());
        settle(&mut ed);

        ed.set_error(None, "word ".repeat(120));
        assert!(ed.render_if_dirty());
        settle(&mut ed);
        let geo = ed.geometry();
        let view_h = geo.code_bottom - geo.code_top;
        let top = geo.line_top(ed.cursor.line);
        assert!(top + geo.line_step >= ed.scroll - 0.01);
        assert!(top <= ed.scroll + view_h + 0.01);
    }

    #[test]
    fn global_panel_contributes_to_scroll_and_scrollbar() {
        let mut ed = long_editor(60);
        ed.resize(1000, 700);
        let before = {
            let geo = ed.geometry();
            ed.max_scroll_px(&geo)
        };
        ed.set_error(None, "word ".repeat(120));
        let geo = ed.geometry();
        let after = ed.max_scroll_px(&geo);
        assert!(after > before);
        let sb = ed.scrollbar_geometry(&geo).expect("scrollbar");
        assert!((sb.max_scroll - after).abs() < 0.01);
    }

    #[test]
    fn editing_clears_the_error_panel() {
        let mut ed = long_editor(60);
        ed.set_error(Some(3), "word ".repeat(80));
        assert!(ed.render_if_dirty());
        assert!(canvas_has(&ed, ERROR_PANEL_BG));
        ed.insert_text("x");
        assert!(ed.render_if_dirty());
        assert!(ed.geometry().panel.is_none());
    }

    #[test]
    fn snippet_insertion_replaces_selection_and_places_caret() {
        let mut ed = editor();
        ed.anchor = Some(Pos { line: 0, col: 5 });
        ed.cursor = Pos { line: 0, col: 8 };
        assert!(ed.insert_snippet(&Snippet::with_caret("a\nb", 2)));
        assert_eq!(
            ed.lines,
            vec![
                "line a".to_string(),
                "b".to_string(),
                "line two".to_string()
            ]
        );
        assert_eq!(ed.cursor, Pos { line: 1, col: 0 });
        assert_eq!(ed.anchor, None);
        assert!(ed.is_modified());
    }

    #[test]
    fn snippet_insertion_is_one_undo_step() {
        let mut ed = editor();
        let before = ed.lines.clone();
        assert!(ed.insert_snippet(&Snippet::new("hello ")));
        assert_eq!(ed.cursor, Pos { line: 0, col: 6 });
        ed.undo();
        assert_eq!(ed.lines, before);
    }

    #[test]
    fn empty_snippet_is_a_no_op() {
        let mut ed = editor();
        let before = ed.source();
        assert!(!ed.insert_snippet(&Snippet::new("")));
        assert_eq!(ed.source(), before);
        assert!(ed.undo.is_empty());
    }
}
