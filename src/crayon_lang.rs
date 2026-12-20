use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use unicode_normalization::UnicodeNormalization;

use crate::i18n::{LocaleData, LocaleRegistry};
use crate::lang_spec;

fn is_number_literal(tok: &str) -> bool {
    tok.parse::<f64>().is_ok()
}

/// Start of a `.crayon` word: a Unicode identifier start or `_`.
pub(crate) fn is_word_start(c: char) -> bool {
    c == '_' || unicode_ident::is_xid_start(c)
}

/// Continuation of a `.crayon` word: a Unicode identifier continue or `_`.
pub(crate) fn is_word_continue(c: char) -> bool {
    c == '_' || unicode_ident::is_xid_continue(c)
}

/// True for names Lua can accept after transpilation (Lua itself is ASCII-only;
/// non-ASCII names are hashed before they reach Lua).
fn is_identifier(tok: &str) -> bool {
    let mut chars = tok.chars();
    matches!(chars.next(), Some(first) if is_word_start(first)) && chars.all(is_word_continue)
}

/// NFC-normalized lookup key for a variable name. ASCII is left untouched.
fn ident_key(word: &str) -> Cow<'_, str> {
    if word.is_ascii() {
        Cow::Borrowed(word)
    } else {
        Cow::Owned(word.nfc().collect())
    }
}

fn escape_lua_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),   // bare identifier / keyword / bare word
    Number(String), // 400, -12, 3.5
    Str(String),    // already unescaped string content ("..." or foo\ bar)
    Symbol(String), // =, +, -, *, /, ==, ~=, <=, >=, <, >, (, ), ,, .
}

/// Bare word tokens in source order, ignoring comments, strings, and numbers.
/// Helpers kept for legacy localized transpiler tests.
#[cfg(test)]
pub fn bare_words(src: &str) -> Vec<String> {
    let mut words = Vec::new();
    for line in src.lines() {
        for token in tokenize_line(line) {
            if let Token::Word(word) = token {
                words.push(word);
            }
        }
    }
    words
}

/// Tokenizes a single line (after stripping `--` comments outside quotes/escapes).
fn tokenize_line(line: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let c = chars[i];

        // Skip whitespace
        if c.is_whitespace() {
            i += 1;
            continue;
        }

        // Comment `--`
        if c == '-' && i + 1 < len && chars[i + 1] == '-' {
            break;
        }

        // Quoted string "..." or '...'
        if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            let mut buf = String::new();
            while i < len {
                let ch = chars[i];
                if ch == '\\' && i + 1 < len {
                    i += 1;
                    match chars[i] {
                        'n' => buf.push('\n'),
                        'r' => buf.push('\r'),
                        't' => buf.push('\t'),
                        other => buf.push(other),
                    }
                    i += 1;
                } else if ch == quote {
                    i += 1;
                    break;
                } else {
                    buf.push(ch);
                    i += 1;
                }
            }
            tokens.push(Token::Str(buf));
            continue;
        }

        // Two-char operators
        if i + 1 < len {
            let two: String = [c, chars[i + 1]].iter().collect();
            if matches!(two.as_str(), "==" | "~=" | "<=" | ">=" | "..") {
                tokens.push(Token::Symbol(two));
                i += 2;
                continue;
            }
        }

        // Single-char operators/punctuation
        if matches!(
            c,
            '=' | '+' | '*' | '/' | '%' | '^' | '<' | '>' | '(' | ')' | ',' | '[' | ']' | '{' | '}'
        ) {
            tokens.push(Token::Symbol(c.to_string()));
            i += 1;
            continue;
        }

        // Negative number literal vs standalone '-'
        if c == '-' {
            if i + 1 < len && chars[i + 1].is_ascii_digit() {
                let start = i;
                i += 1;
                while i < len && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                tokens.push(Token::Number(s));
                continue;
            } else {
                tokens.push(Token::Symbol("-".into()));
                i += 1;
                continue;
            }
        }

        // Bare word, number, filename (song.mid), or backslash-escaped string (this\ is\ a\ string)
        let mut raw = String::new();
        let mut has_backslash_escape = false;
        while i < len {
            let ch = chars[i];
            if ch == '\\' && i + 1 < len {
                has_backslash_escape = true;
                i += 1;
                raw.push(chars[i]);
                i += 1;
            } else if ch.is_whitespace()
                || matches!(
                    ch,
                    '"' | '\''
                        | '='
                        | '+'
                        | '*'
                        | '/'
                        | '%'
                        | '^'
                        | '<'
                        | '>'
                        | '('
                        | ')'
                        | ','
                        | '['
                        | ']'
                        | '{'
                        | '}'
                )
            {
                break;
            } else {
                raw.push(ch);
                i += 1;
            }
        }

        if has_backslash_escape {
            tokens.push(Token::Str(raw));
        } else if is_number_literal(&raw) {
            tokens.push(Token::Number(raw));
        } else {
            tokens.push(Token::Word(raw));
        }
    }

    tokens
}

struct ScopeStack {
    scopes: Vec<HashSet<String>>,
    loop_labels: Vec<usize>,
    next_label_id: usize,
}

impl ScopeStack {
    fn new() -> Self {
        Self {
            scopes: vec![HashSet::new()],
            loop_labels: Vec::new(),
            next_label_id: 1,
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashSet::new());
    }

    fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    fn declare_local(&mut self, name: &str) {
        if let Some(top) = self.scopes.last_mut() {
            top.insert(ident_key(name).into_owned());
        }
    }

    fn is_local(&self, name: &str) -> bool {
        let key = ident_key(name);
        self.scopes.iter().rev().any(|s| s.contains(key.as_ref()))
    }

    fn push_loop(&mut self) -> usize {
        let id = self.next_label_id;
        self.next_label_id += 1;
        self.loop_labels.push(id);
        self.push_scope();
        id
    }

    fn current_loop_label(&self) -> Option<usize> {
        self.loop_labels.last().copied()
    }

    fn pop_loop(&mut self) -> Option<usize> {
        self.pop_scope();
        self.loop_labels.pop()
    }
}

/// Maps native variable names to stable ASCII Lua names and back.
struct NameMap {
    by_original: HashMap<String, String>,
    by_lua: HashMap<String, String>,
    used: HashSet<String>,
}

impl NameMap {
    fn new(used: HashSet<String>) -> Self {
        Self {
            by_original: HashMap::new(),
            by_lua: HashMap::new(),
            used,
        }
    }

    /// The Lua name for a variable. ASCII names are returned unchanged; only
    /// non-ASCII identifiers are hashed.
    fn declare(&mut self, word: &str) -> String {
        if word.is_ascii() || !is_identifier(word) {
            return word.to_string();
        }
        let key = ident_key(word).into_owned();
        if let Some(name) = self.by_original.get(&key) {
            return name.clone();
        }
        let mut bytes = Vec::with_capacity(b"crayon-var\0".len() + key.len());
        bytes.extend_from_slice(b"crayon-var\0");
        bytes.extend_from_slice(key.as_bytes());
        let base = format!("_cz_{:016x}", crate::hash::fnv1a64(&bytes));
        let mut name = base.clone();
        let mut suffix = 0usize;
        while self.used.contains(&name) {
            suffix += 1;
            name = format!("{base}_{suffix}");
        }
        self.used.insert(name.clone());
        self.by_original.insert(key, name.clone());
        self.by_lua.insert(name.clone(), word.to_string());
        name
    }

    fn into_reverse(self) -> HashMap<String, String> {
        self.by_lua
    }
}

/// ASCII names that a generated `_cz_…` identifier must never shadow.
fn collect_reserved_lua_names(src: &str) -> HashSet<String> {
    let mut used = HashSet::new();
    for name in lang_spec::KEYWORDS
        .iter()
        .chain(lang_spec::FLAT_COMMANDS)
        .chain(lang_spec::CRAYON_ENV_TABLES)
        .chain(lang_spec::CRAYON_ENV_SAFE_LIBS)
        .chain(lang_spec::CRAYON_ENV_BASE_FUNCTIONS)
    {
        used.insert((*name).to_string());
    }
    used.insert("_ENV".to_string());
    used.insert("_VERSION".to_string());
    for raw_line in src.lines() {
        for token in tokenize_line(raw_line) {
            if let Token::Word(word) = token {
                if word.is_ascii() && is_identifier(&word) {
                    used.insert(word);
                }
            }
        }
    }
    used
}

