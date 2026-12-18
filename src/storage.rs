//! Sandbox-safe storage locations for app data and user scripts.
//!
//! App data lives in the platform's private application-data folder:
//!
//! - macOS/iOS: `~/Library/Application Support/Crayon` (inside the app
//!   container when sandboxed).
//! - Windows: `%APPDATA%\Crayon`.
//! - Linux/BSD: `$XDG_DATA_HOME/crayon` or `~/.local/share/crayon`.
//!
//! New scripts are created in `Documents/Crayon`, which is the app's container
//! Documents folder on macOS when sandboxed and on iOS.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// A script the user can open from the welcome screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserScript {
    pub label: String,
    pub path: String,
}

/// A `.crapp` project in `Documents/Crayon`, shown by the welcome screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserProject {
    pub label: String,
    pub path: String,
    pub description: String,
    pub version: String,
    pub authors: Vec<String>,
    pub tags: Vec<String>,
    pub entry: String,
    pub modified: String,
    pub size: u64,
}

/// How to install an application file that may already exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppInstallMode {
    Replace,
    KeepBoth,
}

/// The user's home directory, which is the app container root when sandboxed.
pub(crate) fn home_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    var("HOME")
        .map(PathBuf::from)
        .or_else(|| var("USERPROFILE").map(PathBuf::from))
        .or_else(|| {
            let drive = var("HOMEDRIVE")?;
            let path = var("HOMEPATH")?;
            let mut home = PathBuf::from(drive);
            home.push(path);
            Some(home)
        })
}

/// The global preferences file name.
pub const PREFERENCES_FILE: &str = "preferences.toml";

/// The app's private data directory (preferences, settings, locales).
pub fn app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        home_dir().map(|home| {
            home.join("Library")
                .join("Application Support")
                .join("Crayon")
        })
    }
    #[cfg(target_os = "windows")]
    {
        let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        var("APPDATA")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|home| home.join("AppData").join("Roaming")))
            .map(|dir| dir.join("Crayon"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|home| home.join(".local").join("share")))
            .map(|dir| dir.join("crayon"))
    }
}

/// Per-script settings files.
pub fn settings_dir() -> Option<PathBuf> {
    app_data_dir().map(|dir| dir.join("settings"))
}

/// User locale overrides.
pub fn locales_dir() -> Option<PathBuf> {
    app_data_dir().map(|dir| dir.join("locales"))
}

/// The global preferences file.
pub fn preferences_path() -> Option<PathBuf> {
    app_data_dir().map(|dir| dir.join(PREFERENCES_FILE))
}

/// The user's Documents folder (the container's Documents when sandboxed).
pub fn documents_dir() -> Option<PathBuf> {
    home_dir().map(|home| home.join("Documents"))
}

/// The folder for user-authored Crayon scripts.
pub fn scripts_dir() -> Option<PathBuf> {
    documents_dir().map(|dir| dir.join("Crayon"))
}

/// Create `Documents/Crayon` and return it.
pub fn ensure_scripts_dir() -> Result<PathBuf, String> {
    let dir = scripts_dir().ok_or_else(|| "no Documents folder is available".to_string())?;
    fs::create_dir_all(&dir)
        .map_err(|error| format!("cannot create '{}': {error}", dir.display()))?;
    Ok(dir)
}

/// Create the user scripts folder if needed and show it in the platform's file
/// manager (Finder, Explorer, or the desktop's folder handler).
pub fn open_scripts_dir() -> Result<(), String> {
    let dir = ensure_scripts_dir()?;
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";
    #[cfg(not(any(unix, windows)))]
    let program = "open";
    std::process::Command::new(program)
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("cannot open '{}': {error}", dir.display()))
}

/// Create a new unique script in `Documents/Crayon`, write `source`, and
/// return its path. Existing files are never overwritten.
pub fn create_default_script(
    language: crate::editor::Language,
    source: &str,
) -> Result<PathBuf, String> {
    let dir = ensure_scripts_dir()?;
    create_unique_script(&dir, language.extension(), source)
}

/// Create a new unique `.crapp` application in `Documents/Crayon` with the
/// caller-supplied archive bytes. Existing files are never overwritten.
pub fn create_unique_application(bytes: &[u8]) -> Result<PathBuf, String> {
    create_unique_application_named(bytes, "untitled")
}

/// Create a new unique `<stem>.crapp` application in `Documents/Crayon`.
pub fn create_unique_application_named(bytes: &[u8], stem: &str) -> Result<PathBuf, String> {
    let dir = ensure_scripts_dir()?;
    install_application(bytes, stem, &dir, AppInstallMode::KeepBoth)
}

