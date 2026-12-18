//! The `.cram` (CRayon ProgrAM) interchange format.
//!
//! A `.cram` file is a flat ZIP archive holding one script and its `<stem>.*`
//! sibling assets. Directories, nested paths, `..`, links, and unsafe file
//! names are rejected. The ZIP archive comment carries a NUL-terminated
//! description of the package (the entry script name); it is used as a fallback
//! when the archive was renamed, but the preferred entry match is the archive
//! stem.
//!
//! This module is platform-neutral: archive validation, extraction, collision
//! planning, and reference rewriting live here; dialogs and menus live in the
//! App.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use unicode_normalization::UnicodeNormalization;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::i18n::{fill, LocaleData};
use crate::storage;

/// Only flat file names of at most this many bytes are allowed.
const MAX_NAME_BYTES: usize = 255;
/// Upper bound on files in one project.
const MAX_ENTRIES: usize = 1024;
/// Upper bound on the declared uncompressed size of one project.
const MAX_TOTAL_UNCOMPRESSED: u64 = 256 * 1024 * 1024;
/// Upper bound on the archive comment (the ZIP field is a u16).
const MAX_COMMENT_BYTES: usize = u16::MAX as usize;

#[derive(Debug)]
pub enum CramError {
    Io(String),
    NotZip(String),
    InvalidName(String),
    Duplicate(String),
    TooManyEntries,
    TooLarge,
    UnsupportedCompression(String),
    Symlink(String),
    CommentTooLarge,
    NoEntry,
    AmbiguousEntry,
    AssetOutside { name: String, stem: String },
    ExportNotUser,
    ExportFailed(String),
    ImportFailed(String),
}

impl CramError {
    fn io(error: io::Error) -> Self {
        Self::Io(error.to_string())
    }

