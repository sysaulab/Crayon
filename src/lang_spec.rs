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

/// Flat functions exposed to `.crayon` by the sandbox in the current API
/// version (2). Version 1 freezes [`V1_FLAT_COMMANDS`] without the version-2
/// additions.
pub const FLAT_COMMANDS: &[&str] = &[
    "pen",
    "thickness",
    "line",
    "dot",
    "plot",
    "blot",
    "circle",
    "ellipse",
    "oval",
    "arc",
    "rectangle",
    "rect",
    "polygon",
    "fullrectangle",
    "fullrect",
    "fullpolygon",
    "fullcircle",
    "fullellipse",
    "fulloval",
    "fullarc",
    "floodfill",
    "flipon",
    "flip",
    "flipoff",
    "fps",
    "clear",
    "savepng",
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
    "mousedown",
    "mouseclick",
    "setting",
    "help",
    "print",
    "language",
    "cursor",
    "drawimage",
    "time",
    "wait",
];

/// Commands that can have a localized name in the current API version (2).
/// Legacy English aliases (see [`LEGACY_ALIASES`]) are deliberately not
/// localized; non-English locales reject them.
pub const PRIMARY_COMMANDS: &[&str] = &[
    "pen",
    "thickness",
    "line",
    "dot",
    "blot",
    "circle",
    "ellipse",
    "arc",
    "rectangle",
    "polygon",
    "fullrectangle",
    "fullpolygon",
    "fullcircle",
    "fullellipse",
    "fullarc",
    "floodfill",
    "flipon",
    "flip",
    "flipoff",
    "fps",
    "clear",
    "savepng",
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
    "mousedown",
    "mouseclick",
    "setting",
    "help",
    "print",
    "language",
    "cursor",
    "drawimage",
    "time",
    "wait",
];

/// Version 1's frozen flat commands: the current list without the version-2
/// additions.
pub const V1_FLAT_COMMANDS: &[&str] = &[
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
    "floodfill",
    "flipon",
    "flip",
    "flipoff",
    "fps",
    "clear",
    "savepng",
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
    "mousedown",
    "mouseclick",
    "setting",
    "help",
    "print",
];

/// Version 1's frozen localizable commands: the current list without the
/// version-2 additions.
pub const V1_PRIMARY_COMMANDS: &[&str] = &[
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
    "floodfill",
    "flipon",
    "flip",
    "flipoff",
    "fps",
    "clear",
    "savepng",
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
    "mousedown",
    "mouseclick",
    "setting",
    "help",
    "print",
];

/// Version 1's frozen English-only command aliases.
pub const V1_LEGACY_ALIASES: &[(&str, &str)] = &[
    ("plot", "dot"),
    ("rect", "rectangle"),
    ("fullrect", "fullrectangle"),
];

/// Legacy English-only command aliases in the current API version (2), as
/// `(alias, canonical)`. Each alias is valid in English `.crayon`/`.lua` and
/// must also appear in [`FLAT_COMMANDS`], but is excluded from
/// [`PRIMARY_COMMANDS`] so it is never localized.
pub const LEGACY_ALIASES: &[(&str, &str)] = &[
    ("plot", "dot"),
    ("rect", "rectangle"),
    ("fullrect", "fullrectangle"),
    ("oval", "ellipse"),
    ("fulloval", "fullellipse"),
];

/// Commands whose implementation lives under a hidden Lua global, so a version
/// that does not include them never exposes the public name.
pub const HIDDEN_GLOBALS: &[(&str, &str)] = &[
    ("language", "_language"),
    ("cursor", "_cursor"),
    ("ellipse", "_ellipse"),
    ("oval", "_ellipse"),
    ("fullellipse", "_fullellipse"),
    ("fulloval", "_fullellipse"),
    ("drawimage", "_drawimage"),
    ("time", "_time"),
    ("wait", "_wait"),
];

/// The hidden global backing a public command name, when it has one.
pub fn hidden_global(name: &str) -> Option<&'static str> {
    HIDDEN_GLOBALS
        .iter()
        .find(|(public, _)| *public == name)
        .map(|(_, hidden)| *hidden)
}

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
pub const LUA_ONLY_HELP_TOPICS: &[&str] = &[
    "menu", "music", "sound", "window", "reset", "text", "image", "timers",
];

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
    "abutton", "bbutton", "xbutton", "ybutton", "cbutton", "zbutton", "lt", "lt2", "rt", "rt2",
    "select", "start", "mode", "lthumb", "rthumb", "up", "down", "left", "right",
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

