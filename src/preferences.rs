//! App-wide preferences (the macOS Settings window and startup defaults).
//!
//! Stored separately from the per-script `settings.rs` files in
//! `~/.crayon/preferences.toml`.

use std::path::{Path, PathBuf};

use crate::config;
use crate::i18n::{Diagnostic, LanguagePreference};
use crate::paper::PaperStyle;
use crate::settings;

pub const PREFERENCES_FILE: &str = "preferences.toml";
const MAX_GAMEPAD_NAME: usize = 128;
const MAX_AUDIO_NAME: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorTextSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl EditorTextSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn key(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    #[allow(dead_code)] // English fallback and tests; Settings uses the locale catalog.
    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "small" => Some(Self::Small),
            "medium" => Some(Self::Medium),
            "large" => Some(Self::Large),
            _ => None,
        }
    }

    fn scale(self) -> f32 {
        match self {
            Self::Small => 0.8,
            Self::Medium => 1.0,
            Self::Large => 1.25,
        }
    }

    pub fn code_size(self) -> f32 {
        config::EDITOR_FONT_SIZE * self.scale()
    }

    pub fn small_size(self) -> f32 {
        config::EDITOR_SMALL_FONT_SIZE * self.scale()
    }
}

/// A selected controller. `uuid` is a model-level gilrs UUID (hex, lowercase),
/// not a per-unit serial; `name` is the human-readable fallback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GamepadPreference {
    pub uuid: String,
    pub name: String,
}

impl GamepadPreference {
    pub fn from_hex(uuid: &str, name: &str) -> Option<Self> {
        let name = clean_name(name);
        if name.is_empty() {
            return None;
        }
        parse_uuid(uuid).map(|bytes| Self {
            uuid: uuid_hex(&bytes),
            name,
        })
    }

    pub fn from_bytes(uuid: [u8; 16], name: &str) -> Self {
        Self {
            uuid: uuid_hex(&uuid),
            name: clean_name(name),
        }
    }

    pub fn uuid_bytes(&self) -> Option<[u8; 16]> {
        parse_uuid(&self.uuid)
    }