    pub fn message(&self, locale: &LocaleData) -> String {
        match self {
            Self::Io(detail) => fill(&locale.app_text("cram.io"), &[("detail", detail)]),
            Self::NotZip(detail) => fill(&locale.app_text("cram.not_zip"), &[("detail", detail)]),
            Self::InvalidName(name) => {
                fill(&locale.app_text("cram.invalid_name"), &[("name", name)])
            }
            Self::Duplicate(name) => fill(&locale.app_text("cram.duplicate"), &[("name", name)]),
            Self::TooManyEntries => locale.app_text("cram.too_many"),
            Self::TooLarge => locale.app_text("cram.too_large"),
            Self::UnsupportedCompression(name) => fill(
                &locale.app_text("cram.unsupported_compression"),
                &[("name", name)],
            ),
            Self::Symlink(name) => fill(&locale.app_text("cram.symlink"), &[("name", name)]),
            Self::CommentTooLarge => locale.app_text("cram.comment_too_large"),
            Self::NoEntry => locale.app_text("cram.no_entry"),
            Self::AmbiguousEntry => locale.app_text("cram.ambiguous_entry"),
            Self::AssetOutside { name, stem } => fill(
                &locale.app_text("cram.asset_outside"),
                &[("name", name), ("stem", stem)],
            ),
            Self::ExportNotUser => locale.app_text("cram.export_not_user"),
            Self::ExportFailed(detail) => fill(
                &locale.app_text("cram.export_failed"),
                &[("detail", detail)],
            ),
            Self::ImportFailed(detail) => fill(
                &locale.app_text("cram.import_failed"),
                &[("detail", detail)],
            ),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CramArchiveMeta {
    /// The project's main script, as spelled inside the archive.
    pub entry: String,
    /// Every other file, in archive order.
    pub asset_names: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMode {
    Replace,
    KeepBoth,
}

#[derive(Clone, Debug)]
pub struct AssetRename {
    pub old_stem: String,
    pub new_stem: String,
}

#[derive(Clone, Debug)]
pub struct PlannedFile {
    /// Name inside the archive/staging directory.
    pub staged: String,
    /// Name to use in the destination directory.
    pub target: String,
}

#[derive(Clone, Debug)]
pub struct ImportPlan {
    pub files: Vec<PlannedFile>,
    pub mode: ImportMode,
    pub rename: Option<AssetRename>,
}

#[derive(Clone, Debug)]
pub struct ImportOutcome {
    pub entry_path: PathBuf,
    pub rename: Option<AssetRename>,
    /// `(old archive name, new destination name)` for renamed files.
    pub renamed: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct ExportOutcome {
    pub entries: usize,
}

/// A hidden working directory inside the scripts folder, removed on drop.
pub struct StagingDir {
    path: PathBuf,
    keep: bool,
}

impl StagingDir {
    pub fn create(parent: &Path) -> Result<Self, CramError> {
        let path = unique_dir(parent, ".cram-staging").map_err(CramError::io)?;
        Ok(Self { path, keep: false })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn keep(mut self) {
        self.keep = true;
    }
}

impl Drop for StagingDir {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// True for paths that should be routed through the Cram importer.
pub fn is_cram_path(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("cram"))
}

/// A normalized key used for collision checks: NFC plus lowercase.
pub fn collision_key(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// Reject every name that is not a safe, flat file name.
pub fn validate_flat_name(name: &str) -> Result<(), CramError> {
    let invalid = || CramError::InvalidName(name.to_string());
    if name.is_empty() || name.len() > MAX_NAME_BYTES || name.starts_with('.') {
        return Err(invalid());
    }
    if name.contains("..") {
        return Err(invalid());
    }
    for ch in name.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*') {
            return Err(invalid());
        }
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(invalid());
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    if reserved_windows_name(stem) {
        return Err(invalid());
    }
    Ok(())
}

fn reserved_windows_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    if upper.len() == 4 {
        let bytes = upper.as_bytes();
        if (upper.starts_with("COM") || upper.starts_with("LPT"))
            && bytes[3].is_ascii_digit()
            && bytes[3] != b'0'
        {
            return true;
        }
    }
    false
}

fn is_script_name(name: &str) -> bool {
    matches!(
        Path::new(name)
            .extension()
            .and_then(|value| value.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("crayon" | "lua")
    )
}

/// A primary entry is a `.crayon` file or a `.lua` file whose stem has no dot
/// (dotted `.lua` files are libraries/assets).
fn primary_script_name(name: &str) -> bool {
    let (stem, extension) = storage::split_script_name(name);
    if extension.eq_ignore_ascii_case("lua") {
        !stem.contains('.')
    } else {
        extension.eq_ignore_ascii_case("crayon")
    }
}

fn comment_text(comment: &[u8]) -> Option<String> {
    let end = comment
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(comment.len());
    let text = std::str::from_utf8(&comment[..end]).ok()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Convert a `.cram` archive into an in-memory `.crapp` project. Import is the
/// only supported `.cram` operation; no temporary files are written.
pub fn import_to_project(
    input: &Path,
    locale: &LocaleData,
) -> Result<crate::crapp::CrappProject, CramError> {
    let meta = inspect(input)?;
    let entries = read_entries(input, &meta)?;
    let stem = input
        .file_stem()
        .and_then(|value| value.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| storage::split_script_name(&meta.entry).0);
    let now = crate::crapp::now_timestamp();
    let description = fill(
        &locale.app_text("crapp.import_description"),
        &[("name", &stem)],
    );
    let manifest = crate::crapp::Manifest {
        api_version: crate::crapp::DEFAULT_API_VERSION,
        app: crate::crapp::AppInfo {
            id: derive_app_id(&stem),
            name: stem.clone(),
            version: "0.1.0".to_string(),
            description,
            unknown: Default::default(),
        },
        meta: crate::crapp::AppMeta {
            license: None,
            tags: Vec::new(),
            authors: Vec::new(),
            created: now.clone(),
            modified: now,
            entry: meta.entry.clone(),
            icon: None,
            min_host: None,
            unknown: Default::default(),
        },
        localization: None,
        unknown: Default::default(),
    };
    let mut project = crate::crapp::CrappProject::new(manifest);
    for (name, bytes) in entries {
        project
            .import_file("", &name, bytes)
            .map_err(|error| CramError::ImportFailed(error.to_string()))?;
    }
    // Pick a raster image as the application icon when one is available.
    if let Some(icon) = project
        .entries
        .iter()
        .filter(|(path, entry)| {
            matches!(entry, crate::crapp::Entry::File(_))
                && crate::crapp::paths::is_image_path(path)
                && !path.to_ascii_lowercase().ends_with(".svg")
        })
        .map(|(path, _)| path.clone())
        .next()
    {
        let _ = project.set_icon(&icon);
    }
    let report = project.validate();
    if let Some(issue) = report.first_error() {
        return Err(CramError::ImportFailed(format!(
            "{}: {}",
            issue.field, issue.message
        )));
    }
    Ok(project)
}

fn read_entries(input: &Path, meta: &CramArchiveMeta) -> Result<Vec<(String, Vec<u8>)>, CramError> {
    let file = File::open(input).map_err(CramError::io)?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| CramError::NotZip(error.to_string()))?;
    let mut out = Vec::new();
    let mut total = 0u64;
    for name in std::iter::once(&meta.entry).chain(meta.asset_names.iter()) {
        let mut entry = archive
            .by_name(name)
            .map_err(|error| CramError::NotZip(error.to_string()))?;
        if entry.size() > crate::crapp::MAX_ENTRY_BYTES {
            return Err(CramError::TooLarge);
        }
        total = total.saturating_add(entry.size());
        if total > crate::crapp::MAX_TOTAL_BYTES {
            return Err(CramError::TooLarge);
        }
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).map_err(CramError::io)?;
        out.push((name.clone(), bytes));
    }
    Ok(out)
}

/// A stable, valid application identifier derived from the archive stem.
fn derive_app_id(stem: &str) -> String {
    let mut slug = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        format!(
            "com.example.app-{:016x}",
            crate::hash::fnv1a64(stem.as_bytes())
        )
    } else {
        format!("com.example.{slug}")
    }
}

/// Read and validate the central directory without extracting anything.
pub fn inspect(input: &Path) -> Result<CramArchiveMeta, CramError> {
    let file = File::open(input).map_err(CramError::io)?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| CramError::NotZip(error.to_string()))?;

    let comment = archive.comment().to_vec();
    if comment.len() > MAX_COMMENT_BYTES {
        return Err(CramError::CommentTooLarge);
    }
    let description = comment_text(&comment);

    if archive.len() > MAX_ENTRIES {
        return Err(CramError::TooManyEntries);
    }

    let mut names = Vec::with_capacity(archive.len());
    let mut seen = HashSet::with_capacity(archive.len());
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|error| CramError::NotZip(error.to_string()))?;
        let name = std::str::from_utf8(entry.name_raw())
            .map_err(|_| CramError::InvalidName("<non-UTF-8 name>".to_string()))?
            .to_string();
        validate_flat_name(&name)?;
        if entry.is_dir() {
            return Err(CramError::InvalidName(name));
        }
        if entry.is_symlink() {
            return Err(CramError::Symlink(name));
        }
        if entry.encrypted()
            || !matches!(
                entry.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(CramError::UnsupportedCompression(name));
        }
        if entry.size() > MAX_TOTAL_UNCOMPRESSED {
            return Err(CramError::TooLarge);
        }
        total = total.saturating_add(entry.size());
        if total > MAX_TOTAL_UNCOMPRESSED {
            return Err(CramError::TooLarge);
        }
        if !seen.insert(collision_key(&name)) {
            return Err(CramError::Duplicate(name));
        }
        names.push(name);
    }

    let entry = resolve_entry(input, description.as_deref(), &names)?;
    let (stem, _) = storage::split_script_name(&entry);
    let prefix = format!("{stem}.");
    let mut asset_names = Vec::new();
    for name in names {
        if name == entry {
            continue;
        }
        if !name.starts_with(&prefix) {
            return Err(CramError::AssetOutside {
                name,
                stem: stem.clone(),
            });
        }
        asset_names.push(name);
    }
    Ok(CramArchiveMeta { entry, asset_names })
}

fn resolve_entry(
    input: &Path,
    description: Option<&str>,
    names: &[String],
) -> Result<String, CramError> {
    let primary: Vec<&String> = names
        .iter()
        .filter(|name| primary_script_name(name))
        .collect();
    if let Some(stem) = input.file_stem().and_then(|value| value.to_str()) {
        let matches: Vec<&String> = primary
            .iter()
            .copied()
            .filter(|name| storage::split_script_name(name).0 == stem)
            .collect();
        if matches.len() == 1 {
            return Ok(matches[0].clone());
        }
        if matches.len() > 1 {
            return Err(CramError::AmbiguousEntry);
        }
    }
    if let Some(description) = description {
        if names
            .iter()
            .any(|name| name == description && is_script_name(name))
        {
            return Ok(description.to_string());
        }
    }
    match primary.len() {
        0 => Err(CramError::NoEntry),
        1 => Ok(primary[0].clone()),
        _ => Err(CramError::AmbiguousEntry),
    }
}

/// Names in the archive that already exist in `dir` (case/NFC-insensitive).
pub fn collisions(meta: &CramArchiveMeta, dir: &Path) -> Result<Vec<String>, CramError> {
    let existing = dir_names(dir)?;
    let mut out = Vec::new();
    for name in std::iter::once(&meta.entry).chain(meta.asset_names.iter()) {
        if existing.contains_key(&collision_key(name)) {
            out.push(name.clone());
        }
    }
    Ok(out)
}

fn dir_names(dir: &Path) -> Result<HashMap<String, String>, CramError> {
    let mut out = HashMap::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(out);
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        out.insert(collision_key(&name), name);
    }
    Ok(out)
}

