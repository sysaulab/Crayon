// colors.rs — named colors, loaded from the external X11 table.
//
// The authoritative data lives in `assets/x11-colors.txt` and is never
// duplicated here. An external copy is preferred (so the table can be edited
// without a rebuild); the same file is also embedded at compile time so a
// packaged binary still works if the asset is missing.

use std::collections::HashMap;
use std::path::PathBuf;

const EMBEDDED: &str = include_str!("../assets/x11-colors.txt");

pub struct ColorTable {
    map: HashMap<String, [u8; 3]>,
}

impl ColorTable {
    /// Load the table, preferring an external file next to the app.
    pub fn load() -> Result<Self, String> {
        if let Ok(path) = std::env::var("CRAYON_COLORS") {
            match std::fs::read_to_string(&path) {
                Ok(src) => return Self::parse(&src).map_err(|e| format!("{path}: {e}")),
                Err(e) => eprintln!("color file {path}: {e}; searching defaults"),
            }
        }

        for path in search_paths() {
            match std::fs::read_to_string(&path) {
                Ok(src) => {
                    return Self::parse(&src).map_err(|e| format!("{}: {e}", path.display()))
                }
                Err(_) => continue,
            }
        }

        Self::parse(EMBEDDED).map_err(|e| format!("embedded x11-colors.txt: {e}"))
    }

    /// Parse `R G B name` lines. Blank lines and `#` comments are skipped.
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut map = HashMap::new();
        for (i, raw) in src.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split_whitespace();
            let (Some(r), Some(g), Some(b)) = (parts.next(), parts.next(), parts.next()) else {
                return Err(format!("line {}: expected 'R G B name'", i + 1));
            };
            let r = parse_channel(r, i + 1, "red")?;
            let g = parse_channel(g, i + 1, "green")?;
            let b = parse_channel(b, i + 1, "blue")?;
            let name = parts.collect::<Vec<_>>().join(" ");
            if name.is_empty() {
                return Err(format!("line {}: missing color name", i + 1));
            }
            let key = normalize(&name);
            if !key.chars().any(|c| c.is_ascii_alphabetic()) {
                return Err(format!("line {}: color name must contain letters", i + 1));
            }
            if let Some(old) = map.insert(key, [r, g, b]) {
                if old != [r, g, b] {
                    return Err(format!(
                        "line {}: conflicting definition for '{name}'",
                        i + 1
                    ));
                }
            }
        }
        if map.is_empty() {
            return Err("color table is empty".into());
        }
        Ok(Self { map })
    }

    pub fn lookup(&self, name: &str) -> Option<[u8; 3]> {
        let trimmed = name.trim();
        // A leading '#' is always hex, never a named-color fallback.
        if trimmed.starts_with('#') {
            return parse_hex(trimmed);
        }
        self.map.get(&normalize(trimmed)).copied()
    }
}

/// Parse `#RGB` or `#RRGGBB` (case-insensitive). The engine has no alpha,
/// so 4- and 8-digit forms are intentionally not accepted.
fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().strip_prefix('#')?;
    let bytes = hex.as_bytes();
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    match bytes.len() {
        3 => {
            let mut out = [0u8; 3];
            for (i, &b) in bytes.iter().enumerate() {
                out[i] = digit(b)? * 17;
            }
            Some(out)
        }
        6 => {
            let mut out = [0u8; 3];
            for i in 0..3 {
                out[i] = digit(bytes[i * 2])? * 16 + digit(bytes[i * 2 + 1])?;
            }
            Some(out)
        }
        _ => None,
    }
}

fn parse_channel(s: &str, line: usize, channel: &str) -> Result<u8, String> {
    s.parse::<u8>()
        .map_err(|_| format!("line {line}: invalid {channel} value '{s}' (expected 0-255)"))
}

