//! The `.crapp` manifest model, TOML parsing, canonical serialization, and
//! field validation.

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;
use toml::{Table, Value};

use super::localization::{self, Localization};
use super::CrappError;

pub const SUPPORTED_API_VERSIONS: &[u32] = &[1];
pub const DEFAULT_API_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub field: String,
    pub message: String,
    pub severity: Severity,
}

impl Issue {
    pub fn error(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
            severity: Severity::Error,
        }
    }

    pub fn warning(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
            severity: Severity::Warning,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ValidationReport {
    pub issues: Vec<Issue>,
}

impl ValidationReport {
    pub fn has_errors(&self) -> bool {
        self.issues
            .iter()
            .any(|issue| issue.severity == Severity::Error)
    }

    pub fn errors(&self) -> impl Iterator<Item = &Issue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &Issue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == Severity::Warning)
    }

    pub fn first_error(&self) -> Option<&Issue> {
        self.errors().next()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppMeta {
    pub license: Option<String>,
    pub tags: Vec<String>,
    pub authors: Vec<String>,
    pub created: String,
    pub modified: String,
    pub entry: String,
    pub icon: Option<String>,
    pub min_host: Option<String>,
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub api_version: u32,
    pub app: AppInfo,
    pub meta: AppMeta,
    pub localization: Option<Localization>,
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning(pub String);

fn table<'a>(value: Option<&'a Value>, field: &str) -> Result<&'a Table, CrappError> {
    value
        .and_then(Value::as_table)
        .ok_or_else(|| CrappError::invalid_field(field, "expected a table"))
}

fn string(table: &Table, key: &str, field: &str) -> Result<String, CrappError> {
    table
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| CrappError::invalid_field(field, "expected a string"))
}

fn optional_string(table: &Table, key: &str, field: &str) -> Result<Option<String>, CrappError> {
    match table.get(key) {
        None => Ok(None),
        Some(Value::String(value)) if value.is_empty() => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(CrappError::invalid_field(field, "expected a string")),
    }
}

fn string_array(table: &Table, key: &str, field: &str) -> Result<Vec<String>, CrappError> {
    let Some(value) = table.get(key) else {
        return Ok(Vec::new());
    };
    let Some(array) = value.as_array() else {
        return Err(CrappError::invalid_field(
            field,
            "expected an array of strings",
        ));
    };
    let mut out = Vec::with_capacity(array.len());
    for (index, item) in array.iter().enumerate() {
        let Some(text) = item.as_str() else {
            return Err(CrappError::invalid_field(
                field,
                format!("item {} is not a string", index + 1),
            ));
        };
        out.push(text.to_string());
    }
    Ok(out)
}

fn collect_unknown(
    table: &Table,
    known: &[&str],
    warnings: &mut Vec<Warning>,
    context: &str,
) -> BTreeMap<String, Value> {
    let mut unknown = BTreeMap::new();
    for (key, value) in table {
        if known.contains(&key.as_str()) {
            continue;
        }
        warnings.push(Warning(format!(
            "unknown field '{key}' in {context} was kept"
        )));
        unknown.insert(key.clone(), value.clone());
    }
    unknown
}

pub fn canonical_timestamp(text: &str) -> Result<String, String> {
    let parsed = OffsetDateTime::parse(text, &Rfc3339)
        .map_err(|error| format!("'{text}' is not an RFC 3339 timestamp ({error})"))?;
    if parsed.offset().whole_seconds() != 0 {
        return Err(format!("'{text}' must use UTC (a Z or +00:00 offset)"));
    }
    Ok(format_timestamp(parsed))
}