fn mapped_name(meta: &CramArchiveMeta, old_stem: &str, new_stem: &str, name: &str) -> String {
    if name == meta.entry {
        let (_, extension) = storage::split_script_name(name);
        format!("{new_stem}.{extension}")
    } else {
        let prefix = format!("{old_stem}.");
        name.strip_prefix(&prefix)
            .map(|rest| format!("{new_stem}.{rest}"))
            .unwrap_or_else(|| name.to_string())
    }
}

/// Find a free `stem-N` that keeps the whole project together.
pub fn keep_both_rename(meta: &CramArchiveMeta, dir: &Path) -> Result<AssetRename, CramError> {
    let (old_stem, _) = storage::split_script_name(&meta.entry);
    let existing = dir_names(dir)?;
    for n in 2..=9999 {
        let new_stem = format!("{old_stem}-{n}");
        let mut keys = HashSet::new();
        let mut ok = true;
        for name in std::iter::once(&meta.entry).chain(meta.asset_names.iter()) {
            let target = mapped_name(meta, &old_stem, &new_stem, name);
            if validate_flat_name(&target).is_err() {
                ok = false;
                break;
            }
            let key = collision_key(&target);
            if existing.contains_key(&key) || !keys.insert(key) {
                ok = false;
                break;
            }
        }
        if ok {
            return Ok(AssetRename { old_stem, new_stem });
        }
    }
    Err(CramError::ImportFailed(
        "no free name for the imported project".to_string(),
    ))
}

