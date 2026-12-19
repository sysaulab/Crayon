//! The `[localization]` manifest tables: language-surface aliases only.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use unicode_normalization::UnicodeNormalization;

use crate::crayon_lang::{is_word_continue, is_word_start};
use crate::lang_spec;

use super::manifest::Issue;
#[cfg(test)]
use super::manifest::Severity;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Localization {
    pub locale: String,
    pub language: BTreeMap<String, String>,
    pub unknown: BTreeMap<String, toml::Value>,
}

/// Every canonical word the host can localize, deduplicated and sorted.
///
/// The flat manifest keys by spelling only, so words that appear in more than
/// one `lang_spec` group (`left`, `right`, `up`, `down`, `lt`, `rt`) appear
/// once.
pub fn canonical_identifiers() -> &'static [&'static str] {
    static CATALOG: OnceLock<Vec<&'static str>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut words = BTreeSet::new();
        for group in [
            lang_spec::KEYWORDS,
            lang_spec::PRIMARY_COMMANDS,
            lang_spec::KEY_NAMES,
            lang_spec::GAMEPAD_BUTTONS,
            lang_spec::GAMEPAD_AXES,
            lang_spec::MOUSE_BUTTONS,
            lang_spec::TEXT_STYLES,
        ] {
            words.extend(group.iter().copied());
        }
        words.into_iter().collect()
    })
}

pub fn is_known_canonical(word: &str) -> bool {
    canonical_identifiers().binary_search(&word).is_ok()
}

/// A manifest alias must be an NFC Crayon identifier.
pub fn is_valid_alias(alias: &str) -> bool {
    if alias.is_empty() || alias.nfc().collect::<String>() != alias {
        return false;
    }
    let mut chars = alias.chars();
    matches!(chars.next(), Some(first) if is_word_start(first)) && chars.all(is_word_continue)
}

fn valid_identifier(word: &str) -> bool {
    let mut chars = word.chars();
    matches!(chars.next(), Some(first) if is_word_start(first)) && chars.all(is_word_continue)
}

pub fn validate(localization: &Localization) -> Vec<Issue> {
    let mut issues = Vec::new();

    // `locale` is free-form metadata: it does not affect transpilation and may
    // be any string. No validation is applied.
    let mut canonical = BTreeSet::new();
    canonical.extend(canonical_identifiers().iter().copied());
    canonical.extend(localization.language.keys().map(String::as_str));

    // Single-locale alias table: canonical word -> alias.
    let mut aliases: BTreeMap<String, String> = BTreeMap::new();

    for (canonical_word, alias) in &localization.language {
        if !valid_identifier(canonical_word) {
            issues.push(Issue::error(
                "localization.language",
                format!("'{canonical_word}' is not a valid canonical identifier"),
            ));
            continue;
        }
        if !is_known_canonical(canonical_word) {
            issues.push(Issue::warning(
                "localization.language",
                format!(
                    "'{canonical_word}' is not a known localizable identifier; it will be kept"
                ),
            ));
        }
        if alias.is_empty() {
            continue;
        }
        if !is_valid_alias(alias) {
            issues.push(Issue::error(
                "localization.language",
                format!("'{alias}' is not a valid Crayon identifier"),
            ));
            continue;
        }
        if canonical.contains(alias.as_str()) {
            issues.push(Issue::error(
                "localization.language",
                format!("the alias '{alias}' is already a canonical identifier"),
            ));
        }
        if let Some(previous) = aliases.insert(alias.clone(), canonical_word.clone()) {
            issues.push(Issue::error(
                "localization.language",
                format!("the alias '{alias}' is already used for '{previous}' in this locale"),
            ));
        }
    }

    issues
}

#[cfg(test)]
pub fn error_issues(issues: &[Issue]) -> Option<&Issue> {
    issues
        .iter()
        .find(|issue| issue.severity == Severity::Error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn localization() -> Localization {
        Localization {
            locale: "en".to_string(),
            language: BTreeMap::new(),
            unknown: BTreeMap::new(),
        }
    }

    #[test]
    fn catalog_is_deduplicated_and_contains_keywords_and_values() {
        let catalog = canonical_identifiers();
        assert!(catalog.contains(&"loop"));
        assert!(catalog.contains(&"pen"));
        assert!(catalog.contains(&"left"));
        assert_eq!(catalog.iter().filter(|word| **word == "left").count(), 1);
    }

    #[test]
    fn aliases_follow_crayon_identifier_rules() {
        assert!(is_valid_alias("dis"));
        assert!(is_valid_alias("කියන්න"));
        assert!(!is_valid_alias(""));
        assert!(!is_valid_alias("two words"));
        assert!(!is_valid_alias("2fa"));
        assert!(!is_valid_alias("a-b"));
    }

    #[test]
    fn locale_accepts_any_string() {
        let mut value = localization();
        value.locale = "not_a_tag".to_string();
        assert!(error_issues(&validate(&value)).is_none());
    }

    #[test]
    fn aliases_collide_with_canonicals_and_each_other() {
        let mut value = localization();
        value.language.insert("pen".to_string(), "pen".to_string());
        assert!(error_issues(&validate(&value)).is_some());

        value.language.clear();
        value
            .language
            .insert("pen".to_string(), "crayon".to_string());
        value
            .language
            .insert("circle".to_string(), "crayon".to_string());
        assert!(error_issues(&validate(&value)).is_some());
    }

    #[test]
    fn unknown_canonical_words_only_warn() {
        let mut value = localization();
        value.language.insert("say".to_string(), "dis".to_string());
        let issues = validate(&value);
        assert!(error_issues(&issues).is_none());
        assert!(issues
            .iter()
            .any(|issue| issue.severity == Severity::Warning));
    }

    #[test]
    fn locale_does_not_affect_validation() {
        let mut value = localization();
        value.locale = "anything goes".to_string();
        value
            .language
            .insert("pen".to_string(), "crayon".to_string());
        assert!(error_issues(&validate(&value)).is_none());
    }
}
