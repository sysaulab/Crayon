//! Per-file editor view state (currently the folded directive header).
//!
//! Kept separate from the Lua-facing per-script settings store so scripts never
//! see or overwrite editor UI preferences.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const STATE_FILE: &str = "editor_state.toml";

fn state_path() -> Option<PathBuf> {
    crate::storage::app_data_dir().map(|dir| dir.join(STATE_FILE))
}

fn key(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| {
        // Rename/Delete call this after the file is gone; keep the key stable
        // by canonicalizing the parent and re-attaching the file name.
        let parent = path.parent().unwrap_or_else(|| Path::new(""));
        match (fs::canonicalize(parent), path.file_name()) {
            (Ok(parent), Some(name)) => parent.join(name),
            _ => path.to_path_buf(),
        }
    });
    format!(
        "{:016x}",
        crate::hash::fnv1a64(canonical.as_os_str().as_encoded_bytes())
    )
}

fn key_for(path: Option<&str>) -> Option<String> {
    path.map(|path| key(Path::new(path)))
}

fn hash_key(text: &str) -> String {
    format!("{:016x}", crate::hash::fnv1a64(text.as_bytes()))
}

fn load_from(path: &Path) -> BTreeMap<String, bool> {
    let Ok(text) = fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let Ok(table) = toml::from_str::<toml::Table>(&text) else {
        return BTreeMap::new();
    };
    table
        .into_iter()
        .filter_map(|(key, value)| value.as_bool().map(|value| (key, value)))
        .collect()
}

fn save_to(path: &Path, map: &BTreeMap<String, bool>) {
    let mut table = toml::Table::new();
    for (key, value) in map {
        table.insert(key.clone(), toml::Value::Boolean(*value));
    }
    let Ok(text) = toml::to_string(&table) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let tmp = path.with_extension(format!("toml.{}.{}.tmp", std::process::id(), unique));
    if fs::write(&tmp, text).is_ok() {
        #[cfg(target_os = "windows")]
        {
            if path.exists() {
                let _ = fs::remove_file(path);
            }
        }
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    } else {
        let _ = fs::remove_file(&tmp);
    }
}

/// The saved folded-header state for a script path, if any.
pub fn get(path: Option<&str>) -> Option<bool> {
    let key = key_for(path)?;
    let path = state_path()?;
    load_from(&path).get(&key).copied()
}

/// Save the folded-header state for a script path. Untitled editors are
/// session-only.
pub fn set(path: Option<&str>, collapsed: bool) {
    let Some(key) = key_for(path) else {
        return;
    };
    let Some(path) = state_path() else {
        return;
    };
    let mut map = load_from(&path);
    map.insert(key, collapsed);
    save_to(&path, &map);
}

/// The saved folded-header state for a raw (virtual) key, such as
/// `<project path>::<member>`. The key is hashed as-is, without canonicalizing
/// a filesystem path.
pub fn get_key(key: &str) -> Option<bool> {
    let path = state_path()?;
    load_from(&path).get(&hash_key(key)).copied()
}

/// Save the folded-header state for a raw (virtual) key.
pub fn set_key(key: &str, collapsed: bool) {
    let Some(path) = state_path() else {
        return;
    };
    let mut map = load_from(&path);
    map.insert(hash_key(key), collapsed);
    save_to(&path, &map);
}

/// Follow a rename so the view state moves with the file.
pub fn move_state(old: &str, new: &str) {
    let Some(path) = state_path() else {
        return;
    };
    let mut map = load_from(&path);
    let Some(value) = map.remove(&key(Path::new(old))) else {
        return;
    };
    map.insert(key(Path::new(new)), value);
    save_to(&path, &map);
}

/// Drop the view state when a file is deleted.
pub fn remove_state(path: &str) {
    let Some(state) = state_path() else {
        return;
    };
    let mut map = load_from(&state);
    if map.remove(&key(Path::new(path))).is_some() {
        save_to(&state, &map);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_state(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "crayon-editor-state-{}-{}",
            std::process::id(),
            name
        ))
    }

    #[test]
    fn state_round_trips_through_toml() {
        let path = temp_state("round-trip.toml");
        let mut map = BTreeMap::new();
        map.insert("abc".to_string(), true);
        map.insert("def".to_string(), false);
        save_to(&path, &map);
        assert_eq!(load_from(&path).get("abc"), Some(&true));
        assert_eq!(load_from(&path).get("def"), Some(&false));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn key_is_stable_for_the_same_path() {
        let path = Path::new("/tmp/crayon-editor-state-key.crayon");
        assert_eq!(key(path), key(path));
        assert_ne!(key(path), key(Path::new("/tmp/other.crayon")));
    }

    #[test]
    fn key_survives_deleting_the_file() {
        let path = std::env::temp_dir().join(format!(
            "crayon-editor-state-deleted-{}.crayon",
            std::process::id()
        ));
        fs::write(&path, "-- version 1\n").unwrap();
        let before = key(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!(key(&path), before);
    }
}
