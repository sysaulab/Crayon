//! Entry-path rules for `.crapp`.
//!
//! Model paths never carry a trailing slash. Directory records gain it only
//! when written to the ZIP. Paths are relative, use `/`, and are validated
//! before they enter the model.

use std::fmt;

use unicode_normalization::UnicodeNormalization;

const MAX_COMPONENT_BYTES: usize = 255;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathError(pub String);

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PathError {}

/// Validate a model path (no trailing slash) for a file or directory.
pub fn validate_entry_path(path: &str, is_dir: bool) -> Result<(), PathError> {
    if path.is_empty() {
        return Err(PathError("path is empty".to_string()));
    }
    if path.starts_with('/') {
        return Err(PathError(format!("path '{path}' is absolute")));
    }
    if path.ends_with('/') {
        return Err(PathError(format!(
            "path '{path}' has a trailing slash; directories are stored without one"
        )));
    }
    if path.contains('\\') {
        return Err(PathError(format!(
            "path '{path}' contains a backslash; use forward slashes"
        )));
    }
    if path.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(PathError(format!(
            "path '{path}' contains a control character"
        )));
    }
    for part in path.split('/') {
        if part.is_empty() {
            return Err(PathError(format!(
                "path '{path}' contains an empty component"
            )));
        }
        if part == "." || part == ".." {
            return Err(PathError(format!(
                "path '{path}' contains a '{part}' component"
            )));
        }
        if part.len() > MAX_COMPONENT_BYTES {
            return Err(PathError(format!(
                "path component '{part}' is longer than {MAX_COMPONENT_BYTES} bytes"
            )));
        }
        if is_windows_reserved(part) {
            return Err(PathError(format!(
                "path '{path}' uses the reserved Windows name '{part}'"
            )));
        }
    }
    if is_dir && path.ends_with("..") {
        return Err(PathError(format!("path '{path}' is unsafe")));
    }
    Ok(())
}

/// Normalize and validate one new file or folder name supplied by the user.
pub fn sanitize_segment(raw: &str) -> Result<String, PathError> {
    let normalized: String = raw.nfc().collect();
    let name = normalized.trim().to_string();
    if name.is_empty() {
        return Err(PathError("name is empty".to_string()));
    }
    if name == "." || name == ".." {
        return Err(PathError(format!("'{name}' is not a usable name")));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(PathError(format!(
            "'{name}' contains a path separator; enter one name at a time"
        )));
    }
    if name.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(PathError(format!("'{name}' contains a control character")));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(PathError(format!(
            "'{name}' may not end with a dot or space"
        )));
    }
    if name.len() > MAX_COMPONENT_BYTES {
        return Err(PathError(format!(
            "name is longer than {MAX_COMPONENT_BYTES} bytes"
        )));
    }
    if is_windows_reserved(&name) {
        return Err(PathError(format!(
            "'{name}' is reserved by Windows; choose another name"
        )));
    }
    Ok(name)
}

/// Split a model path into `(parent, name)`. The parent of a top-level entry
/// is the empty string.
pub fn split_parent(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((parent, name)) => (parent, name),
        None => ("", path),
    }
}

/// Join a parent directory (empty for the root) and a child name.
pub fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// True when an entry has an extension the editor accepts as an icon.
pub fn is_image_path(path: &str) -> bool {
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    matches!(
        extension.as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "tif" | "tiff" | "heic")
    )
}

/// Windows device names are unsafe in a portable archive.
pub fn is_windows_reserved(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or(segment);
    let stem = stem.trim_end_matches(' ').to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_paths_are_relative_and_slash_separated() {
        assert!(validate_entry_path("main.crayon", false).is_ok());
        assert!(validate_entry_path("assets/icon.png", false).is_ok());
        assert!(validate_entry_path("assets", true).is_ok());
        assert!(validate_entry_path("", false).is_err());
        assert!(validate_entry_path("/main.crayon", false).is_err());
        assert!(validate_entry_path("assets\\icon.png", false).is_err());
        assert!(validate_entry_path("assets//icon.png", false).is_err());
        assert!(validate_entry_path("../main.crayon", false).is_err());
        assert!(validate_entry_path("assets/", true).is_err());
        assert!(validate_entry_path("con", false).is_err());
        assert!(validate_entry_path("com1.txt", false).is_err());
        assert!(validate_entry_path("com0.txt", false).is_ok());
    }

    #[test]
    fn segments_are_nfc_normalized_and_sanitized() {
        assert_eq!(sanitize_segment("  icon.png  ").unwrap(), "icon.png");
        assert_eq!(sanitize_segment("cafe\u{301}.png").unwrap(), "café.png");
        assert!(sanitize_segment("").is_err());
        assert!(sanitize_segment("..").is_err());
        assert!(sanitize_segment("a/b").is_err());
        assert!(sanitize_segment("name.").is_err());
        assert!(sanitize_segment("NUL").is_err());
    }

    #[test]
    fn parents_and_children_round_trip() {
        assert_eq!(split_parent("main.crayon"), ("", "main.crayon"));
        assert_eq!(split_parent("assets/icon.png"), ("assets", "icon.png"));
        assert_eq!(join("", "main.crayon"), "main.crayon");
        assert_eq!(join("assets", "icon.png"), "assets/icon.png");
    }

    #[test]
    fn image_extensions_are_recognized() {
        assert!(is_image_path("icon.PNG"));
        assert!(is_image_path("art/heic.heic"));
        assert!(!is_image_path("main.crayon"));
        assert!(!is_image_path("icon"));
    }
}
