//! Locale data, the embedded/user locale registry, and the active script
//! context.
//!
//! Two independent locales are in play:
//! - the **UI locale** for menus, Settings, editor chrome, dialogs and warnings;
//! - the **script vocabulary** declared by a `.crayon` file's leading
//!   `-- version` and `-- translate` comments.
//!
//! `.lua` recognizes only `-- version` and always uses English code words.
//! Custom `.crayon` scripts are transpiled back to the canonical English API,
//! so Lua never sees localized globals.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::lang_spec;

/// The kind of script currently executing. Used to decide which help reference
/// to show and to keep `.lua` English-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptKind {
    Crayon,
    Lua,
}

/// The saved app-language preference.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum LanguagePreference {
    #[default]
    System,
    Code(String),
}

impl LanguagePreference {
    pub fn key(&self) -> &str {
        match self {
            Self::System => "system",
            Self::Code(code) => code,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        let key = key.trim();
        if key.eq_ignore_ascii_case("system") {
            Some(Self::System)
        } else if key.is_empty() {
            None
        } else {
            Some(Self::Code(key.to_string()))
        }
    }
}

/// A Settings language-popup entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageChoice {
    /// `None` means System Default.
    pub code: Option<String>,
    pub name: String,
    pub available: bool,
}

impl LanguageChoice {
    pub fn system() -> Self {
        Self {
            code: None,
            name: "System Default".to_string(),
            available: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HelpTopic {
    pub text: String,
}

/// A parsed and validated locale.
#[derive(Clone, Debug)]
pub struct LocaleData {
    pub code: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub is_english: bool,

    /// Canonical -> localized and localized -> canonical.
    pub keyword_local: HashMap<String, String>,
    pub keyword_canonical: HashMap<String, String>,
    pub command_local: HashMap<String, String>,
    pub command_canonical: HashMap<String, String>,

    pub keys: HashMap<String, String>,
    pub buttons: HashMap<String, String>,
    pub axes: HashMap<String, String>,
    pub mouse: HashMap<String, String>,
    pub styles: HashMap<String, String>,

    /// Dotted keys, e.g. `menu.file`, `settings.title`.
    pub app: HashMap<String, String>,
    pub errors: HashMap<String, String>,
    pub types: HashMap<String, String>,

    pub help_flat: Option<String>,
    /// Keyed by canonical topic name.
    pub help_topics: HashMap<String, HelpTopic>,
    /// Any localized name/alias -> canonical topic.
    pub topic_lookup: HashMap<String, String>,

    pub starter: Option<String>,
}

impl LocaleData {
    pub fn english() -> Self {
        let mut keyword_local = HashMap::new();
        let mut keyword_canonical = HashMap::new();
        for word in lang_spec::KEYWORDS {
            keyword_local.insert((*word).to_string(), (*word).to_string());
            keyword_canonical.insert((*word).to_string(), (*word).to_string());
        }
        let mut command_local = HashMap::new();
        let mut command_canonical = HashMap::new();
        for word in lang_spec::FLAT_COMMANDS {
            command_local.insert((*word).to_string(), (*word).to_string());
            command_canonical.insert((*word).to_string(), (*word).to_string());
        }
        Self {
            code: "en".into(),
            name: "English".into(),
            aliases: vec!["en".into()],
            is_english: true,
            keyword_local,
            keyword_canonical,
            command_local,
            command_canonical,
            keys: HashMap::new(),
            buttons: HashMap::new(),
            axes: HashMap::new(),
            mouse: HashMap::new(),
            styles: HashMap::new(),
            app: HashMap::new(),
            errors: HashMap::new(),
            types: HashMap::new(),
            help_flat: None,
            help_topics: HashMap::new(),
            topic_lookup: HashMap::new(),
            starter: None,
        }
    }

    pub fn is_english(&self) -> bool {
        self.is_english
    }

    /// The localized spelling of a canonical keyword.
    pub fn localized_keyword<'a>(&'a self, canonical: &'a str) -> &'a str {
        self.keyword_local
            .get(canonical)
            .map(String::as_str)
            .unwrap_or(canonical)
    }

    /// The canonical keyword for a localized/canonical word.
    pub fn canonical_keyword(&self, word: &str) -> Option<&str> {
        if self.is_english {
            // A canonical keyword with a per-script custom spelling is not
            // itself accepted; the custom word is the script's spelling.
            if let Some(localized) = self.keyword_local.get(word) {
                if localized != word {
                    return None;
                }
            }
            if let Some(canonical) = self.keyword_canonical.get(word) {
                return Some(canonical);
            }
            return lang_spec::KEYWORDS
                .iter()
                .find(|candidate| **candidate == word)
                .copied();
        }
        self.keyword_canonical.get(word).map(String::as_str)
    }

    /// The localized spelling of a canonical primary command.
    pub fn localized_command<'a>(&'a self, canonical: &'a str) -> &'a str {
        self.command_local
            .get(canonical)
            .map(String::as_str)
            .unwrap_or(canonical)
    }

    /// The canonical command for a localized (or, in English, canonical) word.
    pub fn canonical_command(&self, word: &str) -> Option<&str> {
        if self.is_english {
            if let Some(localized) = self.command_local.get(word) {
                if localized != word {
                    return None;
                }
            }
            if let Some(canonical) = self.command_canonical.get(word) {
                return Some(canonical);
            }
            return lang_spec::FLAT_COMMANDS
                .iter()
                .find(|candidate| **candidate == word)
                .copied();
        }
        self.command_canonical.get(word).map(String::as_str)
    }

    /// The localized or custom spelling to suggest when `word` is a canonical
    /// English keyword with a different spelling. Returns `None` when the word
    /// is not a canonical keyword or has no different spelling.
    pub fn english_keyword_suggestion(&self, word: &str) -> Option<&str> {
        let localized = self.keyword_local.get(word)?;
        (localized != word).then_some(localized.as_str())
    }

    /// The localized or custom spelling to suggest when `word` is a canonical
    /// English primary command with a different spelling.
    pub fn english_command_suggestion(&self, word: &str) -> Option<&str> {
        let localized = self.command_local.get(word)?;
        (localized != word).then_some(localized.as_str())
    }

    /// True when a word is reserved as a keyword or flat command in this
    /// locale (localized names only in localized locales, plus canonical
    /// keywords in English).
    pub fn is_reserved(&self, word: &str) -> bool {
        if self.keyword_canonical.contains_key(word) || self.command_canonical.contains_key(word) {
            return true;
        }
        !self.is_english && (lang_spec::is_keyword(word) || lang_spec::is_flat_command(word))
    }

    pub fn value_lookup(&self, group: &str, word: &str) -> Option<&str> {
        let map = match group {
            "keys" => &self.keys,
            "buttons" => &self.buttons,
            "axes" => &self.axes,
            "mouse" => &self.mouse,
            "styles" => &self.styles,
            _ => return None,
        };
        map.get(&word.to_lowercase()).map(String::as_str)
    }

    pub fn key_name(&self, word: &str) -> String {
        self.value_lookup("keys", word).unwrap_or(word).to_string()
    }

    pub fn button_name(&self, word: &str) -> String {
        self.value_lookup("buttons", word)
            .unwrap_or(word)
            .to_string()
    }

    pub fn axis_name(&self, word: &str) -> String {
        self.value_lookup("axes", word).unwrap_or(word).to_string()
    }

    pub fn mouse_name(&self, word: &str) -> String {
        self.value_lookup("mouse", word).unwrap_or(word).to_string()
    }

    pub fn style_name(&self, word: &str) -> String {
        self.value_lookup("styles", word)
            .unwrap_or(word)
            .to_string()
    }

    /// An app/UI string. Falls back to the English catalog and then the key.
    pub fn app_text(&self, key: &str) -> String {
        self.app
            .get(key)
            .map(String::as_str)
            .or_else(|| english_text(key))
            .unwrap_or(key)
            .to_string()
    }

    /// An error/diagnostic template. Falls back to the English catalog.
    pub fn error_text(&self, key: &str) -> String {
        self.errors
            .get(key)
            .map(String::as_str)
            .or_else(|| english_error(key))
            .unwrap_or(key)
            .to_string()
    }

    pub fn error(&self, key: &str, args: &[(&str, &str)]) -> String {
        fill(&self.error_text(key), args)
    }

    pub fn type_text<'a>(&'a self, canonical: &'a str) -> &'a str {
        self.types
            .get(canonical)
            .map(String::as_str)
            .unwrap_or(canonical)
    }

    pub fn canonical_topic<'a>(&'a self, topic: &'a str) -> Option<&'a str> {
        if self.help_topics.contains_key(topic) {
            return Some(topic);
        }
        self.topic_lookup.get(topic).map(String::as_str)
    }
}

/// Replace `{name}` placeholders.
pub fn fill(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub key: String,
    pub args: Vec<(String, String)>,
}

impl Diagnostic {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.args.push((name.into(), value.into()));
        self
    }

    pub fn render(&self, locale: &LocaleData) -> String {
        let args: Vec<(&str, &str)> = self
            .args
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        locale.error(&self.key, &args)
    }
}

/// A validated locale registry: embedded English + `fr` plus optional user
/// files from `~/Library/Application Support/Crayon/locales`.
pub struct LocaleRegistry {
    locales: Vec<Arc<LocaleData>>,
    by_code: HashMap<String, usize>,
    by_alias: HashMap<String, usize>,
    english: usize,
    pub warnings: Vec<Diagnostic>,
}

impl LocaleRegistry {
    /// Embedded locales only. Used by tests and by pure transpilation when no
    /// app registry was constructed.
    pub fn embedded() -> &'static LocaleRegistry {
        static REGISTRY: OnceLock<LocaleRegistry> = OnceLock::new();
        REGISTRY.get_or_init(|| LocaleRegistry::load(None))
    }

    /// Load embedded locales and, when provided, user overrides/additions.
    pub fn load(user_dir: Option<&Path>) -> Self {
        let english = Arc::new(LocaleData::english());
        let mut warnings = Vec::new();
        let mut raw: Vec<RawLocale> = Vec::new();

        const EMBEDDED: &[(&str, &str)] = &[
            ("en", include_str!("../assets/locales/en.toml")),
            ("fr", include_str!("../assets/locales/fr.toml")),
            ("es", include_str!("../assets/locales/es.toml")),
            ("it", include_str!("../assets/locales/it.toml")),
            ("de", include_str!("../assets/locales/de.toml")),
            ("ru", include_str!("../assets/locales/ru.toml")),
            ("nl", include_str!("../assets/locales/nl.toml")),
            ("pt", include_str!("../assets/locales/pt.toml")),
            ("nb", include_str!("../assets/locales/nb.toml")),
            ("sv", include_str!("../assets/locales/sv.toml")),
            ("da", include_str!("../assets/locales/da.toml")),
            ("fi", include_str!("../assets/locales/fi.toml")),
            ("zh", include_str!("../assets/locales/zh.toml")),
            ("ja", include_str!("../assets/locales/ja.toml")),
            ("ko", include_str!("../assets/locales/ko.toml")),
        ];
        for (code, source) in EMBEDDED {
            let origin = format!("embedded {code}");
            match parse_locale(source, &origin) {
                Ok(table) => raw.push(RawLocale {
                    table,
                    origin,
                    allow_incomplete: false,
                }),
                Err(diag) => warnings.push(diag),
            }
        }

        if let Some(dir) = user_dir {
            let mut additions = Vec::new();
            for (origin, table) in read_user_locales(dir, &mut warnings) {
                let norm = table
                    .get("code")
                    .and_then(toml::Value::as_str)
                    .map(normalize_code)
                    .unwrap_or(None);
                // Merge over an embedded locale of the same code, but keep the
                // original as a fallback if the override does not validate.
                let existing = norm.as_deref().and_then(|code| {
                    raw.iter().find(|existing| {
                        existing
                            .table
                            .get("code")
                            .and_then(toml::Value::as_str)
                            .and_then(normalize_code)
                            .as_deref()
                            == Some(code)
                    })
                });
                if let Some(existing) = existing {
                    let mut merged_table = existing.table.clone();
                    merge_tables(&mut merged_table, &table);
                    additions.push(RawLocale {
                        table: merged_table,
                        origin,
                        allow_incomplete: false,
                    });
                } else {
                    raw.push(RawLocale {
                        table,
                        origin,
                        allow_incomplete: false,
                    });
                }
            }
            raw.extend(additions);
        }

        let mut locales = vec![english];
        // English first; if a user file overrides English, merge it in.
        for source in raw {
            match materialize(&source, &mut warnings) {
                Some(locale) => locales.push(Arc::new(locale)),
                None => continue,
            }
        }

        // Deduplicate by code: the last one (user override appended later) wins.
        let mut by_code: HashMap<String, usize> = HashMap::new();
        let mut deduped: Vec<Arc<LocaleData>> = Vec::new();
        for locale in locales {
            let norm = normalize_code(&locale.code).unwrap_or_else(|| locale.code.clone());
            if let Some(&index) = by_code.get(&norm) {
                deduped[index] = locale;
            } else {
                by_code.insert(norm, deduped.len());
                deduped.push(locale);
            }
        }
        let english_index = by_code.get("en").copied().unwrap_or(0);

        let mut by_alias = HashMap::new();
        for (index, locale) in deduped.iter().enumerate() {
            for alias in &locale.aliases {
                if let Some(norm) = normalize_code(alias) {
                    by_alias.entry(norm).or_insert(index);
                }
            }
        }

        Self {
            locales: deduped,
            by_code,
            by_alias,
            english: english_index,
            warnings,
        }
    }

    pub fn english(&self) -> Arc<LocaleData> {
        self.locales[self.english].clone()
    }

    pub fn resolve(&self, tag: &str) -> Option<Arc<LocaleData>> {
        let norm = normalize_code(tag)?;
        if let Some(&index) = self.by_code.get(&norm) {
            return Some(self.locales[index].clone());
        }
        if let Some(&index) = self.by_alias.get(&norm) {
            return Some(self.locales[index].clone());
        }
        // Language-prefix fallback: fr-FR -> fr when that is the only fr.
        let prefix = norm.split('_').next().unwrap_or(&norm);
        let mut found: Option<Arc<LocaleData>> = None;
        for locale in &self.locales {
            if let Some(code) = normalize_code(&locale.code) {
                if code == prefix || code.starts_with(&format!("{prefix}_")) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(locale.clone());
                }
            }
        }
        found
    }

