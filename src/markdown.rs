//! A very small Markdown parser for the built-in manual.
//!
//! Supports headings, paragraphs, bold/italic/code spans, bullet and numbered
//! lists, fenced code blocks, tables, and horizontal rules. It is deliberately
//! small: the manual is embedded and written in this subset.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: usize,
        runs: Vec<Run>,
    },
    Paragraph(Vec<Run>),
    List {
        ordered: bool,
        items: Vec<Vec<Run>>,
    },
    Table {
        headers: Vec<Vec<Run>>,
        rows: Vec<Vec<Vec<Run>>>,
    },
    Rule,
    Code(String),
}

pub fn parse(source: &str) -> Vec<Block> {
    let lines: Vec<&str> = source.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if trimmed.starts_with("```") {
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1;
            }
            blocks.push(Block::Code(code.join("\n")));
            continue;
        }

        if let Some((level, text)) = heading(trimmed) {
            blocks.push(Block::Heading {
                level,
                runs: parse_inline(text),
            });
            i += 1;
            continue;
        }

        if is_rule(trimmed) {
            blocks.push(Block::Rule);
            i += 1;
            continue;
        }

        if trimmed.contains('|') && i + 1 < lines.len() && is_table_separator(lines[i + 1]) {
            let headers = table_row(trimmed)
                .into_iter()
                .map(parse_inline)
                .collect::<Vec<_>>();
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() {
                let row = lines[i].trim();
                if row.is_empty() || !row.contains('|') {
                    break;
                }
                rows.push(table_row(row).into_iter().map(parse_inline).collect());
                i += 1;
            }
            blocks.push(Block::Table { headers, rows });
            continue;
        }

        if let Some((ordered, text)) = list_item(trimmed) {
            let mut items = vec![text.to_string()];
            i += 1;
            while i < lines.len() {
                let raw = lines[i];
                let current = raw.trim();
                if current.is_empty() {
                    break;
                }
                if let Some((next_ordered, text)) = list_item(current) {
                    if next_ordered != ordered {
                        break;
                    }
                    items.push(text.to_string());
                    i += 1;
                    continue;
                }
                // Markdown list items may continue on indented lines.
                if raw.starts_with(char::is_whitespace) && !starts_block(current, &lines, i) {
                    if let Some(last) = items.last_mut() {
                        if !last.is_empty() {
                            last.push(' ');
                        }
                        last.push_str(current);
                    }
                    i += 1;
                    continue;
                }
                break;
            }
            blocks.push(Block::List {
                ordered,
                items: items.iter().map(|item| parse_inline(item)).collect(),
            });
            continue;
        }

        // Paragraph: collect until a blank line or the start of another block.
        let mut paragraph = String::new();
        while i < lines.len() {
            let current = lines[i].trim();
            if current.is_empty()
                || current.starts_with("```")
                || heading(current).is_some()
                || is_rule(current)
                || list_item(current).is_some()
                || (current.contains('|')
                    && i + 1 < lines.len()
                    && is_table_separator(lines[i + 1]))
            {
                break;
            }
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(current);
            i += 1;
        }
        if paragraph.is_empty() {
            i += 1;
        } else {
            blocks.push(Block::Paragraph(parse_inline(&paragraph)));
        }
    }

    blocks
}

fn starts_block(line: &str, lines: &[&str], index: usize) -> bool {
    line.starts_with("```")
        || heading(line).is_some()
        || is_rule(line)
        || (line.contains('|') && index + 1 < lines.len() && is_table_separator(lines[index + 1]))
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|ch| *ch == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &line[level..];
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    Some((level, rest.trim()))
}

fn is_rule(line: &str) -> bool {
    let mut chars = line.chars().filter(|ch| !ch.is_whitespace());
    let Some(first) = chars.next() else {
        return false;
    };
    if !matches!(first, '-' | '*' | '_') {
        return false;
    }
    let mut count = 1;
    for ch in chars {
        if ch != first {
            return false;
        }
        count += 1;
    }
    count >= 3
}

fn is_table_separator(line: &str) -> bool {
    let cells = table_row(line.trim());
    if cells.is_empty() {
        return false;
    }
    cells.iter().all(|cell| {
        let cell = cell.trim().trim_start_matches(':').trim_end_matches(':');
        !cell.is_empty() && cell.chars().all(|ch| ch == '-')
    })
}

fn table_row(line: &str) -> Vec<&str> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(str::trim).collect()
}

