use std::collections::HashSet;

const GLOBAL_RESERVED: &[&str] = &[
    "loop", "end", "break", "continue", "if", "then", "else", "elseif", "while", "for", "in", "do",
    "repeat", "until", "function", "return", "local", "true", "false", "nil", "and", "or", "not",
];

fn is_global_reserved(word: &str) -> bool {
    GLOBAL_RESERVED.contains(&word)
}

fn is_number_literal(tok: &str) -> bool {
    tok.parse::<f64>().is_ok()
}

fn is_identifier(tok: &str) -> bool {
    let mut chars = tok.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// True when a bare word should stay Lua code rather than becoming a string.
/// In `.crayon`, any word containing a dot is a string (there are no objects);
/// numbers with dots are tokenized as `Number` and are not affected.
fn is_code_word(word: &str, scopes: &ScopeStack) -> bool {
    is_global_reserved(word) || scopes.is_local(word)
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
            top.insert(name.to_string());
        }
    }

    fn is_local(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|s| s.contains(name))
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

/// Renders an expression token slice, converting bare non-reserved non-local words into Lua strings.
fn render_expr(tokens: &[Token], scopes: &ScopeStack) -> String {
    let mut out = Vec::with_capacity(tokens.len());
    for (idx, tok) in tokens.iter().enumerate() {
        match tok {
            Token::Number(n) => out.push(n.clone()),
            Token::Str(s) => out.push(escape_lua_string(s)),
            Token::Symbol(sym) => out.push(sym.clone()),
            Token::Word(w) => {
                // A dotted word is always a string in `.crayon`; objects and
                // member access belong in Lua. Otherwise, if followed by `(`,
                // keep the word as a Lua function call identifier.
                let next_is_paren =
                    matches!(tokens.get(idx + 1), Some(Token::Symbol(s)) if s == "(");
                if is_code_word(w, scopes) || (next_is_paren && !w.contains('.')) {
                    out.push(w.clone());
                } else {
                    out.push(escape_lua_string(w));
                }
            }
        }
    }
    out.join(" ")
}

/// True when `tokens` could be the argument list of a bare command call.
fn is_call_like(tokens: &[Token]) -> bool {
    !tokens.is_empty()
        && tokens.iter().all(|t| match t {
            Token::Symbol(s) => matches!(s.as_str(), "(" | ")" | ","),
            Token::Word(w) => !is_global_reserved(w),
            _ => true,
        })
}

/// Splits on a top-level `and` / `or`, ignoring occurrences inside parens.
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