/// Decide where every archive entry lands. Replace keeps existing spellings
/// when only the case/NFC differs, so no duplicate variant is left behind.
pub fn plan_import(
    meta: &CramArchiveMeta,
    dir: &Path,
    mode: ImportMode,
    rename: Option<&AssetRename>,
) -> Result<ImportPlan, CramError> {
    let existing = dir_names(dir)?;
    let mut files = Vec::new();
    for name in std::iter::once(&meta.entry).chain(meta.asset_names.iter()) {
        let target = match mode {
            ImportMode::Replace => existing
                .get(&collision_key(name))
                .cloned()
                .unwrap_or_else(|| name.clone()),
            ImportMode::KeepBoth => {
                let Some(rename) = rename else {
                    return Err(CramError::ImportFailed(
                        "the imported project has no new name".to_string(),
                    ));
                };
                mapped_name(meta, &rename.old_stem, &rename.new_stem, name)
            }
        };
        files.push(PlannedFile {
            staged: name.clone(),
            target,
        });
    }
    Ok(ImportPlan {
        files,
        mode,
        rename: rename.cloned(),
    })
}

/// Stream every file into a fresh staging directory. The caller commits it.
pub fn extract(input: &Path, meta: &CramArchiveMeta, staging: &Path) -> Result<(), CramError> {
    let file = File::open(input).map_err(CramError::io)?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| CramError::NotZip(error.to_string()))?;
    for name in std::iter::once(&meta.entry).chain(meta.asset_names.iter()) {
        let mut entry = archive
            .by_name(name)
            .map_err(|error| CramError::ImportFailed(format!("{name}: {error}")))?;
        let target = staging.join(name);
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(CramError::io)?;
        let written = {
            let mut limited = (&mut entry).take(MAX_TOTAL_UNCOMPRESSED + 1);
            io::copy(&mut limited, &mut output).map_err(CramError::io)?
        };
        if written > MAX_TOTAL_UNCOMPRESSED {
            return Err(CramError::TooLarge);
        }
        if written != entry.size() {
            return Err(CramError::ImportFailed(format!(
                "{name}: expected {} bytes, read {written}",
                entry.size()
            )));
        }
        output.flush().map_err(CramError::io)?;
    }
    Ok(())
}