    pub fn matches(&self, uuid: [u8; 16], name: &str) -> bool {
        self.uuid_bytes().is_some_and(|bytes| bytes == uuid) || self.name == name.trim()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GamepadChoice {
    pub label: String,
    pub preference: Option<GamepadPreference>,
}

#[derive(Clone, Copy, Debug)]
pub struct PadIdentity<'a> {
    pub uuid: [u8; 16],
    pub name: &'a str,
}

/// Resolve a saved controller against currently connected pads. `None` means
/// "Any Gamepad" (the first connected pad). UUID wins over name, then the first
/// connected pad is used as a fallback so scripts keep working.
pub fn resolve_pad(
    preference: Option<&GamepadPreference>,
    pads: &[PadIdentity<'_>],
) -> Option<usize> {
    if pads.is_empty() {
        return None;
    }
    let Some(preference) = preference else {
        return Some(0);
    };
    if let Some(uuid) = preference.uuid_bytes() {
        if let Some(index) = pads.iter().position(|pad| pad.uuid == uuid) {
            return Some(index);
        }
    }
    if let Some(index) = pads.iter().position(|pad| pad.name == preference.name) {
        return Some(index);
    }
    Some(0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preferences {
    pub paper: PaperStyle,
    pub gamepad: Option<GamepadPreference>,
    pub audio_output: Option<String>,
    pub editor_text_size: EditorTextSize,
    pub language: LanguagePreference,
    pub background_windows: bool,
    pub music_volume: f32,
    pub sfx_volume: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            paper: PaperStyle::default(),
            gamepad: None,
            audio_output: None,
            editor_text_size: EditorTextSize::default(),
            language: LanguagePreference::System,
            background_windows: false,
            music_volume: config::DEFAULT_MASTER_VOLUME,
            sfx_volume: config::DEFAULT_MASTER_VOLUME,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PreferencesChange {
    Paper(PaperStyle),
    Gamepad(Option<GamepadPreference>),
    AudioOutput(Option<String>),
    EditorTextSize(EditorTextSize),
    Language(LanguagePreference),
    BackgroundWindows(bool),
    MusicVolume(f32),
    SfxVolume(f32),
}

pub fn preferences_path() -> Option<PathBuf> {
    settings::home_dir().map(|home| home.join(".crayon").join(PREFERENCES_FILE))
}

impl Preferences {
    /// Load the global preferences. Returns defaults plus one warning string on
    /// unreadable/invalid files; a missing file is not an error.
    pub fn load() -> (Self, Option<Diagnostic>) {
        match preferences_path() {
            Some(path) => Self::load_from(&path),
            None => (
                Self::default(),
                Some(Diagnostic::new("preferences.no_home")),
            ),
        }
    }

    pub fn load_from(path: &Path) -> (Self, Option<Diagnostic>) {
        let source = match settings::read_capped(path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return (Self::default(), None);
            }
            Err(error) => {
                return (
                    Self::default(),
                    Some(
                        Diagnostic::new("preferences.read")
                            .arg("path", path.display().to_string())
                            .arg("detail", error.to_string()),
                    ),
                );
            }
        };
        if !settings::toml_nesting_within(&source, config::MAX_SETTINGS_DEPTH) {
            return (
                Self::default(),
                Some(Diagnostic::new("preferences.nested").arg("path", path.display().to_string())),
            );
        }
        match toml::from_str::<toml::Table>(&source) {
            Ok(table) => (parse_table(&table), None),
            Err(error) => (
                Self::default(),
                Some(
                    Diagnostic::new("preferences.parse")
                        .arg("path", path.display().to_string())
                        .arg("detail", error.to_string()),
                ),
            ),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path =
            preferences_path().ok_or_else(|| "preferences: no home directory".to_string())?;
        self.save_to(&path)
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let mut table = toml::Table::new();
        table.insert(
            "paper".into(),
            toml::Value::String(self.paper.preference_key().into()),
        );
        if let Some(gamepad) = &self.gamepad {
            let mut pad = toml::Table::new();
            pad.insert("uuid".into(), toml::Value::String(gamepad.uuid.clone()));
            pad.insert("name".into(), toml::Value::String(gamepad.name.clone()));
            table.insert("gamepad".into(), toml::Value::Table(pad));
        }
        if let Some(device) = &self.audio_output {
            table.insert("audio_output".into(), toml::Value::String(device.clone()));
        }
        table.insert(
            "editor_text_size".into(),
            toml::Value::String(self.editor_text_size.key().into()),
        );
        table.insert(
            "language".into(),
            toml::Value::String(self.language.key().to_string()),
        );
        table.insert(
            "background_windows".into(),
            toml::Value::Boolean(self.background_windows),
        );
        table.insert(
            "music_volume".into(),
            toml::Value::Float(round_volume(self.music_volume)),
        );
        table.insert(
            "sfx_volume".into(),
            toml::Value::Float(round_volume(self.sfx_volume)),
        );
        settings::persist(path, &table)
    }
}

fn parse_table(table: &toml::Table) -> Preferences {
    let mut preferences = Preferences::default();
    if let Some(paper) = table
        .get("paper")
        .and_then(toml::Value::as_str)
        .and_then(PaperStyle::from_preference_key)
    {
        preferences.paper = paper;
    }
    if let Some(size) = table
        .get("editor_text_size")
        .and_then(toml::Value::as_str)
        .and_then(EditorTextSize::from_key)
    {
        preferences.editor_text_size = size;
    }
    if let Some(language) = table
        .get("language")
        .and_then(toml::Value::as_str)
        .and_then(LanguagePreference::from_key)
    {
        preferences.language = language;
    }
    if let Some(enabled) = table
        .get("background_windows")
        .and_then(toml::Value::as_bool)
    {
        preferences.background_windows = enabled;
    }
    preferences.music_volume =
        parse_volume(table.get("music_volume"), config::DEFAULT_MASTER_VOLUME);
    preferences.sfx_volume = parse_volume(table.get("sfx_volume"), config::DEFAULT_MASTER_VOLUME);
    if let Some(device) = table.get("audio_output").and_then(toml::Value::as_str) {
        let device = device.trim();
        if !device.is_empty() {
            preferences.audio_output = Some(device.chars().take(MAX_AUDIO_NAME).collect());
        }
    }
    if let Some(pad) = table.get("gamepad").and_then(toml::Value::as_table) {
        if let (Some(uuid), Some(name)) = (
            pad.get("uuid").and_then(toml::Value::as_str),
            pad.get("name").and_then(toml::Value::as_str),
        ) {
            preferences.gamepad = GamepadPreference::from_hex(uuid, name);
        }
    }
    preferences
}

fn parse_volume(value: Option<&toml::Value>, default: f32) -> f32 {
    let Some(value) = value else {
        return default;
    };
    let number = match value {
        toml::Value::Float(value) => *value,
        toml::Value::Integer(value) => *value as f64,
        _ => return default,
    };
    if !number.is_finite() {
        return default;
    }
    (number as f32).clamp(config::MIN_MASTER_VOLUME, config::MAX_MASTER_VOLUME)
}

fn round_volume(value: f32) -> f64 {
    let clamped = value.clamp(config::MIN_MASTER_VOLUME, config::MAX_MASTER_VOLUME);
    ((clamped * 1000.0).round() / 1000.0) as f64
}

fn clean_name(name: &str) -> String {
    name.trim().chars().take(MAX_GAMEPAD_NAME).collect()
}

fn uuid_hex(uuid: &[u8; 16]) -> String {
    let mut text = String::with_capacity(32);
    for byte in uuid {
        use std::fmt::Write;
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn parse_uuid(text: &str) -> Option<[u8; 16]> {
    let text = text.trim();
    if text.len() != 32 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (index, chunk) in text.as_bytes().chunks_exact(2).enumerate() {
        let chunk = std::str::from_utf8(chunk).ok()?;
        bytes[index] = u8::from_str_radix(chunk, 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("crayon-prefs-{}-{name}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn defaults_are_stable() {
        let prefs = Preferences::default();
        assert_eq!(prefs.paper, PaperStyle::Subtle);
        assert_eq!(prefs.gamepad, None);
        assert_eq!(prefs.audio_output, None);
        assert_eq!(prefs.editor_text_size, EditorTextSize::Medium);
        assert_eq!(prefs.language, LanguagePreference::System);
        assert!(!prefs.background_windows);
        assert_eq!(prefs.music_volume, 1.0);
        assert_eq!(prefs.sfx_volume, 1.0);
    }

    #[test]
    fn preferences_round_trip_through_toml() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("preferences.toml");
        let prefs = Preferences {
            paper: PaperStyle::Parchment,
            gamepad: Some(
                GamepadPreference::from_hex(
                    "0123456789abcdef0123456789ABCDEF",
                    "  Xbox Controller  ",
                )
                .expect("valid pad"),
            ),
            audio_output: Some("Studio Display Speakers".into()),
            editor_text_size: EditorTextSize::Large,
            language: LanguagePreference::Code("fr_CA".into()),
            background_windows: true,
            music_volume: 0.55,
            sfx_volume: 0.25,
        };
        prefs.save_to(&path).expect("save");
        let (loaded, warning) = Preferences::load_from(&path);
        assert!(warning.is_none(), "{warning:?}");
        assert_eq!(loaded, prefs);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn invalid_values_fall_back_and_unknown_keys_are_ignored() {
        let dir = temp_dir("invalid");
        let path = dir.join("preferences.toml");
        std::fs::write(
            &path,
            r#"
            paper = "marble"
            editor_text_size = "huge"
            background_windows = "yes"
            music_volume = 4.0
            sfx_volume = nan
            audio_output = "   "
            extra = 42
            [gamepad]
            uuid = "not-a-uuid"
            name = "Pad"
            "#,
        )
        .expect("write");
        let (prefs, warning) = Preferences::load_from(&path);
        assert!(warning.is_none(), "{warning:?}");
        assert_eq!(prefs.paper, PaperStyle::Subtle);
        assert_eq!(prefs.editor_text_size, EditorTextSize::Medium);
        assert_eq!(prefs.language, LanguagePreference::System);
        assert!(!prefs.background_windows);
        assert_eq!(prefs.music_volume, 1.0);
        assert_eq!(prefs.sfx_volume, 1.0);
        assert_eq!(prefs.audio_output, None);
        assert_eq!(prefs.gamepad, None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn corrupt_files_report_a_warning_and_use_defaults() {
        let dir = temp_dir("corrupt");
        let path = dir.join("preferences.toml");
        std::fs::write(&path, "paper = [").expect("write");
        let (prefs, warning) = Preferences::load_from(&path);
        assert_eq!(prefs, Preferences::default());
        assert!(warning.is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn uuid_hex_round_trips() {
        let bytes = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let text = uuid_hex(&bytes);
        assert_eq!(text, "00112233445566778899aabbccddeeff");
        assert_eq!(parse_uuid(&text), Some(bytes));
        assert_eq!(parse_uuid("nope"), None);
        let pref = GamepadPreference::from_hex(&text, "Pad").expect("pad");
        assert_eq!(pref.uuid_bytes(), Some(bytes));
    }

    #[test]
    fn pad_resolution_prefers_uuid_then_name_then_first() {
        let one = GamepadPreference::from_bytes([1; 16], "One");
        let two = GamepadPreference::from_bytes([2; 16], "Two");
        let pads = [
            PadIdentity {
                uuid: [3; 16],
                name: "Three",
            },
            PadIdentity {
                uuid: [2; 16],
                name: "Two",
            },
        ];
        assert_eq!(resolve_pad(Some(&two), &pads), Some(1));
        assert_eq!(resolve_pad(Some(&one), &pads), Some(0));
        assert_eq!(resolve_pad(None, &pads), Some(0));
        assert_eq!(resolve_pad(Some(&two), &[]), None);
    }

    #[test]
    fn editor_text_sizes_scale_the_existing_defaults() {
        assert_eq!(EditorTextSize::Medium.code_size(), config::EDITOR_FONT_SIZE);
        assert_eq!(
            EditorTextSize::Medium.small_size(),
            config::EDITOR_SMALL_FONT_SIZE
        );
        assert!(EditorTextSize::Small.code_size() < EditorTextSize::Medium.code_size());
        assert!(EditorTextSize::Large.code_size() > EditorTextSize::Medium.code_size());
        for size in EditorTextSize::ALL {
            assert_eq!(EditorTextSize::from_key(size.key()), Some(size));
            assert!(!size.label().is_empty());
        }
    }

    #[test]
    fn paper_labels_and_keys_are_consistent() {
        assert_eq!(PaperStyle::Subtle.ui_label(), "Paper");
        for style in PaperStyle::ALL {
            assert_eq!(
                PaperStyle::from_preference_key(style.preference_key()),
                Some(style)
            );
        }
    }
}
