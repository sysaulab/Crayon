//! Shared welcome-screen model: a kids-friendly list of projects.
//!
//! Platform UI shells render this snapshot and emit `WelcomeAction`s; the app
//! performs the actions through its normal project paths.

use crate::i18n::LocaleData;
use crate::storage;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WelcomeAction {
    NewProject,
    Open,
    OpenProject(String),
    PlayProject(String),
    OpenBundled(String),
    PlayBundled(String),
    Tutorial,
    Manual,
    Reference,
    Settings,
    OpenFolder,
    Share(String),
    Delete(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeEntryKind {
    UserProject,
    BundledProject,
    Tutorial,
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WelcomeEntry {
    pub label: String,
    pub path: Option<String>,
    /// Bundled source-directory stem.
    pub stem: Option<String>,
    pub kind: WelcomeEntryKind,
    pub description: String,
    pub version: String,
    pub authors: Vec<String>,
    pub tags: Vec<String>,
    pub entry: String,
    pub read_only: bool,
}

impl WelcomeEntry {
    pub fn open_action(&self) -> WelcomeAction {
        match self.kind {
            WelcomeEntryKind::UserProject => self
                .path
                .clone()
                .map(WelcomeAction::PlayProject)
                .unwrap_or(WelcomeAction::Open),
            WelcomeEntryKind::BundledProject => self
                .stem
                .clone()
                .map(WelcomeAction::PlayBundled)
                .unwrap_or(WelcomeAction::Open),
            WelcomeEntryKind::Tutorial => WelcomeAction::Tutorial,
            WelcomeEntryKind::Manual => WelcomeAction::Manual,
        }
    }

    /// Edit opens the project editor; bundled projects are copied first.
    pub fn edit_action(&self) -> WelcomeAction {
        match self.kind {
            WelcomeEntryKind::UserProject => self
                .path
                .clone()
                .map(WelcomeAction::OpenProject)
                .unwrap_or(WelcomeAction::Open),
            WelcomeEntryKind::BundledProject => self
                .stem
                .clone()
                .map(WelcomeAction::OpenBundled)
                .unwrap_or(WelcomeAction::Open),
            WelcomeEntryKind::Tutorial => self
                .stem
                .clone()
                .map(WelcomeAction::OpenBundled)
                .unwrap_or(WelcomeAction::Tutorial),
            WelcomeEntryKind::Manual => WelcomeAction::Manual,
        }
    }

    /// One secondary line for a list row, derived only from manifest data.
    pub fn summary(&self) -> String {
        if !self.description.trim().is_empty() {
            return self.description.clone();
        }
        let mut parts = Vec::new();
        if !self.version.is_empty() {
            parts.push(format!("v{}", self.version));
        }
        if !self.authors.is_empty() {
            parts.push(self.authors.join(", "));
        }
        if !self.tags.is_empty() {
            parts.push(self.tags.join(" · "));
        }
        parts.join(" · ")
    }

    pub fn can_share(&self) -> bool {
        self.kind == WelcomeEntryKind::UserProject && self.path.is_some()
    }

    pub fn can_delete(&self) -> bool {
        self.kind == WelcomeEntryKind::UserProject && self.path.is_some()
    }
}

#[derive(Clone, Debug)]
pub struct WelcomeSnapshot {
    pub title: String,
    pub new_project: String,
    pub open: String,
    pub settings: String,
    pub open_folder: String,
    pub play: String,
    pub edit: String,
    pub share: String,
    pub delete: String,
    pub list_label: String,
    pub details_label: String,
    pub user_label: String,
    pub bundled_label: String,
    pub learn_label: String,
    pub empty: String,
    pub details_hint: String,
    pub read_only: String,
    pub entry_label: String,
    pub user_projects: Vec<WelcomeEntry>,
    pub bundled_projects: Vec<WelcomeEntry>,
    pub learn: Vec<WelcomeEntry>,
}

impl WelcomeSnapshot {
    pub fn new(locale: &LocaleData) -> Self {
        let user_projects = storage::list_user_projects()
            .into_iter()
            .map(|project| WelcomeEntry {
                label: project.label,
                path: Some(project.path),
                stem: None,
                kind: WelcomeEntryKind::UserProject,
                description: project.description,
                version: project.version,
                authors: project.authors,
                tags: project.tags,
                entry: project.entry,
                read_only: false,
            })
            .collect();
        let bundled_projects = crate::bundled::list()
            .into_iter()
            .filter(|project| !project.stem.starts_with("tutorial"))
            .map(|project| WelcomeEntry {
                label: project.name,
                path: None,
                stem: Some(project.stem),
                kind: WelcomeEntryKind::BundledProject,
                description: project.description,
                version: project.version,
                authors: project.authors,
                tags: project.tags,
                entry: project.entry,
                read_only: true,
            })
            .collect();
        let mut learn = Vec::new();
        if let Some(tutorial) = crate::bundled::tutorial_for(&locale.code) {
            learn.push(WelcomeEntry {
                label: locale.app_text("menu.tutorial"),
                path: None,
                stem: Some(tutorial.stem),
                kind: WelcomeEntryKind::Tutorial,
                description: tutorial.description,
                version: tutorial.version,
                authors: tutorial.authors,
                tags: tutorial.tags,
                entry: tutorial.entry,
                read_only: true,
            });
        }
        learn.push(WelcomeEntry {
            label: locale.app_text("menu.manual"),
            path: None,
            stem: None,
            kind: WelcomeEntryKind::Manual,
            description: locale.app_text("welcome.manual_description"),
            version: String::new(),
            authors: Vec::new(),
            tags: Vec::new(),
            entry: String::new(),
            read_only: true,
        });
        Self {
            title: "Crayon".to_string(),
            new_project: locale.app_text("menu.new_crapp"),
            open: locale.app_text("menu.open"),
            settings: locale.app_text("menu.settings"),
            open_folder: {
                #[cfg(target_os = "macos")]
                {
                    locale.app_text("welcome.open_in_finder")
                }
                #[cfg(not(target_os = "macos"))]
                {
                    locale.app_text("welcome.open_folder")
                }
            },
            play: locale.app_text("welcome.play"),
            edit: locale.app_text("welcome.edit"),
            share: locale.app_text("menu.share"),
            delete: locale.app_text("menu.delete"),
            list_label: locale.app_text("welcome.projects"),
            details_label: locale.app_text("welcome.project_details"),
            user_label: locale.app_text("welcome.your_projects"),
            bundled_label: locale.app_text("welcome.bundled_projects"),
            learn_label: locale.app_text("welcome.learn"),
            empty: locale.app_text("welcome.no_projects"),
            details_hint: locale.app_text("welcome.details_hint"),
            read_only: locale.app_text("welcome.read_only"),
            entry_label: locale.app_text("crapp.entry"),
            user_projects,
            bundled_projects,
            learn,
        }
    }

    /// All list rows in display order, including the group headings used by
    /// the list renderer.
    pub fn rows(&self) -> Vec<WelcomeRow> {
        let mut rows = Vec::new();
        for (label, entries) in [
            (&self.user_label, &self.user_projects),
            (&self.bundled_label, &self.bundled_projects),
            (&self.learn_label, &self.learn),
        ] {
            if entries.is_empty() {
                continue;
            }
            rows.push(WelcomeRow::Heading(label.clone()));
            for (index, entry) in entries.iter().enumerate() {
                rows.push(WelcomeRow::Entry {
                    label: label.clone(),
                    index,
                    entry: entry.clone(),
                });
            }
        }
        rows
    }

    pub fn entry(&self, group: &str, index: usize) -> Option<&WelcomeEntry> {
        let entries = if group == self.user_label {
            &self.user_projects
        } else if group == self.bundled_label {
            &self.bundled_projects
        } else {
            &self.learn
        };
        entries.get(index)
    }
}

#[derive(Clone, Debug)]
pub enum WelcomeRow {
    Heading(String),
    Entry {
        label: String,
        index: usize,
        entry: WelcomeEntry,
    },
}
