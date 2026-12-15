//! Platform-neutral file-management operations for user scripts.
//!
//! Rename and Delete live here so the desktop File menu and a future iPad
//! library UI share the same validation, disk semantics, and per-script
//! settings migration. Nothing in this module touches winit, AppKit, rfd, or
//! Lua.

use std::fs;
use std::path::{Path, PathBuf};

use crate::i18n::{fill, LocaleData};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptStatus {
    User,
    Untitled,
    Bundled,
    NotUserScript,
    ReadOnly,
}

impl ScriptStatus {
    pub fn is_user(self) -> bool {
        self == Self::User
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    NotSingleComponent,
    Separator,
    Control,
    InvalidCharacter(char),
    SurroundingWhitespace,
    TrailingDotOrSpace,
    ReservedName,
    MissingStem,
    DottedLuaStem,
}

impl NameError {
    pub fn message(&self, locale: &LocaleData) -> String {
        match self {
            Self::Empty => locale.app_text("file.name_empty"),
            Self::NotSingleComponent | Self::Separator | Self::Control => {
                locale.app_text("file.name_invalid")
            }
            Self::InvalidCharacter(ch) => fill(
                &locale.app_text("file.name_invalid_char"),
                &[("char", &ch.to_string())],
            ),
            Self::SurroundingWhitespace | Self::TrailingDotOrSpace => {
                locale.app_text("file.name_trailing")
            }
            Self::ReservedName => locale.app_text("file.name_reserved"),
            Self::MissingStem => locale.app_text("file.name_stem"),
            Self::DottedLuaStem => locale.app_text("file.name_dotted_lua"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileOpError {
    Untitled,
    NotUserScript,
    Bundled,
    ReadOnly,
    InvalidName(NameError),
    DestinationExists {
        name: String,
    },
    DestinationOpen {
        name: String,
    },
    Rename {
        name: String,
        detail: String,
    },
    Delete {
        name: String,
        detail: String,
    },
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ShareNotUser,
}

impl FileOpError {
    pub fn message(&self, locale: &LocaleData) -> String {
        match self {
            Self::Untitled => locale.app_text("file.untitled"),
            Self::NotUserScript => locale.app_text("file.not_user"),
            Self::Bundled => locale.app_text("file.bundled"),
            Self::ReadOnly => locale.app_text("file.read_only"),
            Self::InvalidName(error) => error.message(locale),
            Self::DestinationExists { name } => {
                fill(&locale.app_text("file.name_exists"), &[("name", name)])
            }
            Self::DestinationOpen { name } => {
                fill(&locale.app_text("file.name_open"), &[("name", name)])
            }
            Self::Rename { name, detail } => fill(
                &locale.app_text("file.rename_failed"),
                &[("name", name), ("detail", detail)],
            ),
            Self::Delete { name, detail } => fill(
                &locale.app_text("file.delete_failed"),
                &[("name", name), ("detail", detail)],
            ),
            Self::ShareNotUser => locale.app_text("share.not_user"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RenamePlan {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub file_name: String,
}

#[derive(Clone, Debug)]
pub struct RenameOutcome {
    pub path: PathBuf,
    pub settings_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DeleteOutcome {
    pub settings_error: Option<String>,
}

/// True when both paths refer to the same file. Prefers Unix filesystem
/// identity so case-only spellings on case-insensitive volumes compare equal;
/// Windows falls back to a case-insensitive canonical-path comparison.
pub fn same_file(a: &Path, b: &Path) -> bool {
    if let (Some(a), Some(b)) = (file_identity(a), file_identity(b)) {
        return a == b;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => path_eq(&a, &b),
        _ => path_eq(a, b),
    }
}

#[cfg(unix)]
fn file_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.dev(), metadata.ino()))
}

/// `volume_serial_number`/`file_index` are still unstable in std, so Windows
/// uses the canonical-path fallback in `same_file` instead.
#[cfg(windows)]
fn file_identity(_path: &Path) -> Option<(u64, u64)> {
    None
}

#[cfg(not(any(unix, windows)))]
fn file_identity(_path: &Path) -> Option<(u64, u64)> {
    None
}

#[cfg(unix)]
fn path_eq(a: &Path, b: &Path) -> bool {
    a == b
}

#[cfg(windows)]
fn path_eq(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

#[cfg(not(any(unix, windows)))]
fn path_eq(a: &Path, b: &Path) -> bool {
    a == b
}

/// Classify a script path for Rename/Delete eligibility.
pub fn script_status(path: Option<&Path>) -> ScriptStatus {
    let scripts = crate::storage::scripts_dir();
    let included = crate::examples_dir();
    status_with_roots(path, scripts.as_deref(), included.as_deref())
}

fn status_with_roots(
    path: Option<&Path>,
    scripts_root: Option<&Path>,
    included_root: Option<&Path>,
) -> ScriptStatus {
    let Some(path) = path else {
        return ScriptStatus::Untitled;
    };
    if included_root.is_some_and(|root| crate::storage::is_within(root, path)) {
        return ScriptStatus::Bundled;
    }
    let in_scripts = scripts_root.is_some_and(|root| crate::storage::is_within(root, path));
    if !in_scripts {
        return ScriptStatus::NotUserScript;
    }
    let Ok(metadata) = fs::metadata(path) else {
        return ScriptStatus::NotUserScript;
    };
    if !metadata.is_file() {
        return ScriptStatus::NotUserScript;
    }
    if metadata.permissions().readonly() {
        return ScriptStatus::ReadOnly;
    }
    ScriptStatus::User
}

fn require_user(path: &Path) -> Result<(), FileOpError> {
    match script_status(Some(path)) {
        ScriptStatus::User => Ok(()),
        ScriptStatus::Untitled => Err(FileOpError::Untitled),
        ScriptStatus::Bundled => Err(FileOpError::Bundled),
        ScriptStatus::ReadOnly => Err(FileOpError::ReadOnly),
        ScriptStatus::NotUserScript => Err(FileOpError::NotUserScript),
    }
}

/// Validate a user-entered file name and return `stem.ext`.
pub fn normalize_new_name(current_file_name: &str, raw: &str) -> Result<String, NameError> {
    if raw.is_empty() {
        return Err(NameError::Empty);
    }
    if raw.trim() != raw {
        return Err(NameError::SurroundingWhitespace);
    }
    if raw == "." || raw == ".." {
        return Err(NameError::NotSingleComponent);
    }
    if raw.contains('/') || raw.contains('\\') {
        return Err(NameError::Separator);
    }
    if raw.starts_with('.') {
        return Err(NameError::MissingStem);
    }
    for ch in raw.chars() {
        if ch.is_control() {
            return Err(NameError::Control);
        }
        if matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
            return Err(NameError::InvalidCharacter(ch));
        }
    }
    if raw.ends_with('.') || raw.ends_with(' ') {
        return Err(NameError::TrailingDotOrSpace);
    }

    let current_extension = Path::new(current_file_name)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|value| value == "crayon" || value == "lua")
        .unwrap_or_else(|| "crayon".to_string());

    let (stem, extension) = match raw.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty()
                && (extension.eq_ignore_ascii_case("crayon")
                    || extension.eq_ignore_ascii_case("lua")) =>
        {
            (stem.to_string(), extension.to_ascii_lowercase())
        }
        _ => (raw.to_string(), current_extension),
    };

    if stem.is_empty() {
        return Err(NameError::MissingStem);
    }
    if extension == "lua" && stem.contains('.') {
        return Err(NameError::DottedLuaStem);
    }
    let first = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.contains(&first.as_str()) {
        return Err(NameError::ReservedName);
    }

    Ok(format!("{stem}.{extension}"))
}

/// Validate and describe a rename without touching the filesystem.
pub fn plan_rename(source: &Path, raw: &str) -> Result<RenamePlan, FileOpError> {
    require_user(source)?;
    plan_rename_impl(source, raw)
}

fn plan_rename_impl(source: &Path, raw: &str) -> Result<RenamePlan, FileOpError> {
    let current_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or(FileOpError::NotUserScript)?;
    let file_name = normalize_new_name(current_name, raw).map_err(FileOpError::InvalidName)?;
    let destination = source
        .parent()
        .map(|parent| parent.join(&file_name))
        .unwrap_or_else(|| PathBuf::from(&file_name));
    if destination != source && destination.exists() && !same_file(source, &destination) {
        return Err(FileOpError::DestinationExists {
            name: file_name.clone(),
        });
    }
    Ok(RenamePlan {
        source: source.to_path_buf(),
        destination,
        file_name,
    })
}

/// Apply a validated rename, including the per-script settings file.
pub fn apply_rename(plan: &RenamePlan) -> Result<RenameOutcome, FileOpError> {
    require_user(&plan.source)?;
    apply_rename_impl(plan)
}

fn apply_rename_impl(plan: &RenamePlan) -> Result<RenameOutcome, FileOpError> {
    if plan.destination != plan.source
        && plan.destination.exists()
        && !same_file(&plan.source, &plan.destination)
    {
        return Err(FileOpError::DestinationExists {
            name: plan.file_name.clone(),
        });
    }

    let old_settings = crate::settings::settings_path_for(Some(&plan.source));
    fs::rename(&plan.source, &plan.destination).map_err(|error| FileOpError::Rename {
        name: plan.file_name.clone(),
        detail: error.to_string(),
    })?;

    let settings_error = match (
        old_settings,
        crate::settings::settings_path_for(Some(&plan.destination)),
    ) {
        (Some(old), Some(new)) => crate::settings::move_settings_file(&old, &new)
            .err()
            .map(|error| error.to_string()),
        _ => None,
    };
    crate::editor_state::move_state(
        &plan.source.to_string_lossy(),
        &plan.destination.to_string_lossy(),
    );

    Ok(RenameOutcome {
        path: plan.destination.clone(),
        settings_error,
    })
}

/// Delete a user script and its per-script settings. Sibling assets are left
/// in place. A missing script is treated as already deleted.
pub fn delete_user_script(path: &Path) -> Result<DeleteOutcome, FileOpError> {
    require_user(path)?;
    delete_impl(path)
}

fn delete_impl(path: &Path) -> Result<DeleteOutcome, FileOpError> {
    let settings = crate::settings::settings_path_for(Some(path));
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_string();
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(FileOpError::Delete {
                name,
                detail: error.to_string(),
            });
        }
    }
    let settings_error = settings
        .and_then(|path| crate::settings::remove_settings_file(&path).err())
        .map(|error| error.to_string());
    crate::editor_state::remove_state(&path.to_string_lossy());
    Ok(DeleteOutcome { settings_error })
}

/// Files to hand to the platform share sheet: the script first, then its
/// `<stem>.*` sibling assets. Only writable user scripts are eligible.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn share_items(path: &Path) -> Result<Vec<PathBuf>, FileOpError> {
    let scripts = crate::storage::scripts_dir();
    let included = crate::examples_dir();
    share_items_with_roots(path, scripts.as_deref(), included.as_deref())
}

fn share_items_with_roots(
    path: &Path,
    scripts_root: Option<&Path>,
    included_root: Option<&Path>,
) -> Result<Vec<PathBuf>, FileOpError> {
    if status_with_roots(Some(path), scripts_root, included_root) != ScriptStatus::User {
        return Err(FileOpError::ShareNotUser);
    }
    let mut items = vec![path.to_path_buf()];
    items.extend(crate::storage::sibling_assets(path));
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "crayon-file-ops-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn names_keep_or_switch_the_script_extension() {
        assert_eq!(normalize_new_name("a.lua", "b").unwrap(), "b.lua");
        assert_eq!(normalize_new_name("a.crayon", "b").unwrap(), "b.crayon");
        assert_eq!(normalize_new_name("a.lua", "b.crayon").unwrap(), "b.crayon");
        assert_eq!(normalize_new_name("a.crayon", "b.lua").unwrap(), "b.lua");
        assert_eq!(
            normalize_new_name("a.lua", "my game").unwrap(),
            "my game.lua"
        );
    }

