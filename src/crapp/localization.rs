//! The `[localization]` manifest tables: language-surface aliases only.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use language_tags::LanguageTag;
use unicode_normalization::UnicodeNormalization;

use crate::crayon_lang::{is_word_continue, is_word_start};
use crate::lang_spec;

use super::manifest::Issue;
#[cfg(test)]
use super::manifest::Severity;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Localization {
    pub default: String,
    pub supported: Vec<String>,
    pub language: BTreeMap<String, BTreeMap<String, String>>,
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

pub fn normalized_language(tag: &str) -> Option<String> {
    language_key(tag)
}

fn language_key(tag: &str) -> Option<String> {
    LanguageTag::parse(tag)
        .ok()
        .map(|tag| tag.to_string().to_ascii_lowercase())
}

fn valid_identifier(word: &str) -> bool {
    let mut chars = word.chars();
    matches!(chars.next(), Some(first) if is_word_start(first)) && chars.all(is_word_continue)
}

pub fn validate(localization: &Localization) -> Vec<Issue> {
    let mut issues = Vec::new();

    let default = match language_key(&localization.default) {
        Some(tag) => tag,
        None => {
            issues.push(Issue::error(
                "localization.default",
                format!(
                    "'{}' is not a valid BCP 47 language tag",
                    localization.default
                ),
            ));
            String::new()
        }
    };

    let mut supported = BTreeSet::new();
    for tag in &localization.supported {
        match language_key(tag) {
            Some(normalized) => {
                if !supported.insert(normalized) {
                    issues.push(Issue::error(
                        "localization.supported",
                        format!("the language '{tag}' is listed more than once"),
                    ));
                }
            }
            None => issues.push(Issue::error(
                "localization.supported",
                format!("'{tag}' is not a valid BCP 47 language tag"),
            )),
        }
    }

    if localization.supported.is_empty() {
        issues.push(Issue::error(
            "localization.supported",
            "add at least one supported language",
        ));
    } else if !default.is_empty() && !supported.contains(&default) {
        issues.push(Issue::error(
            "localization.default",
            format!(
                "the default language '{}' must also be in the supported list",
                localization.default
            ),
        ));
    }

    let mut canonical = BTreeSet::new();
    canonical.extend(canonical_identifiers().iter().copied());
    canonical.extend(localization.language.keys().map(String::as_str));

    // locale -> alias -> canonical word, for collision reporting.
    let mut aliases_in_locale: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();

    for (canonical_word, translations) in &localization.language {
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

        for (locale, alias) in translations {
            let Some(normalized_locale) = language_key(locale) else {
                issues.push(Issue::error(
                    format!("localization.language.{canonical_word}.{locale}"),
                    format!("'{locale}' is not a valid BCP 47 language tag"),
                ));
                continue;
            };
            if !supported.contains(&normalized_locale) {
                issues.push(Issue::error(
                    format!("localization.language.{canonical_word}.{locale}"),
                    format!(
                        "'{locale}' is not in the supported language list for '{canonical_word}'"
                    ),
                ));
                continue;
            }
            if alias.is_empty() {
                continue;
            }
            if !is_valid_alias(alias) {
                issues.push(Issue::error(
                    format!("localization.language.{canonical_word}.{locale}"),
                    format!("'{alias}' is not a valid Crayon identifier"),
                ));
                continue;
            }
            if canonical.contains(alias.as_str()) {
                issues.push(Issue::error(
                    format!("localization.language.{canonical_word}.{locale}"),
                    format!("the alias '{alias}' is already a canonical identifier"),
                ));
            }
            let locale_aliases = aliases_in_locale.entry(normalized_locale).or_default();
            if let Some(previous) = locale_aliases.insert(alias.clone(), canonical_word.clone()) {
                issues.push(Issue::error(
                    format!("localization.language.{canonical_word}.{locale}"),
                    format!(
                        "the alias '{alias}' is already used for '{previous}' in this language"
                    ),
                ));
            }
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
            default: "en".to_string(),
            supported: vec!["en".to_string(), "fr".to_string()],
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
    fn default_and_supported_are_validated() {
        let mut value = localization();
        value.default = "de".to_string();
        assert!(error_issues(&validate(&value)).is_some());

        value.default = "en".to_string();
        value.supported.push("en".to_string());
        assert!(error_issues(&validate(&value)).is_some());

        value.supported = vec!["en".to_string(), "not_a_tag".to_string()];
        assert!(error_issues(&validate(&value)).is_some());
    }

    #[test]
    fn aliases_collide_with_canonicals_and_each_other() {
        let mut value = localization();
        value.language.insert(
            "pen".to_string(),
            BTreeMap::from([("fr".to_string(), "pen".to_string())]),
        );
        assert!(error_issues(&validate(&value)).is_some());

        value.language.clear();
        value.language.insert(
            "pen".to_string(),
            BTreeMap::from([("fr".to_string(), "crayon".to_string())]),
        );
        value.language.insert(
            "circle".to_string(),
            BTreeMap::from([("fr".to_string(), "crayon".to_string())]),
        );
        assert!(error_issues(&validate(&value)).is_some());
    }

    #[test]
    fn unknown_canonical_words_only_warn() {
        let mut value = localization();
        value.language.insert(
            "say".to_string(),
            BTreeMap::from([("fr".to_string(), "dis".to_string())]),
        );
        let issues = validate(&value);
        assert!(error_issues(&issues).is_none());
        assert!(issues
            .iter()
            .any(|issue| issue.severity == Severity::Warning));
    }

    #[test]
    fn aliases_may_repeat_across_locales() {
        let mut value = localization();
        value.supported = vec!["en".to_string(), "fr".to_string(), "si".to_string()];
        value.language.insert(
            "pen".to_string(),
            BTreeMap::from([
                ("fr".to_string(), "crayon".to_string()),
                ("si".to_string(), "crayon".to_string()),
            ]),
        );
        assert!(error_issues(&validate(&value)).is_none());
    }
}