/// Move staged files into the destination, backing up anything replaced.
pub fn commit_import(
    meta: &CramArchiveMeta,
    plan: &ImportPlan,
    staging: &Path,
    dir: &Path,
) -> Result<ImportOutcome, CramError> {
    for file in &plan.files {
        if !staging.join(&file.staged).is_file() {
            return Err(CramError::ImportFailed(format!(
                "missing staged file {}",
                file.staged
            )));
        }
    }

    let entry_target = plan
        .files
        .iter()
        .find(|file| file.staged == meta.entry)
        .map(|file| file.target.clone())
        .ok_or_else(|| CramError::ImportFailed("the main script is missing".to_string()))?;

    match plan.mode {
        ImportMode::Replace => {
            for file in &plan.files {
                let target = dir.join(&file.target);
                if fs::symlink_metadata(&target)
                    .map(|meta| meta.is_dir())
                    .unwrap_or(false)
                {
                    return Err(CramError::ImportFailed(format!(
                        "{} is a folder",
                        file.target
                    )));
                }
            }
            let backup = StagingDir::create(dir)?;
            let mut backed_up: Vec<(PathBuf, PathBuf)> = Vec::new();
            let mut installed: Vec<PathBuf> = Vec::new();
            let result = (|| -> Result<(), CramError> {
                for file in &plan.files {
                    let target = dir.join(&file.target);
                    if fs::symlink_metadata(&target).is_ok() {
                        let saved = backup.path().join(&file.target);
                        fs::rename(&target, &saved).map_err(CramError::io)?;
                        backed_up.push((target.clone(), saved));
                    }
                    fs::rename(staging.join(&file.staged), &target).map_err(CramError::io)?;
                    installed.push(target);
                }
                Ok(())
            })();
            if let Err(error) = result {
                for target in installed.iter().rev() {
                    let _ = fs::remove_file(target);
                }
                for (target, saved) in backed_up.iter().rev() {
                    if fs::rename(saved, target).is_err() {
                        let backup_path = backup.path().to_path_buf();
                        backup.keep();
                        return Err(CramError::ImportFailed(format!(
                            "could not restore {} (backups kept in {})",
                            target.display(),
                            backup_path.display()
                        )));
                    }
                }
                return Err(error);
            }
            Ok(ImportOutcome {
                entry_path: dir.join(entry_target),
                rename: plan.rename.clone(),
                renamed: plan
                    .files
                    .iter()
                    .filter(|file| file.staged != file.target)
                    .map(|file| (file.staged.clone(), file.target.clone()))
                    .collect(),
            })
        }
        ImportMode::KeepBoth => {
            for file in &plan.files {
                if fs::symlink_metadata(dir.join(&file.target)).is_ok() {
                    return Err(CramError::ImportFailed(format!(
                        "{} already exists",
                        file.target
                    )));
                }
            }
            let mut installed: Vec<PathBuf> = Vec::new();
            let result = (|| -> Result<(), CramError> {
                for file in &plan.files {
                    let target = dir.join(&file.target);
                    fs::rename(staging.join(&file.staged), &target).map_err(CramError::io)?;
                    installed.push(target);
                }
                Ok(())
            })();
            if let Err(error) = result {
                for target in installed.iter().rev() {
                    let _ = fs::remove_file(target);
                }
                return Err(error);
            }
            Ok(ImportOutcome {
                entry_path: dir.join(entry_target),
                rename: plan.rename.clone(),
                renamed: plan
                    .files
                    .iter()
                    .filter(|file| file.staged != file.target)
                    .map(|file| (file.staged.clone(), file.target.clone()))
                    .collect(),
            })
        }
    }
}

fn unique_dir(parent: &Path, prefix: &str) -> io::Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    for n in 0..1000 {
        let path = parent.join(format!("{prefix}-{}-{stamp}-{n}", std::process::id()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not create a working directory",
    ))
}

/// Rewrite `old_stem.` references to `new_stem.` at token boundaries.
pub fn rewrite_stem_references(source: &str, old_stem: &str, new_stem: &str) -> (String, usize) {
    let needle = format!("{old_stem}.");
    let mut out = String::with_capacity(source.len());
    let mut count = 0;
    let mut copied = 0;
    let mut search = 0;
    while let Some(offset) = source[search..].find(&needle) {
        let start = search + offset;
        let end = start + needle.len();
        let boundary = source[..start]
            .chars()
            .next_back()
            .map(|ch| !(ch.is_alphanumeric() || ch == '_'))
            .unwrap_or(true);
        out.push_str(&source[copied..start]);
        if boundary {
            out.push_str(new_stem);
            out.push('.');
            count += 1;
        } else {
            out.push_str(&needle);
        }
        copied = end;
        search = end;
    }
    out.push_str(&source[copied..]);
    (out, count)
}

/// Export a user script plus its `<stem>.*` assets.
pub fn export_script(script: &Path, destination: &Path) -> Result<ExportOutcome, CramError> {
    if !crate::file_ops::script_status(Some(script)).is_user() {
        return Err(CramError::ExportNotUser);
    }
    export_script_core(script, destination)
}

/// Build a temporary `.cram` archive of `script` and its `<stem>.*` assets for
/// the system share sheet, and return its path. Sharing one archive keeps the
/// project together instead of sending the script and its assets loose.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn share_archive(script: &Path) -> Result<PathBuf, CramError> {
    if !crate::file_ops::script_status(Some(script)).is_user() {
        return Err(CramError::ExportNotUser);
    }
    export_share_archive_in(script, &std::env::temp_dir().join("crayon-share"))
}

/// The testable half of [`share_archive`]: write the archive into `dir`.
fn export_share_archive_in(script: &Path, dir: &Path) -> Result<PathBuf, CramError> {
    fs::create_dir_all(dir).map_err(CramError::io)?;
    let stem = script
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CramError::ExportFailed("the script has no file name".to_string()))?;
    let destination = dir.join(format!("{stem}.cram"));
    export_script_core(script, &destination)?;
    Ok(destination)
}

