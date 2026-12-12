//! The canonical vocabulary of the `.crayon` language and its flat API.
//!
//! These lists are the single source of truth shared by the transpiler, the
//! sandbox allowlists, the editor highlighter, help, and locale validation.

/// Reserved words understood by the `.crayon` transpiler and passed through to
/// Lua. Localized locales map each of these to a single localized word.
pub const KEYWORDS: &[&str] = &[
    "loop", "end", "break", "continue", "if", "then", "else", "elseif", "while", "for", "in", "do",
    "repeat", "until", "function", "return", "local", "true", "false", "nil", "and", "or", "not",
];

/// Flat functions exposed to `.crayon` by the sandbox.
pub const FLAT_COMMANDS: &[&str] = &[
    "pen",
    "thickness",
    "line",
    "dot",
    "plot",
    "blot",
    "circle",
    "arc",
    "rectangle",
    "rect",
    "polygon",
    "fullrectangle",
    "fullrect",
    "fullpolygon",
    "fullcircle",
    "fullarc",
    "flood_fill",
    "flip_on",
    "flip",
    "flip_off",
    "fps",
    "clear",
    "save_png",
    "drawtext",
    "playmusic",
    "playsound",
    "playnote",
    "gp",
    "gpdown",
    "gpup",
    "gpaxis",
    "gpconnected",
    "key",
    "keydown",
    "keyup",
    "mouse_down",
    "mouse_click",
    "setting",
    "help",
    "print",
];

/// Commands that can have a localized name. Legacy English aliases (see
/// [`LEGACY_ALIASES`]) are deliberately not localized; non-English locales
/// reject them.
pub const PRIMARY_COMMANDS: &[&str] = &[
    "pen",
    "thickness",
    "line",
    "dot",
    "blot",
    "circle",
    "arc",
    "rectangle",
    "polygon",
    "fullrectangle",
    "fullpolygon",
    "fullcircle",
    "fullarc",
    "flood_fill",
    "flip_on",
    "flip",
    "flip_off",
    "fps",
    "clear",
    "save_png",
    "drawtext",
    "playmusic",
    "playsound",
    "playnote",
    "gp",
    "gpdown",
    "gpup",
    "gpaxis",
    "gpconnected",
    "key",
    "keydown",
    "keyup",
    "mouse_down",
    "mouse_click",
    "setting",
    "help",
    "print",
];

/// Legacy English-only command aliases, as `(alias, canonical)`. Each alias is
/// valid in English `.crayon`/`.lua` and must also appear in [`FLAT_COMMANDS`],
/// but is excluded from [`PRIMARY_COMMANDS`] so it is never localized.
pub const LEGACY_ALIASES: &[(&str, &str)] = &[
    ("plot", "dot"),
    ("rect", "rectangle"),
    ("fullrect", "fullrectangle"),
];

/// Namespace tables exposed to `.crayon`.
pub const CRAYON_ENV_TABLES: &[&str] = &[
    "canvas", "text", "music", "sound", "mouse", "window", "screen",
];

/// Pure standard libraries available in `.crayon`.
pub const CRAYON_ENV_SAFE_LIBS: &[&str] = &["math", "string", "table", "utf8"];

/// Base-library functions available in `.crayon`.
pub const CRAYON_ENV_BASE_FUNCTIONS: &[&str] = &[
    "assert", "error", "ipairs", "next", "pairs", "pcall", "select", "tonumber", "tostring",
    "type", "xpcall",
];

/// Help topics that only document Lua table APIs and are hidden from `.crayon`.
pub const LUA_ONLY_HELP_TOPICS: &[&str] = &["menu", "music", "sound", "window", "reset", "text"];

/// Key names accepted by `key`, `keydown`, and `keyup` (character keys a-z and
/// 0-9 are handled separately).
pub const KEY_NAMES: &[&str] = &[
    "left",
    "right",
    "up",
    "down",
    "space",
    "enter",
    "escape",
    "tab",
    "backspace",
    "shift",
    "ctrl",
    "alt",
];

pub const GAMEPAD_BUTTONS: &[&str] = &[
    "a", "b", "x", "y", "c", "z", "lt", "lt2", "rt", "rt2", "select", "start", "mode", "lthumb",
    "rthumb", "up", "down", "left", "right",
];

pub const GAMEPAD_AXES: &[&str] = &["leftx", "lefty", "rightx", "righty", "lt", "rt"];

pub const MOUSE_BUTTONS: &[&str] = &["left", "right", "middle"];

pub const TEXT_STYLES: &[&str] = &[
    "bold",
    "italic",
    "thin",
    "light",
    "regular",
    "normal",
    "medium",
    "semibold",
    "heavy",
    "black",
    "condensed",
    "expanded",
    "underline",
];

pub fn is_keyword(word: &str) -> bool {
    KEYWORDS.contains(&word)
}

pub fn is_flat_command(word: &str) -> bool {
    FLAT_COMMANDS.contains(&word)
}
