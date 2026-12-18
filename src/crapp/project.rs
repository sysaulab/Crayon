//! The in-memory `.crapp` entry tree and the operations the Project Editor
//! exposes. Nothing here knows how a source file is interpreted.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::manifest::{Issue, Manifest, ValidationReport};
use super::paths;

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    File(Vec<u8>),
    Dir,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrappProject {
    pub manifest: Manifest,
    pub entries: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub size: u64,
    pub reference: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    NotFound(String),
    Collision(String),
    Referenced { path: String, field: &'static str },
    InvalidPath(String),
    NotAFile(String),
    NotADirectory(String),
    NotAnImage(String),
    MoveIntoItself(String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(path) => write!(f, "'{path}' is not in the application"),
            Self::Collision(path) => write!(f, "'{path}' already exists"),
            Self::Referenced { path, field } => write!(
                f,
                "'{path}' is referenced by the '{field}' field; clear that field first"
            ),
            Self::InvalidPath(message) => f.write_str(message),
            Self::NotAFile(path) => write!(f, "'{path}' is not a file"),
            Self::NotADirectory(path) => write!(f, "'{path}' is not a folder"),
            Self::NotAnImage(path) => write!(f, "'{path}' is not an image"),
            Self::MoveIntoItself(path) => {
                write!(f, "'{path}' cannot be moved inside itself")
            }
        }
    }
}

impl std::error::Error for ProjectError {}

impl CrappProject {
    pub fn new(manifest: Manifest) -> Self {
        Self {
            manifest,
            entries: BTreeMap::new(),
        }
    }

    pub fn is_file(&self, path: &str) -> bool {
        matches!(self.entries.get(path), Some(Entry::File(_)))
    }

    pub fn is_dir(&self, path: &str) -> bool {
        path.is_empty()
            || matches!(self.entries.get(path), Some(Entry::Dir))
            || self
                .entries
                .keys()
                .any(|candidate| candidate.starts_with(&format!("{path}/")))
    }