    pub fn choices(&self, current: &LanguagePreference) -> Vec<LanguageChoice> {
        let mut choices = vec![LanguageChoice::system()];
        let mut codes: HashSet<String> = HashSet::new();
        for locale in &self.locales {
            let norm = normalize_code(&locale.code).unwrap_or_else(|| locale.code.clone());
            if !codes.insert(norm) {
                continue;
            }
            choices.push(LanguageChoice {
                code: Some(locale.code.clone()),
                name: locale.name.clone(),
                available: true,
            });
        }
        if let LanguagePreference::Code(saved) = current {
            let norm = normalize_code(saved).unwrap_or_else(|| saved.clone());
            if !codes.contains(&norm) && norm != "en" {
                choices.push(LanguageChoice {
                    code: Some(saved.clone()),
                    name: format!("{saved} (Unavailable)"),
                    available: false,
                });
            }
        }
        choices
    }
}

/// Resolve the UI language: CLI override > preference > system > English.
pub fn resolve_ui_locale(
    cli: Option<&str>,
    preference: &LanguagePreference,
    registry: &LocaleRegistry,
) -> (Arc<LocaleData>, Vec<Diagnostic>) {
    let mut warnings = Vec::new();
    if let Some(tag) = cli {
        if let Some(locale) = registry.resolve(tag) {
            return (locale, warnings);
        }
        warnings.push(Diagnostic::new("app.unknown_locale").arg("code", tag.to_string()));
    }
    match preference {
        LanguagePreference::System => {
            if let Some(tag) = system_language_tag() {
                if let Some(locale) = registry.resolve(&tag) {
                    return (locale, warnings);
                }
            }
        }
        LanguagePreference::Code(code) => {
            if let Some(locale) = registry.resolve(code) {
                return (locale, warnings);
            }
            warnings.push(Diagnostic::new("app.unknown_locale").arg("code", code.clone()));
        }
    }
    (registry.english(), warnings)
}

