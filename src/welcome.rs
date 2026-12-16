//! Shared welcome-screen model. Platform UI shells (AppKit on macOS, winit
//! elsewhere, UIKit later) render this snapshot and emit `WelcomeAction`s; the
//! app performs the actions through its normal document paths.

use crate::i18n::LocaleData;
use crate::storage;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WelcomeAction {
    New(crate::editor::Language),
    Open,
    OpenPath(String),
    Tutorial,
    Reference,
    Settings,
    OpenFolder,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Share(String),
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Delete(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeEntryKind {
    UserScript,
    Game,
    Tutorial,
    Reference,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WelcomeEntry {
    pub label: String,
    pub path: Option<String>,
    pub kind: WelcomeEntryKind,
}

impl WelcomeEntry {
    pub fn action(&self) -> Option<WelcomeAction> {
        match self.kind {
            WelcomeEntryKind::UserScript | WelcomeEntryKind::Game => {
                self.path.clone().map(WelcomeAction::OpenPath)
            }
            WelcomeEntryKind::Tutorial => Some(WelcomeAction::Tutorial),
            WelcomeEntryKind::Reference => Some(WelcomeAction::Reference),
        }
    }

    /// User-script rows only, and only while the file is a writable user script.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn is_shareable(&self) -> bool {
        self.kind == WelcomeEntryKind::UserScript
            && self.path.as_deref().is_some_and(|path| {
                crate::file_ops::script_status(Some(std::path::Path::new(path))).is_user()
            })
    }

    /// User-script rows only, and only while the file is a writable user script.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn is_deletable(&self) -> bool {
        self.kind == WelcomeEntryKind::UserScript
            && self.path.as_deref().is_some_and(|path| {
                crate::file_ops::script_status(Some(std::path::Path::new(path))).is_user()
            })
    }
}

#[derive(Clone, Debug)]
pub struct WelcomeSnapshot {
    pub title: String,
    pub subtitle: String,
    pub new_crayon: String,
    pub new_lua: String,
    pub open: String,
    pub settings: String,
    pub open_folder: String,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub share: String,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub delete: String,
    pub user_scripts_label: String,
    pub user_scripts_empty: String,
    pub included_label: String,
    pub copy_hint: String,
    pub user_scripts: Vec<WelcomeEntry>,
    pub included: Vec<WelcomeEntry>,
}

impl WelcomeSnapshot {
    pub fn new(locale: &LocaleData) -> Self {
        let user_scripts = storage::list_user_scripts()
            .into_iter()
            .map(|script| WelcomeEntry {
                label: script.label,
                path: Some(script.path),
                kind: WelcomeEntryKind::UserScript,
            })
            .collect();
        let games = crate::list_games();
        let tutorial =
            crate::tutorial_path(&locale.code).map(|path| path.to_string_lossy().into_owned());
        let included = included_entries(locale, games, tutorial);
        Self::from_parts(locale, user_scripts, included)
    }

    pub(crate) fn from_parts(
        locale: &LocaleData,
        user_scripts: Vec<WelcomeEntry>,
        included: Vec<WelcomeEntry>,
    ) -> Self {
        #[cfg(target_os = "macos")]
        let open_folder = locale.app_text("welcome.open_in_finder");
        #[cfg(not(target_os = "macos"))]
        let open_folder = locale.app_text("welcome.open_folder");
        Self {
            title: "Crayon".to_string(),
            subtitle: locale.app_text("welcome.subtitle"),
            new_crayon: locale.app_text("menu.new_crayon"),
            new_lua: locale.app_text("menu.new_lua"),
            open: locale.app_text("menu.open"),
            settings: locale.app_text("menu.settings"),
            open_folder,
            share: locale.app_text("menu.share"),
            delete: locale.app_text("menu.delete"),
            user_scripts_label: locale.app_text("welcome.your_scripts"),
            user_scripts_empty: locale.app_text("welcome.no_scripts"),
            included_label: locale.app_text("welcome.included"),
            copy_hint: locale.app_text("welcome.copy_hint"),
            user_scripts,
            included,
        }
    }
}

/// Bundled entries in display order: games, the localized tutorial, then the
/// Lua API Reference. Nothing else belongs here.
pub(crate) fn included_entries(
    locale: &LocaleData,
    games: Vec<(String, String)>,
    tutorial: Option<String>,
) -> Vec<WelcomeEntry> {
    let mut entries: Vec<WelcomeEntry> = games
        .into_iter()
        .map(|(label, path)| WelcomeEntry {
            label,
            path: Some(path),
            kind: WelcomeEntryKind::Game,
        })
        .collect();
    if let Some(path) = tutorial {
        entries.push(WelcomeEntry {
            label: locale.app_text("menu.tutorial"),
            path: Some(path),
            kind: WelcomeEntryKind::Tutorial,
        });
    }
    entries.push(WelcomeEntry {
        label: locale.app_text("menu.reference"),
        path: None,
        kind: WelcomeEntryKind::Reference,
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn french() -> std::sync::Arc<LocaleData> {
        crate::i18n::LocaleRegistry::embedded()
            .resolve("fr")
            .expect("french")
    }

    #[test]
    fn included_entries_are_games_then_tutorial_then_reference() {
        let locale = french();
        let entries = included_entries(
            &locale,
            vec![("f1".into(), "/games/f1.lua".into())],
            Some("/examples/tutorial.fr.crayon".into()),
        );
        let kinds: Vec<WelcomeEntryKind> = entries.iter().map(|entry| entry.kind).collect();
        assert_eq!(
            kinds,
            vec![
                WelcomeEntryKind::Game,
                WelcomeEntryKind::Tutorial,
                WelcomeEntryKind::Reference
            ]
        );
        assert_eq!(entries[1].label, "Tutoriel");
        assert_eq!(entries[2].label, "Référence de l'API Lua");
        assert_eq!(
            entries[0].action(),
            Some(WelcomeAction::OpenPath("/games/f1.lua".into()))
        );
        assert_eq!(entries[1].action(), Some(WelcomeAction::Tutorial));
        assert_eq!(entries[2].action(), Some(WelcomeAction::Reference));
    }

    #[test]
    fn included_entries_omit_tutorial_when_missing() {
        let entries = included_entries(&french(), Vec::new(), None);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, WelcomeEntryKind::Reference);
    }

    #[test]
    fn snapshot_uses_localized_headings_and_hints() {
        let locale = french();
        let snapshot = WelcomeSnapshot::from_parts(
            &locale,
            Vec::new(),
            included_entries(&locale, Vec::new(), None),
        );
        assert_eq!(snapshot.title, "Crayon");
        assert_eq!(snapshot.new_crayon, "Nouveau Crayon");
        assert_eq!(snapshot.user_scripts_label, "Vos scripts");
        assert_eq!(snapshot.included_label, "Inclus");
        assert!(snapshot.user_scripts_empty.contains("script"));
        assert!(!snapshot.copy_hint.is_empty());
        assert_eq!(snapshot.share, "Partager…");
        #[cfg(target_os = "macos")]
        assert_eq!(snapshot.open_folder, "Ouvrir dans le Finder");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(snapshot.open_folder, "Ouvrir le dossier");
    }

    #[test]
    fn only_user_script_entries_can_be_shareable() {
        let game = WelcomeEntry {
            label: "game.lua".into(),
            path: Some("/tmp/game.lua".into()),
            kind: WelcomeEntryKind::Game,
        };
        assert!(!game.is_shareable());

        let user = WelcomeEntry {
            label: "mine.crayon".into(),
            path: Some("/tmp/mine.crayon".into()),
            kind: WelcomeEntryKind::UserScript,
        };
        // A path outside the real Crayon folder is not a user script.
        assert!(!user.is_shareable());
    }

    #[test]
    fn user_script_entries_open_their_path() {
        let entry = WelcomeEntry {
            label: "mine.crayon".into(),
            path: Some("/docs/mine.crayon".into()),
            kind: WelcomeEntryKind::UserScript,
        };
        assert_eq!(
            entry.action(),
            Some(WelcomeAction::OpenPath("/docs/mine.crayon".into()))
        );
    }
}
