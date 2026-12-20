//! Read-only bundled `.crapp` projects.
//!
//! Bundled projects live as source directories under `examples/crapp/<stem>/`:
//! `manifest.toml` is the manifest prelude and every other file becomes an
//! archive entry when the project is loaded. Nothing here writes into the
//! source directory.

use std::fs;
use std::path::{Path, PathBuf};

use crate::crapp::{self, CrappProject};
use crate::storage;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundledProject {
    pub stem: String,
    pub dir: PathBuf,
    pub name: String,
    pub description: String,
    pub version: String,
    pub authors: Vec<String>,
    pub tags: Vec<String>,
    pub entry: String,
    pub icon: Option<String>,
}

impl BundledProject {
    fn from_dir(dir: PathBuf) -> Option<Self> {
        let stem = dir.file_name()?.to_str()?.to_string();
        let manifest_path = dir.join(crapp::SOURCE_MANIFEST_FILE);
        let text = fs::read_to_string(&manifest_path).ok()?;
        let (manifest, _) = crapp::parse_manifest_text(&text).ok()?;
        Some(Self {
            stem,
            dir,
            name: manifest.app.name,
            description: manifest.app.description,
            version: manifest.app.version,
            authors: manifest.meta.authors,
            tags: manifest.meta.tags,
            entry: manifest.meta.entry,
            icon: manifest.meta.icon,
        })
    }
}

/// Every bundled project under `examples/crapp/`, sorted by name.
pub fn list() -> Vec<BundledProject> {
    let Some(root) = crate::examples_dir().map(|dir| dir.join("crapp")) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut projects: Vec<BundledProject> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| BundledProject::from_dir(entry.path()))
        .collect();
    projects.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.stem.cmp(&b.stem))
    });
    projects
}

/// The tutorial for `code` (`tutorial-<code>`), falling back to English and
/// then to any directory whose name starts with `tutorial`.
pub fn tutorial_for(code: &str) -> Option<BundledProject> {
    let projects = list();
    let exact = format!("tutorial-{code}");
    projects
        .iter()
        .find(|project| project.stem == exact)
        .or_else(|| {
            projects
                .iter()
                .find(|project| project.stem == "tutorial-en")
        })
        .or_else(|| {
            projects
                .iter()
                .find(|project| project.stem.starts_with("tutorial"))
        })
        .cloned()
}

/// Load a bundled project into the in-memory model.
pub fn load(project: &BundledProject) -> Result<CrappProject, crapp::CrappError> {
    Ok(crapp::load_project_dir(&project.dir)?.project)
}

/// Copy a bundled project into `Documents/Crayon` as a real `.crapp`, returning
/// the new path. The bundled source is never modified.
pub fn copy_to_user(project: &BundledProject) -> Result<PathBuf, String> {
    let loaded = load(project).map_err(|error| error.to_string())?;
    let bytes = loaded.to_bytes().map_err(|error| error.to_string())?;
    storage::create_unique_application_named(&bytes, &project.stem)
}

/// True when `path` is one of the bundled project source directories.
pub fn is_bundled_dir(path: &Path) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == "crapp")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crapp::Entry;

    #[test]
    fn the_hello_project_loads_without_its_manifest_as_an_entry() {
        let project = list()
            .into_iter()
            .find(|project| project.stem == "hello")
            .expect("examples/crapp/hello");
        let loaded = load(&project).unwrap();
        assert!(loaded.is_file("main.crayon"));
        assert!(!loaded.is_file("manifest.toml"));
        assert_eq!(loaded.manifest.meta.entry, "main.crayon");
        let bytes = loaded.to_bytes().unwrap();
        let (manifest, _, _) = crate::crapp::read_prelude(&bytes).unwrap();
        assert_eq!(manifest.app.name, "Hello Crayon");
    }

    #[test]
    fn localized_tutorials_transpile_with_their_manifest_vocabulary() {
        let registry = crate::i18n::LocaleRegistry::embedded();
        for code in ["zh", "ja", "ko"] {
            let stem = format!("tutorial-{code}");
            let project = list()
                .into_iter()
                .find(|project| project.stem == stem)
                .unwrap_or_else(|| panic!("examples/crapp/{stem}"));
            let loaded = load(&project).unwrap();
            let manifest = &loaded.manifest;
            assert_eq!(manifest.api_version, 2, "{code}");
            let localization = manifest.localization.as_ref().expect("localization");
            assert_eq!(localization.locale, code);
            let entry = manifest.meta.entry.clone();
            let Entry::File(bytes) = loaded.entries.get(&entry).expect("entry") else {
                panic!("{code}: entry is a directory");
            };
            let source = String::from_utf8(bytes.clone()).unwrap();
            let aliases: Vec<(String, String)> = localization
                .language
                .iter()
                .map(|(canonical, alias)| (canonical.clone(), alias.clone()))
                .collect();
            crate::crayon_lang::transpile_project(
                &source,
                registry,
                manifest.api_version,
                &aliases,
            )
            .unwrap_or_else(|error| {
                panic!("{code} tutorial does not transpile: {}", error.message)
            });
        }
    }
}