/// The default API version for loose scripts.
pub const DEFAULT_API_VERSION: u32 = 1;

/// A frozen API surface. Version 1 is today's vocabulary; future breaking
/// changes add a new entry while older versions keep their arrays.
pub struct ApiVersion {
    pub number: u32,
    pub keywords: &'static [&'static str],
    pub primary_commands: &'static [&'static str],
    pub legacy_aliases: &'static [(&'static str, &'static str)],
    pub flat_commands: &'static [&'static str],
    pub env_tables: &'static [&'static str],
    pub env_safe_libs: &'static [&'static str],
    pub env_base_functions: &'static [&'static str],
    pub lua_only_help_topics: &'static [&'static str],
    pub key_names: &'static [&'static str],
    pub gamepad_buttons: &'static [&'static str],
    pub gamepad_axes: &'static [&'static str],
    pub mouse_buttons: &'static [&'static str],
    pub text_styles: &'static [&'static str],
}

/// Version 1 freezes the vocabulary before the version-2 additions. The six
/// old underscore spellings are deliberately absent; see [`REMOVED_COMMANDS`]
/// for their diagnostics.
pub static V1: ApiVersion = ApiVersion {
    number: 1,
    keywords: KEYWORDS,
    primary_commands: V1_PRIMARY_COMMANDS,
    legacy_aliases: V1_LEGACY_ALIASES,
    flat_commands: V1_FLAT_COMMANDS,
    env_tables: CRAYON_ENV_TABLES,
    env_safe_libs: CRAYON_ENV_SAFE_LIBS,
    env_base_functions: CRAYON_ENV_BASE_FUNCTIONS,
    lua_only_help_topics: LUA_ONLY_HELP_TOPICS,
    key_names: KEY_NAMES,
    gamepad_buttons: GAMEPAD_BUTTONS,
    gamepad_axes: GAMEPAD_AXES,
    mouse_buttons: MOUSE_BUTTONS,
    text_styles: TEXT_STYLES,
};

/// Version 2 adds the `language()` and `cursor()` calls, the ellipse commands,
/// and the `playnote` attack/release envelope arguments on top of version 1.
pub static V2: ApiVersion = ApiVersion {
    number: 2,
    keywords: KEYWORDS,
    primary_commands: PRIMARY_COMMANDS,
    legacy_aliases: LEGACY_ALIASES,
    flat_commands: FLAT_COMMANDS,
    env_tables: CRAYON_ENV_TABLES,
    env_safe_libs: CRAYON_ENV_SAFE_LIBS,
    env_base_functions: CRAYON_ENV_BASE_FUNCTIONS,
    lua_only_help_topics: LUA_ONLY_HELP_TOPICS,
    key_names: KEY_NAMES,
    gamepad_buttons: GAMEPAD_BUTTONS,
    gamepad_axes: GAMEPAD_AXES,
    mouse_buttons: MOUSE_BUTTONS,
    text_styles: TEXT_STYLES,
};

pub static SUPPORTED_VERSIONS: &[&ApiVersion] = &[&V1, &V2];

/// Commands removed before v1, for migration diagnostics only (never aliases).
pub const REMOVED_COMMANDS: &[(&str, &str)] = &[
    ("flood_fill", "floodfill"),
    ("flip_on", "flipon"),
    ("flip_off", "flipoff"),
    ("save_png", "savepng"),
    ("mouse_down", "mousedown"),
    ("mouse_click", "mouseclick"),
];

/// Return the frozen API surface for `number`, if it is supported.
pub fn version(number: u32) -> Option<&'static ApiVersion> {
    SUPPORTED_VERSIONS
        .iter()
        .copied()
        .find(|candidate| candidate.number == number)
}

pub fn is_supported_version(number: u32) -> bool {
    version(number).is_some()
}

pub fn supported_versions_text() -> String {
    let mut versions: Vec<String> = SUPPORTED_VERSIONS
        .iter()
        .map(|candidate| candidate.number.to_string())
        .collect();
    versions.sort();
    versions.join(", ")
}

pub fn is_version_keyword(version: u32, word: &str) -> bool {
    self::version(version).is_some_and(|candidate| candidate.keywords.contains(&word))
}

pub fn is_version_primary_command(version: u32, word: &str) -> bool {
    self::version(version).is_some_and(|candidate| candidate.primary_commands.contains(&word))
}

pub fn is_version_command(version: u32, word: &str) -> bool {
    self::version(version).is_some_and(|candidate| candidate.flat_commands.contains(&word))
}