/// Normalize a language tag to `fr_ca` form.
pub fn normalize_code(tag: &str) -> Option<String> {
    let mut tag = tag.trim();
    if tag.is_empty() {
        return None;
    }
    // Strip encoding/posix modifiers: fr.UTF-8, sr_RS@latin.
    if let Some((before, _)) = tag.split_once('@') {
        tag = before;
    }
    if let Some((before, _)) = tag.split_once('.') {
        tag = before;
    }
    let mut out = String::with_capacity(tag.len());
    for ch in tag.chars() {
        if ch == '-' {
            out.push('_');
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else {
            return None;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(target_os = "macos")]
pub fn system_language_tag() -> Option<String> {
    use objc2_foundation::NSLocale;
    let languages = NSLocale::preferredLanguages();
    if let Some(first) = languages.iter().next() {
        return Some(first.to_string());
    }
    let locale = NSLocale::currentLocale();
    let code = locale.languageCode().to_string();
    (!code.is_empty()).then_some(code)
}

#[cfg(target_os = "windows")]
pub fn system_language_tag() -> Option<String> {
    // Windows sets no LANG/LC_*; ask the OS for its UI language instead.
    // `GetUserDefaultLocaleName` returns a BCP-47 tag like "en-US", which
    // `LocaleRegistry::resolve` already maps to a supported code.
    unsafe {
        use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
        let mut buf = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH
        let len = GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 {
            let name = String::from_utf16_lossy(&buf[..len as usize - 1]);
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    env_language_tag()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn system_language_tag() -> Option<String> {
    env_language_tag()
}

#[cfg(not(target_os = "macos"))]
fn env_language_tag() -> Option<String> {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

// ── Active script context ────────────────────────────────────────────────

#[derive(Clone)]
struct ScriptContext {
    locale: Arc<LocaleData>,
    kind: ScriptKind,
    version: u32,
}

thread_local! {
    static SCRIPT_CONTEXT: RefCell<Option<ScriptContext>> = const { RefCell::new(None) };
}

pub struct ScriptGuard {
    previous: Option<ScriptContext>,
}

impl Drop for ScriptGuard {
    fn drop(&mut self) {
        SCRIPT_CONTEXT.with(|context| {
            *context.borrow_mut() = self.previous.take();
        });
    }
}

pub fn enter_script(locale: Arc<LocaleData>, kind: ScriptKind, version: u32) -> ScriptGuard {
    let previous = SCRIPT_CONTEXT.with(|context| {
        context.borrow_mut().replace(ScriptContext {
            locale,
            kind,
            version,
        })
    });
    ScriptGuard { previous }
}

pub fn script_locale() -> Arc<LocaleData> {
    SCRIPT_CONTEXT.with(|context| {
        context
            .borrow()
            .as_ref()
            .map(|context| context.locale.clone())
            .unwrap_or_else(|| LocaleRegistry::embedded().english())
    })
}

pub fn script_kind() -> ScriptKind {
    SCRIPT_CONTEXT.with(|context| {
        context
            .borrow()
            .as_ref()
            .map(|context| context.kind)
            .unwrap_or(ScriptKind::Crayon)
    })
}

pub fn script_version() -> u32 {
    SCRIPT_CONTEXT.with(|context| {
        context
            .borrow()
            .as_ref()
            .map(|context| context.version)
            .unwrap_or(lang_spec::DEFAULT_API_VERSION)
    })
}

// ── Embedded/user locale parsing ─────────────────────────────────────────

struct RawLocale {
    table: toml::Table,
    origin: String,
    allow_incomplete: bool,
}

fn parse_locale(source: &str, origin: &str) -> Result<toml::Table, Diagnostic> {
    toml::from_str::<toml::Table>(source).map_err(|error| {
        Diagnostic::new("locale.parse")
            .arg("origin", origin.to_string())
            .arg("detail", error.to_string())
    })
}

fn read_user_locales(dir: &Path, warnings: &mut Vec<Diagnostic>) -> Vec<(String, toml::Table)> {
    let mut files: Vec<PathBuf> = Vec::new();
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("toml") {
                    files.push(path);
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            warnings.push(
                Diagnostic::new("locale.read")
                    .arg("origin", dir.display().to_string())
                    .arg("detail", error.to_string()),
            );
            return Vec::new();
        }
    }
    files.sort();
    files.truncate(32);
    let mut out = Vec::new();
    for path in files {
        let origin = path.display().to_string();
        match std::fs::read_to_string(&path) {
            Ok(source) if source.len() <= 512 * 1024 => match parse_locale(&source, &origin) {
                Ok(mut table) => {
                    if !table.contains_key("code") {
                        if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                            table.insert("code".to_string(), toml::Value::String(stem.to_string()));
                        }
                    }
                    out.push((origin, table));
                }
                Err(diag) => warnings.push(diag),
            },
            Ok(_) => warnings.push(Diagnostic::new("locale.too_large").arg("origin", origin)),
            Err(error) => warnings.push(
                Diagnostic::new("locale.read")
                    .arg("origin", origin)
                    .arg("detail", error.to_string()),
            ),
        }
    }
    out
}

fn merge_tables(base: &mut toml::Table, overlay: &toml::Table) {
    for (key, value) in overlay {
        match (base.get_mut(key), value) {
            (Some(toml::Value::Table(base_table)), toml::Value::Table(overlay_table)) => {
                merge_tables(base_table, overlay_table);
            }
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

fn table_string(table: &toml::Table, key: &str) -> Option<String> {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn table_table<'a>(table: &'a toml::Table, key: &str) -> Option<&'a toml::Table> {
    table.get(key).and_then(toml::Value::as_table)
}

fn string_map(table: Option<&toml::Table>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Some(table) = table {
        for (key, value) in table {
            if let Some(text) = value.as_str() {
                out.insert(key.clone(), text.to_string());
            }
        }
    }
    out
}

fn flatten(prefix: &str, table: &toml::Table, out: &mut HashMap<String, String>) {
    for (key, value) in table {
        let full = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            toml::Value::Table(table) => flatten(&full, table, out),
            toml::Value::String(text) => {
                out.insert(full, text.clone());
            }
            _ => {}
        }
    }
}

pub(crate) fn valid_alias(word: &str) -> bool {
    if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    if word.contains("--") || word.contains('.') || word.contains('\\') {
        return false;
    }
    !word.chars().any(|ch| {
        ch.is_whitespace()
            || matches!(
                ch,
                '"' | '\''
                    | '='
                    | '+'
                    | '*'
                    | '/'
                    | '%'
                    | '^'
                    | '<'
                    | '>'
                    | '('
                    | ')'
                    | ','
                    | '['
                    | ']'
                    | '{'
                    | '}'
            )
    })
}

fn canonical_value_valid(group: &str, canonical: &str) -> bool {
    let list = match group {
        "keys" => lang_spec::KEY_NAMES,
        "buttons" => lang_spec::GAMEPAD_BUTTONS,
        "axes" => lang_spec::GAMEPAD_AXES,
        "mouse" => lang_spec::MOUSE_BUTTONS,
        "styles" => lang_spec::TEXT_STYLES,
        _ => return false,
    };
    list.contains(&canonical)
}

fn materialize(source: &RawLocale, warnings: &mut Vec<Diagnostic>) -> Option<LocaleData> {
    let table = &source.table;
    let code = table_string(table, "code")?;
    let normalized = normalize_code(&code)?;
    let name = table_string(table, "name").unwrap_or_else(|| code.clone());
    let is_english = normalized == "en";
    let mut aliases: Vec<String> = table
        .get("aliases")
        .and_then(toml::Value::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(toml::Value::as_str)
                .filter_map(normalize_code)
                .collect()
        })
        .unwrap_or_default();
    aliases.push(normalized.clone());

    let keyword_table = table_table(table, "keywords");
    let command_table = table_table(table, "commands");
    let mut keyword_local = HashMap::new();
    let mut keyword_canonical = HashMap::new();
    let mut command_local = HashMap::new();
    let mut command_canonical = HashMap::new();

    for canonical in lang_spec::KEYWORDS {
        let localized = keyword_table
            .and_then(|table| table.get(*canonical))
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .unwrap_or(canonical);
        if !is_english
            && keyword_table
                .and_then(|table| table.get(*canonical))
                .and_then(toml::Value::as_str)
                .map(str::trim)
                .filter(|word| !word.is_empty())
                .is_none()
            && !source.allow_incomplete
        {
            warnings.push(
                Diagnostic::new("locale.incomplete")
                    .arg("origin", source.origin.clone())
                    .arg("missing", (*canonical).to_string()),
            );
            return None;
        }
        if !valid_alias(localized) {
            warnings.push(
                Diagnostic::new("locale.bad_alias")
                    .arg("origin", source.origin.clone())
                    .arg("word", localized.to_string()),
            );
            return None;
        }
        keyword_local.insert((*canonical).to_string(), localized.to_string());
        if keyword_canonical
            .insert(localized.to_string(), (*canonical).to_string())
            .is_some()
        {
            warnings.push(
                Diagnostic::new("locale.duplicate")
                    .arg("origin", source.origin.clone())
                    .arg("word", localized.to_string()),
            );
            return None;
        }
    }

    for canonical in lang_spec::PRIMARY_COMMANDS {
        let localized = command_table
            .and_then(|table| table.get(*canonical))
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .unwrap_or(canonical);
        if !is_english
            && command_table
                .and_then(|table| table.get(*canonical))
                .and_then(toml::Value::as_str)
                .map(str::trim)
                .filter(|word| !word.is_empty())
                .is_none()
            && !source.allow_incomplete
        {
            warnings.push(
                Diagnostic::new("locale.incomplete")
                    .arg("origin", source.origin.clone())
                    .arg("missing", (*canonical).to_string()),
            );
            return None;
        }
        if !valid_alias(localized) {
            warnings.push(
                Diagnostic::new("locale.bad_alias")
                    .arg("origin", source.origin.clone())
                    .arg("word", localized.to_string()),
            );
            return None;
        }
        command_local.insert((*canonical).to_string(), localized.to_string());
        if command_canonical
            .insert(localized.to_string(), (*canonical).to_string())
            .is_some()
        {
            warnings.push(
                Diagnostic::new("locale.duplicate")
                    .arg("origin", source.origin.clone())
                    .arg("word", localized.to_string()),
            );
            return None;
        }
    }

    // A localized word must not collide with a different canonical name or
    // with the other vocabulary class.
    for (localized, canonical) in &keyword_canonical {
        if let Some(other) = command_canonical.get(localized) {
            warnings.push(
                Diagnostic::new("locale.collision")
                    .arg("origin", source.origin.clone())
                    .arg("word", localized.clone())
                    .arg("first", canonical.clone())
                    .arg("second", other.clone()),
            );
            return None;
        }
        if lang_spec::is_keyword(localized) && localized != canonical {
            warnings.push(
                Diagnostic::new("locale.collision")
                    .arg("origin", source.origin.clone())
                    .arg("word", localized.clone()),
            );
            return None;
        }
    }
    for (localized, canonical) in &command_canonical {
        if lang_spec::is_flat_command(localized) && localized != canonical {
            warnings.push(
                Diagnostic::new("locale.collision")
                    .arg("origin", source.origin.clone())
                    .arg("word", localized.clone()),
            );
            return None;
        }
    }

    let values_table = table_table(table, "values");
    let mut read_values = |group: &str| -> HashMap<String, String> {
        string_map(values_table.and_then(|table| table_table(table, group)))
            .into_iter()
            .filter_map(|(key, canonical)| {
                let key = key.trim().to_lowercase();
                if !valid_alias(&key) {
                    warnings.push(
                        Diagnostic::new("locale.bad_value")
                            .arg("origin", source.origin.clone())
                            .arg("word", key.clone()),
                    );
                    return None;
                }
                if keyword_canonical.contains_key(&key)
                    || command_canonical.contains_key(&key)
                    || lang_spec::is_keyword(&key)
                    || lang_spec::is_flat_command(&key)
                {
                    warnings.push(
                        Diagnostic::new("locale.value_collision")
                            .arg("origin", source.origin.clone())
                            .arg("word", key.clone()),
                    );
                    return None;
                }
                if !canonical_value_valid(group, &canonical) {
                    warnings.push(
                        Diagnostic::new("locale.bad_value")
                            .arg("origin", source.origin.clone())
                            .arg("word", canonical.clone()),
                    );
                    return None;
                }
                Some((key, canonical))
            })
            .collect()
    };
    let keys = read_values("keys");
    let buttons = read_values("buttons");
    let axes = read_values("axes");
    let mouse = read_values("mouse");
    let styles = read_values("styles");

    let mut app = HashMap::new();
    if let Some(app_table) = table_table(table, "app") {
        flatten("", app_table, &mut app);
    }
    let mut errors = HashMap::new();
    if let Some(errors_table) = table_table(table, "errors") {
        flatten("", errors_table, &mut errors);
    }
    let types = string_map(table_table(table, "types"));

    let help_table = table_table(table, "help");
    let help_flat = help_table.and_then(|table| table_string(table, "flat"));
    let mut help_topics = HashMap::new();
    let mut topic_lookup = HashMap::new();
    if let Some(topics) = help_table.and_then(|table| table_table(table, "topics")) {
        for (canonical, value) in topics {
            let Some(topic) = value.as_table() else {
                continue;
            };
            let name = table_string(topic, "name").unwrap_or_else(|| canonical.clone());
            let aliases: Vec<String> = topic
                .get("aliases")
                .and_then(toml::Value::as_array)
                .map(|array| {
                    array
                        .iter()
                        .filter_map(toml::Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let text = table_string(topic, "text").unwrap_or_default();
            topic_lookup.insert(canonical.clone(), canonical.clone());
            topic_lookup.insert(name.clone(), canonical.clone());
            for alias in &aliases {
                topic_lookup.insert(alias.clone(), canonical.clone());
            }
            help_topics.insert(canonical.clone(), HelpTopic { text });
        }
    }

    let starter = table
        .get("starter")
        .and_then(toml::Value::as_table)
        .and_then(|table| table_string(table, "crayon"));

    Some(LocaleData {
        code,
        name,
        aliases,
        is_english,
        keyword_local,
        keyword_canonical,
        command_local,
        command_canonical,
        keys,
        buttons,
        axes,
        mouse,
        styles,
        app,
        errors,
        types,
        help_flat,
        help_topics,
        topic_lookup,
        starter,
    })
}

// ── English app/error defaults ───────────────────────────────────────────

pub fn english_text(key: &str) -> Option<&'static str> {
    Some(match key {
        "menu.file" => "File",
        "menu.new_crayon" => "New Crayon",
        "menu.new_lua" => "New Lua",
        "menu.new_crapp" => "New Project…",
        "menu.open" => "Open…",
        "menu.import_cram" => "Import Cram…",
        "menu.import_files" => "Import Files…",
        "menu.export_cram" => "Export Cram…",
        "menu.save" => "Save",
        "menu.save_as" => "Save As…",
        "menu.share" => "Share…",
        "menu.rename" => "Rename…",
        "menu.delete" => "Delete…",
        "menu.close_window" => "Close Window",
        "menu.quit" => "Quit",
        "menu.about" => "About {app}",
        "menu.settings" => "Settings…",
        "menu.hide" => "Hide {app}",
        "menu.hide_others" => "Hide Others",
        "menu.show_all" => "Show All",
        "menu.quit_app" => "Quit {app}",
        "menu.help" => "Help",
        "menu.manual" => "Crayon Manual",
        "menu.reference" => "Lua API Reference",
        "menu.telemetry" => "Telemetry",
        "menu.games" => "Games",
        "menu.tutorial" => "Tutorial",
        "menu.edit" => "Edit",
        "menu.select_all" => "Select All",
        "menu.find" => "Find…",
        "menu.replace" => "Replace…",
        "menu.show_hide" => "Show/Hide",
        "menu.insert" => "Insert",
        "menu.color_picker" => "Color Picker…",
        "menu.color_by_name" => "Color by Name…",
        "menu.language" => "Language",
        "menu.graphics" => "Graphics",
        "menu.sound" => "Sound",
        "menu.animation" => "Animation",
        "menu.others" => "Others",
        "dialogs.filter_crapp" => "Crayon Application",
        "crapp.window_title" => "Crayon Application",
        "crapp.project" => "Project",
        "crapp.details" => "Details",
        "crapp.new_folder" => "New Folder",
        "crapp.import_files" => "Import Files…",
        "crapp.rename" => "Rename…",
        "crapp.delete" => "Delete",
        "crapp.set_entry" => "Set as Entry",
        "crapp.set_icon" => "Set as Icon",
        "crapp.move" => "Move…",
        "crapp.choose" => "Choose…",
        "crapp.clear" => "Clear",
        "crapp.save" => "Save",
        "crapp.cancel" => "Cancel",
        "crapp.dont_save" => "Don't Save",
        "crapp.api_version" => "API version",
        "crapp.id" => "Identifier",
        "crapp.name" => "Name",
        "crapp.version" => "Version",
        "crapp.description" => "Description",
        "crapp.license" => "License",
        "crapp.tags" => "Tags",
        "crapp.authors" => "Authors",
        "crapp.add_author" => "Add Author",
        "crapp.entry" => "Entry file",
        "crapp.icon" => "Icon",
        "crapp.created" => "Created",
        "crapp.modified" => "Modified",
        "crapp.localization" => "Localization",
        "crapp.add_localization" => "Add Localization",
        "crapp.remove_localization" => "Remove Localization",
        "crapp.locale" => "Locale",
        "crapp.add_language_entry" => "Add Language Entry",
        "crapp.remove" => "Remove",
        "crapp.unknown_identifier" => "Unknown identifier",
        "crapp.host_pins" => "The host pins this value.",
        "crapp.editor_maintains" => "The editor maintains this value.",
        "crapp.help_id" => "A stable identifier such as com.example.game.",
        "crapp.help_name" => "The name players see.",
        "crapp.help_version" => "The application version, such as 1.0.0.",
        "crapp.help_description" => "A short sentence about the application.",
        "crapp.help_license" => "Optional license text.",
        "crapp.help_tags" => "Optional words that describe the application.",
        "crapp.help_authors" => "People who made the application.",
        "crapp.help_entry" => "The file that starts the application.",
        "crapp.help_icon" => "An image shown for the application.",
        "crapp.choose_entry" => "Choose Entry File",
        "crapp.choose_icon" => "Choose Icon",
        "crapp.new_folder_prompt" => "Folder name",
        "crapp.rename_prompt" => "New name",
        "crapp.delete_title" => "Delete Entry",
        "crapp.delete_message" => "Delete '{path}'?",
        "crapp.clear_reference" => "Clear Reference and Delete",
        "crapp.status_unreferenced" => "{count} unreferenced file(s)",
        "crapp.files" => "Files",
        "crapp.new_file" => "New File",
        "crapp.import_description" => "Imported from {name}.cram.",
        "crapp.details_hint" => "Tab moves · Enter edits · Esc runs the project",
        "crapp.read_only_hint" => "This bundled project is read-only. Use Edit to make a copy.",
        "crapp.read_failed" => "Could not read '{path}': {detail}",
        "crapp.clear_reference_message" => "'{path}' is used by the application. Clear it and delete the file?",
        "picker.title" => "Color Picker",
        "picker.color_by_name" => "Color by Name",
        "picker.search" => "Search",
        "picker.insert" => "Insert",
        "picker.cancel" => "Cancel",
        "settings.title" => "Settings",
        "settings.language" => "Language",
        "settings.system_default" => "System Default",
        "settings.paper" => "Paper",
        "settings.paper_subtle" => "Paper",
        "settings.paper_parchment" => "Parchment",
        "settings.paper_none" => "Plain white",
        "settings.gamepad" => "Gamepad",
        "settings.any_gamepad" => "Any Gamepad",
        "settings.unavailable" => "Unavailable",
        "settings.audio_output" => "Audio Output",
        "settings.system_audio" => "System Default",
        "settings.editor_text_size" => "Editor Text Size",
        "settings.text_small" => "Small",
        "settings.text_medium" => "Medium",
        "settings.text_large" => "Large",
        "settings.background" => "Keep running when unfocused",
        "settings.music" => "Music",
        "settings.sound_effects" => "Sound Effects",
        "settings.footnote" => "Changes save automatically.",
        "editor.untitled" => "untitled.{ext}",
        "editor.header" => "Ln {line}, Col {col}      ESC  flip & run",
        "editor.header_folded" => "Header — {count} lines",
        "editor.empty_hint" => "Type your program, then press ESC to flip the page and run it.",
        "editor.saved" => "saved {path}",
        "editor.save_failed" => "could not save '{path}': {detail}",
        "editor.no_path" => "this script has no file yet; save it with Save As",
        "find.placeholder" => "Type to find",
        "find.hint" => "Enter next · Esc close",
        "find.no_matches" => "No matches",
        "find.count" => "{current} of {total}",
        "find.replace_placeholder" => "Replace with",
        "find.replace" => "Replace",
        "find.replace_all" => "Replace All",
        "find.replace_hint" => "Enter replace · Tab find · Esc close",
        "editor.rename_hint" => "Enter rename · Esc cancel",
        "editor.renamed" => "renamed {old} to {new}",
        "dialogs.delete_title" => "Delete Script",
        "dialogs.delete_text" => {
            "Delete “{name}” and its associated files? This cannot be undone."
        }
        "dialogs.delete_unsaved_text" => {
            "Delete “{name}” and its associated files? Unsaved changes will be lost. This cannot be undone."
        }
        "dialogs.share_save_text" => "Save changes to {name} before sharing?",
        "sandbox.folder_title" => "Let Crayon read {dir}?",
        "sandbox.folder_denied" => {
            "Crayon cannot read {dir}. Grant access to this folder to load the script’s modules and assets."
        }
        "file.untitled" => "This script has no file yet.",
        "file.not_user" => "Only scripts in the Crayon folder can be renamed or deleted.",
        "file.bundled" => "Bundled scripts are read-only; save a copy first.",
        "file.read_only" => "This script is read-only.",
        "file.name_empty" => "Enter a file name.",
        "file.name_invalid" => "That file name is not valid.",
        "file.name_invalid_char" => "A file name cannot contain “{char}”.",
        "file.name_reserved" => "That name is reserved on Windows.",
        "file.name_trailing" => "A file name cannot end with a dot or space.",
        "file.name_stem" => "Enter a name before the extension.",
        "file.name_dotted_lua" => "A .lua name cannot contain dots before the extension.",
        "file.name_exists" => "“{name}” already exists.",
        "file.name_open" => "“{name}” is already open in another window.",
        "file.rename_failed" => "Could not rename “{name}”: {detail}",
        "file.delete_failed" => "Could not delete “{name}”: {detail}",
        "file.settings_warning" => "Could not update the script’s settings: {detail}",
        "file.assets_warning" => "Could not delete some associated files: {detail}",
        "share.not_user" => "Only writable scripts in the Crayon folder can be shared.",
        "share.failed" => "Could not share the script: {detail}",
        "welcome.subtitle" => "Draw pictures with code.",
        "welcome.play" => "Play",
        "welcome.no_games" => "No games found",
        "welcome.your_scripts" => "Your scripts",
        "welcome.included" => "Included",
        "welcome.no_scripts" => "No scripts yet",
        "welcome.copy_hint" => "Editing an included script saves a copy you can change.",
        "welcome.copy_failed" => "Could not copy '{path}': {detail}",
        "welcome.open_in_finder" => "Open in Finder",
        "welcome.open_folder" => "Open Folder",
        "welcome.open_failed" => "Could not open the folder: {detail}",
        "welcome.projects" => "List of Projects",
        "welcome.project_details" => "Project details",
        "welcome.your_projects" => "My projects",
        "welcome.bundled_projects" => "Included projects",
        "welcome.learn" => "Learn",
        "welcome.no_projects" => "No projects yet. Press New Project to make one!",
        "welcome.details_hint" => "Pick a project to see what it is.",
        "welcome.read_only" => "Included · read-only",
        "welcome.edit" => "Edit",
        "welcome.project_subtitle" => "My project",
        "welcome.included_subtitle" => "Included · read-only",
        "welcome.tutorial_subtitle" => "Learn Crayon step by step",
        "welcome.manual_subtitle" => "The Crayon guide",
        "welcome.manual_description" => "Read the Crayon manual and API reference.",
        "dialogs.unsaved_title" => "Unsaved changes",
        "dialogs.unsaved_text" => "Save changes to {name}?",
        "dialogs.save_title" => "Save the script",
        "dialogs.filter_crayon" => "Crayon script",
        "dialogs.filter_lua" => "Lua script",
        "dialogs.open_title" => "Open a Crayon script",
        "dialogs.open_filter" => "Crayon and Lua scripts",
        "dialogs.export_cram_title" => "Export as Cram",
        "dialogs.import_cram_title" => "Import a Cram project",
        "dialogs.filter_cram" => "Cram project",
        "dialogs.export_save_text" => "Save changes to {name} before exporting?",
        "cram.io" => "Could not read or write the Cram file: {detail}",
        "cram.not_zip" => "That file is not a valid Cram project: {detail}",
        "cram.invalid_name" => "The Cram project contains an unsafe file name: “{name}”.",
        "cram.duplicate" => "The Cram project contains two files named “{name}”.",
        "cram.too_many" => "The Cram project contains too many files.",
        "cram.too_large" => "The Cram project is too large.",
        "cram.unsupported_compression" => {
            "“{name}” uses an unsupported compression method."
        }
        "cram.symlink" => "The Cram project contains a link, which is not allowed: “{name}”.",
        "cram.comment_too_large" => "The Cram description is too long.",
        "cram.no_entry" => "The Cram project has no script.",
        "cram.ambiguous_entry" => "The Cram project has more than one possible main script.",
        "cram.asset_outside" => {
            "“{name}” does not start with the main script’s name “{stem}.”."
        }
        "cram.export_not_user" => {
            "Only writable scripts in the Crayon folder can be exported."
        }
        "cram.export_failed" => "Could not export the Cram project: {detail}",
        "cram.import_failed" => "Could not import the Cram project: {detail}",
        "cram.destination_source" => "The Cram file cannot replace the script it exports.",
        "cram.collision_title" => "Files already exist",
        "cram.collision_text" => {
            "These files already exist in the Crayon folder:\n\n{names}\n\nYes: replace them.\nNo: keep both (the imported project is renamed).\nCancel: do nothing."
        }
        "cram.collision_open" => {
            "Some of these files are open in another window, so they cannot be replaced:\n\n{names}\n\nKeep both (rename the imported project) or cancel."
        }
        "cram.rewrite_title" => "Update references?",
        "cram.rewrite_text" => {
            "The imported project was renamed to avoid the conflict. Update the file names referenced in its scripts?"
        }
        "cram.imported" => "Imported {name}.",
        "cram.imported_renamed" => "Imported {name} as {new_name}.",
        "cram.exported" => "Exported {name} ({count} files).",
        "cram.more" => "… and {count} more",
        "dialogs.audio_title" => "Audio Output",
        "dialogs.audio_missing" => {
            "Audio device '{name}' is unavailable; using the system default."
        }
        "warnings.read_failed" => "Could not read script '{path}': {detail}",
        "warnings.busy" => "(busy drawing — wait or close window)",
        "warnings.input_cancelled" => "(input cancelled)",
        "warnings.nothing_to_cancel" => "(nothing to cancel)",
        "warnings.audio_unavailable" => {
            "audio device '{requested}' is unavailable; using '{actual}'"
        }
        _ => return None,
    })
}

pub fn english_error(key: &str) -> Option<&'static str> {
    Some(match key {
        "app.unknown_locale" => "unknown language '{code}'; using English",
        "preferences.no_home" => "preferences: no home directory; using defaults",
        "preferences.read" => "preferences: could not read '{path}': {detail}",
        "preferences.nested" => "preferences: '{path}' is nested too deeply",
        "preferences.parse" => "preferences: could not parse '{path}': {detail}",
        "locale.parse" => "could not parse locale file '{origin}': {detail}",
        "locale.read" => "could not read locale '{origin}': {detail}",
        "locale.too_large" => "locale file '{origin}' is too large",
        "locale.incomplete" => "locale '{origin}' is missing script word '{missing}'",
        "locale.bad_alias" => "locale '{origin}' has an invalid word '{word}'",
        "locale.bad_value" => "locale '{origin}' has an invalid value '{word}'",
        "locale.duplicate" => "locale '{origin}' repeats the word '{word}'",
        "locale.collision" => "locale '{origin}' reuses the word '{word}'",
        "locale.value_collision" => {
            "locale '{origin}' uses reserved word '{word}' as an argument value"
        }
        "transpile.malformed_version" => "invalid version directive (expected: -- version 1)",
        "transpile.unknown_version" => {
            "unsupported API version '{version}'; supported: {supported}"
        }
        "transpile.malformed_translate" => {
            "invalid translate directive (expected: -- translate fullcircle cercleplein)"
        }
        "transpile.unknown_translate" => {
            "unknown word '{word}' in translate directive; did you mean '{suggestion}'?"
        }
        "transpile.unknown_translate_word" => "unknown word '{word}' in translate directive",
        "transpile.bad_translate_word" => "invalid custom word '{word}' in translate directive",
        "transpile.translate_duplicate" => "translation for '{canonical}' is already defined",
        "transpile.translate_collision" => "'{word}' is already used by '{other}' in this script",
        "transpile.locale_removed" => {
            "-- locale has been removed; use -- version 1 and -- translate lines instead"
        }
        "transpile.unknown_version_command" => "'{word}' is not available in API version {version}",
        "transpile.english_keyword" => {
            "English keyword '{word}' is not allowed here; use '{suggestion}'"
        }
        "transpile.english_command" => {
            "English command '{word}' is not allowed here; use '{suggestion}'"
        }
        "transpile.unknown_word" => "unknown word '{word}'; did you mean '{suggestion}'?",
        "transpile.english_alias" => {
            "English command '{word}' is not available in this language; use '{suggestion}'"
        }
        "transpile.reserved_variable" => "'{word}' is reserved and cannot be a variable name",
        "transpile.dotted_word" => {
            "objects are not available ('{word}' is a string); write this feature in Lua"
        }
        "format.syntax" => "Syntax error: {message}",
        "format.bad_argument" => "argument {pos}",
        "format.bad_argument_named" => "argument {pos} ({param})",
        "format.expected" => "expected a {expected}, got {got}",
        "format.missing" => "is missing (expected a {expected})",
        "format.must_be" => "must be a {expected}, got {got}",
        "format.conversion" => "expected a {expected}, got {got}",
        "script.timeout" => {
            "Script stopped: it ran for more than {seconds} seconds without yielding. Add flip() inside long loops, or make the script finish sooner."
        }
        "help.lua_only" => "'{topic}' is Lua-only. try 'help' for the flat .crayon API.",
        "help.missing" => "no help for '{topic}'. try 'help'.",
        "api.option.number" => "option '{key}' must be a number (got {got})",
        "api.option.bool" => "option '{key}' must be a boolean (got {got})",
        "api.option.string" => "option '{key}' must be a string (got {got})",
        "api.arg.number_missing" => "argument {pos} ({name}) is missing (expected a number)",
        "api.arg.number" => "argument {pos} ({name}) must be a number (got {got})",
        "api.arg.whole_missing" => "argument {pos} ({name}) is missing (expected a whole number)",
        "api.arg.whole" => "argument {pos} ({name}) must be a whole number (got {got})",
        "api.arg.string" => "argument {pos} ({name}) must be a string (got {got})",
        "api.arg.finite" => "argument ({name}) must be a finite number between -1e9 and 1e9",
        "api.color.unknown" => "unknown color '{name}' (use an X11 name or #RGB/#RRGGBB)",
        "api.cursor.unknown" => {
            "unknown cursor '{name}' (use default, pointer, text, crosshair, move, wait, progress, help, notallowed, grab, grabbing, ewresize, nsresize, neswresize, nwseresize, colresize, rowresize, allresize, or none)"
        }
        "api.color.hex" => "invalid hex color '{value}' (use #RGB or #RRGGBB)",
        "api.polygon.pairs" => "expected x,y pairs but got {count} numbers",
        "api.polygon.min" => "needs at least 3 points as x,y pairs (6 numbers), got {count}",
        "api.text.missing" => "text is missing",
        "api.text.type" => "text must be a string, number, or boolean (got {got})",
        "api.text.too_long" => "text is too long (limit {limit} characters per call)",
        "api.text.style_unknown" => {
            "unknown text style '{value}' (use words like bold, italic, underline)"
        }
        "api.text.attributes" => "attributes must be a table or a style keyword string",
        "api.color.type" => "color must be an X11 name or #RGB/#RRGGBB string (got {got})",
        "api.menu.handle" => {
            "handle must be an integer returned by menu.add, menu.submenu, or menu.item (got {got})"
        }
        "setting.nested" => "value is nested too deeply",
        "setting.finite" => "numbers must be finite (got {n})",
        "setting.utf8" => "strings must be valid UTF-8",
        "setting.nil" => "nil is only allowed as the whole value (to remove a key)",
        "setting.values" => "values must be booleans, numbers, strings, tables, or nil (got {got})",
        "setting.cycles" => "tables cannot contain cycles",
        "setting.array_nil" => "arrays cannot contain nil",
        "setting.keys" => "table keys must be strings or a 1..n sequence (got {got})",
        "setting.too_many" => {
            "too many arguments (use setting(), setting(key), or setting(key, value))"
        }
        "setting.key_utf8" => "key must be valid UTF-8",
        "setting.key_missing" => "key is missing (use setting(key) or setting(key, value))",
        "setting.key_type" => "key must be a string (got {got})",
        "api.savepng.write" => "cannot write '{path}': {detail}",
        "api.savepng.saved" => "saved {path}",
        "api.canvas.too_large" => "width and height must be at most {limit} (got {width}x{height})",
        "api.drawtext.missing" => "text is missing (use drawtext(text, attributes?, color?))",
        "api.drawtext.too_many" => "too many arguments (use drawtext(text, attributes?, color?))",
        "api.path.string" => "path must be a string (got {got})",
        "api.music.loop_bool" => "argument 1 (enabled) must be a boolean (got {got})",
        "api.sound.value" => "expected a sound id or file path (got {got})",
        "api.playnote.frequency" => "frequency must be greater than 0 (got {n})",
        "api.playnote.missing" => {
            "note is missing (use a note name like \"C4\" or a frequency in Hz)"
        }
        "api.playnote.type" => "note must be a name or frequency (got {got})",
        "api.playnote.range" => "note '{name}' is out of range",
        "api.playnote.envelope" => {
            "envelope {name} must be a finite number of seconds of 0 or more (got {n})"
        }
        "api.playnote.envelope_version" => {
            "note envelopes (attack and release) require API version 2"
        }
        "audio.open" => "cannot open {what} '{path}': {detail}",
        "audio.not_regular" => "cannot open {what} '{path}': not a regular file",
        "audio.too_large" => "{what} '{path}' is too large (limit {limit} bytes)",
        "audio.read" => "cannot read {what} '{path}': {detail}",
        "audio.decode_panic" => "cannot decode sound '{label}': decoder panicked",
        "audio.decode" => "cannot decode sound '{label}': {detail}",
        "audio.invalid_music_panic" => "invalid music file '{path}': parser panicked",
        "audio.invalid_music" => "invalid music file '{path}': {detail}",
        "audio.no_soundfont" => "no soundfont loaded",
        "audio.no_music" => "no music loaded; call music.load(path) first",
        "audio.sink" => "audio sink error: {detail}",
        "audio.cannot_play" => "cannot play this music file",
        "audio.unknown_sound" => "unknown sound id {id}",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_language_tags() {
        assert_eq!(normalize_code("fr-CA").as_deref(), Some("fr_ca"));
        assert_eq!(normalize_code("de_DE.UTF-8").as_deref(), Some("de_de"));
        assert_eq!(normalize_code("sr_RS@latin").as_deref(), Some("sr_rs"));
        assert_eq!(normalize_code(""), None);
    }

    #[test]
    fn embedded_registry_has_english_and_french() {
        let registry = LocaleRegistry::embedded();
        let english = registry.resolve("en").expect("english");
        assert!(english.is_english());
        let french = registry.resolve("fr-CA").expect("french");
        assert_eq!(french.code, "fr");
        assert_eq!(french.localized_keyword("if"), "si");
        assert_eq!(french.localized_command("pen"), "crayon");
        assert_eq!(french.canonical_command("crayon"), Some("pen"));
    }

    #[test]
    fn language_prefix_falls_back() {
        let registry = LocaleRegistry::embedded();
        assert_eq!(registry.resolve("fr-FR").unwrap().code, "fr");
    }

    #[test]
    fn fill_replaces_named_placeholders() {
        assert_eq!(
            fill("Ligne {line}, Col {col}", &[("line", "2"), ("col", "9")]),
            "Ligne 2, Col 9"
        );
    }

    #[test]
    fn english_locale_round_trips_vocabulary() {
        let english = LocaleData::english();
        assert_eq!(english.canonical_keyword("if"), Some("if"));
        assert_eq!(english.canonical_command("pen"), Some("pen"));
        assert_eq!(english.canonical_command("plot"), Some("plot"));
        assert!(english.english_keyword_suggestion("if").is_none());
    }

    #[test]
    fn embedded_french_has_app_help_and_values() {
        let registry = LocaleRegistry::embedded();
        let french = registry.resolve("fr").expect("french");
        assert_eq!(french.app_text("settings.title"), "Réglages");
        assert!(french
            .help_flat
            .as_deref()
            .is_some_and(|text| text.contains("DESSIN")));
        assert!(french.canonical_topic("cercle").is_some());
        assert_eq!(french.key_name("espace"), "space");
        assert_eq!(french.style_name("gras"), "bold");
        assert_eq!(french.localized_keyword("end"), "fin");
        assert_eq!(french.localized_command("cursor"), "curseur");
        assert_eq!(french.canonical_command("curseur"), Some("cursor"));
    }

    #[test]
    fn user_overrides_merge_over_embedded_locale() {
        let dir = std::env::temp_dir().join(format!("crayon-locale-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(
            dir.join("fr.toml"),
            r#"
code = "fr"
name = "Français"
[app.menu]
file = "Dossier"
"#,
        )
        .expect("write");
        let registry = LocaleRegistry::load(Some(&dir));
        let french = registry.resolve("fr").expect("french");
        assert_eq!(french.app_text("menu.file"), "Dossier");
        assert_eq!(french.localized_keyword("if"), "si");
        assert_eq!(french.localized_command("pen"), "crayon");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn incomplete_new_locales_are_rejected() {
        let dir = std::env::temp_dir().join(format!("crayon-locale-bad-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(
            dir.join("xx.toml"),
            r#"
code = "xx"
name = "Test"
[app.menu]
file = "Dossier"
"#,
        )
        .expect("write");
        let registry = LocaleRegistry::load(Some(&dir));
        assert!(registry.resolve("xx").is_none());
        assert!(!registry.warnings.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn user_override_can_omit_code_and_use_the_file_name() {
        let dir = std::env::temp_dir().join(format!("crayon-locale-stem-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(dir.join("fr.toml"), "[app.menu]\nfile = \"Dossier\"\n").expect("write");
        let registry = LocaleRegistry::load(Some(&dir));
        let french = registry.resolve("fr").expect("french");
        assert_eq!(french.app_text("menu.file"), "Dossier");
        assert_eq!(french.localized_keyword("if"), "si");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn all_embedded_locales_are_complete() {
        let registry = LocaleRegistry::embedded();
        assert!(registry.warnings.is_empty(), "{:?}", registry.warnings);
        for code in [
            "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).unwrap_or_else(|| panic!("{code}"));
            assert!(locale.help_flat.is_some(), "{code}");
            assert!(locale.starter.is_some(), "{code}");
            assert!(!locale.localized_command("pen").is_empty(), "{code}");
            assert!(!locale.app_text("settings.title").is_empty(), "{code}");
        }
    }

    #[test]
    fn new_locales_cover_the_same_catalog_keys_as_french() {
        let registry = LocaleRegistry::embedded();
        let french = registry.resolve("fr").expect("french");
        for code in [
            "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).expect("locale");
            for key in french.app.keys() {
                assert!(locale.app.contains_key(key), "{code} missing app key {key}");
            }
            for key in french.errors.keys() {
                assert!(
                    locale.errors.contains_key(key),
                    "{code} missing error key {key}"
                );
            }
            for key in french.types.keys() {
                assert!(
                    locale.types.contains_key(key),
                    "{code} missing type key {key}"
                );
            }
        }
    }

    #[test]
    fn new_locale_argument_words_map_to_canonical_values() {
        let registry = LocaleRegistry::embedded();
        let cases = [
            ("es", "espacio", "izquierda", "negrita"),
            ("it", "spazio", "sinistra", "grassetto"),
            ("de", "leertaste", "links", "fett"),
            ("ru", "пробел", "влево", "жирный"),
            ("nl", "spatie", "links", "vet"),
            ("pt", "espaço", "esquerda", "negrito"),
            ("nb", "mellomrom", "venstre", "fet"),
            ("sv", "mellanslag", "vänster", "fet"),
            ("da", "mellemrum", "venstre", "fed"),
            ("fi", "väli", "vasen", "lihavoitu"),
            ("zh", "空格", "左", "粗体"),
            ("ja", "スペース", "ひだり", "ふとじ"),
            ("ko", "스페이스", "왼쪽", "굵게"),
        ];
        for (code, space, left, bold) in cases {
            let locale = registry.resolve(code).expect("locale");
            assert_eq!(locale.key_name(space), "space", "{code}");
            assert_eq!(locale.button_name(left), "left", "{code}");
            assert_eq!(locale.style_name(bold), "bold", "{code}");
        }
    }

    #[test]
    fn embedded_russian_vocabulary() {
        let registry = LocaleRegistry::embedded();
        let russian = registry.resolve("ru").expect("russian");
        assert_eq!(russian.code, "ru");
        assert_eq!(russian.name, "Русский");
        assert_eq!(russian.localized_keyword("if"), "если");
        assert_eq!(russian.localized_keyword("elseif"), "иначеесли");
        assert_eq!(russian.canonical_command("круг"), Some("circle"));
        assert_eq!(
            russian.localized_command("fullrectangle"),
            "залитьпрямоугольник"
        );
        assert_eq!(russian.localized_command("drawtext"), "написатьтекст");
        assert_eq!(russian.app_text("settings.title"), "Настройки");
        assert_eq!(russian.app_text("menu.insert"), "Вставка");
        assert_eq!(russian.canonical_topic("линия"), Some("line"));
        assert_eq!(russian.canonical_topic("прямая"), Some("line"));
        assert!(russian
            .help_flat
            .as_deref()
            .is_some_and(|text| text.contains("написатьтекст")));
        assert!(russian.starter.is_some());
    }

    #[test]
    fn localized_vocabulary_has_no_underscores() {
        let registry = LocaleRegistry::embedded();
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).expect(code);
            for word in locale.keyword_local.values() {
                assert!(!word.contains('_'), "{code} keyword {word}");
            }
            for word in locale.command_local.values() {
                assert!(!word.contains('_'), "{code} command {word}");
            }
            for map in [
                &locale.keys,
                &locale.buttons,
                &locale.axes,
                &locale.mouse,
                &locale.styles,
            ] {
                for word in map.keys() {
                    assert!(!word.contains('_'), "{code} value word {word}");
                }
            }
            for word in locale.topic_lookup.keys() {
                assert!(!word.contains('_'), "{code} topic word {word}");
            }
        }
    }

    #[test]
    fn renamed_command_keys_exist_in_every_locale() {
        let registry = LocaleRegistry::embedded();
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).expect(code);
            for word in [
                "flipon",
                "flipoff",
                "floodfill",
                "savepng",
                "mousedown",
                "mouseclick",
            ] {
                assert!(
                    locale.command_local.contains_key(word),
                    "{code} is missing command key {word}"
                );
            }
            for old in [
                "flip_on",
                "flip_off",
                "flood_fill",
                "save_png",
                "mouse_down",
                "mouse_click",
            ] {
                assert!(
                    !locale.command_local.contains_key(old),
                    "{code} still has old command key {old}"
                );
            }
        }
    }

    #[test]
    fn new_locales_are_in_language_choices_and_resolve_aliases() {
        let registry = LocaleRegistry::embedded();
        let choices = registry.choices(&LanguagePreference::System);
        let cases = [
            ("nl", "nl-BE"),
            ("pt", "pt-BR"),
            ("nb", "no"),
            ("sv", "sv-SE"),
            ("da", "da-DK"),
            ("fi", "fi-FI"),
            ("zh", "zh-Hans-CN"),
            ("ja", "ja-JP"),
            ("ko", "ko-KR"),
        ];
        for (code, alias) in cases {
            assert!(
                choices
                    .iter()
                    .any(|choice| choice.code.as_deref() == Some(code)),
                "{code} missing from language choices"
            );
            assert_eq!(
                registry.resolve(alias).map(|locale| locale.code.clone()),
                Some(code.to_string()),
                "{alias} should resolve to {code}"
            );
        }
    }

    #[test]
    fn russian_is_in_language_choices() {
        let registry = LocaleRegistry::embedded();
        let choices = registry.choices(&LanguagePreference::System);
        assert!(choices
            .iter()
            .any(|choice| choice.code.as_deref() == Some("ru") && choice.name == "Русский"));
    }

    #[test]
    fn embedded_cjk_vocabularies() {
        let registry = LocaleRegistry::embedded();
        let zh = registry.resolve("zh").expect("chinese");
        assert_eq!(zh.name, "简体中文");
        assert_eq!(zh.localized_keyword("loop"), "循环");
        assert_eq!(zh.localized_command("circle"), "圆");
        assert_eq!(zh.key_name("空格"), "space");
        assert_eq!(zh.button_name("左"), "left");
        assert_eq!(zh.style_name("粗体"), "bold");

        let ja = registry.resolve("ja").expect("japanese");
        assert_eq!(ja.name, "日本語");
        assert_eq!(ja.localized_keyword("if"), "もし");
        assert_eq!(ja.localized_command("fullcircle"), "ぬりえん");
        assert_eq!(ja.key_name("スペース"), "space");

        let ko = registry.resolve("ko").expect("korean");
        assert_eq!(ko.name, "한국어");
        assert_eq!(ko.localized_keyword("repeat"), "다시");
        assert_eq!(ko.localized_command("drawtext"), "글쓰기");
        assert_eq!(ko.style_name("굵게"), "bold");
    }

    fn placeholders(text: &str) -> std::collections::BTreeSet<String> {
        let mut out = std::collections::BTreeSet::new();
        let mut rest = text;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('}') else {
                break;
            };
            out.insert(after[..end].to_string());
            rest = &after[end + 1..];
        }
        out
    }

    #[test]
    fn localized_help_topics_resolve_by_command_name() {
        let registry = LocaleRegistry::embedded();
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).expect("locale");
            for topic in [
                "line",
                "circle",
                "ellipse",
                "fullellipse",
                "dot",
                "pen",
                "drawtext",
                "key",
                "cursor",
            ] {
                let word = locale.localized_command(topic);
                assert_eq!(
                    locale.canonical_topic(word),
                    Some(topic),
                    "{code}: topic {topic} does not resolve from {word}"
                );
            }
        }
    }

    #[test]
    fn localized_starters_transpile() {
        let registry = LocaleRegistry::embedded();
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).expect("locale");
            let source = crate::editor::new_file_source(crate::editor::Language::Crayon, &locale);
            assert!(
                source.contains("-- translate line "),
                "{code} starter is missing the full vocabulary"
            );
            if code == "es" {
                assert!(
                    source.contains("-- translate and tambien"),
                    "spanish starter is missing and -> tambien"
                );
            }
            if code == "pt" {
                assert!(source.contains("-- translate left esquerda"));
                assert!(source.contains("-- translate left esquerdo"));
            }
            if code == "ru" {
                assert!(source.contains("-- translate left влево"));
                assert!(source.contains("-- translate left левая"));
            }
            crate::crayon_lang::transpile(&source, registry, None).unwrap_or_else(|error| {
                panic!("{code} starter does not transpile: {}", error.message)
            });
        }
    }

    #[test]
    fn localized_error_and_app_templates_preserve_french_placeholders() {
        let registry = LocaleRegistry::embedded();
        let french = registry.resolve("fr").expect("french");
        for code in [
            "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).expect("locale");
            for (key, french_text) in &french.errors {
                let text = locale
                    .errors
                    .get(key)
                    .unwrap_or_else(|| panic!("{code} {key}"));
                assert_eq!(
                    placeholders(text),
                    placeholders(french_text),
                    "{code} {key}"
                );
            }
            for (key, french_text) in &french.app {
                let text = locale
                    .app
                    .get(key)
                    .unwrap_or_else(|| panic!("{code} {key}"));
                assert_eq!(
                    placeholders(text),
                    placeholders(french_text),
                    "{code} {key}"
                );
            }
        }
    }

    #[test]
    fn localized_code_words_are_nfc_and_lowercase() {
        use unicode_normalization::UnicodeNormalization;

        let registry = LocaleRegistry::embedded();
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = registry.resolve(code).expect("locale");
            let words = locale
                .keyword_local
                .values()
                .chain(locale.command_local.values());
            for word in words {
                let nfc: String = word.nfc().collect();
                assert_eq!(&nfc, word, "{code}: not NFC");
                assert_eq!(word, &word.to_lowercase(), "{code}: not lowercase");
            }
            for word in locale
                .keys
                .keys()
                .chain(locale.buttons.keys())
                .chain(locale.axes.keys())
                .chain(locale.mouse.keys())
                .chain(locale.styles.keys())
                .chain(locale.topic_lookup.keys())
            {
                let nfc: String = word.nfc().collect();
                assert_eq!(&nfc, word, "{code}: not NFC");
            }
        }
    }

    #[test]
    fn localized_value_keys_are_lowercase_in_raw_toml() {
        const FILES: &[(&str, &str)] = &[
            ("fr", include_str!("../assets/locales/fr.toml")),
            ("es", include_str!("../assets/locales/es.toml")),
            ("it", include_str!("../assets/locales/it.toml")),
            ("de", include_str!("../assets/locales/de.toml")),
            ("ru", include_str!("../assets/locales/ru.toml")),
            ("nl", include_str!("../assets/locales/nl.toml")),
            ("pt", include_str!("../assets/locales/pt.toml")),
            ("nb", include_str!("../assets/locales/nb.toml")),
            ("sv", include_str!("../assets/locales/sv.toml")),
            ("da", include_str!("../assets/locales/da.toml")),
            ("fi", include_str!("../assets/locales/fi.toml")),
            ("zh", include_str!("../assets/locales/zh.toml")),
            ("ja", include_str!("../assets/locales/ja.toml")),
            ("ko", include_str!("../assets/locales/ko.toml")),
        ];
        for (code, source) in FILES {
            let mut in_values = false;
            for line in source.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    in_values = line.starts_with("[values.");
                    continue;
                }
                if !in_values || !line.contains('=') {
                    continue;
                }
                let key = line
                    .split('=')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_matches('"');
                assert_eq!(key, key.to_lowercase(), "{code}: {key}");
            }
        }
    }
}
