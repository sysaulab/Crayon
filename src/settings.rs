//! Per-script persistent settings, stored as TOML.
//!
//! Each script gets its own file under `~/Library/Application Support/Crayon/settings/<hash>.toml`, where
//! the hash is derived from the script's normalized path. Interactive commands
//! use the same store under the `<console>` context (the untitled editor script).

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use mlua::{Lua, Table as LuaTable, Value as LuaValue};
use toml::{Table, Value};

use crate::config;
use crate::hash::fnv1a64;
use crate::lua_api::api_error;

fn msg(key: &str, args: &[(&str, &str)]) -> String {
    crate::i18n::script_locale().error(key, args)
}

fn type_name(value: &LuaValue) -> String {
    let locale = crate::i18n::script_locale();
    locale.type_text(value.type_name()).to_string()
}

pub struct SettingsStore {
    path: Option<PathBuf>,
    table: Table,
    load_error: Option<String>,
}

impl SettingsStore {
    /// Load the store for `context` (a script path, or `None` for the untitled script).
    pub fn load(context: Option<&str>) -> Self {
        Self::load_with_dir(context, settings_dir())
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        Self {
            path: None,
            table: Table::new(),
            load_error: None,
        }
    }

    fn load_with_dir(context: Option<&str>, dir: Option<PathBuf>) -> Self {
        let Some(dir) = dir else {
            return Self {
                path: None,
                table: Table::new(),
                load_error: Some(
                    "settings: could not locate the home directory; values will not persist".into(),
                ),
            };
        };

        let path = dir.join(file_name(context));
        let mut load_error = None;
        let table = match read_capped(&path) {
            Ok(src) => {
                if !toml_nesting_within(&src, config::MAX_SETTINGS_DEPTH) {
                    load_error = Some(format!(
                        "settings: '{}' is nested too deeply",
                        path.display()
                    ));
                    Table::new()
                } else {
                    match toml::from_str::<Table>(&src) {
                        Ok(table) => table,
                        Err(e) => {
                            load_error = Some(format!(
                                "settings: could not parse '{}': {e}",
                                path.display()
                            ));
                            Table::new()
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Table::new(),
            Err(e) => {
                load_error = Some(format!(
                    "settings: could not read '{}': {e}",
                    path.display()
                ));
                Table::new()
            }
        };

        Self {
            path: Some(path),
            table,
            load_error,
        }
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.load_error.take()
    }

    /// Sorted top-level keys.
    pub fn keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.table.keys().cloned().collect();
        keys.sort();
        keys
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.table.get(key)
    }

    /// Set or remove a top-level value. `None` removes the key.
    pub fn set(&mut self, key: &str, value: Option<Value>) -> Result<(), String> {
        let mut next = self.table.clone();
        match value {
            Some(value) => {
                next.insert(key.to_string(), value);
            }
            None => {
                next.remove(key);
            }
        }

        if let Some(path) = &self.path {
            persist(path, &next)?;
        }
        self.table = next;
        Ok(())
    }

    #[cfg(test)]
    fn is_persistent(&self) -> bool {
        self.path.is_some()
    }
}

fn settings_dir() -> Option<PathBuf> {
    crate::storage::settings_dir()
}

/// Stable filename for a script path or the untitled editor script.
fn file_name(context: Option<&str>) -> String {
    file_name_for(context.map(std::path::Path::new))
}

fn file_name_for(context: Option<&std::path::Path>) -> String {
    let bytes = match context {
        Some(path) => fs::canonicalize(path)
            .ok()
            .map(|path| path.as_os_str().as_encoded_bytes().to_vec())
            .unwrap_or_else(|| path.as_os_str().as_encoded_bytes().to_vec()),
        None => b"<console>".to_vec(),
    };
    format!("{:016x}.toml", fnv1a64(&bytes))
}

/// The settings file for a script path (or `None` for the untitled script).
pub(crate) fn settings_path_for(context: Option<&std::path::Path>) -> Option<PathBuf> {
    settings_dir().map(|dir| dir.join(file_name_for(context)))
}

/// Move a per-script settings file. Missing sources are a successful no-op.
pub(crate) fn move_settings_file(
    old: &std::path::Path,
    new: &std::path::Path,
) -> std::io::Result<()> {
    if old == new || !old.exists() {
        return Ok(());
    }
    if new.exists() {
        fs::remove_file(new)?;
    }
    match fs::rename(old, new) {
        Ok(()) => Ok(()),
        Err(_) => {
            // Cross-device or Windows rename restrictions.
            fs::copy(old, new)?;
            fs::remove_file(old)?;
            Ok(())
        }
    }
}

/// Remove a per-script settings file. Missing files are ignored.
pub(crate) fn remove_settings_file(path: &std::path::Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(crate) fn read_capped(path: &Path) -> std::io::Result<String> {
    let file = fs::File::open(path)?;
    let len = file.metadata()?.len();
    if len > config::MAX_SETTINGS_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "settings file is too large",
        ));
    }
    let mut src = String::new();
    file.take(config::MAX_SETTINGS_FILE_BYTES + 1)
        .read_to_string(&mut src)?;
    if src.len() as u64 > config::MAX_SETTINGS_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "settings file is too large",
        ));
    }
    Ok(src)
}