/// Renders a condition. Bare command forms such as `key space` become calls
/// (`key("space")`), including when joined by `and`, `or`, `not`, or parens.
fn render_condition(tokens: &[Token], scopes: &ScopeStack) -> String {
    if tokens.is_empty() {
        return String::new();
    }

    // `or` has the lowest precedence, then `and`, then `not`.
    let parts = split_top_level(tokens, "or");
    if parts.len() > 1 {
        return parts
            .into_iter()
            .map(|part| render_condition(part, scopes))
            .collect::<Vec<_>>()
            .join(" or ");
    }

    let parts = split_top_level(tokens, "and");
    if parts.len() > 1 {
        return parts
            .into_iter()
            .map(|part| render_condition(part, scopes))
            .collect::<Vec<_>>()
            .join(" and ");
    }

    if matches!(tokens.first(), Some(Token::Word(w)) if w == "not") {
        return format!("not {}", render_condition(&tokens[1..], scopes));
    }

    if is_wrapped_in_parens(tokens) {
        let inner = &tokens[1..tokens.len() - 1];
        return format!("({})", render_condition(inner, scopes));
    }

    if let Some(Token::Word(cmd)) = tokens.first() {
        if !is_code_word(cmd, scopes) && !cmd.contains('.') {
            let rest = &tokens[1..];
            if is_call_like(rest) {
                let args: Vec<String> = split_call_args(rest)
                    .into_iter()
                    .map(|slice| render_expr(slice, scopes))
                    .collect();
                return format!("{}({})", cmd, args.join(", "));
            }
        }
    }
    render_expr(tokens, scopes)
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
/// Simple rule: each value token (`Word`, `Number`, `Str`) is one argument unless joined by binary operators (`+`, `-`, `*`, `/`, `%`, `..`).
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

/// Transpiles `.crayon` source code into valid Lua 5.4 source code.
pub fn transpile(src: &str) -> String {
    let mut scopes = ScopeStack::new();
    let mut block_kinds: Vec<&'static str> = Vec::new();
    let mut output_lines = Vec::new();

    for raw_line in src.lines() {
        let indent: String = raw_line.chars().take_while(|c| c.is_whitespace()).collect();
        let tokens = tokenize_line(raw_line);

        if tokens.is_empty() {
            output_lines.push(raw_line.to_string());
            continue;
        }

        match &tokens[0] {
            // `loop` -> `while true do`
            Token::Word(w) if w == "loop" && tokens.len() == 1 => {
                scopes.push_loop();
                block_kinds.push("loop");
                output_lines.push(format!("{}while true do", indent));
            }

            // `continue` -> `goto __continue_N`
            Token::Word(w) if w == "continue" && tokens.len() == 1 => {
                if let Some(label_id) = scopes.current_loop_label() {
                    output_lines.push(format!("{}goto __continue_{}", indent, label_id));
                } else {
                    output_lines.push(format!("{}-- error: continue outside loop", indent));
                }
            }

            // `break` -> `break`
            Token::Word(w) if w == "break" && tokens.len() == 1 => {
                output_lines.push(format!("{}break", indent));
            }

            // `if <cond> [then]` -> `if <cond> then`
            Token::Word(w) if w == "if" => {
                scopes.push_scope();
                block_kinds.push("if");
                let mut cond_tokens = &tokens[1..];
                if matches!(cond_tokens.last(), Some(Token::Word(t)) if t == "then") {
                    cond_tokens = &cond_tokens[..cond_tokens.len() - 1];
                }
                let cond = render_condition(cond_tokens, &scopes);
                output_lines.push(format!("{}if {} then", indent, cond));
            }

            // `elseif <cond> [then]`
            Token::Word(w) if w == "elseif" => {
                scopes.pop_scope();
                scopes.push_scope();
                let mut cond_tokens = &tokens[1..];
                if matches!(cond_tokens.last(), Some(Token::Word(t)) if t == "then") {
                    cond_tokens = &cond_tokens[..cond_tokens.len() - 1];
                }
                let cond = render_condition(cond_tokens, &scopes);
                output_lines.push(format!("{}elseif {} then", indent, cond));
            }

            // `else`
            Token::Word(w) if w == "else" && tokens.len() == 1 => {
                scopes.pop_scope();
                scopes.push_scope();
                output_lines.push(format!("{}else", indent));
            }

            // `end`
            Token::Word(w) if w == "end" && tokens.len() == 1 => {
                match block_kinds.pop() {
                    Some("loop") => {
                        match scopes.pop_loop() {
                            // Keep the trailing label and `end` on one line so
                            // compiled line numbers stay aligned with the
                            // original `.crayon` source.
                            Some(label_id) => output_lines
                                .push(format!("{}  ::__continue_{}:: end", indent, label_id)),
                            None => output_lines.push(format!("{}end", indent)),
                        }
                    }
                    Some(_) => {
                        scopes.pop_scope();
                        output_lines.push(format!("{}end", indent));
                    }
                    None => {
                        output_lines.push(format!("{}end", indent));
                    }
                }
            }

            // Object access is not part of `.crayon`: a dotted word is always
            // a string, so a line beginning with one has no statement form.
            // Point the script author at Lua instead of emitting broken Lua.
            Token::Word(w) if w.contains('.') => {
                let msg = format!(
                    "crayon: objects are not available ('{w}' is a string); write this feature in Lua"
                );
                output_lines.push(format!("{}error({})", indent, escape_lua_string(&msg)));
            }

            // Variable allocation: `<ident> = <expr...>`
            Token::Word(name)
                if is_identifier(name)
                    && !is_global_reserved(name)
                    && matches!(tokens.get(1), Some(Token::Symbol(s)) if s == "=") =>
            {
                let rhs = render_expr(&tokens[2..], &scopes);
                scopes.declare_local(name);
                output_lines.push(format!("{}{} = {}", indent, name, rhs));
            }

            // Command call: `<cmd> [arg1 arg2 ...]`
            Token::Word(cmd) if !is_global_reserved(cmd) => {
                let mut arg_tokens = &tokens[1..];
                // Accept the familiar `cmd(a, b)` form as well as `cmd a b`.
                if is_wrapped_in_parens(arg_tokens) {
                    arg_tokens = &arg_tokens[1..arg_tokens.len() - 1];
                }
                let arg_slices = split_call_args(arg_tokens);
                let rendered_args: Vec<String> = arg_slices
                    .into_iter()
                    .map(|slice| render_expr(slice, &scopes))
                    .collect();
                output_lines.push(format!("{}{}({})", indent, cmd, rendered_args.join(", ")));
            }

            // Fallback passthrough
            _ => {
                output_lines.push(render_expr(&tokens, &scopes));
            }
        }
    }

    output_lines.join("\n")
}

/// True when `src` contains no unfinished `loop` or `if` block. The
/// interactive prompt uses this to decide whether to keep collecting lines
/// (and show a continuation cue) or to run what it has.
pub fn is_complete(src: &str) -> bool {
    let mut depth = 0i32;
    for raw_line in src.lines() {
        let tokens = tokenize_line(raw_line);
        match tokens.first() {
            Some(Token::Word(w)) if w == "loop" || w == "if" => depth += 1,
            Some(Token::Word(w)) if w == "end" => depth -= 1,
            _ => {}
        }
    }
    // A stray `end` is complete: run it and let Lua report the error.
    depth <= 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_complete_interactive_blocks() {
        assert!(is_complete(""));
        assert!(is_complete("-- only a comment"));
        assert!(is_complete("pen red 6"));
        assert!(is_complete("tag = \"end\""));
        assert!(is_complete("end")); // stray end is left for Lua to report

        assert!(!is_complete("loop"));
        assert!(!is_complete("loop -- comment"));
        assert!(!is_complete("loop\nclear"));
        assert!(is_complete("loop\nclear\nend"));

        assert!(!is_complete("if key space\npen red"));
        assert!(!is_complete("if key space\npen red\nelse\npen blue"));
        assert!(is_complete("if key space\npen red\nelse\npen blue\nend"));

        assert!(!is_complete("if x\nloop\nclear\nend"));
        assert!(is_complete("if x\nloop\nclear\nend\nend"));
    }

    #[test]
    fn transpiles_parenthesized_calls() {
        let lua = transpile("line(1, 2, 3)\nfullcircle(400, 300, 50, yellow)\nline()\n");
        assert!(lua.contains("line(1, 2, 3)"));
        assert!(lua.contains("fullcircle(400, 300, 50, \"yellow\")"));
        assert!(lua.contains("line()"));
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
    rect (cx - 50) (cy - 50) 100 100
    playsound pop.wav
    playsound clip.xyz
    pen music.play
    tag = a.b
    save_png out.png
end
";
        let lua = transpile(src);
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
            lua.contains("rect(( cx - 50 ), ( cy - 50 ), 100, 100)"),
            "{lua}"
        );
        assert!(lua.contains("playsound(\"pop.wav\")"), "{lua}");
        assert!(lua.contains("playsound(\"clip.xyz\")"), "{lua}");
        assert!(lua.contains("pen(\"music.play\")"), "{lua}");
        assert!(lua.contains("tag = \"a.b\""), "{lua}");
        assert!(lua.contains("save_png(\"out.png\")"), "{lua}");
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
        let lua = transpile(
            "drawtext \"Game Over\" bold red\ndrawtext \"Subtitle\" #00ffaa\ndrawtext Hello\n",
        );
        assert!(
            lua.contains("drawtext(\"Game Over\", \"bold\", \"red\")"),
            "{lua}"
        );
        assert!(lua.contains("drawtext(\"Subtitle\", \"#00ffaa\")"), "{lua}");
        assert!(lua.contains("drawtext(\"Hello\")"), "{lua}");
    }

    #[test]
    fn bare_object_lines_point_to_lua() {
        let lua = transpile("music.play\n");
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
    fn stress_example_transpiles_to_valid_lua() {
        let src = include_str!("../examples/stress.crayon");
        let lua = transpile(src);
        mlua::Lua::new()
            .load(&lua)
            .set_name("stress.lua")
            .into_function()
            .unwrap_or_else(|e| panic!("stress.crayon produced invalid Lua: {e}\n{lua}"));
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
        let lua = transpile(src);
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
}
