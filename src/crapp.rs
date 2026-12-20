//! The `.crapp` application container and its portable editing model.
//!
//! Layout: a UTF-8 TOML manifest at offset 0, one `0x00`, then a ZIP whose
//! offsets include the prelude. The manifest read path is a forward scan and
//! never invokes the ZIP reader. Source files are opaque bytes; all metadata
//! lives in the manifest.

mod localization;
mod manifest;
pub mod paths;
mod project;
pub mod session;
mod zipio;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::i18n::LocaleData;

pub use localization::Localization;
pub use manifest::{now_timestamp, AppInfo, AppMeta, Manifest, Warning, DEFAULT_API_VERSION};
pub use project::{CrappProject, Entry, TreeRow};

/// The manifest file inside a bundled/read-only `.crapp` source directory. It
/// is the archive prelude, never an archive entry.
pub const SOURCE_MANIFEST_FILE: &str = "manifest.toml";

pub const DEFAULT_ASSET_DIR: &str = "assets";
pub const MAX_ENTRIES: usize = 4096;
pub const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug)]
pub enum CrappError {
    Io {
        path: PathBuf,
        detail: String,
    },
    NoTerminator,
    Bom,
    Utf8 {
        offset: usize,
    },
    Toml {
        offset: usize,
        line: usize,
        column: usize,
        detail: String,
    },
    NoZipHeader {
        offset: usize,
    },
    UnsupportedApiVersion {
        found: u32,
        supported: &'static [u32],
    },
    InvalidField {
        field: String,
        detail: String,
    },
    InvalidPath {
        path: String,
        detail: String,
    },
    DuplicateEntry {
        path: String,
    },
    PathConflict {
        path: String,
        conflict: String,
    },
    UnsupportedCompression {
        path: String,
        method: u16,
    },
    Encrypted {
        path: String,
    },
    Symlink {
        path: String,
    },
    EntryComment {
        path: String,
    },
    ArchiveComment {
        bytes: usize,
    },
    OffsetMismatch {
        area: String,
        declared: u64,
        actual: u64,
        prelude: usize,
    },
    // `area` is built per-entry for local-header errors.
    EntryData {
        path: String,
        detail: String,
    },
    Limit(String),
    Zip(String),
    Nul {
        field: String,
    },
    Write(String),
    Validation {
        detail: String,
    },
}

impl CrappError {
    pub fn invalid_field(field: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::InvalidField {
            field: field.into(),
            detail: detail.into(),
        }
    }

    pub fn message(&self, _locale: &LocaleData) -> String {
        self.to_string()
    }
}