fn export_script_core(script: &Path, destination: &Path) -> Result<ExportOutcome, CramError> {
    let name = script
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CramError::ExportFailed("the script has no file name".to_string()))?;
    validate_flat_name(name)?;

    let mut files = vec![script.to_path_buf()];
    for asset in storage::sibling_assets(script) {
        let Some(asset_name) = asset.file_name().and_then(|value| value.to_str()) else {
            return Err(CramError::ExportFailed(
                "an asset has no usable file name".to_string(),
            ));
        };
        if crate::file_ops::same_file(&asset, destination) {
            continue;
        }
        if asset_name.to_ascii_lowercase().ends_with(".cram")
            || asset_name.to_ascii_lowercase().ends_with(".crapp")
        {
            continue;
        }
        validate_flat_name(asset_name)?;
        let metadata = fs::symlink_metadata(&asset).map_err(CramError::io)?;
        if metadata.file_type().is_symlink() {
            return Err(CramError::Symlink(asset_name.to_string()));
        }
        if metadata.is_file() {
            files.push(asset);
        }
    }
    if files.len() > MAX_ENTRIES {
        return Err(CramError::TooManyEntries);
    }
    let mut total = 0u64;
    for path in &files {
        let metadata = fs::metadata(path).map_err(CramError::io)?;
        total = total.saturating_add(metadata.len());
        if total > MAX_TOTAL_UNCOMPRESSED {
            return Err(CramError::TooLarge);
        }
    }

    let (output, temporary, existed) = open_export_output(destination)?;
    let write_result = (|| -> Result<(), CramError> {
        let mut zip = ZipWriter::new(output);
        let comment = format!("{name}\0");
        if comment.len() > MAX_COMMENT_BYTES {
            return Err(CramError::CommentTooLarge);
        }
        zip.set_comment(comment);
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(0o644);
        for path in &files {
            let entry_name = path
                .file_name()
                .and_then(|value| value.to_str())
                .ok_or_else(|| CramError::ExportFailed("an asset has no file name".to_string()))?;
            zip.start_file(entry_name, options)
                .map_err(|error| CramError::ExportFailed(error.to_string()))?;
            let mut input = File::open(path).map_err(CramError::io)?;
            io::copy(&mut input, &mut zip).map_err(CramError::io)?;
        }
        zip.finish()
            .map_err(|error| CramError::ExportFailed(error.to_string()))?;
        Ok(())
    })();
    if let Err(error) = write_result {
        if let Some(temporary) = &temporary {
            let _ = fs::remove_file(temporary);
        } else if !existed {
            let _ = fs::remove_file(destination);
        }
        return Err(error);
    }
    if let Some(temporary) = temporary {
        if let Err(error) = fs::rename(&temporary, destination) {
            let _ = fs::remove_file(&temporary);
            if destination.exists() {
                let _ = fs::remove_file(destination);
                fs::rename(&temporary, destination).map_err(CramError::io)?;
            } else {
                return Err(CramError::io(error));
            }
        }
    }
    Ok(ExportOutcome {
        entries: files.len(),
    })
}