fn list_item(line: &str) -> Option<(bool, &str)> {
    for marker in ["- ", "* ", "+ "] {
        if let Some(text) = line.strip_prefix(marker) {
            return Some((false, text.trim()));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        if let Some(text) = line[digits..].strip_prefix(". ") {
            return Some((true, text.trim()));
        }
    }
    None
}

pub fn plain(runs: &[Run]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

pub fn parse_inline(text: &str) -> Vec<Run> {
    let mut out = Vec::new();
    inline_into(text, false, false, &mut out);
    merge_runs(out)
}

fn inline_into(text: &str, bold: bool, italic: bool, out: &mut Vec<Run>) {
    let mut rest = text;
    while !rest.is_empty() {
        if rest.starts_with('[') {
            if let Some(mid) = rest.find("](") {
                if let Some(end) = rest[mid + 2..].find(')') {
                    push(out, &rest[1..mid], bold, italic, false);
                    rest = &rest[mid + 2 + end + 1..];
                    continue;
                }
            }
        }

        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                push(out, &after[..end], bold, italic, true);
                rest = &after[end + 1..];
                continue;
            }
            push(out, "`", bold, italic, false);
            rest = after;
            continue;
        }

        let bold_marker = if rest.starts_with("**") {
            Some("**")
        } else if rest.starts_with("__") {
            Some("__")
        } else {
            None
        };
        if let Some(marker) = bold_marker {
            let after = &rest[marker.len()..];
            if let Some(end) = after.find(marker) {
                inline_into(&after[..end], true, italic, out);
                rest = &after[end + marker.len()..];
                continue;
            }
        }

        if rest.starts_with('*') || rest.starts_with('_') {
            let marker = &rest[..1];
            let after = &rest[1..];
            if let Some(end) = after.find(marker) {
                inline_into(&after[..end], bold, true, out);
                rest = &after[end + 1..];
                continue;
            }
        }

        let next = rest
            .char_indices()
            .skip(1)
            .find(|(_, ch)| matches!(ch, '`' | '*' | '_'))
            .map(|(index, _)| index);
        match next {
            Some(index) => {
                push(out, &rest[..index], bold, italic, false);
                rest = &rest[index..];
            }
            None => {
                push(out, rest, bold, italic, false);
                break;
            }
        }
    }
}

fn push(out: &mut Vec<Run>, text: &str, bold: bool, italic: bool, code: bool) {
    if text.is_empty() {
        return;
    }
    out.push(Run {
        text: text.to_string(),
        bold,
        italic,
        code,
    });
}

fn merge_runs(runs: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for run in runs {
        if let Some(last) = out.last_mut() {
            if last.bold == run.bold && last.italic == run.italic && last.code == run.code {
                last.text.push_str(&run.text);
                continue;
            }
        }
        out.push(run);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_bold_italic_and_code() {
        let blocks = parse("# Title\n\nSome **bold**, *italic* and `code`.\n");
        assert_eq!(
            blocks[0],
            Block::Heading {
                level: 1,
                runs: vec![Run {
                    text: "Title".into(),
                    bold: false,
                    italic: false,
                    code: false,
                }],
            }
        );
        let Block::Paragraph(runs) = &blocks[1] else {
            panic!("paragraph");
        };
        assert!(runs.iter().any(|run| run.text == "bold" && run.bold));
        assert!(runs.iter().any(|run| run.text == "italic" && run.italic));
        assert!(runs.iter().any(|run| run.text == "code" && run.code));
    }

    #[test]
    fn parses_tables_rules_lists_and_code() {
        let source = "\
| Name | Value |
|---|---|
| one | **1** |
| two | 2 |
---
- first
- second
```crayon
line 0 0 10 10
```
";
        let blocks = parse(source);
        assert!(
            matches!(&blocks[0], Block::Table { headers, rows } if headers.len() == 2 && rows.len() == 2)
        );
        assert_eq!(blocks[1], Block::Rule);
        assert!(matches!(&blocks[2], Block::List { ordered: false, items } if items.len() == 2));
        assert_eq!(blocks[3], Block::Code("line 0 0 10 10".into()));
    }

    #[test]
    fn plain_text_ignores_markup() {
        assert_eq!(
            plain(&parse_inline("**bold** and *italic*")),
            "bold and italic"
        );
    }

    #[test]
    fn parses_the_full_lua_reference() {
        let blocks = parse(include_str!("../docs/API.md"));
        assert!(blocks.len() > 20);
        assert!(blocks.iter().any(|block| matches!(
            block,
            Block::Heading { level: 1, runs } if plain(runs) == "Crayon API Reference"
        )));
        // Multi-line bullet continuations are folded into the list item.
        assert!(blocks.iter().any(|block| {
            if let Block::List { items, .. } = block {
                items
                    .iter()
                    .any(|runs| plain(runs).contains("drawing side up"))
            } else {
                false
            }
        }));
        // Markdown links keep their text.
        let text = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(runs) => Some(plain(runs)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            text.contains("LOCALIZATION.md"),
            "link text should be rendered"
        );
    }
}