/// Conservative nesting check before handing a file to the TOML parser.
///
/// `toml` recurses while parsing deeply nested tables and arrays, so reject
/// files whose obvious nesting (brackets/braces and dotted key components)
/// exceeds `limit`. The check is approximate; it only needs to be cheap and to
/// accept the flat output produced by `persist`.
pub(crate) fn toml_nesting_within(src: &str, limit: usize) -> bool {
    let mut depth = 0usize;
    // Multi-line basic/literal strings ("""...""" / '''...''') span lines and
    // may contain brackets, so carry their state across the line loop.
    let mut multiline: Option<char> = None;

    for line in src.lines() {
        let mut line_depth = depth;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        let mut seen_equals = false;
        let mut key_dots = 0usize;
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;

        while i < chars.len() {
            let ch = chars[i];
            if let Some(q) = multiline {
                if ch == q && chars.get(i + 1) == Some(&q) && chars.get(i + 2) == Some(&q) {
                    multiline = None;
                    i += 3;
                } else {
                    i += 1;
                }
                continue;
            }
            if let Some(q) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' && q == '"' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                }
                i += 1;
                continue;
            }

            match ch {
                '"' | '\'' => {
                    if chars.get(i + 1) == Some(&ch) && chars.get(i + 2) == Some(&ch) {
                        multiline = Some(ch);
                        i += 3;
                        continue;
                    }
                    quote = Some(ch);
                }
                '#' => break,
                '[' | '{' => {
                    line_depth += 1;
                    if line_depth > limit {
                        return false;
                    }
                }
                ']' | '}' => line_depth = line_depth.saturating_sub(1),
                '=' => seen_equals = true,
                '.' if !seen_equals && depth == 0 => key_dots += 1,
                _ => {}
            }
            if key_dots > limit {
                return false;
            }
            i += 1;
        }

        if line_depth + key_dots > limit {
            return false;
        }
        depth = line_depth;
    }
    true
}

pub(crate) fn persist(path: &Path, table: &Table) -> Result<(), String> {
    let text =
        toml::to_string_pretty(table).map_err(|e| format!("could not encode settings: {e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "could not create settings directory '{}': {e}",
                parent.display()
            )
        })?;
    }

    // A unique name plus `create_new` avoids following a pre-created symlink
    // and makes concurrent writers use separate temporary files.
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = path.with_extension(format!("toml.{}.{}.tmp", std::process::id(), unique));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("could not write '{}': {e}", tmp.display()))?;
    {
        use std::io::Write;
        file.write_all(text.as_bytes())
            .map_err(|e| format!("could not write '{}': {e}", tmp.display()))?;
    }
    drop(file);

    #[cfg(target_os = "windows")]
    {
        // Windows rename does not replace an existing destination.
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    }

    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("could not save '{}': {e}", path.display()));
    }
    Ok(())
}

/// Convert a Lua value to TOML. `nil` is handled by the caller (delete).
fn lua_to_toml(value: &LuaValue, depth: usize, seen: &mut HashSet<usize>) -> mlua::Result<Value> {
    if depth > 64 {
        return Err(api_error("setting", msg("setting.nested", &[])));
    }
    Ok(match value {
        LuaValue::Boolean(b) => Value::Boolean(*b),
        LuaValue::Integer(i) => Value::Integer(*i),
        LuaValue::Number(n) if n.is_finite() => Value::Float(*n),
        LuaValue::Number(n) => {
            return Err(api_error(
                "setting",
                msg("setting.finite", &[("n", &n.to_string())]),
            ))
        }
        LuaValue::String(s) => Value::String(
            s.to_str()
                .map_err(|_| api_error("setting", msg("setting.utf8", &[])))?
                .to_string(),
        ),
        LuaValue::Table(table) => table_to_toml(table, depth + 1, seen)?,
        LuaValue::Nil => return Err(api_error("setting", msg("setting.nil", &[]))),
        other => {
            return Err(api_error(
                "setting",
                msg("setting.values", &[("got", &type_name(other))]),
            ))
        }
    })
}