/// Write `<stem>.crapp` into `dir`, replacing it or reserving a unique name.
pub fn install_application(
    bytes: &[u8],
    stem: &str,
    dir: &Path,
    mode: AppInstallMode,
) -> Result<PathBuf, String> {
    fs::create_dir_all(dir)
        .map_err(|error| format!("cannot create '{}': {error}", dir.display()))?;
    let stem = if stem.trim().is_empty() {
        "untitled"
    } else {
        stem
    };
    let path = match mode {
        AppInstallMode::Replace => dir.join(format!("{stem}.crapp")),
        AppInstallMode::KeepBoth => reserve_unique(dir, stem, "crapp")?.0,
    };
    if let Err(error) = crate::crapp::write_atomic(&path, bytes) {
        let _ = fs::remove_file(&path);
        return Err(format!("cannot write '{}': {error}", path.display()));
    }
    Ok(path)
}

/// The `.crapp` projects in `Documents/Crayon`, sorted by label.
pub fn list_user_projects() -> Vec<UserProject> {
    let Some(dir) = scripts_dir() else {
        return Vec::new();
    };
    list_projects_in(&dir)
}

/// The `.crapp` projects directly inside `dir`, reading only the manifest
/// prelude (never the ZIP payload).
pub fn list_projects_in(dir: &Path) -> Vec<UserProject> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut projects = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || !crate::crapp::is_crapp_path(&path) {
            continue;
        }
        let Some(text) = path.to_str() else {
            continue;
        };
        let file_stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_string();
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        match crate::crapp::read_manifest_prelude(&path) {
            Ok((manifest, _, _)) => projects.push(UserProject {
                label: manifest.app.name,
                path: text.to_string(),
                description: manifest.app.description,
                version: manifest.app.version,
                authors: manifest.meta.authors,
                tags: manifest.meta.tags,
                entry: manifest.meta.entry,
                modified: manifest.meta.modified,
                size,
            }),
            Err(_) => projects.push(UserProject {
                label: file_stem,
                path: text.to_string(),
                description: String::new(),
                version: String::new(),
                authors: Vec::new(),
                tags: Vec::new(),
                entry: String::new(),
                modified: String::new(),
                size,
            }),
        }
    }
    projects.sort_by(|a, b| {
        a.label
            .to_lowercase()
            .cmp(&b.label.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    projects
}

/// The root of the private run cache (`app_data_dir()/run`).
pub fn run_cache_root() -> Option<PathBuf> {
    app_data_dir().map(|dir| dir.join("run"))
}

/// Remove every materialized project run. Called once at startup.
pub fn clear_run_cache() {
    if let Some(root) = run_cache_root() {
        let _ = fs::remove_dir_all(root);
    }
}

fn create_unique_script(dir: &Path, extension: &str, source: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(dir)
        .map_err(|error| format!("cannot create '{}': {error}", dir.display()))?;
    let (path, mut file) = reserve_unique(dir, "untitled", extension)?;
    let mut text = source.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    file.write_all(text.as_bytes())
        .map_err(|error| format!("cannot write '{}': {error}", path.display()))?;
    Ok(path)
}

/// Reserve a unique `stem.ext`, `stem-2.ext`, … file with `create_new`.
fn reserve_unique(dir: &Path, stem: &str, extension: &str) -> Result<(PathBuf, fs::File), String> {
    fs::create_dir_all(dir)
        .map_err(|error| format!("cannot create '{}': {error}", dir.display()))?;
    for index in 1..=9999u32 {
        let name = if index == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}-{index}.{extension}")
        };
        let path = dir.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!("cannot create '{}': {error}", path.display()));
            }
        }
    }
    Err(format!(
        "cannot create a new script in '{}': too many '{stem}' files",
        dir.display()
    ))
}