impl fmt::Display for CrappError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, detail } => write!(f, "could not access '{}': {detail}", path.display()),
            Self::NoTerminator => f.write_str(
                "the manifest terminator (a 0x00 byte) is missing; this is not a .crapp file",
            ),
            Self::Bom => f.write_str("the manifest must not start with a UTF-8 BOM"),
            Self::Utf8 { offset } => write!(
                f,
                "the manifest is not valid UTF-8 (first invalid byte at offset {offset})"
            ),
            Self::Toml {
                offset,
                line,
                column,
                detail,
            } => write!(
                f,
                "the manifest is not valid TOML at line {line}, column {column} (byte {offset}): {detail}"
            ),
            Self::NoZipHeader { offset } => write!(
                f,
                "the manifest terminator at byte {offset} is not followed by a ZIP local header; the manifest may contain a 0x00 byte"
            ),
            Self::UnsupportedApiVersion { found, supported } => {
                let supported = supported
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                write!(
                    f,
                    "this application uses api_version {found}; this host supports {supported}"
                )
            }
            Self::InvalidField { field, detail } => write!(f, "{field}: {detail}"),
            Self::InvalidPath { path, detail } => write!(f, "unsafe path '{path}': {detail}"),
            Self::DuplicateEntry { path } => write!(f, "the archive contains '{path}' more than once"),
            Self::PathConflict { path, conflict } => write!(
                f,
                "'{path}' cannot exist because '{conflict}' is stored as a file"
            ),
            Self::UnsupportedCompression { path, method } => write!(
                f,
                "'{path}' uses unsupported ZIP compression method {method}; only STORE and DEFLATE are allowed"
            ),
            Self::Encrypted { path } => write!(f, "'{path}' is encrypted; encryption is not supported"),
            Self::Symlink { path } => write!(f, "'{path}' is a symbolic link; links are not supported"),
            Self::EntryComment { path } => write!(
                f,
                "'{path}' carries a per-file ZIP comment; entries may carry no metadata beyond path and bytes"
            ),
            Self::ArchiveComment { bytes } => write!(
                f,
                "the ZIP archive comment is {bytes} bytes; it must be empty"
            ),
            Self::OffsetMismatch {
                area,
                declared,
                actual,
                prelude,
            } => write!(
                f,
                "the {area} offset {declared} does not account for the {prelude}-byte manifest prelude (actual {actual})"
            ),
            Self::EntryData { path, detail } => write!(f, "could not read '{path}': {detail}"),
            Self::Limit(detail) => write!(f, "{detail}"),
            Self::Zip(detail) => write!(f, "ZIP error: {detail}"),
            Self::Nul { field } => write!(f, "{field} contains a 0x00 byte"),
            Self::Write(detail) => write!(f, "could not write the application: {detail}"),
            Self::Validation { detail } => f.write_str(detail),
        }
    }
}

impl std::error::Error for CrappError {}

#[derive(Debug, Clone)]
pub struct LoadedProject {
    pub project: CrappProject,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone)]
pub struct CrappDocument {
    pub project: CrappProject,
    pub path: Option<PathBuf>,
    pub dirty: bool,
}

impl CrappDocument {
    pub fn new(project: CrappProject, path: Option<PathBuf>) -> Self {
        Self {
            project,
            path,
            dirty: false,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Render the current model for saving. Advances `modified` only when the
    /// document is dirty, so repeated clean saves are byte-identical.
    pub fn bytes_for_save(&mut self, now: &str) -> Result<Vec<u8>, CrappError> {
        if self.dirty {
            self.project.manifest.meta.modified = now.to_string();
        }
        self.project.to_bytes()
    }

    pub fn save(&mut self, path: &Path, now: &str) -> Result<(), CrappError> {
        let bytes = self.bytes_for_save(now)?;
        zipio::write_atomic(path, &bytes)?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn save_bytes(&mut self, now: &str) -> Result<Vec<u8>, CrappError> {
        let bytes = self.bytes_for_save(now)?;
        self.dirty = false;
        Ok(bytes)
    }
}

impl CrappProject {
    pub fn to_bytes(&self) -> Result<Vec<u8>, CrappError> {
        let report = self.validate();
        if let Some(issue) = report.first_error() {
            return Err(CrappError::Validation {
                detail: format!("{}: {}", issue.field, issue.message),
            });
        }
        zipio::write_zip(&self.manifest, &self.entries)
    }
}

pub fn is_crapp_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("crapp"))
}

/// Write container bytes atomically (temp file + rename). Exposed for callers
/// that install a whole application file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CrappError> {
    zipio::write_atomic(path, bytes)
}

pub fn read_prelude(bytes: &[u8]) -> Result<(Manifest, usize, Vec<Warning>), CrappError> {
    if bytes.starts_with(b"\xEF\xBB\xBF") {
        return Err(CrappError::Bom);
    }
    let Some(terminator) = bytes.iter().position(|byte| *byte == 0) else {
        return Err(CrappError::NoTerminator);
    };
    let manifest_bytes = &bytes[..terminator];
    let text = std::str::from_utf8(manifest_bytes).map_err(|error| CrappError::Utf8 {
        offset: error.valid_up_to(),
    })?;

    let table: toml::Table = toml::from_str(text).map_err(|error| {
        let offset = error.span().map(|span| span.start).unwrap_or(0);
        let (line, column) = line_column(text, offset);
        CrappError::Toml {
            offset,
            line,
            column,
            detail: error.to_string(),
        }
    })?;

    let prelude_len = terminator + 1;
    if bytes.get(prelude_len..prelude_len + 4) != Some(b"PK\x03\x04") {
        return Err(CrappError::NoZipHeader {
            offset: prelude_len,
        });
    }

    let (manifest, warnings) = manifest::parse(table)?;
    Ok((manifest, prelude_len, warnings))
}

fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(text.len());
    let prefix = &text[..offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = prefix
        .rsplit_once('\n')
        .map(|(_, tail)| tail.chars().count() + 1)
        .unwrap_or_else(|| prefix.chars().count() + 1);
    (line, column)
}

/// Read only the manifest prelude, without touching the ZIP reader. This is
/// the proof-path API used by tests and callers that only need metadata.
#[allow(dead_code)] // public proof-path API: metadata without the ZIP reader
pub fn read_manifest_prelude(path: &Path) -> Result<(Manifest, usize, Vec<Warning>), CrappError> {
    let mut file = fs::File::open(path).map_err(|error| CrappError::Io {
        path: path.to_path_buf(),
        detail: error.to_string(),
    })?;
    let mut data = Vec::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| CrappError::Io {
            path: path.to_path_buf(),
            detail: error.to_string(),
        })?;
        if read == 0 {
            break;
        }
        data.extend_from_slice(&buffer[..read]);
        if let Some(terminator) = data.iter().position(|byte| *byte == 0) {
            if data.len() >= terminator + 5 {
                break;
            }
        }
    }
    read_prelude(&data)
}

pub fn load(path: &Path) -> Result<LoadedProject, CrappError> {
    let bytes = fs::read(path).map_err(|error| CrappError::Io {
        path: path.to_path_buf(),
        detail: error.to_string(),
    })?;
    let (manifest, prelude_len, mut warnings) = read_prelude(&bytes)?;
    let (entries, _) = zipio::read_zip(&bytes, prelude_len)?;
    let project = CrappProject { manifest, entries };
    let report = project.validate_loaded();
    if let Some(issue) = report.first_error() {
        return Err(CrappError::Validation {
            detail: format!("{}: {}", issue.field, issue.message),
        });
    }
    warnings.extend(
        report
            .warnings()
            .map(|issue| Warning(issue.message.clone())),
    );
    Ok(LoadedProject { project, warnings })
}

/// Parse manifest TOML text (the prelude or a source directory's
/// `manifest.toml`) without touching a ZIP.
pub fn parse_manifest_text(text: &str) -> Result<(Manifest, Vec<Warning>), CrappError> {
    let table: toml::Table = toml::from_str(text).map_err(|error| {
        let offset = error.span().map(|span| span.start).unwrap_or(0);
        let (line, column) = line_column(text, offset);
        CrappError::Toml {
            offset,
            line,
            column,
            detail: error.to_string(),
        }
    })?;
    manifest::parse(table)
}

/// Load a `.crapp` source directory: `manifest.toml` is the manifest prelude
/// (never an entry) and every other file becomes an archive entry. Used by the
/// read-only bundled projects under `examples/crapp/`.
pub fn load_project_dir(dir: &Path) -> Result<LoadedProject, CrappError> {
    let manifest_path = dir.join(SOURCE_MANIFEST_FILE);
    let text = fs::read_to_string(&manifest_path).map_err(|error| CrappError::Io {
        path: manifest_path.clone(),
        detail: error.to_string(),
    })?;
    let (manifest, mut warnings) = parse_manifest_text(&text)?;
    let mut project = CrappProject {
        manifest,
        entries: BTreeMap::new(),
    };
    let mut total = 0u64;
    read_source_dir(dir, "", &mut project, &mut total, &mut warnings)?;
    let report = project.validate_loaded();
    if let Some(issue) = report.first_error() {
        return Err(CrappError::Validation {
            detail: format!("{}: {}", issue.field, issue.message),
        });
    }
    warnings.extend(
        report
            .warnings()
            .map(|issue| Warning(issue.message.clone())),
    );
    Ok(LoadedProject { project, warnings })
}