fn table_to_toml(table: &LuaTable, depth: usize, seen: &mut HashSet<usize>) -> mlua::Result<Value> {
    let pointer = table.to_pointer() as usize;
    if !seen.insert(pointer) {
        return Err(api_error("setting", msg("setting.cycles", &[])));
    }

    let result = (|| {
        let len = table.raw_len();
        let mut is_array = len > 0;
        let mut array_keys = 0usize;
        if is_array {
            for pair in table.clone().pairs::<LuaValue, LuaValue>() {
                let (key, _) = pair?;
                if let LuaValue::Integer(index) = key {
                    if index >= 1 && index <= len as i64 {
                        array_keys += 1;
                        continue;
                    }
                }
                is_array = false;
                break;
            }
            if array_keys != len {
                is_array = false;
            }
        }

        if is_array {
            let mut items = Vec::with_capacity(len);
            for index in 1..=len {
                let value: LuaValue = table.get(index as i64)?;
                if matches!(value, LuaValue::Nil) {
                    return Err(api_error("setting", msg("setting.array_nil", &[])));
                }
                items.push(lua_to_toml(&value, depth + 1, seen)?);
            }
            Ok(Value::Array(items))
        } else {
            let mut map = Table::new();
            for pair in table.clone().pairs::<LuaValue, LuaValue>() {
                let (key, value) = pair?;
                let key = match key {
                    LuaValue::String(s) => s
                        .to_str()
                        .map_err(|_| api_error("setting", msg("setting.utf8", &[])))?
                        .to_string(),
                    other => {
                        return Err(api_error(
                            "setting",
                            msg("setting.keys", &[("got", &type_name(&other))]),
                        ))
                    }
                };
                if matches!(value, LuaValue::Nil) {
                    continue;
                }
                map.insert(key, lua_to_toml(&value, depth + 1, seen)?);
            }
            Ok(Value::Table(map))
        }
    })();

    seen.remove(&pointer);
    result
}

/// Convert TOML to fresh Lua values.
fn toml_to_lua(lua: &Lua, value: &Value, depth: usize) -> mlua::Result<LuaValue> {
    if depth > config::MAX_SETTINGS_DEPTH {
        return Err(api_error("setting", msg("setting.nested", &[])));
    }
    Ok(match value {
        Value::String(s) => LuaValue::String(lua.create_string(s)?),
        Value::Integer(i) => LuaValue::Integer(*i),
        Value::Float(f) => LuaValue::Number(*f),
        Value::Boolean(b) => LuaValue::Boolean(*b),
        Value::Datetime(d) => LuaValue::String(lua.create_string(d.to_string())?),
        Value::Array(items) => {
            let table = lua.create_table()?;
            for (index, item) in items.iter().enumerate() {
                table.set(index as i64 + 1, toml_to_lua(lua, item, depth + 1)?)?;
            }
            LuaValue::Table(table)
        }
        Value::Table(map) => {
            let table = lua.create_table()?;
            for (key, value) in map {
                table.set(key.as_str(), toml_to_lua(lua, value, depth + 1)?)?;
            }
            LuaValue::Table(table)
        }
    })
}

/// Register the global `setting` function.
///
/// - `setting()` -> sorted list of keys
/// - `setting(key)` -> value or nil
/// - `setting(key, value)` -> store; nil removes
pub fn install_settings_api(
    lua: &Lua,
    settings: std::rc::Rc<std::cell::RefCell<SettingsStore>>,
) -> mlua::Result<()> {
    lua.globals().set(
        "setting",
        lua.create_function(move |lua, args: mlua::MultiValue| match args.len() {
            0 => {
                let keys = settings.borrow().keys();
                let table = lua.create_table()?;
                for (index, key) in keys.into_iter().enumerate() {
                    table.set(index as i64 + 1, key)?;
                }
                Ok(LuaValue::Table(table))
            }
            1 => {
                let key = setting_key(&args)?;
                let value = settings.borrow().get(&key).cloned();
                match value {
                    Some(value) => toml_to_lua(lua, &value, 0),
                    None => Ok(LuaValue::Nil),
                }
            }
            2 => {
                let key = setting_key(&args)?;
                let value = args.get(1).expect("second setting argument");
                let value = if matches!(value, LuaValue::Nil) {
                    None
                } else {
                    Some(lua_to_toml(value, 0, &mut HashSet::new())?)
                };
                settings
                    .borrow_mut()
                    .set(&key, value)
                    .map_err(|e| api_error("setting", e))?;
                Ok(LuaValue::Nil)
            }
            _ => Err(api_error("setting", msg("setting.too_many", &[]))),
        })?,
    )?;
    Ok(())
}