pub fn format_timestamp(time: OffsetDateTime) -> String {
    let seconds = time.replace_nanosecond(0).unwrap_or(time);
    seconds
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

pub fn now_timestamp() -> String {
    format_timestamp(OffsetDateTime::now_utc())
}

pub fn parse(root: Table) -> Result<(Manifest, Vec<Warning>), CrappError> {
    let mut warnings = Vec::new();

    let api_version = match root.get("api_version") {
        Some(Value::Integer(value)) if *value >= 0 && *value <= u32::MAX as i64 => *value as u32,
        Some(_) => {
            return Err(CrappError::invalid_field(
                "api_version",
                "expected a non-negative integer",
            ));
        }
        None => {
            return Err(CrappError::invalid_field(
                "api_version",
                "the manifest is missing api_version",
            ));
        }
    };
    if !SUPPORTED_API_VERSIONS.contains(&api_version) {
        return Err(CrappError::UnsupportedApiVersion {
            found: api_version,
            supported: SUPPORTED_API_VERSIONS,
        });
    }

    let app_table = table(root.get("app"), "app")?;
    let app_unknown = collect_unknown(
        app_table,
        &["id", "name", "version", "description", "meta"],
        &mut warnings,
        "[app]",
    );
    let app = AppInfo {
        id: string(app_table, "id", "app.id")?,
        name: string(app_table, "name", "app.name")?,
        version: string(app_table, "version", "app.version")?,
        description: string(app_table, "description", "app.description")?,
        unknown: app_unknown,
    };

    let meta_table = table(app_table.get("meta"), "app.meta")?;
    let meta_unknown = collect_unknown(
        meta_table,
        &[
            "license", "tags", "authors", "created", "modified", "entry", "icon", "min_host",
        ],
        &mut warnings,
        "[app.meta]",
    );
    let meta = AppMeta {
        license: optional_string(meta_table, "license", "app.meta.license")?,
        tags: string_array(meta_table, "tags", "app.meta.tags")?,
        authors: string_array(meta_table, "authors", "app.meta.authors")?,
        created: canonical_timestamp(&string(meta_table, "created", "app.meta.created")?)
            .map_err(|detail| CrappError::invalid_field("app.meta.created", detail))?,
        modified: canonical_timestamp(&string(meta_table, "modified", "app.meta.modified")?)
            .map_err(|detail| CrappError::invalid_field("app.meta.modified", detail))?,
        entry: string(meta_table, "entry", "app.meta.entry")?,
        icon: optional_string(meta_table, "icon", "app.meta.icon")?,
        min_host: optional_string(meta_table, "min_host", "app.meta.min_host")?,
        unknown: meta_unknown,
    };

    let localization = match root.get("localization") {
        None => None,
        Some(value) => {
            let localization_table = table(Some(value), "localization")?;
            let unknown = collect_unknown(
                localization_table,
                &["default", "supported", "language"],
                &mut warnings,
                "[localization]",
            );
            let default = string(localization_table, "default", "localization.default")?;
            let supported =
                string_array(localization_table, "supported", "localization.supported")?;
            let mut language = BTreeMap::new();
            if let Some(value) = localization_table.get("language") {
                let language_table = table(Some(value), "localization.language")?;
                for (canonical, translations) in language_table {
                    let translations_table = table(
                        Some(translations),
                        &format!("localization.language.{canonical}"),
                    )?;
                    let mut row = BTreeMap::new();
                    for (locale, alias) in translations_table {
                        let Some(alias) = alias.as_str() else {
                            return Err(CrappError::invalid_field(
                                format!("localization.language.{canonical}.{locale}"),
                                "expected a string alias",
                            ));
                        };
                        if !alias.is_empty() {
                            row.insert(locale.clone(), alias.to_string());
                        }
                    }
                    if !row.is_empty() {
                        language.insert(canonical.clone(), row);
                    }
                }
            }
            Some(Localization {
                default,
                supported,
                language,
                unknown,
            })
        }
    };

    let unknown = collect_unknown(
        &root,
        &["api_version", "app", "localization"],
        &mut warnings,
        "the manifest",
    );

    let manifest = Manifest {
        api_version,
        app,
        meta,
        localization,
        unknown,
    };

    for issue in manifest.field_issues() {
        if issue.severity == Severity::Error {
            return Err(CrappError::invalid_field(issue.field, issue.message));
        }
        warnings.push(Warning(issue.message));
    }

    Ok((manifest, warnings))
}

fn has_nul(text: &str) -> bool {
    text.as_bytes().contains(&0)
}

fn has_control(text: &str) -> bool {
    text.chars().any(|c| c == '\0' || c.is_control())
}

fn valid_app_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 255
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

impl Manifest {
    /// Field-level issues that do not require the entry list.
    pub fn field_issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();

        if !valid_app_id(&self.app.id) {
            issues.push(Issue::error(
                "app.id",
                "use 1–255 bytes: letters, digits, '.', '_' or '-', starting with a letter or digit",
            ));
        }
        if self.app.name.trim().is_empty() {
            issues.push(Issue::error("app.name", "name is required"));
        } else if has_control(&self.app.name) {
            issues.push(Issue::error(
                "app.name",
                "name contains a control character",
            ));
        }
        if Version::parse(&self.app.version).is_err() {
            issues.push(Issue::error(
                "app.version",
                format!("'{}' is not a valid version; try 1.0.0", self.app.version),
            ));
        }
        if self.app.description.trim().is_empty() {
            issues.push(Issue::error("app.description", "description is required"));
        } else if has_control(&self.app.description) {
            issues.push(Issue::error(
                "app.description",
                "description contains a control character",
            ));
        }

        if let Some(license) = &self.meta.license {
            if has_control(license) {
                issues.push(Issue::error(
                    "app.meta.license",
                    "license contains a control character",
                ));
            }
        }
        if let Some(min_host) = &self.meta.min_host {
            match Version::parse(min_host) {
                Ok(version) => {
                    if let Ok(host) = Version::parse(env!("CARGO_PKG_VERSION")) {
                        if version > host {
                            issues.push(Issue::warning(
                                "app.meta.min_host",
                                format!(
                                    "this application asks for host {version}, but this Crayon is {host}"
                                ),
                            ));
                        }
                    }
                }
                Err(_) => issues.push(Issue::error(
                    "app.meta.min_host",
                    format!("'{min_host}' is not a valid version; try 1.0.0"),
                )),
            }
        }

        validate_list(&mut issues, "app.meta.tags", &self.meta.tags);
        validate_list(&mut issues, "app.meta.authors", &self.meta.authors);

        if self.meta.entry.trim().is_empty() {
            issues.push(Issue::error(
                "app.meta.entry",
                "choose the file that starts the application",
            ));
        } else if let Err(error) = super::paths::validate_entry_path(&self.meta.entry, false) {
            issues.push(Issue::error("app.meta.entry", error.to_string()));
        }
        if let Some(icon) = &self.meta.icon {
            if let Err(error) = super::paths::validate_entry_path(icon, false) {
                issues.push(Issue::error("app.meta.icon", error.to_string()));
            }
        }

        if let Some(localization) = &self.localization {
            issues.extend(localization::validate(localization));
        }

        // Unknown fields are reported by the parser (and preserved). Keeping
        // them out of field validation avoids duplicate warnings on load.
        issues
    }

    pub fn canonical_toml(&self) -> Result<String, CrappError> {
        for (field, value) in self.strings() {
            if has_nul(value) {
                return Err(CrappError::Nul {
                    field: field.to_string(),
                });
            }
        }

        let mut root = Table::new();
        root.insert(
            "api_version".to_string(),
            Value::Integer(i64::from(self.api_version)),
        );

        let mut app = Table::new();
        app.insert("id".to_string(), Value::String(self.app.id.clone()));
        app.insert("name".to_string(), Value::String(self.app.name.clone()));
        app.insert(
            "version".to_string(),
            Value::String(self.app.version.clone()),
        );
        app.insert(
            "description".to_string(),
            Value::String(self.app.description.clone()),
        );

        let mut meta = Table::new();
        if let Some(license) = &self.meta.license {
            meta.insert("license".to_string(), Value::String(license.clone()));
        }
        meta.insert(
            "tags".to_string(),
            Value::Array(self.meta.tags.iter().cloned().map(Value::String).collect()),
        );
        meta.insert(
            "authors".to_string(),
            Value::Array(
                self.meta
                    .authors
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
        meta.insert(
            "created".to_string(),
            Value::String(self.meta.created.clone()),
        );
        meta.insert(
            "modified".to_string(),
            Value::String(self.meta.modified.clone()),
        );
        meta.insert("entry".to_string(), Value::String(self.meta.entry.clone()));
        if let Some(icon) = &self.meta.icon {
            meta.insert("icon".to_string(), Value::String(icon.clone()));
        }
        if let Some(min_host) = &self.meta.min_host {
            meta.insert("min_host".to_string(), Value::String(min_host.clone()));
        }
        for (key, value) in &self.meta.unknown {
            meta.insert(key.clone(), value.clone());
        }
        app.insert("meta".to_string(), Value::Table(meta));
        for (key, value) in &self.app.unknown {
            app.insert(key.clone(), value.clone());
        }
        root.insert("app".to_string(), Value::Table(app));

        if let Some(localization) = &self.localization {
            let mut table = Table::new();
            table.insert(
                "default".to_string(),
                Value::String(localization.default.clone()),
            );
            table.insert(
                "supported".to_string(),
                Value::Array(
                    localization
                        .supported
                        .iter()
                        .cloned()
                        .map(Value::String)
                        .collect(),
                ),
            );
            if !localization.language.is_empty() {
                let mut language = Table::new();
                for (canonical, translations) in &localization.language {
                    let mut row = Table::new();
                    for (locale, alias) in translations {
                        if !alias.is_empty() {
                            row.insert(locale.clone(), Value::String(alias.clone()));
                        }
                    }
                    if !row.is_empty() {
                        language.insert(canonical.clone(), Value::Table(row));
                    }
                }
                table.insert("language".to_string(), Value::Table(language));
            }
            for (key, value) in &localization.unknown {
                table.insert(key.clone(), value.clone());
            }
            root.insert("localization".to_string(), Value::Table(table));
        }

        for (key, value) in &self.unknown {
            root.insert(key.clone(), value.clone());
        }

        let text = toml::to_string_pretty(&root).map_err(|error| {
            CrappError::Write(format!("could not encode the manifest: {error}"))
        })?;
        if text.as_bytes().contains(&0) {
            return Err(CrappError::Nul {
                field: "manifest".to_string(),
            });
        }
        Ok(format!("{}\n", text.trim_end()))
    }

    fn strings(&self) -> Vec<(&'static str, &str)> {
        let mut strings = vec![
            ("app.id", self.app.id.as_str()),
            ("app.name", self.app.name.as_str()),
            ("app.version", self.app.version.as_str()),
            ("app.description", self.app.description.as_str()),
            ("app.meta.created", self.meta.created.as_str()),
            ("app.meta.modified", self.meta.modified.as_str()),
            ("app.meta.entry", self.meta.entry.as_str()),
        ];
        if let Some(license) = &self.meta.license {
            strings.push(("app.meta.license", license.as_str()));
        }
        if let Some(icon) = &self.meta.icon {
            strings.push(("app.meta.icon", icon.as_str()));
        }
        if let Some(min_host) = &self.meta.min_host {
            strings.push(("app.meta.min_host", min_host.as_str()));
        }
        for tag in &self.meta.tags {
            strings.push(("app.meta.tags", tag.as_str()));
        }
        for author in &self.meta.authors {
            strings.push(("app.meta.authors", author.as_str()));
        }
        if let Some(localization) = &self.localization {
            strings.push(("localization.default", localization.default.as_str()));
            for tag in &localization.supported {
                strings.push(("localization.supported", tag.as_str()));
            }
            for (canonical, translations) in &localization.language {
                strings.push(("localization.language", canonical.as_str()));
                for (locale, alias) in translations {
                    strings.push(("localization.language.locale", locale.as_str()));
                    strings.push(("localization.language.alias", alias.as_str()));
                }
            }
        }
        strings
    }
}

fn validate_list(issues: &mut Vec<Issue>, field: &str, values: &[String]) {
    let mut seen = BTreeSet::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            issues.push(Issue::error(field, "items may not be empty"));
        } else if has_control(value) {
            issues.push(Issue::error(field, "an item contains a control character"));
        } else if !seen.insert(trimmed.to_string()) {
            issues.push(Issue::error(
                field,
                format!("'{trimmed}' is listed more than once"),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Manifest {
        Manifest {
            api_version: 1,
            app: AppInfo {
                id: "com.example.game".to_string(),
                name: "Game".to_string(),
                version: "0.1.0".to_string(),
                description: "A small game.".to_string(),
                unknown: BTreeMap::new(),
            },
            meta: AppMeta {
                license: None,
                tags: vec!["game".to_string()],
                authors: vec!["A. Person".to_string()],
                created: "2026-01-01T00:00:00Z".to_string(),
                modified: "2026-01-01T00:00:00Z".to_string(),
                entry: "main.crayon".to_string(),
                icon: None,
                min_host: None,
                unknown: BTreeMap::new(),
            },
            localization: None,
            unknown: BTreeMap::new(),
        }
    }

    #[test]
    fn manifest_round_trips_through_canonical_toml() {
        let manifest = sample();
        let text = manifest.canonical_toml().unwrap();
        assert!(text.ends_with('\n'));
        assert!(!text.ends_with("\n\n"));
        let table: Table = toml::from_str(&text).unwrap();
        let (parsed, warnings) = parse(table).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(parsed, manifest);
    }

    #[test]
    fn timestamp_helpers_are_canonical() {
        assert_eq!(
            canonical_timestamp("2026-01-01T00:00:00.123Z").unwrap(),
            "2026-01-01T00:00:00Z"
        );
        assert!(canonical_timestamp("2026-01-01T00:00:00+02:00").is_err());
        assert!(canonical_timestamp("yesterday").is_err());
    }

    #[test]
    fn unknown_fields_are_kept_and_warn() {
        let text = r#"
api_version = 1

[app]
id = "com.example.game"
name = "Game"
version = "0.1.0"
description = "A small game."
future = "kept"

[app.meta]
created = "2026-01-01T00:00:00Z"
modified = "2026-01-01T00:00:00Z"
entry = "main.crayon"
extra = 2
"#;
        let table: Table = toml::from_str(text).unwrap();
        let (manifest, warnings) = parse(table).unwrap();
        assert_eq!(
            manifest.app.unknown.get("future").unwrap().as_str(),
            Some("kept")
        );
        assert_eq!(
            manifest.meta.unknown.get("extra").unwrap().as_integer(),
            Some(2)
        );
        assert!(warnings.len() >= 2);
        let round = manifest.canonical_toml().unwrap();
        assert!(round.contains("future"));
        assert!(round.contains("extra"));
    }

    #[test]
    fn required_fields_and_types_are_checked() {
        let table: Table = toml::from_str("api_version = 2").unwrap();
        assert!(matches!(
            parse(table),
            Err(CrappError::UnsupportedApiVersion { found: 2, .. })
        ));

        let text = "api_version = 1\n[app]\nid = \"x\"\n";
        let table: Table = toml::from_str(text).unwrap();
        assert!(parse(table).is_err());
    }
}