/// Case-insensitive, ignores spaces, hyphens and underscores.
fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn search_paths() -> Vec<PathBuf> {
    // Deliberately do not read `assets/x11-colors.txt` relative to the current
    // working directory: launching from a directory someone else controls
    // should not change the palette. `CRAYON_COLORS` remains the explicit
    // override, and the compiled-in table is the fallback.
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("assets/x11-colors.txt"));
            // target/debug/crayon -> target/debug/../../assets
            paths.push(dir.join("../../assets/x11-colors.txt"));
        }
    }
    // Works while developing even if the process CWD is elsewhere.
    paths.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/x11-colors.txt"
    )));
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_x11_format_and_normalizes_names() {
        let table = ColorTable::parse(
            "255 0 0 red\n  0 255   0\tgreen\n250 250 210 Light Goldenrod Yellow\n",
        )
        .unwrap();
        assert_eq!(table.lookup("red"), Some([255, 0, 0]));
        assert_eq!(table.lookup("GREEN"), Some([0, 255, 0]));
        assert_eq!(
            table.lookup("light-goldenrod_yellow"),
            Some([250, 250, 210])
        );
        assert_eq!(table.lookup("LightGoldenrodYellow"), Some([250, 250, 210]));
        assert_eq!(table.lookup("no such color"), None);
    }

    #[test]
    fn parses_comments_and_rejects_bad_lines() {
        let table = ColorTable::parse("# comment\n\n1 2 3 test\n").unwrap();
        assert_eq!(table.lookup("test"), Some([1, 2, 3]));

        assert!(ColorTable::parse("# only comments\n\n").is_err());
        assert!(ColorTable::parse("1 2 test\n").is_err());
        assert!(ColorTable::parse("300 2 3 test\n").is_err());
        assert!(ColorTable::parse("1 2 3\n").is_err());
        assert!(ColorTable::parse("1 2 3 a\n1 2 4 a\n").is_err());
    }

    #[test]
    fn parses_hashtag_hex_colors() {
        let table = ColorTable::parse("255 0 0 red\n").unwrap();
        assert_eq!(table.lookup("#f00"), Some([255, 0, 0]));
        assert_eq!(table.lookup("#F00"), Some([255, 0, 0]));
        assert_eq!(table.lookup("#FF0000"), Some([255, 0, 0]));
        assert_eq!(table.lookup("#0a0b0c"), Some([10, 11, 12]));
        assert_eq!(table.lookup("#abc"), Some([170, 187, 204]));
        assert_eq!(table.lookup(" #00FF7f "), Some([0, 255, 127]));
        assert_eq!(table.lookup("#ff"), None);
        assert_eq!(table.lookup("#ggg"), None);
        assert_eq!(
            table.lookup("#red"),
            None,
            "hex must not fall back to names"
        );
        assert_eq!(table.lookup("#1234567"), None);
        assert_eq!(table.lookup("#"), None);
    }

    #[test]
    fn embedded_table_contains_the_x11_palette() {
        let table = ColorTable::parse(EMBEDDED).unwrap();
        assert!(
            table.map.len() >= 600,
            "only {} colors loaded",
            table.map.len()
        );
        assert_eq!(table.lookup("red"), Some([255, 0, 0]));
        assert_eq!(table.lookup("green"), Some([0, 255, 0]));
        assert_eq!(table.lookup("gray"), Some([190, 190, 190]));
        assert_eq!(table.lookup("gray1"), Some([3, 3, 3]));
        assert_eq!(table.lookup("gray23"), Some([59, 59, 59]));
        assert_eq!(table.lookup("gray100"), Some([255, 255, 255]));
        assert_eq!(table.lookup("dimgray"), Some([105, 105, 105]));
        assert_eq!(table.lookup("ghostwhite"), Some([248, 248, 255]));
        assert_eq!(table.lookup("limegreen"), Some([50, 205, 50]));
        assert_eq!(table.lookup("forestgreen"), Some([34, 139, 34]));
        assert_eq!(table.lookup("midnightblue"), Some([25, 25, 112]));
        assert_eq!(table.lookup("rebeccapurple"), Some([102, 51, 153]));
        assert_eq!(
            table.lookup("Light Goldenrod Yellow"),
            Some([250, 250, 210])
        );
    }
}