/// The scripts directly inside `dir`, sorted case-insensitively.
pub fn list_scripts_in(dir: &Path) -> Vec<UserScript> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut scripts = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase);
        let Some(extension) = extension else {
            continue;
        };
        if !matches!(extension.as_str(), "crayon" | "lua") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        // Dotted `.lua` names are game libraries/assets (`trail.gui.lua`), not
        // user scripts. Dotted `.crayon` names remain visible so localized
        // tutorials such as `tutorial.en.crayon` are listed.
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or(name);
        if extension == "lua" && stem.contains('.') {
            continue;
        }
        let Some(text) = path.to_str() else {
            continue;
        };
        scripts.push(UserScript {
            label: name.to_string(),
            path: text.to_string(),
        });
    }
    scripts.sort_by(|a, b| {
        a.label
            .to_lowercase()
            .cmp(&b.label.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    scripts
}

/// The scripts in `Documents/Crayon`.
pub fn list_user_scripts() -> Vec<UserScript> {
    scripts_dir()
        .map(|dir| list_scripts_in(&dir))
        .unwrap_or_default()
}

/// True when `target` is strictly inside `root`, after canonicalization.
pub(crate) fn is_within(root: &Path, target: &Path) -> bool {
    let canonical = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let root = canonical(root);
    let target = canonical(target);
    target != root && target.starts_with(&root)
}

/// True when `path` is one of the bundled example scripts.
pub fn is_included_script(path: &Path) -> bool {
    crate::examples_dir().is_some_and(|root| is_within(&root, path))
}

/// Split a script file name into `(stem, extension)`, treating the legacy
/// `tutorial.<code>.crayon.txt` spelling as one extension.
pub(crate) fn split_script_name(file_name: &str) -> (String, String) {
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".crayon.txt") {
        let stem = &file_name[..file_name.len() - ".crayon.txt".len()];
        return (stem.to_string(), "crayon.txt".to_string());
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(file_name)
        .to_string();
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_string();
    (stem, extension)
}

/// Regular files next to `script` whose names share its `<stem>.` prefix, in
/// file-name order. The script itself and subdirectories are excluded.
pub fn sibling_assets(script: &Path) -> Vec<PathBuf> {
    let Some(parent) = script.parent() else {
        return Vec::new();
    };
    let Some(name) = script.file_name().and_then(|value| value.to_str()) else {
        return Vec::new();
    };
    let (stem, _) = split_script_name(name);
    let prefix = format!("{stem}.");
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    let mut assets: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            path.file_name()
                .and_then(|value| value.to_str())
                .is_some_and(|candidate| candidate != name && candidate.starts_with(&prefix))
        })
        .collect();
    assets.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    assets
}

/// Copy a bundled script and its `<stem>.*` sibling assets into
/// `Documents/Crayon`. The script gets a unique name; assets keep their
/// original names and never overwrite an existing user file.
pub fn copy_included_script(source: &Path) -> Result<PathBuf, String> {
    let dir = ensure_scripts_dir()?;
    copy_script_to_unique(source, &dir)
}

