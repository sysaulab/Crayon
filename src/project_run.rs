//! Materialize a `.crapp` project into a private run cache so ordinary file
//! APIs (`dofile`, `require`, `playmusic("assets/…")`, relative PNGs) work
//! unchanged.
//!
//! The cache lives under the app's private data directory, which the macOS
//! sandbox already allows. Nothing here trusts entry paths: they are validated
//! by the container model and checked again before writing.

use std::fs;
use std::path::{Path, PathBuf};

use crate::crapp::{CrappProject, Entry};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Materialized {
    pub root: PathBuf,
    pub entry: PathBuf,
}

/// The per-project run directory, keyed by the project's stable identity
/// (`.crapp` path or bundled source directory).
pub fn run_dir(key: &str) -> Option<PathBuf> {
    crate::storage::run_cache_root()
        .map(|root| root.join(format!("{:016x}", crate::hash::fnv1a64(key.as_bytes()))))
}

/// Rebuild `dir` from the project's entries and return the entry path.
pub fn materialize(project: &CrappProject, dir: &Path) -> Result<Materialized, String> {
    if dir.exists() {
        fs::remove_dir_all(dir)
            .map_err(|error| format!("cannot clear '{}': {error}", dir.display()))?;
    }
    fs::create_dir_all(dir)
        .map_err(|error| format!("cannot create '{}': {error}", dir.display()))?;
    for (path, entry) in &project.entries {
        let target = dir.join(path);
        // `entries` are validated by the model, but check again before writing.
        if !target.starts_with(dir) {
            return Err(format!("unsafe project path '{path}'"));
        }
        match entry {
            Entry::Dir => fs::create_dir_all(&target)
                .map_err(|error| format!("cannot create '{}': {error}", target.display()))?,
            Entry::File(bytes) => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        format!("cannot create '{}': {error}", parent.display())
                    })?;
                }
                fs::write(&target, bytes)
                    .map_err(|error| format!("cannot write '{}': {error}", target.display()))?;
            }
        }
    }
    let entry = dir.join(&project.manifest.meta.entry);
    if !entry.is_file() {
        return Err(format!(
            "the application entry '{}' is missing",
            project.manifest.meta.entry
        ));
    }
    Ok(Materialized {
        root: dir.to_path_buf(),
        entry,
    })
}

/// Remove a project's run directory.
pub fn cleanup(key: &str) {
    if let Some(dir) = run_dir(key) {
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crapp::{AppInfo, AppMeta, Manifest};

    fn project() -> CrappProject {
        let manifest = Manifest {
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
                entry: "src/main.crayon".to_string(),
                icon: None,
                min_host: None,
                unknown: Default::default(),
            },
            localization: None,
            unknown: Default::default(),
        };
        let mut project = CrappProject::new(manifest);
        project
            .import_file("src", "main.crayon", b"pen red\n".to_vec())
            .unwrap();
        project
            .import_file("assets", "sound.wav", vec![1, 2, 3])
            .unwrap();
        project
    }

    #[test]
    fn materialize_writes_files_and_reports_entry() {
        let root = std::env::temp_dir().join(format!(
            "crayon-run-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&root);
        let materialized = materialize(&project(), &root).unwrap();
        assert_eq!(materialized.root, root);
        assert_eq!(
            fs::read_to_string(root.join("src/main.crayon")).unwrap(),
            "pen red\n"
        );
        assert_eq!(
            fs::read(root.join("assets/sound.wav")).unwrap(),
            vec![1, 2, 3]
        );
        assert!(materialized.entry.ends_with("src/main.crayon"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_entry_is_an_error() {
        let mut project = project();
        project.manifest.meta.entry = "missing.crayon".to_string();
        let root = std::env::temp_dir().join("crayon-run-missing-entry");
        let _ = fs::remove_dir_all(&root);
        assert!(materialize(&project, &root).is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
