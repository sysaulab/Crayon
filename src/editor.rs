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
use crate::output::{LineKind, Output};
use crate::preferences::EditorTextSize;
use crate::text::{TextAttributes, TextEngine};

const TAB: &str = "    ";

const GUTTER_BG: [u8; 3] = [242, 240, 234];
const CURRENT_LINE: [u8; 3] = [255, 249, 214];
const SELECTION: [u8; 3] = [203, 224, 250];
const HEADER_BG: [u8; 3] = [234, 231, 222];
const HEADER_TEXT: [u8; 3] = [58, 56, 50];
const HEADER_HINT: [u8; 3] = [118, 114, 103];
const FOOTER_BG: [u8; 3] = [40, 42, 38];
const FOOTER_TEXT: [u8; 3] = [212, 216, 207];
const FOOTER_ERROR: [u8; 3] = [255, 138, 128];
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

struct Geo {
    margin: f32,
    header: f32,
    footer: f32,
    gutter: f32,
    text_x: f32,
    code_top: f32,
    code_bottom: f32,
    line_step: f32,
    advance: f32,
    visible: usize,
    width: f32,
    height: f32,
    attrs: TextAttributes,
    small: TextAttributes,
    small_step: f32,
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
    scroll: usize,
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
    output_lines: Vec<(String, LineKind)>,
    output_version: u64,
    dirty: bool,
    text_size: EditorTextSize,
    locales: Arc<LocaleRegistry>,
    ui_locale: Arc<LocaleData>,
    /// The buffer differs from the file on disk (or was never saved).
    modified: bool,
    mouse_selecting: bool,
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
        let output_version = output.version();
        let mut editor = Self {
            path,
            language,
            lines,
            cursor: Pos::default(),
            anchor: None,
            scroll: 0,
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
            output_lines: Vec::new(),
            output_version,
            dirty: true,
            text_size: EditorTextSize::default(),
            locales,
            ui_locale,
            modified: false,
            mouse_selecting: false,
            ime_composing: false,
            error_line: None,
            error_message: None,
        };
        editor.poll_output();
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
        crate::crayon_lang::source_locale(&self.source(), &self.locales)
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
        self.scroll = 0;
        self.preferred_col = None;
        self.undo.clear();
        self.redo.clear();
        self.error_line = None;
        self.error_message = None;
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
        if self.canvas.width != w || self.canvas.height != h {
            self.canvas = CrayonCanvas::new(w.max(1), h.max(1));
            self.dirty = true;
        }
    }

    pub fn canvas(&self) -> &CrayonCanvas {
        &self.canvas
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Highlight a line and keep the explanation for the output strip.
    pub fn set_error(&mut self, line: Option<usize>, message: String) {
        self.error_message = Some(message);
        // Callers report 1-based source lines; the buffer indexes from zero.
        let index = line.map(|line| line.saturating_sub(1));
        self.error_line = index;
        if let Some(index) = index {
            let line = index.min(self.lines.len().saturating_sub(1));
            self.error_line = Some(line);
            self.cursor = Pos { line, col: 0 };
            self.anchor = None;
            self.preferred_col = None;
        }
        self.dirty = true;
        self.reset_blink();
    }

    pub fn clear_error(&mut self) {
        if self.error_line.take().is_some() || self.error_message.take().is_some() {
            self.dirty = true;
        }
    }

    /// Pick up transcript lines produced by scripts (`print`, errors, `help`).
    pub fn poll_output(&mut self) -> bool {
        let version = self.output.version();
        if version == self.output_version {
            return false;
        }
        self.output_version = version;
        self.output_lines.clear();
        for line in self.output.snapshot() {
            for part in line.text.split('\n') {
                self.output_lines.push((part.to_string(), line.kind));
            }
        }
        self.dirty = true;
        true
    }

    pub fn tick(&mut self) -> bool {
        let mut redraw = self.poll_output();
        if let Some(deadline) = self.next_blink {
            if Instant::now() >= deadline {
                self.caret_visible = !self.caret_visible;
                self.reset_blink();
                self.dirty = true;
                redraw = true;
            }
        }
        redraw
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.next_blink
    }

    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        self.caret_visible = focused;
        if focused {
            self.reset_blink();
        } else {
            self.next_blink = None;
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
        self.modified = true;
        self.dirty = true;
        self.reset_blink();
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
        let footer = config::EDITOR_FOOTER_HEIGHT;
        let gutter = (advance * 4.0 + 20.0).max(56.0);
        let code_top = header + 10.0;
        let code_bottom = (height - footer - 8.0).max(code_top + line_step);
        let visible = (((code_bottom - code_top) / line_step).floor() as usize).max(1);
        Geo {
            margin,
            header,
            footer,
            gutter,
            text_x: margin + gutter,
            code_top,
            code_bottom,
            line_step,
            advance,
            visible,
            width,
            height,
            attrs,
            small,
            small_step,
        }
    }

    fn ensure_cursor_visible(&mut self, geo: &Geo) {
        if self.cursor.line < self.scroll {
            self.scroll = self.cursor.line;
        } else if self.cursor.line >= self.scroll + geo.visible {
            self.scroll = self.cursor.line + 1 - geo.visible;
        }
        let max_scroll = self.lines.len().saturating_sub(geo.visible);
        self.scroll = self.scroll.min(max_scroll);
    }

    /// Redraw the editor page if anything changed. Returns true when the
    /// canvas was repainted (and therefore needs uploading).
    pub fn render_if_dirty(&mut self) -> bool {
        self.poll_output();
        if !self.dirty {
            return false;
        }
        self.redraw();
        self.dirty = false;
        true
    }

    fn redraw(&mut self) {
        let geo = self.geometry();
        self.ensure_cursor_visible(&geo);
        let width = geo.width as i32;
        let height = geo.height as i32;
        self.canvas.clear();

        // Page furniture.
        self.canvas
            .fill_rect(0, 0, width, geo.header as i32, HEADER_BG);
        self.canvas
            .fill_rect(0, geo.header as i32 - 2, width, 2, RULE);
        self.canvas.fill_rect(
            0,
            height - geo.footer as i32,
            width,
            geo.footer as i32,
            FOOTER_BG,
        );
        self.canvas.fill_rect(
            (geo.margin * 0.4) as i32,
            (geo.header + 4.0) as i32,
            geo.gutter as i32,
            (geo.code_bottom - geo.code_top) as i32,
            GUTTER_BG,
        );

        let selection = self.selection();
        let clip = (
            geo.text_x as i32 - 2,
            geo.code_top as i32,
            (geo.width - geo.text_x - geo.margin * 0.4) as i32,
            (geo.code_bottom - geo.code_top) as i32,
        );

        let script_locale = self.script_locale();
        for row in 0..geo.visible {
            let idx = self.scroll + row;
            if idx >= self.lines.len() {
                break;
            }
            let y = geo.code_top + row as f32 * geo.line_step;
            let text_y = y + 2.0;

            let error_here = self.error_line == Some(idx);
            if error_here {
                self.canvas.fill_rect(
                    geo.text_x as i32 - 4,
                    y as i32,
                    (geo.width - geo.text_x - geo.margin * 0.4) as i32,
                    geo.line_step as i32,
                    ERROR_LINE,
                );
            } else if idx == self.cursor.line {
                self.canvas.fill_rect(
                    geo.text_x as i32 - 4,
                    y as i32,
                    (geo.width - geo.text_x - geo.margin * 0.4) as i32,
                    geo.line_step as i32,
                    CURRENT_LINE,
                );
            }

            if let Some((a, b)) = selection {
                if idx >= a.line && idx <= b.line {
                    let chars = self.line_len(idx);
                    let from = if idx == a.line { a.col } else { 0 };
                    let to = if idx == b.line { b.col } else { chars };
                    if to > from {
                        self.canvas.fill_rect(
                            (geo.text_x + from as f32 * geo.advance) as i32,
                            (y + geo.line_step * 0.08) as i32,
                            ((to - from) as f32 * geo.advance) as i32,
                            (geo.line_step * 0.84) as i32,
                            SELECTION,
                        );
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
            self.text.draw(
                &mut self.canvas,
                &number,
                geo.text_x - geo.advance * 0.8 - number_w,
                text_y,
                &geo.attrs,
                number_color,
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
        }

        // Caret.
        if self.caret_visible && self.cursor.line >= self.scroll {
            let row = self.cursor.line - self.scroll;
            if row < geo.visible {
                let y = geo.code_top + row as f32 * geo.line_step;
                let x = geo.text_x + self.cursor.col as f32 * geo.advance;
                self.canvas.fill_rect(
                    x as i32 - 1,
                    (y + geo.line_step * 0.12) as i32,
                    3,
                    (geo.line_step * 0.76) as i32,
                    CARET,
                );
            }
        }

        self.draw_header(&geo);
        self.draw_footer(&geo);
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

    fn draw_footer(&mut self, geo: &Geo) {
        let top = geo.height - geo.footer;
        let max_chars = ((geo.width - geo.margin * 2.0) / geo.advance).max(8.0) as usize;
        let clip = (
            geo.margin as i32,
            top as i32,
            (geo.width - geo.margin * 2.0) as i32,
            geo.footer as i32,
        );
        let mut y = top + 10.0;
        let mut remaining = config::EDITOR_OUTPUT_LINES;
        if let Some(message) = self.error_message.clone() {
            let shown: String = message.chars().take(max_chars).collect();
            self.text.draw_clipped(
                &mut self.canvas,
                &shown,
                geo.margin,
                y,
                &geo.small,
                FOOTER_ERROR,
                clip,
            );
            y += geo.small_step;
            remaining = remaining.saturating_sub(1);
        }
        if self.output_lines.is_empty() {
            if self.error_message.is_none() {
                let hint = self.ui_locale.app_text("editor.empty_hint");
                let hint = hint.as_str();
                self.text.draw_clipped(
                    &mut self.canvas,
                    hint,
                    geo.margin,
                    y,
                    &geo.small,
                    FOOTER_TEXT,
                    clip,
                );
            }
            return;
        }
        let take = remaining.max(1);
        let start = self.output_lines.len().saturating_sub(take);
        for (text, kind) in &self.output_lines[start..] {
            let color = match kind {
                LineKind::Error => FOOTER_ERROR,
                LineKind::Normal => FOOTER_TEXT,
            };
            let shown: String = text.chars().take(max_chars).collect();
            self.text.draw_clipped(
                &mut self.canvas,
                &shown,
                geo.margin,
                y,
                &geo.small,
                color,
                clip,
            );
            y += geo.small_step;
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
        let extra = if trimmed.ends_with("then")
            || trimmed.ends_with("loop")
            || trimmed.ends_with("else")
            || trimmed.ends_with("do")
            || trimmed.ends_with("repeat")
            || trimmed.ends_with("function")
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
                false
            }
        }
    }

    pub fn save(&mut self) -> bool {
        let Some(path) = self.path.clone() else {
            self.output.error(self.ui_locale.app_text("editor.no_path"));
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
        self.dirty = true;
        self.reset_blink();
        true
    }

    pub fn mouse_pressed(&mut self, x: f32, y: f32) -> bool {
        let geo = self.geometry();
        if y < config::EDITOR_HEADER_HEIGHT || y > geo.code_bottom {
            return false;
        }
        let pos = self.pos_at(&geo, x, y);
        self.cursor = pos;
        self.anchor = Some(pos);
        self.mouse_selecting = true;
        self.after_edit();
        true
    }

    pub fn mouse_released(&mut self) -> bool {
        if self.mouse_selecting {
            self.mouse_selecting = false;
            if self.anchor == Some(self.cursor) {
                self.anchor = None;
            }
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn wheel(&mut self, lines: f32) -> bool {
        let geo = self.geometry();
        let max_scroll = self.lines.len().saturating_sub(geo.visible);
        let next = (self.scroll as f32 - lines).round().max(0.0) as usize;
        let next = next.min(max_scroll);
        if next != self.scroll {
            self.scroll = next;
            self.dirty = true;
            return true;
        }
        false
    }

    fn pos_at(&self, geo: &Geo, x: f32, y: f32) -> Pos {
        let line = if y < geo.code_top {
            0
        } else {
            self.scroll + ((y - geo.code_top) / geo.line_step).floor() as usize
        };
        let line = line.min(self.lines.len().saturating_sub(1));
        let chars = self.line_len(line);
        let col = ((x - geo.text_x) / geo.advance).round().max(0.0) as usize;
        Pos {
            line,
            col: col.min(chars),
        }
    }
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
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            i += 1;
            while i < n && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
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
                || ch.is_ascii_alphabetic()
                || ch == '_'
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
            Output::transcript(),
            locales,
            english,
        )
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
            let i = ((y * 1600 + x) * 4) as usize;
            [c.pixels[i], c.pixels[i + 1], c.pixels[i + 2]]
        };
        assert_eq!(pixel(20, 20), HEADER_BG, "header strip");
        assert_eq!(pixel(20, 1190), FOOTER_BG, "output strip");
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
        let french = registry.resolve("fr_CA").expect("french");
        let editor = Editor::starter(
            Output::transcript(),
            Arc::new(LocaleRegistry::load(None)),
            french,
        );
        assert!(
            editor.lines[0].starts_with("-- locale fr_CA"),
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
        let french = registry.resolve("fr_CA").expect("french");
        assert_eq!(tokenize("si", &french).last().unwrap().2, Tok::Keyword);
        assert_eq!(tokenize("cercle", &french).last().unwrap().2, Tok::Command);
        assert_eq!(tokenize("pen", &french).last().unwrap().2, Tok::Plain);
    }
}
