//! Localized built-in manual and Lua API reference (raw Markdown), shared by
//! the macOS manual window and the in-app viewer used on Windows and Linux.

use crate::i18n::LocaleData;

/// Localized built-in manual, falling back to English.
pub fn manual_text(locale: &LocaleData) -> &'static str {
    let code = locale.code.to_ascii_lowercase();
    match code.split('_').next().unwrap_or("") {
        "fr" => include_str!("../assets/manual.fr.md"),
        "es" => include_str!("../assets/manual.es.md"),
        "it" => include_str!("../assets/manual.it.md"),
        "de" => include_str!("../assets/manual.de.md"),
        "ru" => include_str!("../assets/manual.ru.md"),
        "nl" => include_str!("../assets/manual.nl.md"),
        "pt" => include_str!("../assets/manual.pt.md"),
        "nb" => include_str!("../assets/manual.nb.md"),
        "sv" => include_str!("../assets/manual.sv.md"),
        "da" => include_str!("../assets/manual.da.md"),
        "fi" => include_str!("../assets/manual.fi.md"),
        "zh" => include_str!("../assets/manual.zh.md"),
        "ja" => include_str!("../assets/manual.ja.md"),
        "ko" => include_str!("../assets/manual.ko.md"),
        _ => include_str!("../assets/manual.md"),
    }
}

/// Localized complete Lua API reference, falling back to English.
pub fn reference_text(locale: &LocaleData) -> &'static str {
    let code = locale.code.to_ascii_lowercase();
    match code.split('_').next().unwrap_or("") {
        "fr" => include_str!("../docs/API.fr.md"),
        "es" => include_str!("../docs/API.es.md"),
        "it" => include_str!("../docs/API.it.md"),
        "de" => include_str!("../docs/API.de.md"),
        "ru" => include_str!("../docs/API.ru.md"),
        "nl" => include_str!("../docs/API.nl.md"),
        "pt" => include_str!("../docs/API.pt.md"),
        "nb" => include_str!("../docs/API.nb.md"),
        "sv" => include_str!("../docs/API.sv.md"),
        "da" => include_str!("../docs/API.da.md"),
        "fi" => include_str!("../docs/API.fi.md"),
        "zh" => include_str!("../docs/API.zh.md"),
        "ja" => include_str!("../docs/API.ja.md"),
        "ko" => include_str!("../docs/API.ko.md"),
        _ => include_str!("../docs/API.md"),
    }
}