pub fn is_version_legacy_alias(version: u32, word: &str) -> Option<&'static str> {
    self::version(version).and_then(|candidate| {
        candidate
            .legacy_aliases
            .iter()
            .find(|(alias, _)| *alias == word)
            .map(|(_, canonical)| *canonical)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamepad_face_buttons_are_named_not_single_letters() {
        for name in [
            "abutton", "bbutton", "xbutton", "ybutton", "cbutton", "zbutton",
        ] {
            assert!(GAMEPAD_BUTTONS.contains(&name), "{name}");
        }
        for name in ["a", "b", "x", "y", "c", "z"] {
            assert!(!GAMEPAD_BUTTONS.contains(&name), "{name}");
        }
    }

    #[test]
    fn canonical_commands_have_no_underscores() {
        for word in FLAT_COMMANDS.iter().chain(PRIMARY_COMMANDS) {
            assert!(
                !word.contains('_'),
                "command name has an underscore: {word}"
            );
        }
        for (alias, canonical) in LEGACY_ALIASES.iter().chain(V1_LEGACY_ALIASES) {
            assert!(!alias.contains('_'), "alias has an underscore: {alias}");
            assert!(
                !canonical.contains('_'),
                "alias target has an underscore: {canonical}"
            );
        }
        for word in KEYWORDS {
            assert!(!word.contains('_'), "keyword has an underscore: {word}");
        }
    }

    #[test]
    fn version_two_adds_language_cursor_and_ellipse_commands() {
        let v2_only_flat = [
            "language",
            "cursor",
            "ellipse",
            "fullellipse",
            "oval",
            "fulloval",
            "drawimage",
            "time",
            "wait",
        ];
        let v2_only_primary = [
            "language",
            "cursor",
            "ellipse",
            "fullellipse",
            "drawimage",
            "time",
            "wait",
        ];

        for word in v2_only_flat {
            assert!(!is_version_command(1, word), "{word}");
            assert!(is_version_command(2, word), "{word}");
            assert!(!is_version_command(99, word), "{word}");
            assert!(FLAT_COMMANDS.contains(&word), "{word}");
        }
        for word in v2_only_primary {
            assert!(!is_version_primary_command(1, word), "{word}");
            assert!(is_version_primary_command(2, word), "{word}");
            assert!(PRIMARY_COMMANDS.contains(&word), "{word}");
        }
        for (alias, canonical) in [("oval", "ellipse"), ("fulloval", "fullellipse")] {
            assert!(!PRIMARY_COMMANDS.contains(&alias), "{alias}");
            assert_eq!(is_version_legacy_alias(1, alias), None, "{alias}");
            assert_eq!(
                is_version_legacy_alias(2, alias),
                Some(canonical),
                "{alias}"
            );
        }
        assert_eq!(supported_versions_text(), "1, 2");

        for word in V1.flat_commands {
            assert!(FLAT_COMMANDS.contains(word), "{word}");
            assert!(!v2_only_flat.contains(word), "{word}");
        }
        for word in V1.primary_commands {
            assert!(PRIMARY_COMMANDS.contains(word), "{word}");
            assert!(!v2_only_primary.contains(word), "{word}");
        }
        for word in FLAT_COMMANDS {
            assert!(
                V1.flat_commands.contains(word) || v2_only_flat.contains(word),
                "{word}"
            );
        }
        for word in PRIMARY_COMMANDS {
            assert!(
                V1.primary_commands.contains(word) || v2_only_primary.contains(word),
                "{word}"
            );
        }
        assert_eq!(
            V1.flat_commands.len() + v2_only_flat.len(),
            FLAT_COMMANDS.len()
        );
        assert_eq!(
            V1.primary_commands.len() + v2_only_primary.len(),
            PRIMARY_COMMANDS.len()
        );

        assert_eq!(hidden_global("language"), Some("_language"));
        assert_eq!(hidden_global("cursor"), Some("_cursor"));
        assert_eq!(hidden_global("ellipse"), Some("_ellipse"));
        assert_eq!(hidden_global("oval"), Some("_ellipse"));
        assert_eq!(hidden_global("fullellipse"), Some("_fullellipse"));
        assert_eq!(hidden_global("fulloval"), Some("_fullellipse"));
        assert_eq!(hidden_global("drawimage"), Some("_drawimage"));
        assert_eq!(hidden_global("time"), Some("_time"));
        assert_eq!(hidden_global("wait"), Some("_wait"));
        assert_eq!(hidden_global("pen"), None);
    }
}
