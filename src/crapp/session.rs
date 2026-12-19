//! The in-memory state of an open `.crapp` project in the editor: the model,
//! the open file buffers, the tree selection, and the visible surface.

use std::collections::{BTreeMap, BTreeSet};

use crate::crapp::{CrappDocument, Entry, TreeRow};
use crate::editor::EditorDocumentState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectSurface {
    Files,
    Details,
    Asset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectPromptKind {
    NewFile,
    NewFolder,
    Rename,
}

#[derive(Clone, Debug)]
pub struct ProjectPrompt {
    pub kind: ProjectPromptKind,
    pub input: String,
    /// Char index of the caret inside `input`.
    pub cursor: usize,
    /// The prefilled name is selected; the next edit replaces it.
    pub replace_on_type: bool,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailsField {
    Id,
    Name,
    Version,
    Description,
    License,
    ApiVersion,
    Tags,
    Authors,
    Entry,
    Icon,
    Locale,
}

#[derive(Clone, Debug)]
pub struct DetailsPicker {
    pub icon: bool,
    pub items: Vec<String>,
    pub selected: usize,
}

#[derive(Clone, Debug, Default)]
pub struct ImportReport {
    pub imported: Vec<String>,
    pub errors: Vec<String>,
    pub root: Option<String>,
}

pub struct DetailsForm {
    pub focus: usize,
    /// The text field being edited, if any.
    pub editing: Option<String>,
    pub cursor: usize,
    pub scroll: f32,
    pub picker: Option<DetailsPicker>,
    pub error: Option<String>,
}

impl DetailsForm {
    pub fn new() -> Self {
        Self {
            focus: 0,
            editing: None,
            cursor: 0,
            scroll: 0.0,
            picker: None,
            error: None,
        }
    }

    pub const FIELDS: [DetailsField; 11] = [
        DetailsField::Id,
        DetailsField::Name,
        DetailsField::Version,
        DetailsField::Description,
        DetailsField::License,
        DetailsField::ApiVersion,
        DetailsField::Tags,
        DetailsField::Authors,
        DetailsField::Entry,
        DetailsField::Icon,
        DetailsField::Locale,
    ];

    pub fn field(&self) -> DetailsField {
        Self::FIELDS[self.focus.min(Self::FIELDS.len() - 1)]
    }
}

pub struct ProjectSession {
    pub document: CrappDocument,
    /// Stable identity for settings and the run cache: the `.crapp` path or a
    /// bundled source directory.
    pub key: String,
    /// The file loaded in the code editor, or `None` on the Details surface.
    pub active: Option<String>,
    /// Inactive (and committed active) file state, keyed by container path.
    pub buffers: BTreeMap<String, EditorDocumentState>,
    pub tree: Vec<TreeRow>,
    pub selection: Option<String>,
    pub collapsed_dirs: BTreeSet<String>,
    pub surface: ProjectSurface,
    pub read_only: bool,
    pub warnings: Vec<String>,
    /// Left panel view state (session-only).
    pub panel_collapsed: bool,
    pub panel_width: f32,
    pub tree_scroll: f32,
    pub prompt: Option<ProjectPrompt>,
    pub form: DetailsForm,
}

impl ProjectSession {
    pub fn new(
        document: CrappDocument,
        key: String,
        read_only: bool,
        warnings: Vec<String>,
    ) -> Self {
        let mut session = Self {
            document,
            key,
            active: None,
            buffers: BTreeMap::new(),
            tree: Vec::new(),
            selection: None,
            collapsed_dirs: BTreeSet::new(),
            surface: ProjectSurface::Files,
            read_only,
            warnings,
            panel_collapsed: false,
            panel_width: crate::config::PROJECT_PANEL_WIDTH,
            tree_scroll: 0.0,
            prompt: None,
            form: DetailsForm::new(),
        };
        session.refresh_tree();
        session
    }

    pub fn entry(&self) -> &str {
        &self.document.project.manifest.meta.entry
    }

    pub fn display_name(&self) -> String {
        self.document
            .path
            .as_deref()
            .and_then(|path| path.file_stem())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.document.project.manifest.app.name.clone())
    }

    pub fn refresh_tree(&mut self) {
        self.tree = self.document.project.tree();
        if self
            .selection
            .as_deref()
            .is_some_and(|path| !self.tree.iter().any(|row| row.path == path))
        {
            self.selection = None;
        }
    }

    pub fn member_bytes(&self, path: &str) -> Option<&[u8]> {
        match self.document.project.entries.get(path) {
            Some(Entry::File(bytes)) => Some(bytes),
            _ => None,
        }
    }

    pub fn member_text(&self, path: &str) -> Result<String, String> {
        let bytes = self
            .member_bytes(path)
            .ok_or_else(|| format!("'{path}' is not a file in this application"))?;
        String::from_utf8(bytes.to_vec())
            .map_err(|_| format!("'{path}' is a binary asset, not a text file"))
    }

    pub fn is_text(&self, path: &str) -> bool {
        self.member_text(path).is_ok()
    }

    pub fn mark_dirty(&mut self) {
        self.document.mark_dirty();
    }

    pub fn is_dirty(&self) -> bool {
        self.document.dirty || self.buffers.values().any(|buffer| buffer.modified)
    }

    /// Write every open buffer back into the project entries. The active buffer
    /// must have been committed first (`Editor::commit_active_buffer`).
    pub fn sync_buffers_into_entries(&mut self) -> Result<(), String> {
        for (path, buffer) in &self.buffers {
            let mut text = buffer.lines.join("\n");
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            self.document
                .project
                .set_file_bytes(path, text.into_bytes())
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    pub fn create_folder(&mut self, parent: &str, name: &str) -> Result<String, String> {
        let path = self
            .document
            .project
            .create_folder(parent, name)
            .map_err(|error| error.to_string())?;
        self.mark_dirty();
        self.refresh_tree();
        self.selection = Some(path.clone());
        Ok(path)
    }

    pub fn create_file(&mut self, parent: &str, name: &str) -> Result<String, String> {
        let path = self
            .document
            .project
            .import_file(parent, name, Vec::new())
            .map_err(|error| error.to_string())?;
        self.mark_dirty();
        self.refresh_tree();
        self.selection = Some(path.clone());
        Ok(path)
    }

    pub fn import_file(
        &mut self,
        parent: &str,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<String, String> {
        let path = self
            .document
            .project
            .import_file(parent, name, bytes)
            .map_err(|error| error.to_string())?;
        self.mark_dirty();
        self.refresh_tree();
        self.selection = Some(path.clone());
        Ok(path)
    }

    /// Rename a member and rewrite buffer keys / the active path.
    pub fn rename_entry(&mut self, path: &str, name: &str) -> Result<String, String> {
        let new_path = self
            .document
            .project
            .rename_entry(path, name)
            .map_err(|error| error.to_string())?;
        self.rewrite_buffer_keys(path, &new_path);
        self.mark_dirty();
        self.refresh_tree();
        self.selection = Some(new_path.clone());
        Ok(new_path)
    }

    pub fn delete_entry(&mut self, path: &str) -> Result<(), String> {
        self.document
            .project
            .delete_entry(path)
            .map_err(|error| error.to_string())?;
        let prefix = format!("{path}/");
        self.buffers
            .retain(|key, _| key != path && !key.starts_with(&prefix));
        if self
            .active
            .as_deref()
            .is_some_and(|active| active == path || active.starts_with(&prefix))
        {
            self.active = None;
        }
        if self
            .selection
            .as_deref()
            .is_some_and(|selected| selected == path || selected.starts_with(&prefix))
        {
            self.selection = None;
        }
        self.mark_dirty();
        self.refresh_tree();
        Ok(())
    }

    /// Move a member into `new_parent` and rewrite buffer keys / the active path.
    pub fn move_entry(&mut self, path: &str, new_parent: &str) -> Result<String, String> {
        let new_path = self
            .document
            .project
            .move_entry(path, new_parent)
            .map_err(|error| error.to_string())?;
        self.rewrite_buffer_keys(path, &new_path);
        self.mark_dirty();
        self.refresh_tree();
        self.selection = Some(new_path.clone());
        Ok(new_path)
    }

    fn rewrite_buffer_keys(&mut self, old: &str, new: &str) {
        let prefix = format!("{old}/");
        let mut moved = Vec::new();
        for (key, buffer) in std::mem::take(&mut self.buffers) {
            let target = if key == old {
                new.to_string()
            } else if key.starts_with(&prefix) {
                format!("{new}/{}", &key[prefix.len()..])
            } else {
                moved.push((key, buffer));
                continue;
            };
            moved.push((target, buffer));
        }
        self.buffers = moved.into_iter().collect();
        if let Some(active) = &self.active {
            if active == old {
                self.active = Some(new.to_string());
            } else if let Some(rest) = active.strip_prefix(&prefix) {
                self.active = Some(format!("{new}/{rest}"));
            }
        }
    }

    pub fn set_entry(&mut self, path: &str) -> Result<(), String> {
        self.document
            .project
            .set_entry(path)
            .map_err(|error| error.to_string())?;
        self.mark_dirty();
        self.refresh_tree();
        Ok(())
    }

    pub fn set_icon(&mut self, path: &str) -> Result<(), String> {
        self.document
            .project
            .set_icon(path)
            .map_err(|error| error.to_string())?;
        self.mark_dirty();
        self.refresh_tree();
        Ok(())
    }

    pub fn clear_reference(&mut self, field: &str) {
        self.document.project.clear_reference(field);
        self.mark_dirty();
        self.refresh_tree();
    }

    /// Directories that a file can be moved into: the root plus every folder.
    pub fn directories(&self) -> Vec<(String, String)> {
        let mut dirs = vec![(String::new(), "(Top Level)".to_string())];
        for row in &self.tree {
            if row.is_dir {
                dirs.push((row.path.clone(), row.path.clone()));
            }
        }
        dirs
    }

    /// Visible tree rows after applying folder collapse.
    pub fn visible_rows(&self) -> Vec<&TreeRow> {
        let mut rows = Vec::new();
        let mut skip_depth: Option<usize> = None;
        for row in &self.tree {
            if let Some(depth) = skip_depth {
                if row.depth > depth {
                    continue;
                }
                skip_depth = None;
            }
            rows.push(row);
            if row.is_dir && self.collapsed_dirs.contains(&row.path) {
                skip_depth = Some(row.depth);
            }
        }
        rows
    }

    pub fn toggle_collapsed(&mut self, path: &str) {
        if !self.collapsed_dirs.remove(path) {
            self.collapsed_dirs.insert(path.to_string());
        }
    }

    pub fn form_value(&self, field: DetailsField) -> String {
        let manifest = &self.document.project.manifest;
        match field {
            DetailsField::Id => manifest.app.id.clone(),
            DetailsField::Name => manifest.app.name.clone(),
            DetailsField::Version => manifest.app.version.clone(),
            DetailsField::Description => manifest.app.description.clone(),
            DetailsField::License => manifest.meta.license.clone().unwrap_or_default(),
            DetailsField::ApiVersion => manifest.api_version.to_string(),
            DetailsField::Tags => manifest.meta.tags.join(", "),
            DetailsField::Authors => manifest.meta.authors.join(", "),
            DetailsField::Entry => manifest.meta.entry.clone(),
            DetailsField::Icon => manifest.meta.icon.clone().unwrap_or_default(),
            DetailsField::Locale => manifest
                .localization
                .as_ref()
                .map(|localization| localization.locale.clone())
                .unwrap_or_default(),
        }
    }

    pub fn commit_form(&mut self, field: DetailsField, value: &str) -> Result<(), String> {
        let value = value.trim().to_string();
        {
            let manifest = &mut self.document.project.manifest;
            match field {
                DetailsField::Id => manifest.app.id = value,
                DetailsField::Name => manifest.app.name = value,
                DetailsField::Version => manifest.app.version = value,
                DetailsField::Description => manifest.app.description = value,
                DetailsField::License => {
                    manifest.meta.license = (!value.is_empty()).then_some(value)
                }
                DetailsField::ApiVersion => match value.as_str() {
                    "1" => manifest.api_version = 1,
                    "2" => manifest.api_version = 2,
                    _ => return Err("choose API version 1 or 2".to_string()),
                },
                DetailsField::Tags => manifest.meta.tags = split_list(&value),
                DetailsField::Authors => manifest.meta.authors = split_list(&value),
                DetailsField::Entry => {
                    if value.is_empty() {
                        return Err("choose an entry file".to_string());
                    }
                    self.document
                        .project
                        .set_entry(&value)
                        .map_err(|error| error.to_string())?;
                }
                DetailsField::Icon => {
                    if value.is_empty() {
                        self.document.project.manifest.meta.icon = None;
                    } else {
                        self.document
                            .project
                            .set_icon(&value)
                            .map_err(|error| error.to_string())?;
                    }
                }
                DetailsField::Locale => {
                    if value.is_empty() {
                        self.document.project.manifest.localization = None;
                    } else {
                        let mut localization = self
                            .document
                            .project
                            .manifest
                            .localization
                            .clone()
                            .unwrap_or_else(|| crate::crapp::Localization {
                                locale: value.clone(),
                                language: Default::default(),
                                unknown: Default::default(),
                            });
                        localization.locale = value.clone();
                        self.document.project.manifest.localization = Some(localization);
                    }
                }
            }
        }
        self.mark_dirty();
        self.refresh_tree();
        let report = self.document.project.validate();
        self.form.error = report
            .first_error()
            .map(|issue| format!("{}: {}", issue.field, issue.message));
        Ok(())
    }

    /// Import a file or directory tree from the filesystem. Files keep their
    /// names; directories merge with existing folders of the same name.
    pub fn import_external_path(
        &mut self,
        target_dir: &str,
        source: &std::path::Path,
    ) -> ImportReport {
        let mut report = ImportReport::default();
        self.import_path(target_dir, source, 0, true, &mut report);
        if !report.imported.is_empty() {
            self.mark_dirty();
            self.refresh_tree();
            self.selection = report
                .root
                .clone()
                .or_else(|| report.imported.last().cloned());
        }
        report
    }

    fn import_path(
        &mut self,
        parent: &str,
        source: &std::path::Path,
        depth: usize,
        at_root: bool,
        report: &mut ImportReport,
    ) {
        if depth > 64 {
            report.errors.push(format!(
                "{}: folders are nested too deeply",
                source.display()
            ));
            return;
        }
        let meta = match std::fs::symlink_metadata(source) {
            Ok(meta) => meta,
            Err(error) => {
                report.errors.push(format!("{}: {error}", source.display()));
                return;
            }
        };
        if meta.file_type().is_symlink() {
            report
                .errors
                .push(format!("{}: symbolic links are skipped", source.display()));
            return;
        }
        let Some(name) = source.file_name().and_then(|name| name.to_str()) else {
            report
                .errors
                .push(format!("{}: the name is not valid UTF-8", source.display()));
            return;
        };
        let Ok(clean) = crate::crapp::paths::sanitize_segment(name) else {
            report.errors.push(format!(
                "{}: the name is not a valid entry name",
                source.display()
            ));
            return;
        };
        if meta.is_dir() {
            let path = crate::crapp::paths::join(parent, &clean);
            if !self.document.project.is_dir(&path) {
                if let Err(error) = self.document.project.create_folder(parent, &clean) {
                    report.errors.push(format!("{}: {error}", source.display()));
                    return;
                }
            }
            if report.root.is_none() {
                report.root = Some(path.clone());
            }
            let mut children: Vec<_> = match std::fs::read_dir(source) {
                Ok(entries) => entries.filter_map(Result::ok).collect(),
                Err(error) => {
                    report.errors.push(format!("{}: {error}", source.display()));
                    return;
                }
            };
            children.sort_by_key(|entry| entry.file_name());
            for child in children {
                let child_name = child.file_name();
                if at_root && child_name == "manifest.toml" {
                    continue;
                }
                self.import_path(&path, &child.path(), depth + 1, false, report);
            }
        } else if meta.is_file() {
            if at_root && name == "manifest.toml" {
                return;
            }
            match std::fs::read(source) {
                Ok(bytes) => match self.document.project.import_file(parent, &clean, bytes) {
                    Ok(path) => {
                        report.imported.push(path.clone());
                        if report.root.is_none() {
                            report.root = Some(path);
                        }
                    }
                    Err(error) => {
                        report.errors.push(format!("{}: {error}", source.display()));
                    }
                },
                Err(error) => {
                    report.errors.push(format!("{}: {error}", source.display()));
                }
            }
        }
    }

    pub fn picker_items(&self, icon: bool) -> Vec<String> {
        self.document
            .project
            .entries
            .iter()
            .filter(|(path, entry)| {
                matches!(entry, Entry::File(_))
                    && (!icon || crate::crapp::paths::is_image_path(path))
            })
            .map(|(path, _)| path.clone())
            .collect()
    }
}

fn split_list(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    for item in value.split(',') {
        let item = item.trim();
        if !item.is_empty() && !out.iter().any(|seen: &String| seen == item) {
            out.push(item.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> ProjectSession {
        let locales = crate::i18n::LocaleRegistry::load(None);
        let project = crate::crapp::default_project(&locales.english()).unwrap();
        let document = crate::crapp::CrappDocument::new(project, None);
        ProjectSession::new(document, "test.crapp".to_string(), false, Vec::new())
    }

    #[test]
    fn form_edits_update_the_manifest_and_validate() {
        let mut session = session();
        session.commit_form(DetailsField::Name, "My Game").unwrap();
        assert_eq!(session.document.project.manifest.app.name, "My Game");
        session.commit_form(DetailsField::Version, "nope").unwrap();
        assert!(session.form.error.is_some());
        session.commit_form(DetailsField::Version, "1.2.3").unwrap();
        assert!(session.form.error.is_none());
        session
            .commit_form(DetailsField::Tags, "game, drawing, game")
            .unwrap();
        assert_eq!(
            session.document.project.manifest.meta.tags,
            vec!["game", "drawing"]
        );
        session.commit_form(DetailsField::Locale, "fr").unwrap();
        let localization = session
            .document
            .project
            .manifest
            .localization
            .as_ref()
            .unwrap();
        assert_eq!(localization.locale, "fr");
        session.commit_form(DetailsField::Locale, "en").unwrap();
        assert_eq!(
            session
                .document
                .project
                .manifest
                .localization
                .as_ref()
                .unwrap()
                .locale,
            "en"
        );
    }

    #[test]
    fn imports_files_and_folders_recursively() {
        let mut session = session();
        let base = std::env::temp_dir().join(format!(
            "crayon-import-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sub")).unwrap();
        std::fs::write(base.join("a.txt"), b"a").unwrap();
        std::fs::write(base.join("sub/b.txt"), b"b").unwrap();
        std::fs::write(base.join("manifest.toml"), b"skip").unwrap();
        let report = session.import_external_path("", &base);
        let _ = std::fs::remove_dir_all(&base);
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        let entries = &session.document.project.entries;
        assert!(entries.keys().any(|path| path.ends_with("a.txt")));
        assert!(entries.keys().any(|path| path.ends_with("sub/b.txt")));
        assert!(!entries.keys().any(|path| path.ends_with("manifest.toml")));
    }

    #[test]
    fn buffers_sync_into_entries() {
        let mut session = session();
        let mut state = crate::editor::EditorDocumentState::from_source("pen red\n", 0);
        state.lines = vec!["pen blue".to_string()];
        session.buffers.insert("main.crayon".to_string(), state);
        session.sync_buffers_into_entries().unwrap();
        assert_eq!(session.member_text("main.crayon").unwrap(), "pen blue\n");
    }
}