pub(crate) fn copy_script_to_unique(source: &Path, dir: &Path) -> Result<PathBuf, String> {
    let file_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| format!("cannot read the name of '{}'", source.display()))?;
    let (stem, extension) = split_script_name(file_name);
    let (destination, mut out) = reserve_unique(dir, &stem, &extension)?;

    let copied = (|| -> Result<(), String> {
        let mut input = fs::File::open(source)
            .map_err(|error| format!("cannot read '{}': {error}", source.display()))?;
        io::copy(&mut input, &mut out)
            .map(|_| ())
            .map_err(|error| format!("cannot copy '{}': {error}", destination.display()))
    })();
    if let Err(error) = copied {
        let _ = fs::remove_file(&destination);
        return Err(error);
    }
    drop(out);

    // Move the script's prefixed assets alongside it. Assets already present
    // in Documents/Crayon belong to the user and are never overwritten.
    for asset in sibling_assets(source) {
        let Some(name) = asset.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        let target = dir.join(name);
        if target.exists() {
            continue;
        }
        let result = (|| -> io::Result<()> {
            let mut input = fs::File::open(&asset)?;
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)?;
            io::copy(&mut input, &mut output)?;
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!(
                "crayon: could not copy asset '{}': {error}",
                asset.display()
            );
        }
    }

    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "crayon-storage-{tag}-{}-{}",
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
    fn default_scripts_are_unique_and_never_overwrite() {
        let dir = temp_dir("unique");
        let first = create_unique_script(&dir, "crayon", "pen red 8\n").expect("first");
        let second = create_unique_script(&dir, "crayon", "pen blue 8\n").expect("second");
        assert_ne!(first, second);
        assert_eq!(fs::read_to_string(&first).unwrap(), "pen red 8\n");
        assert_eq!(fs::read_to_string(&second).unwrap(), "pen blue 8\n");
        assert!(first.ends_with("untitled.crayon"));
        assert!(second.ends_with("untitled-2.crayon"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_scripts_are_filtered_sorted_and_non_recursive() {
        let dir = temp_dir("list");
        fs::write(dir.join("b.lua"), "b").unwrap();
        fs::write(dir.join("A.crayon"), "a").unwrap();
        fs::write(dir.join("tutorial.en.crayon"), "t").unwrap();
        fs::write(dir.join("trail.gui.lua"), "return {}").unwrap();
        fs::write(dir.join("notes.txt"), "n").unwrap();
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/c.lua"), "c").unwrap();

        let scripts = list_scripts_in(&dir);
        let labels: Vec<&str> = scripts.iter().map(|script| script.label.as_str()).collect();
        assert_eq!(labels, vec!["A.crayon", "b.lua", "tutorial.en.crayon"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn copies_get_unique_names_and_assets_never_overwrite() {
        let source = temp_dir("copy-source");
        let dest = temp_dir("copy-dest");
        fs::write(source.join("trail.lua"), "print('trail')\n").unwrap();
        fs::write(source.join("trail.mid"), "midi").unwrap();
        fs::write(source.join("trail.gui.lua"), "return {}\n").unwrap();
        fs::write(source.join("other.mid"), "other").unwrap();

        fs::write(dest.join("trail.mid"), "user midi").unwrap();
        let first = copy_script_to_unique(&source.join("trail.lua"), &dest).expect("first");
        assert!(first.ends_with("trail.lua"));
        assert_eq!(fs::read_to_string(&first).unwrap(), "print('trail')\n");
        assert_eq!(
            fs::read_to_string(dest.join("trail.mid")).unwrap(),
            "user midi"
        );
        assert_eq!(
            fs::read_to_string(dest.join("trail.gui.lua")).unwrap(),
            "return {}\n"
        );
        assert!(!dest.join("other.mid").exists());

        let second = copy_script_to_unique(&source.join("trail.lua"), &dest).expect("second");
        assert!(second.ends_with("trail-2.lua"));
        assert_ne!(first, second);

        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&dest);
    }

    #[test]
    fn sibling_assets_are_sorted_and_exclude_the_script_and_directories() {
        let dir = temp_dir("siblings");
        let script = dir.join("trail.lua");
        fs::write(&script, "").unwrap();
        fs::write(dir.join("trail.mid"), "midi").unwrap();
        fs::write(dir.join("trail.gui.lua"), "return {}").unwrap();
        fs::write(dir.join("other.mid"), "other").unwrap();
        fs::create_dir_all(dir.join("trail.dir")).unwrap();

        let assets = sibling_assets(&script);
        let names: Vec<&str> = assets
            .iter()
            .filter_map(|path| path.file_name().and_then(|name| name.to_str()))
            .collect();
        assert_eq!(names, vec!["trail.gui.lua", "trail.mid"]);

        let legacy = dir.join("tutorial.en.crayon.txt");
        fs::write(&legacy, "").unwrap();
        fs::write(dir.join("tutorial.en.crayon.data"), "").unwrap();
        let legacy_assets = sibling_assets(&legacy);
        let legacy_names: Vec<&str> = legacy_assets
            .iter()
            .filter_map(|path| path.file_name().and_then(|name| name.to_str()))
            .collect();
        assert_eq!(legacy_names, vec!["tutorial.en.crayon.data"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_tutorial_copy_uses_one_extension() {
        let source = temp_dir("legacy-source");
        let dest = temp_dir("legacy-dest");
        let script = source.join("tutorial.en.crayon.txt");
        fs::write(&script, "pen red\n").unwrap();

        let first = copy_script_to_unique(&script, &dest).expect("first");
        assert!(first.ends_with("tutorial.en.crayon.txt"));
        let second = copy_script_to_unique(&script, &dest).expect("second");
        assert!(second.ends_with("tutorial.en-2.crayon.txt"));

        let _ = fs::remove_dir_all(&source);
        let _ = fs::remove_dir_all(&dest);
    }

    #[test]
    fn included_containment_uses_canonical_paths() {
        let root = temp_dir("contain");
        fs::create_dir_all(root.join("nested")).unwrap();
        let nested = root.join("nested/script.lua");
        let sibling = root.parent().unwrap().join("outside.lua");
        fs::write(&nested, "").unwrap();
        fs::write(&sibling, "").unwrap();

        assert!(is_within(&root, &nested));
        assert!(!is_within(&root, &root));
        assert!(!is_within(&root, &sibling));

        let included = crate::examples_dir()
            .expect("examples")
            .join("games/f1.lua");
        assert!(is_included_script(&included));
        assert!(!is_included_script(&nested));

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_file(&sibling);
    }
}