/// Prefer a temporary file next to the destination (atomic replace), but fall
/// back to writing the save-panel path directly when the sandbox forbids it.
fn open_export_output(destination: &Path) -> Result<(File, Option<PathBuf>, bool), CramError> {
    let existed = destination.exists();
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    let file_name = destination
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("project.cram");
    for n in 0..100 {
        let temporary = parent.join(format!(".{file_name}.tmp-{}-{n}", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((file, Some(temporary), existed)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => break,
        }
    }
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(destination)
        .map_err(CramError::io)?;
    Ok((file, None, existed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "crayon-cram-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_zip(path: &Path, comment: &str, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = ZipWriter::new(file);
        if !comment.is_empty() {
            zip.set_comment(comment);
        }
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for (name, data) in entries {
            zip.start_file(*name, options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn flat_names_are_strict() {
        for good in ["game.mid", "game.gui.lua", "Café.mid", "a-b_c.1"] {
            assert!(validate_flat_name(good).is_ok(), "{good}");
        }
        for bad in [
            "", ".hidden", "a/b", "a\\b", "..", "a..b", "a/../b", "a:b", "a?b", "trail.", "trail ",
            "CON.txt", "LPT1.mid",
        ] {
            assert!(validate_flat_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn inspect_selects_entry_by_archive_stem() {
        let dir = TestDir::new("inspect-stem");
        let archive = dir.path().join("game.cram");
        write_zip(
            &archive,
            "",
            &[("game.lua", b"print(1)"), ("game.mid", b"notes")],
        );
        let meta = inspect(&archive).unwrap();
        assert_eq!(meta.entry, "game.lua");
        assert_eq!(meta.asset_names, vec!["game.mid"]);
    }

    #[test]
    fn import_builds_a_crapp_project() {
        let dir = TestDir::new("import-project");
        let archive = dir.path().join("game.cram");
        write_zip(
            &archive,
            "",
            &[
                ("game.lua", b"print(1)\n"),
                ("game.mid", b"notes"),
                ("game.png", b"\x89PNG"),
            ],
        );
        let locales = crate::i18n::LocaleRegistry::load(None);
        let english = locales.english();
        let project = import_to_project(&archive, &english).unwrap();
        assert_eq!(project.manifest.app.name, "game");
        assert_eq!(project.manifest.app.id, "com.example.game");
        assert_eq!(project.manifest.meta.entry, "game.lua");
        assert!(project.is_file("game.lua"));
        assert!(project.is_file("game.mid"));
        assert_eq!(project.manifest.meta.icon.as_deref(), Some("game.png"));
        assert!(project.to_bytes().is_ok());
    }

    #[test]
    fn inspect_uses_comment_when_archive_renamed() {
        let dir = TestDir::new("inspect-comment");
        let archive = dir.path().join("renamed.cram");
        write_zip(
            &archive,
            "game.lua\0",
            &[("game.lua", b"print(1)"), ("game.mid", b"notes")],
        );
        let meta = inspect(&archive).unwrap();
        assert_eq!(meta.entry, "game.lua");
    }

    #[test]
    fn inspect_rejects_nested_and_duplicates() {
        let dir = TestDir::new("inspect-bad");
        let nested = dir.path().join("nested.cram");
        write_zip(&nested, "", &[("game.lua", b"x"), ("sub/game.mid", b"y")]);
        assert!(matches!(inspect(&nested), Err(CramError::InvalidName(_))));

        let duplicate = dir.path().join("duplicate.cram");
        write_zip(
            &duplicate,
            "",
            &[("game.lua", b"x"), ("Game.mid", b"y"), ("game.MID", b"z")],
        );
        assert!(matches!(inspect(&duplicate), Err(CramError::Duplicate(_))));
    }

    #[test]
    fn inspect_rejects_asset_outside_stem() {
        let dir = TestDir::new("inspect-outside");
        let archive = dir.path().join("game.cram");
        write_zip(&archive, "", &[("game.lua", b"x"), ("other.mid", b"y")]);
        assert!(matches!(
            inspect(&archive),
            Err(CramError::AssetOutside { .. })
        ));
    }

    #[test]
    fn collisions_and_keep_both_map_the_whole_project() {
        let dir = TestDir::new("collide");
        fs::write(dir.path().join("game.mid"), b"old").unwrap();
        let meta = CramArchiveMeta {
            entry: "game.lua".to_string(),
            asset_names: vec!["game.gui.lua".to_string(), "game.mid".to_string()],
        };
        assert_eq!(collisions(&meta, dir.path()).unwrap(), vec!["game.mid"]);
        let rename = keep_both_rename(&meta, dir.path()).unwrap();
        assert_eq!(rename.new_stem, "game-2");
        let plan = plan_import(&meta, dir.path(), ImportMode::KeepBoth, Some(&rename)).unwrap();
        let targets: Vec<&str> = plan.files.iter().map(|file| file.target.as_str()).collect();
        assert_eq!(targets, vec!["game-2.lua", "game-2.gui.lua", "game-2.mid"]);
    }

    #[test]
    fn export_round_trip_preserves_the_flat_project() {
        let source = TestDir::new("export-src");
        let dest = TestDir::new("export-dest");
        fs::write(
            source.path().join("game.crayon"),
            b"playmusic \"game.mid\"\n",
        )
        .unwrap();
        fs::write(source.path().join("game.mid"), b"midi").unwrap();
        fs::write(source.path().join("game.gui.lua"), b"return {}").unwrap();
        fs::write(source.path().join("other.mid"), b"unrelated").unwrap();

        let archive = source.path().join("game.cram");
        export_script_core(&source.path().join("game.crayon"), &archive).unwrap();
        let meta = inspect(&archive).unwrap();
        assert_eq!(meta.entry, "game.crayon");
        assert_eq!(meta.asset_names, vec!["game.gui.lua", "game.mid"]);

        let staging = StagingDir::create(dest.path()).unwrap();
        extract(&archive, &meta, staging.path()).unwrap();
        let plan = plan_import(&meta, dest.path(), ImportMode::Replace, None).unwrap();
        let outcome = commit_import(&meta, &plan, staging.path(), dest.path()).unwrap();
        assert_eq!(outcome.entry_path, dest.path().join("game.crayon"));
        assert_eq!(fs::read(dest.path().join("game.mid")).unwrap(), b"midi");
        assert_eq!(
            fs::read(dest.path().join("game.gui.lua")).unwrap(),
            b"return {}"
        );
        assert!(!dest.path().join("other.mid").exists());
    }

    #[test]
    fn share_archive_contains_the_script_and_its_assets() {
        let source = TestDir::new("share-src");
        let dest = TestDir::new("share-dest");
        fs::write(
            source.path().join("game.crayon"),
            b"playmusic \"game.mid\"\n",
        )
        .unwrap();
        fs::write(source.path().join("game.mid"), b"midi").unwrap();
        fs::write(source.path().join("other.mid"), b"unrelated").unwrap();

        let archive =
            export_share_archive_in(&source.path().join("game.crayon"), dest.path()).unwrap();
        assert_eq!(
            archive.file_name().and_then(|name| name.to_str()),
            Some("game.cram")
        );
        assert!(archive.starts_with(dest.path()));
        let meta = inspect(&archive).unwrap();
        assert_eq!(meta.entry, "game.crayon");
        assert_eq!(meta.asset_names, vec!["game.mid"]);
    }

    #[test]
    fn keep_both_and_replace_commit_their_files() {
        let dir = TestDir::new("commit");
        fs::write(dir.path().join("game.lua"), b"old script").unwrap();
        fs::write(dir.path().join("game.mid"), b"old midi").unwrap();
        let meta = CramArchiveMeta {
            entry: "game.lua".to_string(),
            asset_names: vec!["game.mid".to_string()],
        };

        let rename = keep_both_rename(&meta, dir.path()).unwrap();
        assert_eq!(rename.new_stem, "game-2");
        let staging = StagingDir::create(dir.path()).unwrap();
        fs::write(staging.path().join("game.lua"), b"new script").unwrap();
        fs::write(staging.path().join("game.mid"), b"new midi").unwrap();
        let plan = plan_import(&meta, dir.path(), ImportMode::KeepBoth, Some(&rename)).unwrap();
        let outcome = commit_import(&meta, &plan, staging.path(), dir.path()).unwrap();
        assert_eq!(outcome.entry_path, dir.path().join("game-2.lua"));
        assert_eq!(
            fs::read(dir.path().join("game-2.lua")).unwrap(),
            b"new script"
        );
        assert_eq!(
            fs::read(dir.path().join("game-2.mid")).unwrap(),
            b"new midi"
        );
        assert_eq!(
            fs::read(dir.path().join("game.lua")).unwrap(),
            b"old script"
        );

        let staging = StagingDir::create(dir.path()).unwrap();
        fs::write(staging.path().join("game.lua"), b"replacement").unwrap();
        fs::write(staging.path().join("game.mid"), b"replacement midi").unwrap();
        let plan = plan_import(&meta, dir.path(), ImportMode::Replace, None).unwrap();
        commit_import(&meta, &plan, staging.path(), dir.path()).unwrap();
        assert_eq!(
            fs::read(dir.path().join("game.lua")).unwrap(),
            b"replacement"
        );
        assert_eq!(
            fs::read(dir.path().join("game.mid")).unwrap(),
            b"replacement midi"
        );
    }

    #[test]
    fn replace_rolls_back_on_a_missing_staged_file() {
        let dir = TestDir::new("rollback");
        fs::write(dir.path().join("game.crayon"), b"old script").unwrap();
        fs::write(dir.path().join("game.mid"), b"old midi").unwrap();
        let meta = CramArchiveMeta {
            entry: "game.crayon".to_string(),
            asset_names: vec!["game.mid".to_string()],
        };
        let staging = StagingDir::create(dir.path()).unwrap();
        fs::write(staging.path().join("game.crayon"), b"new script").unwrap();
        // game.mid is deliberately missing from staging.
        let plan = plan_import(&meta, dir.path(), ImportMode::Replace, None).unwrap();
        assert!(commit_import(&meta, &plan, staging.path(), dir.path()).is_err());
        assert_eq!(
            fs::read(dir.path().join("game.crayon")).unwrap(),
            b"old script"
        );
        assert_eq!(fs::read(dir.path().join("game.mid")).unwrap(), b"old midi");
    }

    #[test]
    fn references_are_rewritten_at_token_boundaries() {
        let source = "playmusic(\"game.mid\") require(\"game.gui\") mygame.mid game.";
        let (rewritten, count) = rewrite_stem_references(source, "game", "game-2");
        assert_eq!(count, 3);
        assert_eq!(
            rewritten,
            "playmusic(\"game-2.mid\") require(\"game-2.gui\") mygame.mid game-2."
        );
    }

    #[test]
    fn symlinks_are_rejected() {
        let dir = TestDir::new("symlink");
        let archive = dir.path().join("game.cram");
        let file = File::create(&archive).unwrap();
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.add_symlink("game.lua", "target.lua", options).unwrap();
        zip.finish().unwrap();
        assert!(matches!(inspect(&archive), Err(CramError::Symlink(_))));
    }
}