    pub fn reference(&self, path: &str) -> Option<&'static str> {
        if path == self.manifest.meta.entry {
            Some("entry")
        } else if self.manifest.meta.icon.as_deref() == Some(path) {
            Some("icon")
        } else {
            None
        }
    }

    pub fn tree(&self) -> Vec<TreeRow> {
        let mut dirs: BTreeSet<String> = BTreeSet::new();
        dirs.insert(String::new());
        for path in self.entries.keys() {
            let mut parent = paths::split_parent(path).0;
            loop {
                dirs.insert(parent.to_string());
                if parent.is_empty() {
                    break;
                }
                parent = paths::split_parent(parent).0;
            }
        }

        let mut rows = Vec::new();
        self.push_children(&mut rows, "", 0, &dirs);
        rows
    }

    fn push_children(
        &self,
        rows: &mut Vec<TreeRow>,
        parent: &str,
        depth: usize,
        dirs: &BTreeSet<String>,
    ) {
        let mut children: Vec<TreeRow> = Vec::new();

        for dir in dirs {
            if dir.is_empty() || paths::split_parent(dir).0 != parent {
                continue;
            }
            children.push(TreeRow {
                path: dir.clone(),
                name: paths::split_parent(dir).1.to_string(),
                depth,
                is_dir: true,
                size: 0,
                reference: self.reference(dir),
            });
        }
        for (path, entry) in &self.entries {
            if paths::split_parent(path).0 != parent {
                continue;
            }
            let Entry::File(bytes) = entry else {
                continue; // explicit directories already came from `dirs`
            };
            let (_, name) = paths::split_parent(path);
            children.push(TreeRow {
                path: path.clone(),
                name: name.to_string(),
                depth,
                is_dir: false,
                size: bytes.len() as u64,
                reference: self.reference(path),
            });
        }

        children.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.path.cmp(&b.path))
        });

        for mut child in children {
            child.depth = depth;
            let path = child.path.clone();
            let is_dir = child.is_dir;
            rows.push(child);
            if is_dir {
                self.push_children(rows, &path, depth + 1, dirs);
            }
        }
    }

    fn ensure_dir(&mut self, path: &str) -> Result<(), ProjectError> {
        if path.is_empty() {
            return Ok(());
        }
        paths::validate_entry_path(path, true)
            .map_err(|error| ProjectError::InvalidPath(error.0))?;
        if let Some(entry) = self.entries.get(path) {
            return match entry {
                Entry::Dir => Ok(()),
                Entry::File(_) => Err(ProjectError::NotADirectory(path.to_string())),
            };
        }
        let (parent, _) = paths::split_parent(path);
        self.ensure_dir(parent)?;
        self.entries.insert(path.to_string(), Entry::Dir);
        Ok(())
    }

    fn ensure_parents(&mut self, path: &str) -> Result<(), ProjectError> {
        let (parent, _) = paths::split_parent(path);
        self.ensure_dir(parent)
    }

    pub fn create_folder(&mut self, parent: &str, raw_name: &str) -> Result<String, ProjectError> {
        if !parent.is_empty() {
            self.ensure_dir(parent)?;
        }
        let name = paths::sanitize_segment(raw_name)
            .map_err(|error| ProjectError::InvalidPath(error.0))?;
        let path = paths::join(parent, &name);
        if self.entries.contains_key(&path) || self.is_dir(&path) {
            return Err(ProjectError::Collision(path));
        }
        self.entries.insert(path.clone(), Entry::Dir);
        Ok(path)
    }

    pub fn import_file(
        &mut self,
        target_dir: &str,
        raw_name: &str,
        bytes: Vec<u8>,
    ) -> Result<String, ProjectError> {
        if !target_dir.is_empty() {
            self.ensure_dir(target_dir)?;
        }
        let name = paths::sanitize_segment(raw_name)
            .map_err(|error| ProjectError::InvalidPath(error.0))?;
        let path = paths::join(target_dir, &name);
        if self.entries.contains_key(&path) || self.is_dir(&path) {
            return Err(ProjectError::Collision(path));
        }
        self.ensure_parents(&path)?;
        self.entries.insert(path.clone(), Entry::File(bytes));
        Ok(path)
    }

    pub fn rename_entry(&mut self, path: &str, raw_name: &str) -> Result<String, ProjectError> {
        let name = paths::sanitize_segment(raw_name)
            .map_err(|error| ProjectError::InvalidPath(error.0))?;
        let (parent, old_name) = paths::split_parent(path);
        if old_name == name {
            return Ok(path.to_string());
        }
        let new_path = paths::join(parent, &name);
        self.rewrite_path(path, &new_path)?;
        if let Some(field) = self.reference_field_for_prefix(path) {
            self.rewrite_references(path, &new_path, field);
        }
        Ok(new_path)
    }

    pub fn move_entry(&mut self, path: &str, new_parent: &str) -> Result<String, ProjectError> {
        let (_, name) = paths::split_parent(path);
        if !new_parent.is_empty() {
            if self.is_dir(path)
                && (new_parent == path || new_parent.starts_with(&format!("{path}/")))
            {
                return Err(ProjectError::MoveIntoItself(path.to_string()));
            }
            if !self.is_dir(new_parent) {
                return Err(ProjectError::NotADirectory(new_parent.to_string()));
            }
        }
        let new_path = paths::join(new_parent, name);
        if new_path == path {
            return Ok(new_path);
        }
        self.rewrite_path(path, &new_path)?;
        if let Some(field) = self.reference_field_for_prefix(path) {
            self.rewrite_references(path, &new_path, field);
        }
        Ok(new_path)
    }

    fn reference_field_for_prefix(&self, path: &str) -> Option<&'static str> {
        let entry = self.manifest.meta.entry.clone();
        let icon = self.manifest.meta.icon.clone();
        let under =
            |candidate: &str| candidate == path || candidate.starts_with(&format!("{path}/"));
        if under(&entry) {
            Some("entry")
        } else if icon.as_deref().is_some_and(under) {
            Some("icon")
        } else {
            None
        }
    }

    fn rewrite_references(&mut self, old: &str, new: &str, _field: &'static str) {
        if self.manifest.meta.entry == old
            || self.manifest.meta.entry.starts_with(&format!("{old}/"))
        {
            self.manifest.meta.entry = rewrite_prefix(&self.manifest.meta.entry, old, new);
        }
        if let Some(icon) = &self.manifest.meta.icon {
            if icon == old || icon.starts_with(&format!("{old}/")) {
                self.manifest.meta.icon = Some(rewrite_prefix(icon, old, new));
            }
        }
    }

    fn rewrite_path(&mut self, old: &str, new: &str) -> Result<(), ProjectError> {
        let is_dir = self.is_dir(old);
        let old_prefix = format!("{old}/");
        let new_prefix = format!("{new}/");

        let moving: Vec<(String, Entry)> = if is_dir {
            self.entries
                .iter()
                .filter(|(path, _)| *path == old || path.starts_with(&old_prefix))
                .map(|(path, entry)| (path.clone(), entry.clone()))
                .collect()
        } else {
            match self.entries.get(old) {
                Some(entry) => vec![(old.to_string(), entry.clone())],
                None => return Err(ProjectError::NotFound(old.to_string())),
            }
        };
        if moving.is_empty() {
            return Err(ProjectError::NotFound(old.to_string()));
        }

        let moving_set: BTreeSet<&str> = moving.iter().map(|(path, _)| path.as_str()).collect();
        for (path, _) in &moving {
            let target = if path == old {
                new.to_string()
            } else {
                format!("{new_prefix}{}", &path[old_prefix.len()..])
            };
            if (self.entries.contains_key(&target) || self.is_dir(&target))
                && !moving_set.contains(target.as_str())
            {
                return Err(ProjectError::Collision(target));
            }
        }

        for (path, _) in &moving {
            self.entries.remove(path);
        }
        for (path, entry) in moving {
            let target = if path == old {
                new.to_string()
            } else {
                format!("{new_prefix}{}", &path[old_prefix.len()..])
            };
            self.entries.insert(target, entry);
        }
        Ok(())
    }

    pub fn delete_entry(&mut self, path: &str) -> Result<(), ProjectError> {
        let prefix = format!("{path}/");
        let under = |candidate: &str| candidate == path || candidate.starts_with(&prefix);
        if under(&self.manifest.meta.entry) {
            return Err(ProjectError::Referenced {
                path: path.to_string(),
                field: "entry",
            });
        }
        if self.manifest.meta.icon.as_deref().is_some_and(under) {
            return Err(ProjectError::Referenced {
                path: path.to_string(),
                field: "icon",
            });
        }
        if self.is_dir(path) {
            let mut removed = false;
            let keys: Vec<String> = self
                .entries
                .keys()
                .filter(|candidate| *candidate == path || candidate.starts_with(&prefix))
                .cloned()
                .collect();
            for key in keys {
                self.entries.remove(&key);
                removed = true;
            }
            if !removed {
                return Err(ProjectError::NotFound(path.to_string()));
            }
            Ok(())
        } else if self.entries.remove(path).is_some() {
            Ok(())
        } else {
            Err(ProjectError::NotFound(path.to_string()))
        }
    }

    /// Replace an existing file entry's bytes. This is the only write path from
    /// editor buffers back into the model.
    pub fn set_file_bytes(&mut self, path: &str, bytes: Vec<u8>) -> Result<(), ProjectError> {
        match self.entries.get_mut(path) {
            Some(Entry::File(data)) => {
                *data = bytes;
                Ok(())
            }
            Some(Entry::Dir) => Err(ProjectError::NotAFile(path.to_string())),
            None => Err(ProjectError::NotFound(path.to_string())),
        }
    }

    pub fn set_entry(&mut self, path: &str) -> Result<(), ProjectError> {
        if !self.is_file(path) {
            return Err(ProjectError::NotAFile(path.to_string()));
        }
        self.manifest.meta.entry = path.to_string();
        Ok(())
    }

    pub fn set_icon(&mut self, path: &str) -> Result<(), ProjectError> {
        if !self.is_file(path) {
            return Err(ProjectError::NotAFile(path.to_string()));
        }
        if !paths::is_image_path(path) {
            return Err(ProjectError::NotAnImage(path.to_string()));
        }
        self.manifest.meta.icon = Some(path.to_string());
        Ok(())
    }

    pub fn clear_reference(&mut self, field: &str) {
        match field {
            "entry" => self.manifest.meta.entry.clear(),
            "icon" => self.manifest.meta.icon = None,
            _ => {}
        }
    }

    pub fn unreferenced_files(&self) -> Vec<&str> {
        let entry = self.manifest.meta.entry.as_str();
        let icon = self.manifest.meta.icon.as_deref();
        self.entries
            .iter()
            .filter_map(|(path, kind)| match kind {
                Entry::File(_) if path != entry && Some(path.as_str()) != icon => {
                    Some(path.as_str())
                }
                _ => None,
            })
            .collect()
    }

    pub fn validate(&self) -> ValidationReport {
        self.validate_inner(true)
    }

    pub fn validate_loaded(&self) -> ValidationReport {
        self.validate_inner(false)
    }

    fn validate_inner(&self, icon_is_error: bool) -> ValidationReport {
        let mut report = ValidationReport {
            issues: self.manifest.field_issues(),
        };

        if !self.manifest.meta.entry.is_empty() {
            match self.entries.get(&self.manifest.meta.entry) {
                Some(Entry::File(_)) => {}
                Some(Entry::Dir) => report.issues.push(Issue::error(
                    "app.meta.entry",
                    "the entry must name a file, not a folder",
                )),
                None => report.issues.push(Issue::error(
                    "app.meta.entry",
                    format!(
                        "the entry file '{}' is missing from the application",
                        self.manifest.meta.entry
                    ),
                )),
            }
        }

        if let Some(icon) = &self.manifest.meta.icon {
            let message = match self.entries.get(icon) {
                Some(Entry::File(_)) if paths::is_image_path(icon) => None,
                Some(Entry::File(_)) => Some(format!("the icon '{icon}' is not an image")),
                Some(Entry::Dir) => Some(format!("the icon '{icon}' is a folder")),
                None => Some(format!("the icon '{icon}' is missing from the application")),
            };
            if let Some(message) = message {
                report.issues.push(if icon_is_error {
                    Issue::error("app.meta.icon", message)
                } else {
                    Issue::warning("app.meta.icon", message)
                });
            }
        }

        let unreferenced = self.unreferenced_files();
        if !unreferenced.is_empty() {
            let names = unreferenced
                .iter()
                .take(4)
                .copied()
                .collect::<Vec<_>>()
                .join(", ");
            let suffix = if unreferenced.len() > 4 {
                format!(" and {} more", unreferenced.len() - 4)
            } else {
                String::new()
            };
            report.issues.push(Issue::warning(
                "app",
                format!(
                    "{} unreferenced file(s): {names}{suffix}",
                    unreferenced.len()
                ),
            ));
        }

        report
    }
}