fn read_source_dir(
    root: &Path,
    prefix: &str,
    project: &mut CrappProject,
    total: &mut u64,
    warnings: &mut Vec<Warning>,
) -> Result<(), CrappError> {
    let dir = if prefix.is_empty() {
        root.to_path_buf()
    } else {
        root.join(prefix)
    };
    let mut entries: Vec<_> = fs::read_dir(&dir)
        .map_err(|error| CrappError::Io {
            path: dir.clone(),
            detail: error.to_string(),
        })?
        .flatten()
        .collect();
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(CrappError::InvalidPath {
                path: entry.path().display().to_string(),
                detail: "names must be valid UTF-8".to_string(),
            });
        };
        if prefix.is_empty() && name == SOURCE_MANIFEST_FILE {
            continue;
        }
        let relative = paths::join(prefix, name);
        let file_type = entry.file_type().map_err(|error| CrappError::Io {
            path: entry.path(),
            detail: error.to_string(),
        })?;
        if file_type.is_symlink() {
            return Err(CrappError::Symlink { path: relative });
        }
        if file_type.is_dir() {
            paths::validate_entry_path(&relative, true).map_err(|error| {
                CrappError::InvalidPath {
                    path: relative.clone(),
                    detail: error.0,
                }
            })?;
            project.entries.insert(relative.clone(), Entry::Dir);
            read_source_dir(root, &relative, project, total, warnings)?;
        } else if file_type.is_file() {
            paths::validate_entry_path(&relative, false).map_err(|error| {
                CrappError::InvalidPath {
                    path: relative.clone(),
                    detail: error.0,
                }
            })?;
            let metadata = entry.metadata().map_err(|error| CrappError::Io {
                path: entry.path(),
                detail: error.to_string(),
            })?;
            if metadata.len() > MAX_ENTRY_BYTES {
                return Err(CrappError::Limit(format!(
                    "'{relative}' is {} bytes; entries are limited to {MAX_ENTRY_BYTES} bytes",
                    metadata.len()
                )));
            }
            *total = total.saturating_add(metadata.len());
            if *total > MAX_TOTAL_BYTES {
                return Err(CrappError::Limit(format!(
                    "the project exceeds the {MAX_TOTAL_BYTES}-byte total limit"
                )));
            }
            let bytes = fs::read(entry.path()).map_err(|error| CrappError::Io {
                path: entry.path(),
                detail: error.to_string(),
            })?;
            project.entries.insert(relative, Entry::File(bytes));
        } else {
            warnings.push(Warning(format!(
                "'{relative}' is not a regular file or folder and was skipped"
            )));
        }
        if project.entries.len() > MAX_ENTRIES {
            return Err(CrappError::Limit(format!(
                "the project has more than {MAX_ENTRIES} entries"
            )));
        }
    }
    Ok(())
}