fn setting_key(args: &mlua::MultiValue) -> mlua::Result<String> {
    match args.front() {
        Some(LuaValue::String(s)) => s
            .to_str()
            .map(|s| s.to_string())
            .map_err(|_| api_error("setting", msg("setting.key_utf8", &[]))),
        Some(LuaValue::Nil) | None => Err(api_error("setting", msg("setting.key_missing", &[]))),
        Some(other) => Err(api_error(
            "setting",
            msg("setting.key_type", &[("got", &type_name(other))]),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nesting_guard_rejects_deep_documents() {
        assert!(toml_nesting_within("a = 1\n", 64));
        assert!(toml_nesting_within("v = [1.5, 2.5, 3.5]\n", 64));
        assert!(toml_nesting_within("[a.b.c]\nx = 1\n", 64));
        let deep_key = format!("{} = 1\n", ["a"; 100].join("."));
        assert!(!toml_nesting_within(&deep_key, 64));
        let deep_array = format!("v = {}{}\n", "[".repeat(100), "]".repeat(100));
        assert!(!toml_nesting_within(&deep_array, 64));
        // Brackets inside (multi-line) strings must not count as nesting.
        assert!(toml_nesting_within("s = \"\"\"[[[[\"\"\"\n", 64));
        assert!(toml_nesting_within("s = \"\"\"\n[[[[\n\"\"\"\n", 64));
    }

    #[test]
    fn settings_files_are_distinct_per_context() {
        assert_ne!(file_name(None), file_name(Some("/tmp/script.lua")));
    }

    #[test]
    fn stores_persist_per_context() {
        let dir = std::env::temp_dir().join(format!(
            "crayon-settings-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);

        let mut script = SettingsStore::load_with_dir(Some("/tmp/script.lua"), Some(dir.clone()));
        assert!(script.is_persistent());
        script
            .set("volume", Some(Value::Float(0.5)))
            .expect("save setting");
        script
            .set("name", Some(Value::String("crayon".into())))
            .expect("save setting");

        let reloaded = SettingsStore::load_with_dir(Some("/tmp/script.lua"), Some(dir.clone()));
        assert_eq!(reloaded.get("volume"), Some(&Value::Float(0.5)));
        assert_eq!(reloaded.get("name"), Some(&Value::String("crayon".into())));
        assert_eq!(
            reloaded.keys(),
            vec!["name".to_string(), "volume".to_string()]
        );

        let console = SettingsStore::load_with_dir(None, Some(dir.clone()));
        assert!(console.get("volume").is_none());

        let mut reloaded = reloaded;
        reloaded.set("volume", None).expect("remove setting");
        let reloaded = SettingsStore::load_with_dir(Some("/tmp/script.lua"), Some(dir.clone()));
        assert!(reloaded.get("volume").is_none());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_files_move_and_remove_without_touching_the_home() {
        let dir = std::env::temp_dir().join(format!(
            "crayon-settings-move-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("old.toml");
        let new = dir.join("new.toml");
        fs::write(&old, "volume = 0.5\n").unwrap();
        fs::write(&new, "stale = true\n").unwrap();

        move_settings_file(&old, &new).expect("move settings");
        assert!(!old.exists());
        assert_eq!(fs::read_to_string(&new).unwrap(), "volume = 0.5\n");

        // A missing source is a no-op (the script may never have had settings).
        move_settings_file(&dir.join("missing.toml"), &new).expect("missing source");

        remove_settings_file(&new).expect("remove settings");
        assert!(!new.exists());
        remove_settings_file(&new).expect("remove missing settings");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn in_memory_store_does_not_require_a_home() {
        let mut store = SettingsStore::memory();
        store
            .set("x", Some(Value::Integer(3)))
            .expect("in-memory set");
        assert_eq!(store.get("x"), Some(&Value::Integer(3)));
        assert!(!store.is_persistent());
    }
}