fn rewrite_prefix(value: &str, old: &str, new: &str) -> String {
    if value == old {
        new.to_string()
    } else if let Some(rest) = value.strip_prefix(&format!("{old}/")) {
        format!("{new}/{rest}")
    } else {
        value.to_string()
    }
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
                unknown: BTreeMap::new(),
            },
            meta: AppMeta {
                license: None,
                tags: Vec::new(),
                authors: Vec::new(),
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
    fn tree_shows_folders_before_files_and_only_path_size_reference() {
        let project = project();
        let rows = project.tree();
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, vec!["assets", "icon.png", "main.crayon"]);
        assert_eq!(rows[0].depth, 0);
        assert_eq!(rows[1].depth, 1);
        assert_eq!(rows[1].size, 3);
        assert_eq!(rows[2].reference, Some("entry"));
    }

    #[test]
    fn importing_rejects_collisions_and_creates_parents() {
        let mut project = project();
        assert!(matches!(
            project.import_file("assets", "icon.png", Vec::new()),
            Err(ProjectError::Collision(_))
        ));
        project
            .import_file("assets/deep", "note.txt", Vec::new())
            .unwrap();
        assert!(project.is_dir("assets/deep"));
        assert!(project.is_file("assets/deep/note.txt"));
    }

    #[test]
    fn renaming_a_folder_rewrites_paths_and_references() {
        let mut project = project();
        project
            .rename_entry("assets", "art")
            .expect("rename folder");
        assert!(project.is_file("art/icon.png"));
        assert!(project.is_dir("art"));
        assert!(!project.entries.contains_key("assets"));
    }

    #[test]
    fn renaming_or_moving_a_referenced_file_updates_the_manifest() {
        let mut project = project();
        project.rename_entry("main.crayon", "start.crayon").unwrap();
        assert_eq!(project.manifest.meta.entry, "start.crayon");
        project.move_entry("start.crayon", "assets").unwrap();
        assert_eq!(project.manifest.meta.entry, "assets/start.crayon");
    }

    #[test]
    fn deleting_a_referenced_entry_is_blocked_until_cleared() {
        let mut project = project();
        assert!(matches!(
            project.delete_entry("main.crayon"),
            Err(ProjectError::Referenced { field: "entry", .. })
        ));
        project.clear_reference("entry");
        project.delete_entry("main.crayon").unwrap();
        assert!(!project.is_file("main.crayon"));
    }

    #[test]
    fn icons_are_images_and_set_through_the_model() {
        let mut project = project();
        project.set_icon("assets/icon.png").unwrap();
        assert_eq!(
            project.manifest.meta.icon.as_deref(),
            Some("assets/icon.png")
        );
        assert!(matches!(
            project.set_icon("main.crayon"),
            Err(ProjectError::NotAnImage(_))
        ));
    }

    #[test]
    fn moving_a_folder_into_itself_is_rejected() {
        let mut project = project();
        assert!(matches!(
            project.move_entry("assets", "assets/deep"),
            Err(ProjectError::MoveIntoItself(_))
        ));
    }
}