pub fn default_project(locale: &LocaleData) -> Result<CrappProject, CrappError> {
    let now = now_timestamp();
    let aliases = crate::editor::project_language_aliases(locale);
    let manifest = Manifest {
        api_version: DEFAULT_API_VERSION,
        app: AppInfo {
            id: "com.example.untitled".to_string(),
            name: "Untitled Application".to_string(),
            version: "0.1.0".to_string(),
            description: "A Crayon application.".to_string(),
            unknown: Default::default(),
        },
        meta: AppMeta {
            license: None,
            tags: Vec::new(),
            authors: Vec::new(),
            created: now.clone(),
            modified: now,
            entry: "main.crayon".to_string(),
            icon: None,
            unknown: Default::default(),
        },
        localization: (!aliases.is_empty()).then(|| Localization {
            locale: locale.code.clone(),
            language: aliases,
            unknown: Default::default(),
        }),
        unknown: Default::default(),
    };
    let mut project = CrappProject::new(manifest);
    let source = crate::editor::new_project_source(locale);
    project
        .import_file("", "main.crayon", source.into_bytes())
        .map_err(|error| CrappError::Validation {
            detail: error.to_string(),
        })?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crapp::manifest::{AppInfo, AppMeta};

    fn manifest() -> Manifest {
        Manifest {
            api_version: 1,
            app: AppInfo {
                id: "com.example.game".to_string(),
                name: "Game".to_string(),
                version: "0.1.0".to_string(),
                description: "A small game.".to_string(),
                unknown: Default::default(),
            },
            meta: AppMeta {
                license: None,
                tags: Vec::new(),
                authors: Vec::new(),
                created: "2026-01-01T00:00:00Z".to_string(),
                modified: "2026-01-01T00:00:00Z".to_string(),
                entry: "main.crayon".to_string(),
                icon: None,
                unknown: Default::default(),
            },
            localization: None,
            unknown: Default::default(),
        }
    }

    fn project() -> CrappProject {
        let mut project = CrappProject::new(manifest());
        project
            .import_file("", "main.crayon", b"pen red\n".to_vec())
            .unwrap();
        project
            .import_file("assets", "icon.png", vec![1, 2, 3])
            .unwrap();
        project
    }

    #[test]
    fn default_localized_project_manifest_carries_the_alias_table() {
        let locales = crate::i18n::LocaleRegistry::embedded();
        let french = locales.resolve("fr").expect("french");
        let project = default_project(&french).expect("project");
        let toml = project.manifest.canonical_toml().expect("toml");
        assert!(toml.contains("[localization.language]"), "{toml}");
        assert!(toml.contains("circle = \"cercle\""), "{toml}");
        assert!(toml.contains("line = \"ligne\""), "{toml}");
        let source = project
            .entries
            .get("main.crayon")
            .and_then(|entry| match entry {
                Entry::File(bytes) => std::str::from_utf8(bytes).ok(),
                Entry::Dir => None,
            })
            .expect("starter");
        let aliases = project
            .manifest
            .localization
            .as_ref()
            .map(|localization| &localization.language)
            .expect("aliases");
        for word in ["pen", "circle", "line"] {
            assert!(aliases.contains_key(word), "{word} missing from aliases");
        }
        assert!(source.contains("cercle"), "{source}");

        // The table must survive the container prelude and drive transpilation.
        let bytes = project.to_bytes().expect("container");
        let (manifest, _, _) = read_prelude(&bytes).expect("prelude");
        let language = manifest
            .localization
            .as_ref()
            .map(|localization| &localization.language)
            .expect("saved aliases");
        assert_eq!(language.get("circle").map(String::as_str), Some("cercle"));
        let aliases: Vec<(String, String)> = language
            .iter()
            .map(|(canonical, alias)| (canonical.clone(), alias.clone()))
            .collect();
        crate::crayon_lang::transpile_project(source, &locales, manifest.api_version, &aliases)
            .expect("starter transpiles from the saved manifest");
    }

    #[test]
    fn default_projects_transpile_from_their_saved_manifests() {
        let locales = crate::i18n::LocaleRegistry::embedded();
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi", "zh", "ja", "ko",
        ] {
            let locale = locales.resolve(code).expect("locale");
            let project = default_project(&locale).expect("project");
            let bytes = project.to_bytes().expect("container");
            let (manifest, _, _) = read_prelude(&bytes).expect("prelude");
            let aliases: Vec<(String, String)> = manifest
                .localization
                .as_ref()
                .map(|localization| {
                    localization
                        .language
                        .iter()
                        .map(|(canonical, alias)| (canonical.clone(), alias.clone()))
                        .collect()
                })
                .expect("aliases");
            let source = project
                .entries
                .get("main.crayon")
                .and_then(|entry| match entry {
                    Entry::File(bytes) => std::str::from_utf8(bytes).ok(),
                    Entry::Dir => None,
                })
                .expect("starter");
            crate::crayon_lang::transpile_project(source, &locales, manifest.api_version, &aliases)
                .unwrap_or_else(|error| {
                    panic!("{code}: {}", error.message);
                });
        }
    }

    #[test]
    fn prelude_reads_without_a_zip_reader() {
        let text = project().manifest.canonical_toml().unwrap();
        let mut bytes = text.into_bytes();
        bytes.push(0);
        bytes.extend_from_slice(b"PK\x03\x04this is not a valid zip");
        let (manifest, prelude, warnings) = read_prelude(&bytes).unwrap();
        assert_eq!(manifest.app.name, "Game");
        assert_eq!(
            prelude,
            bytes.len() - b"PK\x03\x04this is not a valid zip".len()
        );
        assert!(warnings.is_empty());
    }

    #[test]
    fn prelude_errors_are_actionable() {
        assert!(matches!(
            read_prelude(b"api_version = 1"),
            Err(CrappError::NoTerminator)
        ));
        assert!(matches!(
            read_prelude(b"\xEF\xBB\xBFapi_version = 1\0PK\x03\x04"),
            Err(CrappError::Bom)
        ));
        assert!(matches!(
            read_prelude(b"not toml\0PK\x03\x04"),
            Err(CrappError::Toml { .. })
        ));
        assert!(matches!(
            read_prelude(b"api_version = 1\0nope"),
            Err(CrappError::NoZipHeader { .. })
        ));
    }

    #[test]
    fn round_trip_writes_a_prelude_and_reads_it_back() {
        let project = project();
        let bytes = project.to_bytes().unwrap();
        let (manifest, prelude, _) = read_prelude(&bytes).unwrap();
        assert_eq!(manifest, project.manifest);
        assert_eq!(&bytes[prelude - 1..prelude + 4], b"\0PK\x03\x04");
        let (entries, _) = zipio::read_zip(&bytes, prelude).unwrap();
        assert_eq!(entries, project.entries);
    }

    #[test]
    fn repeated_saves_are_byte_identical() {
        let mut document = CrappDocument::new(project(), None);
        let first = document.save_bytes("2026-02-02T00:00:00Z").unwrap();
        let second = document.save_bytes("2026-02-03T00:00:00Z").unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn dirty_save_advances_modified_once() {
        let mut document = CrappDocument::new(project(), None);
        let first = document.save_bytes("2026-02-02T00:00:00Z").unwrap();
        document.mark_dirty();
        let second = document.save_bytes("2026-02-03T00:00:00Z").unwrap();
        assert_ne!(first, second);
        let third = document.save_bytes("2026-02-04T00:00:00Z").unwrap();
        assert_eq!(second, third);
    }

    #[test]
    #[ignore = "writes a fixture for manual unzip inspection"]
    fn write_manual_fixture() {
        let path = std::env::temp_dir().join("crayon-crapp-fixture.crapp");
        std::fs::write(&path, project().to_bytes().unwrap()).unwrap();
        eprintln!("{}", path.display());
    }

    #[test]
    fn offsets_without_the_prelude_are_rejected() {
        // Build a normal ZIP after a prelude using rawzip's default offset,
        // then prepend that prelude. rawzip's reader would self-correct; the
        // .crapp reader must not.
        let text = project().manifest.canonical_toml().unwrap();
        let mut zip = Vec::new();
        {
            use std::io::Write;
            let mut archive = rawzip::ZipArchiveWriter::new(&mut zip);
            let (mut entry, config) = archive.new_file("main.crayon").start().unwrap();
            let mut writer = config.wrap(&mut entry);
            writer.write_all(b"pen red\n").unwrap();
            let (_, descriptor) = writer.finish().unwrap();
            entry.finish(descriptor).unwrap();
            archive.finish().unwrap();
        }
        let mut bytes = text.into_bytes();
        bytes.push(0);
        bytes.extend_from_slice(&zip);
        assert!(matches!(
            zipio::read_zip(&bytes, bytes.len() - zip.len()),
            Err(CrappError::OffsetMismatch { .. })
        ));
    }
}