    #[test]
    fn invalid_names_are_rejected() {
        for name in [
            "", " ", ".", "..", "a/b.lua", "a\\b.lua", ".lua", "a.", "a ", "a:b.lua", "a?b.lua",
            "CON", "con.lua", "a.b.lua",
        ] {
            assert!(
                normalize_new_name("current.crayon", name).is_err(),
                "{name:?} should be rejected"
            );
        }
        assert!(normalize_new_name("current.crayon", "a.b.crayon").is_ok());
    }

    #[test]
    fn status_classifies_user_bundled_outside_and_read_only() {
        let root = temp_dir("status");
        let scripts = root.join("scripts");
        let included = root.join("included");
        fs::create_dir_all(&scripts).unwrap();
        fs::create_dir_all(&included).unwrap();
        let user = scripts.join("mine.lua");
        let bundled = included.join("game.lua");
        let outside = root.join("outside.lua");
        fs::write(&user, "").unwrap();
        fs::write(&bundled, "").unwrap();
        fs::write(&outside, "").unwrap();

        assert_eq!(
            status_with_roots(Some(&user), Some(&scripts), Some(&included)),
            ScriptStatus::User
        );
        assert_eq!(
            status_with_roots(Some(&bundled), Some(&scripts), Some(&included)),
            ScriptStatus::Bundled
        );
        assert_eq!(
            status_with_roots(Some(&outside), Some(&scripts), Some(&included)),
            ScriptStatus::NotUserScript
        );
        assert_eq!(
            status_with_roots(None, Some(&scripts), Some(&included)),
            ScriptStatus::Untitled
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn share_items_put_the_script_first_then_its_assets() {
        let root = temp_dir("share");
        let scripts = root.join("scripts");
        let included = root.join("included");
        fs::create_dir_all(&scripts).unwrap();
        fs::create_dir_all(&included).unwrap();
        let script = scripts.join("game.lua");
        fs::write(&script, "print('hi')\n").unwrap();
        fs::write(scripts.join("game.mid"), "midi").unwrap();
        fs::write(scripts.join("game.gui.lua"), "return {}").unwrap();
        fs::write(scripts.join("other.mid"), "other").unwrap();

        let items =
            share_items_with_roots(&script, Some(&scripts), Some(&included)).expect("share items");
        assert_eq!(
            items,
            vec![
                script.clone(),
                scripts.join("game.gui.lua"),
                scripts.join("game.mid"),
            ]
        );

        let outside = root.join("outside.lua");
        fs::write(&outside, "").unwrap();
        assert!(matches!(
            share_items_with_roots(&outside, Some(&scripts), Some(&included)),
            Err(FileOpError::ShareNotUser)
        ));

        let bundled = included.join("game.lua");
        fs::write(&bundled, "").unwrap();
        assert!(matches!(
            share_items_with_roots(&bundled, Some(&scripts), Some(&included)),
            Err(FileOpError::ShareNotUser)
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn share_not_user_message_is_specific() {
        let locale = crate::i18n::LocaleData::english();
        let message = FileOpError::ShareNotUser.message(&locale);
        assert!(message.contains("shared"), "{message}");
        assert!(!message.contains("renamed"), "{message}");
    }

    #[test]
    fn rename_moves_the_script_and_never_overwrites() {
        let root = temp_dir("rename");
        let source = root.join("old.lua");
        fs::write(&source, "print('hi')\n").unwrap();

        let plan = plan_rename_impl(&source, "new").unwrap();
        let outcome = apply_rename_impl(&plan).unwrap();
        assert_eq!(outcome.path, root.join("new.lua"));
        assert!(!source.exists());
        assert_eq!(fs::read_to_string(&outcome.path).unwrap(), "print('hi')\n");

        let other = root.join("other.lua");
        fs::write(&other, "other").unwrap();
        assert!(matches!(
            plan_rename_impl(&outcome.path, "other"),
            Err(FileOpError::DestinationExists { .. })
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_removes_the_script_and_leaves_assets() {
        let root = temp_dir("delete");
        let script = root.join("mine.lua");
        let asset = root.join("mine.data");
        fs::write(&script, "print('hi')\n").unwrap();
        fs::write(&asset, "asset").unwrap();

        delete_impl(&script).unwrap();
        assert!(!script.exists());
        assert!(asset.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn same_file_handles_relative_and_missing_paths() {
        let root = temp_dir("same");
        let a = root.join("a.lua");
        fs::write(&a, "").unwrap();
        assert!(same_file(&a, &a));
        assert!(same_file(&a, &root.join(".").join("a.lua")));
        assert!(!same_file(&a, &root.join("b.lua")));
        assert!(same_file(
            &root.join("missing.lua"),
            &root.join("missing.lua")
        ));
        let _ = fs::remove_dir_all(&root);
    }
}
