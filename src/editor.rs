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
use crate::crapp::session::{ProjectPrompt, ProjectPromptKind, ProjectSession, ProjectSurface};
use crate::crapp::CrappDocument;
use crate::i18n::{fill, LocaleData, LocaleRegistry};
use crate::output::Output;
use crate::preferences::EditorTextSize;
use crate::text::{LineLayout, TextAttributes, TextEngine};

const TAB: &str = "    ";

/// Block closers that align with their opener when typed as a line's first
/// word.
const BLOCK_CLOSERS: [&str; 4] = ["end", "until", "else", "elseif"];

/// Characters one outdent removes: a leading tab, or up to `TAB`'s width of
/// leading spaces (fewer when that is all the line has). Zero when the line is
/// not indented.
fn outdent_width(line: &str) -> usize {
    if line.starts_with('\t') {
        return 1;
    }
    line.chars()
        .take_while(|c| *c == ' ')
        .take(TAB.len())
        .count()
}

fn point_in(x: f32, y: f32, rect: (f32, f32, f32, f32)) -> bool {
    x >= rect.0 && x <= rect.2 && y >= rect.1 && y <= rect.3
}

fn detail_insert_text(value: &mut String, cursor: &mut usize, text: &str) {
    let count = value.chars().count();
    let pos = (*cursor).min(count);
    let byte = value
        .char_indices()
        .nth(pos)
        .map(|(index, _)| index)
        .unwrap_or(value.len());
    value.insert_str(byte, text);
    *cursor = pos + text.chars().count();
}

fn detail_backspace(value: &mut String, cursor: &mut usize) {
    if *cursor == 0 {
        return;
    }
    let count = value.chars().count();
    let pos = (*cursor).min(count);
    if let Some((byte, _)) = value.char_indices().nth(pos.saturating_sub(1)) {
        let end = value
            .char_indices()
            .nth(pos)
            .map(|(index, _)| index)
            .unwrap_or(value.len());
        value.replace_range(byte..end, "");
        *cursor = pos - 1;
    }
}

fn detail_delete(value: &mut String, cursor: &mut usize) {
    let count = value.chars().count();
    let pos = (*cursor).min(count);
    if pos >= count {
        return;
    }
    let start = value
        .char_indices()
        .nth(pos)
        .map(|(index, _)| index)
        .unwrap_or(value.len());
    let end = value
        .char_indices()
        .nth(pos + 1)
        .map(|(index, _)| index)
        .unwrap_or(value.len());
    value.replace_range(start..end, "");
}

/// Keys that would edit a read-only bundled project.
fn block_in_read_only(event: &winit::event::KeyEvent, primary: bool) -> bool {
    match &event.logical_key {
        Key::Character(chars) => {
            if primary {
                matches!(chars.to_lowercase().as_str(), "v" | "x" | "z" | "y")
            } else {
                true
            }
        }
        Key::Named(NamedKey::Backspace)
        | Key::Named(NamedKey::Delete)
        | Key::Named(NamedKey::Enter)
        | Key::Named(NamedKey::Tab) => true,
        _ => false,
    }
}

fn human_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// Leading indentation width in characters (spaces and tabs).
fn indent_len(chars: &[char]) -> usize {
    chars.iter().take_while(|c| matches!(c, ' ' | '\t')).count()
}

/// True when `word` is the document's spelling of a block closer.
fn is_closer_word(locale: &LocaleData, word: &str) -> bool {
    BLOCK_CLOSERS
        .iter()
        .any(|keyword| locale.localized_keyword(keyword) == word)
}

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
const ERROR_PANEL_COPIED_BG: [u8; 3] = [228, 243, 224];
const ERROR_PANEL_COPIED_ACCENT: [u8; 3] = [58, 140, 64];
const SCROLLBAR_TRACK: [u8; 3] = [232, 229, 220];
const SCROLLBAR_THUMB: [u8; 3] = [178, 173, 161];
const FIND_BAR_BG: [u8; 3] = [246, 243, 234];
const FIND_MATCH: [u8; 3] = [255, 240, 170];
const FIND_MATCH_ACTIVE: [u8; 3] = [255, 199, 92];
const FOLDED_HEADER_BG: [u8; 3] = [246, 243, 234];
const PANEL_SELECTED: [u8; 3] = [238, 231, 214];
const PANEL_HOVER: [u8; 3] = [248, 244, 234];
const PANEL_DIVIDER: [u8; 3] = [214, 208, 195];
const PANEL_BUTTON_BG: [u8; 3] = [247, 243, 234];
const PANEL_BUTTON_BORDER: [u8; 3] = [207, 200, 186];
const PANEL_TEXT: [u8; 3] = [58, 54, 48];
const PANEL_MUTED: [u8; 3] = [128, 121, 110];
const PANEL_ACCENT: [u8; 3] = [214, 92, 38];
const CARD: [u8; 3] = [252, 249, 242];
const CARD_SELECTED: [u8; 3] = [255, 243, 214];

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

/// Why a project entry could not be converted to Lua.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConvertToLuaError {
    pub entry: Option<String>,
    pub line: Option<usize>,
    pub detail: String,
}

impl ConvertToLuaError {
    fn new(entry: Option<&str>, line: Option<usize>, detail: impl Into<String>) -> Self {
        Self {
            entry: entry.map(str::to_string),
            line,
            detail: detail.into(),
        }
    }

    pub fn message(&self) -> String {
        match (&self.entry, self.line) {
            (Some(entry), Some(line)) => format!("{entry}:{line}: {}", self.detail),
            (Some(entry), None) => format!("{entry}: {}", self.detail),
            (None, Some(line)) => format!("{line}: {}", self.detail),
            (None, None) => self.detail.clone(),
        }
    }
}