/// Rewrites standalone generated names back to the author's native spelling.
/// Paths, dotted names, and `:`-separated names are deliberately left alone.
pub(crate) fn restore_variable_names(text: &str, names: &HashMap<String, String>) -> String {
    if names.is_empty() {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if text[i..].starts_with("_cz_") {
            let prev_ok = i == 0 || {
                let b = bytes[i - 1];
                !(b.is_ascii_alphanumeric()
                    || b == b'_'
                    || matches!(b, b'/' | b'\\' | b'.' | b':' | b'-'))
            };
            if prev_ok {
                let mut j = i;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                let next_ok = j == bytes.len() || {
                    let b = bytes[j];
                    !(b.is_ascii_alphanumeric()
                        || b == b'_'
                        || matches!(b, b'/' | b'\\' | b'.' | b':' | b'-'))
                };
                if next_ok {
                    if let Some(original) = names.get(&text[i..j]) {
                        out.push_str(original);
                        i = j;
                        continue;
                    }
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspileError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for TranspileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

#[derive(Debug)]
pub struct Transpiled {
    pub lua: String,
    pub locale: Arc<LocaleData>,
    pub version: u32,
    /// Generated Lua name -> the author's original spelling.
    pub variable_names: HashMap<String, String>,
}

impl Transpiled {
    /// Lua source prefixed with a comment map from each native variable name
    /// to its generated `_cz_…` name. Used by `--crayon-to-lua`; runtime chunks
    /// use `lua` directly so error lines stay aligned with the `.crayon` file.
    pub fn lua_with_name_header(&self) -> String {
        if self.variable_names.is_empty() {
            return format!("-- Crayon API version {}.\n\n{}", self.version, self.lua);
        }
        let mut entries: Vec<(&String, &String)> = self.variable_names.iter().collect();
        entries.sort_by(|a, b| a.1.cmp(b.1));
        let mut out = String::new();
        out.push_str(&format!("-- Crayon API version {}.\n", self.version));
        out.push_str("-- Crayon native variable names (original -> generated Lua name).\n");
        out.push_str("-- Replace each generated name with a unique ASCII identifier if desired.\n");
        out.push_str("-- Use whole-word search and replace so _1/_2 suffixes stay intact.\n");
        for (generated, original) in entries {
            out.push_str(&format!("-- {original} -> {generated}\n"));
        }
        out.push('\n');
        out.push_str(&self.lua);
        out
    }
}

fn value_groups(version: u32, word: &str) -> Vec<&'static str> {
    let Some(spec) = lang_spec::version(version) else {
        return Vec::new();
    };
    let mut groups = Vec::new();
    if spec.key_names.contains(&word) {
        groups.push("keys");
    }
    if spec.gamepad_buttons.contains(&word) {
        groups.push("buttons");
    }
    if spec.gamepad_axes.contains(&word) {
        groups.push("axes");
    }
    if spec.mouse_buttons.contains(&word) {
        groups.push("mouse");
    }
    if spec.text_styles.contains(&word) {
        groups.push("styles");
    }
    groups
}

fn value_group_map<'a>(
    locale: &'a mut LocaleData,
    group: &str,
) -> Option<&'a mut HashMap<String, String>> {
    match group {
        "keys" => Some(&mut locale.keys),
        "buttons" => Some(&mut locale.buttons),
        "axes" => Some(&mut locale.axes),
        "mouse" => Some(&mut locale.mouse),
        "styles" => Some(&mut locale.styles),
        _ => None,
    }
}

/// Build a script vocabulary from a project manifest's alias table. Manifest
/// validation reports unknown, duplicate, and invalid aliases; unknown
/// canonical names are ignored here.
pub fn profile_with_aliases(
    locales: &LocaleRegistry,
    version: u32,
    aliases: &[(String, String)],
) -> Arc<LocaleData> {
    let base = locales.english();
    if aliases.is_empty() {
        return base;
    }
    let mut locale = (*base).clone();
    locale.is_english = false;
    for (canonical, alias) in aliases {
        if canonical.is_empty() || alias.is_empty() || canonical == alias {
            continue;
        }
        if lang_spec::is_version_keyword(version, canonical) {
            locale
                .keyword_local
                .insert(canonical.clone(), alias.clone());
            locale.keyword_canonical.remove(canonical);
            locale
                .keyword_canonical
                .insert(alias.clone(), canonical.clone());
            locale.topic_lookup.insert(alias.clone(), canonical.clone());
        } else if lang_spec::is_version_primary_command(version, canonical) {
            locale
                .command_local
                .insert(canonical.clone(), alias.clone());
            locale.command_canonical.remove(canonical);
            locale
                .command_canonical
                .insert(alias.clone(), canonical.clone());
            locale.topic_lookup.insert(alias.clone(), canonical.clone());
        } else {
            for group in value_groups(version, canonical) {
                if let Some(map) = value_group_map(&mut locale, group) {
                    map.insert(alias.clone(), canonical.clone());
                }
            }
        }
    }
    Arc::new(locale)
}

enum Head {
    Keyword(String),
    Command(String),
    Other(String),
}

fn english_keyword_error(locale: &LocaleData, word: &str, line: usize) -> Option<TranspileError> {
    locale
        .english_keyword_suggestion(word)
        .map(|suggestion| TranspileError {
            line,
            message: locale.error(
                "transpile.english_keyword",
                &[("word", word), ("suggestion", suggestion)],
            ),
        })
}

fn english_command_error(locale: &LocaleData, word: &str, line: usize) -> Option<TranspileError> {
    locale
        .english_command_suggestion(word)
        .map(|suggestion| TranspileError {
            line,
            message: locale.error(
                "transpile.english_command",
                &[("word", word), ("suggestion", suggestion)],
            ),
        })
}

fn english_alias_error(
    locale: &LocaleData,
    word: &str,
    canonical: &str,
    line: usize,
) -> TranspileError {
    let suggestion = locale.localized_command(canonical);
    TranspileError {
        line,
        message: locale.error(
            "transpile.english_alias",
            &[("word", word), ("suggestion", suggestion)],
        ),
    }
}

/// The canonical command for a legacy English-only alias, if `word` is one in
/// the declared API version.
fn legacy_alias(version: u32, word: &str) -> Option<&'static str> {
    lang_spec::is_version_legacy_alias(version, word)
}

/// Optimal string alignment distance (restricted Damerau–Levenshtein) over
/// Unicode scalar values, so adjacent transpositions count as one edit and
/// accented localized spellings (e.g. `épaisseur`, `arrêter`) compare correctly.
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let n = a.len();
    let m = b.len();
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            let mut v = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

/// Every word of the `.crayon` language in the author's locale: the localized
/// keywords and command spellings plus the canonical table/library names.
///
/// Keywords shorter than four characters (`if`, `in`, `do`, `or`, `and`, `not`,
/// `for`, `end`, `nil`, …) are excluded: too many common identifiers sit within
/// one edit of them, so suggesting them produces false positives (e.g. `foo`
/// → `for`).
fn known_vocabulary(locale: &LocaleData, version: u32) -> Vec<String> {
    let mut words: Vec<String> = lang_spec::KEYWORDS
        .iter()
        .map(|canonical| locale.localized_keyword(canonical).to_string())
        .filter(|spelling| spelling.chars().count() >= 4)
        .chain(
            lang_spec::PRIMARY_COMMANDS
                .iter()
                .filter(|canonical| lang_spec::is_version_primary_command(version, canonical))
                .map(|canonical| locale.localized_command(canonical).to_string()),
        )
        .collect();
    if locale.is_english() {
        words.extend(
            lang_spec::LEGACY_ALIASES
                .iter()
                .filter(|(alias, _)| lang_spec::is_version_legacy_alias(version, alias).is_some())
                .map(|(alias, _)| (*alias).to_string()),
        );
    }
    words.extend(
        lang_spec::CRAYON_ENV_TABLES
            .iter()
            .map(|w| (*w).to_string()),
    );
    words.extend(
        lang_spec::CRAYON_ENV_SAFE_LIBS
            .iter()
            .map(|w| (*w).to_string()),
    );
    words.extend(
        lang_spec::CRAYON_ENV_BASE_FUNCTIONS
            .iter()
            .map(|w| (*w).to_string()),
    );
    words.sort();
    words.dedup();
    words
}

/// The closest known global to `word`, when it is close enough to be a likely
/// typo. Short words require an exact-ish match (distance 1); longer words
/// allow distance 2.
fn closest_known_word(word: &str, locale: &LocaleData, version: u32) -> Option<String> {
    let len = word.chars().count();
    let threshold = if len <= 4 { 1 } else { 2 };
    let mut best: Option<(usize, String)> = None;
    for candidate in known_vocabulary(locale, version) {
        let distance = levenshtein(word, &candidate);
        if distance <= threshold && best.as_ref().is_none_or(|(d, _)| distance < *d) {
            best = Some((distance, candidate));
        }
    }
    best.map(|(_, candidate)| candidate)
}

fn unknown_word_error(
    locale: &LocaleData,
    word: &str,
    suggestion: &str,
    line: usize,
) -> TranspileError {
    TranspileError {
        line,
        message: locale.error(
            "transpile.unknown_word",
            &[("word", word), ("suggestion", suggestion)],
        ),
    }
}

fn ensure_version_word(
    version: u32,
    word: &str,
    canonical: &str,
    locale: &LocaleData,
    line: usize,
    keyword: bool,
) -> Result<(), TranspileError> {
    let available = if keyword {
        lang_spec::is_version_keyword(version, canonical)
    } else {
        lang_spec::is_version_command(version, canonical)
    };
    if available {
        return Ok(());
    }
    let version_text = version.to_string();
    Err(TranspileError {
        line,
        message: locale.error(
            "transpile.unknown_version_command",
            &[("word", word), ("version", &version_text)],
        ),
    })
}

fn classify_head(
    word: &str,
    locale: &LocaleData,
    version: u32,
    line: usize,
    is_assignment: bool,
) -> Result<Head, TranspileError> {
    if let Some(keyword) = locale.canonical_keyword(word) {
        ensure_version_word(version, word, keyword, locale, line, true)?;
        return Ok(Head::Keyword(keyword.to_string()));
    }
    if let Some(command) = locale.canonical_command(word) {
        if lang_spec::is_version_command(version, command) {
            return Ok(Head::Command(command.to_string()));
        }
        // A command spelling from another API version is not a command here,
        // so it does not reserve the name: an assignment declares a variable.
        if is_assignment && is_identifier(word) {
            return Ok(Head::Other(word.to_string()));
        }
        ensure_version_word(version, word, command, locale, line, false)?;
        return Ok(Head::Command(command.to_string()));
    }
    if !locale.is_english()
        && lang_spec::is_flat_command(word)
        && !lang_spec::is_version_command(version, word)
    {
        // The English canonical of a command this version does not have.
        if is_assignment && is_identifier(word) {
            return Ok(Head::Other(word.to_string()));
        }
        ensure_version_word(version, word, word, locale, line, false)?;
    }
    if let Some(error) = english_keyword_error(locale, word, line) {
        return Err(error);
    }
    if let Some(canonical) = legacy_alias(version, word) {
        return Err(english_alias_error(locale, word, canonical, line));
    }
    if let Some(error) = english_command_error(locale, word, line) {
        return Err(error);
    }
    Ok(Head::Other(word.to_string()))
}

/// True when `word` is reserved in this version and locale. Localized keywords
/// always are; a command spelling only counts when this version includes the
/// command, so a name added in a later version stays usable as an identifier.
fn is_reserved_word(word: &str, locale: &LocaleData, version: u32) -> bool {
    if locale.keyword_canonical.contains_key(word) {
        return true;
    }
    if let Some(canonical) = locale.canonical_command(word) {
        return lang_spec::is_version_command(version, canonical);
    }
    if locale.is_english() {
        return false;
    }
    if lang_spec::is_keyword(word) {
        return true;
    }
    lang_spec::is_flat_command(word) && lang_spec::is_version_command(version, word)
}

fn takes_identifier(word: &str, locale: &LocaleData, version: u32) -> bool {
    if locale.is_english() {
        !lang_spec::is_keyword(word)
    } else {
        !is_reserved_word(word, locale, version)
    }
}

fn reserved_variable(word: &str, locale: &LocaleData, line: usize) -> TranspileError {
    TranspileError {
        line,
        message: locale.error("transpile.reserved_variable", &[("word", word)]),
    }
}

/// Renders an expression token slice, converting bare non-reserved non-local
/// words into Lua strings and localized keywords/commands into canonical code.
fn render_expr(
    tokens: &[Token],
    scopes: &ScopeStack,
    names: &mut NameMap,
    locale: &LocaleData,
    version: u32,
    line: usize,
) -> Result<String, TranspileError> {
    let mut out = Vec::with_capacity(tokens.len());
    for (idx, tok) in tokens.iter().enumerate() {
        match tok {
            Token::Number(n) => out.push(n.clone()),
            Token::Str(s) => out.push(escape_lua_string(s)),
            Token::Symbol(sym) => out.push(sym.clone()),
            Token::Word(w) => {
                if let Some(keyword) = locale.canonical_keyword(w) {
                    ensure_version_word(version, w, keyword, locale, line, true)?;
                    out.push(keyword.to_string());
                    continue;
                }
                if let Some(error) = english_keyword_error(locale, w, line) {
                    return Err(error);
                }
                let next_is_paren =
                    matches!(tokens.get(idx + 1), Some(Token::Symbol(s)) if s == "(");
                if next_is_paren && !w.contains('.') {
                    if let Some(command) = locale.canonical_command(w) {
                        ensure_version_word(version, w, command, locale, line, false)?;
                        out.push(command.to_string());
                        continue;
                    }
                    if !locale.is_english()
                        && lang_spec::is_flat_command(w)
                        && !lang_spec::is_version_command(version, w)
                    {
                        // The English canonical of a command this version does
                        // not have: report the version, not the localized word.
                        ensure_version_word(version, w, w, locale, line, false)?;
                    }
                    if let Some(canonical) = legacy_alias(version, w) {
                        return Err(english_alias_error(locale, w, canonical, line));
                    }
                    if let Some(error) = english_command_error(locale, w, line) {
                        return Err(error);
                    }
                    if !scopes.is_local(w) {
                        if let Some(suggestion) = closest_known_word(w, locale, version) {
                            return Err(unknown_word_error(locale, w, &suggestion, line));
                        }
                    }
                    out.push(names.declare(w));
                    continue;
                }
                if scopes.is_local(w) {
                    out.push(names.declare(w));
                } else {
                    // Bare arguments stay strings; the API boundary maps
                    // localized key/button/style values.
                    out.push(escape_lua_string(w));
                }
            }
        }
    }
    Ok(out.join(" "))
}

/// True when `tokens` could be the argument list of a bare command call.
fn is_call_like(tokens: &[Token], locale: &LocaleData) -> bool {
    !tokens.is_empty()
        && tokens.iter().all(|t| match t {
            Token::Symbol(s) => matches!(s.as_str(), "(" | ")" | ","),
            Token::Word(w) => locale.canonical_keyword(w).is_none(),
            _ => true,
        })
}

/// Splits on a top-level operator word, ignoring occurrences inside parens.
fn split_top_level<'a>(tokens: &'a [Token], op: &str) -> Vec<&'a [Token]> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, t) in tokens.iter().enumerate() {
        match t {
            Token::Symbol(s) if s == "(" => depth += 1,
            Token::Symbol(s) if s == ")" => depth = (depth - 1).max(0),
            Token::Word(w) if depth == 0 && w == op => {
                parts.push(&tokens[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&tokens[start..]);
    parts
}

/// Renders a condition. Bare command forms such as `touche espace` become
/// calls (`key("espace")`), including when joined by localized and/or/not.
fn render_condition(
    tokens: &[Token],
    scopes: &ScopeStack,
    names: &mut NameMap,
    locale: &LocaleData,
    version: u32,
    line: usize,
) -> Result<String, TranspileError> {
    if tokens.is_empty() {
        return Ok(String::new());
    }

    let or_word = locale.localized_keyword("or");
    let parts = split_top_level(tokens, or_word);
    if parts.len() > 1 {
        let mut rendered = Vec::new();
        for part in parts {
            rendered.push(render_condition(
                part, scopes, names, locale, version, line,
            )?);
        }
        return Ok(rendered.join(" or "));
    }

    let and_word = locale.localized_keyword("and");
    let parts = split_top_level(tokens, and_word);
    if parts.len() > 1 {
        let mut rendered = Vec::new();
        for part in parts {
            rendered.push(render_condition(
                part, scopes, names, locale, version, line,
            )?);
        }
        return Ok(rendered.join(" and "));
    }

    let not_word = locale.localized_keyword("not");
    if matches!(tokens.first(), Some(Token::Word(w)) if w == not_word) {
        return Ok(format!(
            "not {}",
            render_condition(&tokens[1..], scopes, names, locale, version, line)?
        ));
    }
    if let Some(Token::Word(word)) = tokens.first() {
        if let Some(error) = english_keyword_error(locale, word, line) {
            return Err(error);
        }
    }

    if is_wrapped_in_parens(tokens) {
        let inner = &tokens[1..tokens.len() - 1];
        return Ok(format!(
            "({})",
            render_condition(inner, scopes, names, locale, version, line)?
        ));
    }

    if let Some(Token::Word(cmd)) = tokens.first() {
        if locale.canonical_keyword(cmd).is_none() && !scopes.is_local(cmd) && !cmd.contains('.') {
            let canonical = match locale.canonical_command(cmd) {
                Some(command) => {
                    ensure_version_word(version, cmd, command, locale, line, false)?;
                    command.to_string()
                }
                None => {
                    if let Some(canonical) = legacy_alias(version, cmd) {
                        return Err(english_alias_error(locale, cmd, canonical, line));
                    }
                    if let Some(error) = english_command_error(locale, cmd, line) {
                        return Err(error);
                    }
                    names.declare(cmd)
                }
            };
            let rest = &tokens[1..];
            let known_command = locale.canonical_command(cmd).is_some()
                || (locale.is_english() && lang_spec::is_flat_command(cmd));
            if rest.is_empty() && known_command {
                return Ok(format!("{canonical}()"));
            }
            if is_call_like(rest, locale) {
                let mut args = Vec::new();
                for slice in split_call_args(rest) {
                    args.push(render_expr(slice, scopes, names, locale, version, line)?);
                }
                return Ok(format!("{canonical}({})", args.join(", ")));
            }
        }
    }
    render_expr(tokens, scopes, names, locale, version, line)
}

/// True when the whole slice is one balanced `( ... )` group.
fn is_wrapped_in_parens(tokens: &[Token]) -> bool {
    if tokens.len() < 2 {
        return false;
    }
    if !matches!(tokens.first(), Some(Token::Symbol(s)) if s == "(") {
        return false;
    }
    if !matches!(tokens.last(), Some(Token::Symbol(s)) if s == ")") {
        return false;
    }
    let mut depth = 0i32;
    for (i, t) in tokens.iter().enumerate() {
        match t {
            Token::Symbol(s) if s == "(" => depth += 1,
            Token::Symbol(s) if s == ")" => {
                depth -= 1;
                if depth < 0 || (depth == 0 && i + 1 != tokens.len()) {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

/// Splits argument tokens into separate arguments.
/// Simple rule: each value token (`Word`, `Number`, `Str`) is one argument
/// unless joined by binary operators (`+`, `-`, `*`, `/`, `%`, `..`).
fn split_call_args(tokens: &[Token]) -> Vec<&[Token]> {
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut args = Vec::new();
    let mut start = 0;
    let mut paren_depth = 0i32;

    let is_binop = |t: &Token| -> bool {
        matches!(
            t,
            Token::Symbol(s) if matches!(s.as_str(), "+" | "-" | "*" | "/" | "%" | "^" | ".." | "==" | "~=" | "<" | ">" | "<=" | ">=")
        )
    };

    for i in 0..tokens.len() {
        match &tokens[i] {
            Token::Symbol(s) if s == "(" => paren_depth += 1,
            Token::Symbol(s) if s == ")" => paren_depth = (paren_depth - 1).max(0),
            Token::Symbol(s) if s == "," && paren_depth == 0 => {
                if start < i {
                    args.push(&tokens[start..i]);
                }
                start = i + 1;
            }
            _ => {}
        }

        if paren_depth == 0 && i + 1 < tokens.len() {
            let cur_is_comma = matches!(&tokens[i], Token::Symbol(s) if s == ",");
            let next_is_comma = matches!(&tokens[i + 1], Token::Symbol(s) if s == ",");
            if !cur_is_comma && !next_is_comma && !is_binop(&tokens[i]) && !is_binop(&tokens[i + 1])
            {
                // Grouped arguments follow one another: `cy (cx + 40)`
                // is two arguments, not a call.
                args.push(&tokens[start..=i]);
                start = i + 1;
            }
        }
    }

    if start < tokens.len() {
        args.push(&tokens[start..]);
    }
    args
}

#[allow(clippy::too_many_arguments)] // command, args, scopes, names, locale, version, line, indent
fn command_call(
    command: &str,
    arg_tokens: &[Token],
    scopes: &ScopeStack,
    names: &mut NameMap,
    locale: &LocaleData,
    version: u32,
    line: usize,
    indent: &str,
) -> Result<String, TranspileError> {
    let mut arg_tokens = arg_tokens;
    if is_wrapped_in_parens(arg_tokens) {
        arg_tokens = &arg_tokens[1..arg_tokens.len() - 1];
    }
    let mut rendered_args = Vec::new();
    for slice in split_call_args(arg_tokens) {
        rendered_args.push(render_expr(slice, scopes, names, locale, version, line)?);
    }
    Ok(format!(
        "{}{}({})",
        indent,
        names.declare(command),
        rendered_args.join(", ")
    ))
}

/// Transpiles `.crayon` source code into valid Lua 5.4 source code.
pub fn transpile(
    src: &str,
    locales: &LocaleRegistry,
    forced: Option<&str>,
) -> Result<Transpiled, TranspileError> {
    let locale = forced
        .and_then(|code| locales.resolve(code))
        .unwrap_or_else(|| locales.english());
    transpile_with_locale(src, locale, lang_spec::DEFAULT_API_VERSION)
}

/// Transpile a `.crapp` script using only its manifest API version and
/// `[localization.language]` aliases.
pub fn transpile_project(
    src: &str,
    locales: &LocaleRegistry,
    version: u32,
    aliases: &[(String, String)],
) -> Result<Transpiled, TranspileError> {
    let locale = profile_with_aliases(locales, version, aliases);
    transpile_with_locale(src, locale, version)
}

fn transpile_with_locale(
    src: &str,
    locale: Arc<LocaleData>,
    version: u32,
) -> Result<Transpiled, TranspileError> {
    let mut scopes = ScopeStack::new();
    let mut names = NameMap::new(collect_reserved_lua_names(src));
    let mut block_kinds: Vec<&'static str> = Vec::new();
    let mut output_lines = Vec::new();

    for (index, raw_line) in src.lines().enumerate() {
        let line = index + 1;
        let indent: String = raw_line.chars().take_while(|c| c.is_whitespace()).collect();
        let tokens = tokenize_line(raw_line);

        if tokens.is_empty() {
            output_lines.push(raw_line.to_string());
            continue;
        }

        let Some(Token::Word(first_word)) = tokens.first() else {
            output_lines.push(render_expr(
                &tokens, &scopes, &mut names, &locale, version, line,
            )?);
            continue;
        };
        let word = first_word.clone();
        let is_assignment = matches!(tokens.get(1), Some(Token::Symbol(s)) if s == "=");
        let head = classify_head(&word, &locale, version, line, is_assignment)?;

        match head {
            Head::Keyword(keyword) => {
                if is_assignment && !locale.is_english() {
                    return Err(reserved_variable(&word, &locale, line));
                }
                match keyword.as_str() {
                    "loop" if tokens.len() == 1 => {
                        scopes.push_loop();
                        block_kinds.push("loop");
                        output_lines.push(format!("{}while true do", indent));
                    }
                    "continue" if tokens.len() == 1 => {
                        if let Some(label_id) = scopes.current_loop_label() {
                            output_lines.push(format!("{}goto __continue_{}", indent, label_id));
                        } else {
                            output_lines.push(format!("{}-- error: continue outside loop", indent));
                        }
                    }
                    "break" if tokens.len() == 1 => {
                        output_lines.push(format!("{}break", indent));
                    }
                    "if" => {
                        scopes.push_scope();
                        block_kinds.push("if");
                        let mut cond_tokens = &tokens[1..];
                        let then_word = locale.localized_keyword("then");
                        if matches!(cond_tokens.last(), Some(Token::Word(t)) if t == then_word) {
                            cond_tokens = &cond_tokens[..cond_tokens.len() - 1];
                        }
                        let cond = render_condition(
                            cond_tokens,
                            &scopes,
                            &mut names,
                            &locale,
                            version,
                            line,
                        )?;
                        output_lines.push(format!("{}if {} then", indent, cond));
                    }
                    "elseif" => {
                        scopes.pop_scope();
                        scopes.push_scope();
                        let mut cond_tokens = &tokens[1..];
                        let then_word = locale.localized_keyword("then");
                        if matches!(cond_tokens.last(), Some(Token::Word(t)) if t == then_word) {
                            cond_tokens = &cond_tokens[..cond_tokens.len() - 1];
                        }
                        let cond = render_condition(
                            cond_tokens,
                            &scopes,
                            &mut names,
                            &locale,
                            version,
                            line,
                        )?;
                        output_lines.push(format!("{}elseif {} then", indent, cond));
                    }
                    "else" if tokens.len() == 1 => {
                        scopes.pop_scope();
                        scopes.push_scope();
                        output_lines.push(format!("{}else", indent));
                    }
                    "end" if tokens.len() == 1 => match block_kinds.pop() {
                        Some("loop") => match scopes.pop_loop() {
                            Some(label_id) => output_lines
                                .push(format!("{}  ::__continue_{}:: end", indent, label_id)),
                            None => output_lines.push(format!("{}end", indent)),
                        },
                        Some(_) => {
                            scopes.pop_scope();
                            output_lines.push(format!("{}end", indent));
                        }
                        None => output_lines.push(format!("{}end", indent)),
                    },
                    _ => {
                        output_lines.push(render_expr(
                            &tokens, &scopes, &mut names, &locale, version, line,
                        )?);
                    }
                }
            }
            Head::Command(command) => {
                if is_assignment {
                    if locale.is_english() && is_identifier(&word) && !lang_spec::is_keyword(&word)
                    {
                        let rhs =
                            render_expr(&tokens[2..], &scopes, &mut names, &locale, version, line)?;
                        scopes.declare_local(&word);
                        output_lines.push(format!("{}{} = {}", indent, names.declare(&word), rhs));
                    } else {
                        return Err(reserved_variable(&word, &locale, line));
                    }
                } else {
                    output_lines.push(command_call(
                        &command,
                        &tokens[1..],
                        &scopes,
                        &mut names,
                        &locale,
                        version,
                        line,
                        &indent,
                    )?);
                }
            }
            Head::Other(other) => {
                if other.contains('.') {
                    let message = locale.error("transpile.dotted_word", &[("word", &other)]);
                    output_lines.push(format!("{}error({})", indent, escape_lua_string(&message)));
                } else if is_assignment
                    && is_identifier(&other)
                    && takes_identifier(&other, &locale, version)
                {
                    let rhs =
                        render_expr(&tokens[2..], &scopes, &mut names, &locale, version, line)?;
                    scopes.declare_local(&other);
                    output_lines.push(format!("{}{} = {}", indent, names.declare(&other), rhs));
                } else if is_assignment
                    && !locale.is_english()
                    && is_reserved_word(&other, &locale, version)
                {
                    return Err(reserved_variable(&other, &locale, line));
                } else {
                    if is_identifier(&other) && !scopes.is_local(&other) {
                        if let Some(suggestion) = closest_known_word(&other, &locale, version) {
                            return Err(unknown_word_error(&locale, &other, &suggestion, line));
                        }
                    }
                    output_lines.push(command_call(
                        &other,
                        &tokens[1..],
                        &scopes,
                        &mut names,
                        &locale,
                        version,
                        line,
                        &indent,
                    )?);
                }
            }
        }
    }

    Ok(Transpiled {
        lua: output_lines.join("\n"),
        locale,
        version,
        variable_names: names.into_reverse(),
    })
}

/// True when `src` contains no unfinished `loop` or `if` block, in the
/// document's locale.
/// Profile for a hosted project script with manifest aliases.
pub fn project_profile(
    locales: &LocaleRegistry,
    version: u32,
    aliases: &[(String, String)],
) -> (u32, Arc<LocaleData>) {
    (version, profile_with_aliases(locales, version, aliases))
}

pub fn is_complete(src: &str, locales: &LocaleRegistry, forced: Option<&str>) -> bool {
    let locale = forced
        .and_then(|code| locales.resolve(code))
        .unwrap_or_else(|| locales.english());
    let mut depth = 0i32;
    for raw_line in src.lines() {
        let tokens = tokenize_line(raw_line);
        let Some(Token::Word(word)) = tokens.first() else {
            continue;
        };
        let canonical = locale
            .canonical_keyword(word)
            .map(str::to_string)
            .or_else(|| lang_spec::is_keyword(word).then(|| word.clone()));
        match canonical.as_deref() {
            Some("loop") | Some("if") => depth += 1,
            Some("end") => depth -= 1,
            _ => {}
        }
    }
    depth <= 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(src: &str) -> String {
        transpile(src, LocaleRegistry::embedded(), None)
            .expect("transpile")
            .lua
    }

    fn tr_in(src: &str, code: &str) -> String {
        transpile(src, LocaleRegistry::embedded(), Some(code))
            .expect("transpile")
            .lua
    }

    fn tr_err(src: &str) -> TranspileError {
        transpile(src, LocaleRegistry::embedded(), None).expect_err("transpile should fail")
    }

    fn tr_err_in(src: &str, code: &str) -> TranspileError {
        transpile(src, LocaleRegistry::embedded(), Some(code)).expect_err("transpile should fail")
    }

    fn complete(src: &str) -> bool {
        is_complete(src, LocaleRegistry::embedded(), None)
    }

    #[test]
    fn manifest_version_selects_the_api_profile() {
        let locales = crate::i18n::LocaleRegistry::load(None);
        let src = "ellipse(1, 2, 3, 4)\n";
        let versioned = super::transpile_project(src, &locales, 2, &[]).unwrap();
        assert_eq!(versioned.version, 2);
        assert!(versioned.lua.contains("ellipse"));
        assert!(super::transpile_project(src, &locales, 1, &[]).is_err());
    }

    #[test]
    fn detects_complete_interactive_blocks() {
        assert!(complete(""));
        assert!(complete("-- only a comment"));
        assert!(complete("pen red 6"));
        assert!(complete("tag = \"end\""));
        assert!(complete("end")); // stray end is left for Lua to report

        assert!(!complete("loop"));
        assert!(!complete("loop -- comment"));
        assert!(!complete("loop\nclear"));
        assert!(complete("loop\nclear\nend"));

        assert!(!complete("if key space\npen red"));
        assert!(!complete("if key space\npen red\nelse\npen blue"));
        assert!(complete("if key space\npen red\nelse\npen blue\nend"));

        assert!(!complete("if x\nloop\nclear\nend"));
        assert!(complete("if x\nloop\nclear\nend\nend"));
    }

    #[test]
    fn transpiles_parenthesized_calls() {
        let lua = tr("line(1, 2, 3)\nfullcircle(400, 300, 50, yellow)\nline()\n");
        assert!(lua.contains("line(1, 2, 3)"));
        assert!(lua.contains("fullcircle(400, 300, 50, \"yellow\")"));
        assert!(lua.contains("line()"));
    }

    #[test]
    fn suggests_command_for_typo() {
        let error = tr_err("cirkle 100 100 100\n");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("did you mean"), "{}", error.message);
        assert!(error.message.contains("circle"), "{}", error.message);
    }

    #[test]
    fn suggests_localized_command_for_typo() {
        let error = tr_err_in("cerlce 100 100 100\n", "fr");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("cercle"), "{}", error.message);
    }

    #[test]
    fn suggests_in_expression_call_position() {
        let error = tr_err("x = cirkle(100)\n");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("circle"), "{}", error.message);
    }

    #[test]
    fn suggests_keyword_for_typo() {
        let error = tr_err("whiel true\n");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("did you mean"), "{}", error.message);
        assert!(error.message.contains("while"), "{}", error.message);
    }

    #[test]
    fn suggests_transposed_command_for_typo() {
        let error = tr_err("plto 1 2\n");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("plot"), "{}", error.message);
    }

    #[test]
    fn leaves_unrelated_words_alone() {
        let lua = tr("foo 1 2\n");
        assert!(lua.contains("foo(1, 2)"), "{lua}");
    }

    #[test]
    fn skips_declared_locals() {
        let lua = tr("linn = 3\nlinn(1, 2)\n");
        assert!(lua.contains("linn = 3"), "{lua}");
        assert!(lua.contains("linn(1, 2)"), "{lua}");
    }

    #[test]
    fn transpiles_embedded_calls_and_grouped_arguments() {
        let src = "\
cx = 4
cy = 3
offset = 1
step = 0
loop
    step = step + 1
    if step > 10 or key escape
        break
    end
    if not key space and step < 3
        pen red
    end
    line cx cy (cx + 40) (cy + offset)
    rectangle (cx - 50) (cy - 50) 100 100
    playsound pop.wav
    playsound clip.xyz
    pen music.play
    tag = a.b
    savepng out.png
end
";
        let lua = tr(src);
        assert!(
            lua.contains("if step > 10 or key(\"escape\") then"),
            "{lua}"
        );
        assert!(
            lua.contains("if not key(\"space\") and step < 3 then"),
            "{lua}"
        );
        assert!(
            lua.contains("line(cx, cy, ( cx + 40 ), ( cy + offset ))"),
            "{lua}"
        );
        assert!(
            lua.contains("rectangle(( cx - 50 ), ( cy - 50 ), 100, 100)"),
            "{lua}"
        );
        assert!(lua.contains("playsound(\"pop.wav\")"), "{lua}");
        assert!(lua.contains("playsound(\"clip.xyz\")"), "{lua}");
        assert!(lua.contains("pen(\"music.play\")"), "{lua}");
        assert!(lua.contains("tag = \"a.b\""), "{lua}");
        assert!(lua.contains("savepng(\"out.png\")"), "{lua}");
        assert!(!lua.contains("\"key\""), "{lua}");

        // The generated code must be valid Lua.
        mlua::Lua::new()
            .load(&lua)
            .set_name("test.lua")
            .into_function()
            .unwrap_or_else(|e| panic!("invalid Lua: {e}\n{lua}"));
    }

    #[test]
    fn transpiles_drawtext_styles_and_colors() {
        let lua =
            tr("drawtext \"Game Over\" bold red\ndrawtext \"Subtitle\" #00ffaa\ndrawtext Hello\n");
        assert!(
            lua.contains("drawtext(\"Game Over\", \"bold\", \"red\")"),
            "{lua}"
        );
        assert!(lua.contains("drawtext(\"Subtitle\", \"#00ffaa\")"), "{lua}");
        assert!(lua.contains("drawtext(\"Hello\")"), "{lua}");
    }

    #[test]
    fn bare_object_lines_point_to_lua() {
        let lua = tr("music.play\n");
        assert!(lua.contains("error("), "{lua}");
        assert!(lua.contains("music.play"), "{lua}");
        assert!(lua.contains("in Lua"), "{lua}");
        mlua::Lua::new()
            .load(&lua)
            .set_name("object.crayon")
            .into_function()
            .unwrap_or_else(|e| panic!("invalid Lua: {e}\n{lua}"));
    }

    #[test]
    fn smoke_example_transpiles_to_valid_lua() {
        let src = include_str!("../examples/smoke.crayon");
        let lua = tr(src);
        mlua::Lua::new()
            .load(&lua)
            .set_name("smoke.lua")
            .into_function()
            .unwrap_or_else(|e| panic!("smoke.crayon produced invalid Lua: {e}\n{lua}"));
        assert_eq!(
            lua.lines().count(),
            src.lines().count(),
            "transpiled line numbers must match the source"
        );
    }

    #[test]
    fn transpiles_crayon_commands_variables_and_loops() {
        let src = r#"
cx = 400
cy = 300
pen red 6
playmusic my\ cool\ song.mid
loop
    clear
    circle cx cy 100
    if key space
        playsound "pop sound.wav"
        continue
    end
    if key escape
        break
    end
    flip
end
"#;
        let lua = tr(src);
        assert!(lua.contains("cx = 400"));
        assert!(lua.contains("cy = 300"));
        assert!(lua.contains("pen(\"red\", 6)"));
        assert!(lua.contains("playmusic(\"my cool song.mid\")"));
        assert!(lua.contains("while true do"));
        assert!(lua.contains("clear()"));
        assert!(lua.contains("circle(cx, cy, 100)"));
        assert!(lua.contains("if key(\"space\") then"));
        assert!(lua.contains("playsound(\"pop sound.wav\")"));
        assert!(lua.contains("goto __continue_1"));
        assert!(lua.contains("::__continue_1::"));
        assert!(lua.contains("flip()"));
        assert_eq!(
            lua.lines().count(),
            src.lines().count(),
            "transpiled line numbers must match source lines"
        );
    }

    #[test]
    fn transpiles_a_strict_french_script() {
        let src =
            "crayon #e63946 8\ncercle 800 600 220\nsi vrai\ndessinertexte \"Bonjour\" gras\nfin\n";
        let transpiled = transpile(src, LocaleRegistry::embedded(), Some("fr")).expect("french");
        let lua = transpiled.lua;
        assert_eq!(transpiled.locale.code, "fr");
        assert!(lua.contains("pen(\"#e63946\", 8)"), "{lua}");
        assert!(lua.contains("circle(800, 600, 220)"), "{lua}");
        assert!(lua.contains("if true then"), "{lua}");
        assert!(lua.contains("drawtext(\"Bonjour\", \"gras\")"), "{lua}");
        assert!(lua.contains("end"), "{lua}");
        assert_eq!(lua.lines().count(), src.lines().count());
        mlua::Lua::new()
            .load(&lua)
            .set_name("bonjour.lua")
            .into_function()
            .expect("valid Lua");
    }

    #[test]
    fn rejects_english_keywords_and_commands_in_french() {
        let error = transpile("line 0 0 10 10\n", LocaleRegistry::embedded(), Some("fr"))
            .expect_err("english command must fail");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("ligne"), "{}", error.message);

        let error = transpile("si vrai\nfin\n", LocaleRegistry::embedded(), Some("fr"))
            .expect("localized if works");
        assert!(error.lua.contains("if true then"));

        let error = transpile("if vrai\nfin\n", LocaleRegistry::embedded(), Some("fr"))
            .expect_err("english if must fail");
        assert!(error.message.contains("si"), "{}", error.message);
    }

    #[test]
    fn language_is_a_primary_command_under_manifest_alias() {
        let registry = LocaleRegistry::embedded();

        let english = super::transpile_project("language()\n", registry, 2, &[]).expect("english");
        assert!(english.lua.contains("language()"), "{}", english.lua);

        let aliases = vec![("language".to_string(), "langue".to_string())];
        let french =
            super::transpile_project("langue()\n", registry, 2, &aliases).expect("translated");
        assert!(french.lua.contains("language()"), "{}", french.lua);

        let error = super::transpile_project("language()\n", registry, 2, &aliases)
            .expect_err("english spelling is rejected once translated");
        assert!(error.message.contains("langue"), "{}", error.message);
    }

    #[test]
    fn language_is_version_gated_and_not_reserved_in_v1() {
        let registry = LocaleRegistry::embedded();

        // The default version is 1: calling the v2 command reports the version.
        let error = transpile("language()\n", registry, None).expect_err("v1 call");
        assert!(error.message.contains("version 1"), "{}", error.message);

        // In v1 the name is an ordinary identifier.
        let variable =
            transpile("language = 5\ndrawtext language\n", registry, None).expect("v1 variable");
        assert!(variable.lua.contains("language = 5"), "{}", variable.lua);
        assert!(
            variable.lua.contains("drawtext(language)"),
            "{}",
            variable.lua
        );

        // v2 reserves its command spellings through the manifest alias.
        let aliases = vec![("language".to_string(), "langue".to_string())];
        let error = super::transpile_project("langue = 5\n", registry, 2, &aliases)
            .expect_err("v2 command is reserved");
        assert!(error.message.contains("langue"), "{}", error.message);

        // A v1 alias table may name the command, but v1 does not reserve it.
        let assigned = super::transpile_project("langue = 5\n", registry, 1, &aliases)
            .expect("v1 alias is an ordinary identifier");
        assert!(assigned.lua.contains("langue = 5"), "{}", assigned.lua);
    }

    #[test]
    fn cursor_is_version_gated_and_not_reserved_in_v1() {
        let registry = LocaleRegistry::embedded();

        let error = transpile("cursor('text')\n", registry, None).expect_err("v1 call");
        assert!(error.message.contains("version 1"), "{}", error.message);

        // In v1 the name is an ordinary identifier.
        let variable =
            transpile("cursor = 5\nline 1 1 cursor 4\n", registry, None).expect("v1 variable");
        assert!(variable.lua.contains("cursor = 5"), "{}", variable.lua);
        assert!(
            variable.lua.contains("line(1, 1, cursor, 4)"),
            "{}",
            variable.lua
        );

        // v2 reserves the manifest alias spelling.
        let aliases = vec![("cursor".to_string(), "curseur".to_string())];
        let error = super::transpile_project("curseur = 5\n", registry, 2, &aliases)
            .expect_err("v2 command is reserved");
        assert!(error.message.contains("curseur"), "{}", error.message);

        // ...while v1 keeps it usable as an ordinary identifier.
        let localized =
            super::transpile_project("curseur = 5\n", registry, 1, &aliases).expect("localized v1");
        assert!(localized.lua.contains("curseur = 5"), "{}", localized.lua);
    }

    #[test]
    fn english_rectangle_and_legacy_rect_alias_transpile() {
        let lua = tr("rectangle 100 100 300 200\nrect 100 100 300 200\n\
             fullrectangle 100 100 300 200\nfullrect 100 100 300 200\n");
        assert!(lua.contains("rectangle(100, 100, 300, 200)"), "{lua}");
        assert!(lua.contains("rect(100, 100, 300, 200)"), "{lua}");
        assert!(lua.contains("fullrectangle(100, 100, 300, 200)"), "{lua}");
        assert!(lua.contains("fullrect(100, 100, 300, 200)"), "{lua}");
    }

    #[test]
    fn localized_legacy_rect_alias_is_rejected() {
        let error = transpile(
            "rect 100 100 300 200\n",
            LocaleRegistry::embedded(),
            Some("fr"),
        )
        .expect_err("legacy alias must fail in French");
        assert_eq!(error.line, 1);
        assert!(error.message.contains("rectangle"), "{}", error.message);
    }

    #[test]
    fn french_argument_words_remain_strings() {
        let src = "crayon red\nsi touche espace alors\n  cercle 1 2 3\nfin\n";
        let lua = transpile(src, LocaleRegistry::embedded(), Some("fr"))
            .expect("french")
            .lua;
        assert!(lua.contains("pen(\"red\")"), "{lua}");
        assert!(lua.contains("if key(\"espace\") then"), "{lua}");
    }

    #[test]
    fn localized_blocks_are_complete() {
        let locales = LocaleRegistry::embedded();
        assert!(!is_complete("si vrai", locales, Some("fr")));
        assert!(is_complete("si vrai\nfin", locales, Some("fr")));
        assert!(!is_complete("boucle", locales, Some("fr")));
        assert!(is_complete("boucle\nfin", locales, Some("fr")));
    }

    #[test]
    fn default_api_version_is_v1() {
        let locales = LocaleRegistry::embedded();
        let implicit = super::transpile("pen red\n", locales, None).expect("default v1");
        assert_eq!(implicit.version, 1);
    }

    #[test]
    fn manifest_aliases_canonicalize_keywords_and_commands() {
        let aliases = vec![
            ("if".to_string(), "si".to_string()),
            ("end".to_string(), "fin".to_string()),
            ("fullcircle".to_string(), "cercleplein".to_string()),
        ];
        let lua = super::transpile_project(
            "si true\n  cercleplein 1 2 3\nfin\n",
            LocaleRegistry::embedded(),
            1,
            &aliases,
        )
        .expect("manifest aliases")
        .lua;
        assert!(lua.contains("if true then"), "{lua}");
        assert!(lua.contains("fullcircle(1, 2, 3)"), "{lua}");
        assert!(lua.contains("end"), "{lua}");
    }

    #[test]
    fn translated_english_words_are_rejected() {
        let aliases = vec![
            ("if".to_string(), "si".to_string()),
            ("end".to_string(), "fin".to_string()),
        ];
        let error =
            super::transpile_project("if vrai\nfin\n", LocaleRegistry::embedded(), 1, &aliases)
                .expect_err("English if must be rejected");
        assert!(error.message.contains("si"), "{}", error.message);
    }

    #[test]
    fn removed_underscore_names_suggest_the_new_names() {
        let error = super::transpile("flood_fill 1 2\n", LocaleRegistry::embedded(), None)
            .expect_err("removed name");
        assert!(error.message.contains("floodfill"), "{}", error.message);
    }

    #[test]
    fn zero_arg_commands_work_in_conditions() {
        let lua = transpile(
            "si manetteconnectée alors\n  cercle 1 2 3\nfin\n",
            LocaleRegistry::embedded(),
            Some("fr"),
        )
        .expect("french")
        .lua;
        assert!(lua.contains("if gpconnected() then"), "{lua}");
    }

    #[test]
    fn embedded_spanish_italian_and_german_scripts_transpile() {
        let cases = [
            (
                "es",
                "lápiz red\nsi verdadero entonces\n  círculo 1 2 3\nfin\n",
            ),
            ("it", "penna red\nse vero allora\n  cerchio 1 2 3\nfine\n"),
            ("de", "stift red\nwenn wahr dann\n  kreis 1 2 3\nende\n"),
        ];
        for (code, body) in cases {
            let source = body;
            let lua = transpile(source, LocaleRegistry::embedded(), Some(code))
                .unwrap_or_else(|error| panic!("{code}: {}", error.message))
                .lua;
            assert!(lua.contains("pen(\"red\")"), "{code}: {lua}");
            assert!(lua.contains("if true then"), "{code}: {lua}");
            assert!(lua.contains("circle(1, 2, 3)"), "{code}: {lua}");
            assert!(lua.contains("end"), "{code}: {lua}");
            assert_eq!(lua.lines().count(), source.lines().count(), "{code}");
        }
    }

    #[test]
    fn every_localized_locale_rejects_english_commands() {
        let cases = [
            ("es", "lápiz"),
            ("it", "penna"),
            ("de", "stift"),
            ("ru", "карандаш"),
        ];
        for (code, suggestion) in cases {
            let error = transpile("pen red\n", LocaleRegistry::embedded(), Some(code))
                .expect_err("English command must fail");
            assert!(
                error.message.contains(suggestion),
                "{code}: {}",
                error.message
            );
        }
    }

    #[test]
    fn identifiers_accept_unicode_words_and_reject_non_identifiers() {
        assert!(is_identifier("abc"));
        assert!(is_identifier("_x"));
        assert!(is_identifier("счёт"));
        assert!(is_identifier("центр_x"));
        assert!(is_identifier("й"));
        assert!(is_identifier("и\u{0306}"));
        assert!(!is_identifier("9x"));
        assert!(!is_identifier("x-1"));
        assert!(!is_identifier("a.b"));
        assert!(!is_identifier("🙂"));
    }

    #[test]
    fn russian_script_with_native_variables_transpiles_to_valid_lua() {
        let src = "\
счёт = 1
центр_x = 800
центр_y = 600
линия центр_x центр_y 1000 700
если счёт > 0 тогда
  круг центр_x центр_y 100
конец
";
        let transpiled = transpile(src, LocaleRegistry::embedded(), Some("ru")).expect("russian");
        let lua = transpiled.lua;
        assert_eq!(transpiled.locale.code, "ru");
        assert!(lua.contains("line("), "{lua}");
        assert!(lua.contains("circle("), "{lua}");
        assert!(lua.contains("if "), "{lua}");
        assert!(!lua.contains("счёт"), "{lua}");
        assert!(!lua.contains("центр_x"), "{lua}");
        assert!(lua.contains("_cz_"), "{lua}");
        assert_eq!(
            transpiled.variable_names.len(),
            3,
            "{:?}",
            transpiled.variable_names
        );
        assert!(transpiled.variable_names.values().any(|v| v == "счёт"));
        assert!(transpiled.variable_names.values().any(|v| v == "центр_x"));
        assert_eq!(lua.lines().count(), src.lines().count());
        mlua::Lua::new()
            .load(&lua)
            .set_name("russian.lua")
            .into_function()
            .unwrap_or_else(|e| panic!("invalid Lua: {e}\n{lua}"));
    }

    #[test]
    fn ascii_identifiers_are_not_hashed() {
        let src = "cx = 400\npen red\nline cx 0 10 10\n";
        let lua = tr(src);
        assert!(!lua.contains("_cz_"), "{lua}");
        assert!(lua.contains("cx = 400"), "{lua}");
        assert!(lua.contains("line(cx, 0, 10, 10)"), "{lua}");
    }

    #[test]
    fn non_ascii_arguments_without_declaration_stay_strings() {
        let lua = tr_in("круг привет 1 2\n", "ru");
        assert!(lua.contains("circle(\"привет\", 1, 2)"), "{lua}");
        assert!(!lua.contains("_cz_"), "{lua}");
    }

    #[test]
    fn localized_words_are_not_hashed() {
        let lua = tr_in("карандаш red\nкруг 1 2 3\nесли истина тогда\nконец\n", "ru");
        assert!(lua.contains("pen(\"red\")"), "{lua}");
        assert!(lua.contains("circle(1, 2, 3)"), "{lua}");
        assert!(lua.contains("if true then"), "{lua}");
        assert!(lua.contains("end"), "{lua}");
        assert!(!lua.contains("_cz_"), "{lua}");
    }

    #[test]
    fn russian_strings_and_comments_are_left_untouched() {
        let lua = tr_in("-- счёт привет\nнаписатьтекст \"счёт\"\n", "ru");
        assert!(lua.contains("-- счёт привет"), "{lua}");
        assert!(lua.contains("drawtext(\"счёт\")"), "{lua}");
        assert!(!lua.contains("_cz_"), "{lua}");
    }

    #[test]
    fn native_name_hash_is_stable_across_runs_and_locales() {
        let english = transpile("счёт = 1\n", LocaleRegistry::embedded(), None).expect("english");
        let russian =
            transpile("счёт = 1\n", LocaleRegistry::embedded(), Some("ru")).expect("russian");
        let again =
            transpile("счёт = 1\n", LocaleRegistry::embedded(), Some("ru")).expect("russian");
        let name = |t: &Transpiled| t.variable_names.keys().next().cloned().unwrap();
        assert_eq!(name(&english), name(&russian));
        assert_eq!(name(&russian), name(&again));
        assert_eq!(russian.variable_names[&name(&russian)], "счёт");
    }

    #[test]
    fn nfc_and_nfd_spellings_share_one_variable() {
        let src = "\u{0439} = 1\n\u{0438}\u{0306} = 2\n";
        let transpiled = transpile(src, LocaleRegistry::embedded(), Some("ru")).expect("russian");
        assert_eq!(
            transpiled.variable_names.len(),
            1,
            "{:?}",
            transpiled.variable_names
        );
        let lua = transpiled.lua;
        let lines: Vec<&str> = lua.lines().collect();
        assert_eq!(
            lines[0].split(' ').next(),
            lines[1].split(' ').next(),
            "{lua}"
        );
    }

    #[test]
    fn ascii_identifier_equal_to_a_generated_base_is_avoided() {
        let probe =
            transpile("счёт = 1\n", LocaleRegistry::embedded(), Some("ru")).expect("russian");
        let base = probe.variable_names.keys().next().cloned().unwrap();
        let src = format!("{base} = 5\nсчёт = 1\n");
        let transpiled = transpile(&src, LocaleRegistry::embedded(), Some("ru")).expect("russian");
        assert!(
            transpiled.lua.contains(&format!("{}_1 = 1", base)),
            "{}",
            transpiled.lua
        );
        assert_eq!(transpiled.variable_names[&format!("{base}_1")], "счёт");
        assert!(!transpiled.variable_names.contains_key(&base));
        assert!(
            transpiled
                .lua_with_name_header()
                .contains(&format!("-- счёт -> {base}_1")),
            "{}",
            transpiled.lua_with_name_header()
        );
    }

    #[test]
    fn non_ascii_call_head_is_hashed_and_reversed() {
        let transpiled =
            transpile("неизвестно()\n", LocaleRegistry::embedded(), Some("ru")).expect("russian");
        assert!(transpiled.lua.contains("_cz_"), "{}", transpiled.lua);
        assert!(
            transpiled
                .variable_names
                .values()
                .any(|v| v == "неизвестно"),
            "{:?}",
            transpiled.variable_names
        );
        mlua::Lua::new()
            .load(&transpiled.lua)
            .set_name("unknown.lua")
            .into_function()
            .expect("valid Lua");
    }

    #[test]
    fn accented_localized_vocabulary_transpiles() {
        let cases = [
            (
                "fr",
                "crayon red\népaisseur 4\nboucle\n  arrêter\nfin\n",
                "thickness(4)",
            ),
            (
                "es",
                "lápiz red\ncírculolleno 1 2 3\n",
                "fullcircle(1, 2, 3)",
            ),
            (
                "it",
                "rettangolopieno 1 2 3 4\n",
                "fullrectangle(1, 2, 3, 4)",
            ),
            (
                "de",
                "gefülltesrechteck 1 2 3 4\n",
                "fullrectangle(1, 2, 3, 4)",
            ),
            (
                "ru",
                "если кликмыши левая тогда\n  круг 1 2 3\nконец\n",
                "mouseclick(\"левая\")",
            ),
        ];
        for (code, body, expected) in cases {
            let source = body;
            let lua = transpile(source, LocaleRegistry::embedded(), Some(code))
                .unwrap_or_else(|error| panic!("{code}: {}", error.message))
                .lua;
            assert!(lua.contains(expected), "{code}: {lua}");
            assert_eq!(lua.lines().count(), source.lines().count(), "{code}");
        }
    }

    #[test]
    fn exported_lua_has_a_native_name_header() {
        let transpiled = transpile(
            "счёт = 1\nцентр_x = 2\n",
            LocaleRegistry::embedded(),
            Some("ru"),
        )
        .expect("russian");
        let exported = transpiled.lua_with_name_header();
        assert!(
            exported.starts_with("-- Crayon API version 1.\n"),
            "{exported}"
        );
        assert!(
            exported.contains("-- Crayon native variable names"),
            "{exported}"
        );
        for (generated, original) in &transpiled.variable_names {
            assert!(
                exported.contains(&format!("-- {original} -> {generated}")),
                "{exported}"
            );
        }
        let header = exported.strip_suffix(&transpiled.lua).expect("body");
        assert!(header.ends_with("\n\n"), "{header:?}");
        let score = exported.find("-- счёт -> ").expect("score mapping");
        let centre = exported.find("-- центр_x -> ").expect("centre mapping");
        assert!(score < centre, "{exported}");
        mlua::Lua::new()
            .load(&exported)
            .set_name("export.lua")
            .into_function()
            .expect("valid Lua with header");
    }

    #[test]
    fn ascii_export_has_only_the_version_header() {
        let transpiled = transpile("cx = 1\n", LocaleRegistry::embedded(), None).expect("english");
        let exported = transpiled.lua_with_name_header();
        assert!(
            exported.starts_with("-- Crayon API version 1.\n\n"),
            "{exported}"
        );
        assert!(exported.ends_with(&transpiled.lua), "{exported}");
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;

    #[test]
    fn drawimage_accepts_partial_dimensions() {
        let registry = LocaleRegistry::embedded();
        let lua = transpile_project(
            "drawimage \"assets/a.png\" 10 20 nil 40\ndrawimage \"b.png\" 1 2 30 nil\ndrawimage c.png 3 4\n",
            registry,
            2,
            &[],
        )
        .expect("drawimage")
        .lua;
        assert!(
            lua.contains("drawimage(\"assets/a.png\", 10, 20, nil, 40)"),
            "{lua}"
        );
        assert!(lua.contains("drawimage(\"b.png\", 1, 2, 30, nil)"), "{lua}");
        assert!(lua.contains("drawimage(\"c.png\", 3, 4)"), "{lua}");
    }

    #[test]
    fn drawimage_is_version_two_only() {
        let registry = LocaleRegistry::embedded();
        let error =
            transpile("drawimage \"a.png\" 0 0\n", registry, None).expect_err("v1 drawimage");
        assert!(error.message.contains("version 1"), "{}", error.message);
    }
}