/// Pick a free `<stem>.lua`, then `<stem>-2.lua`, `<stem>-3.lua`, … in the
/// entry's directory. The stem is capped so the final component stays within
/// the container's 255-byte path-component limit.
fn converted_lua_path(project: &crate::crapp::CrappProject, entry: &str) -> String {
    let (parent, name) = crate::crapp::paths::split_parent(entry);
    let stem = std::path::Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("main");
    let mut stem = stem.to_string();
    while stem.len() > 200 {
        stem.pop();
    }
    if stem.is_empty() {
        stem = "main".to_string();
    }
    for suffix in 1..=9999u32 {
        let name = if suffix == 1 {
            format!("{stem}.lua")
        } else {
            format!("{stem}-{suffix}.lua")
        };
        let candidate = crate::crapp::paths::join(parent, &name);
        if !project.is_file(&candidate) && !project.is_dir(&candidate) {
            return candidate;
        }
    }
    crate::crapp::paths::join(parent, &format!("{stem}-9999.lua"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub(crate) fn from_path(path: Option<&str>) -> Self {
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
pub(crate) struct Pos {
    pub(crate) line: usize,
    pub(crate) col: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    pub(crate) lines: Vec<String>,
    pub(crate) cursor: Pos,
    pub(crate) anchor: Option<Pos>,
}

/// The text/undo/scroll state of one open project file. The active document
/// lives in `Editor`; inactive documents are stashed in `ProjectSession`.
#[derive(Clone, Debug)]
pub struct EditorDocumentState {
    pub(crate) lines: Vec<String>,
    pub(crate) cursor: Pos,
    pub(crate) anchor: Option<Pos>,
    pub(crate) auto_dedented: Option<(usize, usize)>,
    pub(crate) scroll: f32,
    pub(crate) scroll_target: f32,
    pub(crate) follow_cursor: bool,
    pub(crate) preferred_col: Option<usize>,
    pub(crate) undo: Vec<Snapshot>,
    pub(crate) redo: Vec<Snapshot>,
    pub(crate) modified: bool,
    pub(crate) error_line: Option<usize>,
    pub(crate) error_message: Option<String>,
    pub(crate) global_error: Option<String>,
    pub(crate) seen_error_seq: u64,
    pub(crate) panel_scroll: f32,
    pub(crate) panel_copy_flash: Option<Instant>,
    pub(crate) header_len: usize,
    pub(crate) header_collapsed: bool,
}

impl EditorDocumentState {
    /// A fresh state for `source`, as if the file had just been loaded.
    pub(crate) fn from_source(source: &str, seen_error_seq: u64) -> Self {
        Self {
            lines: split_source(source),
            cursor: Pos::default(),
            anchor: None,
            auto_dedented: None,
            scroll: 0.0,
            scroll_target: 0.0,
            follow_cursor: false,
            preferred_col: None,
            undo: Vec::new(),
            redo: Vec::new(),
            modified: false,
            error_line: None,
            error_message: None,
            global_error: None,
            seen_error_seq,
            panel_scroll: 0.0,
            panel_copy_flash: None,
            header_len: 0,
            header_collapsed: false,
        }
    }
}

/// The active file inside a hosted `.crapp` project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberView {
    pub path: String,
}

/// One case-insensitive substring match, in Unicode scalar columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FindMatch {
    line: usize,
    start: usize,
    end: usize,
}

/// Editor caret/selection/scroll to restore when a matchless Find closes.
#[derive(Clone, Copy)]
struct FindOrigin {
    cursor: Pos,
    anchor: Option<Pos>,
    scroll: f32,
    scroll_target: f32,
}

/// Which input of the Find & Replace bar has the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FindField {
    Query,
    Replace,
}

/// State for the in-editor Find bar.
struct FindState {
    query: String,
    /// Replacement text; the second row is only drawn when `replace_visible`.
    replacement: String,
    focus: FindField,
    replace_visible: bool,
    /// Sorted by (line, start) and non-overlapping.
    matches: Vec<FindMatch>,
    active: usize,
    origin: FindOrigin,
    /// Caret or selection start when Find opened.
    search_from: Pos,
    /// A prefilled query is conceptually selected: the next edit replaces it.
    replace_on_type: bool,
}

/// State for the in-editor Rename prompt.
struct RenameState {
    input: String,
    /// The prefilled name is selected; the next edit replaces it.
    replace_on_type: bool,
    /// Localized validation/file-operation message shown in the bar.
    error: Option<String>,
    /// Enter was pressed; waiting for the App to perform the file operation.
    committing: bool,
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
    /// 0-based display row the panel follows.
    anchor_row: usize,
    /// Content-space top of the panel, `(anchor_row + 1) * line_step`.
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

/// Docked Find bar geometry under the header.
#[derive(Clone, Copy)]
struct FindBar {
    top: f32,
    height: f32,
    /// Present in replace mode: the two right-aligned buttons and the right
    /// edge available to the text fields.
    replace: Option<ReplaceBarLayout>,
}

#[derive(Clone, Copy)]
struct ReplaceBarLayout {
    text_right: f32,
    replace_button: (f32, f32, f32, f32),
    replace_all_button: (f32, f32, f32, f32),
}

/// A folded leading comment header: the hidden prefix is replaced by one
/// summary display row.
#[derive(Clone, Copy, Debug, Default)]
struct HeaderFold {
    active: bool,
    hidden: usize,
}

impl HeaderFold {
    fn rows(&self, total: usize) -> usize {
        if self.active {
            total.saturating_sub(self.hidden) + 1
        } else {
            total
        }
    }

    fn summary(&self, row: usize) -> bool {
        self.active && row == 0
    }

    fn row_to_line(&self, row: usize, total: usize) -> Option<usize> {
        if self.active {
            if row == 0 {
                None
            } else {
                let line = self.hidden + row - 1;
                (line < total).then_some(line)
            }
        } else {
            (row < total).then_some(row)
        }
    }

    fn line_to_row(&self, line: usize, total: usize) -> Option<usize> {
        if line >= total {
            return None;
        }
        if self.active {
            if line < self.hidden {
                None
            } else {
                Some(line - self.hidden + 1)
            }
        } else {
            Some(line)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelCommand {
    NewFile,
    NewFolder,
    Import,
    Rename,
    Delete,
    SetEntry,
    SetIcon,
}

struct ContextMenu {
    commands: Vec<PanelCommand>,
    labels: Vec<String>,
    rects: Vec<(f32, f32, f32, f32)>,
    rect: (f32, f32, f32, f32),
    hover: Option<usize>,
}

struct PanelRow {
    rect: (f32, f32, f32, f32),
    path: String,
    name: String,
    depth: usize,
    is_dir: bool,
    size: u64,
    reference: Option<&'static str>,
    selected: bool,
    modified: bool,
}

struct ProjectPanelLayout {
    left: f32,
    tabs: [((f32, f32, f32, f32), ProjectSurface); 2],
    rows: Vec<PanelRow>,
    rows_top: f32,
    rows_bottom: f32,
    max_scroll: f32,
    scrollbar: Option<(f32, f32, f32, f32)>,
    prompt: Option<(f32, f32, f32, f32)>,
}

struct Geo {
    margin: f32,
    header: f32,
    /// Left edge of the editing surface (0 without a project panel).
    left: f32,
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
    /// Docked Find bar, when Find is open.
    find_bar: Option<FindBar>,
    /// Find & Replace buttons, when the two-row bar is open.
    replace_bar: Option<ReplaceBarLayout>,
    /// Folded leading comment header for this frame.
    fold: HeaderFold,
    /// Number of display rows (buffer lines minus hidden lines, plus summary).
    rows: usize,
    /// Hit rectangle for the header fold toggle in the chrome.
    header_toggle: Option<(f32, f32, f32, f32)>,
}

impl Geo {
    fn panel_height(&self) -> f32 {
        self.panel.as_ref().map_or(0.0, |panel| panel.height)
    }

    /// Content-space height of all display rows plus the inline panel.
    fn content_height(&self, rows: usize) -> f32 {
        rows as f32 * self.line_step + self.panel_height()
    }

    /// Content-space top of display row `row`, before scrolling. Rows after
    /// the error panel are shifted down by its height.
    fn line_top(&self, row: usize) -> f32 {
        let shift = match &self.panel {
            Some(panel) if row > panel.anchor_row => panel.height,
            _ => 0.0,
        };
        row as f32 * self.line_step + shift
    }

    /// Map a content-space y back to a display row. The panel band maps to the
    /// row that follows the error row, which keeps selection drags continuous.
    fn line_at_offset(&self, offset: f32, rows: usize) -> usize {
        let last = rows.saturating_sub(1);
        let offset = offset.max(0.0);
        if let Some(panel) = &self.panel {
            if offset >= panel.top && offset < panel.top + panel.height {
                return (panel.anchor_row + 1).min(last);
            }
            if offset >= panel.top + panel.height {
                return (((offset - panel.height) / self.line_step).floor() as usize).min(last);
            }
        }
        ((offset / self.line_step).floor() as usize).min(last)
    }
}

fn starter_source(_locale: &LocaleData) -> String {
    STARTER.to_string()
}

/// The starter program written into a newly created loose script. Loose
/// scripts are v1 English, so the starter is canonical English.
pub fn new_file_source(language: Language, _locale: &LocaleData) -> String {
    match language {
        Language::Crayon => STARTER.to_string(),
        Language::Lua => LUA_STARTER.to_string(),
    }
}

/// The localized starter used by a newly created `.crapp` project. The
/// project manifest carries the matching `[localization.language]` aliases.
pub fn new_project_source(locale: &LocaleData) -> String {
    let mut body = if locale.is_english() {
        STARTER.to_string()
    } else if let Some(body) = &locale.starter {
        body.trim_start_matches('\n').to_string()
    } else {
        format!("-- {}\n", locale.app_text("editor.empty_hint"))
    };
    if !body.ends_with('\n') {
        body.push('\n');
    }
    body
}

/// The manifest alias table for a newly created localized project.
pub fn project_language_aliases(locale: &LocaleData) -> std::collections::BTreeMap<String, String> {
    let mut aliases = std::collections::BTreeMap::new();
    for (canonical, word) in &locale.keyword_local {
        if canonical != word {
            aliases.insert(canonical.clone(), word.clone());
        }
    }
    for (canonical, word) in &locale.command_local {
        if canonical != word {
            aliases.insert(canonical.clone(), word.clone());
        }
    }
    for map in [
        &locale.keys,
        &locale.buttons,
        &locale.axes,
        &locale.mouse,
        &locale.styles,
    ] {
        for (word, canonical) in map {
            if canonical != word {
                aliases.insert(canonical.clone(), word.clone());
            }
        }
    }
    aliases
}

pub struct Editor {
    path: Option<String>,
    language: Language,
    lines: Vec<String>,
    cursor: Pos,
    anchor: Option<Pos>,
    /// Line and indentation already auto-dedented for the closer being typed,
    /// so `else` -> `elseif` does not outdent twice.
    auto_dedented: Option<(usize, usize)>,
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
    /// Dragging the divider that resizes the project panel.
    panel_resize: Option<()>,
    context_menu: Option<ContextMenu>,
    drop_hover: bool,
    pointer: (f32, f32),
    pointer_icon: winit::window::CursorIcon,
    preferred_col: Option<usize>,
    /// Open in-editor Find session (Cmd/Ctrl+F).
    find: Option<FindState>,
    /// Open in-editor Rename prompt.
    rename: Option<RenameState>,
    /// A validated new name waiting for the App to apply it.
    pending_rename: Option<String>,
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
    /// A bundled script could not be copied for editing; do not retry on every
    /// keystroke (Save retries).
    copy_failed: bool,
    mouse_selecting: bool,
    /// Rapid-press counter driving double/triple-click selection.
    click_count: u32,
    last_click: Option<Instant>,
    last_click_pos: Option<Pos>,
    ime_composing: bool,
    error_line: Option<usize>,
    error_message: Option<String>,
    /// When the inline error panel was last clicked, for its copy flash.
    panel_copy_flash: Option<Instant>,
    /// Legacy folded-header prefix length (always zero after header removal).
    header_len: usize,
    /// Whether that comment prefix is folded into one summary row.
    header_collapsed: bool,
    /// This editor is the front end of a `.crapp` project.
    hosted: bool,
    /// Which project member is loaded in the buffer.
    member: Option<MemberView>,
    /// The project model, open buffers, tree, and details form.
    project: Option<ProjectSession>,
    /// A hosted Cmd/Ctrl+S asked the App to save the whole container.
    pending_host_save: bool,
    /// A hosted Cmd/Ctrl+Shift+S asked the App for Save As.
    pending_host_save_as: bool,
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
            auto_dedented: None,
            scroll: 0.0,
            scroll_target: 0.0,
            scroll_anim: None,
            follow_cursor: false,
            scroll_drag: None,
            panel_scroll: 0.0,
            panel_drag: None,
            panel_resize: None,
            context_menu: None,
            drop_hover: false,
            pointer: (-1.0, -1.0),
            pointer_icon: winit::window::CursorIcon::Default,
            preferred_col: None,
            find: None,
            rename: None,
            pending_rename: None,
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: Clipboard::new().ok(),
            modifiers: ModifiersState::empty(),
            focused: true,
            caret_visible: true,
            next_blink: None,
            canvas: CrayonCanvas::new(config::DEFAULT_CANVAS_WIDTH, config::DEFAULT_CANVAS_HEIGHT),
            text: TextEngine::with_color_emoji(),
            output,
            seen_error_seq: 0,
            global_error: None,
            dirty: true,
            text_size: EditorTextSize::default(),
            locales,
            ui_locale,
            modified: false,
            copy_failed: false,
            mouse_selecting: false,
            click_count: 0,
            last_click: None,
            last_click_pos: None,
            ime_composing: false,
            error_line: None,
            error_message: None,
            panel_copy_flash: None,
            header_len: 0,
            header_collapsed: false,
            hosted: false,
            member: None,
            project: None,
            pending_host_save: false,
            pending_host_save_as: false,
        };
        editor.poll_errors();
        editor.initialize_header_fold();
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

    fn refresh_header_len(&mut self) {
        // Script headers are gone; long leading comments are ordinary text.
        self.header_len = 0;
    }

    fn header_fold_active(&self) -> bool {
        self.language.is_crayon()
            && self.header_len >= config::EDITOR_HEADER_FOLD_MIN_LINES
            && self.header_len < self.lines.len()
    }

    fn header_fold(&self) -> HeaderFold {
        if self.header_fold_active() && self.header_collapsed {
            HeaderFold {
                active: true,
                hidden: self.header_len,
            }
        } else {
            HeaderFold::default()
        }
    }

    /// Load the per-file fold preference and keep the initial caret visible.
    fn initialize_header_fold(&mut self) {
        self.refresh_header_len();
        let stored = match self.state_key() {
            Some(key) => crate::editor_state::get_key(&key),
            None => crate::editor_state::get(self.path.as_deref()),
        };
        self.header_collapsed =
            stored.unwrap_or(self.header_len >= config::EDITOR_HEADER_FOLD_MIN_LINES);
        if self.header_collapsed && self.header_fold_active() && self.cursor.line < self.header_len
        {
            let line = self.header_len.min(self.lines.len().saturating_sub(1));
            self.cursor = Pos { line, col: 0 };
            self.anchor = None;
            self.preferred_col = None;
        }
    }

    fn ensure_header_expanded_for(&mut self, line: usize) {
        if self.header_fold_active() && self.header_collapsed && line < self.header_len {
            self.set_header_collapsed(false, false);
        }
    }

    /// Expand/collapse the comment header. `persist` is true only for explicit
    /// user toggles; automatic expansion must not overwrite the saved choice.
    fn set_header_collapsed(&mut self, collapsed: bool, persist: bool) {
        if !self.header_fold_active() {
            self.header_collapsed = false;
            return;
        }
        if collapsed {
            // Never hide an inline error that points into the header.
            if self.error_line.is_some_and(|line| line < self.header_len) {
                return;
            }
            if self.cursor.line < self.header_len {
                let line = self.header_len.min(self.lines.len().saturating_sub(1));
                self.cursor = Pos { line, col: 0 };
                self.anchor = None;
                self.preferred_col = None;
            }
            if self
                .anchor
                .is_some_and(|anchor| anchor.line < self.header_len)
            {
                self.anchor = None;
            }
        }
        if self.header_collapsed != collapsed {
            self.header_collapsed = collapsed;
            self.follow_cursor = true;
        }
        if persist {
            match self.state_key() {
                Some(key) => crate::editor_state::set_key(&key, collapsed),
                None => crate::editor_state::set(self.path.as_deref(), collapsed),
            }
        }
        self.dirty = true;
        self.reset_blink();
    }

    fn toggle_header_fold(&mut self) {
        if !self.header_fold_active() {
            return;
        }
        self.set_header_collapsed(!self.header_collapsed, true);
    }

    fn project_aliases(&self) -> Vec<(String, String)> {
        self.project
            .as_ref()
            .and_then(|project| project.document.project.manifest.localization.as_ref())
            .map(|localization| {
                localization
                    .language
                    .iter()
                    .map(|(canonical, alias)| (canonical.clone(), alias.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn script_locale(&self) -> Arc<LocaleData> {
        // `.lua` is always English-only; loose scripts are v1 English.
        if !self.language.is_crayon() {
            return self.locales.english();
        }
        if let Some(project) = self.project.as_ref() {
            let version = project.document.project.manifest.api_version;
            return crate::crayon_lang::project_profile(
                &self.locales,
                version,
                &self.project_aliases(),
            )
            .1;
        }
        self.locales.english()
    }

    pub fn script_version(&self) -> u32 {
        self.project
            .as_ref()
            .map(|project| project.document.project.manifest.api_version)
            .unwrap_or(crate::lang_spec::DEFAULT_API_VERSION)
    }

    /// A stable revision of the effective script profile, so the Insert menu
    /// rebuilds when a manifest alias or the API version changes.
    pub fn profile_revision(&self) -> u64 {
        let mut bytes = format!("{:?}:{}:", self.language, self.script_version()).into_bytes();
        let locale = self.script_locale();
        let mut commands: Vec<_> = locale.command_local.iter().collect();
        commands.sort();
        for (canonical, localized) in commands {
            bytes.extend_from_slice(canonical.as_bytes());
            bytes.push(0);
            bytes.extend_from_slice(localized.as_bytes());
            bytes.push(0);
        }
        crate::hash::fnv1a64(&bytes)
    }

    pub fn display_name(&self) -> String {
        if let Some(label) = self.member_label() {
            return label;
        }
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

    /// The file-name component of the authored path, if any.
    pub fn file_name(&self) -> Option<String> {
        self.path.as_deref().and_then(|path| {
            std::path::Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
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
        self.hosted = false;
        self.member = None;
        self.project = None;
        self.pending_host_save = false;
        self.pending_host_save_as = false;
        self.path = path;
        self.language = Language::from_path(self.path.as_deref());
        self.reset_buffer(source);
        self.initialize_header_fold();
    }

    /// Reset the buffer and view for `source` without changing the document
    /// identity (path/language/member/hosted project).
    fn reset_buffer(&mut self, source: &str) {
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
        self.find = None;
        self.rename = None;
        self.pending_rename = None;
        self.undo.clear();
        self.redo.clear();
        self.error_line = None;
        self.error_message = None;
        self.panel_copy_flash = None;
        self.global_error = None;
        self.seen_error_seq = self.output.error_watermark();
        self.modified = false;
        self.copy_failed = false;
        self.dirty = true;
        self.reset_blink();
    }

    /// Load one file from a hosted project.
    pub fn load_member(&mut self, project_path: &str, member: &str, source: &str) {
        self.hosted = true;
        self.member = Some(MemberView {
            path: member.to_string(),
        });
        self.path = Some(project_path.to_string());
        self.language = Language::from_path(Some(member));
        self.pending_host_save = false;
        self.pending_host_save_as = false;
        self.reset_buffer(source);
        self.initialize_header_fold();
    }

    /// Open a `.crapp` project in this window. `key` is the stable identity
    /// used for settings and the run cache (a `.crapp` path or a bundled
    /// source directory).
    pub fn open_project(
        &mut self,
        document: CrappDocument,
        key: String,
        read_only: bool,
        warnings: Vec<String>,
        start_member: Option<&str>,
        start_surface: ProjectSurface,
    ) {
        let mut project = ProjectSession::new(document, key.clone(), read_only, warnings);
        let member = start_member
            .map(str::to_string)
            .unwrap_or_else(|| project.entry().to_string());
        let source = project
            .member_text(&member)
            .unwrap_or_else(|_| String::new());
        project.active = Some(member.clone());
        project.refresh_tree();
        self.path = Some(key.clone());
        self.hosted = true;
        self.member = None;
        self.project = Some(project);
        self.load_member(&key, &member, &source);
        self.show_project_surface(start_surface);
    }

    /// Show a hosted project surface without touching the manifest.
    pub fn show_project_surface(&mut self, surface: ProjectSurface) {
        let committing = self.project.as_ref().is_some_and(|project| {
            project.surface == ProjectSurface::Details && surface != ProjectSurface::Details
        });
        if committing {
            self.commit_form_edit();
        }
        let Some(project) = self.project.as_mut() else {
            return;
        };
        project.surface = surface;
        project.form.picker = None;
        project.form.editing = None;
        self.dirty = true;
    }

    pub fn project(&self) -> Option<&ProjectSession> {
        self.project.as_ref()
    }

    pub fn project_mut(&mut self) -> Option<&mut ProjectSession> {
        self.project.as_mut()
    }

    pub fn is_hosted(&self) -> bool {
        self.hosted
    }

    pub fn is_read_only(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|project| project.read_only)
    }

    pub fn member_path(&self) -> Option<&str> {
        self.member.as_ref().map(|member| member.path.as_str())
    }

    /// The active project file basename, for the window/editor chrome.
    pub fn member_label(&self) -> Option<String> {
        self.member_path().map(|path| {
            std::path::Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string())
        })
    }

    pub fn take_host_save_request(&mut self) -> bool {
        std::mem::take(&mut self.pending_host_save)
    }

    pub fn take_host_save_as_request(&mut self) -> bool {
        std::mem::take(&mut self.pending_host_save_as)
    }

    fn state_key(&self) -> Option<String> {
        match (&self.path, &self.member) {
            (Some(project), Some(member)) => Some(format!("{project}::{}", member.path)),
            _ => None,
        }
    }

    /// Move the active buffer into an owned state, leaving an empty buffer.
    pub fn take_document_state(&mut self) -> EditorDocumentState {
        let state = EditorDocumentState {
            lines: std::mem::take(&mut self.lines),
            cursor: self.cursor,
            anchor: self.anchor,
            auto_dedented: self.auto_dedented,
            scroll: self.scroll,
            scroll_target: self.scroll_target,
            follow_cursor: self.follow_cursor,
            preferred_col: self.preferred_col,
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
            modified: self.modified,
            error_line: self.error_line,
            error_message: self.error_message.clone(),
            global_error: self.global_error.clone(),
            seen_error_seq: self.seen_error_seq,
            panel_scroll: self.panel_scroll,
            panel_copy_flash: self.panel_copy_flash,
            header_len: self.header_len,
            header_collapsed: self.header_collapsed,
        };
        self.lines = vec![String::new()];
        self.cursor = Pos::default();
        self.anchor = None;
        self.auto_dedented = None;
        self.scroll = 0.0;
        self.scroll_target = 0.0;
        self.scroll_anim = None;
        self.follow_cursor = false;
        self.scroll_drag = None;
        self.panel_scroll = 0.0;
        self.panel_drag = None;
        self.preferred_col = None;
        self.find = None;
        self.rename = None;
        self.pending_rename = None;
        self.mouse_selecting = false;
        self.ime_composing = false;
        self.error_line = None;
        self.error_message = None;
        self.panel_copy_flash = None;
        self.global_error = None;
        self.modified = false;
        self.dirty = true;
        state
    }

    pub fn restore_document_state(&mut self, state: EditorDocumentState) {
        self.lines = state.lines;
        self.cursor = state.cursor;
        self.anchor = state.anchor;
        self.auto_dedented = state.auto_dedented;
        self.scroll = state.scroll;
        self.scroll_target = state.scroll_target;
        self.scroll_anim = None;
        self.follow_cursor = state.follow_cursor;
        self.scroll_drag = None;
        self.panel_scroll = state.panel_scroll;
        self.panel_drag = None;
        self.preferred_col = state.preferred_col;
        self.find = None;
        self.rename = None;
        self.pending_rename = None;
        self.undo = state.undo;
        self.redo = state.redo;
        self.modified = state.modified;
        self.error_line = state.error_line;
        self.error_message = state.error_message;
        self.global_error = state.global_error;
        self.seen_error_seq = state.seen_error_seq;
        self.panel_copy_flash = state.panel_copy_flash;
        self.header_len = state.header_len;
        self.header_collapsed = state.header_collapsed;
        self.mouse_selecting = false;
        self.ime_composing = false;
        self.dirty = true;
        self.reset_blink();
    }

    /// Copy the active buffer into the project's buffer map (without losing
    /// the caret/scroll on screen).
    pub fn commit_active_buffer(&mut self) {
        let Some(active) = self
            .project
            .as_ref()
            .and_then(|project| project.active.clone())
        else {
            return;
        };
        let state = self.take_document_state();
        if let Some(project) = self.project.as_mut() {
            project.buffers.insert(active, state.clone());
        }
        self.restore_document_state(state);
    }

    /// Switch the project editor to another file, preserving each file's
    /// caret, selection, scroll, and undo history.
    pub fn activate_member(&mut self, member: &str) -> bool {
        let active = self
            .project
            .as_ref()
            .and_then(|project| project.active.clone());
        if active.as_deref() == Some(member) {
            // Selecting the same file while an asset surface is showing must
            // bring the editor back immediately instead of staying on the asset.
            let needs_switch = self.project.as_ref().is_some_and(|project| {
                project.surface != crate::crapp::session::ProjectSurface::Files
            });
            if needs_switch {
                self.show_project_surface(crate::crapp::session::ProjectSurface::Files);
            }
            return true;
        }
        let Some(source) = self
            .project
            .as_ref()
            .and_then(|project| project.member_text(member).ok())
        else {
            return false;
        };
        let key = self.path.clone().unwrap_or_default();
        let state = active.as_ref().map(|_| self.take_document_state());
        let restored = {
            let Some(project) = self.project.as_mut() else {
                return false;
            };
            if let (Some(active), Some(state)) = (active, state) {
                project.buffers.insert(active, state);
            }
            project.active = Some(member.to_string());
            project.surface = crate::crapp::session::ProjectSurface::Files;
            project.buffers.remove(member).unwrap_or_else(|| {
                EditorDocumentState::from_source(&source, self.output.error_watermark())
            })
        };
        self.load_member(&key, member, &source);
        self.restore_document_state(restored);
        true
    }

    /// Mark the whole project document and every buffer clean after a save.
    pub fn mark_project_saved(&mut self) {
        if let Some(project) = self.project.as_mut() {
            project.document.dirty = false;
            for buffer in project.buffers.values_mut() {
                buffer.modified = false;
            }
        }
        self.modified = false;
    }

    /// True when this window hosts a writable project whose manifest entry is
    /// a Crayon-mode script. Convert to Lua targets the entry, not the active
    /// member.
    pub fn can_convert_to_lua(&self) -> bool {
        let Some(project) = self.project.as_ref() else {
            return false;
        };
        self.hosted
            && !project.read_only
            && project.document.path.is_some()
            && Language::from_path(Some(project.entry())).is_crayon()
    }

    /// Transpile the manifest entry, add `<stem>.lua`, repoint the manifest,
    /// remove the old entry, and load the new file. The old buffer is removed
    /// before activation, so it cannot overwrite the converted entry on save.
    pub fn convert_entry_to_lua(&mut self) -> Result<String, ConvertToLuaError> {
        if !self.can_convert_to_lua() {
            return Err(ConvertToLuaError::new(
                None,
                None,
                "This project cannot be converted to Lua.",
            ));
        }

        // A Details edit may be changing the entry right now. Conversion
        // changes the entry file and its language, never the project's
        // localization: a pending Locale edit (or an entry name typed there)
        // must not replace the translation table with "lua".
        let localization = self
            .project
            .as_ref()
            .and_then(|project| project.document.project.manifest.localization.clone());
        self.commit_form_edit();
        if let Some(project) = self.project.as_mut() {
            project.document.project.manifest.localization = localization;
        }
        {
            let Some(project) = self.project.as_ref() else {
                return Err(ConvertToLuaError::new(None, None, "No project is open."));
            };
            if let Some(error) = project.form.error.clone() {
                return Err(ConvertToLuaError::new(None, None, error));
            }
            if let Some(issue) = project.document.project.validate().first_error() {
                return Err(ConvertToLuaError::new(None, None, issue.message.clone()));
            }
        }

        let entry = {
            let Some(project) = self.project.as_ref() else {
                return Err(ConvertToLuaError::new(None, None, "No project is open."));
            };
            project.entry().to_string()
        };
        self.commit_active_buffer();
        let source = {
            let Some(project) = self.project.as_mut() else {
                return Err(ConvertToLuaError::new(None, None, "No project is open."));
            };
            if !project.document.project.is_file(&entry) {
                return Err(ConvertToLuaError::new(
                    Some(&entry),
                    None,
                    "The project entry is missing.",
                ));
            }
            if !Language::from_path(Some(&entry)).is_crayon() {
                return Err(ConvertToLuaError::new(
                    Some(&entry),
                    None,
                    "The project entry is already Lua.",
                ));
            }
            if project.document.project.manifest.meta.icon.as_deref() == Some(entry.as_str()) {
                return Err(ConvertToLuaError::new(
                    Some(&entry),
                    None,
                    "The project entry is also its icon.",
                ));
            }
            if let Err(error) = project.sync_buffers_into_entries() {
                return Err(ConvertToLuaError::new(Some(&entry), None, error));
            }
            match project.member_text(&entry) {
                Ok(source) => source,
                Err(error) => return Err(ConvertToLuaError::new(Some(&entry), None, error)),
            }
        };
        let version = self
            .project
            .as_ref()
            .map(|project| project.document.project.manifest.api_version)
            .unwrap_or(crate::lang_spec::DEFAULT_API_VERSION);
        let aliases = self.project_aliases();
        let transpiled =
            crate::crayon_lang::transpile_project(&source, &self.locales, version, &aliases)
                .map_err(|error| {
                    ConvertToLuaError::new(Some(&entry), Some(error.line), error.message)
                })?;
        let mut lua = transpiled.lua_with_name_header();
        if !lua.ends_with('\n') {
            lua.push('\n');
        }

        let Some(project) = self.project.as_mut() else {
            return Err(ConvertToLuaError::new(None, None, "No project is open."));
        };
        let new_path = converted_lua_path(&project.document.project, &entry);
        let (parent, name) = crate::crapp::paths::split_parent(&new_path);
        let new_path = project
            .import_file(parent, name, lua.into_bytes())
            .map_err(|error| ConvertToLuaError::new(Some(&entry), None, error))?;
        if let Err(error) = project.set_entry(&new_path) {
            let _ = project.delete_entry(&new_path);
            return Err(ConvertToLuaError::new(Some(&entry), None, error));
        }
        if let Err(error) = project.delete_entry(&entry) {
            let _ = project.set_entry(&entry);
            let _ = project.delete_entry(&new_path);
            return Err(ConvertToLuaError::new(Some(&entry), None, error));
        }

        self.activate_member(&new_path);
        Ok(new_path)
    }

    /// Point the hosted project at a new `.crapp` file (Save As).
    pub fn set_project_key(&mut self, key: String) {
        if let Some(project) = self.project.as_mut() {
            project.key = key.clone();
            project.document.path = Some(std::path::PathBuf::from(&key));
        }
        self.path = Some(key);
        self.dirty = true;
    }

    /// Start a blank document of the chosen language on the editor page.
    pub fn new_document(&mut self, language: Language) {
        let source = match language {
            Language::Crayon => starter_source(&self.ui_locale),
            Language::Lua => LUA_STARTER.to_string(),
        };
        self.load(None, &source);
        self.language = language;
        self.initialize_header_fold();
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
        if let Some(label) = self.member_label() {
            return label;
        }
        match self.path.as_deref() {
            Some(path) => std::path::Path::new(path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string()),
            None => format!("untitled.{}", self.language.extension()),
        }
    }

    pub fn suggested_file_name(&self) -> String {
        if self.hosted {
            let stem = self
                .path
                .as_deref()
                .and_then(|path| std::path::Path::new(path).file_stem())
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "project".to_string());
            return format!("{stem}.crapp");
        }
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
        self.panel_copy_flash = None;
        match line {
            Some(line) => {
                self.error_message = Some(message);
                // Callers report 1-based source lines; the buffer indexes from zero.
                let index = line
                    .saturating_sub(1)
                    .min(self.lines.len().saturating_sub(1));
                self.ensure_header_expanded_for(index);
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

    /// Close a project prompt or leave the Details/Asset surface. Returns true
    /// when Esc was consumed so the page does not flip.
    pub fn cancel_project_overlay(&mut self) -> bool {
        if self.context_menu.take().is_some() {
            self.dirty = true;
            return true;
        }
        let Some(project) = self.project.as_mut() else {
            return false;
        };
        if project.prompt.is_some() {
            project.prompt = None;
            self.dirty = true;
            return true;
        }
        match project.surface {
            ProjectSurface::Details => {
                let field = project.form.field();
                if let Some(value) = project.form.editing.take() {
                    if let Err(error) = project.commit_form(field, &value) {
                        project.form.error = Some(error);
                        project.form.editing = Some(value);
                    }
                }
                project.surface = ProjectSurface::Files;
                self.dirty = true;
                true
            }
            ProjectSurface::Asset => {
                project.surface = ProjectSurface::Files;
                self.dirty = true;
                true
            }
            ProjectSurface::Files => false,
        }
    }

    pub fn clear_error(&mut self) {
        let had_inline = self.error_line.take().is_some() || self.error_message.take().is_some();
        self.panel_copy_flash = None;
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
        if let Some(copied) = self.panel_copy_flash {
            if copied.elapsed() >= Duration::from_millis(config::EDITOR_ERROR_PANEL_COPY_FLASH_MS) {
                self.panel_copy_flash = None;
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
        let copy = self
            .panel_copy_flash
            .map(|copied| copied + Duration::from_millis(config::EDITOR_ERROR_PANEL_COPY_FLASH_MS));
        [self.next_blink, scroll, copy].into_iter().flatten().min()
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

    /// Copy a bundled script and its prefixed sibling assets into
    /// Documents/Crayon before it is edited or saved. The in-memory buffer,
    /// undo history, and modified flag are preserved.
    fn ensure_authored_copy(&mut self, retry: bool) -> bool {
        if self.hosted {
            return true;
        }
        let Some(path) = self.path.clone() else {
            return true;
        };
        if !crate::storage::is_included_script(std::path::Path::new(&path)) {
            self.copy_failed = false;
            return true;
        }
        if self.copy_failed && !retry {
            return false;
        }
        match crate::storage::copy_included_script(std::path::Path::new(&path)) {
            Ok(copy) => {
                let copy = copy.to_string_lossy().into_owned();
                self.language = Language::from_path(Some(&copy));
                self.path = Some(copy);
                self.copy_failed = false;
                self.refresh_header_len();
                self.dirty = true;
                true
            }
            Err(error) => {
                self.copy_failed = true;
                self.output.error(fill(
                    &self.ui_locale.app_text("welcome.copy_failed"),
                    &[("path", &path), ("detail", &error)],
                ));
                self.poll_errors();
                false
            }
        }
    }

    fn after_edit(&mut self) {
        self.error_line = None;
        self.error_message = None;
        self.panel_copy_flash = None;
        self.global_error = None;
        self.panel_scroll = 0.0;
        self.panel_drag = None;
        self.seen_error_seq = self.output.error_watermark();
        self.modified = true;
        self.dirty = true;
        self.reset_blink();
        self.follow_cursor = true;
        self.preferred_col = None;
        self.refresh_header_len();
        self.ensure_header_expanded_for(self.cursor.line);
        self.ensure_authored_copy(false);
        if let Some(project) = self.project.as_mut() {
            project.mark_dirty();
        }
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

    fn panel_width_bounds(&self) -> (f32, f32) {
        let width = self.canvas.width as f32;
        let min = config::PROJECT_PANEL_MIN_WIDTH;
        let max = (width * config::PROJECT_PANEL_MAX_FRACTION).max(min);
        (min, max)
    }

    fn panel_width(&self) -> f32 {
        let Some(project) = self.project.as_ref() else {
            return 0.0;
        };
        let width = self.canvas.width as f32;
        if project.panel_collapsed || width < config::PROJECT_PANEL_MIN_WINDOW_WIDTH {
            return 0.0;
        }
        let (min, max) = self.panel_width_bounds();
        project.panel_width.clamp(min, max)
    }

    fn geometry(&mut self) -> Geo {
        let width = self.canvas.width as f32;
        let height = self.canvas.height as f32;
        let left = self.panel_width();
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
        let bar_open = self.find.is_some() || self.rename.is_some();
        let replace_visible = self.find.as_ref().is_some_and(|find| find.replace_visible);
        let bar_height = if replace_visible {
            config::EDITOR_REPLACE_BAR_HEIGHT
        } else {
            config::EDITOR_FIND_BAR_HEIGHT
        };
        let replace_layout = replace_visible.then(|| {
            let right = width - margin;
            let replace_label = self.ui_locale.app_text("find.replace");
            let replace_all_label = self.ui_locale.app_text("find.replace_all");
            let replace_w = self.text.advance(&replace_label, &small) + 22.0;
            let replace_all_w = self.text.advance(&replace_all_label, &small) + 22.0;
            let button_w = replace_w.max(replace_all_w);
            let button_h = 28.0;
            let x0 = (right - button_w).max(left + margin);
            let row1 = header + 6.0;
            let row2 = header + bar_height * 0.5 + 6.0;
            ReplaceBarLayout {
                text_right: (x0 - 12.0).max(left + margin + 1.0),
                replace_button: (x0, row1, right, row1 + button_h),
                replace_all_button: (x0, row2, right, row2 + button_h),
            }
        });
        let find_bar = bar_open.then_some(FindBar {
            top: header,
            height: bar_height,
            replace: replace_layout,
        });
        let code_top = header + find_bar.map_or(0.0, |bar| bar.height) + 10.0;
        let text_x = left + margin + gutter;
        let text_left = text_x - 4.0;
        let text_right = (width - config::EDITOR_SCROLLBAR_LANE).max(text_left + 1.0);
        let max_w = (text_right - text_x).max(1.0);
        // The bottom panel reserves a lane for its own scrollbar.
        let global_w = (text_right - text_x - config::EDITOR_SCROLLBAR_LANE).max(1.0);
        // An inline error must never be hidden by a folded header.
        if let Some(line) = self.error_line {
            if self.header_fold_active() && self.header_collapsed && line < self.header_len {
                self.set_header_collapsed(false, false);
            }
        }
        let fold = self.header_fold();
        let rows = fold.rows(self.lines.len());
        let panel = if let Some(line) = self.error_line {
            let line = line.min(self.lines.len().saturating_sub(1));
            let anchor_row = fold
                .line_to_row(line, self.lines.len())
                .unwrap_or_else(|| line.min(rows.saturating_sub(1)));
            let message = self.error_message.clone().unwrap_or_default();
            let wrapped = wrap_panel_message(&mut self.text, &message, max_w, &attrs);
            let height = config::EDITOR_ERROR_PANEL_PAD_Y * 2.0 + wrapped.len() as f32 * line_step;
            Some(PanelLayout {
                anchor_row,
                top: (anchor_row + 1) as f32 * line_step,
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
        // The chrome fold marker sits just after the `vN` label.
        let header_toggle = self.header_fold_active().then(|| {
            let mut title_attrs = attrs.clone();
            title_attrs.size = 26.0;
            title_attrs.weight = 700.0;
            let title_w = self.text.advance(&self.display_name(), &title_attrs);
            let mut version_attrs = small.clone();
            version_attrs.weight = 700.0;
            let version_w = self
                .text
                .advance(&format!("v{}", self.script_version()), &version_attrs);
            let x = left + margin + title_w + 10.0 + version_w + 8.0;
            let w = advance * 1.5;
            (x, 0.0, x + w, header)
        });
        Geo {
            margin,
            header,
            left,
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
            find_bar,
            replace_bar: find_bar.and_then(|bar| bar.replace),
            fold,
            rows,
            header_toggle,
        }
    }

    fn max_scroll_px(&self, geo: &Geo) -> f32 {
        let view_h = (geo.code_bottom - geo.code_top).max(1.0);
        (geo.content_height(geo.rows) - view_h).max(0.0)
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
        let Some(row) = geo.fold.line_to_row(self.cursor.line, self.lines.len()) else {
            return;
        };
        let top = geo.line_top(row);
        let mut bottom = top + geo.line_step;
        if let Some(panel) = &geo.panel {
            if row == panel.anchor_row {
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
        let content_h = geo.content_height(geo.rows);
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

    fn panel_layout(&self, geo: &Geo) -> Option<ProjectPanelLayout> {
        let project = self.project.as_ref()?;
        if geo.left <= 0.0 {
            return None;
        }
        let left = geo.left;
        let header = geo.header;
        let height = self.canvas.height as f32;
        let tab_y = header + 52.0;
        let tab_h = 38.0;
        let inner = 10.0;
        let tab_gap = 8.0;
        let tab_w = (left - inner * 2.0 - tab_gap) / 2.0;
        let tabs = [
            (
                (inner, tab_y, inner + tab_w, tab_y + tab_h),
                ProjectSurface::Files,
            ),
            (
                (inner + tab_w + tab_gap, tab_y, left - inner, tab_y + tab_h),
                ProjectSurface::Details,
            ),
        ];
        let prompt_rect = None;
        let rows_top = header + 104.0;
        let rows_bottom = (height - config::EDITOR_BOTTOM_INSET).max(rows_top + 1.0);
        let row_h = config::PROJECT_PANEL_ROW_HEIGHT;
        let visible = project.visible_rows();
        let content_h = visible.len() as f32 * row_h;
        let max_scroll = (content_h - (rows_bottom - rows_top)).max(0.0);
        let scroll = project.tree_scroll.clamp(0.0, max_scroll);
        let rows = visible
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let y = rows_top + index as f32 * row_h - scroll;
                PanelRow {
                    rect: (0.0, y, left - 1.0, y + row_h),
                    path: row.path.clone(),
                    name: row.name.clone(),
                    depth: row.depth,
                    is_dir: row.is_dir,
                    size: row.size,
                    reference: row.reference,
                    selected: project.selection.as_deref() == Some(row.path.as_str()),
                    modified: project
                        .buffers
                        .get(&row.path)
                        .is_some_and(|buffer| buffer.modified)
                        || (project.active.as_deref() == Some(row.path.as_str()) && self.modified),
                }
            })
            .collect();
        let scrollbar = (max_scroll > 0.0).then(|| {
            let track_h = rows_bottom - rows_top;
            let thumb_h = (track_h * track_h / content_h).max(24.0);
            let thumb_top = rows_top + (track_h - thumb_h) * (scroll / max_scroll);
            (left - 7.0, thumb_top, left - 3.0, thumb_top + thumb_h)
        });
        Some(ProjectPanelLayout {
            left,
            tabs,
            rows,
            rows_top,
            rows_bottom,
            max_scroll,
            scrollbar,
            prompt: prompt_rect,
        })
    }

    fn draw_project_panel(&mut self, geo: &Geo) {
        let Some(layout) = self.panel_layout(geo) else {
            return;
        };
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let left = layout.left as i32;
        let height = self.canvas.height as i32;
        self.canvas.fill_rect(
            left - 1,
            geo.header as i32,
            config::PROJECT_DIVIDER_WIDTH as i32,
            height - geo.header as i32,
            PANEL_DIVIDER,
        );

        let mut title = TextAttributes::default();
        title.size = 30.0;
        title.weight = 700.0;
        let name = project.display_name();
        self.text.draw(
            &mut self.canvas,
            &name,
            12.0,
            geo.header + 7.0,
            &title,
            PANEL_TEXT,
        );

        let mut tab = TextAttributes::default();
        tab.size = 22.0;
        tab.weight = 600.0;
        let mut tab_on = tab.clone();
        tab_on.weight = 700.0;
        for (rect, surface) in layout.tabs {
            let selected = project.surface == surface;
            let label = match surface {
                ProjectSurface::Files => self.ui_locale.app_text("crapp.files"),
                ProjectSurface::Details => self.ui_locale.app_text("crapp.details"),
                ProjectSurface::Asset => String::new(),
            };
            let attrs = if selected { &tab_on } else { &tab };
            let (w, h) = self.text.measure(&label, attrs);
            let h = h.max(self.text.line_step(attrs));
            self.text.draw(
                &mut self.canvas,
                &label,
                rect.0 + (rect.2 - rect.0 - w) * 0.5,
                rect.1 + (rect.3 - rect.1 - h) * 0.5,
                attrs,
                if selected { PANEL_ACCENT } else { PANEL_MUTED },
            );
            if selected {
                self.canvas.fill_rect(
                    rect.0 as i32,
                    rect.3 as i32 - 2,
                    (rect.2 - rect.0) as i32,
                    2,
                    PANEL_ACCENT,
                );
            }
        }

        if let (Some(prompt), Some(rect)) = (&project.prompt, layout.prompt) {
            self.canvas.fill_rect(
                rect.0 as i32,
                rect.1 as i32,
                (rect.2 - rect.0) as i32,
                (rect.3 - rect.1) as i32,
                PANEL_BUTTON_BG,
            );
            let label = match prompt.kind {
                ProjectPromptKind::NewFile => self.ui_locale.app_text("crapp.new_file"),
                ProjectPromptKind::NewFolder => self.ui_locale.app_text("crapp.new_folder"),
                ProjectPromptKind::Rename => self.ui_locale.app_text("crapp.rename"),
            };
            let mut attrs = TextAttributes::default();
            attrs.size = 20.0;
            self.text.draw(
                &mut self.canvas,
                &label,
                10.0,
                rect.1 + 4.0,
                &attrs,
                PANEL_MUTED,
            );
            let prefix = format!("{}  ", label);
            let px = 10.0 + self.text.measure(&prefix, &attrs).0;
            self.text.draw(
                &mut self.canvas,
                &prompt.input,
                px,
                rect.1 + 4.0,
                &attrs,
                PANEL_TEXT,
            );
            if let Some(error) = &prompt.error {
                let mut err = attrs.clone();
                err.size = 14.0;
                self.text.draw(
                    &mut self.canvas,
                    error,
                    10.0,
                    rect.3 + 2.0,
                    &err,
                    ERROR_TEXT,
                );
            }
        }

        let mut row_attrs = TextAttributes::default();
        row_attrs.size = 24.0;
        let mut row_attrs_selected = row_attrs.clone();
        row_attrs_selected.weight = 700.0;
        let clip = (0, layout.rows_top as i32, left, layout.rows_bottom as i32);
        for row in &layout.rows {
            if row.rect.3 < layout.rows_top || row.rect.1 > layout.rows_bottom {
                continue;
            }
            if row.selected {
                self.canvas.fill_rect(
                    0,
                    row.rect.1 as i32,
                    (layout.left - 1.0) as i32,
                    (row.rect.3 - row.rect.1) as i32,
                    PANEL_SELECTED,
                );
            }
            let indent = 10.0 + row.depth as f32 * config::PROJECT_PANEL_INDENT;
            let glyph = if row.is_dir {
                if project.collapsed_dirs.contains(&row.path) {
                    "▸"
                } else {
                    "▾"
                }
            } else {
                " "
            };
            self.text.draw_clipped(
                &mut self.canvas,
                glyph,
                indent,
                row.rect.1 + 4.0,
                &row_attrs,
                PANEL_MUTED,
                clip,
            );
            let attrs = if row.selected {
                &row_attrs_selected
            } else {
                &row_attrs
            };
            self.text.draw_clipped(
                &mut self.canvas,
                &row.name,
                indent + 14.0,
                row.rect.1 + 4.0,
                attrs,
                PANEL_TEXT,
                clip,
            );
            let mut meta = TextAttributes::default();
            meta.size = 17.0;
            let mut right = layout.left - 12.0;
            if row.is_dir {
                // Directories show no size.
            } else {
                let size = human_size(row.size);
                let (w, _) = self.text.measure(&size, &meta);
                self.text.draw_clipped(
                    &mut self.canvas,
                    &size,
                    right - w,
                    row.rect.1 + 6.0,
                    &meta,
                    PANEL_MUTED,
                    clip,
                );
                right -= w + 8.0;
            }
            if let Some(reference) = row.reference {
                let badge = if reference == "entry" { "E" } else { "I" };
                let (w, _) = self.text.measure(badge, &meta);
                self.text.draw_clipped(
                    &mut self.canvas,
                    badge,
                    right - w,
                    row.rect.1 + 6.0,
                    &meta,
                    PANEL_ACCENT,
                    clip,
                );
                right -= w + 6.0;
            }
            if row.modified {
                self.canvas.fill_rect(
                    (right - 8.0) as i32,
                    (row.rect.1 + 11.0) as i32,
                    6,
                    6,
                    PANEL_ACCENT,
                );
            }
        }

        if let Some(prompt) = project.prompt.as_ref() {
            if let Some(row) = layout.rows.iter().find(|row| row.selected) {
                let indent = 10.0 + row.depth as f32 * config::PROJECT_PANEL_INDENT;
                let text_x = indent + 14.0;
                let box_x = (text_x - 6.0).max(4.0);
                let box_top = row.rect.1 + 5.0;
                let box_h = (row.rect.3 - row.rect.1 - 10.0).max(1.0);
                let box_w = (layout.left - 10.0 - box_x).max(1.0);
                self.canvas.fill_rect(
                    box_x as i32,
                    box_top as i32,
                    box_w as i32,
                    box_h as i32,
                    CARD_SELECTED,
                );
                self.canvas.fill_rect(
                    box_x as i32,
                    (box_top + box_h - 1.0) as i32,
                    box_w as i32,
                    1,
                    PANEL_ACCENT,
                );
                let clip = (
                    box_x as i32,
                    box_top as i32,
                    (box_x + box_w) as i32,
                    (box_top + box_h) as i32,
                );
                self.text.draw_clipped(
                    &mut self.canvas,
                    &prompt.input,
                    box_x + 6.0,
                    box_top + 4.0,
                    &row_attrs,
                    PANEL_TEXT,
                    clip,
                );
                let prefix: String = prompt.input.chars().take(prompt.cursor).collect();
                let caret_x = box_x + 6.0 + self.text.measure(&prefix, &row_attrs).0;
                self.canvas.fill_rect(
                    caret_x.min(box_x + box_w - 2.0) as i32,
                    (box_top + 4.0) as i32,
                    2,
                    (box_h - 8.0).max(1.0) as i32,
                    CARET,
                );
                if let Some(error) = &prompt.error {
                    let mut err = TextAttributes::default();
                    err.size = 14.0;
                    self.text.draw_clipped(
                        &mut self.canvas,
                        error,
                        10.0,
                        row.rect.3 + 2.0,
                        &err,
                        ERROR_TEXT,
                        (0, layout.rows_top as i32, left, layout.rows_bottom as i32),
                    );
                }
            }
        }

        if let Some((x0, y0, x1, y1)) = layout.scrollbar {
            self.canvas.fill_rect(
                x0 as i32,
                layout.rows_top as i32,
                (x1 - x0).max(1.0) as i32,
                (layout.rows_bottom - layout.rows_top) as i32,
                SCROLLBAR_TRACK,
            );
            self.canvas.fill_rect(
                x0 as i32,
                y0 as i32,
                (x1 - x0).max(1.0) as i32,
                (y1 - y0).max(1.0) as i32,
                SCROLLBAR_THUMB,
            );
        }
        if self.drop_hover {
            let x0 = 2;
            let y0 = layout.rows_top as i32;
            let w = (layout.left as i32 - 4).max(1);
            let h = (layout.rows_bottom - layout.rows_top) as i32;
            self.canvas.fill_rect(x0, y0, w, 3, PANEL_ACCENT);
            self.canvas.fill_rect(x0, y0 + h - 3, w, 3, PANEL_ACCENT);
            self.canvas.fill_rect(x0, y0, 3, h, PANEL_ACCENT);
            self.canvas.fill_rect(x0 + w - 3, y0, 3, h, PANEL_ACCENT);
        }
    }

    fn project_mouse_press(&mut self, x: f32, y: f32) -> bool {
        let geo = self.geometry();
        let Some(layout) = self.panel_layout(&geo) else {
            return false;
        };
        if x > layout.left {
            return false;
        }
        if y < geo.header {
            return false;
        }
        if self
            .project
            .as_ref()
            .is_some_and(|project| project.prompt.is_some())
        {
            if let Some(row) = layout.rows.iter().find(|row| row.selected) {
                if point_in(x, y, row.rect) {
                    let indent = 10.0 + row.depth as f32 * config::PROJECT_PANEL_INDENT;
                    let value = self
                        .project
                        .as_ref()
                        .and_then(|project| project.prompt.as_ref())
                        .map(|prompt| prompt.input.clone())
                        .unwrap_or_default();
                    let mut attrs = TextAttributes::default();
                    attrs.size = 24.0;
                    let cursor = self.detail_cursor_at(&value, x - (indent + 14.0), &attrs);
                    if let Some(prompt) = self
                        .project
                        .as_mut()
                        .and_then(|project| project.prompt.as_mut())
                    {
                        prompt.cursor = cursor;
                        prompt.replace_on_type = false;
                    }
                    self.dirty = true;
                    return true;
                }
            }
            if let Some((kind, input)) = self.project.as_ref().and_then(|project| {
                project
                    .prompt
                    .as_ref()
                    .map(|prompt| (prompt.kind, prompt.input.clone()))
            }) {
                if let Some(project) = self.project.as_mut() {
                    project.prompt = None;
                }
                self.commit_project_prompt(kind, &input);
            }
            return true;
        }
        for (rect, surface) in layout.tabs {
            if point_in(x, y, rect) {
                let leaving_details = self
                    .project
                    .as_ref()
                    .is_some_and(|project| project.surface == ProjectSurface::Details);
                if leaving_details {
                    self.commit_form_edit();
                }
                if let Some(project) = self.project.as_mut() {
                    project.surface = surface;
                    project.form.picker = None;
                }
                self.dirty = true;
                return true;
            }
        }
        let row_h = config::PROJECT_PANEL_ROW_HEIGHT;
        if y >= layout.rows_top && y <= layout.rows_bottom {
            let scroll = self
                .project
                .as_ref()
                .map(|project| project.tree_scroll.clamp(0.0, layout.max_scroll))
                .unwrap_or(0.0);
            let index = ((y - layout.rows_top + scroll) / row_h).floor() as usize;
            let target = self.project.as_ref().and_then(|project| {
                project
                    .visible_rows()
                    .get(index)
                    .map(|row| (row.path.clone(), row.is_dir))
            });
            if let Some((path, is_dir)) = target {
                if let Some(project) = self.project.as_mut() {
                    project.selection = Some(path.clone());
                    if is_dir {
                        project.toggle_collapsed(&path);
                    }
                }
                if !is_dir {
                    let text = self
                        .project
                        .as_ref()
                        .is_some_and(|project| project.is_text(&path));
                    if text {
                        self.activate_member(&path);
                    } else if let Some(project) = self.project.as_mut() {
                        project.surface = ProjectSurface::Asset;
                    }
                }
                self.dirty = true;
            }
            return true;
        }
        true
    }

    fn tree_menu_label(&self, action: PanelCommand) -> String {
        match action {
            PanelCommand::NewFile => self.ui_locale.app_text("crapp.new_file"),
            PanelCommand::NewFolder => self.ui_locale.app_text("crapp.new_folder"),
            PanelCommand::Import => self.ui_locale.app_text("crapp.import_files"),
            PanelCommand::Rename => self.ui_locale.app_text("crapp.rename"),
            PanelCommand::Delete => self.ui_locale.app_text("crapp.delete"),
            PanelCommand::SetEntry => self.ui_locale.app_text("crapp.set_entry"),
            PanelCommand::SetIcon => self.ui_locale.app_text("crapp.set_icon"),
        }
    }

    /// Right-click in the project panel: select the row (if any) and open the
    /// file context menu.
    pub fn mouse_right_pressed(&mut self, x: f32, y: f32) -> bool {
        self.context_menu = None;
        let geo = self.geometry();
        if self.project.is_none() || geo.left <= 0.0 || x > geo.left || y < geo.header {
            return false;
        }
        if self.is_read_only() {
            self.show_read_only_hint();
            return true;
        }
        let Some(layout) = self.panel_layout(&geo) else {
            return false;
        };
        let mut commands = Vec::new();
        let mut target = None;
        if y >= layout.rows_top && y <= layout.rows_bottom {
            if let Some(row) = layout.rows.iter().find(|row| point_in(x, y, row.rect)) {
                target = Some(row.path.clone());
                if let Some(project) = self.project.as_mut() {
                    project.selection = Some(row.path.clone());
                }
                commands.extend([
                    PanelCommand::NewFile,
                    PanelCommand::NewFolder,
                    PanelCommand::Import,
                    PanelCommand::Rename,
                    PanelCommand::Delete,
                ]);
                if !row.is_dir {
                    commands.push(PanelCommand::SetEntry);
                    commands.push(PanelCommand::SetIcon);
                }
            } else {
                if let Some(project) = self.project.as_mut() {
                    project.selection = None;
                }
                commands.extend([
                    PanelCommand::NewFile,
                    PanelCommand::NewFolder,
                    PanelCommand::Import,
                ]);
            }
        } else {
            return false;
        }
        let labels: Vec<String> = commands
            .iter()
            .map(|command| self.tree_menu_label(*command))
            .collect();
        let mut attrs = TextAttributes::default();
        attrs.size = config::PROJECT_PANEL_MENU_FONT;
        let text_w = labels
            .iter()
            .map(|label| self.text.measure(label, &attrs).0)
            .fold(0.0, f32::max);
        let width = (text_w + 40.0).max(220.0).min(geo.left - 8.0);
        let item_h = config::PROJECT_PANEL_MENU_ITEM_HEIGHT;
        let height = item_h * labels.len() as f32 + 12.0;
        let canvas_h = self.canvas.height as f32;
        let menu_x = x.min(geo.left - width).max(0.0);
        let menu_y = if y + height > canvas_h {
            (y - height).max(geo.header)
        } else {
            y
        };
        let menu_rect = (menu_x, menu_y, menu_x + width, menu_y + height);
        let rects = (0..labels.len())
            .map(|index| {
                let top = menu_y + 6.0 + index as f32 * item_h;
                (menu_x + 1.0, top, menu_x + width - 1.0, top + item_h)
            })
            .collect();
        let _ = target;
        self.context_menu = Some(ContextMenu {
            commands,
            labels,
            rects,
            rect: menu_rect,
            hover: None,
        });
        self.dirty = true;
        true
    }

    fn draw_context_menu(&mut self) {
        let Some(menu) = self.context_menu.as_ref() else {
            return;
        };
        let rect = menu.rect;
        self.canvas.fill_rect(
            rect.0 as i32 + 3,
            rect.1 as i32 + 3,
            (rect.2 - rect.0) as i32,
            (rect.3 - rect.1) as i32,
            [224, 218, 206],
        );
        self.canvas.fill_rect(
            rect.0 as i32,
            rect.1 as i32,
            (rect.2 - rect.0) as i32,
            (rect.3 - rect.1) as i32,
            [252, 249, 242],
        );
        let mut attrs = TextAttributes::default();
        attrs.size = config::PROJECT_PANEL_MENU_FONT;
        for (index, label) in menu.labels.iter().enumerate() {
            let item = menu.rects[index];
            if menu.hover == Some(index) {
                self.canvas.fill_rect(
                    item.0 as i32,
                    item.1 as i32,
                    (item.2 - item.0) as i32,
                    (item.3 - item.1) as i32,
                    [238, 231, 214],
                );
            }
            let color = if menu.commands[index] == PanelCommand::Delete {
                [170, 52, 38]
            } else {
                PANEL_TEXT
            };
            self.text.draw_clipped(
                &mut self.canvas,
                label,
                item.0 + 14.0,
                item.1 + 9.0,
                &attrs,
                color,
                (item.0 as i32, item.1 as i32, item.2 as i32, item.3 as i32),
            );
        }
    }

    fn run_panel_action(&mut self, action: PanelCommand) {
        if self.is_read_only() {
            self.show_read_only_hint();
            return;
        }
        match action {
            PanelCommand::NewFile => self.start_new_file(),
            PanelCommand::NewFolder => self.start_new_folder(),
            PanelCommand::Rename => self.start_rename(),
            PanelCommand::Delete => self.delete_selected_member(),
            PanelCommand::Import => self.import_project_files(),
            PanelCommand::SetEntry => {
                let selected = self
                    .project
                    .as_ref()
                    .and_then(|project| project.selection.clone());
                if let Some(path) = selected {
                    if let Some(project) = self.project.as_mut() {
                        if let Err(error) = project.set_entry(&path) {
                            self.output.error(error);
                        }
                    }
                    self.dirty = true;
                }
            }
            PanelCommand::SetIcon => {
                let selected = self
                    .project
                    .as_ref()
                    .and_then(|project| project.selection.clone());
                if let Some(path) = selected {
                    if let Some(project) = self.project.as_mut() {
                        if let Err(error) = project.set_icon(&path) {
                            self.output.error(error);
                        }
                    }
                    self.dirty = true;
                }
            }
        }
    }

    fn project_import_target(&self) -> String {
        let Some(project) = self.project.as_ref() else {
            return String::new();
        };
        let Some(path) = project.selection.as_deref() else {
            return String::new();
        };
        if project.document.project.is_dir(path) {
            path.to_string()
        } else {
            crate::crapp::paths::split_parent(path).0.to_string()
        }
    }

    pub fn drop_hovered(&mut self, hovering: bool) -> bool {
        if self.drop_hover == hovering {
            return false;
        }
        self.drop_hover = hovering;
        self.dirty = true;
        true
    }

    pub fn import_dropped_path(&mut self, path: &std::path::Path) -> bool {
        self.drop_hover = false;
        if self.project.is_none() {
            return false;
        }
        if self.is_read_only() {
            self.show_read_only_hint();
            return true;
        }
        let target = self.project_import_target();
        let report = match self.project.as_mut() {
            Some(project) => project.import_external_path(&target, path),
            None => return false,
        };
        for error in report.errors {
            self.output.error(error);
        }
        if !report.imported.is_empty() {
            self.window_notify_project_changed();
        }
        self.dirty = true;
        true
    }

    fn start_inline_rename(&mut self, path: &str, input: String, replace_on_type: bool) {
        let cursor = input.chars().count();
        if let Some(project) = self.project.as_mut() {
            project.selection = Some(path.to_string());
            project.prompt = Some(ProjectPrompt {
                kind: ProjectPromptKind::Rename,
                input,
                cursor,
                replace_on_type,
                error: None,
            });
        }
        self.dirty = true;
    }

    fn start_new_file(&mut self) {
        let parent = self.project_import_target();
        for suffix in 0..100 {
            let name = if suffix == 0 {
                "untitled.crayon".to_string()
            } else {
                format!("untitled-{}.crayon", suffix + 1)
            };
            let result = self
                .project
                .as_mut()
                .map(|project| project.create_file(&parent, &name))
                .unwrap_or_else(|| Err("the project is not open".to_string()));
            match result {
                Ok(path) => {
                    self.activate_member(&path);
                    self.start_inline_rename(&path, name, true);
                    return;
                }
                Err(_) => continue,
            }
        }
    }

    fn start_new_folder(&mut self) {
        let parent = self.project_import_target();
        for suffix in 0..100 {
            let name = if suffix == 0 {
                "folder".to_string()
            } else {
                format!("folder-{}", suffix + 1)
            };
            let result = self
                .project
                .as_mut()
                .map(|project| project.create_folder(&parent, &name))
                .unwrap_or_else(|| Err("the project is not open".to_string()));
            if let Ok(path) = result {
                self.start_inline_rename(&path, name, true);
                return;
            }
        }
    }

    fn start_rename(&mut self) {
        let selected = self
            .project
            .as_ref()
            .and_then(|project| project.selection.clone());
        if let Some(path) = selected {
            let name = crate::crapp::paths::split_parent(&path).1.to_string();
            self.start_inline_rename(&path, name, true);
        }
    }

    fn handle_project_prompt_key(
        &mut self,
        event: &winit::event::KeyEvent,
        _shift: bool,
        primary: bool,
    ) -> bool {
        let Some(project) = self.project.as_mut() else {
            return false;
        };
        let Some(prompt) = project.prompt.as_mut() else {
            return false;
        };
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                project.prompt = None;
                self.dirty = true;
                return true;
            }
            Key::Named(NamedKey::Enter) => {
                let kind = prompt.kind;
                let input = prompt.input.clone();
                project.prompt = None;
                self.commit_project_prompt(kind, &input);
                return true;
            }
            Key::Named(NamedKey::Backspace) => {
                if prompt.replace_on_type {
                    prompt.input.clear();
                    prompt.cursor = 0;
                    prompt.replace_on_type = false;
                } else {
                    detail_backspace(&mut prompt.input, &mut prompt.cursor);
                }
                self.dirty = true;
                return true;
            }
            Key::Named(NamedKey::Delete) => {
                if !prompt.replace_on_type {
                    detail_delete(&mut prompt.input, &mut prompt.cursor);
                }
                self.dirty = true;
                return true;
            }
            Key::Named(NamedKey::ArrowLeft) => {
                prompt.cursor = prompt.cursor.saturating_sub(1);
                prompt.replace_on_type = false;
                self.dirty = true;
                return true;
            }
            Key::Named(NamedKey::ArrowRight) => {
                prompt.cursor = (prompt.cursor + 1).min(prompt.input.chars().count());
                prompt.replace_on_type = false;
                self.dirty = true;
                return true;
            }
            Key::Named(NamedKey::Home) => {
                prompt.cursor = 0;
                prompt.replace_on_type = false;
                self.dirty = true;
                return true;
            }
            Key::Named(NamedKey::End) => {
                prompt.cursor = prompt.input.chars().count();
                prompt.replace_on_type = false;
                self.dirty = true;
                return true;
            }
            Key::Named(NamedKey::Space) => {
                if primary {
                    return true;
                }
                if prompt.replace_on_type {
                    prompt.input.clear();
                    prompt.cursor = 0;
                    prompt.replace_on_type = false;
                }
                detail_insert_text(&mut prompt.input, &mut prompt.cursor, " ");
                prompt.error = None;
                self.dirty = true;
                return true;
            }
            Key::Character(chars) => {
                if primary {
                    if chars.eq_ignore_ascii_case("a") {
                        prompt.replace_on_type = true;
                    }
                    return true;
                }
                if prompt.replace_on_type {
                    prompt.input.clear();
                    prompt.cursor = 0;
                    prompt.replace_on_type = false;
                }
                detail_insert_text(&mut prompt.input, &mut prompt.cursor, chars);
                prompt.error = None;
                self.dirty = true;
                return true;
            }
            _ => {}
        }
        true
    }

    fn append_project_prompt(&mut self, text: &str) {
        if let Some(prompt) = self
            .project
            .as_mut()
            .and_then(|project| project.prompt.as_mut())
        {
            if prompt.replace_on_type {
                prompt.input.clear();
                prompt.replace_on_type = false;
            }
            prompt.input.push_str(text);
            prompt.error = None;
            self.dirty = true;
        }
    }

    fn commit_project_prompt(&mut self, kind: ProjectPromptKind, input: &str) {
        let selected = self
            .project
            .as_ref()
            .and_then(|project| project.selection.clone());
        let parent = match kind {
            ProjectPromptKind::Rename => String::new(),
            _ => selected
                .as_deref()
                .map(|path| {
                    let project = self.project.as_ref().expect("project");
                    if project.document.project.is_dir(path) {
                        path.to_string()
                    } else {
                        crate::crapp::paths::split_parent(path).0.to_string()
                    }
                })
                .unwrap_or_default(),
        };
        let result = match kind {
            ProjectPromptKind::NewFile => {
                let result = self
                    .project
                    .as_mut()
                    .map(|project| project.create_file(&parent, input))
                    .unwrap_or_else(|| Err("the project is not open".to_string()));
                if let Ok(path) = &result {
                    self.activate_member(path);
                }
                result
            }
            ProjectPromptKind::NewFolder => self
                .project
                .as_mut()
                .map(|project| project.create_folder(&parent, input))
                .unwrap_or_else(|| Err("the project is not open".to_string()))
                .map(|_| String::new()),
            ProjectPromptKind::Rename => {
                let Some(path) = selected else {
                    return;
                };
                let result = self
                    .project
                    .as_mut()
                    .map(|project| project.rename_entry(&path, input))
                    .unwrap_or_else(|| Err("the project is not open".to_string()));
                if result.is_ok() {
                    let active = self
                        .project
                        .as_ref()
                        .and_then(|project| project.active.clone());
                    self.member = active.map(|path| MemberView { path });
                }
                result
            }
        };
        match result {
            Ok(_) => {
                self.dirty = true;
                self.window_notify_project_changed();
            }
            Err(error) => {
                if let Some(project) = self.project.as_mut() {
                    let cursor = input.chars().count();
                    project.prompt = Some(ProjectPrompt {
                        kind,
                        input: input.to_string(),
                        cursor,
                        replace_on_type: false,
                        error: Some(error),
                    });
                }
                self.dirty = true;
            }
        }
    }

    fn delete_selected_member(&mut self) {
        let Some(path) = self
            .project
            .as_ref()
            .and_then(|project| project.selection.clone())
        else {
            return;
        };
        let name = crate::crapp::paths::split_parent(&path).1.to_string();
        let answer = rfd::MessageDialog::new()
            .set_title(self.ui_locale.app_text("crapp.delete"))
            .set_description(crate::i18n::fill(
                &self.ui_locale.app_text("crapp.delete_message"),
                &[("path", &name)],
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if !matches!(answer, rfd::MessageDialogResult::Yes) {
            return;
        }
        let mut result = self
            .project
            .as_mut()
            .map(|project| project.delete_entry(&path))
            .unwrap_or_else(|| Err("the project is not open".to_string()));
        if let Err(error) = &result {
            if error.contains("referenced by the 'entry'")
                || error.contains("referenced by the 'icon'")
            {
                let field = if error.contains("'entry'") {
                    "entry"
                } else {
                    "icon"
                };
                let answer = rfd::MessageDialog::new()
                    .set_title(self.ui_locale.app_text("crapp.delete"))
                    .set_description(crate::i18n::fill(
                        &self.ui_locale.app_text("crapp.clear_reference_message"),
                        &[("path", &path)],
                    ))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show();
                if matches!(answer, rfd::MessageDialogResult::Yes) {
                    if let Some(project) = self.project.as_mut() {
                        project.clear_reference(field);
                    }
                    result = self
                        .project
                        .as_mut()
                        .map(|project| project.delete_entry(&path))
                        .unwrap_or_else(|| Err("the project is not open".to_string()));
                }
            }
        }
        match result {
            Ok(()) => {
                if self.member_path().is_some_and(|member| {
                    member == path.as_str() || member.starts_with(&format!("{path}/"))
                }) {
                    let entry = self
                        .project
                        .as_ref()
                        .map(|project| project.entry().to_string())
                        .unwrap_or_default();
                    self.activate_member(&entry);
                }
                self.window_notify_project_changed();
            }
            Err(error) => {
                self.show_project_error(&error);
            }
        }
        self.dirty = true;
    }

    fn import_project_files(&mut self) {
        let Some(paths) = rfd::FileDialog::new().pick_files() else {
            return;
        };
        let target = self.project_import_target();
        for path in paths {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.show_project_error(&crate::i18n::fill(
                        &self.ui_locale.app_text("crapp.read_failed"),
                        &[
                            ("path", &path.display().to_string()),
                            ("detail", &error.to_string()),
                        ],
                    ));
                    continue;
                }
            };
            if let Err(error) = self
                .project
                .as_mut()
                .map(|project| project.import_file(&target, name, bytes))
                .unwrap_or_else(|| Err("the project is not open".to_string()))
            {
                self.show_project_error(&error);
            }
        }
        self.window_notify_project_changed();
        self.dirty = true;
    }

    fn show_project_error(&mut self, message: &str) {
        self.output.error(message.to_string());
        self.global_error = Some(message.to_string());
        self.dirty = true;
    }

    fn show_read_only_hint(&mut self) {
        self.global_error = Some(self.ui_locale.app_text("crapp.read_only_hint"));
        self.dirty = true;
    }

    fn window_notify_project_changed(&mut self) {
        self.dirty = true;
    }

    fn draw_asset_surface(&mut self, geo: &Geo) {
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let Some(path) = project.selection.clone() else {
            return;
        };
        let size = project
            .member_bytes(&path)
            .map_or(0, |bytes| bytes.len() as u64);
        let name = crate::crapp::paths::split_parent(&path).1.to_string();
        let is_icon = project.document.project.manifest.meta.icon.as_deref() == Some(&path);
        let is_entry = project.entry() == path;
        let x = geo.left + geo.margin + geo.gutter;
        let y = geo.code_top;
        let mut title = TextAttributes::default();
        title.size = 26.0;
        title.weight = 700.0;
        let mut small = TextAttributes::default();
        small.size = 14.0;
        self.text
            .draw(&mut self.canvas, &name, x, y, &title, PANEL_TEXT);
        self.text.draw(
            &mut self.canvas,
            &format!("{} · binary asset", human_size(size)),
            x,
            y + 34.0,
            &small,
            PANEL_MUTED,
        );
        let mut detail = TextAttributes::default();
        detail.size = 14.0;
        let mut lines = vec![path.clone()];
        if is_entry {
            lines.push("This file is the application entry.".to_string());
        }
        if is_icon {
            lines.push("This file is the application icon.".to_string());
        }
        lines.push("This is an asset, not a text file.".to_string());
        let mut ly = y + 70.0;
        for line in lines {
            self.text
                .draw(&mut self.canvas, &line, x, ly, &detail, PANEL_MUTED);
            ly += 22.0;
        }
    }

    fn draw_details_surface(&mut self, geo: &Geo) {
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let labels = [
            self.ui_locale.app_text("crapp.id"),
            self.ui_locale.app_text("crapp.name"),
            self.ui_locale.app_text("crapp.version"),
            self.ui_locale.app_text("crapp.description"),
            self.ui_locale.app_text("crapp.license"),
            self.ui_locale.app_text("crapp.api_version"),
            self.ui_locale.app_text("crapp.tags"),
            self.ui_locale.app_text("crapp.authors"),
            self.ui_locale.app_text("crapp.entry"),
            self.ui_locale.app_text("crapp.icon"),
            self.ui_locale.app_text("crapp.locale"),
        ];
        let focus = project.form.focus;
        let editing = project.form.editing.clone();
        let cursor = project.form.cursor;
        let scroll = project.form.scroll;
        let mut rows = Vec::new();
        for (index, field) in crate::crapp::session::DetailsForm::FIELDS
            .iter()
            .enumerate()
        {
            let value = if focus == index {
                editing
                    .clone()
                    .unwrap_or_else(|| project.form_value(*field))
            } else {
                project.form_value(*field)
            };
            rows.push((labels[index].clone(), value, index));
        }
        let error = project.form.error.clone();
        let warnings = project.warnings.clone();
        let picker = project.form.picker.clone();

        let x = geo.left + geo.margin + geo.gutter;
        let width = (geo.text_right - x).max(120.0);
        let top = geo.code_top;
        let row_h = config::PROJECT_DETAILS_ROW_HEIGHT;
        let label_w = 220.0_f32.min(width * 0.42);
        let mut attrs = TextAttributes::default();
        attrs.size = config::PROJECT_DETAILS_FONT;
        let mut attrs_bold = attrs.clone();
        attrs_bold.weight = 700.0;
        let mut small = TextAttributes::default();
        small.size = config::PROJECT_DETAILS_SMALL;

        for (index, (label, value, field_index)) in rows.iter().enumerate() {
            let y = top + index as f32 * row_h - scroll;
            if y + row_h < top || y > geo.code_bottom {
                continue;
            }
            let focused = focus == index;
            self.text.draw(
                &mut self.canvas,
                label,
                x,
                y + 6.0,
                if focused { &attrs_bold } else { &attrs },
                if focused { PANEL_ACCENT } else { PANEL_MUTED },
            );
            let box_x = x + label_w;
            let box_w = (width - label_w).max(60.0);
            let box_h = 40.0;
            let is_picker = matches!(
                crate::crapp::session::DetailsForm::FIELDS[*field_index],
                crate::crapp::session::DetailsField::Entry
                    | crate::crapp::session::DetailsField::Icon
            );
            let value = if is_picker && value.is_empty() {
                self.ui_locale.app_text("crapp.choose")
            } else {
                value.clone()
            };
            self.canvas.fill_rect(
                box_x as i32,
                y as i32,
                box_w as i32,
                box_h as i32,
                if focused {
                    CARD_SELECTED
                } else {
                    PANEL_BUTTON_BG
                },
            );
            self.canvas.fill_rect(
                box_x as i32,
                y as i32,
                box_w as i32,
                1,
                if focused {
                    PANEL_ACCENT
                } else {
                    PANEL_BUTTON_BORDER
                },
            );
            self.canvas.fill_rect(
                box_x as i32,
                (y + box_h) as i32,
                box_w as i32,
                1,
                if focused {
                    PANEL_ACCENT
                } else {
                    PANEL_BUTTON_BORDER
                },
            );
            self.text.draw_clipped(
                &mut self.canvas,
                &value,
                box_x + 8.0,
                y + 4.0,
                &attrs,
                PANEL_TEXT,
                (
                    box_x as i32,
                    y as i32,
                    (box_x + box_w) as i32,
                    (y + box_h) as i32,
                ),
            );
            if focused && !is_picker && editing.is_some() {
                let prefix: String = value.chars().take(cursor).collect();
                let caret_x = box_x + 8.0 + self.text.measure(&prefix, &attrs).0.min(box_w - 10.0);
                self.canvas.fill_rect(
                    caret_x as i32,
                    (y + 5.0) as i32,
                    2,
                    (box_h - 10.0) as i32,
                    CARET,
                );
            }
        }

        let mut status_y = top + rows.len() as f32 * row_h - scroll + 6.0;
        if let Some(error) = error {
            self.text
                .draw(&mut self.canvas, &error, x, status_y, &small, ERROR_TEXT);
            status_y += 16.0;
        }
        for warning in warnings.iter().take(4) {
            self.text.draw_clipped(
                &mut self.canvas,
                warning,
                x,
                status_y,
                &small,
                PANEL_MUTED,
                (
                    x as i32,
                    status_y as i32,
                    geo.text_right as i32,
                    geo.code_bottom as i32,
                ),
            );
            status_y += 15.0;
        }
        self.text.draw(
            &mut self.canvas,
            &self.ui_locale.app_text("crapp.details_hint"),
            x,
            (geo.code_bottom - 22.0).max(status_y + 8.0),
            &small,
            PANEL_MUTED,
        );

        if let Some(picker) = picker {
            let list_x = x + label_w;
            let list_w = width - label_w;
            let item_h = 36.0;
            let max_items = ((geo.code_bottom - top) / item_h)
                .floor()
                .max(1.0)
                .min(64.0) as usize;
            let start = picker.selected.saturating_sub(max_items.saturating_sub(1));
            let end = (start + max_items).min(picker.items.len());
            let list_h = (end.saturating_sub(start)) as f32 * item_h;
            self.canvas.fill_rect(
                list_x as i32,
                top as i32,
                list_w as i32,
                list_h as i32,
                CARD,
            );
            for index in start..end {
                let y = top + (index - start) as f32 * item_h;
                if index == picker.selected {
                    self.canvas.fill_rect(
                        list_x as i32,
                        y as i32,
                        list_w as i32,
                        item_h as i32,
                        PANEL_SELECTED,
                    );
                }
                self.text.draw_clipped(
                    &mut self.canvas,
                    &picker.items[index],
                    list_x + 8.0,
                    y + 2.0,
                    &attrs,
                    PANEL_TEXT,
                    (
                        list_x as i32,
                        y as i32,
                        (list_x + list_w) as i32,
                        (y + item_h) as i32,
                    ),
                );
            }
        }
    }

    fn details_mouse_press(&mut self, x: f32, y: f32) -> bool {
        if self.is_read_only() {
            self.show_read_only_hint();
            return true;
        }
        let geo = self.geometry();
        let top = geo.code_top;
        let row_h = config::PROJECT_DETAILS_ROW_HEIGHT;
        let Some(project) = self.project.as_mut() else {
            return true;
        };
        if project.form.picker.is_some() {
            let item_h = 36.0;
            let max_items = ((geo.code_bottom - top) / item_h)
                .floor()
                .max(1.0)
                .min(64.0) as usize;
            let field_x = geo.left + geo.margin + geo.gutter;
            let field_width = (geo.text_right - field_x).max(120.0);
            let label_w = 220.0_f32.min(field_width * 0.42);
            let list_x = field_x + label_w;
            let list_w = field_width - label_w;
            let mut selected_value = None;
            let mut selected_icon = false;
            if let Some(picker) = project.form.picker.as_mut() {
                let start = picker.selected.saturating_sub(max_items.saturating_sub(1));
                let end = (start + max_items).min(picker.items.len());
                let list_h = end.saturating_sub(start) as f32 * item_h;
                let inside = x >= list_x && x <= list_x + list_w && y >= top && y <= top + list_h;
                if inside && !picker.items.is_empty() {
                    let index = start + ((y - top) / item_h).floor().max(0.0) as usize;
                    if index < picker.items.len() {
                        selected_value = Some(picker.items[index].clone());
                        selected_icon = picker.icon;
                    }
                }
            }
            match selected_value {
                Some(value) => {
                    project.form.picker = None;
                    project.form.editing = None;
                    let field = if selected_icon {
                        crate::crapp::session::DetailsField::Icon
                    } else {
                        crate::crapp::session::DetailsField::Entry
                    };
                    let _ = project.commit_form(field, &value);
                    self.dirty = true;
                    return true;
                }
                None => {
                    // A click outside the open list dismisses it and then
                    // behaves like a normal click on the page.
                    project.form.picker = None;
                    self.dirty = true;
                }
            }
        }
        let scroll = project.form.scroll;
        let index = ((y - top + scroll) / row_h).floor();
        if index < 0.0 {
            return true;
        }
        let index = index as usize;
        if index >= crate::crapp::session::DetailsForm::FIELDS.len() {
            return true;
        }
        let same_editing = self
            .project
            .as_ref()
            .is_some_and(|project| project.form.editing.is_some() && project.form.focus == index);
        if !same_editing {
            self.commit_form_edit();
        }
        let cursor = if same_editing {
            let value = self
                .project
                .as_ref()
                .and_then(|project| project.form.editing.clone())
                .unwrap_or_default();
            let field_x = geo.left + geo.margin + geo.gutter;
            let field_width = (geo.text_right - field_x).max(120.0);
            let label_w = 220.0_f32.min(field_width * 0.42);
            let mut attrs = TextAttributes::default();
            attrs.size = config::PROJECT_DETAILS_FONT;
            Some(self.detail_cursor_at(&value, x - (field_x + label_w + 8.0), &attrs))
        } else {
            None
        };
        let Some(project) = self.project.as_mut() else {
            return true;
        };
        project.form.focus = index;
        let field = project.form.field();
        match field {
            crate::crapp::session::DetailsField::Entry
            | crate::crapp::session::DetailsField::Icon => {
                let icon = field == crate::crapp::session::DetailsField::Icon;
                let items = project.picker_items(icon);
                project.form.picker = Some(crate::crapp::session::DetailsPicker {
                    icon,
                    selected: 0,
                    items,
                });
            }
            _ => {
                if let Some(cursor) = cursor {
                    project.form.cursor = cursor;
                } else {
                    project.form.editing = Some(project.form_value(field));
                    project.form.cursor = project
                        .form
                        .editing
                        .as_ref()
                        .map_or(0, |value| value.chars().count());
                }
            }
        }
        self.dirty = true;
        true
    }

    fn detail_cursor_at(&mut self, value: &str, rel_x: f32, attrs: &TextAttributes) -> usize {
        let mut best = 0;
        let mut best_distance = f32::INFINITY;
        for (index, _) in value
            .char_indices()
            .chain(std::iter::once((value.len(), ' ')))
        {
            let width = self.text.measure(&value[..index], attrs).0;
            let distance = (width - rel_x).abs();
            if distance < best_distance {
                best_distance = distance;
                best = index;
            }
        }
        value[..best].chars().count()
    }

    fn commit_form_edit(&mut self) {
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let Some(value) = project.form.editing.take() else {
            return;
        };
        let field = project.form.field();
        if let Err(error) = project.commit_form(field, &value) {
            project.form.error = Some(error);
            project.form.editing = Some(value);
        } else if field == crate::crapp::session::DetailsField::Locale && !value.trim().is_empty() {
            // Choosing a project language also inserts that language's complete
            // vocabulary when the manifest does not already define one.
            if let Some(locale) = self.locales.resolve(value.trim()) {
                if let Some(localization) = project.document.project.manifest.localization.as_mut()
                {
                    if localization.language.is_empty() {
                        localization.language = crate::editor::project_language_aliases(&locale);
                    }
                }
            }
        }
        self.dirty = true;
    }

    fn handle_details_key(&mut self, event: &winit::event::KeyEvent, primary: bool) -> bool {
        if self.is_read_only() {
            self.show_read_only_hint();
            return true;
        }
        if primary {
            if let Key::Character(chars) = &event.logical_key {
                if chars.eq_ignore_ascii_case("s") {
                    self.pending_host_save = true;
                    return true;
                }
            }
        }
        let Some(project) = self.project.as_mut() else {
            return false;
        };
        if let Some(picker) = project.form.picker.as_mut() {
            match &event.logical_key {
                Key::Named(NamedKey::Escape) => project.form.picker = None,
                Key::Named(NamedKey::ArrowDown) => {
                    picker.selected =
                        (picker.selected + 1).min(picker.items.len().saturating_sub(1));
                }
                Key::Named(NamedKey::ArrowUp) => {
                    picker.selected = picker.selected.saturating_sub(1);
                }
                Key::Named(NamedKey::Enter) if !picker.items.is_empty() => {
                    let value = picker.items[picker.selected].clone();
                    let icon = picker.icon;
                    project.form.picker = None;
                    let field = if icon {
                        crate::crapp::session::DetailsField::Icon
                    } else {
                        crate::crapp::session::DetailsField::Entry
                    };
                    if let Err(error) = project.commit_form(field, &value) {
                        project.form.error = Some(error);
                    }
                }
                _ => {}
            }
            self.dirty = true;
            return true;
        }
        if project.form.editing.is_some() {
            match &event.logical_key {
                Key::Named(NamedKey::Escape) => {
                    project.form.editing = None;
                }
                Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Tab) => {
                    self.commit_form_edit();
                    if let Some(project) = self.project.as_mut() {
                        let shift = self.modifiers.shift_key();
                        let len = crate::crapp::session::DetailsForm::FIELDS.len();
                        project.form.focus = if shift {
                            (project.form.focus + len - 1) % len
                        } else {
                            (project.form.focus + 1) % len
                        };
                        let field = project.form.field();
                        if matches!(
                            field,
                            crate::crapp::session::DetailsField::Entry
                                | crate::crapp::session::DetailsField::Icon
                        ) {
                            let icon = field == crate::crapp::session::DetailsField::Icon;
                            let items = project.picker_items(icon);
                            project.form.picker = Some(crate::crapp::session::DetailsPicker {
                                icon,
                                selected: 0,
                                items,
                            });
                        } else {
                            project.form.editing = Some(project.form_value(field));
                            project.form.cursor = project
                                .form
                                .editing
                                .as_ref()
                                .map_or(0, |value| value.chars().count());
                        }
                    }
                }
                Key::Named(NamedKey::Backspace) => {
                    if let Some(value) = project.form.editing.as_mut() {
                        detail_backspace(value, &mut project.form.cursor);
                    }
                }
                Key::Named(NamedKey::Delete) => {
                    if let Some(value) = project.form.editing.as_mut() {
                        detail_delete(value, &mut project.form.cursor);
                    }
                }
                Key::Named(NamedKey::ArrowLeft) => {
                    project.form.cursor = project.form.cursor.saturating_sub(1);
                }
                Key::Named(NamedKey::ArrowRight) => {
                    let count = project
                        .form
                        .editing
                        .as_ref()
                        .map_or(0, |value| value.chars().count());
                    project.form.cursor = (project.form.cursor + 1).min(count);
                }
                Key::Named(NamedKey::Home) => project.form.cursor = 0,
                Key::Named(NamedKey::End) => {
                    project.form.cursor = project
                        .form
                        .editing
                        .as_ref()
                        .map_or(0, |value| value.chars().count());
                }
                Key::Named(NamedKey::Space) if !primary => {
                    if let Some(value) = project.form.editing.as_mut() {
                        detail_insert_text(value, &mut project.form.cursor, " ");
                    }
                }
                Key::Character(chars) if !primary => {
                    if let Some(value) = project.form.editing.as_mut() {
                        detail_insert_text(value, &mut project.form.cursor, chars);
                    }
                }
                _ => {}
            }
            self.dirty = true;
            return true;
        }
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                let field = project.form.field();
                if let Some(value) = project.form.editing.take() {
                    if let Err(error) = project.commit_form(field, &value) {
                        project.form.error = Some(error);
                        project.form.editing = Some(value);
                    }
                }
                project.surface = ProjectSurface::Files;
            }
            Key::Named(NamedKey::ArrowDown) | Key::Named(NamedKey::Tab) => {
                let len = crate::crapp::session::DetailsForm::FIELDS.len();
                project.form.focus = (project.form.focus + 1) % len;
            }
            Key::Named(NamedKey::ArrowUp) => {
                let len = crate::crapp::session::DetailsForm::FIELDS.len();
                project.form.focus = (project.form.focus + len - 1) % len;
            }
            Key::Named(NamedKey::Enter) => {
                let field = project.form.field();
                if matches!(
                    field,
                    crate::crapp::session::DetailsField::Entry
                        | crate::crapp::session::DetailsField::Icon
                ) {
                    let icon = field == crate::crapp::session::DetailsField::Icon;
                    let items = project.picker_items(icon);
                    project.form.picker = Some(crate::crapp::session::DetailsPicker {
                        icon,
                        selected: 0,
                        items,
                    });
                } else {
                    project.form.editing = Some(project.form_value(field));
                    project.form.cursor = project
                        .form
                        .editing
                        .as_ref()
                        .map_or(0, |value| value.chars().count());
                }
            }
            _ => {}
        }
        self.dirty = true;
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
        if let Some(surface) = self.project.as_ref().map(|project| project.surface) {
            if surface != ProjectSurface::Files {
                self.draw_header(&geo);
                self.draw_project_panel(&geo);
                match surface {
                    ProjectSurface::Details => self.draw_details_surface(&geo),
                    ProjectSurface::Asset => self.draw_asset_surface(&geo),
                    ProjectSurface::Files => {}
                }
                self.draw_context_menu();
                return;
            }
        }

        // Page furniture.
        self.canvas
            .fill_rect(0, 0, width, geo.header as i32, HEADER_BG);
        self.canvas
            .fill_rect(0, geo.header as i32 - 2, width, 2, RULE);
        self.canvas.fill_rect(
            (geo.left + geo.margin * 0.4) as i32,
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
            (geo.left + geo.margin * 0.4) as i32,
            geo.code_top as i32,
            geo.text_x as i32,
            geo.code_bottom as i32,
        );

        let first = geo.line_at_offset(self.scroll, geo.rows);
        let script_locale = self.script_locale();
        let mut row = first;
        while row < geo.rows {
            let y = geo.code_top + geo.line_top(row) - self.scroll;
            if y >= geo.code_bottom {
                break;
            }
            let text_y = y + 2.0;
            let row_top = y.max(geo.code_top);
            let row_bottom = (y + geo.line_step).min(geo.code_bottom);
            let row_h = row_bottom - row_top;
            if row_h <= 0.0 {
                row += 1;
                continue;
            }

            if geo.fold.summary(row) {
                self.draw_folded_header(&geo, row_top, row_bottom, text_y);
                row += 1;
                continue;
            }
            let Some(idx) = geo.fold.row_to_line(row, self.lines.len()) else {
                row += 1;
                continue;
            };
            let line = self.lines[idx].clone();
            let layout = self.text.layout(&line, &geo.attrs);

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
                        let (sel_from, sel_to) = layout.span(from, to);
                        let sel_top = (y + geo.line_step * 0.08).max(geo.code_top);
                        let sel_bottom = (y + geo.line_step * 0.92).min(geo.code_bottom);
                        if sel_bottom > sel_top && sel_to > sel_from {
                            self.canvas.fill_rect(
                                (geo.text_x + sel_from) as i32,
                                sel_top as i32,
                                (sel_to - sel_from) as i32,
                                (sel_bottom - sel_top) as i32,
                                SELECTION,
                            );
                        }
                    }
                }
            }

            self.draw_find_highlights(&geo, &layout, idx, y);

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
                let Some((start, end)) = layout.token_bounds(start, end) else {
                    continue;
                };
                let piece: String = line.chars().skip(start).take(end - start).collect();
                if piece.is_empty() {
                    continue;
                }
                let x = geo.text_x + layout.x_at(start);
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
            row += 1;
        }

        self.draw_error_panel(&geo);

        // Caret.
        if self.caret_visible {
            if let Some(row) = geo.fold.line_to_row(self.cursor.line, self.lines.len()) {
                let y = geo.code_top + geo.line_top(row) - self.scroll;
                let top = (y + geo.line_step * 0.12).max(geo.code_top);
                let bottom = (y + geo.line_step * 0.88).min(geo.code_bottom);
                let caret_line = self.lines[self.cursor.line].clone();
                let caret_layout = self.text.layout(&caret_line, &geo.attrs);
                let x = geo.text_x + caret_layout.x_at(self.cursor.col);
                if bottom > top && x < geo.width - config::EDITOR_SCROLLBAR_INSET {
                    self.canvas.fill_rect(
                        x as i32 - 1,
                        top as i32,
                        3,
                        (bottom - top) as i32,
                        CARET,
                    );
                }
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
        self.draw_project_panel(&geo);
        self.draw_global_panel(&geo);
        if self.find.is_some() {
            self.draw_find_bar(&geo);
        } else {
            self.draw_rename_bar(&geo);
        }
        self.draw_context_menu();
    }

    /// Draw the one-row summary that replaces a folded comment header.
    fn draw_folded_header(&mut self, geo: &Geo, row_top: f32, row_bottom: f32, text_y: f32) {
        let text_left = geo.text_x - 4.0;
        let text_w = (geo.text_right - text_left).max(1.0);
        self.canvas.fill_rect(
            text_left as i32,
            row_top as i32,
            text_w as i32,
            (row_bottom - row_top) as i32,
            FOLDED_HEADER_BG,
        );
        let size = 4.0;
        let triangle_y = text_y + (geo.line_step - (2.0 * size - 1.0)) * 0.5 - 2.0;
        draw_triangle_right(
            &mut self.canvas,
            geo.text_x,
            triangle_y,
            size,
            LINE_NO_CURRENT,
        );
        let count = self.header_len.to_string();
        let label = fill(
            &self.ui_locale.app_text("editor.header_folded"),
            &[("count", &count)],
        );
        let clip = (
            geo.text_x as i32 - 2,
            row_top as i32,
            geo.text_right as i32,
            row_bottom as i32,
        );
        self.text.draw_clipped(
            &mut self.canvas,
            &label,
            geo.text_x + size * 2.0 + 6.0,
            text_y,
            &geo.attrs,
            COMMENT,
            clip,
        );
    }

    /// Page-space visible band of the inline error panel, clipped to the code
    /// area. Shared by drawing and hit testing so the two cannot drift.
    fn inline_error_band(&self, geo: &Geo) -> Option<(f32, f32)> {
        let panel = geo.panel.as_ref()?;
        let top = geo.code_top + panel.top - self.scroll;
        let bottom = top + panel.height;
        let vis_top = top.max(geo.code_top);
        let vis_bottom = bottom.min(geo.code_bottom);
        (vis_bottom > vis_top).then_some((vis_top, vis_bottom))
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
        let Some((vis_top, vis_bottom)) = self.inline_error_band(geo) else {
            return;
        };
        let copied = self.panel_copy_flash.is_some_and(|at| {
            at.elapsed() < Duration::from_millis(config::EDITOR_ERROR_PANEL_COPY_FLASH_MS)
        });
        let (bg, accent) = if copied {
            (ERROR_PANEL_COPIED_BG, ERROR_PANEL_COPIED_ACCENT)
        } else {
            (ERROR_PANEL_BG, ERROR_TEXT)
        };
        self.canvas.fill_rect(
            text_left as i32,
            vis_top as i32,
            text_w as i32,
            (vis_bottom - vis_top) as i32,
            bg,
        );
        self.canvas.fill_rect(
            text_left as i32,
            vis_top as i32,
            config::EDITOR_ERROR_PANEL_ACCENT as i32,
            (vis_bottom - vis_top) as i32,
            accent,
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
        let title = match self.project.as_ref().map(|project| project.surface) {
            Some(ProjectSurface::Details) => self.ui_locale.app_text("crapp.details"),
            Some(ProjectSurface::Asset) => self
                .project
                .as_ref()
                .and_then(|project| project.selection.clone())
                .map(|path| crate::crapp::paths::split_parent(&path).1.to_string())
                .unwrap_or_else(|| self.display_name()),
            _ => self.display_name(),
        };
        let y = (geo.header - geo.small_step) * 0.5;
        let mut title_attrs = geo.attrs.clone();
        title_attrs.size = 26.0;
        title_attrs.weight = 700.0;
        let title_w = self.text.advance(&title, &title_attrs);
        self.text.draw(
            &mut self.canvas,
            &title,
            geo.left + geo.margin,
            y + 2.0,
            &title_attrs,
            HEADER_TEXT,
        );

        let version = format!("v{}", self.script_version());
        let mut version_attrs = geo.small.clone();
        version_attrs.weight = 700.0;
        self.text.draw(
            &mut self.canvas,
            &version,
            geo.left + geo.margin + title_w + 10.0,
            y + 4.0,
            &version_attrs,
            HEADER_HINT,
        );
        if let Some((x0, _y0, _x1, _y1)) = geo.header_toggle {
            let size = 4.0;
            let marker_y = y + (geo.small_step - (2.0 * size - 1.0)) * 0.5 + 3.0;
            if self.header_collapsed {
                draw_triangle_right(&mut self.canvas, x0 + 2.0, marker_y, size, HEADER_HINT);
            } else {
                draw_triangle_down(&mut self.canvas, x0 + 2.0, marker_y, size, HEADER_HINT);
            }
        }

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

    /// Paint every Find match on one row; the active match gets a stronger
    /// color so it stays distinct even when it is also selected.
    fn draw_find_highlights(&mut self, geo: &Geo, layout: &LineLayout, idx: usize, y: f32) {
        let matches: Vec<(usize, usize, bool)> = match self.find.as_ref() {
            Some(find) => {
                let lo = find.matches.partition_point(|m| m.line < idx);
                let hi = find.matches.partition_point(|m| m.line <= idx);
                find.matches[lo..hi]
                    .iter()
                    .enumerate()
                    .map(|(offset, m)| (m.start, m.end, lo + offset == find.active))
                    .collect()
            }
            None => return,
        };
        for (start, end, is_active) in matches {
            if end <= start {
                continue;
            }
            let top = (y + geo.line_step * 0.08).max(geo.code_top);
            let bottom = (y + geo.line_step * 0.92).min(geo.code_bottom);
            if bottom <= top {
                continue;
            }
            let (start_x, end_x) = layout.span(start, end);
            if end_x <= start_x {
                continue;
            }
            let color = if is_active {
                FIND_MATCH_ACTIVE
            } else {
                FIND_MATCH
            };
            self.canvas.fill_rect(
                (geo.text_x + start_x) as i32,
                top as i32,
                (end_x - start_x) as i32,
                (bottom - top) as i32,
                color,
            );
        }
    }

    fn draw_find_bar(&mut self, geo: &Geo) {
        let Some(bar) = geo.find_bar else {
            return;
        };
        let Some((query, replacement, focus, replace_visible, active, total, selected)) =
            self.find.as_ref().map(|find| {
                (
                    find.query.clone(),
                    find.replacement.clone(),
                    find.focus,
                    find.replace_visible,
                    find.active,
                    find.matches.len(),
                    find.replace_on_type && !find.query.is_empty(),
                )
            })
        else {
            return;
        };

        let width = (geo.width - geo.left) as i32;
        self.canvas.fill_rect(
            geo.left as i32,
            bar.top as i32,
            width,
            bar.height as i32,
            FIND_BAR_BG,
        );
        self.canvas.fill_rect(
            geo.left as i32,
            (bar.top + bar.height - 2.0) as i32,
            width,
            2,
            RULE,
        );

        let left = geo.left + geo.margin;
        let right = geo.width - geo.margin;
        let text_right = bar.replace.map_or(right, |layout| layout.text_right);
        let row_height = if replace_visible {
            bar.height * 0.5
        } else {
            bar.height
        };
        let row2_top = bar.top + row_height;
        let y1 = bar.top + (row_height - geo.small_step) * 0.5 + 2.0;
        let y2 = row2_top + (row_height - geo.small_step) * 0.5 + 2.0;

        let status = if query.is_empty() {
            if replace_visible {
                self.ui_locale.app_text("find.replace_hint")
            } else {
                self.ui_locale.app_text("find.hint")
            }
        } else if total == 0 {
            self.ui_locale.app_text("find.no_matches")
        } else {
            let current = (active + 1).to_string();
            let total = total.to_string();
            fill(
                &self.ui_locale.app_text("find.count"),
                &[("current", &current), ("total", &total)],
            )
        };
        let status_color = if !query.is_empty() && total == 0 {
            ERROR_TEXT
        } else {
            HEADER_HINT
        };
        let status_w = self.text.advance(&status, &geo.small);
        let query_right = (text_right - status_w - 16.0).max(left + 1.0);
        let clip = (
            left as i32,
            bar.top as i32,
            query_right as i32,
            (bar.top + row_height) as i32,
        );

        let query_caret = if query.is_empty() {
            self.text.draw_clipped(
                &mut self.canvas,
                &self.ui_locale.app_text("find.placeholder"),
                left + 4.0,
                y1,
                &geo.small,
                LINE_NO,
                clip,
            );
            left
        } else {
            let max_w = (query_right - left - 2.0).max(1.0);
            let (display, display_w) = trim_to_width(&mut self.text, &query, max_w, &geo.small);
            if selected {
                self.canvas.fill_rect(
                    left as i32,
                    (bar.top + row_height * 0.18) as i32,
                    display_w as i32,
                    (row_height * 0.64) as i32,
                    SELECTION,
                );
            }
            self.text
                .draw_clipped(&mut self.canvas, &display, left, y1, &geo.small, TEXT, clip)
        };
        if self.caret_visible && focus == FindField::Query {
            let top = bar.top + row_height * 0.2;
            let bottom = bar.top + row_height * 0.8;
            self.canvas.fill_rect(
                query_caret as i32 - 1,
                top as i32,
                3,
                (bottom - top) as i32,
                CARET,
            );
        }

        if replace_visible {
            let clip = (
                left as i32,
                row2_top as i32,
                text_right as i32,
                (row2_top + row_height) as i32,
            );
            let caret_x = if replacement.is_empty() {
                self.text.draw_clipped(
                    &mut self.canvas,
                    &self.ui_locale.app_text("find.replace_placeholder"),
                    left + 4.0,
                    y2,
                    &geo.small,
                    LINE_NO,
                    clip,
                );
                left
            } else {
                let max_w = (text_right - left - 2.0).max(1.0);
                let (display, _) = trim_to_width(&mut self.text, &replacement, max_w, &geo.small);
                self.text
                    .draw_clipped(&mut self.canvas, &display, left, y2, &geo.small, TEXT, clip)
            };
            if self.caret_visible && focus == FindField::Replace {
                let top = row2_top + row_height * 0.2;
                let bottom = row2_top + row_height * 0.8;
                self.canvas.fill_rect(
                    caret_x as i32 - 1,
                    top as i32,
                    3,
                    (bottom - top) as i32,
                    CARET,
                );
            }
        }

        let status_x = text_right - status_w;
        self.text.draw_clipped(
            &mut self.canvas,
            &status,
            status_x,
            y1,
            &geo.small,
            status_color,
            (
                status_x as i32,
                bar.top as i32,
                text_right as i32,
                (bar.top + row_height) as i32,
            ),
        );

        if let Some(layout) = bar.replace {
            let enabled = !query.is_empty() && total > 0;
            let replace_label = self.ui_locale.app_text("find.replace");
            let replace_all_label = self.ui_locale.app_text("find.replace_all");
            self.draw_find_button(
                layout.replace_button,
                &replace_label,
                enabled,
                &geo.small,
                geo.small_step,
            );
            self.draw_find_button(
                layout.replace_all_button,
                &replace_all_label,
                enabled,
                &geo.small,
                geo.small_step,
            );
        }
    }

    fn draw_find_button(
        &mut self,
        rect: (f32, f32, f32, f32),
        label: &str,
        enabled: bool,
        attrs: &TextAttributes,
        small_step: f32,
    ) {
        let (x0, y0, x1, y1) = rect;
        let w = (x1 - x0) as i32;
        let h = (y1 - y0) as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        let fill_color = if enabled { HEADER_BG } else { FIND_BAR_BG };
        self.canvas
            .fill_rect(x0 as i32, y0 as i32, w, h, fill_color);
        for (dx, dy, dw, dh) in [
            (0, 0, w, 1),
            (0, h - 1, w, 1),
            (0, 0, 1, h),
            (w - 1, 0, 1, h),
        ] {
            self.canvas
                .fill_rect(x0 as i32 + dx, y0 as i32 + dy, dw, dh, RULE);
        }
        let color = if enabled { HEADER_TEXT } else { LINE_NO };
        let text_w = self.text.advance(label, attrs);
        let text_x = x0 + ((x1 - x0) - text_w).max(0.0) * 0.5;
        let text_y = y0 + ((y1 - y0) - small_step).max(0.0) * 0.5 + 2.0;
        self.text.draw_clipped(
            &mut self.canvas,
            label,
            text_x,
            text_y,
            attrs,
            color,
            (x0 as i32, y0 as i32, x1 as i32, y1 as i32),
        );
    }

    /// Draw the docked Rename prompt (same slot as Find).
    fn draw_rename_bar(&mut self, geo: &Geo) {
        let Some(bar) = geo.find_bar else {
            return;
        };
        let Some((input, selected, error)) = self.rename.as_ref().map(|rename| {
            (
                rename.input.clone(),
                rename.replace_on_type && !rename.input.is_empty(),
                rename.error.clone(),
            )
        }) else {
            return;
        };

        let width = (geo.width - geo.left) as i32;
        self.canvas.fill_rect(
            geo.left as i32,
            bar.top as i32,
            width,
            bar.height as i32,
            FIND_BAR_BG,
        );
        self.canvas.fill_rect(
            geo.left as i32,
            (bar.top + bar.height - 2.0) as i32,
            width,
            2,
            RULE,
        );

        let left = geo.left + geo.margin;
        let right = geo.width - geo.margin;
        let y = bar.top + (bar.height - geo.small_step) * 0.5 + 2.0;

        let status = error
            .clone()
            .unwrap_or_else(|| self.ui_locale.app_text("editor.rename_hint"));
        let status_color = if error.is_some() {
            ERROR_TEXT
        } else {
            HEADER_HINT
        };
        let status_w = self.text.advance(&status, &geo.small);
        let query_right = (right - status_w - 16.0).max(left + 1.0);
        let clip = (
            left as i32,
            bar.top as i32,
            query_right as i32,
            (bar.top + bar.height) as i32,
        );

        let caret_x = if input.is_empty() {
            left
        } else {
            let max_w = (query_right - left - 2.0).max(1.0);
            let (display, display_w) = trim_to_width(&mut self.text, &input, max_w, &geo.small);
            if selected {
                self.canvas.fill_rect(
                    left as i32,
                    (bar.top + bar.height * 0.18) as i32,
                    display_w as i32,
                    (bar.height * 0.64) as i32,
                    SELECTION,
                );
            }
            self.text
                .draw_clipped(&mut self.canvas, &display, left, y, &geo.small, TEXT, clip)
        };

        if self.caret_visible {
            let top = bar.top + bar.height * 0.2;
            let bottom = bar.top + bar.height * 0.8;
            self.canvas.fill_rect(
                caret_x as i32 - 1,
                top as i32,
                3,
                (bottom - top) as i32,
                CARET,
            );
        }

        let status_x = right - status_w;
        self.text.draw_clipped(
            &mut self.canvas,
            &status,
            status_x,
            y,
            &geo.small,
            status_color,
            (
                status_x as i32,
                bar.top as i32,
                right as i32,
                (bar.top + bar.height) as i32,
            ),
        );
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
        self.auto_dedented = None;
        self.modified = true;
        self.dirty = true;
        self.reset_blink();
        self.follow_cursor = true;
        self.refresh_header_len();
        self.ensure_header_expanded_for(self.cursor.line);
        self.ensure_authored_copy(false);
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
        if self.is_read_only() {
            self.show_read_only_hint();
            return false;
        }
        self.dismiss_find();
        self.close_rename();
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
        if text.contains('\n') {
            // A new line starts a fresh auto-dedent opportunity.
            self.auto_dedented = None;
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

    /// Insert text produced by typing (a Character key or an IME commit), then
    /// let a completed block closer pull its line back one level.
    fn insert_typed(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.insert_text(text);
        self.auto_dedent_closer();
    }

    /// After typing, if the caret sits just past the first word of its line and
    /// that word is a block closer, remove one indentation level. The dedent
    /// shares the keystroke's undo snapshot (`insert_text` already pushed it).
    fn auto_dedent_closer(&mut self) {
        let line = self.cursor.line;
        let chars = self.chars(line);
        let start = indent_len(&chars);
        if start == 0 {
            return;
        }
        let word_len = chars[start..]
            .iter()
            .take_while(|c| crate::crayon_lang::is_word_continue(**c))
            .count();
        let end = start + word_len;
        if word_len == 0 || self.cursor.col != end {
            return;
        }
        if self.auto_dedented == Some((line, start)) {
            return;
        }
        let word: String = chars[start..end].iter().collect();
        let locale = self.script_locale();
        if !is_closer_word(&locale, &word) {
            return;
        }
        let removed = self.dedent_line_no_undo(line);
        if removed > 0 {
            self.auto_dedented = Some((line, start.saturating_sub(removed)));
            self.after_edit();
        }
    }

    /// Shift+Tab: remove one indentation level from the caret line, or from
    /// every line the selection touches. The whole operation is one undo step;
    /// an unindented line is a no-op that leaves undo and `modified` alone.
    fn outdent(&mut self) -> bool {
        let Some(last_line) = self.lines.len().checked_sub(1) else {
            return false;
        };
        let (first, last) = match self.selection() {
            Some((a, b)) => {
                let mut last = b.line.min(last_line);
                // VS Code: an end position at column 0 on a later line does
                // not actually include any of that line.
                if b.col == 0 && b.line > a.line {
                    last = last.saturating_sub(1);
                }
                (a.line.min(last_line), last)
            }
            None => {
                let line = self.cursor.line.min(last_line);
                (line, line)
            }
        };
        if first > last {
            return false;
        }
        let targets: Vec<usize> = (first..=last)
            .filter(|line| outdent_width(&self.lines[*line]) > 0)
            .collect();
        if targets.is_empty() {
            return false;
        }
        self.push_undo();
        for line in targets {
            self.dedent_line_no_undo(line);
        }
        self.after_edit();
        true
    }

    /// Remove one indentation level from `line`, shifting the cursor and the
    /// selection anchor when they sit on that line. Returns the number of
    /// characters removed.
    fn dedent_line_no_undo(&mut self, line: usize) -> usize {
        let width = outdent_width(&self.lines[line]);
        if width == 0 {
            return 0;
        }
        let mut chars = self.chars(line);
        chars.drain(..width.min(chars.len()));
        self.lines[line] = chars.into_iter().collect();
        if self.cursor.line == line {
            self.cursor.col = self.cursor.col.saturating_sub(width);
        }
        if let Some(anchor) = self.anchor.as_mut() {
            if anchor.line == line {
                anchor.col = anchor.col.saturating_sub(width);
            }
        }
        width
    }

    fn newline(&mut self) {
        self.auto_dedented = None;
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

    /// The text a click on the inline error panel copies: the raw, unwrapped
    /// message rather than the display-wrapped lines.
    fn inline_error_text(&self) -> Option<&str> {
        self.error_line?;
        self.error_message
            .as_deref()
            .filter(|message| !message.is_empty())
    }

    /// Copy the inline error message and flash the panel. The clipboard is
    /// best-effort, like `copy`; the click still needs its confirmation.
    fn copy_inline_error(&mut self) {
        let Some(message) = self.inline_error_text().map(str::to_owned) else {
            return;
        };
        if let Some(clipboard) = &mut self.clipboard {
            let _ = clipboard.set_text(message);
        }
        self.panel_copy_flash = Some(Instant::now());
        self.dirty = true;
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

    pub fn select_all(&mut self) {
        if let Some(find) = self.find.as_mut() {
            find.replace_on_type = false;
        }
        self.anchor = Some(Pos { line: 0, col: 0 });
        let last = self.lines.len().saturating_sub(1);
        self.ensure_header_expanded_for(0);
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
        if self.hosted {
            self.pending_host_save = true;
            return false;
        }
        let mut text = self.source();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        match std::fs::write(&path, text) {
            Ok(()) => {
                self.language = Language::from_path(Some(&path));
                self.path = Some(path.clone());
                self.refresh_header_len();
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
        if self.hosted {
            self.pending_host_save = true;
            return false;
        }
        if !self.ensure_authored_copy(true) {
            return false;
        }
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
        self.ensure_header_expanded_for(pos.line);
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
        let fold = self.header_fold();
        let total = self.lines.len();
        let row = fold.line_to_row(self.cursor.line, total).unwrap_or(0);
        let rows = fold.rows(total);
        let target_row = if delta < 0 {
            row.saturating_sub((-delta) as usize)
        } else {
            (row + delta as usize).min(rows.saturating_sub(1))
        };
        let line = if fold.summary(target_row) {
            // Moving up out of the body opens the header under the caret.
            self.set_header_collapsed(false, false);
            fold.hidden.saturating_sub(1)
        } else {
            fold.row_to_line(target_row, total)
                .unwrap_or_else(|| total.saturating_sub(1))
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

    // ── Find ────────────────────────────────────────────────────────────

    /// Open the Find bar, keeping the current query when already open.
    pub fn open_find(&mut self) {
        if self.find.is_some() {
            return;
        }
        self.close_rename();
        let origin = FindOrigin {
            cursor: self.cursor,
            anchor: self.anchor,
            scroll: self.scroll,
            scroll_target: self.scroll_target,
        };
        let selection = self.selection().filter(|(a, b)| a.line == b.line);
        let (query, search_from, replace_on_type) = if let Some((a, _)) = selection {
            (self.selected_text().unwrap_or_default(), a, true)
        } else {
            (String::new(), self.cursor, false)
        };
        self.find = Some(FindState {
            query: query.clone(),
            replacement: String::new(),
            focus: FindField::Query,
            replace_visible: false,
            matches: Vec::new(),
            active: 0,
            origin,
            search_from,
            replace_on_type,
        });
        self.preferred_col = None;
        self.follow_cursor = true;
        self.dirty = true;
        self.reset_blink();
        if !query.is_empty() {
            self.recompute_find(search_from);
        }
    }

    /// Open the two-row Find & Replace bar, keeping the current query.
    pub fn open_replace(&mut self) {
        if self.find.is_none() {
            self.open_find();
        }
        let Some(find) = self.find.as_mut() else {
            return;
        };
        find.replace_visible = true;
        find.focus = FindField::Query;
        self.preferred_col = None;
        self.follow_cursor = true;
        self.dirty = true;
        self.reset_blink();
    }

    /// Drop the Find session without restoring the origin.
    pub fn dismiss_find(&mut self) {
        if self.find.take().is_some() {
            self.dirty = true;
        }
    }

    /// Close Find. With matches, the active match stays selected; otherwise the
    /// caret, selection, and scroll return where they were.
    pub fn close_find(&mut self) -> bool {
        let Some(find) = self.find.take() else {
            return false;
        };
        if find.matches.is_empty() {
            self.cursor = self.clamp_pos(find.origin.cursor);
            self.anchor = find.origin.anchor.map(|pos| self.clamp_pos(pos));
            self.scroll = find.origin.scroll;
            self.scroll_target = find.origin.scroll_target;
            self.scroll_anim = None;
        }
        self.preferred_col = None;
        self.follow_cursor = true;
        self.dirty = true;
        self.reset_blink();
        true
    }

    fn find_prefer_pos(&self) -> Pos {
        self.find
            .as_ref()
            .and_then(|find| {
                find.matches.get(find.active).map(|m| Pos {
                    line: m.line,
                    col: m.start,
                })
            })
            .or_else(|| self.find.as_ref().map(|find| find.search_from))
            .unwrap_or(self.cursor)
    }

    #[cfg(test)]
    fn set_find_query(&mut self, query: String) {
        {
            let Some(find) = self.find.as_mut() else {
                return;
            };
            find.query = query;
        }
        let prefer = self.find_prefer_pos();
        self.recompute_find(prefer);
    }

    fn append_find_query(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| *c != '\n' && *c != '\r').collect();
        if text.is_empty() {
            return;
        }
        {
            let Some(find) = self.find.as_mut() else {
                return;
            };
            if find.replace_on_type {
                find.query.clear();
                find.replace_on_type = false;
            }
            find.query.push_str(&text);
        }
        let prefer = self.find_prefer_pos();
        self.recompute_find(prefer);
    }

    fn backspace_find_query(&mut self) {
        {
            let Some(find) = self.find.as_mut() else {
                return;
            };
            if find.replace_on_type {
                find.query.clear();
                find.replace_on_type = false;
            } else {
                find.query.pop();
            }
        }
        let prefer = self.find_prefer_pos();
        self.recompute_find(prefer);
    }

    fn find_replace_focused(&self) -> bool {
        self.find
            .as_ref()
            .is_some_and(|find| find.replace_visible && find.focus == FindField::Replace)
    }

    fn append_find_text(&mut self, text: &str) {
        if self.find_replace_focused() {
            self.append_replace_text(text);
        } else {
            self.append_find_query(text);
        }
    }

    fn append_replace_text(&mut self, text: &str) {
        let text: String = text
            .chars()
            .filter(|ch| *ch != '\n' && *ch != '\r')
            .collect();
        if text.is_empty() {
            return;
        }
        if let Some(find) = self.find.as_mut() {
            find.replacement.push_str(&text);
        }
        self.dirty = true;
        self.reset_blink();
    }

    fn backspace_find_text(&mut self) {
        if self.find_replace_focused() {
            if let Some(find) = self.find.as_mut() {
                find.replacement.pop();
            }
            self.dirty = true;
            self.reset_blink();
        } else {
            self.backspace_find_query();
        }
    }

    fn toggle_find_field(&mut self) {
        let Some(find) = self.find.as_mut() else {
            return;
        };
        if !find.replace_visible {
            return;
        }
        find.focus = match find.focus {
            FindField::Query => FindField::Replace,
            FindField::Replace => FindField::Query,
        };
        self.dirty = true;
        self.reset_blink();
    }

    /// Replace the active match with the replacement text, then advance.
    pub fn replace_current(&mut self) -> bool {
        let Some(find) = self.find.as_ref() else {
            return false;
        };
        if find.query.is_empty() {
            return false;
        }
        let Some(matched) = find.matches.get(find.active).copied() else {
            return false;
        };
        let replacement = find.replacement.clone();
        let line = matched.line.min(self.lines.len().saturating_sub(1));
        self.push_undo();
        self.lines[line] =
            replace_scalar_span(&self.lines[line], matched.start, matched.end, &replacement);
        let prefer = Pos {
            line,
            col: matched.start + replacement.chars().count(),
        };
        self.cursor = prefer;
        self.anchor = None;
        self.after_edit();
        self.recompute_find(prefer);
        true
    }

    /// Replace every match in one undo step.
    pub fn replace_all(&mut self) -> bool {
        let Some(find) = self.find.as_ref() else {
            return false;
        };
        if find.query.is_empty() || find.matches.is_empty() {
            return false;
        }
        let replacement = find.replacement.clone();
        let matches = find.matches.clone();
        let first = matches[0];
        self.push_undo();
        self.lines = apply_replacements(&self.lines, &matches, &replacement);
        let prefer = Pos {
            line: first.line,
            col: first.start,
        };
        self.cursor = prefer;
        self.anchor = None;
        self.after_edit();
        self.recompute_find(prefer);
        true
    }

    fn refresh_find_after_history(&mut self) {
        if self.find.is_none() {
            return;
        }
        let prefer = self.cursor;
        self.recompute_find(prefer);
        if let Some(find) = self.find.as_mut() {
            find.replace_on_type = false;
        }
    }

    fn recompute_find(&mut self, prefer: Pos) {
        let matches = match self.find.as_ref() {
            Some(find) => find_matches(&self.lines, &find.query),
            None => return,
        };
        let active = matches
            .iter()
            .position(|m| (m.line, m.start) >= (prefer.line, prefer.col))
            .unwrap_or(0);
        let Some(find) = self.find.as_mut() else {
            return;
        };
        find.matches = matches;
        find.active = active;
        let matched = find.matches.get(find.active).copied();
        if let Some(m) = matched {
            self.ensure_header_expanded_for(m.line);
            self.anchor = Some(Pos {
                line: m.line,
                col: m.start,
            });
            self.cursor = Pos {
                line: m.line,
                col: m.end,
            };
            self.preferred_col = None;
            self.follow_cursor = true;
        }
        self.dirty = true;
        self.reset_blink();
    }

    fn find_next(&mut self, delta: i32) {
        let Some(find) = self.find.as_mut() else {
            return;
        };
        if find.matches.is_empty() {
            return;
        }
        let len = find.matches.len() as i32;
        find.active = ((find.active as i32 + delta).rem_euclid(len)) as usize;
        find.replace_on_type = false;
        let m = find.matches[find.active];
        self.ensure_header_expanded_for(m.line);
        self.anchor = Some(Pos {
            line: m.line,
            col: m.start,
        });
        self.cursor = Pos {
            line: m.line,
            col: m.end,
        };
        self.preferred_col = None;
        self.follow_cursor = true;
        self.dirty = true;
        self.reset_blink();
    }

    // ── Rename ──────────────────────────────────────────────────────────

    /// Open the docked Rename prompt with the current file name selected.
    pub fn open_rename(&mut self) -> bool {
        let Some(file_name) = self.file_name() else {
            return false;
        };
        self.close_find();
        self.pending_rename = None;
        self.rename = Some(RenameState {
            input: file_name,
            replace_on_type: true,
            error: None,
            committing: false,
        });
        self.preferred_col = None;
        self.dirty = true;
        self.reset_blink();
        true
    }

    pub fn close_rename(&mut self) -> bool {
        let had_rename = self.rename.take().is_some();
        let had_pending = self.pending_rename.take().is_some();
        let had = had_rename || had_pending;
        if had {
            self.dirty = true;
            self.reset_blink();
        }
        had
    }

    pub fn take_pending_rename(&mut self) -> Option<String> {
        self.pending_rename.take()
    }

    pub fn rename_failed(&mut self, error: crate::file_ops::FileOpError) {
        let message = error.message(&self.ui_locale);
        if let Some(rename) = self.rename.as_mut() {
            rename.error = Some(message);
            rename.committing = false;
            self.dirty = true;
            self.reset_blink();
        }
    }

    /// Point the buffer at a renamed file without touching its contents,
    /// undo history, or modified flag.
    pub fn renamed_to(&mut self, path: String) {
        self.language = Language::from_path(Some(&path));
        self.path = Some(path);
        self.rename = None;
        self.pending_rename = None;
        self.copy_failed = false;
        self.refresh_header_len();
        self.dirty = true;
        self.reset_blink();
    }

    fn handle_rename_key(
        &mut self,
        event: &winit::event::KeyEvent,
        _shift: bool,
        primary: bool,
    ) -> bool {
        if primary {
            if let Key::Character(chars) = &event.logical_key {
                if chars.eq_ignore_ascii_case("a") {
                    if let Some(rename) = self.rename.as_mut() {
                        rename.replace_on_type = true;
                    }
                    self.dirty = true;
                    self.reset_blink();
                }
            }
            return true;
        }
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                if !event.repeat {
                    self.close_rename();
                }
                true
            }
            Key::Named(NamedKey::Enter) => {
                if !event.repeat {
                    self.try_commit_rename();
                }
                true
            }
            Key::Named(NamedKey::Backspace) => {
                self.backspace_rename_input();
                true
            }
            Key::Named(NamedKey::Space) => {
                self.append_rename_input(" ");
                true
            }
            Key::Character(_) => {
                if !self.modifiers.control_key() && !self.modifiers.super_key() {
                    if let Some(text) = &event.text {
                        self.append_rename_input(text);
                    }
                }
                true
            }
            _ => true,
        }
    }

    fn try_commit_rename(&mut self) {
        let Some((input, committing)) = self
            .rename
            .as_ref()
            .map(|rename| (rename.input.clone(), rename.committing))
        else {
            return;
        };
        if committing {
            return;
        }
        let Some(current) = self.file_name() else {
            return;
        };
        match crate::file_ops::normalize_new_name(&current, &input) {
            Ok(name) => {
                if let Some(rename) = self.rename.as_mut() {
                    rename.committing = true;
                    rename.error = None;
                }
                self.pending_rename = Some(name);
                self.dirty = true;
            }
            Err(error) => {
                let message = error.message(&self.ui_locale);
                if let Some(rename) = self.rename.as_mut() {
                    rename.error = Some(message);
                }
                self.dirty = true;
            }
        }
        self.reset_blink();
    }

    fn append_rename_input(&mut self, text: &str) {
        let text: String = text
            .chars()
            .filter(|ch| *ch != '\n' && *ch != '\r')
            .collect();
        if text.is_empty() {
            return;
        }
        if let Some(rename) = self.rename.as_mut() {
            if rename.committing {
                return;
            }
            if rename.replace_on_type {
                rename.input.clear();
                rename.replace_on_type = false;
            }
            rename.input.push_str(&text);
            rename.error = None;
        }
        self.dirty = true;
        self.reset_blink();
    }

    fn backspace_rename_input(&mut self) {
        if let Some(rename) = self.rename.as_mut() {
            if rename.committing {
                return;
            }
            if rename.replace_on_type {
                rename.input.clear();
                rename.replace_on_type = false;
            } else {
                rename.input.pop();
            }
            rename.error = None;
        }
        self.dirty = true;
        self.reset_blink();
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
                if self
                    .project
                    .as_ref()
                    .is_some_and(|project| project.prompt.is_some())
                {
                    self.append_project_prompt(text);
                } else if self.rename.is_some() {
                    self.append_rename_input(text);
                } else if self.find.is_some() {
                    self.append_find_text(text);
                } else if self.is_read_only() {
                    self.show_read_only_hint();
                } else {
                    self.insert_typed(text);
                }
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

        if self.rename.is_some() {
            return self.handle_rename_key(event, shift, primary);
        }
        if self
            .project
            .as_ref()
            .is_some_and(|project| project.prompt.is_some())
        {
            return self.handle_project_prompt_key(event, shift, primary);
        }
        if self
            .project
            .as_ref()
            .is_some_and(|project| project.surface == ProjectSurface::Details)
        {
            return self.handle_details_key(event, primary);
        }
        if self
            .project
            .as_ref()
            .is_some_and(|project| project.surface == ProjectSurface::Asset)
        {
            if matches!(event.logical_key, Key::Named(NamedKey::Escape)) {
                if let Some(project) = self.project.as_mut() {
                    project.surface = ProjectSurface::Files;
                }
                self.dirty = true;
                return true;
            }
            return true;
        }
        if self.is_read_only() && block_in_read_only(event, primary) {
            self.show_read_only_hint();
            return true;
        }
        if (self.modifiers.super_key() || self.modifiers.control_key()) && self.modifiers.alt_key()
        {
            if let Key::Character(chars) = &event.logical_key {
                if chars.to_lowercase().as_str() == "f" {
                    self.open_replace();
                    return true;
                }
            }
        }
        if self.find.is_some() {
            return self.handle_find_key(event, shift, primary);
        }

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
                    "f" => {
                        self.open_find();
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
                        if self.hosted {
                            if shift {
                                self.pending_host_save_as = true;
                            } else {
                                self.pending_host_save = true;
                            }
                        } else {
                            self.save();
                        }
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
                if shift {
                    self.outdent();
                } else {
                    self.insert_text(TAB);
                }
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
            Key::Character(chars) => {
                if !primary {
                    if let Some(text) = &event.text {
                        self.insert_typed(text);
                        return true;
                    }
                    if chars.as_str() == " " {
                        self.insert_text(" ");
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn handle_find_key(
        &mut self,
        event: &winit::event::KeyEvent,
        shift: bool,
        primary: bool,
    ) -> bool {
        if primary {
            if let Key::Character(chars) = &event.logical_key {
                match chars.to_lowercase().as_str() {
                    "a" => self.select_all(),
                    "f" => {
                        // Cmd/Ctrl+F again selects the query for replacement.
                        if let Some(find) = self.find.as_mut() {
                            find.replace_on_type = !find.query.is_empty();
                            find.focus = FindField::Query;
                        }
                        self.dirty = true;
                        self.reset_blink();
                    }
                    "z" => {
                        if shift {
                            self.redo();
                        } else {
                            self.undo();
                        }
                        self.refresh_find_after_history();
                    }
                    "y" => {
                        self.redo();
                        self.refresh_find_after_history();
                    }
                    _ => {}
                }
            }
            return true;
        }

        match &event.logical_key {
            Key::Named(NamedKey::Tab) => {
                if self.find.as_ref().is_some_and(|find| find.replace_visible) {
                    self.toggle_find_field();
                }
                true
            }
            Key::Named(NamedKey::Escape) => {
                if !event.repeat {
                    self.close_find();
                }
                true
            }
            Key::Named(NamedKey::Enter) => {
                if !event.repeat {
                    if self.find_replace_focused() {
                        self.replace_current();
                    } else {
                        self.find_next(if shift { -1 } else { 1 });
                    }
                }
                true
            }
            Key::Named(NamedKey::Backspace) => {
                self.backspace_find_text();
                true
            }
            Key::Named(NamedKey::Space) => {
                self.append_find_text(" ");
                true
            }
            Key::Character(_) => {
                if !self.modifiers.control_key() && !self.modifiers.super_key() {
                    if let Some(text) = &event.text {
                        self.append_find_text(text);
                    }
                }
                true
            }
            _ => true,
        }
    }

    pub fn update_pointer(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        self.refresh_cursor_icon();
    }

    pub fn cursor_icon(&self) -> winit::window::CursorIcon {
        self.pointer_icon
    }

    pub fn refresh_pointer(&mut self) {
        self.refresh_cursor_icon();
    }

    fn refresh_cursor_icon(&mut self) {
        use winit::window::CursorIcon;
        let (x, y) = self.pointer;
        let geo = self.geometry();
        let inside = |rect: (f32, f32, f32, f32)| point_in(x, y, rect);
        let icon = if x < 0.0 || y < 0.0 {
            CursorIcon::Text
        } else if let Some(menu) = &self.context_menu {
            if menu.hover.is_some() {
                CursorIcon::Pointer
            } else {
                CursorIcon::Default
            }
        } else if self.panel_resize.is_some()
            || (geo.left > 0.0 && (x - geo.left).abs() <= config::PROJECT_DIVIDER_HIT_PAD)
        {
            CursorIcon::ColResize
        } else if geo.left > 0.0 && x <= geo.left && y >= geo.header {
            match self.panel_layout(&geo) {
                Some(layout) => {
                    if layout.tabs.iter().any(|(rect, _)| inside(*rect))
                        || layout.rows.iter().any(|row| inside(row.rect))
                        || layout.scrollbar.is_some_and(inside)
                    {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    }
                }
                None => CursorIcon::Default,
            }
        } else if self
            .project
            .as_ref()
            .is_some_and(|project| project.surface == ProjectSurface::Details)
            && x > geo.left
        {
            let picker_open = self
                .project
                .as_ref()
                .is_some_and(|project| project.form.picker.is_some());
            if picker_open {
                CursorIcon::Pointer
            } else {
                let row = ((y - geo.code_top
                    + self.project.as_ref().map_or(0.0, |p| p.form.scroll))
                    / config::PROJECT_DETAILS_ROW_HEIGHT)
                    .floor();
                let field = (row >= 0.0)
                    .then(|| {
                        crate::crapp::session::DetailsForm::FIELDS
                            .get(row as usize)
                            .copied()
                    })
                    .flatten();
                match field {
                    Some(crate::crapp::session::DetailsField::Entry)
                    | Some(crate::crapp::session::DetailsField::Icon) => CursorIcon::Pointer,
                    Some(_) => CursorIcon::Text,
                    None => CursorIcon::Default,
                }
            }
        } else if self
            .project
            .as_ref()
            .is_some_and(|project| project.surface == ProjectSurface::Asset)
        {
            CursorIcon::Default
        } else if y >= geo.code_top && y <= geo.code_bottom && x >= geo.text_x {
            CursorIcon::Text
        } else {
            CursorIcon::Default
        };
        self.pointer_icon = icon;
    }

    pub fn mouse_moved(&mut self, x: f32, y: f32) -> bool {
        if self.context_menu.is_some() {
            let hover = self
                .context_menu
                .as_ref()
                .and_then(|menu| menu.rects.iter().position(|rect| point_in(x, y, *rect)));
            let changed = self
                .context_menu
                .as_ref()
                .is_some_and(|menu| menu.hover != hover);
            if let Some(menu) = self.context_menu.as_mut() {
                menu.hover = hover;
            }
            if changed {
                self.dirty = true;
            }
            self.refresh_cursor_icon();
            return changed;
        }
        if self.panel_resize.is_some() {
            let (min, max) = self.panel_width_bounds();
            if let Some(project) = self.project.as_mut() {
                project.panel_width = x.clamp(min, max);
            }
            self.dirty = true;
            return true;
        }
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
        let mut geo = self.geometry();
        if geo.fold.active && y >= geo.code_top && y <= geo.code_bottom {
            let content_y = (y - geo.code_top + self.scroll).max(0.0);
            if geo.line_at_offset(content_y, geo.rows) == 0 {
                // Dragging into the summary row opens the header and continues
                // the selection there.
                self.set_header_collapsed(false, false);
                geo = self.geometry();
            }
        }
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
        if let Some(menu) = self.context_menu.take() {
            let command = menu
                .rects
                .iter()
                .position(|rect| point_in(x, y, *rect))
                .map(|index| menu.commands[index]);
            if let Some(command) = command {
                self.run_panel_action(command);
            }
            self.dirty = true;
            return true;
        }
        let geo = self.geometry();
        if self.project.is_some()
            && geo.left > 0.0
            && y >= geo.header
            && (x - geo.left).abs() <= config::PROJECT_DIVIDER_HIT_PAD
        {
            self.panel_resize = Some(());
            self.mouse_selecting = false;
            self.dirty = true;
            return true;
        }
        if self.project.is_some() && x <= geo.left && y >= geo.header {
            return self.project_mouse_press(x, y);
        }
        if self
            .project
            .as_ref()
            .is_some_and(|project| project.surface == ProjectSurface::Details)
            && x > geo.left
        {
            return self.details_mouse_press(x, y);
        }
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
        if let Some(bar) = geo.find_bar {
            if y >= bar.top && y < bar.top + bar.height {
                if let Some(layout) = geo.replace_bar {
                    if point_in_rect(layout.replace_button, x, y) {
                        self.replace_current();
                        return true;
                    }
                    if point_in_rect(layout.replace_all_button, x, y) {
                        self.replace_all();
                        return true;
                    }
                    let middle = bar.top + bar.height * 0.5;
                    if let Some(find) = self.find.as_mut() {
                        find.focus = if y < middle {
                            FindField::Query
                        } else {
                            FindField::Replace
                        };
                    }
                    self.dirty = true;
                    self.reset_blink();
                } else if let Some(find) = self.find.as_mut() {
                    find.focus = FindField::Query;
                }
                // The bar is not text; consume the click and keep Find open.
                return true;
            }
        }
        if let Some((x0, y0, x1, y1)) = geo.header_toggle {
            if x >= x0 - 2.0 && x <= x1 + 2.0 && y >= y0 && y <= y1 {
                self.toggle_header_fold();
                return true;
            }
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
        if geo.fold.active {
            let top = geo.code_top + geo.line_top(0) - self.scroll;
            let bottom = top + geo.line_step;
            let vis_top = top.max(geo.code_top);
            let vis_bottom = bottom.min(geo.code_bottom);
            if vis_bottom > vis_top && y >= vis_top && y < vis_bottom {
                self.toggle_header_fold();
                return true;
            }
        }
        if let Some((vis_top, vis_bottom)) = self.inline_error_band(&geo) {
            if y >= vis_top && y < vis_bottom {
                let text_left = geo.text_x - 4.0;
                if x >= text_left && x <= geo.text_right {
                    // A click on the panel copies the whole error.
                    self.copy_inline_error();
                }
                // The panel is not text; never place the caret in it.
                return true;
            }
        }
        if self.find.is_some() && y >= geo.code_top && y <= geo.code_bottom {
            self.find = None;
            self.dirty = true;
        }
        if self.rename.is_some() && y >= geo.code_top && y <= geo.code_bottom {
            self.close_rename();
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
        if self.panel_resize.take().is_some() {
            changed = true;
        }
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
        let resized = self.panel_resize.take().is_some();
        let selecting = self.mouse_selecting;
        self.mouse_selecting = false;
        self.click_count = 0;
        self.last_click = None;
        self.last_click_pos = None;
        if dragged || panel_dragged || resized || selecting {
            self.dirty = true;
        }
    }

    #[cfg(test)]
    pub fn wheel_lines(&mut self, lines: f32) -> bool {
        self.wheel_lines_at(lines, -1.0, -1.0)
    }

    /// Wheel scrolling for line-based devices. The project tree scrolls when
    /// the pointer is over it; otherwise the bottom panel or code scrolls.
    pub fn wheel_lines_at(&mut self, lines: f32, pointer_x: f32, pointer_y: f32) -> bool {
        if lines == 0.0 {
            return false;
        }
        let geo = self.geometry();
        if pointer_x <= geo.left && self.project.is_some() {
            let dy =
                lines * config::EDITOR_WHEEL_LINES_PER_NOTCH * config::PROJECT_PANEL_ROW_HEIGHT;
            self.scroll_project_by(&geo, dy);
            return true;
        }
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
        self.wheel_pixels_at(dy, -1.0, -1.0)
    }

    /// Pixel-precise wheel scrolling (trackpad momentum). The project tree or
    /// bottom error panel scrolls when the pointer is over it.
    pub fn wheel_pixels_at(&mut self, dy: f32, pointer_x: f32, pointer_y: f32) -> bool {
        if dy == 0.0 {
            return false;
        }
        let geo = self.geometry();
        if pointer_x <= geo.left && self.project.is_some() {
            self.scroll_project_by(&geo, dy);
            return true;
        }
        if self
            .project
            .as_ref()
            .is_some_and(|project| project.surface == ProjectSurface::Details)
        {
            self.scroll_details_by(&geo, dy);
            return true;
        }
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

    fn scroll_details_by(&mut self, geo: &Geo, dy: f32) -> bool {
        let rows = crate::crapp::session::DetailsForm::FIELDS.len() as f32;
        let view = (geo.code_bottom - geo.code_top).max(1.0);
        let max = (rows * 40.0 - view).max(0.0);
        let Some(project) = self.project.as_mut() else {
            return false;
        };
        let next = (project.form.scroll - dy).clamp(0.0, max);
        if (next - project.form.scroll).abs() <= 0.01 {
            return false;
        }
        project.form.scroll = next;
        self.dirty = true;
        true
    }

    fn scroll_project_by(&mut self, geo: &Geo, dy: f32) -> bool {
        let row_h = config::PROJECT_PANEL_ROW_HEIGHT;
        let rows = self
            .project
            .as_ref()
            .map(|project| project.visible_rows().len())
            .unwrap_or(0) as f32;
        let view = (self.canvas.height as f32 - (geo.header + 88.0) - config::EDITOR_BOTTOM_INSET)
            .max(1.0);
        let max = (rows * row_h - view).max(0.0);
        let Some(project) = self.project.as_mut() else {
            return false;
        };
        let next = (project.tree_scroll - dy).clamp(0.0, max);
        if (next - project.tree_scroll).abs() <= 0.01 {
            return false;
        }
        project.tree_scroll = next;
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

    fn pos_at(&mut self, geo: &Geo, x: f32, y: f32) -> Pos {
        let content_y = (y - geo.code_top + self.scroll).max(0.0);
        let row = geo.line_at_offset(content_y, geo.rows);
        let line = geo
            .fold
            .row_to_line(row, self.lines.len())
            .unwrap_or_else(|| geo.fold.hidden.min(self.lines.len().saturating_sub(1)));
        let chars = self.line_len(line);
        let text = self.lines[line].clone();
        let layout = self.text.layout(&text, &geo.attrs);
        let col = layout.col_at(x - geo.text_x).min(chars);
        Pos { line, col }
    }
}

/// A right-pointing solid triangle `2 * size - 1` pixels tall.
fn draw_triangle_right(canvas: &mut CrayonCanvas, x: f32, y: f32, size: f32, color: [u8; 3]) {
    let size = size.round().max(1.0) as i32;
    let height = 2 * size - 1;
    for i in 0..size {
        canvas.fill_rect(
            x.round() as i32 + i,
            y.round() as i32 + i,
            1,
            height - 2 * i,
            color,
        );
    }
}

/// A down-pointing solid triangle `2 * size - 1` pixels wide.
fn draw_triangle_down(canvas: &mut CrayonCanvas, x: f32, y: f32, size: f32, color: [u8; 3]) {
    let size = size.round().max(1.0) as i32;
    let width = 2 * size - 1;
    for i in 0..size {
        canvas.fill_rect(
            x.round() as i32 + i,
            y.round() as i32 + i,
            width - 2 * i,
            1,
            color,
        );
    }
}

/// Case-insensitive for ASCII, exact for every other scalar.
fn find_char_eq(a: char, b: char) -> bool {
    a == b || a.eq_ignore_ascii_case(&b)
}

fn point_in_rect(rect: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= rect.0 && x <= rect.2 && y >= rect.1 && y <= rect.3
}

/// All non-overlapping substring matches, in scalar columns.
fn find_matches(lines: &[String], query: &str) -> Vec<FindMatch> {
    let needle: Vec<char> = query.chars().collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (line_index, line) in lines.iter().enumerate() {
        let hay: Vec<char> = line.chars().collect();
        if hay.len() < needle.len() {
            continue;
        }
        let mut at = 0;
        while at + needle.len() <= hay.len() {
            if hay[at..at + needle.len()]
                .iter()
                .zip(&needle)
                .all(|(a, b)| find_char_eq(*a, *b))
            {
                out.push(FindMatch {
                    line: line_index,
                    start: at,
                    end: at + needle.len(),
                });
                at += needle.len();
            } else {
                at += 1;
            }
        }
    }
    out
}

/// Replace a scalar-column span in one line.
fn replace_scalar_span(line: &str, start: usize, end: usize, replacement: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let start = start.min(chars.len());
    let end = end.min(chars.len()).max(start);
    let prefix: String = chars[..start].iter().collect();
    let suffix: String = chars[end..].iter().collect();
    format!("{prefix}{replacement}{suffix}")
}

/// Apply all matches (sorted by line/start) to the buffer in one pass.
fn apply_replacements(lines: &[String], matches: &[FindMatch], replacement: &str) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut index = 0;
    for (line_number, line) in lines.iter().enumerate() {
        while index < matches.len() && matches[index].line < line_number {
            index += 1;
        }
        let mut line_matches = Vec::new();
        while index < matches.len() && matches[index].line == line_number {
            line_matches.push(matches[index]);
            index += 1;
        }
        if line_matches.is_empty() {
            out.push(line.clone());
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut joined = String::with_capacity(line.len());
        let mut cursor = 0;
        for matched in line_matches {
            let start = matched.start.min(chars.len());
            let end = matched.end.min(chars.len()).max(start);
            if start < cursor {
                continue;
            }
            joined.extend(chars[cursor..start].iter());
            joined.push_str(replacement);
            cursor = end;
        }
        joined.extend(chars[cursor..].iter());
        if replacement.contains('\n') {
            out.extend(joined.split('\n').map(str::to_string));
        } else {
            out.push(joined);
        }
    }
    out
}

/// The longest suffix of `source` that fits `max_w`, plus its width.
fn trim_to_width(
    text: &mut TextEngine,
    source: &str,
    max_w: f32,
    attrs: &TextAttributes,
) -> (String, f32) {
    let chars: Vec<char> = source.chars().collect();
    let mut start = chars.len();
    let mut width = 0.0;
    let mut buf = [0u8; 4];
    while start > 0 {
        let ch = chars[start - 1];
        let w = text.advance(ch.encode_utf8(&mut buf), attrs);
        if width + w > max_w {
            break;
        }
        width += w;
        start -= 1;
    }
    (chars[start..].iter().collect(), width)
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

    #[test]
    fn detail_text_editing_uses_the_caret() {
        let mut value = "ab".to_string();
        let mut cursor = 1;
        detail_insert_text(&mut value, &mut cursor, "X");
        assert_eq!(value, "aXb");
        assert_eq!(cursor, 2);
        detail_backspace(&mut value, &mut cursor);
        assert_eq!(value, "ab");
        assert_eq!(cursor, 1);
        detail_delete(&mut value, &mut cursor);
        assert_eq!(value, "a");
        detail_insert_text(&mut value, &mut cursor, " ");
        assert_eq!(value, "a ");
    }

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

    /// Type text one character at a time, the way key events arrive.
    fn type_chars(ed: &mut Editor, text: &str) {
        for ch in text.chars() {
            ed.insert_typed(&ch.to_string());
        }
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
    fn outdent_without_a_selection_removes_one_level() {
        let mut ed = editor();
        ed.lines = vec!["        end".into()];
        ed.cursor = Pos { line: 0, col: 11 };
        assert!(ed.outdent());
        assert_eq!(ed.lines, vec!["    end".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 7 });
        assert!(ed.modified);
        assert_eq!(ed.undo.len(), 1);
    }

    #[test]
    fn outdent_clamps_a_partial_indent() {
        let mut ed = editor();
        ed.lines = vec!["  foo".into()];
        ed.cursor = Pos { line: 0, col: 5 };
        assert!(ed.outdent());
        assert_eq!(ed.lines, vec!["foo".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 3 });
    }

    #[test]
    fn outdent_removes_a_literal_tab() {
        let mut ed = editor();
        ed.lines = vec!["\tfoo".into()];
        ed.cursor = Pos { line: 0, col: 4 };
        assert!(ed.outdent());
        assert_eq!(ed.lines, vec!["foo".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 3 });
    }

    #[test]
    fn outdent_moves_a_caret_inside_the_indent_to_column_zero() {
        let mut ed = editor();
        ed.lines = vec!["    foo".into()];
        ed.cursor = Pos { line: 0, col: 2 };
        assert!(ed.outdent());
        assert_eq!(ed.lines, vec!["foo".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 0 });
    }

    #[test]
    fn outdent_selection_removes_one_level_from_each_touched_line() {
        let mut ed = editor();
        ed.lines = vec!["    one".into(), "        two".into(), "    three".into()];
        ed.anchor = Some(Pos { line: 0, col: 6 });
        ed.cursor = Pos { line: 2, col: 9 };
        assert!(ed.outdent());
        assert_eq!(
            ed.lines,
            vec![
                "one".to_string(),
                "    two".to_string(),
                "three".to_string()
            ]
        );
        assert_eq!(
            ed.selection(),
            Some((Pos { line: 0, col: 2 }, Pos { line: 2, col: 5 }))
        );
    }

    #[test]
    fn outdent_selection_preserves_a_reversed_selection() {
        let mut ed = editor();
        ed.lines = vec!["    one".into(), "        two".into(), "    three".into()];
        ed.anchor = Some(Pos { line: 2, col: 9 });
        ed.cursor = Pos { line: 0, col: 6 };
        assert!(ed.outdent());
        assert_eq!(
            ed.selection(),
            Some((Pos { line: 0, col: 2 }, Pos { line: 2, col: 5 }))
        );
    }

    #[test]
    fn outdent_selection_excludes_an_end_at_column_zero() {
        let mut ed = editor();
        ed.lines = vec!["    one".into(), "    two".into(), "    three".into()];
        ed.anchor = Some(Pos { line: 0, col: 2 });
        ed.cursor = Pos { line: 2, col: 0 };
        assert!(ed.outdent());
        assert_eq!(
            ed.lines,
            vec![
                "one".to_string(),
                "two".to_string(),
                "    three".to_string()
            ]
        );
        assert_eq!(
            ed.selection(),
            Some((Pos { line: 0, col: 0 }, Pos { line: 2, col: 0 }))
        );
    }

    #[test]
    fn outdent_is_a_no_op_without_indentation() {
        let mut ed = editor();
        ed.lines = vec!["one".into(), "two".into()];
        ed.anchor = Some(Pos { line: 0, col: 0 });
        ed.cursor = Pos { line: 1, col: 3 };
        assert!(!ed.outdent());
        assert_eq!(ed.lines, vec!["one".to_string(), "two".to_string()]);
        assert!(ed.undo.is_empty());
        assert!(!ed.modified);

        ed.anchor = None;
        ed.cursor = Pos { line: 0, col: 1 };
        assert!(!ed.outdent());
        assert!(ed.undo.is_empty());
    }

    #[test]
    fn outdent_is_one_undo_step() {
        let mut ed = editor();
        ed.lines = vec!["    one".into(), "        two".into()];
        ed.anchor = Some(Pos { line: 0, col: 6 });
        ed.cursor = Pos { line: 1, col: 9 };
        assert!(ed.outdent());
        assert_eq!(ed.undo.len(), 1);
        ed.undo();
        assert_eq!(
            ed.lines,
            vec!["    one".to_string(), "        two".to_string()]
        );
        assert_eq!(
            ed.selection(),
            Some((Pos { line: 0, col: 6 }, Pos { line: 1, col: 9 }))
        );
    }

    #[test]
    fn outdent_skips_unindented_lines_in_a_selection() {
        let mut ed = editor();
        ed.lines = vec!["one".into(), "    two".into()];
        ed.anchor = Some(Pos { line: 0, col: 0 });
        ed.cursor = Pos { line: 1, col: 7 };
        assert!(ed.outdent());
        assert_eq!(ed.lines, vec!["one".to_string(), "two".to_string()]);
        assert_eq!(ed.undo.len(), 1);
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
    fn french_words_are_highlighted_from_the_script_locale() {
        let registry = LocaleRegistry::embedded();
        let french = registry.resolve("fr").expect("french");
        assert_eq!(tokenize("si", &french).last().unwrap().2, Tok::Keyword);
        assert_eq!(tokenize("cercle", &french).last().unwrap().2, Tok::Command);
        assert_eq!(tokenize("pen", &french).last().unwrap().2, Tok::Plain);
    }

    #[test]
    fn accented_words_are_highlighted_from_the_script_locale() {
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
            tokenize("gefülltesrechteck", &german).last().unwrap().2,
            Tok::Command
        );
    }

    #[test]
    fn russian_words_are_highlighted_from_the_script_locale() {
        let registry = LocaleRegistry::embedded();
        let russian = registry.resolve("ru").expect("russian");
        assert_eq!(tokenize("если", &russian).last().unwrap().2, Tok::Keyword);
        assert_eq!(tokenize("круг", &russian).last().unwrap().2, Tok::Command);
        assert_eq!(tokenize("pen", &russian).last().unwrap().2, Tok::Plain);
        let spans = tokenize("если x", &russian);
        assert_eq!(spans[0], (0, 4, Tok::Keyword), "{spans:?}");
    }

    #[test]
    fn typing_end_dedents_the_line() {
        let mut ed = editor();
        ed.lines = vec!["        ".into()];
        ed.cursor = Pos { line: 0, col: 8 };
        type_chars(&mut ed, "end");
        assert_eq!(ed.lines, vec!["    end".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 7 });
        // The dedent rides the final letter's undo snapshot.
        ed.undo();
        assert_eq!(ed.lines, vec!["        en".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 10 });
    }

    #[test]
    fn typing_until_else_and_elseif_dedent_once() {
        for word in ["end", "until", "else", "elseif"] {
            let mut ed = editor();
            ed.lines = vec!["        ".into()];
            ed.cursor = Pos { line: 0, col: 8 };
            type_chars(&mut ed, word);
            assert_eq!(ed.lines, vec![format!("    {word}")], "{word}");
            assert_eq!(ed.cursor.col, 4 + word.chars().count(), "{word}");
        }
    }

    #[test]
    fn lua_uses_english_closers() {
        let registry = Arc::new(LocaleRegistry::load(None));
        let english = registry.english();
        let mut ed = Editor::new(
            Some("test.lua".into()),
            "        ",
            Output::windowed(),
            registry,
            english,
        );
        ed.cursor = Pos { line: 0, col: 8 };
        type_chars(&mut ed, "end");
        assert_eq!(ed.lines, vec!["    end".to_string()]);

        ed.lines = vec!["        ".into()];
        ed.cursor = Pos { line: 0, col: 8 };
        ed.auto_dedented = None;
        type_chars(&mut ed, "конец");
        assert_eq!(ed.lines, vec!["        конец".to_string()]);
    }

    #[test]
    fn a_closer_that_is_not_the_first_word_does_not_dedent() {
        let mut ed = editor();
        ed.lines = vec!["    x ".into()];
        ed.cursor = Pos { line: 0, col: 6 };
        type_chars(&mut ed, "end");
        assert_eq!(ed.lines, vec!["    x end".to_string()]);
    }

    #[test]
    fn typing_a_closer_without_indentation_is_a_no_op() {
        let mut ed = editor();
        ed.lines = vec![String::new()];
        ed.cursor = Pos { line: 0, col: 0 };
        type_chars(&mut ed, "end");
        assert_eq!(ed.lines, vec!["end".to_string()]);
        assert_eq!(ed.cursor, Pos { line: 0, col: 3 });
    }

    #[test]
    fn pasted_text_does_not_auto_dedent() {
        let mut ed = editor();
        ed.lines = vec!["        ".into()];
        ed.cursor = Pos { line: 0, col: 8 };
        // Paste and the Insert menu go through insert_text, not typing.
        ed.insert_text("end");
        assert_eq!(ed.lines, vec!["        end".to_string()]);
    }

    #[test]
    fn lua_editor_uses_english_vocabulary() {
        let registry = Arc::new(LocaleRegistry::load(None));
        let editor = Editor::new(
            Some("test.lua".into()),
            "-- ordinary comment\nкарандаш red",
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
    fn emoji_columns_follow_cluster_width() {
        let mut ed = editor();
        ed.lines = vec!["a😀b".into()];
        let geo = ed.geometry();
        let layout = ed.text.layout("a😀b", &geo.attrs);
        assert_eq!(layout.len(), 3);
        assert!(layout.x_at(2) > layout.x_at(1));
        assert!(layout.x_at(1) > layout.x_at(0));

        let y = geo.code_top + 0.5 * geo.line_step;
        let x = geo.text_x + layout.x_at(2) - 1.0;
        assert_eq!(ed.pos_at(&geo, x, y).col, 2);
    }

    #[test]
    fn cjk_columns_follow_glyph_width() {
        let mut ed = editor();
        ed.lines = vec!["a中b".into()];
        let geo = ed.geometry();
        let layout = ed.text.layout("a中b", &geo.attrs);
        assert_eq!(layout.len(), 3);
        let latin = layout.x_at(1) - layout.x_at(0);
        let cjk = layout.x_at(2) - layout.x_at(1);
        assert!(cjk > latin * 1.4, "latin {latin}, cjk {cjk}");

        let y = geo.code_top + 0.5 * geo.line_step;
        let x = geo.text_x + layout.x_at(2) - 1.0;
        assert_eq!(ed.pos_at(&geo, x, y).col, 2);
    }

    #[test]
    fn cjk_ignorable_keeps_columns_aligned() {
        let mut ed = editor();
        ed.lines = vec!["中\u{E0100}文".into()];
        let geo = ed.geometry();
        let layout = ed.text.layout("中\u{E0100}文", &geo.attrs);
        assert_eq!(ed.line_len(0), 3);
        assert_eq!(layout.len(), 3);
        assert!((layout.x_at(1) - layout.x_at(2)).abs() < 0.01);
        assert!(layout.x_at(3) > layout.x_at(2));
    }

    #[test]
    fn cjk_find_matches_and_highlight_span() {
        let mut ed = editor();
        ed.lines = vec!["中文 中文".into()];
        let matches = find_matches(&ed.lines, "中文");
        assert_eq!(matches.len(), 2);
        let geo = ed.geometry();
        let layout = ed.text.layout("中文 中文", &geo.attrs);
        let (a, b) = layout.span(matches[0].start, matches[0].end);
        let (c, d) = layout.span(matches[1].start, matches[1].end);
        assert!(b > a && d > c && c > a, "{a}..{b}, {c}..{d}");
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
    fn clicking_the_error_panel_copies_the_error() {
        let mut ed = long_editor(20);
        // Keep the test off the system pasteboard.
        ed.clipboard = None;
        let message = "word ".repeat(60);
        ed.set_error(Some(3), message.clone());
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let band_mid = geo.code_top + panel.top - ed.scroll + panel.height * 0.5;
        let before_cursor = ed.cursor;
        let before_anchor = ed.anchor;
        assert!(ed.mouse_pressed(geo.text_x + 10.0, band_mid));
        assert!(ed.panel_copy_flash.is_some());
        assert_eq!(ed.inline_error_text(), Some(message.as_str()));
        assert_eq!(ed.cursor, before_cursor);
        assert_eq!(ed.anchor, before_anchor);
        assert!(!ed.mouse_selecting);
        let line_y = geo.code_top + geo.line_top(2) - ed.scroll + 5.0;
        assert!(ed.mouse_pressed(geo.text_x + 10.0, line_y));
        assert_eq!(ed.cursor.line, 2);
    }

    #[test]
    fn clicking_outside_the_error_panel_does_not_copy() {
        let mut ed = long_editor(20);
        ed.set_error(Some(3), "word ".repeat(60));
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        let band_mid = geo.code_top + panel.top - ed.scroll + panel.height * 0.5;
        // The gutter beside the panel is consumed but does not copy.
        assert!(ed.mouse_pressed(geo.text_x - 12.0, band_mid));
        assert!(ed.panel_copy_flash.is_none());
        // A source row still places the caret.
        let line_y = geo.code_top + geo.line_top(0) - ed.scroll + 5.0;
        assert!(ed.mouse_pressed(geo.text_x + 5.0, line_y));
        assert_eq!(ed.cursor.line, 0);
    }

    #[test]
    fn inline_error_copy_uses_the_raw_message() {
        let mut ed = editor();
        ed.resize(400, 600);
        let message = "first line\nsecond line that wraps ".repeat(4);
        ed.set_error(Some(1), message.clone());
        let geo = ed.geometry();
        let panel = geo.panel.as_ref().expect("error panel");
        assert!(panel.lines.len() > 2);
        assert_eq!(ed.inline_error_text(), Some(message.as_str()));
        assert_ne!(panel.lines.join("\n"), message);
    }

    #[test]
    fn inline_copy_flash_expires_and_schedules_a_wakeup() {
        let mut ed = editor();
        ed.resize(1000, 700);
        ed.set_error(Some(1), "boom".into());
        let now = Instant::now();
        ed.panel_copy_flash = Some(now);
        ed.next_blink = None;
        ed.scroll_anim = None;
        let deadline = ed.next_deadline().expect("copy deadline");
        assert!(deadline <= now + Duration::from_millis(config::EDITOR_ERROR_PANEL_COPY_FLASH_MS));
        ed.panel_copy_flash =
            Some(now - Duration::from_millis(config::EDITOR_ERROR_PANEL_COPY_FLASH_MS + 1));
        assert!(ed.tick());
        assert!(ed.panel_copy_flash.is_none());
    }

    #[test]
    fn inline_copy_flash_tints_the_panel() {
        let mut ed = long_editor(20);
        ed.set_error(Some(3), "word ".repeat(40));
        ed.panel_copy_flash = Some(Instant::now());
        assert!(ed.render_if_dirty());
        assert!(inline_band_has(&mut ed, ERROR_PANEL_COPIED_BG));
        assert!(!inline_band_has(&mut ed, ERROR_PANEL_BG));
    }

    #[test]
    fn inline_copy_flash_clears_with_the_inline_error() {
        let mut ed = long_editor(20);
        ed.set_error(Some(3), "boom".into());
        ed.panel_copy_flash = Some(Instant::now());
        ed.set_error(Some(3), "boom again".into());
        assert!(ed.panel_copy_flash.is_none());
        ed.panel_copy_flash = Some(Instant::now());
        ed.clear_error();
        assert!(ed.panel_copy_flash.is_none());
        ed.set_error(Some(3), "boom".into());
        ed.panel_copy_flash = Some(Instant::now());
        ed.insert_text("x");
        assert!(ed.panel_copy_flash.is_none());
        ed.set_error(Some(3), "boom".into());
        ed.panel_copy_flash = Some(Instant::now());
        ed.load(None, "other");
        assert!(ed.panel_copy_flash.is_none());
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
        assert!(ed.wheel_pixels_at(-40.0, -1.0, panel_y));
        assert!(ed.panel_scroll > 0.0);
        assert_eq!(ed.scroll, code_scroll);

        let panel_scroll = ed.panel_scroll;
        assert!(ed.wheel_pixels_at(-40.0, -1.0, code_y));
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
        assert!(ed.wheel_pixels_at(-1_000_000.0, -1.0, panel.top + 10.0));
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

    #[test]
    fn select_all_selects_the_whole_buffer() {
        let mut ed = editor();
        ed.select_all();
        assert_eq!(
            ed.selection(),
            Some((Pos { line: 0, col: 0 }, Pos { line: 1, col: 8 }))
        );
    }

    #[test]
    fn find_matches_ascii_case_insensitively_and_non_ascii_exactly() {
        let mut ed = editor();
        ed.lines = vec!["One one ONE Été été".into()];
        ed.open_find();
        ed.set_find_query("one".into());
        let find = ed.find.as_ref().expect("find");
        assert_eq!(
            find.matches,
            vec![
                FindMatch {
                    line: 0,
                    start: 0,
                    end: 3
                },
                FindMatch {
                    line: 0,
                    start: 4,
                    end: 7
                },
                FindMatch {
                    line: 0,
                    start: 8,
                    end: 11
                },
            ]
        );
        ed.set_find_query("Été".into());
        let find = ed.find.as_ref().expect("find");
        assert_eq!(find.matches.len(), 1);
        assert_eq!(
            find.matches[0],
            FindMatch {
                line: 0,
                start: 12,
                end: 15
            }
        );
        ed.set_find_query("ÉTÉ".into());
        assert!(ed.find.as_ref().expect("find").matches.is_empty());
    }

    #[test]
    fn find_next_wraps_and_selects_the_active_match() {
        let mut ed = editor();
        ed.lines = vec!["foo foo".into(), "foo".into()];
        ed.open_find();
        ed.set_find_query("foo".into());
        assert_eq!(ed.find.as_ref().expect("find").active, 0);
        ed.find_next(-1);
        assert_eq!(ed.find.as_ref().expect("find").active, 2);
        assert_eq!(ed.anchor, Some(Pos { line: 1, col: 0 }));
        assert_eq!(ed.cursor, Pos { line: 1, col: 3 });
        ed.find_next(1);
        assert_eq!(ed.find.as_ref().expect("find").active, 0);
        assert_eq!(ed.anchor, Some(Pos { line: 0, col: 0 }));
        assert_eq!(ed.cursor, Pos { line: 0, col: 3 });
    }

    #[test]
    fn open_find_prefills_from_a_single_line_selection() {
        let mut ed = editor();
        ed.anchor = Some(Pos { line: 0, col: 0 });
        ed.cursor = Pos { line: 0, col: 4 };
        ed.open_find();
        {
            let find = ed.find.as_ref().expect("find");
            assert_eq!(find.query, "line");
            assert_eq!(find.matches.len(), 2);
            assert_eq!(find.active, 0);
            assert!(find.replace_on_type);
        }
        ed.append_find_query("x");
        let find = ed.find.as_ref().expect("find");
        assert_eq!(find.query, "x");
        assert!(!find.replace_on_type);
    }

    #[test]
    fn close_find_keeps_the_active_match_selected() {
        let mut ed = editor();
        ed.open_find();
        ed.set_find_query("line".into());
        assert!(ed.close_find());
        assert!(ed.find.is_none());
        assert_eq!(
            ed.selection(),
            Some((Pos { line: 0, col: 0 }, Pos { line: 0, col: 4 }))
        );
    }

    #[test]
    fn close_find_without_matches_restores_the_origin() {
        let mut ed = editor();
        ed.cursor = Pos { line: 1, col: 2 };
        ed.anchor = None;
        ed.open_find();
        ed.append_find_query("zzz");
        assert!(ed.find.as_ref().expect("find").matches.is_empty());
        ed.cursor = Pos { line: 0, col: 0 };
        assert!(ed.close_find());
        assert_eq!(ed.cursor, Pos { line: 1, col: 2 });
        assert_eq!(ed.anchor, None);
    }

    #[test]
    fn find_bar_pushes_the_code_down() {
        let mut ed = editor();
        let before = ed.geometry().code_top;
        ed.open_find();
        let after = ed.geometry().code_top;
        assert!((after - before - config::EDITOR_FIND_BAR_HEIGHT).abs() < 0.01);
    }

    #[test]
    fn replace_bar_pushes_the_code_further_down() {
        let mut ed = editor();
        let before = ed.geometry().code_top;
        ed.open_replace();
        let after = ed.geometry().code_top;
        assert!((after - before - config::EDITOR_REPLACE_BAR_HEIGHT).abs() < 0.01);
        assert!(ed.find.as_ref().expect("find").replace_visible);
    }

    #[test]
    fn replace_current_replaces_the_active_match_and_advances() {
        let mut ed = editor();
        ed.lines = vec!["foo foo".into()];
        ed.open_find();
        ed.set_find_query("foo".into());
        ed.open_replace();
        ed.find.as_mut().unwrap().replacement = "bar".into();
        assert!(ed.replace_current());
        assert_eq!(ed.lines, vec!["bar foo".to_string()]);
        let find = ed.find.as_ref().expect("find");
        assert_eq!(find.matches.len(), 1);
        assert_eq!(find.matches[find.active].start, 4);
        ed.undo();
        assert_eq!(ed.lines, vec!["foo foo".to_string()]);
    }

    #[test]
    fn replace_all_is_a_single_undo_step() {
        let mut ed = editor();
        ed.lines = vec!["one one ONE".into()];
        ed.open_find();
        ed.set_find_query("one".into());
        ed.open_replace();
        ed.find.as_mut().unwrap().replacement = "1".into();
        assert!(ed.replace_all());
        assert_eq!(ed.lines, vec!["1 1 1".to_string()]);
        assert_eq!(ed.undo.len(), 1);
        ed.undo();
        assert_eq!(ed.lines, vec!["one one ONE".to_string()]);
        ed.redo();
        assert_eq!(ed.lines, vec!["1 1 1".to_string()]);
    }

    #[test]
    fn replace_all_can_delete_and_does_not_loop() {
        let mut ed = editor();
        ed.lines = vec!["a b a".into()];
        ed.open_find();
        ed.set_find_query("a".into());
        ed.open_replace();
        assert!(ed.replace_all());
        assert_eq!(ed.lines, vec![" b ".to_string()]);

        let mut ed = editor();
        ed.lines = vec!["a".into()];
        ed.open_find();
        ed.set_find_query("a".into());
        ed.open_replace();
        ed.find.as_mut().unwrap().replacement = "aa".into();
        assert!(ed.replace_all());
        assert_eq!(ed.lines, vec!["aa".to_string()]);
    }

    #[test]
    fn tab_switches_between_the_find_and_replace_fields() {
        let mut ed = editor();
        ed.open_replace();
        assert_eq!(ed.find.as_ref().unwrap().focus, FindField::Query);
        ed.toggle_find_field();
        assert_eq!(ed.find.as_ref().unwrap().focus, FindField::Replace);
        ed.append_find_text("x");
        assert_eq!(ed.find.as_ref().unwrap().query, "");
        assert_eq!(ed.find.as_ref().unwrap().replacement, "x");
        ed.toggle_find_field();
        ed.append_find_text("y");
        assert_eq!(ed.find.as_ref().unwrap().query, "y");
        assert_eq!(ed.find.as_ref().unwrap().replacement, "x");
    }

    #[test]
    fn replace_buttons_are_clickable() {
        let mut ed = editor();
        ed.lines = vec!["foo foo".into()];
        ed.open_find();
        ed.set_find_query("foo".into());
        ed.open_replace();
        ed.find.as_mut().unwrap().replacement = "bar".into();
        let geo = ed.geometry();
        let layout = geo.replace_bar.expect("replace layout");
        let (x0, y0, x1, y1) = layout.replace_button;
        assert!(ed.mouse_pressed((x0 + x1) * 0.5, (y0 + y1) * 0.5));
        assert_eq!(ed.lines, vec!["bar foo".to_string()]);

        let (x0, y0, x1, y1) = layout.replace_all_button;
        assert!(ed.mouse_pressed((x0 + x1) * 0.5, (y0 + y1) * 0.5));
        assert_eq!(ed.lines, vec!["bar bar".to_string()]);
    }

    #[test]
    fn click_in_the_code_closes_find_and_click_on_the_bar_keeps_it() {
        let mut ed = editor();
        ed.open_find();
        let geo = ed.geometry();
        let bar = geo.find_bar.expect("find bar");
        ed.mouse_pressed(geo.text_x + 1.0, bar.top + bar.height * 0.5);
        assert!(ed.find.is_some());
        ed.mouse_pressed(geo.text_x + 1.0, geo.code_top + 1.0);
        assert!(ed.find.is_none());
    }

    #[test]
    fn find_draws_the_bar_and_match_highlights() {
        let mut ed = editor();
        ed.open_find();
        ed.set_find_query("line".into());
        assert!(ed.render_if_dirty());
        assert!(canvas_has(&ed, FIND_BAR_BG));
        assert!(canvas_has(&ed, FIND_MATCH));
        assert!(canvas_has(&ed, FIND_MATCH_ACTIVE));
    }

    fn editor_with_file(name: &str) -> Editor {
        let dir = std::env::temp_dir().join(format!(
            "crayon-editor-rename-{}-{}",
            std::process::id(),
            name.replace('.', "-")
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join(name);
        std::fs::write(&path, "print('hi')\n").expect("write script");
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        Editor::new(
            Some(path.to_string_lossy().into_owned()),
            "print('hi')\n",
            Output::windowed(),
            locales,
            english,
        )
    }

    #[test]
    fn rename_prompt_prefills_the_name_and_replaces_on_type() {
        let mut ed = editor_with_file("old.crayon");
        ed.open_find();
        assert!(ed.open_rename());
        assert!(ed.find.is_none(), "rename closes find");
        {
            let rename = ed.rename.as_ref().expect("rename");
            assert_eq!(rename.input, "old.crayon");
            assert!(rename.replace_on_type);
        }
        ed.append_rename_input("x");
        let rename = ed.rename.as_ref().expect("rename");
        assert_eq!(rename.input, "x");
        assert!(!rename.replace_on_type);
        ed.backspace_rename_input();
        assert_eq!(ed.rename.as_ref().expect("rename").input, "");
        assert!(ed.close_rename());
        assert!(ed.rename.is_none());
    }

    #[test]
    fn rename_enter_commits_once_then_waits_for_the_result() {
        let mut ed = editor_with_file("old.crayon");
        ed.open_rename();
        ed.append_rename_input("new");
        ed.try_commit_rename();
        assert_eq!(ed.take_pending_rename().as_deref(), Some("new.crayon"));
        assert!(ed.rename.as_ref().expect("rename").committing);
        // A double Enter must not queue the rename twice.
        ed.try_commit_rename();
        assert_eq!(ed.take_pending_rename(), None);
    }

    #[test]
    fn rename_invalid_name_keeps_the_prompt_and_shows_an_error() {
        let mut ed = editor_with_file("old.crayon");
        ed.open_rename();
        ed.append_rename_input("a/b");
        ed.try_commit_rename();
        let rename = ed.rename.as_ref().expect("rename");
        assert!(!rename.committing);
        assert!(rename.error.is_some());
        assert_eq!(ed.take_pending_rename(), None);
    }

    #[test]
    fn renamed_to_preserves_the_buffer_and_switches_language() {
        let mut ed = editor_with_file("old.crayon");
        ed.push_undo();
        ed.insert_text("x");
        assert!(ed.is_modified());
        let lines = ed.lines.clone();
        ed.renamed_to("/tmp/renamed.lua".into());
        assert_eq!(ed.path(), Some("/tmp/renamed.lua"));
        assert!(matches!(ed.language(), Language::Lua));
        assert_eq!(ed.lines, lines);
        assert!(ed.is_modified());
        assert!(ed.rename.is_none());
        ed.undo();
        assert_ne!(ed.lines, lines);
    }

    #[test]
    fn rename_bar_shares_the_find_slot_and_code_clicks_close_it() {
        let mut ed = editor_with_file("old.crayon");
        let before = ed.geometry().code_top;
        ed.open_rename();
        let geo = ed.geometry();
        let bar = geo.find_bar.expect("rename bar");
        assert!((geo.code_top - before - config::EDITOR_FIND_BAR_HEIGHT).abs() < 0.01);
        ed.mouse_pressed(geo.text_x + 1.0, bar.top + bar.height * 0.5);
        assert!(ed.rename.is_some());
        ed.mouse_pressed(geo.text_x + 1.0, geo.code_top + 1.0);
        assert!(ed.rename.is_none());
    }

    #[test]
    fn hosted_editor_switches_buffers_and_requests_a_container_save() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut editor = Editor::starter(Output::windowed(), locales, english.clone());
        let mut project = crate::crapp::default_project(&english).unwrap();
        project
            .import_file("", "other.lua", b"print(\"hi\")\n".to_vec())
            .unwrap();
        let document = crate::crapp::CrappDocument::new(project, None);
        editor.open_project(
            document,
            "test.crapp".to_string(),
            false,
            Vec::new(),
            None,
            ProjectSurface::Files,
        );
        assert_eq!(editor.member_path(), Some("main.crayon"));
        assert!(editor.activate_member("other.lua"));
        assert_eq!(editor.language(), Language::Lua);
        assert!(editor.source().contains("print"));
        editor.insert_text("x");
        assert!(editor.is_modified());
        // Saving is the project's job; the editor only raises the request.
        assert!(!editor.save());
        assert!(editor.take_host_save_request());
        // A binary asset leaves `active` on the script; reselecting that same
        // script must return to the editor surface immediately.
        editor.project.as_mut().unwrap().surface = ProjectSurface::Asset;
        assert!(editor.activate_member("other.lua"));
        assert_eq!(
            editor.project.as_ref().unwrap().surface,
            ProjectSurface::Files
        );
        assert!(editor.activate_member("main.crayon"));
        assert_eq!(editor.member_path(), Some("main.crayon"));
        // Deleting the active member clears it; the editor must still load a
        // remaining file instead of staying on the deleted buffer.
        editor.project.as_mut().unwrap().active = None;
        assert!(editor.activate_member("main.crayon"));
        assert_eq!(editor.member_path(), Some("main.crayon"));
    }

    // ── Convert to Lua ──────────────────────────────────────────────────

    fn conversion_editor(
        project: crate::crapp::CrappProject,
        path: Option<&str>,
        read_only: bool,
    ) -> Editor {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut editor = Editor::starter(Output::windowed(), locales, english);
        let document =
            crate::crapp::CrappDocument::new(project, path.map(std::path::PathBuf::from));
        editor.open_project(
            document,
            "test.crapp".to_string(),
            read_only,
            Vec::new(),
            None,
            ProjectSurface::Files,
        );
        editor
    }

    #[test]
    fn convert_to_lua_repoints_the_entry_and_removes_the_crayon_file() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let project = crate::crapp::default_project(&english).unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        assert!(editor.can_convert_to_lua());
        let new_path = editor.convert_entry_to_lua().expect("convert");
        assert_eq!(new_path, "main.lua");
        assert_eq!(editor.member_path(), Some("main.lua"));
        assert_eq!(editor.language(), Language::Lua);
        assert!(editor.source().contains("pen(\"red\", 8)"));
        let project = editor.project().expect("project");
        assert_eq!(project.entry(), "main.lua");
        assert!(project.document.project.is_file("main.lua"));
        assert!(!project.document.project.is_file("main.crayon"));
        assert!(!editor.can_convert_to_lua());
    }

    #[test]
    fn convert_to_lua_picks_a_suffix_instead_of_overwriting() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut project = crate::crapp::default_project(&english).unwrap();
        project
            .import_file("", "main.lua", b"-- existing\n".to_vec())
            .unwrap();
        project
            .import_file("", "main-2.lua", b"-- existing 2\n".to_vec())
            .unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        assert_eq!(
            editor.convert_entry_to_lua().expect("convert"),
            "main-3.lua"
        );
        let project = editor.project().expect("project");
        assert_eq!(project.entry(), "main-3.lua");
        assert_eq!(
            project.member_bytes("main.lua").unwrap(),
            b"-- existing\n".to_vec()
        );
        assert_eq!(
            project.member_bytes("main-2.lua").unwrap(),
            b"-- existing 2\n".to_vec()
        );
    }

    #[test]
    fn convert_to_lua_keeps_the_entry_directory() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut project = crate::crapp::default_project(&english).unwrap();
        project
            .import_file("src", "main.crayon", b"pen red\n".to_vec())
            .unwrap();
        project
            .import_file("src", "main.lua", b"-- existing\n".to_vec())
            .unwrap();
        project.set_entry("src/main.crayon").unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        assert_eq!(
            editor.convert_entry_to_lua().expect("convert"),
            "src/main-2.lua"
        );
        assert_eq!(editor.project().unwrap().entry(), "src/main-2.lua");
    }

    #[test]
    fn convert_to_lua_uses_the_manifest_version_and_aliases() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let french = locales.resolve("fr").expect("french");
        let mut project = crate::crapp::default_project(&french).unwrap();
        project
            .set_file_bytes("main.crayon", b"cercle 1 2 3\n".to_vec())
            .unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        editor.convert_entry_to_lua().expect("convert");
        assert!(editor.source().contains("circle(1, 2, 3)"));
        let localization = editor
            .project()
            .unwrap()
            .document
            .project
            .manifest
            .localization
            .as_ref()
            .expect("translation survives conversion");
        assert_eq!(localization.locale, "fr");
        assert_eq!(
            localization.language.get("circle").map(String::as_str),
            Some("cercle")
        );
        let bytes = editor
            .project_mut()
            .unwrap()
            .document
            .save_bytes(&crate::crapp::now_timestamp())
            .expect("container");
        let (manifest, _, _) = crate::crapp::read_prelude(&bytes).expect("prelude");
        let localization = manifest.localization.as_ref().expect("saved translation");
        assert_eq!(localization.locale, "fr");
        assert_eq!(
            localization.language.get("circle").map(String::as_str),
            Some("cercle")
        );
    }

    #[test]
    fn convert_to_lua_reports_a_version_error_without_mutating() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut project = crate::crapp::default_project(&english).unwrap();
        project.manifest.api_version = 1;
        project
            .set_file_bytes("main.crayon", b"ellipse 1 2 3 4\n".to_vec())
            .unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        let error = editor.convert_entry_to_lua().expect_err("v2 command in v1");
        assert_eq!(error.line, Some(1));
        assert!(
            error.message().starts_with("main.crayon:1:"),
            "{}",
            error.message()
        );
        let project = editor.project().unwrap();
        assert_eq!(project.entry(), "main.crayon");
        assert!(project.document.project.is_file("main.crayon"));
        assert!(!project.document.project.is_file("main.lua"));
    }

    #[test]
    fn convert_to_lua_reports_a_syntax_error_without_mutating() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut project = crate::crapp::default_project(&english).unwrap();
        project
            .set_file_bytes("main.crayon", b"cercle 1 2 3\n".to_vec())
            .unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        let error = editor.convert_entry_to_lua().expect_err("unknown command");
        assert_eq!(error.line, Some(1));
        assert_eq!(editor.project().unwrap().entry(), "main.crayon");
        assert!(!editor
            .project()
            .unwrap()
            .document
            .project
            .is_file("main.lua"));
    }

    #[test]
    fn convert_to_lua_works_while_another_member_is_active() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut project = crate::crapp::default_project(&english).unwrap();
        project
            .import_file("", "asset.lua", b"print('asset')\n".to_vec())
            .unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        assert!(editor.activate_member("asset.lua"));
        assert_eq!(editor.member_path(), Some("asset.lua"));
        assert!(editor.can_convert_to_lua());
        assert_eq!(editor.convert_entry_to_lua().expect("convert"), "main.lua");
        assert_eq!(editor.project().unwrap().entry(), "main.lua");
        assert_eq!(editor.member_path(), Some("main.lua"));
    }

    #[test]
    fn convert_to_lua_is_disabled_when_not_applicable() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();

        let project = crate::crapp::default_project(&english).unwrap();
        let editor = conversion_editor(project, Some("/tmp/test.crapp"), true);
        assert!(!editor.can_convert_to_lua(), "read-only");

        let project = crate::crapp::default_project(&english).unwrap();
        let editor = conversion_editor(project, None, false);
        assert!(!editor.can_convert_to_lua(), "pathless");

        let mut project = crate::crapp::default_project(&english).unwrap();
        project
            .import_file("", "entry.lua", b"print('hi')\n".to_vec())
            .unwrap();
        project.set_entry("entry.lua").unwrap();
        let editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        assert!(!editor.can_convert_to_lua(), "Lua entry");
    }

    #[test]
    fn convert_to_lua_allows_an_empty_entry() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let mut project = crate::crapp::default_project(&english).unwrap();
        project.set_file_bytes("main.crayon", Vec::new()).unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        editor.convert_entry_to_lua().expect("convert");
        assert!(editor.source().starts_with("-- Crayon API version 2."));
    }

    #[test]
    fn setting_the_details_locale_inserts_the_vocabulary_table() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let project = crate::crapp::default_project(&english).unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        {
            let project = editor.project_mut().unwrap();
            project.form.focus = 10; // DetailsField::Locale
            project.form.editing = Some("fr".to_string());
        }
        editor.commit_form_edit();
        let localization = editor
            .project()
            .unwrap()
            .document
            .project
            .manifest
            .localization
            .as_ref()
            .expect("localization");
        assert_eq!(localization.locale, "fr");
        assert_eq!(
            localization.language.get("circle").map(String::as_str),
            Some("cercle")
        );
        assert_eq!(
            localization.language.get("line").map(String::as_str),
            Some("ligne")
        );
    }

    #[test]
    fn convert_to_lua_preserves_the_project_locale() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let french = locales.resolve("fr").expect("french");
        let mut project = crate::crapp::default_project(&french).unwrap();
        project
            .set_file_bytes("main.crayon", b"cercle 1 2 3\n".to_vec())
            .unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        {
            // A pending Details Locale edit must not turn the project into "lua".
            let project = editor.project_mut().unwrap();
            project.surface = ProjectSurface::Details;
            project.form.focus = 10; // DetailsField::Locale
            project.form.editing = Some("lua".to_string());
        }
        editor.convert_entry_to_lua().expect("convert");
        let project = editor.project().unwrap();
        let localization = project
            .document
            .project
            .manifest
            .localization
            .as_ref()
            .expect("translation");
        assert_eq!(localization.locale, "fr");
        assert_eq!(
            localization.language.get("circle").map(String::as_str),
            Some("cercle")
        );
        assert_eq!(
            project.form_value(crate::crapp::session::DetailsField::Locale),
            "fr"
        );
        assert!(editor.source().contains("circle(1, 2, 3)"));
    }

    #[test]
    fn converted_project_round_trips_through_the_container() {
        let locales = Arc::new(LocaleRegistry::load(None));
        let english = locales.english();
        let project = crate::crapp::default_project(&english).unwrap();
        let mut editor = conversion_editor(project, Some("/tmp/test.crapp"), false);
        editor.convert_entry_to_lua().expect("convert");
        let bytes = editor
            .project_mut()
            .unwrap()
            .document
            .save_bytes(&crate::crapp::now_timestamp())
            .expect("container bytes");
        let path =
            std::env::temp_dir().join(format!("crayon-converted-{}.crapp", std::process::id()));
        crate::crapp::write_atomic(&path, &bytes).expect("write");
        let loaded = crate::crapp::load(&path).expect("load");
        assert_eq!(loaded.project.manifest.meta.entry, "main.lua");
        assert!(loaded.project.is_file("main.lua"));
        assert!(!loaded.project.is_file("main.crayon"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn inline_error_panel_anchors_under_its_line() {
        let mut ed = editor();
        ed.set_error(Some(2), "boom".into());
        assert_eq!(ed.error_line, Some(1));
        assert!(ed.geometry().panel.is_some());
    }
}
