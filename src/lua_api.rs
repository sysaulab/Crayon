use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use mlua::{Function, Lua, MultiValue, Table, Value};

use crate::audio::AudioEngine;
use crate::brush::Pen;
use crate::clock::RunClock;
use crate::config;
use crate::help::{crayon_help_text_for, crayon_help_topic_text_for, help_text, help_topic_text};
use crate::menu::{ItemOptions, MenuManager};
use crate::output::Output;
use crate::pacing::PacingState;
use crate::page::PageManager;
use crate::text::{TextAttributes, TextEngine};
use crate::timers::{TimerOptions, TimerStore};

fn note_to_freq(name: &str) -> Result<f32, String> {
    let s = name.trim().to_uppercase();
    if let Ok(n) = s.parse::<f32>() {
        if n.is_finite() && n > 0.0 {
            return Ok(n);
        }
        return Err(format!("frequency must be greater than 0 (got {n})"));
    }

    let chars: Vec<char> = s.chars().collect();
    let Some(&note) = chars.first() else {
        return Err("note is missing (use a name like \"C4\" or a frequency in Hz)".into());
    };
    let semitone = match note {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => {
            return Err(format!(
                "unknown note '{name}' (use a name like \"C4\" or a frequency in Hz)"
            ))
        }
    };

    let mut acc: i64 = 0;
    let mut i = 1usize;
    while i < chars.len() && chars[i] == '#' {
        acc += 1;
        i += 1;
    }
    let rest: String = chars[i..].iter().collect();
    let octave: i64 = if rest.is_empty() {
        config::DEFAULT_NOTE_OCTAVE as i64
    } else {
        rest.parse()
            .map_err(|_| format!("invalid octave in note '{name}' (use a name like \"C4\")"))?
    };

    // Use i128 so an absurd octave reported by the parser cannot overflow the
    // arithmetic; then bound the result to a musically sane MIDI range.
    let midi = 12i128 * (octave as i128 + 1) + semitone as i128 + acc as i128;
    if !(-1000..=1000).contains(&midi) {
        return Err(crate::i18n::script_locale().error("api.playnote.range", &[("name", name)]));
    }
    let freq =
        config::CONCERT_A as f64 * 2.0f64.powf((midi - config::MIDI_A4 as i128) as f64 / 12.0);
    if !freq.is_finite() || freq <= 0.0 || freq > f32::MAX as f64 {
        return Err(crate::i18n::script_locale().error("api.playnote.range", &[("name", name)]));
    }
    Ok(freq as f32)
}

fn read_opt_number(
    function: &str,
    tbl: Option<&Table>,
    key: &str,
    default: f64,
) -> mlua::Result<f64> {
    let Some(t) = tbl else {
        return Ok(default);
    };
    match t.get::<Value>(key)? {
        Value::Nil => Ok(default),
        Value::Number(n) => Ok(n),
        Value::Integer(i) => Ok(i as f64),
        v => Err(api_error(
            function,
            api_msg(
                "api.option.number",
                &[("key", key), ("got", &type_name(&v))],
            ),
        )),
    }
}

fn read_opt_bool(
    function: &str,
    tbl: Option<&Table>,
    key: &str,
    default: bool,
) -> mlua::Result<bool> {
    let Some(t) = tbl else {
        return Ok(default);
    };
    match t.get::<Value>(key)? {
        Value::Nil => Ok(default),
        Value::Boolean(b) => Ok(b),
        v => Err(api_error(
            function,
            api_msg("api.option.bool", &[("key", key), ("got", &type_name(&v))]),
        )),
    }
}

/// Lua 5.4 has separate integer and float values; accept both as numbers.
#[cfg(test)]
fn value_number(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => Some(*n),
        Some(Value::Integer(i)) => Some(*i as f64),
        _ => None,
    }
}

/// Lua's integer and float values are both just "number" to a script author.
fn lua_type(value: &Value) -> &'static str {
    match value {
        Value::Integer(_) | Value::Number(_) => "number",
        other => other.type_name(),
    }
}

/// Read a required numeric argument with a named, user-facing error.
fn arg_number(
    function: &str,
    args: &mlua::MultiValue,
    index: usize,
    name: &str,
) -> mlua::Result<f64> {
    match args.get(index) {
        Some(Value::Number(n)) => Ok(*n),
        Some(Value::Integer(i)) => Ok(*i as f64),
        Some(Value::Nil) | None => {
            let pos = (index + 1).to_string();
            Err(api_error(
                function,
                api_msg("api.arg.number_missing", &[("pos", &pos), ("name", name)]),
            ))
        }
        Some(v) => {
            let pos = (index + 1).to_string();
            Err(api_error(
                function,
                api_msg(
                    "api.arg.number",
                    &[("pos", &pos), ("name", name), ("got", &type_name(v))],
                ),
            ))
        }
    }
}

fn opt_arg_number(
    function: &str,
    args: &mlua::MultiValue,
    index: usize,
    name: &str,
) -> mlua::Result<Option<f64>> {
    match args.get(index) {
        Some(Value::Nil) | None => Ok(None),
        Some(Value::Number(n)) => Ok(Some(*n)),
        Some(Value::Integer(i)) => Ok(Some(*i as f64)),
        Some(v) => {
            let pos = (index + 1).to_string();
            Err(api_error(
                function,
                api_msg(
                    "api.arg.number",
                    &[("pos", &pos), ("name", name), ("got", &type_name(v))],
                ),
            ))
        }
    }
}

fn arg_u32(function: &str, args: &mlua::MultiValue, index: usize, name: &str) -> mlua::Result<u32> {
    match args.get(index) {
        Some(Value::Integer(i)) if *i >= 0 && *i <= u32::MAX as i64 => Ok(*i as u32),
        Some(Value::Number(n))
            if n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n <= u32::MAX as f64 =>
        {
            Ok(*n as u32)
        }
        Some(Value::Nil) | None => {
            let pos = (index + 1).to_string();
            Err(api_error(
                function,
                api_msg("api.arg.whole_missing", &[("pos", &pos), ("name", name)]),
            ))
        }
        Some(v) => {
            let pos = (index + 1).to_string();
            Err(api_error(
                function,
                api_msg(
                    "api.arg.whole",
                    &[("pos", &pos), ("name", name), ("got", &type_name(v))],
                ),
            ))
        }
    }
}

fn opt_arg_string(
    function: &str,
    args: &mlua::MultiValue,
    index: usize,
    name: &str,
) -> mlua::Result<Option<String>> {
    match args.get(index) {
        Some(Value::Nil) | None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.to_str()?.to_string())),
        Some(v) => {
            let pos = (index + 1).to_string();
            Err(api_error(
                function,
                api_msg(
                    "api.arg.string",
                    &[("pos", &pos), ("name", name), ("got", &type_name(v))],
                ),
            ))
        }
    }
}

/// Validate one `playnote` envelope time: finite, non-negative seconds, capped
/// at the longest note.
fn note_envelope_time(name: &str, value: f64) -> mlua::Result<f32> {
    if !value.is_finite() || value < 0.0 {
        return Err(api_error(
            "playnote",
            api_msg(
                "api.playnote.envelope",
                &[("name", name), ("n", &value.to_string())],
            ),
        ));
    }
    Ok(value.min(config::MAX_NOTE_DURATION as f64) as f32)
}
/// Validate a number that feeds drawing geometry. Rejecting non-finite and
/// absurd magnitudes keeps the clipping/Bresenham arithmetic in range and
/// prevents a single call from asking for an unbounded amount of work.
fn draw_number(function: &str, name: &str, value: f64) -> mlua::Result<f64> {
    if !value.is_finite() || value.abs() > config::MAX_DRAW_COORD {
        return Err(api_error(
            function,
            api_msg("api.arg.finite", &[("name", name)]),
        ));
    }
    Ok(value)
}

/// Read a required drawing argument (`arg_number` plus `draw_number`).
fn arg_draw_number(
    function: &str,
    args: &mlua::MultiValue,
    index: usize,
    name: &str,
) -> mlua::Result<f64> {
    draw_number(function, name, arg_number(function, args, index, name)?)
}

/// Read a duration in seconds for `wait` and `timers.*`. `key` selects the
/// localized message; `allow_zero` distinguishes `after`/`wait` from `every`.
fn timer_seconds(
    function: &str,
    args: &MultiValue,
    index: usize,
    name: &str,
    key: &str,
    limit: f64,
    allow_zero: bool,
) -> mlua::Result<Duration> {
    let value = arg_number(function, args, index, name)?;
    let valid = value.is_finite() && value >= 0.0 && value <= limit && (allow_zero || value > 0.0);
    if !valid {
        return Err(api_error(
            function,
            api_msg(
                key,
                &[("limit", &format!("{limit}")), ("n", &format!("{value}"))],
            ),
        ));
    }
    Ok(Duration::from_secs_f64(value))
}

/// Read a `timers.*` handle. Unknown ids are not an error at call sites; only a
/// value that could never be a handle is.
fn timer_id(function: &str, value: Option<&Value>) -> mlua::Result<u64> {
    match value {
        Some(Value::Integer(i)) if *i >= 0 => Ok(*i as u64),
        Some(Value::Number(n))
            if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 && *n <= u64::MAX as f64 =>
        {
            Ok(*n as u64)
        }
        Some(other) => Err(api_error(
            function,
            api_msg("api.timer.id", &[("got", &type_name(other))]),
        )),
        None => Err(api_error(
            function,
            api_msg("api.timer.id", &[("got", "nil")]),
        )),
    }
}

/// Read a `timers.*` callback argument.
fn timer_callback(function: &str, args: &MultiValue, index: usize) -> mlua::Result<Function> {
    match args.get(index) {
        Some(Value::Function(callback)) => Ok(callback.clone()),
        Some(other) => Err(api_error(
            function,
            api_msg("api.timer.callback", &[("got", &type_name(other))]),
        )),
        None => Err(api_error(
            function,
            api_msg("api.timer.callback", &[("got", "nil")]),
        )),
    }
}

/// Parse `timers.every` options strictly: only `immediate` and `count` exist,
/// and wrong types are reported rather than ignored.
fn timer_options(function: &str, options: Option<&Table>) -> mlua::Result<TimerOptions> {
    let Some(options) = options else {
        return Ok(TimerOptions::default());
    };
    let mut parsed = TimerOptions::default();
    for pair in options.pairs::<Value, Value>() {
        let (key, value) = pair?;
        let key = match key {
            Value::String(key) => key.to_str()?.to_string(),
            other => {
                return Err(api_error(
                    function,
                    api_msg("api.timer.unknown_option", &[("key", &type_name(&other))]),
                ))
            }
        };
        match key.as_str() {
            "immediate" => {
                parsed.immediate = match value {
                    Value::Boolean(flag) => flag,
                    other => {
                        return Err(api_error(
                            function,
                            api_msg(
                                "api.option.bool",
                                &[("key", "immediate"), ("got", &type_name(&other))],
                            ),
                        ))
                    }
                };
            }
            "count" => {
                let count = match value {
                    Value::Integer(n) if (1..=u32::MAX as i64).contains(&n) => n as u32,
                    Value::Number(n)
                        if n.is_finite()
                            && n.fract() == 0.0
                            && n >= 1.0
                            && n <= u32::MAX as f64 =>
                    {
                        n as u32
                    }
                    other => {
                        let got = match other {
                            Value::Integer(n) => n.to_string(),
                            Value::Number(n) => format!("{n}"),
                            ref other => type_name(other).to_string(),
                        };
                        return Err(api_error(
                            function,
                            api_msg("api.timer.count", &[("n", &got)]),
                        ));
                    }
                };
                parsed.count = Some(count);
            }
            other => {
                return Err(api_error(
                    function,
                    api_msg("api.timer.unknown_option", &[("key", other)]),
                ))
            }
        }
    }
    Ok(parsed)
}

/// Clip a line segment to an axis-aligned rectangle (Liang–Barsky).
/// Returns `None` when the segment lies entirely outside the rectangle.
#[allow(clippy::too_many_arguments)] // two points plus a rectangle
fn clip_segment(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
) -> Option<(f64, f64, f64, f64)> {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t0 = 0.0f64;
    let mut t1 = 1.0f64;

    for (p, q) in [
        (-dx, x0 - min_x),
        (dx, max_x - x0),
        (-dy, y0 - min_y),
        (dy, max_y - y0),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 {
                    return None;
                }
                if t > t0 {
                    t0 = t;
                }
            } else {
                if t < t0 {
                    return None;
                }
                if t < t1 {
                    t1 = t;
                }
            }
        }
    }

    Some((x0 + t0 * dx, y0 + t0 * dy, x0 + t1 * dx, y0 + t1 * dy))
}

/// Integer bounding box of an ellipse, clipped to the current canvas.
/// Iterating only this box makes a filled shape cost O(canvas), independent of
/// its radii. Returns `None` when the shape is entirely off-canvas.
fn filled_bounds(
    pages: &Rc<RefCell<PageManager>>,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
) -> Option<(i32, i32, i32, i32)> {
    let (cw, ch) = {
        let pm = pages.borrow();
        let c = pm.current_ref();
        (c.width as f64, c.height as f64)
    };
    let x0 = (cx - rx).ceil().max(-1.0).min(cw);
    let x1 = (cx + rx).floor().max(-1.0).min(cw);
    let y0 = (cy - ry).ceil().max(-1.0).min(ch);
    let y1 = (cy + ry).floor().max(-1.0).min(ch);
    if x0 > x1 || y0 > y1 {
        None
    } else {
        Some((x0 as i32, x1 as i32, y0 as i32, y1 as i32))
    }
}

/// Mark a flood-fill pixel visited and enqueue it (one bit per pixel).
fn push_visited(index: usize, visited: &mut [u64], queue: &mut VecDeque<usize>) {
    let bit = 1u64 << (index & 63);
    let slot = &mut visited[index >> 6];
    if *slot & bit == 0 {
        *slot |= bit;
        queue.push_back(index);
    }
}

/// Build a consistent API error: `function: what went wrong`.
pub(crate) fn api_error(function: &str, message: impl std::fmt::Display) -> mlua::Error {
    let locale = crate::i18n::script_locale();
    let display = if function.contains('.') {
        function.to_string()
    } else {
        locale
            .command_local
            .get(function)
            .cloned()
            .or_else(|| {
                locale
                    .canonical_command(function)
                    .map(|command| locale.localized_command(command).to_string())
            })
            .unwrap_or_else(|| function.to_string())
    };
    mlua::Error::RuntimeError(format!("{display}: {message}"))
}

fn api_msg(key: &str, args: &[(&str, &str)]) -> String {
    crate::i18n::script_locale().error(key, args)
}

fn type_name(value: &Value) -> String {
    let locale = crate::i18n::script_locale();
    locale.type_text(lua_type(value)).to_string()
}

/// Resolve a color argument or raise a clear Lua error.
fn resolve_color(
    colors: &crate::colors::ColorTable,
    name: &str,
    function: &str,
) -> mlua::Result<[u8; 3]> {
    colors.lookup(name).ok_or_else(|| {
        let trimmed = name.trim();
        if trimmed.starts_with('#') {
            api_error(function, api_msg("api.color.hex", &[("value", trimmed)]))
        } else {
            api_error(function, api_msg("api.color.unknown", &[("name", name)]))
        }
    })
}

/// Parse the flat `x1, y1, x2, y2, ...` arguments of a polygon primitive.
/// `count` excludes an optional trailing color argument.
fn polygon_points(
    function: &str,
    args: &mlua::MultiValue,
    count: usize,
) -> mlua::Result<Vec<(f64, f64)>> {
    if !count.is_multiple_of(2) {
        return Err(api_error(
            function,
            api_msg("api.polygon.pairs", &[("count", &count.to_string())]),
        ));
    }
    if count < 6 {
        return Err(api_error(
            function,
            api_msg("api.polygon.min", &[("count", &count.to_string())]),
        ));
    }
    let mut points = Vec::with_capacity(count / 2);
    for i in (0..count).step_by(2) {
        let n = i / 2 + 1;
        let x = arg_draw_number(function, args, i, &format!("x{n}"))?;
        let y = arg_draw_number(function, args, i + 1, &format!("y{n}"))?;
        points.push((x, y));
    }
    Ok(points)
}

// ── Text argument parsing ───────────────────────────────────────────────

fn value_text(function: &str, value: Option<&Value>) -> mlua::Result<String> {
    let text = match value {
        Some(Value::String(s)) => s.to_str()?.to_string(),
        Some(Value::Integer(i)) => i.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Boolean(b)) => b.to_string(),
        None | Some(Value::Nil) => {
            return Err(api_error(function, api_msg("api.text.missing", &[])))
        }
        Some(v) => {
            return Err(api_error(
                function,
                api_msg("api.text.type", &[("got", &type_name(v))]),
            ))
        }
    };
    if text.chars().count() > config::MAX_TEXT_CHARS_PER_CALL {
        return Err(api_error(
            function,
            api_msg(
                "api.text.too_long",
                &[("limit", &config::MAX_TEXT_CHARS_PER_CALL.to_string())],
            ),
        ));
    }
    Ok(text)
}

fn table_number(function: &str, tbl: &Table, key: &str) -> mlua::Result<Option<f64>> {
    match tbl.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Number(n) => Ok(Some(n)),
        Value::Integer(i) => Ok(Some(i as f64)),
        v => Err(api_error(
            function,
            api_msg(
                "api.option.number",
                &[("key", key), ("got", &type_name(&v))],
            ),
        )),
    }
}

fn table_bool(function: &str, tbl: &Table, key: &str) -> mlua::Result<Option<bool>> {
    match tbl.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::Boolean(b) => Ok(Some(b)),
        v => Err(api_error(
            function,
            api_msg("api.option.bool", &[("key", key), ("got", &type_name(&v))]),
        )),
    }
}

fn table_string(function: &str, tbl: &Table, key: &str) -> mlua::Result<Option<String>> {
    match tbl.get::<Value>(key)? {
        Value::Nil => Ok(None),
        Value::String(s) => Ok(Some(s.to_str()?.to_string())),
        v => Err(api_error(
            function,
            api_msg(
                "api.option.string",
                &[("key", key), ("got", &type_name(&v))],
            ),
        )),
    }
}

fn style_tokens(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
}

fn canonical_style_token(token: &str) -> String {
    let token = token.trim().to_lowercase();
    crate::i18n::script_locale().style_name(&token)
}

fn is_style_token(token: &str) -> bool {
    let token = canonical_style_token(token);
    crate::lang_spec::TEXT_STYLES.contains(&token.as_str())
}

fn is_style_keyword(s: &str) -> bool {
    let mut any = false;
    for token in style_tokens(s) {
        any = true;
        if !is_style_token(token) {
            return false;
        }
    }
    any
}

/// Apply one or more space/comma-separated style keywords. Returns false if
/// any token is not a style keyword.
fn apply_style_keyword(attrs: &mut TextAttributes, s: &str) -> bool {
    if !is_style_keyword(s) {
        return false;
    }
    for raw in style_tokens(s) {
        let token = canonical_style_token(raw);
        match token.as_str() {
            "bold" => attrs.weight = 700.0,
            "italic" => attrs.italic = true,
            "thin" => attrs.weight = 100.0,
            "light" => attrs.weight = 300.0,
            "regular" | "normal" => {
                attrs.weight = config::TEXT_DEFAULT_WEIGHT;
                attrs.width = config::TEXT_DEFAULT_WIDTH;
            }
            "medium" => attrs.weight = 500.0,
            "semibold" => attrs.weight = 600.0,
            "heavy" => attrs.weight = 800.0,
            // Note: `black` is a style keyword by design; use `#000000` for
            // the color when the second `drawtext` argument is ambiguous.
            "black" => attrs.weight = 900.0,
            "condensed" => attrs.width = 75.0,
            "expanded" => attrs.width = config::TEXT_MAX_WIDTH,
            "underline" => attrs.underline = true,
            _ => {}
        }
    }
    attrs.clamp();
    true
}

/// Merge an optional attributes table / style keyword string into `attrs`.
/// A `color` field is resolved into `color_override`.
fn apply_text_opts(
    function: &str,
    colors: &crate::colors::ColorTable,
    attrs: &mut TextAttributes,
    color_override: &mut Option<[u8; 3]>,
    opts: Option<&Value>,
) -> mlua::Result<()> {
    let Some(opts) = opts else {
        return Ok(());
    };
    match opts {
        Value::Nil => Ok(()),
        Value::String(s) => {
            let text = s.to_str()?.to_string();
            if apply_style_keyword(attrs, &text) {
                Ok(())
            } else {
                Err(api_error(
                    function,
                    api_msg("api.text.style_unknown", &[("value", &text)]),
                ))
            }
        }
        Value::Table(t) => {
            if let Some(v) = table_number(function, t, "size")? {
                attrs.size = v as f32;
            }
            if let Some(v) = table_number(function, t, "weight")? {
                attrs.weight = v as f32;
            }
            if let Some(v) = table_number(function, t, "width")? {
                attrs.width = v as f32;
            }
            if let Some(v) = table_bool(function, t, "italic")? {
                attrs.italic = v;
            }
            if let Some(v) = table_bool(function, t, "underline")? {
                attrs.underline = v;
            }
            if let Some(v) = table_number(function, t, "line_height")? {
                attrs.line_height = v as f32;
            }
            if let Some(v) = table_number(function, t, "letter_spacing")? {
                attrs.letter_spacing = v as f32;
            }
            if let Some(name) = table_string(function, t, "color")? {
                *color_override = Some(resolve_color(colors, &name, function)?);
            }
            attrs.clamp();
            Ok(())
        }
        _ => Err(api_error(function, api_msg("api.text.attributes", &[]))),
    }
}

fn is_style_or_table(value: &Value) -> bool {
    match value {
        Value::Table(_) => true,
        Value::String(s) => s
            .to_str()
            .map(|text| is_style_keyword(&text))
            .unwrap_or(false),
        _ => false,
    }
}

fn parse_text_color(
    function: &str,
    colors: &crate::colors::ColorTable,
    value: &Value,
) -> mlua::Result<[u8; 3]> {
    match value {
        Value::String(s) => resolve_color(colors, &s.to_str()?, function),
        _ => Err(api_error(
            function,
            api_msg("api.color.type", &[("got", &type_name(value))]),
        )),
    }
}

// ── Menu argument parsing ────────────────────────────────────────────────

/// Accept the integer handles returned by the `menu` constructors.
fn menu_handle(function: &str, value: &Value) -> mlua::Result<u64> {
    match value {
        Value::Integer(i) if *i > 0 => Ok(*i as u64),
        Value::Number(n) if n.is_finite() && n.fract() == 0.0 && *n >= 1.0 => Ok(*n as u64),
        _ => Err(api_error(
            function,
            api_msg("api.menu.handle", &[("got", &type_name(value))]),
        )),
    }
}

fn parse_accelerator_text(text: &str) -> Result<muda::accelerator::Accelerator, String> {
    text.parse::<muda::accelerator::Accelerator>()
        .map_err(|e| e.to_string())
}

fn menu_accelerator(
    function: &str,
    value: Option<&Value>,
) -> mlua::Result<Option<muda::accelerator::Accelerator>> {
    match value {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::String(s)) => {
            let text = s.to_str()?.to_string();
            parse_accelerator_text(&text)
                .map(Some)
                .map_err(|_| {
                    api_error(
                        function,
                        format!(
                            "invalid accelerator '{text}' (use a modifier and a key, like \"Ctrl+S\" or \"Shift+Alt+K\")"
                        ),
                    )
                })
        }
        Some(v) => Err(api_error(
            function,
            format!(
                "option 'accelerator' must be a string such as \"Ctrl+S\" (got {})",
                lua_type(v)
            ),
        )),
    }
}

fn menu_item_options(function: &str, table: Option<&Table>) -> mlua::Result<ItemOptions> {
    let Some(t) = table else {
        return Ok(ItemOptions::default());
    };

    let enabled = match t.get::<Value>("enabled")? {
        Value::Nil => true,
        Value::Boolean(b) => b,
        v => {
            return Err(api_error(
                function,
                format!("option 'enabled' must be a boolean (got {})", lua_type(&v)),
            ))
        }
    };
    let checked = match t.get::<Value>("checked")? {
        Value::Nil => None,
        Value::Boolean(b) => Some(b),
        v => {
            return Err(api_error(
                function,
                format!("option 'checked' must be a boolean (got {})", lua_type(&v)),
            ))
        }
    };
    let callback = match t.get::<Value>("on_click")? {
        Value::Nil => None,
        Value::Function(f) => Some(f),
        v => {
            return Err(api_error(
                function,
                format!(
                    "option 'on_click' must be a function (got {})",
                    lua_type(&v)
                ),
            ))
        }
    };
    // `shortcut` is an alias for `accelerator`.
    let accelerator_value = match t.get::<Value>("accelerator")? {
        Value::Nil => t.get::<Value>("shortcut")?,
        value => value,
    };

    Ok(ItemOptions {
        enabled,
        checked,
        accelerator: menu_accelerator(function, Some(&accelerator_value))?,
        callback,
    })
}

fn menu_entry_label(t: &Table) -> mlua::Result<Option<String>> {
    if let Some(label) = t.get::<Option<String>>("label")? {
        return Ok(Some(label));
    }
    if let Some(label) = t.get::<Option<String>>("text")? {
        return Ok(Some(label));
    }
    t.get::<Option<String>>(1i64)
}

fn add_menu_entry(
    function: &str,
    lua: &Lua,
    menu: &Rc<RefCell<MenuManager>>,
    parent: u64,
    entry: Value,
) -> mlua::Result<()> {
    match entry {
        Value::Nil => Ok(()),
        Value::String(s) => {
            let label = s.to_str()?.to_string();
            if label == "-" || label == "---" {
                menu.borrow_mut()
                    .separator(parent)
                    .map_err(|e| api_error(function, e))?;
            } else {
                menu.borrow_mut()
                    .item(lua, parent, &label, ItemOptions::default())
                    .map_err(|e| api_error(function, e))?;
            }
            Ok(())
        }
        Value::Table(t) => {
            match t.get::<Value>("separator")? {
                Value::Boolean(true) => {
                    menu.borrow_mut()
                        .separator(parent)
                        .map_err(|e| api_error(function, e))?;
                    return Ok(());
                }
                Value::Nil | Value::Boolean(false) => {}
                v => {
                    return Err(api_error(
                        function,
                        format!(
                            "option 'separator' must be a boolean (got {})",
                            lua_type(&v)
                        ),
                    ))
                }
            }
            let label = menu_entry_label(&t)?.ok_or_else(|| {
                api_error(
                    function,
                    "item tables need a string 'label' (or a [1] string)",
                )
            })?;
            let options = menu_item_options(function, Some(&t))?;
            menu.borrow_mut()
                .item(lua, parent, &label, options)
                .map_err(|e| api_error(function, e))?;
            Ok(())
        }
        v => Err(api_error(
            function,
            format!(
                "items must be labels, \"-\" separators, or tables (got {})",
                lua_type(&v)
            ),
        )),
    }
}

fn add_menu_entries(
    function: &str,
    lua: &Lua,
    menu: &Rc<RefCell<MenuManager>>,
    parent: u64,
    items: &Table,
) -> mlua::Result<()> {
    for index in 1..=items.raw_len() {
        let entry: Value = items.get(index as i64)?;
        add_menu_entry(function, lua, menu, parent, entry)?;
    }
    Ok(())
}

/// Resolve a script-supplied filename against the running script's directory.
/// Absolute paths and the untitled/stdin case (no script) pass through as-is.
fn resolve_path(dir: &Rc<RefCell<Option<PathBuf>>>, raw: &str) -> String {
    let p = Path::new(raw);
    if p.is_absolute() {
        return raw.to_string();
    }
    if let Some(base) = dir.borrow().as_deref() {
        return base.join(p).to_string_lossy().into_owned();
    }
    raw.to_string()
}

#[derive(Clone)]
struct ImageDrawOptions {
    w: Option<f64>,
    h: Option<f64>,
    sx: Option<f64>,
    sy: Option<f64>,
    sw: Option<f64>,
    sh: Option<f64>,
    rotation: f64,
    ox: f64,
    oy: f64,
    flip_x: bool,
    flip_y: bool,
    alpha: f64,
    tint: Option<[u8; 3]>,
    stamp: Option<f64>,
}

impl Default for ImageDrawOptions {
    fn default() -> Self {
        Self {
            w: None,
            h: None,
            sx: None,
            sy: None,
            sw: None,
            sh: None,
            rotation: 0.0,
            ox: 0.5,
            oy: 0.5,
            flip_x: false,
            flip_y: false,
            alpha: 1.0,
            tint: None,
            stamp: None,
        }
    }
}

fn positive_image_dimension(function: &str, name: &str, value: f64) -> mlua::Result<f64> {
    if value.is_finite() && value > 0.0 && value <= config::MAX_DRAW_COORD {
        Ok(value)
    } else {
        Err(api_error(
            function,
            format!("{name} must be a positive finite number"),
        ))
    }
}

fn image_opts(
    function: &str,
    colors: &crate::colors::ColorTable,
    value: Option<&Value>,
) -> mlua::Result<ImageDrawOptions> {
    let mut opts = ImageDrawOptions::default();
    let Some(value) = value else {
        return Ok(opts);
    };
    let Value::Table(table) = value else {
        return Err(api_error(function, "options must be a table"));
    };
    opts.w = table_number(function, table, "w")?
        .map(|v| positive_image_dimension(function, "w", v))
        .transpose()?;
    opts.h = table_number(function, table, "h")?
        .map(|v| positive_image_dimension(function, "h", v))
        .transpose()?;
    for (name, target) in [
        ("sx", &mut opts.sx),
        ("sy", &mut opts.sy),
        ("sw", &mut opts.sw),
        ("sh", &mut opts.sh),
    ] {
        if let Some(value) = table_number(function, table, name)? {
            if !value.is_finite() || value < 0.0 || value > config::MAX_DRAW_COORD {
                return Err(api_error(
                    function,
                    format!("{name} must be a non-negative finite number"),
                ));
            }
            *target = Some(value);
        }
    }
    if let Some(value) = table_number(function, table, "rotation")? {
        if !value.is_finite() {
            return Err(api_error(function, "rotation must be finite"));
        }
        opts.rotation = value;
    }
    for (name, target) in [("ox", &mut opts.ox), ("oy", &mut opts.oy)] {
        if let Some(value) = table_number(function, table, name)? {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(api_error(
                    function,
                    format!("{name} must be between 0 and 1"),
                ));
            }
            *target = value;
        }
    }
    if let Some(value) = table_bool(function, table, "flip_x")? {
        opts.flip_x = value;
    }
    if let Some(value) = table_bool(function, table, "flip_y")? {
        opts.flip_y = value;
    }
    if let Some(value) = table_number(function, table, "alpha")? {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(api_error(function, "alpha must be between 0 and 1"));
        }
        opts.alpha = value;
    }
    if let Some(value) = table_number(function, table, "stamp")? {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(api_error(function, "stamp must be between 0 and 1"));
        }
        opts.stamp = Some(value);
    }
    if let Some(name) = table_string(function, table, "tint")? {
        opts.tint = Some(resolve_color(colors, &name, function)?);
    }
    Ok(opts)
}

fn image_target_size(natural: (f32, f32), opts: &ImageDrawOptions) -> (f32, f32) {
    let (nw, nh) = (natural.0.max(1.0), natural.1.max(1.0));
    let w = match (opts.w, opts.h) {
        (Some(w), _) => w as f32,
        (None, Some(h)) => (h as f32 * nw / nh).max(1.0),
        (None, None) => nw,
    };
    let h = match (opts.w, opts.h) {
        (_, Some(h)) => h as f32,
        (Some(w), None) => (w as f32 * nh / nw).max(1.0),
        (None, None) => nh,
    };
    (w, h)
}

fn image_error_target(opts: &ImageDrawOptions) -> (f32, f32) {
    let fallback = config::IMAGE_PLACEHOLDER_SIZE as f32;
    match (opts.w, opts.h) {
        (Some(w), Some(h)) => (w as f32, h as f32),
        (Some(w), None) => (w as f32, fallback),
        (None, Some(h)) => (fallback, h as f32),
        (None, None) => (fallback, fallback),
    }
}

fn draw_image_error_box(pages: &Rc<RefCell<PageManager>>, x: f32, y: f32, w: f32, h: f32) {
    let mut pages = pages.borrow_mut();
    let canvas = pages.current_mut();
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let wi = w.round().max(1.0) as i32;
    let hi = h.round().max(1.0) as i32;
    canvas.fill_rect(x0, y0, wi, hi, [0, 0, 0]);
    let steps = wi.max(hi).max(1);
    for step in 0..=steps {
        let px = x0 + step * wi / steps;
        let py = y0 + step * hi / steps;
        canvas.fill_rect(px - 1, py - 1, 3, 3, [220, 24, 24]);
        let px = x0 + wi - step * wi / steps;
        canvas.fill_rect(px - 1, py - 1, 3, 3, [220, 24, 24]);
    }
}

fn image_status_for(
    cache: &std::cell::RefCell<crate::image_cache::ImageCache>,
    handle: u64,
) -> Option<crate::image_cache::ImageStatus> {
    cache.borrow().status(handle)
}

#[allow(clippy::too_many_arguments)]
fn draw_image_handle(
    function: &str,
    pages: &Rc<RefCell<PageManager>>,
    cache: &Rc<RefCell<crate::image_cache::ImageCache>>,
    handle: u64,
    x: f64,
    y: f64,
    opts: ImageDrawOptions,
) -> mlua::Result<()> {
    let status = image_status_for(cache, handle)
        .ok_or_else(|| api_error(function, format!("unknown image handle {handle}")))?;
    match status {
        crate::image_cache::ImageStatus::Loading => {
            cache.borrow_mut().mark_wanted(handle);
            Ok(())
        }
        crate::image_cache::ImageStatus::Error => {
            let (w, h) = image_error_target(&opts);
            draw_image_error_box(pages, x as f32, y as f32, w, h);
            Ok(())
        }
        crate::image_cache::ImageStatus::Ready => {
            let image = cache
                .borrow()
                .image(handle)
                .ok_or_else(|| api_error(function, format!("unknown image handle {handle}")))?;
            let (w, h) = image_target_size((image.width as f32, image.height as f32), &opts);
            let sx = opts.sx.unwrap_or(0.0) as f32;
            let sy = opts.sy.unwrap_or(0.0) as f32;
            let sw = opts.sw.unwrap_or(image.width as f64) as f32;
            let sh = opts.sh.unwrap_or(image.height as f64) as f32;
            if sw <= 0.0 || sh <= 0.0 {
                return Err(api_error(function, "the source rectangle is empty"));
            }
            let opacity = (opts.alpha as f32
                * opts.stamp.unwrap_or(config::IMAGE_STAMP_OPACITY as f64) as f32)
                .clamp(0.0, 1.0);
            let blit = crate::canvas::ImageBlit {
                source: &image.rgba,
                source_width: image.width,
                source_height: image.height,
                feather: Some(&image.feather),
                source_rect: (sx, sy, sw, sh),
                destination: (x as f32, y as f32, w, h),
                rotation: opts.rotation as f32,
                pivot: (opts.ox as f32, opts.oy as f32),
                flip_x: opts.flip_x,
                flip_y: opts.flip_y,
                opacity,
                tint: opts.tint,
            };
            pages.borrow_mut().current_mut().blit_image(&blit);
            Ok(())
        }
    }
}

fn require_image_api(
    function: &str,
    context: &crate::image_cache::ImageApiContext,
) -> mlua::Result<()> {
    if context.allowed.get() {
        Ok(())
    } else {
        Err(api_error(
            function,
            "the image API requires a .crapp project with API version 2",
        ))
    }
}

fn load_image(
    context: &crate::image_cache::ImageApiContext,
    script_dir: &Rc<RefCell<Option<PathBuf>>>,
    raw: &str,
) -> u64 {
    let script_dir = script_dir.borrow().clone();
    let root = context.project_root.borrow().clone();
    context
        .cache
        .borrow_mut()
        .load(raw, script_dir.as_deref(), root.as_deref())
    // Errors are recorded as Error entries and reported by the main loop.
}

#[allow(clippy::too_many_arguments)] // one shared API setup for every subsystem
pub fn install_lua_api(
    lua: &Lua,
    pages: Rc<RefCell<PageManager>>,
    pacing: Rc<PacingState>,
    clock: Rc<RunClock>,
    timers: Rc<RefCell<TimerStore>>,
    input: Rc<crate::input::InputState>,
    cursor: Rc<crate::cursor::CursorState>,
    pending_reset: Rc<RefCell<Option<(u32, u32)>>>,
    audio: Rc<AudioEngine>,
    menu: Rc<RefCell<MenuManager>>,
    settings: Rc<RefCell<crate::settings::SettingsStore>>,
    script_dir: Rc<RefCell<Option<PathBuf>>>,
    images: crate::image_cache::ImageApiContext,
    ui_language: Rc<RefCell<String>>,
    output: Output,
) -> mlua::Result<()> {
    install_body(
        lua,
        pages,
        pacing,
        clock,
        timers,
        input,
        cursor,
        pending_reset,
        audio,
        menu,
        settings,
        script_dir,
        images,
        ui_language,
        output,
    )
}

#[allow(clippy::too_many_arguments)] // see install_lua_api
fn install_body(
    lua: &Lua,
    pages: Rc<RefCell<PageManager>>,
    pacing: Rc<PacingState>,
    clock: Rc<RunClock>,
    timers: Rc<RefCell<TimerStore>>,
    input: Rc<crate::input::InputState>,
    cursor: Rc<crate::cursor::CursorState>,
    _pending_reset: Rc<RefCell<Option<(u32, u32)>>>,
    audio: Rc<AudioEngine>,
    menu: Rc<RefCell<MenuManager>>,
    settings: Rc<RefCell<crate::settings::SettingsStore>>,
    script_dir: Rc<RefCell<Option<PathBuf>>>,
    images: crate::image_cache::ImageApiContext,
    ui_language: Rc<RefCell<String>>,
    output: Output,
) -> mlua::Result<()> {
    let globals = lua.globals();
    // The main thread is where menu and timer callbacks run. Only a script
    // coroutine may yield (flip/wait), so callbacks compare against this.
    let main_thread = lua.current_thread().to_pointer() as usize;

    // Make `.lua` `dofile`/`loadfile` resolve relative to the running script.
    {
        let dir = script_dir.clone();
        let orig_dofile: Function = globals.get("dofile")?;
        let dofile = lua.create_function(move |_lua, name: Option<String>| {
            let resolved = name.map(|n| resolve_path(&dir, &n));
            orig_dofile.call::<MultiValue>(resolved)
        })?;
        globals.set("dofile", dofile)?;

        let dir = script_dir.clone();
        let orig_loadfile: Function = globals.get("loadfile")?;
        let loadfile = lua.create_function(
            move |_lua, (name, mode, env): (Option<String>, Option<String>, Option<Value>)| {
                let resolved = name.map(|n| resolve_path(&dir, &n));
                orig_loadfile.call::<MultiValue>((resolved, mode, env))
            },
        )?;
        globals.set("loadfile", loadfile)?;
    }
    let pen = Rc::new(RefCell::new(Pen::new()));
    let colors = Rc::new(crate::colors::ColorTable::load().map_err(mlua::Error::RuntimeError)?);
    let text_engine = Rc::new(RefCell::new(TextEngine::with_color_emoji()));

    // ── Pen ──
    let p = pen.clone();
    let cols = colors.clone();
    globals.set(
        "pen",
        lua.create_function(move |_, (color, radius): (String, Option<i32>)| {
            let c = resolve_color(&cols, &color, "pen")?;
            let mut ps = p.borrow_mut();
            ps.color = c;
            if let Some(r) = radius {
                ps.set_radius(r);
            }
            Ok(())
        })?,
    )?;

    let p = pen.clone();
    globals.set(
        "thickness",
        lua.create_function(move |_, r: i32| {
            p.borrow_mut().set_radius(r);
            Ok(())
        })?,
    )?;

    // ── Drawing ──
    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "line",
        lua.create_function(
            move |lua, (x0, y0, x1, y1, color): (f64, f64, f64, f64, Option<String>)| {
                let x0 = draw_number("line", "x1", x0)?;
                let y0 = draw_number("line", "y1", y0)?;
                let x1 = draw_number("line", "x2", x1)?;
                let y1 = draw_number("line", "y2", y1)?;
                let color = match color {
                    Some(name) => Some(resolve_color(&cols, &name, "line")?),
                    None => None,
                };
                draw_line_paced(lua, &pg, &pa, &pc, x0, y0, x1, y1, color)
            },
        )?,
    )?;

    // ── Dots ──
    // `dot` (with `plot` kept as its legacy alias) lays down one visible dot
    // at the brush's standard opacity. `blot` is the single faint stamp that
    // line/circle/arc accumulate internally.
    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    let dot_fn = lua.create_function(move |_, (x, y, color): (f64, f64, Option<String>)| {
        let x = draw_number("dot", "x", x)?;
        let y = draw_number("dot", "y", y)?;
        let (brush, cur) = {
            let p = pc.borrow();
            (p.brush.clone(), p.color)
        };
        let c = match color {
            Some(name) => resolve_color(&cols, &name, "dot")?,
            None => cur,
        };
        pg.borrow_mut()
            .current_mut()
            .stamp_solid(x as i32, y as i32, &brush, c);
        pa.tick();
        Ok(())
    })?;
    globals.set("dot", dot_fn.clone())?;
    globals.set("plot", dot_fn)?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "blot",
        lua.create_function(move |_, (x, y, color): (f64, f64, Option<String>)| {
            let x = draw_number("blot", "x", x)?;
            let y = draw_number("blot", "y", y)?;
            let (brush, cur) = {
                let p = pc.borrow();
                (p.brush.clone(), p.color)
            };
            let color = match color {
                Some(name) => resolve_color(&cols, &name, "blot")?,
                None => cur,
            };
            {
                let mut pm = pg.borrow_mut();
                pm.current_mut().stamp(x as i32, y as i32, &brush, color);
            }
            pa.tick();
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "circle",
        lua.create_function(
            move |lua, (cx, cy, r, color): (f64, f64, f64, Option<String>)| {
                let cx = draw_number("circle", "cx", cx)?;
                let cy = draw_number("circle", "cy", cy)?;
                let r = draw_number("circle", "r", r)?;
                let color = match color {
                    Some(name) => Some(resolve_color(&cols, &name, "circle")?),
                    None => None,
                };
                let segs = (r.abs() * config::CIRCLE_SEGMENTS_PER_RADIUS)
                    .clamp(config::MIN_CIRCLE_SEGMENTS, config::MAX_CIRCLE_SEGMENTS)
                    as u32;
                for i in 0..segs {
                    let a0 = (i as f64) * std::f64::consts::TAU / segs as f64;
                    let a1 = ((i + 1) as f64) * std::f64::consts::TAU / segs as f64;
                    let x0 = cx + r * a0.cos();
                    let y0 = cy + r * a0.sin();
                    let x1 = cx + r * a1.cos();
                    let y1 = cy + r * a1.sin();
                    draw_line_paced(lua, &pg, &pa, &pc, x0, y0, x1, y1, color)?;
                }
                Ok(())
            },
        )?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "arc",
        lua.create_function(
            move |lua, (cx, cy, r, a0, a1, color): (f64, f64, f64, f64, f64, Option<String>)| {
                let cx = draw_number("arc", "cx", cx)?;
                let cy = draw_number("arc", "cy", cy)?;
                let r = draw_number("arc", "r", r)?;
                let a0 = draw_number("arc", "start", a0)?;
                let a1 = draw_number("arc", "end", a1)?;
                let color = match color {
                    Some(name) => Some(resolve_color(&cols, &name, "arc")?),
                    None => None,
                };
                let a0 = a0.to_radians();
                let a1 = a1.to_radians();
                let span = (a1 - a0).abs();
                let segs = (span * r.abs() / config::ARC_SEGMENTS_PER_RADIUS)
                    .clamp(config::MIN_ARC_SEGMENTS, config::MAX_ARC_SEGMENTS)
                    as u32;
                let mut prev = (cx + r * a0.cos(), cy + r * a0.sin());
                for i in 1..=segs {
                    let t = a0 + (a1 - a0) * (i as f64) / (segs as f64);
                    let p = (cx + r * t.cos(), cy + r * t.sin());
                    draw_line_paced(lua, &pg, &pa, &pc, prev.0, prev.1, p.0, p.1, color)?;
                    prev = p;
                }
                Ok(())
            },
        )?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    let rect_fn = lua.create_function(
        move |lua, (x, y, w, h, color): (f64, f64, f64, f64, Option<String>)| {
            let x = draw_number("rectangle", "x", x)?;
            let y = draw_number("rectangle", "y", y)?;
            let w = draw_number("rectangle", "w", w)?;
            let h = draw_number("rectangle", "h", h)?;
            let color = match color {
                Some(name) => Some(resolve_color(&cols, &name, "rectangle")?),
                None => None,
            };
            draw_line_paced(lua, &pg, &pa, &pc, x, y, x + w, y, color)?;
            draw_line_paced(lua, &pg, &pa, &pc, x + w, y, x + w, y + h, color)?;
            draw_line_paced(lua, &pg, &pa, &pc, x + w, y + h, x, y + h, color)?;
            draw_line_paced(lua, &pg, &pa, &pc, x, y + h, x, y, color)?;
            Ok(())
        },
    )?;
    globals.set("rectangle", rect_fn.clone())?;
    globals.set("rect", rect_fn)?;

    // ── Polygon ──
    // Closed outline through the given vertices: every consecutive pair is
    // joined and the last point connects back to the first.
    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "polygon",
        lua.create_function(move |lua, args: mlua::MultiValue| {
            let color_index = if matches!(
                args.get(args.len().saturating_sub(1)),
                Some(Value::String(_))
            ) {
                Some(args.len() - 1)
            } else {
                None
            };
            let count = color_index.unwrap_or(args.len());
            let points = polygon_points("polygon", &args, count)?;
            let color = match color_index {
                Some(index) => {
                    let name =
                        opt_arg_string("polygon", &args, index, "color")?.expect("string argument");
                    Some(resolve_color(&cols, &name, "polygon")?)
                }
                None => None,
            };
            for pair in points.windows(2) {
                draw_line_paced(
                    lua, &pg, &pa, &pc, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color,
                )?;
            }
            let (first_x, first_y) = points[0];
            let &(last_x, last_y) = points.last().expect("at least three points");
            draw_line_paced(lua, &pg, &pa, &pc, last_x, last_y, first_x, first_y, color)
        })?,
    )?;

    // ── Filled polygon ──
    // Even-odd scanline fill through the vertices, clipped to the canvas.
    // Spans are filled solid (like fullrectangle) rather than stamped with the
    // brush: large polygons are common scenery, and the crayon brush would
    // both wash out at narrow widths and cost area×brush-work per frame.
    // Like fullcircle/fullarc it accepts an optional trailing color.
    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "fullpolygon",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let color_index = if matches!(
                args.get(args.len().saturating_sub(1)),
                Some(Value::String(_))
            ) {
                Some(args.len() - 1)
            } else {
                None
            };
            let count = color_index.unwrap_or(args.len());
            let points = polygon_points("fullpolygon", &args, count)?;
            let color = match color_index {
                Some(index) => {
                    let name = opt_arg_string("fullpolygon", &args, index, "color")?
                        .expect("string argument");
                    resolve_color(&cols, &name, "fullpolygon")?
                }
                None => pc.borrow().color,
            };
            let (cw, ch) = {
                let pm = pg.borrow();
                let c = pm.current_ref();
                (c.width as i32, c.height as i32)
            };
            if cw == 0 || ch == 0 {
                return Ok(());
            }
            let mut min_y = f64::INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for &(_, y) in &points {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
            let y_start = (min_y.ceil() as i32).max(0);
            let y_end = ((max_y.ceil() as i32).saturating_sub(1)).min(ch - 1);
            let mut crossings: Vec<f64> = Vec::with_capacity(points.len());
            let mut pm = pg.borrow_mut();
            for y in y_start..=y_end {
                let scan = y as f64;
                crossings.clear();
                for i in 0..points.len() {
                    let (x0, y0) = points[i];
                    let (x1, y1) = points[(i + 1) % points.len()];
                    // Half-open rule: an edge covers [top, bottom). This counts
                    // shared vertices once and keeps horizontal edges out.
                    if (y0 > scan) != (y1 > scan) {
                        crossings.push(x0 + (scan - y0) * (x1 - x0) / (y1 - y0));
                    }
                }
                crossings.sort_by(f64::total_cmp);
                for pair in crossings.chunks_exact(2) {
                    let x_start = (pair[0].ceil() as i32).max(0);
                    let x_end = ((pair[1].ceil() as i32).saturating_sub(1)).min(cw - 1);
                    if x_start <= x_end {
                        pm.current_mut()
                            .fill_rect(x_start, y, x_end - x_start + 1, 1, color);
                    }
                }
                pa.tick();
            }
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    let fullrect_fn = lua.create_function(
        move |_lua, (x, y, w, h, color): (f64, f64, f64, f64, Option<String>)| {
            let x = draw_number("fullrectangle", "x", x)?;
            let y = draw_number("fullrectangle", "y", y)?;
            let w = draw_number("fullrectangle", "w", w)?;
            let h = draw_number("fullrectangle", "h", h)?;
            let color = match color {
                Some(name) => resolve_color(&cols, &name, "fullrectangle")?,
                None => pc.borrow().color,
            };
            let mut pm = pg.borrow_mut();
            let c = pm.current_mut();
            c.fill_rect(x as i32, y as i32, w as i32, h as i32, color);
            pa.tick();
            Ok(())
        },
    )?;
    globals.set("fullrectangle", fullrect_fn.clone())?;
    globals.set("fullrect", fullrect_fn)?;

    // ── Filled circle / arc ──
    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "fullcircle",
        lua.create_function(move |_lua, args: mlua::MultiValue| {
            let cx = arg_draw_number("fullcircle", &args, 0, "cx")?;
            let cy = arg_draw_number("fullcircle", &args, 1, "cy")?;
            let r = arg_draw_number("fullcircle", &args, 2, "r")?;
            let color = match opt_arg_string("fullcircle", &args, 3, "color")? {
                Some(name) => resolve_color(&cols, &name, "fullcircle")?,
                None => pc.borrow().color,
            };
            let brush = pc.borrow().brush.clone();
            let rr = r.abs();
            let Some((x0, x1, y0, y1)) = filled_bounds(&pg, cx, cy, rr, rr) else {
                return Ok(());
            };
            let mut pm = pg.borrow_mut();
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    let dx = xx as f64 - cx;
                    let dy = yy as f64 - cy;
                    if dx * dx + dy * dy <= rr * rr {
                        let c = pm.current_mut();
                        c.stamp_fill(xx, yy, &brush, color);
                    }
                }
                pa.tick();
            }
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "fullarc",
        lua.create_function(move |_lua, args: mlua::MultiValue| {
            let cx = arg_draw_number("fullarc", &args, 0, "cx")?;
            let cy = arg_draw_number("fullarc", &args, 1, "cy")?;
            let r = arg_draw_number("fullarc", &args, 2, "r")?;
            let start_deg = arg_draw_number("fullarc", &args, 3, "start")?;
            let end_deg = arg_draw_number("fullarc", &args, 4, "end")?;
            let color = match opt_arg_string("fullarc", &args, 5, "color")? {
                Some(name) => resolve_color(&cols, &name, "fullarc")?,
                None => pc.borrow().color,
            };
            let brush = pc.borrow().brush.clone();
            let rr = r.abs();
            let s = start_deg.to_radians();
            let e = end_deg.to_radians();
            let in_range = |a: f64| -> bool {
                if s <= e {
                    a >= s && a <= e
                } else {
                    a >= s || a <= e
                }
            };
            let Some((x0, x1, y0, y1)) = filled_bounds(&pg, cx, cy, rr, rr) else {
                return Ok(());
            };
            let mut pm = pg.borrow_mut();
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    let dx = xx as f64 - cx;
                    let dy = yy as f64 - cy;
                    if dx * dx + dy * dy <= rr * rr {
                        let mut a = dy.atan2(dx);
                        if a < 0.0 {
                            a += std::f64::consts::TAU;
                        }
                        if in_range(a) {
                            let c = pm.current_mut();
                            c.stamp_fill(xx, yy, &brush, color);
                        }
                    }
                }
                pa.tick();
            }
            Ok(())
        })?,
    )?;

    // ── Ellipse ──
    // The public names are version-gated by `lang_spec`, so the functions live
    // under hidden globals (see `language` above).
    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "_ellipse",
        lua.create_function(move |lua, args: mlua::MultiValue| {
            let cx = arg_draw_number("ellipse", &args, 0, "cx")?;
            let cy = arg_draw_number("ellipse", &args, 1, "cy")?;
            let rx = arg_draw_number("ellipse", &args, 2, "rx")?;
            let ry = arg_draw_number("ellipse", &args, 3, "ry")?;
            let mut angle = 0.0_f64;
            let mut color: Option<String> = None;
            let remaining = args.len().saturating_sub(4);
            if remaining >= 1 {
                match args.get(4) {
                    Some(Value::Number(n)) => angle = *n,
                    Some(Value::String(st)) => color = Some(st.to_str()?.to_string()),
                    _ => {}
                }
            }
            if remaining >= 2 {
                if let Some(Value::String(st)) = args.get(5) {
                    color = Some(st.to_str()?.to_string());
                }
            }
            let color = match color {
                Some(name) => Some(resolve_color(&cols, &name, "ellipse")?),
                None => None,
            };
            let rx = rx.abs();
            let ry = ry.abs();
            let theta = angle.to_radians();
            let (sin_t, cos_t) = theta.sin_cos();
            let segs = (rx.max(ry) * config::CIRCLE_SEGMENTS_PER_RADIUS)
                .clamp(config::MIN_CIRCLE_SEGMENTS, config::MAX_CIRCLE_SEGMENTS)
                as u32;
            for i in 0..segs {
                let a0 = (i as f64) * std::f64::consts::TAU / segs as f64;
                let a1 = ((i + 1) as f64) * std::f64::consts::TAU / segs as f64;
                let (c0, s0) = (a0.cos(), a0.sin());
                let (c1, s1) = (a1.cos(), a1.sin());
                let x0 = cx + rx * c0 * cos_t - ry * s0 * sin_t;
                let y0 = cy + rx * c0 * sin_t + ry * s0 * cos_t;
                let x1 = cx + rx * c1 * cos_t - ry * s1 * sin_t;
                let y1 = cy + rx * c1 * sin_t + ry * s1 * cos_t;
                draw_line_paced(lua, &pg, &pa, &pc, x0, y0, x1, y1, color)?;
            }
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "_fullellipse",
        lua.create_function(move |_lua, args: mlua::MultiValue| {
            let cx = arg_draw_number("fullellipse", &args, 0, "cx")?;
            let cy = arg_draw_number("fullellipse", &args, 1, "cy")?;
            let rx = arg_draw_number("fullellipse", &args, 2, "rx")?;
            let ry = arg_draw_number("fullellipse", &args, 3, "ry")?;
            let mut angle = 0.0_f64;
            let mut color_opt: Option<String> = None;
            let remaining = args.len().saturating_sub(4);
            if remaining >= 1 {
                match args.get(4) {
                    Some(Value::Number(n)) => angle = *n,
                    Some(Value::String(st)) => color_opt = Some(st.to_str()?.to_string()),
                    _ => {}
                }
            }
            if remaining >= 2 {
                if let Some(Value::String(st)) = args.get(5) {
                    color_opt = Some(st.to_str()?.to_string());
                }
            }
            let color = match color_opt {
                Some(name) => resolve_color(&cols, &name, "fullellipse")?,
                None => pc.borrow().color,
            };
            let brush = pc.borrow().brush.clone();
            let rx = rx.abs();
            let ry = ry.abs();
            let theta = angle.to_radians();
            let (sin_t, cos_t) = theta.sin_cos();
            let extent = rx + ry;
            let Some((x0, x1, y0, y1)) = filled_bounds(&pg, cx, cy, extent, extent) else {
                return Ok(());
            };
            let rx2 = rx * rx;
            let ry2 = ry * ry;
            let rhs = rx2 * ry2;
            let mut pm = pg.borrow_mut();
            for yy in y0..=y1 {
                let dy = yy as f64 - cy;
                for xx in x0..=x1 {
                    let dx = xx as f64 - cx;
                    let u = dx * cos_t + dy * sin_t;
                    let v = -dx * sin_t + dy * cos_t;
                    if u * u * ry2 + v * v * rx2 <= rhs {
                        let c = pm.current_mut();
                        c.stamp_fill(xx, yy, &brush, color);
                    }
                }
                pa.tick();
            }
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let pa = pacing.clone();
    let cols = colors.clone();
    globals.set(
        "floodfill",
        lua.create_function(move |lua, (x, y, color): (f64, f64, Option<String>)| {
            let x = draw_number("floodfill", "x", x)?;
            let y = draw_number("floodfill", "y", y)?;
            let color = match color {
                Some(name) => Some(resolve_color(&cols, &name, "floodfill")?),
                None => None,
            };
            floodfill_paced(lua, &pg, &pa, &pc, x as i32, y as i32, color)
        })?,
    )?;

    // ── Flipbook (double buffering) ──
    let pg = pages.clone();
    let pa = pacing.clone();
    globals.set(
        "flipon",
        lua.create_function(move |_, fps: Option<u32>| {
            if let Some(n) = fps {
                pa.set_fps(n);
            }
            pg.borrow_mut().flipon();
            pa.fast.set(true);
            pa.next_frame.set(None);
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pa = pacing.clone();
    globals.set(
        "_flip",
        lua.create_function(move |lua, ()| {
            let mut pm = pg.borrow_mut();
            if pm.flip_mode {
                pm.flip();
                pa.schedule_next();
                // Menu and timer callbacks run on the main state and cannot
                // yield; there the wrapper just flips a frame and returns.
                Ok(lua.current_thread().to_pointer() as usize != main_thread)
            } else {
                Ok(false)
            }
        })?,
    )?;

    let pg = pages.clone();
    let pa = pacing.clone();
    globals.set(
        "flipoff",
        lua.create_function(move |_, ()| {
            pg.borrow_mut().flipoff();
            pa.fast.set(false);
            pa.next_frame.set(None);
            Ok(())
        })?,
    )?;

    // ── Frame rate ──
    let pa = pacing.clone();
    globals.set(
        "fps",
        lua.create_function(move |_, n: u32| {
            pa.set_fps(n);
            Ok(())
        })?,
    )?;

    // ── Clear current page ──
    let pg = pages.clone();
    let cols = colors.clone();
    globals.set(
        "clear",
        lua.create_function(move |_, color: Option<String>| {
            let rgb = match color {
                Some(name) => Some(resolve_color(&cols, &name, "clear")?),
                None => None,
            };
            pg.borrow_mut().clear_current();
            if let Some(rgb) = rgb {
                let (w, h) = {
                    let pm = pg.borrow();
                    let c = pm.current_ref();
                    (c.width, c.height)
                };
                pg.borrow_mut()
                    .current_mut()
                    .fill_rect(0, 0, w as i32, h as i32, rgb);
            }
            Ok(())
        })?,
    )?;

    // ── Save current page ──
    let pg = pages.clone();
    let dir = script_dir.clone();
    let out = output.clone();
    globals.set(
        "savepng",
        lua.create_function(move |_, path: String| {
            let path = resolve_path(&dir, &path);
            let pm = pg.borrow();
            let c = pm.current_ref();
            let file = File::create(&path).map_err(|e| {
                api_error(
                    "savepng",
                    api_msg(
                        "api.savepng.write",
                        &[("path", &path), ("detail", &e.to_string())],
                    ),
                )
            })?;
            let w = BufWriter::new(file);
            let mut enc = png::Encoder::new(w, c.width, c.height);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().map_err(|e| {
                api_error(
                    "savepng",
                    api_msg(
                        "api.savepng.write",
                        &[("path", &path), ("detail", &e.to_string())],
                    ),
                )
            })?;
            writer.write_image_data(&c.pixels).map_err(|e| {
                api_error(
                    "savepng",
                    api_msg(
                        "api.savepng.write",
                        &[("path", &path), ("detail", &e.to_string())],
                    ),
                )
            })?;
            out.line(api_msg("api.savepng.saved", &[("path", &path)]));
            Ok(())
        })?,
    )?;

    // ── Images (API version 2, hosted projects only) ──
    {
        let image_pages = pages.clone();
        let image_dir = script_dir.clone();
        let image_context = images.clone();
        let image_cols = colors.clone();
        let drawimage_context = image_context.clone();
        let drawimage_dir = image_dir.clone();
        let drawimage_pages = image_pages.clone();
        globals.set(
            "_drawimage",
            lua.create_function(move |_, args: MultiValue| {
                require_image_api("drawimage", &drawimage_context)?;
                let path = match args.front() {
                    Some(Value::String(text)) => text.to_str()?.to_string(),
                    Some(value) => {
                        return Err(api_error(
                            "drawimage",
                            api_msg("api.path.string", &[("got", &type_name(value))]),
                        ))
                    }
                    None => {
                        return Err(api_error(
                            "drawimage",
                            api_msg("api.path.string", &[("got", "nil")]),
                        ))
                    }
                };
                let x = arg_draw_number("drawimage", &args, 1, "x")?;
                let y = arg_draw_number("drawimage", &args, 2, "y")?;
                let w = opt_arg_number("drawimage", &args, 3, "width")?
                    .map(|v| positive_image_dimension("drawimage", "width", v))
                    .transpose()?;
                let h = opt_arg_number("drawimage", &args, 4, "height")?
                    .map(|v| positive_image_dimension("drawimage", "height", v))
                    .transpose()?;
                let handle = load_image(&drawimage_context, &drawimage_dir, &path);
                let opts = ImageDrawOptions {
                    w,
                    h,
                    ..ImageDrawOptions::default()
                };
                draw_image_handle(
                    "drawimage",
                    &drawimage_pages,
                    &drawimage_context.cache,
                    handle,
                    x,
                    y,
                    opts,
                )
            })?,
        )?;

        let table = lua.create_table()?;
        let load_context = image_context.clone();
        let load_dir = image_dir.clone();
        table.set(
            "load",
            lua.create_function(move |_, path: String| {
                require_image_api("image.load", &load_context)?;
                Ok(load_image(&load_context, &load_dir, &path))
            })?,
        )?;
        let status_context = image_context.clone();
        let status_dir = image_dir.clone();
        table.set(
            "status",
            lua.create_function(move |lua, args: MultiValue| {
                require_image_api("image.status", &status_context)?;
                let handle = match args.front() {
                    Some(Value::Integer(id)) if *id > 0 => *id as u64,
                    Some(Value::String(text)) => {
                        let path = text.to_str()?.to_string();
                        load_image(&status_context, &status_dir, &path)
                    }
                    Some(value) => {
                        return Err(api_error(
                            "image.status",
                            format!(
                                "expected an image handle or path (got {})",
                                type_name(value)
                            ),
                        ))
                    }
                    None => {
                        return Err(api_error(
                            "image.status",
                            "expected an image handle or path",
                        ))
                    }
                };
                let status = status_context
                    .cache
                    .borrow()
                    .status(handle)
                    .ok_or_else(|| {
                        api_error("image.status", format!("unknown image handle {handle}"))
                    })?;
                Ok(lua.create_string(status.as_str()))
            })?,
        )?;
        let size_context = image_context.clone();
        table.set(
            "size",
            lua.create_function(move |_, handle: u64| {
                require_image_api("image.size", &size_context)?;
                let size = size_context.cache.borrow().size(handle);
                Ok(match size {
                    Some((w, h)) => (Some(w), Some(h)),
                    None => (None, None),
                })
            })?,
        )?;
        let draw_context = image_context.clone();
        let draw_pages = image_pages.clone();
        let draw_cols = image_cols.clone();
        table.set(
            "draw",
            lua.create_function(move |_, args: MultiValue| {
                require_image_api("image.draw", &draw_context)?;
                let handle = match args.front() {
                    Some(Value::Integer(id)) if *id > 0 => *id as u64,
                    Some(value) => {
                        return Err(api_error(
                            "image.draw",
                            format!("expected an image handle (got {})", type_name(value)),
                        ))
                    }
                    None => return Err(api_error("image.draw", "expected an image handle")),
                };
                let x = arg_draw_number("image.draw", &args, 1, "x")?;
                let y = arg_draw_number("image.draw", &args, 2, "y")?;
                let opts = image_opts("image.draw", &draw_cols, args.get(3))?;
                draw_image_handle(
                    "image.draw",
                    &draw_pages,
                    &draw_context.cache,
                    handle,
                    x,
                    y,
                    opts,
                )
            })?,
        )?;
        let rect_context = image_context.clone();
        let rect_pages = image_pages.clone();
        table.set(
            "draw_rect",
            lua.create_function(move |_, (handle, x, y, w, h): (u64, f64, f64, f64, f64)| {
                require_image_api("image.draw_rect", &rect_context)?;
                let x = draw_number("image.draw_rect", "x", x)?;
                let y = draw_number("image.draw_rect", "y", y)?;
                let w = positive_image_dimension("image.draw_rect", "w", w)?;
                let h = positive_image_dimension("image.draw_rect", "h", h)?;
                let opts = ImageDrawOptions {
                    w: Some(w),
                    h: Some(h),
                    ..ImageDrawOptions::default()
                };
                draw_image_handle(
                    "image.draw_rect",
                    &rect_pages,
                    &rect_context.cache,
                    handle,
                    x,
                    y,
                    opts,
                )
            })?,
        )?;
        let part_context = image_context.clone();
        let part_pages = image_pages.clone();
        table.set(
            "draw_part",
            lua.create_function(move |_, args: MultiValue| {
                require_image_api("image.draw_part", &part_context)?;
                let handle = match args.front() {
                    Some(Value::Integer(id)) if *id > 0 => *id as u64,
                    Some(value) => {
                        return Err(api_error(
                            "image.draw_part",
                            format!("expected an image handle (got {})", type_name(value)),
                        ))
                    }
                    None => return Err(api_error("image.draw_part", "expected an image handle")),
                };
                let x = arg_draw_number("image.draw_part", &args, 1, "x")?;
                let y = arg_draw_number("image.draw_part", &args, 2, "y")?;
                let sx = arg_draw_number("image.draw_part", &args, 3, "sx")?;
                let sy = arg_draw_number("image.draw_part", &args, 4, "sy")?;
                let sw = positive_image_dimension(
                    "image.draw_part",
                    "sw",
                    arg_number("image.draw_part", &args, 5, "sw")?,
                )?;
                let sh = positive_image_dimension(
                    "image.draw_part",
                    "sh",
                    arg_number("image.draw_part", &args, 6, "sh")?,
                )?;
                let dw = opt_arg_number("image.draw_part", &args, 7, "dw")?
                    .map(|v| positive_image_dimension("image.draw_part", "dw", v))
                    .transpose()?;
                let dh = opt_arg_number("image.draw_part", &args, 8, "dh")?
                    .map(|v| positive_image_dimension("image.draw_part", "dh", v))
                    .transpose()?;
                let opts = ImageDrawOptions {
                    w: dw,
                    h: dh,
                    sx: Some(sx),
                    sy: Some(sy),
                    sw: Some(sw),
                    sh: Some(sh),
                    ..ImageDrawOptions::default()
                };
                draw_image_handle(
                    "image.draw_part",
                    &part_pages,
                    &part_context.cache,
                    handle,
                    x,
                    y,
                    opts,
                )
            })?,
        )?;
        let unload_context = image_context.clone();
        table.set(
            "unload",
            lua.create_function(move |_, handle: u64| {
                require_image_api("image.unload", &unload_context)?;
                Ok(unload_context.cache.borrow_mut().unload(handle))
            })?,
        )?;
        let clear_context = image_context.clone();
        table.set(
            "clear_cache",
            lua.create_function(move |_, ()| {
                require_image_api("image.clear_cache", &clear_context)?;
                clear_context.cache.borrow_mut().clear();
                Ok(())
            })?,
        )?;
        globals.set("_image", table)?;
    }

    // ── Canvas table ──
    let tbl = lua.create_table()?;
    let pa = pacing.clone();
    tbl.set(
        "speed",
        lua.create_function(move |_, n: Option<u8>| -> mlua::Result<i64> {
            if let Some(n) = n {
                pa.speed.set(n.min(config::MAX_SPEED));
            }
            Ok(pa.speed.get() as i64)
        })?,
    )?;
    let pg = pages.clone();
    tbl.set(
        "reset",
        lua.create_function(move |_, (w, h): (u32, u32)| {
            let w = w.max(config::MIN_CANVAS_DIMENSION);
            let h = h.max(config::MIN_CANVAS_DIMENSION);
            if w > config::MAX_CANVAS_DIMENSION || h > config::MAX_CANVAS_DIMENSION {
                return Err(api_error(
                    "canvas.reset",
                    api_msg(
                        "api.canvas.too_large",
                        &[
                            ("limit", &config::MAX_CANVAS_DIMENSION.to_string()),
                            ("width", &w.to_string()),
                            ("height", &h.to_string()),
                        ],
                    ),
                ));
            }
            pg.borrow_mut().reset(w, h);
            Ok(())
        })?,
    )?;
    let pg = pages.clone();
    tbl.set(
        "w",
        lua.create_function(move |_, ()| Ok(pg.borrow().current_ref().width as i64))?,
    )?;
    let pg = pages.clone();
    tbl.set(
        "h",
        lua.create_function(move |_, ()| Ok(pg.borrow().current_ref().height as i64))?,
    )?;
    globals.set("canvas", tbl)?;

    // ── Text ──
    // Global drawtext: terminal-style print + newline, usable from .crayon.
    let pg = pages.clone();
    let pc = pen.clone();
    let cols = colors.clone();
    let te = text_engine.clone();
    globals.set(
        "drawtext",
        lua.create_function(move |_, args: mlua::MultiValue| {
            if args.is_empty() {
                return Err(api_error("drawtext", api_msg("api.drawtext.missing", &[])));
            }
            if args.len() > 3 {
                return Err(api_error("drawtext", api_msg("api.drawtext.too_many", &[])));
            }
            let text = value_text("drawtext", args.front())?;
            let (mut attrs, default_color) = {
                let pm = pg.borrow();
                (pm.text.defaults.clone(), pm.text.default_color)
            };
            let mut color_override = None;
            let mut explicit_color: Option<[u8; 3]> = None;
            match args.len() {
                2 => {
                    let second = args.get(1).expect("second argument");
                    if is_style_or_table(second) {
                        apply_text_opts(
                            "drawtext",
                            &cols,
                            &mut attrs,
                            &mut color_override,
                            Some(second),
                        )?;
                    } else {
                        explicit_color = Some(parse_text_color("drawtext", &cols, second)?);
                    }
                }
                3 => {
                    let second = args.get(1).expect("second argument");
                    apply_text_opts(
                        "drawtext",
                        &cols,
                        &mut attrs,
                        &mut color_override,
                        Some(second),
                    )?;
                    let third = args.get(2).expect("third argument");
                    explicit_color = Some(parse_text_color("drawtext", &cols, third)?);
                }
                _ => {}
            }
            let color = color_override
                .or(explicit_color)
                .unwrap_or(default_color.unwrap_or(pc.borrow().color));
            let mut pm = pg.borrow_mut();
            let (canvas, state) = pm.current_mut_with_text();
            te.borrow_mut().println(state, canvas, &text, &attrs, color);
            Ok(())
        })?,
    )?;

    let text_tbl = lua.create_table()?;

    let pg = pages.clone();
    let pc = pen.clone();
    let cols = colors.clone();
    let te = text_engine.clone();
    text_tbl.set(
        "print",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let text = value_text("text.print", args.front())?;
            let (mut attrs, default_color) = {
                let pm = pg.borrow();
                (pm.text.defaults.clone(), pm.text.default_color)
            };
            let mut color_override = None;
            apply_text_opts(
                "text.print",
                &cols,
                &mut attrs,
                &mut color_override,
                args.get(1),
            )?;
            let color = color_override.unwrap_or(default_color.unwrap_or(pc.borrow().color));
            let mut pm = pg.borrow_mut();
            let (canvas, state) = pm.current_mut_with_text();
            te.borrow_mut().print(state, canvas, &text, &attrs, color);
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let cols = colors.clone();
    let te = text_engine.clone();
    text_tbl.set(
        "println",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let text = match args.front() {
                None | Some(Value::Nil) => String::new(),
                value => value_text("text.println", value)?,
            };
            let (mut attrs, default_color) = {
                let pm = pg.borrow();
                (pm.text.defaults.clone(), pm.text.default_color)
            };
            let mut color_override = None;
            apply_text_opts(
                "text.println",
                &cols,
                &mut attrs,
                &mut color_override,
                args.get(1),
            )?;
            let color = color_override.unwrap_or(default_color.unwrap_or(pc.borrow().color));
            let mut pm = pg.borrow_mut();
            let (canvas, state) = pm.current_mut_with_text();
            te.borrow_mut().println(state, canvas, &text, &attrs, color);
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let pc = pen.clone();
    let cols = colors.clone();
    let te = text_engine.clone();
    text_tbl.set(
        "draw",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let text = value_text("text.draw", args.front())?;
            let x = arg_number("text.draw", &args, 1, "x")? as f32;
            let y = arg_number("text.draw", &args, 2, "y")? as f32;
            let (mut attrs, default_color) = {
                let pm = pg.borrow();
                (pm.text.defaults.clone(), pm.text.default_color)
            };
            let mut color_override = None;
            apply_text_opts(
                "text.draw",
                &cols,
                &mut attrs,
                &mut color_override,
                args.get(3),
            )?;
            let color = color_override.unwrap_or(default_color.unwrap_or(pc.borrow().color));
            let mut pm = pg.borrow_mut();
            let (canvas, _state) = pm.current_mut_with_text();
            te.borrow_mut().draw(canvas, &text, x, y, &attrs, color);
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    text_tbl.set(
        "at",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let x = arg_number("text.at", &args, 0, "x")? as f32;
            let y = arg_number("text.at", &args, 1, "y")? as f32;
            pg.borrow_mut().text.set_at(x, y);
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let te = text_engine.clone();
    text_tbl.set(
        "newline",
        lua.create_function(move |_, count: Option<f64>| {
            let attrs = pg.borrow().text.defaults.clone();
            let mut pm = pg.borrow_mut();
            te.borrow()
                .newline(&mut pm.text, &attrs, count.unwrap_or(1.0) as f32);
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    text_tbl.set(
        "pos",
        lua.create_function(move |_, ()| {
            let pm = pg.borrow();
            Ok((pm.text.cursor_x as f64, pm.text.cursor_y as f64))
        })?,
    )?;

    let pg = pages.clone();
    let cols = colors.clone();
    text_tbl.set(
        "attributes",
        lua.create_function(move |_, opts: Option<Value>| {
            // Read the current style without holding the borrow: the options
            // table may have an `__index` metamethod that re-enters the API.
            let (mut attrs, mut color) = {
                let pm = pg.borrow();
                (pm.text.defaults.clone(), pm.text.default_color)
            };
            apply_text_opts(
                "text.attributes",
                &cols,
                &mut attrs,
                &mut color,
                opts.as_ref(),
            )?;
            let mut pm = pg.borrow_mut();
            pm.text.defaults = attrs;
            pm.text.default_color = color;
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    text_tbl.set(
        "reset",
        lua.create_function(move |_, ()| {
            pg.borrow_mut().text.reset_to_defaults();
            Ok(())
        })?,
    )?;

    let pg = pages.clone();
    let cols = colors.clone();
    let te = text_engine.clone();
    text_tbl.set(
        "measure",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let text = value_text("text.measure", args.front())?;
            let mut attrs = pg.borrow().text.defaults.clone();
            let mut ignored_color = None;
            apply_text_opts(
                "text.measure",
                &cols,
                &mut attrs,
                &mut ignored_color,
                args.get(1),
            )?;
            let (width, height) = te.borrow_mut().measure(&text, &attrs);
            Ok((width as f64, height as f64))
        })?,
    )?;

    globals.set("text", text_tbl)?;

    // ── Music table ──
    let music_tbl = lua.create_table()?;

    let dir = script_dir.clone();
    let au = audio.clone();
    music_tbl.set(
        "load",
        lua.create_function(move |_, path: Value| {
            let path = match path {
                Value::String(s) => s.to_str()?.to_string(),
                v => {
                    return Err(api_error(
                        "music.load",
                        api_msg("api.path.string", &[("got", &type_name(&v))]),
                    ))
                }
            };
            let path = resolve_path(&dir, &path);
            au.music_load(&path).map_err(|e| api_error("music.load", e))
        })?,
    )?;

    let au = audio.clone();
    music_tbl.set(
        "play",
        lua.create_function(move |_, ()| au.music_play().map_err(|e| api_error("music.play", e)))?,
    )?;

    let au = audio.clone();
    music_tbl.set(
        "pause",
        lua.create_function(move |_, ()| {
            au.music_pause();
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    music_tbl.set(
        "stop",
        lua.create_function(move |_, ()| {
            au.music_stop();
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    music_tbl.set(
        "loop",
        lua.create_function(move |_, enabled: Value| {
            let enabled = match enabled {
                Value::Boolean(b) => b,
                v => {
                    return Err(api_error(
                        "music.loop",
                        api_msg("api.music.loop_bool", &[("got", &type_name(&v))]),
                    ))
                }
            };
            au.music_loop(enabled);
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    music_tbl.set(
        "tempo",
        lua.create_function(move |_, tempo: f64| {
            au.music_tempo(tempo as f32);
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    music_tbl.set(
        "volume",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let vol = arg_number("music.volume", &args, 0, "volume")? as f32;
            au.music_volume(vol);
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    music_tbl.set(
        "playing",
        lua.create_function(move |_, ()| Ok(au.music_playing()))?,
    )?;

    globals.set("music", music_tbl)?;

    // ── Sound table ──
    let sound_tbl = lua.create_table()?;

    let dir = script_dir.clone();
    let au = audio.clone();
    sound_tbl.set(
        "load",
        lua.create_function(move |_, path: Value| {
            let path = match path {
                Value::String(s) => s.to_str()?.to_string(),
                v => {
                    return Err(api_error(
                        "sound.load",
                        api_msg("api.path.string", &[("got", &type_name(&v))]),
                    ))
                }
            };
            let path = resolve_path(&dir, &path);
            let id = au
                .sound_load(&path)
                .map_err(|e| api_error("sound.load", e))?;
            Ok(id as i64)
        })?,
    )?;

    let au = audio.clone();
    sound_tbl.set(
        "play",
        lua.create_function(move |_, (id, opts): (u32, Option<Table>)| {
            let vol = read_opt_number(
                "sound.play",
                opts.as_ref(),
                "volume",
                config::DEFAULT_SOUND_VOLUME as f64,
            )? as f32;
            let pitch = read_opt_number(
                "sound.play",
                opts.as_ref(),
                "pitch",
                config::DEFAULT_SOUND_PITCH as f64,
            )? as f32;
            au.sound_play(id, vol, pitch)
                .map_err(|e| api_error("sound.play", e))
        })?,
    )?;

    let au = audio.clone();
    sound_tbl.set(
        "start",
        lua.create_function(move |_, (id, opts): (u32, Option<Table>)| {
            let vol = read_opt_number(
                "sound.start",
                opts.as_ref(),
                "volume",
                config::DEFAULT_SOUND_VOLUME as f64,
            )? as f32;
            let pitch = read_opt_number(
                "sound.start",
                opts.as_ref(),
                "pitch",
                config::DEFAULT_SOUND_PITCH as f64,
            )? as f32;
            let looping = read_opt_bool("sound.start", opts.as_ref(), "loop", false)?;
            let voice_id = au
                .sound_start(id, vol, pitch, looping)
                .map_err(|e| api_error("sound.start", e))?;
            Ok(voice_id as i64)
        })?,
    )?;

    let au = audio.clone();
    sound_tbl.set(
        "pitch",
        lua.create_function(move |_, (voice_id, pitch): (u32, f64)| {
            au.sound_pitch(voice_id, pitch as f32);
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    sound_tbl.set(
        "volume",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let voice_id = arg_u32("sound.volume", &args, 0, "voice")?;
            let vol = arg_number("sound.volume", &args, 1, "volume")? as f32;
            au.sound_volume(voice_id, vol);
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    sound_tbl.set(
        "stop",
        lua.create_function(move |_, voice_id: Option<u32>| {
            au.sound_stop(voice_id);
            Ok(())
        })?,
    )?;

    globals.set("sound", sound_tbl)?;

    // ── Intuitive audio helpers ──
    let dir = script_dir.clone();
    let au = audio.clone();
    globals.set(
        "playmusic",
        lua.create_function(move |_, path: String| {
            let path = resolve_path(&dir, &path);
            au.music_load(&path)
                .map_err(|e| api_error("playmusic", e))?;
            au.music_play().map_err(|e| api_error("playmusic", e))?;
            Ok(())
        })?,
    )?;

    let dir = script_dir.clone();
    let au = audio.clone();
    globals.set(
        "playsound",
        lua.create_function(move |_, val: mlua::Value| {
            match val {
                mlua::Value::String(s) => {
                    let owned = s.to_str()?.to_string();
                    let owned = resolve_path(&dir, &owned);
                    let id = au
                        .sound_load(&owned)
                        .map_err(|e| api_error("playsound", e))?;
                    au.sound_play(
                        id,
                        config::DEFAULT_SOUND_VOLUME,
                        config::DEFAULT_SOUND_PITCH,
                    )
                    .map_err(|e| api_error("playsound", e))?;
                }
                mlua::Value::Integer(i) => {
                    au.sound_play(
                        i as u32,
                        config::DEFAULT_SOUND_VOLUME,
                        config::DEFAULT_SOUND_PITCH,
                    )
                    .map_err(|e| api_error("playsound", e))?;
                }
                mlua::Value::Number(n) => {
                    au.sound_play(
                        n as u32,
                        config::DEFAULT_SOUND_VOLUME,
                        config::DEFAULT_SOUND_PITCH,
                    )
                    .map_err(|e| api_error("playsound", e))?;
                }
                v => {
                    return Err(api_error(
                        "playsound",
                        api_msg("api.sound.value", &[("got", &type_name(&v))]),
                    ))
                }
            }
            Ok(())
        })?,
    )?;

    let au = audio.clone();
    globals.set(
        "playnote",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let freq = match args.front() {
                Some(mlua::Value::String(s)) => {
                    note_to_freq(&s.to_str()?).map_err(|e| api_error("playnote", e))?
                }
                Some(mlua::Value::Number(n)) => {
                    if n.is_finite() && *n > 0.0 {
                        *n as f32
                    } else {
                        return Err(api_error(
                            "playnote",
                            api_msg("api.playnote.frequency", &[("n", &n.to_string())]),
                        ));
                    }
                }
                Some(mlua::Value::Integer(n)) => {
                    if *n > 0 {
                        *n as f32
                    } else {
                        return Err(api_error(
                            "playnote",
                            api_msg("api.playnote.frequency", &[("n", &n.to_string())]),
                        ));
                    }
                }
                Some(mlua::Value::Nil) | None => {
                    return Err(api_error("playnote", api_msg("api.playnote.missing", &[])))
                }
                Some(v) => {
                    return Err(api_error(
                        "playnote",
                        api_msg("api.playnote.type", &[("got", &type_name(v))]),
                    ))
                }
            };
            let dur = opt_arg_number("playnote", &args, 1, "duration")?
                .unwrap_or(config::DEFAULT_NOTE_DURATION as f64);
            let volume = opt_arg_number("playnote", &args, 2, "volume")?
                .unwrap_or(config::DEFAULT_SOUND_VOLUME as f64);
            let attack = opt_arg_number("playnote", &args, 3, "attack")?;
            let release = opt_arg_number("playnote", &args, 4, "release")?;
            let envelope = if attack.is_some() || release.is_some() {
                // The envelope arguments are an API version 2 addition.
                if crate::i18n::script_version() < 2 {
                    return Err(api_error(
                        "playnote",
                        api_msg("api.playnote.envelope_version", &[]),
                    ));
                }
                Some(crate::audio::NoteEnvelope {
                    attack: note_envelope_time(
                        "attack",
                        attack.unwrap_or(config::NOTE_ATTACK as f64),
                    )?,
                    release: release
                        .map(|seconds| note_envelope_time("release", seconds))
                        .transpose()?,
                })
            } else {
                None
            };
            au.play_note(freq, dur as f32, volume as f32, envelope);
            Ok(())
        })?,
    )?;

    // ── Gamepad ──
    let inp = input.clone();
    globals.set(
        "gp",
        lua.create_function(move |_, name: String| Ok(inp.is_gamepad_down(&name)))?,
    )?;
    let inp = input.clone();
    globals.set(
        "gpdown",
        lua.create_function(move |_, name: String| Ok(inp.was_gamepad_pressed(&name)))?,
    )?;
    let inp = input.clone();
    globals.set(
        "gpup",
        lua.create_function(move |_, name: String| Ok(inp.was_gamepad_released(&name)))?,
    )?;
    let inp = input.clone();
    globals.set(
        "gpaxis",
        lua.create_function(move |_, name: String| Ok(inp.gamepad_axis(&name)))?,
    )?;
    let inp = input.clone();
    globals.set(
        "gpconnected",
        lua.create_function(move |_, ()| Ok(inp.gamepad_connected()))?,
    )?;

    // ── Input ──
    let inp = input.clone();
    globals.set(
        "key",
        lua.create_function(move |_, name: String| Ok(inp.is_key_down(&name)))?,
    )?;

    let inp = input.clone();
    globals.set(
        "keydown",
        lua.create_function(move |_, name: String| Ok(inp.was_key_pressed(&name)))?,
    )?;

    let inp = input.clone();
    globals.set(
        "keyup",
        lua.create_function(move |_, name: String| Ok(inp.was_key_released(&name)))?,
    )?;

    let inp = input.clone();
    let pg = pages.clone();
    let mouse_pos = lua.create_function(move |_, ()| {
        let (wx, wy) = inp.mouse_pos_window();
        let (ww, wh) = inp.window_size.get();
        let (cw, ch) = {
            let pm = pg.borrow();
            match pm.displayed_ref() {
                Some(c) => (c.width as f64, c.height as f64),
                None => (1.0, 1.0),
            }
        };
        let (x, y) = crate::input::window_to_canvas(wx, wy, ww as f64, wh as f64, cw, ch);
        Ok((x, y))
    })?;
    let mouse_tbl = lua.create_table()?;
    let inp = input.clone();
    mouse_tbl.set(
        "window",
        lua.create_function(move |_, ()| {
            let (x, y) = inp.mouse_pos_window();
            Ok((x, y))
        })?,
    )?;
    let mouse_mt = lua.create_table()?;
    mouse_mt.set("__call", mouse_pos)?;
    mouse_tbl.set_metatable(Some(mouse_mt))?;
    globals.set("mouse", mouse_tbl)?;

    let window_tbl = lua.create_table()?;
    let inp = input.clone();
    window_tbl.set(
        "width",
        lua.create_function(move |_, ()| Ok(inp.window_size.get().0 as i64))?,
    )?;
    let inp = input.clone();
    window_tbl.set(
        "height",
        lua.create_function(move |_, ()| Ok(inp.window_size.get().1 as i64))?,
    )?;
    let inp = input.clone();
    window_tbl.set(
        "scale",
        lua.create_function(move |_, ()| Ok(inp.scale_factor.get()))?,
    )?;
    let inp = input.clone();
    window_tbl.set(
        "focused",
        lua.create_function(move |_, ()| Ok(inp.focused.get()))?,
    )?;
    globals.set("window", window_tbl)?;

    let screen_tbl = lua.create_table()?;
    let inp = input.clone();
    screen_tbl.set(
        "width",
        lua.create_function(move |_, ()| Ok(inp.screen_size.get().0))?,
    )?;
    let inp = input.clone();
    screen_tbl.set(
        "height",
        lua.create_function(move |_, ()| Ok(inp.screen_size.get().1))?,
    )?;
    globals.set("screen", screen_tbl)?;

    let inp = input.clone();
    globals.set(
        "mousedown",
        lua.create_function(move |_, name: String| Ok(inp.is_mouse_down(&name)))?,
    )?;

    let inp = input.clone();
    globals.set(
        "mouseclick",
        lua.create_function(move |_, name: String| Ok(inp.was_mouse_clicked(&name)))?,
    )?;

    // Hidden global: only API versions that list `cursor` expose the name.
    let cur = cursor;
    globals.set(
        "_cursor",
        lua.create_function(move |_, name: Option<String>| {
            let wanted = match name {
                None => crate::cursor::MouseCursor::Default,
                Some(name) => crate::cursor::MouseCursor::from_name(&name).ok_or_else(|| {
                    api_error("cursor", api_msg("api.cursor.unknown", &[("name", &name)]))
                })?,
            };
            cur.request(wanted);
            Ok(())
        })?,
    )?;

    lua.load("function flip() if _flip() then coroutine.yield() end end")
        .exec()?;

    // ── Time and waiting (API version 2) ──
    // Both measure active runtime: the clock advances only while the window is
    // ticked, so an unfocused or paused window neither jumps nor wakes early.
    let clk = clock.clone();
    globals.set(
        "_time",
        lua.create_function(move |_, ()| Ok(clk.active().as_secs_f64()))?,
    )?;

    let clk = clock.clone();
    globals.set(
        "_wait_raw",
        lua.create_function(move |lua, args: MultiValue| {
            let seconds = timer_seconds(
                "wait",
                &args,
                0,
                "seconds",
                "api.wait.seconds",
                config::MAX_WAIT_SECONDS,
                true,
            )?;
            if lua.current_thread().to_pointer() as usize == main_thread {
                return Err(api_error("wait", api_msg("api.wait.context", &[])));
            }
            clk.begin_wait(seconds);
            Ok(true)
        })?,
    )?;
    // The yield must happen in Lua: menu and timer callbacks reach this wrapper
    // on the main state, where `_wait_raw` already refused, so they never yield.
    lua.load("function _wait(seconds) if _wait_raw(seconds) then coroutine.yield() end end")
        .exec()?;

    // ── Timers (Lua only, API version 2) ──
    // `.crayon` has no object syntax, so the table is reachable only from Lua.
    // Callbacks run on the main state, like menu callbacks.
    let timers_tbl = lua.create_table()?;

    let store = timers.clone();
    let clk = clock.clone();
    timers_tbl.set(
        "after",
        lua.create_function(move |lua, args: MultiValue| {
            let delay = timer_seconds(
                "timers.after",
                &args,
                0,
                "delay",
                "api.timer.delay",
                config::MAX_TIMER_SECONDS,
                true,
            )?;
            let callback = timer_callback("timers.after", &args, 1)?;
            let mut store = store.borrow_mut();
            if store.len() >= config::MAX_TIMERS_PER_WINDOW {
                return Err(api_error(
                    "timers.after",
                    api_msg(
                        "api.timer.limit",
                        &[("limit", &config::MAX_TIMERS_PER_WINDOW.to_string())],
                    ),
                ));
            }
            let id = store
                .after(lua, clk.active(), delay, callback)
                .map_err(|e| api_error("timers.after", e))?;
            Ok(id as i64)
        })?,
    )?;

    let store = timers.clone();
    let clk = clock.clone();
    timers_tbl.set(
        "every",
        lua.create_function(move |lua, args: MultiValue| {
            let interval = timer_seconds(
                "timers.every",
                &args,
                0,
                "interval",
                "api.timer.interval",
                config::MAX_TIMER_SECONDS,
                false,
            )?;
            let callback = timer_callback("timers.every", &args, 1)?;
            let options = match args.get(2) {
                None | Some(Value::Nil) => None,
                Some(Value::Table(table)) => Some(table.clone()),
                Some(other) => {
                    return Err(api_error(
                        "timers.every",
                        api_msg("api.timer.options", &[("got", &type_name(other))]),
                    ))
                }
            };
            let options = timer_options("timers.every", options.as_ref())?;
            let mut store = store.borrow_mut();
            if store.len() >= config::MAX_TIMERS_PER_WINDOW {
                return Err(api_error(
                    "timers.every",
                    api_msg(
                        "api.timer.limit",
                        &[("limit", &config::MAX_TIMERS_PER_WINDOW.to_string())],
                    ),
                ));
            }
            let id = store
                .every(lua, clk.active(), interval, callback, options)
                .map_err(|e| api_error("timers.every", e))?;
            Ok(id as i64)
        })?,
    )?;

    let store = timers.clone();
    timers_tbl.set(
        "cancel",
        lua.create_function(move |lua, id: Value| {
            let id = timer_id("timers.cancel", Some(&id))?;
            Ok(store.borrow_mut().cancel(lua, id))
        })?,
    )?;

    let store = timers.clone();
    let clk = clock.clone();
    timers_tbl.set(
        "pause",
        lua.create_function(move |_, id: Value| {
            let id = timer_id("timers.pause", Some(&id))?;
            Ok(store.borrow_mut().pause(clk.active(), id))
        })?,
    )?;

    let store = timers.clone();
    let clk = clock.clone();
    timers_tbl.set(
        "resume",
        lua.create_function(move |_, id: Value| {
            let id = timer_id("timers.resume", Some(&id))?;
            Ok(store.borrow_mut().resume(clk.active(), id))
        })?,
    )?;

    let store = timers.clone();
    let clk = clock.clone();
    timers_tbl.set(
        "remaining",
        lua.create_function(move |_, id: Value| {
            let id = timer_id("timers.remaining", Some(&id))?;
            Ok(store
                .borrow()
                .remaining(clk.active(), id)
                .map(|left| left.as_secs_f64()))
        })?,
    )?;

    let store = timers.clone();
    timers_tbl.set(
        "clear",
        lua.create_function(move |lua, ()| {
            store.borrow_mut().clear(lua);
            Ok(())
        })?,
    )?;

    globals.set("_timers", timers_tbl)?;

    // ── Menu (Lua only) ──
    // `.crayon` has no object syntax, so menus are reachable only from Lua.
    let menu_tbl = lua.create_table()?;

    let m = menu.clone();
    menu_tbl.set(
        "add",
        lua.create_function(move |lua, (title, items): (String, Option<Table>)| {
            let handle = m
                .borrow_mut()
                .add(&title)
                .map_err(|e| api_error("menu.add", e))?;
            if let Some(items) = items {
                if let Err(e) = add_menu_entries("menu.add", lua, &m, handle, &items) {
                    let _ = m.borrow_mut().remove(handle);
                    return Err(e);
                }
            }
            Ok(handle as i64)
        })?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "submenu",
        lua.create_function(
            move |lua, (parent, title, items): (Value, String, Option<Table>)| {
                let parent = menu_handle("menu.submenu", &parent)?;
                let handle = m
                    .borrow_mut()
                    .submenu(parent, &title)
                    .map_err(|e| api_error("menu.submenu", e))?;
                if let Some(items) = items {
                    if let Err(e) = add_menu_entries("menu.submenu", lua, &m, handle, &items) {
                        let _ = m.borrow_mut().remove(handle);
                        return Err(e);
                    }
                }
                Ok(handle as i64)
            },
        )?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "item",
        lua.create_function(
            move |lua, (parent, label, opts): (Value, String, Option<Table>)| {
                let parent = menu_handle("menu.item", &parent)?;
                let options = menu_item_options("menu.item", opts.as_ref())?;
                let handle = m
                    .borrow_mut()
                    .item(lua, parent, &label, options)
                    .map_err(|e| api_error("menu.item", e))?;
                Ok(handle as i64)
            },
        )?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "separator",
        lua.create_function(move |_, parent: Value| {
            let parent = menu_handle("menu.separator", &parent)?;
            let handle = m
                .borrow_mut()
                .separator(parent)
                .map_err(|e| api_error("menu.separator", e))?;
            Ok(handle as i64)
        })?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "remove",
        lua.create_function(move |_, handle: Value| {
            let handle = menu_handle("menu.remove", &handle)?;
            m.borrow_mut()
                .remove(handle)
                .map_err(|e| api_error("menu.remove", e))
        })?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "clear",
        lua.create_function(move |_, ()| {
            m.borrow_mut().clear();
            Ok(())
        })?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "set_enabled",
        lua.create_function(move |_, (handle, enabled): (Value, Value)| {
            let handle = menu_handle("menu.set_enabled", &handle)?;
            let enabled = match enabled {
                Value::Boolean(b) => b,
                v => {
                    return Err(api_error(
                        "menu.set_enabled",
                        format!(
                            "argument 2 (enabled) must be a boolean (got {})",
                            lua_type(&v)
                        ),
                    ))
                }
            };
            m.borrow_mut()
                .set_enabled(handle, enabled)
                .map_err(|e| api_error("menu.set_enabled", e))
        })?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "set_checked",
        lua.create_function(move |_, (handle, checked): (Value, Value)| {
            let handle = menu_handle("menu.set_checked", &handle)?;
            let checked = match checked {
                Value::Boolean(b) => b,
                v => {
                    return Err(api_error(
                        "menu.set_checked",
                        format!(
                            "argument 2 (checked) must be a boolean (got {})",
                            lua_type(&v)
                        ),
                    ))
                }
            };
            m.borrow_mut()
                .set_checked(handle, checked)
                .map_err(|e| api_error("menu.set_checked", e))
        })?,
    )?;

    let m = menu.clone();
    menu_tbl.set(
        "set_label",
        lua.create_function(move |_, (handle, label): (Value, String)| {
            let handle = menu_handle("menu.set_label", &handle)?;
            m.borrow_mut()
                .set_label(handle, &label)
                .map_err(|e| api_error("menu.set_label", e))
        })?,
    )?;

    globals.set("menu", menu_tbl)?;

    // ── Settings ──
    crate::settings::install_settings_api(lua, settings)?;

    // ── help ──
    let out = output.clone();
    globals.set(
        "help",
        lua.create_function(move |_, topic: Option<String>| {
            let locale = crate::i18n::script_locale();
            let crayon = matches!(crate::i18n::script_kind(), crate::i18n::ScriptKind::Crayon);
            match topic {
                Some(t) => {
                    if crayon {
                        match crayon_help_topic_text_for(&locale, &t) {
                            Some(text) => out.line(text),
                            None if help_topic_text(&t).is_some()
                                || locale.canonical_topic(&t).is_some() =>
                            {
                                out.error(crate::i18n::fill(
                                    &locale.error_text("help.lua_only"),
                                    &[("topic", &t)],
                                ))
                            }
                            None => out.error(crate::i18n::fill(
                                &locale.error_text("help.missing"),
                                &[("topic", &t)],
                            )),
                        }
                    } else {
                        match help_topic_text(&t) {
                            Some(text) => out.line(text),
                            None => out.error(format!("no help for '{t}'. try 'help'.")),
                        }
                    }
                }
                None => out.line(if crayon {
                    crayon_help_text_for(&locale)
                } else {
                    help_text().to_string()
                }),
            }
            Ok(())
        })?,
    )?;

    // ── UI language ──
    // Reports the app's language, independent of the script vocabulary.
    // vocabulary; the shared cell is updated when the Settings language changes.
    // The implementation lives under a hidden global so only API versions that
    // include `language` expose the public name.
    globals.set(
        "_language",
        lua.create_function(move |_, ()| -> mlua::Result<String> {
            Ok(ui_language.borrow().clone())
        })?,
    )?;

    // Route Lua's `print` through the shared sink so scripts' output reaches
    // the editor's output strip.
    let tostring: mlua::Function = globals.get("tostring")?;
    let out = output.clone();
    globals.set(
        "print",
        lua.create_function(move |_, args: mlua::MultiValue| {
            let mut parts = Vec::with_capacity(args.len());
            for value in args {
                let text: String = tostring.call(value)?;
                parts.push(text);
            }
            out.line(parts.join("\t"));
            Ok(())
        })?,
    )?;

    let _ = Value::Nil;
    Ok(())
}

// ── `.crayon` sandbox ────────────────────────────────────────────────────

fn shallow_copy_table(lua: &Lua, src: &Table) -> mlua::Result<Table> {
    let dst = lua.create_table()?;
    for pair in src.pairs::<Value, Value>() {
        let (key, value) = pair?;
        dst.set(key, value)?;
    }
    if let Some(metatable) = src.metatable() {
        dst.set_metatable(Some(metatable))?;
    }
    Ok(dst)
}

/// Build the restricted global environment used for `.crayon` chunks at a
/// declared API version.
///
/// `.crayon` is transpiled to Lua and normally runs in this restricted
/// environment. The standard libraries that can reach the host (`io`, `os`,
/// `package`, `debug`) and the dynamic-code entry points (`load`, `loadfile`,
/// `dofile`, `require`) are deliberately absent. `.lua` scripts still run in
/// the full global environment, because arbitrary code is the point of Lua
/// scripting in this app.
pub fn install_crayon_sandbox(lua: &Lua, version: u32) -> mlua::Result<Table> {
    let spec = crate::lang_spec::version(version).unwrap_or(&crate::lang_spec::V1);
    let env = lua.create_table()?;
    let globals = lua.globals();

    for name in spec.flat_commands {
        let global = crate::lang_spec::hidden_global(name).unwrap_or(name);
        env.set(*name, globals.get::<Value>(global)?)?;
    }
    for name in spec.env_tables {
        let table: Table = globals.get(*name)?;
        env.set(*name, shallow_copy_table(lua, &table)?)?;
    }
    for name in spec.env_safe_libs {
        let table: Table = globals.get(*name)?;
        env.set(*name, shallow_copy_table(lua, &table)?)?;
    }
    for name in spec.env_base_functions {
        env.set(*name, globals.get::<Value>(*name)?)?;
    }
    if let Ok(lua_version) = globals.get::<Value>("_VERSION") {
        env.set("_VERSION", lua_version)?;
    }

    Ok(env)
}

/// A version-aware `.lua` environment. It proxies the real globals so the full
/// standard library stays available, stubs renamed API names with migration
/// errors, and exposes version-gated public commands (such as `language` in
/// version 2) only when the version includes them.
pub fn install_lua_proxy(lua: &Lua, version: u32) -> mlua::Result<Table> {
    let spec = crate::lang_spec::version(version).unwrap_or(&crate::lang_spec::V1);
    let env = lua.create_table()?;
    let meta = lua.create_table()?;
    let globals = lua.globals();
    meta.set("__index", globals.clone())?;
    // Keep global assignment visible to `dofile`/`require` modules while the
    // proxy still controls reads.
    meta.set("__newindex", globals.clone())?;
    env.set_metatable(Some(meta))?;
    // These entries belong to the proxy itself: set them raw so `__newindex`
    // cannot copy them into the real globals (which would leak a version-gated
    // name, or a removed-name stub, into every other script).
    env.raw_set("_G", env.clone())?;
    for name in spec.flat_commands {
        if let Some(hidden) = crate::lang_spec::hidden_global(name) {
            env.raw_set(*name, globals.get::<Value>(hidden)?)?;
        }
    }
    if spec.number >= 2 {
        env.raw_set("image", globals.get::<Value>("_image")?)?;
        env.raw_set("timers", globals.get::<Value>("_timers")?)?;
    }
    for &(old, new) in crate::lang_spec::REMOVED_COMMANDS {
        let message = format!("'{old}' was renamed to '{new}' in API version {version}");
        let stub = lua.create_function(move |_, _: mlua::MultiValue| -> mlua::Result<()> {
            Err(mlua::Error::RuntimeError(message.clone()))
        })?;
        env.raw_set(old, stub)?;
    }
    Ok(env)
}

#[allow(clippy::too_many_arguments)] // script-facing geometry entry point
pub fn draw_line_paced(
    _lua: &Lua,
    pages: &Rc<RefCell<PageManager>>,
    pacing: &Rc<PacingState>,
    pen: &Rc<RefCell<Pen>>,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    color: Option<[u8; 3]>,
) -> mlua::Result<()> {
    let (brush, pen_color) = {
        let p = pen.borrow();
        (p.brush.clone(), p.color)
    };
    let color = color.unwrap_or(pen_color);

    // Clip to the canvas expanded by the brush so a huge coordinate cannot
    // drive an unbounded (or, with wrapped i32 arithmetic, infinite) loop.
    // Stamps whose centre is farther than the brush radius outside the canvas
    // cannot affect any pixel, so dropping them is visually equivalent.
    let (cw, ch) = {
        let pm = pages.borrow();
        let c = pm.current_ref();
        (c.width as f64, c.height as f64)
    };
    let pad = brush.radius as f64 + 1.0;
    let Some((x0, y0, x1, y1)) = clip_segment(x0, y0, x1, y1, -pad, -pad, cw + pad, ch + pad)
    else {
        return Ok(());
    };

    let mut x0 = x0 as i32;
    let mut y0 = y0 as i32;
    let x1 = x1 as i32;
    let y1 = y1 as i32;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        {
            let mut pm = pages.borrow_mut();
            pm.current_mut().stamp(x0, y0, &brush, color);
        }
        pacing.tick();
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
    Ok(())
}

pub fn floodfill_paced(
    _lua: &Lua,
    pages: &Rc<RefCell<PageManager>>,
    pacing: &Rc<PacingState>,
    pen: &Rc<RefCell<Pen>>,
    x: i32,
    y: i32,
    color: Option<[u8; 3]>,
) -> mlua::Result<()> {
    let (brush, pen_color) = {
        let p = pen.borrow();
        (p.brush.clone(), p.color)
    };
    let color = color.unwrap_or(pen_color);

    let (src, w, h, snapshot) = {
        let pm = pages.borrow();
        let c = pm.current_ref();
        if x < 0 || y < 0 || x as u32 >= c.width || y as u32 >= c.height {
            return Ok(());
        }
        let w = c.width as usize;
        let h = c.height as usize;
        let i = ((y as usize) * w + x as usize) * 4;
        (
            [c.pixels[i], c.pixels[i + 1], c.pixels[i + 2]],
            w,
            h,
            c.pixels.clone(),
        )
    };

    let tol_sq: i32 = config::FLOOD_FILL_TOLERANCE * config::FLOOD_FILL_TOLERANCE;
    // One bit per pixel: at the maximum canvas size this is 2 MiB instead of
    // the 16 MiB a Vec<bool> would need.
    let total = w * h;
    let mut visited = vec![0u64; total.div_ceil(64)];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let seed = (y as usize) * w + x as usize;
    queue.push_back(seed);
    visited[seed >> 6] |= 1u64 << (seed & 63);

    while let Some(idx) = queue.pop_front() {
        let px = idx % w;
        let py = idx / w;
        let filled = {
            let mut pm = pages.borrow_mut();
            let c = pm.current_mut();
            let i = idx * 4;
            let dr = snapshot[i] as i32 - src[0] as i32;
            let dg = snapshot[i + 1] as i32 - src[1] as i32;
            let db = snapshot[i + 2] as i32 - src[2] as i32;
            if dr * dr + dg * dg + db * db > tol_sq {
                false
            } else {
                c.stamp_fill(px as i32, py as i32, &brush, color);
                true
            }
        };
        if !filled {
            continue;
        }
        if px + 1 < w {
            push_visited(idx + 1, &mut visited, &mut queue);
        }
        if px > 0 {
            push_visited(idx - 1, &mut visited, &mut queue);
        }
        if py + 1 < h {
            push_visited(idx + w, &mut visited, &mut queue);
        }
        if py > 0 {
            push_visited(idx - w, &mut visited, &mut queue);
        }
        pacing.tick();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn transpile_crayon(src: &str) -> String {
        crate::crayon_lang::transpile(src, crate::i18n::LocaleRegistry::embedded(), None)
            .expect("transpile")
            .lua
    }
    use crate::canvas::CrayonCanvas;

    fn px(c: &CrayonCanvas, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * c.width + x) * 4) as usize;
        [
            c.pixels[i],
            c.pixels[i + 1],
            c.pixels[i + 2],
            c.pixels[i + 3],
        ]
    }

    #[test]
    fn value_number_accepts_integers_and_floats() {
        assert_eq!(value_number(Some(&Value::Integer(42))), Some(42.0));
        assert_eq!(value_number(Some(&Value::Number(3.5))), Some(3.5));
        assert_eq!(value_number(None), None);
    }

    #[test]
    fn note_names_are_validated() {
        assert!((note_to_freq("A4").unwrap() - 440.0).abs() < 0.01);
        assert!((note_to_freq("440").unwrap() - 440.0).abs() < 0.01);
        assert!(note_to_freq("C#4").is_ok());
        assert!(note_to_freq("C").is_ok());
        assert!(note_to_freq("H4").is_err());
        assert!(note_to_freq("loud").is_err());
        assert!(note_to_freq("-5").is_err());
        assert!(note_to_freq("C4x").is_err());
        // These used to overflow i32 (debug panic) or produce an infinite
        // frequency; they must now be ordinary errors.
        assert!(note_to_freq("C2147483647").is_err());
        assert!(note_to_freq("C99999999999999999999").is_err());
    }

    #[test]
    fn crayon_sandbox_hides_host_libraries() {
        let (lua, _pages) = lua_with_text(40, 40);
        let env =
            install_crayon_sandbox(&lua, crate::lang_spec::DEFAULT_API_VERSION).expect("sandbox");
        let hidden: mlua::MultiValue = lua
            .load("return io, os, load, loadfile, dofile, require, package, debug, _G")
            .set_environment(env.clone())
            .eval()
            .expect("sandbox chunk");
        assert_eq!(hidden.len(), 9);
        for value in hidden.iter() {
            assert!(
                matches!(value, Value::Nil),
                "host global leaked into .crayon sandbox: {}",
                value.type_name()
            );
        }

        let (pen_ok, math_ok, string_ok): (bool, bool, bool) = lua
            .load("return pen ~= nil, math ~= nil, string ~= nil")
            .set_environment(env)
            .eval()
            .expect("sandbox chunk");
        assert!(pen_ok && math_ok && string_ok);
    }

    #[test]
    fn transpiled_crayon_cannot_reach_load_or_dofile() {
        let (lua, _pages) = lua_with_text(20, 20);
        let env =
            install_crayon_sandbox(&lua, crate::lang_spec::DEFAULT_API_VERSION).expect("sandbox");

        // The two-step load() attack from the security report.
        let src = "f = load (\"os.execute('echo owned')\")\nf";
        let lua_src = transpile_crayon(src);
        assert!(
            lua.load(&lua_src)
                .set_environment(env.clone())
                .exec()
                .is_err(),
            "load must be unavailable to .crayon"
        );

        let src = "dofile (\"/tmp/whatever.lua\")";
        let lua_src = transpile_crayon(src);
        assert!(
            lua.load(&lua_src).set_environment(env).exec().is_err(),
            "dofile must be unavailable to .crayon"
        );
    }

    #[test]
    fn sandbox_chunks_can_still_yield_through_flip() {
        let (lua, _pages) = lua_with_text(20, 20);
        let env =
            install_crayon_sandbox(&lua, crate::lang_spec::DEFAULT_API_VERSION).expect("sandbox");
        let function = lua
            .load("flipon(30)\nflip()\nflipoff()\nreturn true")
            .set_environment(env)
            .into_function()
            .expect("sandbox chunk compiles");
        let thread = lua.create_thread(function).expect("thread");

        thread.resume::<()>(()).expect("first resume yields");
        assert_eq!(thread.status(), mlua::ThreadStatus::Resumable);
        let finished: bool = thread.resume(()).expect("second resume");
        assert!(finished);
    }

    #[test]
    fn canvas_reset_rejects_oversized_dimensions() {
        let (lua, pages) = lua_with_text(32, 24);
        let error = lua
            .load("canvas.reset(8193, 10)")
            .exec()
            .expect_err("oversized reset must be rejected")
            .to_string();
        assert!(error.contains("canvas.reset"), "{error}");
        assert!(error.contains("at most"), "{error}");
        assert_eq!(pages.borrow().current_ref().width, 32);
        assert_eq!(pages.borrow().current_ref().height, 24);

        // Zero is still clamped to the minimum, as before.
        lua.load("canvas.reset(0, 0)").exec().expect("tiny reset");
        assert_eq!(pages.borrow().current_ref().width, 1);
        assert_eq!(pages.borrow().current_ref().height, 1);
    }

    #[test]
    fn huge_line_coordinates_are_clipped_not_looped() {
        let (lua, pages) = lua_with_text(64, 32);
        lua.load("pen('black', 2)\nline(-1e9, 16, 1e9, 16)")
            .exec()
            .expect("clipped line");
        assert!(
            has_ink(&pages),
            "clipped line should still draw across the canvas"
        );
    }

    #[test]
    fn polygon_draws_every_edge_and_closes() {
        let (lua, pages) = lua_with_text(120, 120);
        lua.load("pen('black', 2)\npolygon(20, 20, 100, 20, 20, 100)")
            .exec()
            .expect("polygon draws");
        let pages = pages.borrow();
        let c = pages.current_ref();
        let inked = |x, y| {
            let p = px(c, x, y);
            p[0] != 255 || p[1] != 255 || p[2] != 255
        };
        assert!(inked(60, 20), "top edge should be drawn");
        assert!(inked(60, 60), "diagonal edge should be drawn");
        assert!(inked(20, 60), "closing edge should be drawn");
        assert!(!inked(35, 35), "polygon is an outline, not a fill");
    }

    #[test]
    fn polygon_requires_xy_pairs() {
        let (lua, _pages) = lua_with_text(20, 20);
        for (script, needle) in [
            ("polygon(1, 2, 3, 4)", "needs at least 3 points"),
            ("polygon(1, 2, 3, 4, 5)", "expected x,y pairs"),
            (
                "polygon(1, 2, 'oops', 4, 5, 6)",
                "argument 3 (x2) must be a number",
            ),
        ] {
            let error = lua.load(script).exec().expect_err(script).to_string();
            assert!(error.contains(needle), "{script}: {error}");
        }
    }

    #[test]
    fn fullpolygon_fills_the_interior() {
        let (lua, pages) = lua_with_text(120, 120);
        lua.load("pen('black', 2)\nfullpolygon(20, 20, 100, 20, 20, 100)")
            .exec()
            .expect("fullpolygon draws");
        let pages = pages.borrow();
        let c = pages.current_ref();
        let interior = px(c, 40, 40);
        assert_eq!(
            [interior[0], interior[1], interior[2]],
            [0, 0, 0],
            "interior should be solid pen color: {interior:?}"
        );
        let outside = px(c, 100, 100);
        assert_eq!(
            [outside[0], outside[1], outside[2]],
            [255, 255, 255],
            "outside should stay clear: {outside:?}"
        );
    }

    #[test]
    fn fullpolygon_accepts_a_trailing_color() {
        let (lua, pages) = lua_with_text(120, 120);
        lua.load("pen('black')\nfullpolygon(20, 20, 100, 20, 20, 100, 'red')")
            .exec()
            .expect("colored fullpolygon");
        let pages = pages.borrow();
        let p = px(pages.current_ref(), 45, 40);
        assert!(dominates(p, 0, 60), "expected red fill: {p:?}");
    }

    #[test]
    fn fullpolygon_validates_points_and_color() {
        let (lua, _pages) = lua_with_text(20, 20);
        for (script, needle) in [
            ("fullpolygon(1, 2, 3, 4)", "needs at least 3 points"),
            ("fullpolygon(1, 2, 3, 4, 5)", "expected x,y pairs"),
            (
                "fullpolygon(1, 2, 'oops', 4, 5, 6)",
                "argument 3 (x2) must be a number",
            ),
            (
                "fullpolygon(1, 2, 3, 4, 5, 6, 'blurple')",
                "unknown color 'blurple'",
            ),
        ] {
            let error = lua.load(script).exec().expect_err(script).to_string();
            assert!(error.contains(needle), "{script}: {error}");
        }
    }

    #[test]
    fn smoke_example_exercises_every_feature() {
        let (lua, pages, _input) = lua_with_input(1600, 1200);
        let source = include_str!("../examples/smoke.crayon");
        let lua_src = transpile_crayon(source);
        let env =
            install_crayon_sandbox(&lua, crate::lang_spec::DEFAULT_API_VERSION).expect("sandbox");
        let function = lua
            .load(&lua_src)
            .set_name("smoke.lua")
            .set_environment(env)
            .into_function()
            .expect("smoke.crayon transpiles to valid Lua");
        let thread = lua.create_thread(function).expect("thread");

        // Run to completion, tolerating the bounded flip loop's yields.
        let mut frames = 0;
        while thread.status() == mlua::ThreadStatus::Resumable {
            thread
                .resume::<()>(())
                .expect("smoke.crayon runs without errors");
            frames += 1;
            assert!(frames < 100, "smoke.crayon did not finish");
        }
        assert_eq!(thread.status(), mlua::ThreadStatus::Finished);

        let pages = pages.borrow();
        let c = pages.current_ref();
        let sky = px(c, 5, 5);
        assert_eq!(
            [sky[0], sky[1], sky[2]],
            [135, 206, 250],
            "clear lightskyblue should paint the sky"
        );
        let brick = px(c, 300, 300);
        assert!(
            brick[0] > 120 && brick[1] < 90 && brick[2] < 90,
            "the firebrick block should be inked: {brick:?}"
        );
        let lime = px(c, 900, 900);
        assert!(
            lime[0] < 170 && lime[1] > 120 && lime[2] < 170,
            "the limegreen block should be inked: {lime:?}"
        );
    }

    #[test]
    fn nibbles_example_runs_a_few_frames() {
        let (lua, _pages, input) = lua_with_input(640, 480);
        let src = include_str!("../examples/games/nibbles.lua");
        let function = lua
            .load(src)
            .set_name("nibbles.lua")
            .into_function()
            .expect("nibbles.lua compiles");
        let thread = lua.create_thread(function).expect("nibbles thread");
        thread.resume::<()>(()).expect("nibbles renders its title");
        input.press_key("enter");
        thread.resume::<()>(()).expect("nibbles starts the game");
        input.clear_edges();
        for _ in 0..8 {
            thread
                .resume::<()>(())
                .expect("nibbles renders an animated frame");
        }
        assert_eq!(thread.status(), mlua::ThreadStatus::Resumable);
    }

    #[test]
    fn paint_example_runs_a_few_frames() {
        let (lua, _pages, _input) = lua_with_input(800, 600);
        let src = include_str!("../examples/games/paint.lua");
        let function = lua
            .load(src)
            .set_name("paint.lua")
            .into_function()
            .expect("paint.lua compiles");
        let thread = lua.create_thread(function).expect("paint thread");
        for _ in 0..5 {
            thread.resume::<()>(()).expect("paint renders a frame");
        }
        assert_eq!(thread.status(), mlua::ThreadStatus::Resumable);
    }

    #[test]
    fn trail_example_renders_a_frame() {
        let games = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/games");
        let (lua, _pages, input) = lua_with_input_in(900, 650, Some(games));

        // Native menus must be built on the main thread; the headless test
        // cannot. trail guards with `type(menu) ~= "table"`.
        lua.globals()
            .set("menu", Value::Nil)
            .expect("hide the menu API");

        // The script directory makes its music.load("trail.mid") valid; whether
        // an output device exists is environment-dependent, so only assert that
        // the frame loop runs.
        let function = lua
            .load(include_str!("../examples/games/trail.lua"))
            .set_name("trail.lua")
            .into_function()
            .expect("trail.lua compiles");
        let thread = lua.create_thread(function).expect("trail thread");
        for _ in 0..3 {
            thread.resume::<()>(()).expect("trail renders a frame");
            input.clear_edges();
        }
        assert_eq!(thread.status(), mlua::ThreadStatus::Resumable);
    }

    #[test]
    fn emoji_example_renders_a_frame() {
        let games = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/games");
        let (lua, _pages, input) = lua_with_input_in(900, 650, Some(games));

        let function = lua
            .load(include_str!("../examples/games/Emoji.lua"))
            .set_name("Emoji.lua")
            .into_function()
            .expect("Emoji.lua compiles");
        let thread = lua.create_thread(function).expect("emoji thread");
        for _ in 0..3 {
            thread.resume::<()>(()).expect("Emoji.lua renders a frame");
            input.clear_edges();
        }
        assert_eq!(thread.status(), mlua::ThreadStatus::Resumable);
    }

    #[test]
    fn gorilla_example_compiles() {
        let lua = mlua::Lua::new();
        let src = include_str!("../examples/games/gorilla.lua");
        // This game builds native menus at startup, which requires the main
        // thread, so it can only be syntax-checked headlessly (not run).
        lua.load(src)
            .set_name("gorilla.lua")
            .into_function()
            .expect("gorilla.lua compiles");
    }

    #[test]
    fn tutorial_example_renders_a_frame() {
        let (lua, _pages, _input) = lua_with_input(160, 90);
        let source = include_str!("../examples/crapp/tutorial-en/tutorial.en.crayon");
        let lua_src = crate::crayon_lang::transpile_project(
            source,
            crate::i18n::LocaleRegistry::embedded(),
            2,
            &[],
        )
        .expect("tutorial transpiles")
        .lua;
        let env = install_crayon_sandbox(&lua, 2).expect("sandbox");
        let function = lua
            .load(&lua_src)
            .set_name("tutorial.lua")
            .set_environment(env)
            .into_function()
            .expect("tutorial.crayon transpiles to valid Lua");
        let thread = lua.create_thread(function).expect("tutorial thread");
        thread
            .resume::<()>(())
            .expect("tutorial.crayon renders one frame");
        assert_eq!(thread.status(), mlua::ThreadStatus::Resumable);
    }

    #[test]
    fn clear_accepts_an_optional_color() {
        let (lua, pages) = lua_with_text(24, 16);
        lua.load("clear('red')").exec().expect("colored clear");
        let p = px(pages.borrow().current_ref(), 4, 4);
        assert_eq!([p[0], p[1], p[2]], [255, 0, 0]);
        let error = lua
            .load("clear('blurple')")
            .exec()
            .expect_err("bad color")
            .to_string();
        assert!(error.contains("clear: unknown color 'blurple'"), "{error}");
    }

    #[test]
    fn huge_filled_circle_is_clipped_to_the_canvas() {
        let (lua, pages) = lua_with_text(20, 20);
        // Used to iterate ~4e18 pixels; now only the visible bounding box.
        lua.load("fullcircle(10, 10, 1e9)")
            .exec()
            .expect("clipped fullcircle");
        assert!(has_ink(&pages), "a huge circle should cover the canvas");
    }

    #[test]
    fn text_attributes_options_can_reenter_without_panicking() {
        let (lua, pages) = lua_with_text(40, 40);
        lua.load(
            r#"
            local t = setmetatable({}, { __index = function(_, key)
                if key == "size" then clear() end
                return nil
            end })
            text.attributes(t)
            "#,
        )
        .exec()
        .expect("re-entrant options must not panic");
        assert_eq!(pages.borrow().current_ref().width, 40);
    }

    #[test]
    fn invalid_colors_are_lua_errors() {
        let table = crate::colors::ColorTable::parse("255 0 0 red\n").unwrap();
        assert_eq!(resolve_color(&table, "red", "pen").unwrap(), [255, 0, 0]);
        assert_eq!(resolve_color(&table, "#f00", "pen").unwrap(), [255, 0, 0]);
        let e = resolve_color(&table, "nope", "pen")
            .unwrap_err()
            .to_string();
        assert!(e.contains("pen: unknown color 'nope'"), "{e}");
        assert!(e.contains("X11 name"), "{e}");
        let e = resolve_color(&table, "#ff", "pen").unwrap_err().to_string();
        assert!(e.contains("pen: invalid hex color '#ff'"), "{e}");
        assert!(e.contains("#RGB or #RRGGBB"), "{e}");
    }

    #[test]
    fn fill_rect_fills_and_clips_negative_origin() {
        let mut c = CrayonCanvas::new(4, 3);
        c.fill_rect(-1, -1, 3, 2, [1, 2, 3]);
        for y in 0..3 {
            for x in 0..4 {
                let expected = if x < 2 && y == 0 {
                    [1, 2, 3, 255]
                } else {
                    [255, 255, 255, 255]
                };
                assert_eq!(px(&c, x, y), expected, "pixel {x},{y}");
            }
        }
    }

    #[test]
    fn fill_rect_clips_to_canvas_edges() {
        let mut c = CrayonCanvas::new(5, 2);
        c.fill_rect(3, 1, 10, 10, [9, 8, 7]);
        for x in 0..5 {
            let expected = if x >= 3 {
                [9, 8, 7, 255]
            } else {
                [255, 255, 255, 255]
            };
            assert_eq!(px(&c, x, 0), [255, 255, 255, 255], "row 0 is untouched");
            assert_eq!(px(&c, x, 1), expected, "pixel {x},1");
        }
    }

    #[test]
    fn fill_rect_ignores_empty_area() {
        let mut c = CrayonCanvas::new(3, 3);
        c.fill_rect(0, 0, 0, 3, [1, 1, 1]);
        c.fill_rect(0, 0, 3, -1, [1, 1, 1]);
        c.fill_rect(9, 9, 4, 4, [1, 1, 1]);
        assert!(c.pixels.iter().all(|&v| v == 255));
    }

    fn lua_with_text(w: u32, h: u32) -> (Lua, Rc<RefCell<PageManager>>) {
        let (lua, pages, _input) = lua_with_input(w, h);
        (lua, pages)
    }

    fn lua_with_input(
        w: u32,
        h: u32,
    ) -> (Lua, Rc<RefCell<PageManager>>, Rc<crate::input::InputState>) {
        lua_with_input_in(w, h, None)
    }

    fn lua_with_input_in(
        w: u32,
        h: u32,
        script_dir: Option<PathBuf>,
    ) -> (Lua, Rc<RefCell<PageManager>>, Rc<crate::input::InputState>) {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, pages, input, _, _, _, _) = lua_with_input_in_locale(w, h, script_dir, ui);
        (lua, pages, input)
    }

    #[allow(clippy::type_complexity)] // the extra handles are what the tests mutate
    fn lua_with_input_in_locale(
        w: u32,
        h: u32,
        script_dir: Option<PathBuf>,
        ui: Rc<RefCell<String>>,
    ) -> (
        Lua,
        Rc<RefCell<PageManager>>,
        Rc<crate::input::InputState>,
        Rc<RefCell<String>>,
        Rc<crate::cursor::CursorState>,
        Rc<crate::clock::RunClock>,
        Rc<RefCell<crate::timers::TimerStore>>,
    ) {
        let lua = Lua::new();
        let pages = Rc::new(RefCell::new(PageManager::new(w, h)));
        let pacing = Rc::new(PacingState::new());
        let clock = Rc::new(crate::clock::RunClock::new());
        let timers = Rc::new(RefCell::new(crate::timers::TimerStore::new()));
        let input = Rc::new(crate::input::InputState::new(w, h));
        let cursor = Rc::new(crate::cursor::CursorState::new());
        let pending_reset = Rc::new(RefCell::new(None));
        let audio = Rc::new(AudioEngine::new_with_output(None));
        let menu = Rc::new(RefCell::new(MenuManager::new(None, 0)));
        let settings = Rc::new(RefCell::new(crate::settings::SettingsStore::memory()));
        let script_dir_value = Rc::new(RefCell::new(script_dir));
        let images = Rc::new(RefCell::new(crate::image_cache::ImageCache::new(0, None)));
        let project_root = Rc::new(RefCell::new(None));
        let image_api_allowed = Rc::new(std::cell::Cell::new(true));
        let image_context = crate::image_cache::ImageApiContext {
            cache: images,
            project_root,
            allowed: image_api_allowed,
        };
        let output = crate::output::Output::windowed();
        install_lua_api(
            &lua,
            pages.clone(),
            pacing,
            clock.clone(),
            timers.clone(),
            input.clone(),
            cursor.clone(),
            pending_reset,
            audio,
            menu,
            settings,
            script_dir_value,
            image_context,
            ui.clone(),
            output,
        )
        .expect("install lua api");
        (lua, pages, input, ui, cursor, clock, timers)
    }

    #[test]
    fn language_returns_the_live_ui_locale_code() {
        let ui = Rc::new(RefCell::new("fr".to_string()));
        let (lua, _pages, _input, ui, _cursor, _, _) = lua_with_input_in_locale(40, 40, None, ui);
        let env = install_crayon_sandbox(&lua, 2).expect("sandbox");
        let code: String = lua
            .load("return language()")
            .set_environment(env.clone())
            .eval()
            .expect("language");
        assert_eq!(code, "fr");

        // The shared cell is what State::set_ui_locale updates at runtime.
        *ui.borrow_mut() = "de".to_string();
        let code: String = lua
            .load("return language()")
            .set_environment(env)
            .eval()
            .expect("language");
        assert_eq!(code, "de");
    }

    #[test]
    fn language_is_available_only_from_version_two() {
        let ui = Rc::new(RefCell::new("es".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _, _) = lua_with_input_in_locale(40, 40, None, ui);
        let v2 = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        let code: String = lua
            .load("return language()")
            .set_environment(v2)
            .eval()
            .expect("v2 language");
        assert_eq!(code, "es");

        let v1 = install_crayon_sandbox(&lua, 1).expect("v1 sandbox");
        let value: Value = lua
            .load("return language")
            .set_environment(v1)
            .eval()
            .expect("v1 lookup");
        assert!(matches!(value, Value::Nil), "{value:?}");
    }

    #[test]
    fn lua_proxy_exposes_language_only_from_version_two() {
        let ui = Rc::new(RefCell::new("it".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _, _) = lua_with_input_in_locale(40, 40, None, ui);
        let v2 = install_lua_proxy(&lua, 2).expect("v2 proxy");
        let code: String = lua
            .load("return language()")
            .set_environment(v2)
            .eval()
            .expect("v2 proxy language");
        assert_eq!(code, "it");

        let v1 = install_lua_proxy(&lua, 1).expect("v1 proxy");
        let value: Value = lua
            .load("return language")
            .set_environment(v1)
            .eval()
            .expect("v1 lookup");
        assert!(matches!(value, Value::Nil), "{value:?}");

        // Renamed names still raise the migration error in every version.
        let v1 = install_lua_proxy(&lua, 1).expect("v1 proxy");
        let error = lua
            .load("flood_fill()")
            .set_environment(v1)
            .exec()
            .expect_err("removed name stub");
        assert!(error.to_string().contains("renamed"), "{error}");
    }

    #[test]
    fn cursor_is_available_only_from_version_two() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _, _) = lua_with_input_in_locale(40, 40, None, ui);

        let v2 = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        let value: Value = lua
            .load("return cursor")
            .set_environment(v2)
            .eval()
            .expect("v2 lookup");
        assert!(matches!(value, Value::Function(_)), "{value:?}");

        let v1 = install_crayon_sandbox(&lua, 1).expect("v1 sandbox");
        let value: Value = lua
            .load("return cursor")
            .set_environment(v1)
            .eval()
            .expect("v1 lookup");
        assert!(matches!(value, Value::Nil), "{value:?}");

        let v2 = install_lua_proxy(&lua, 2).expect("v2 proxy");
        let value: Value = lua
            .load("return cursor")
            .set_environment(v2)
            .eval()
            .expect("v2 proxy lookup");
        assert!(matches!(value, Value::Function(_)), "{value:?}");

        let v1 = install_lua_proxy(&lua, 1).expect("v1 proxy");
        let value: Value = lua
            .load("return cursor")
            .set_environment(v1)
            .eval()
            .expect("v1 proxy lookup");
        assert!(matches!(value, Value::Nil), "{value:?}");
    }

    #[test]
    fn cursor_sets_and_resets_the_shared_state() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, cursor, _, _) = lua_with_input_in_locale(40, 40, None, ui);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");

        lua.load("cursor('pointer')")
            .set_environment(env.clone())
            .exec()
            .expect("pointer");
        assert_eq!(cursor.want(), crate::cursor::MouseCursor::Pointer);

        lua.load("cursor('none')")
            .set_environment(env.clone())
            .exec()
            .expect("none");
        assert_eq!(cursor.want(), crate::cursor::MouseCursor::Hidden);
        assert!(!cursor.want().visible());

        lua.load("cursor()")
            .set_environment(env.clone())
            .exec()
            .expect("reset");
        assert_eq!(cursor.want(), crate::cursor::MouseCursor::Default);

        lua.load("cursor('text'); cursor(nil)")
            .set_environment(env)
            .exec()
            .expect("nil reset");
        assert_eq!(cursor.want(), crate::cursor::MouseCursor::Default);
    }

    #[test]
    fn cursor_reports_unknown_names() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _, _) = lua_with_input_in_locale(40, 40, None, ui);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        let error = lua
            .load("cursor('blurple')")
            .set_environment(env)
            .exec()
            .expect_err("unknown cursor");
        let message = error.to_string();
        assert!(message.contains("cursor"), "{message}");
        assert!(message.contains("unknown cursor"), "{message}");
        assert!(message.contains("blurple"), "{message}");
    }

    #[test]
    fn french_cursor_error_is_localized() {
        let ui = Rc::new(RefCell::new("fr".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _, _) = lua_with_input_in_locale(40, 40, None, ui);
        let french = crate::i18n::LocaleRegistry::embedded()
            .resolve("fr")
            .expect("french");
        let _guard = crate::i18n::enter_script(french, crate::i18n::ScriptKind::Crayon, 2);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        let error = lua
            .load("cursor('blurple')")
            .set_environment(env)
            .exec()
            .expect_err("unknown cursor");
        let message = error.to_string();
        assert!(message.contains("curseur inconnu"), "{message}");
        assert!(message.contains("blurple"), "{message}");
    }

    fn has_color(pages: &Rc<RefCell<PageManager>>, predicate: impl Fn([u8; 4]) -> bool) -> bool {
        pages
            .borrow()
            .current_ref()
            .pixels
            .chunks_exact(4)
            .any(|p| predicate([p[0], p[1], p[2], p[3]]))
    }

    fn has_ink(pages: &Rc<RefCell<PageManager>>) -> bool {
        has_color(pages, |p| p[0] != 255 || p[1] != 255 || p[2] != 255)
    }

    /// True when one channel clearly dominates the other two.
    fn dominates(p: [u8; 4], channel: usize, margin: i32) -> bool {
        let value = p[channel] as i32;
        (0..3)
            .filter(|&i| i != channel)
            .all(|i| value > p[i] as i32 + margin)
    }

    #[test]
    fn outline_commands_accept_an_optional_color() {
        for (script, x, y) in [
            ("line(20, 100, 180, 100, 'red')", 100, 100),
            ("blot(100, 100, 'red')", 100, 100),
            ("circle(100, 100, 60, 'red')", 160, 100),
            ("arc(100, 100, 60, 0, 180, 'red')", 100, 160),
            ("rectangle(40, 40, 120, 120, 'red')", 100, 40),
            ("polygon(40, 40, 160, 40, 100, 160, 'red')", 100, 40),
        ] {
            let (lua, pages) = lua_with_text(200, 200);
            lua.load(&format!("pen('black', 4)\nclear()\n{script}"))
                .exec()
                .expect(script);
            let pages = pages.borrow();
            let p = px(pages.current_ref(), x, y);
            assert!(dominates(p, 0, 20), "{script}: {p:?}");
        }
    }

    #[test]
    fn drawing_commands_fall_back_to_the_pen_color() {
        for (script, x, y) in [
            ("line(20, 100, 180, 100)", 100, 100),
            ("blot(100, 100)", 100, 100),
            ("circle(100, 100, 60)", 160, 100),
            ("arc(100, 100, 60, 0, 180)", 100, 160),
            ("rectangle(40, 40, 120, 120)", 100, 40),
            ("polygon(40, 40, 160, 40, 100, 160)", 100, 40),
        ] {
            let (lua, pages) = lua_with_text(200, 200);
            lua.load(&format!("pen('blue', 4)\nclear()\n{script}"))
                .exec()
                .expect(script);
            let pages = pages.borrow();
            let p = px(pages.current_ref(), x, y);
            assert!(dominates(p, 2, 20), "{script}: {p:?}");
        }

        let (lua, pages) = lua_with_text(200, 200);
        lua.load("pen('blue')\nfullrectangle(40, 40, 120, 120)")
            .exec()
            .expect("fullrectangle pen color");
        let p = px(pages.borrow().current_ref(), 100, 100);
        assert_eq!([p[0], p[1], p[2]], [0, 0, 255]);
    }

    #[test]
    fn filled_commands_accept_an_optional_color() {
        let (lua, pages) = lua_with_text(200, 200);
        lua.load("pen('black')\nfullrectangle(20, 20, 100, 60, 'red')")
            .exec()
            .expect("colored fullrectangle");
        let p = px(pages.borrow().current_ref(), 70, 50);
        assert_eq!([p[0], p[1], p[2]], [255, 0, 0]);

        let (lua, pages) = lua_with_text(40, 40);
        lua.load("pen('black', 1)\nclear('white')\nfloodfill(10, 10, 'red')")
            .exec()
            .expect("colored floodfill");
        let p = px(pages.borrow().current_ref(), 10, 10);
        assert!(dominates(p, 0, 20), "{p:?}");
    }

    #[test]
    fn drawing_commands_report_invalid_colors() {
        let (lua, _pages) = lua_with_text(40, 40);
        for script in [
            "line(0, 0, 10, 10, 'blurple')",
            "blot(0, 0, 'blurple')",
            "circle(0, 0, 10, 'blurple')",
            "arc(0, 0, 10, 0, 90, 'blurple')",
            "rectangle(0, 0, 10, 10, 'blurple')",
            "polygon(0, 0, 10, 0, 0, 10, 'blurple')",
            "fullrectangle(0, 0, 10, 10, 'blurple')",
            "floodfill(0, 0, 'blurple')",
        ] {
            let error = lua.load(script).exec().expect_err(script).to_string();
            assert!(
                error.contains("unknown color 'blurple'"),
                "{script}: {error}"
            );
        }
    }

    #[test]
    fn ellipse_draws_an_outline() {
        let (lua, pages) = lua_with_text(200, 200);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        lua.load("pen('black', 2)\nellipse(100, 100, 80, 40)")
            .set_environment(env.clone())
            .exec()
            .expect("ellipse");

        let page_ref = pages.borrow();
        let c = page_ref.current_ref();
        let inked = |x, y| {
            let p = px(c, x, y);
            p[0] != 255 || p[1] != 255 || p[2] != 255
        };
        assert!(inked(180, 100), "right extreme");
        assert!(inked(20, 100), "left extreme");
        assert!(inked(100, 60), "top extreme");
        assert!(inked(100, 140), "bottom extreme");
        assert!(!inked(100, 100), "ellipse is an outline, not a fill");
        drop(page_ref);

        lua.load("clear()\npen('black', 2)\nellipse(100, 100, 80, 40, 'red')")
            .set_environment(env)
            .exec()
            .expect("colored ellipse");
        let p = px(pages.borrow().current_ref(), 180, 100);
        assert!(dominates(p, 0, 20), "{p:?}");
    }

    #[test]
    fn fullellipse_fills_the_interior() {
        let (lua, pages) = lua_with_text(200, 200);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        lua.load("pen('black', 2)\nfullellipse(100, 100, 60, 30, 'red')")
            .set_environment(env.clone())
            .exec()
            .expect("fullellipse");

        let page_ref = pages.borrow();
        let c = page_ref.current_ref();
        assert!(dominates(px(c, 100, 100), 0, 20), "center should be red");
        assert!(dominates(px(c, 130, 100), 0, 20), "interior should be red");
        let outside = px(c, 170, 140);
        assert_eq!(
            [outside[0], outside[1], outside[2]],
            [255, 255, 255],
            "outside should stay clear: {outside:?}"
        );
        drop(page_ref);

        lua.load("clear()\npen('blue', 2)\nfullellipse(100, 100, 60, 30)")
            .set_environment(env)
            .exec()
            .expect("fullellipse pen color");
        let p = px(pages.borrow().current_ref(), 100, 100);
        assert!(dominates(p, 2, 20), "{p:?}");
    }

    #[test]
    fn ellipse_handles_degenerate_and_huge_radii() {
        let (lua, pages) = lua_with_text(200, 200);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        let inked = |x, y| {
            let pages = pages.borrow();
            let p = px(pages.current_ref(), x, y);
            p[0] != 255 || p[1] != 255 || p[2] != 255
        };

        lua.load("pen('black', 2)\nellipse(100, 100, 0, 40)")
            .set_environment(env.clone())
            .exec()
            .expect("zero rx");
        assert!(inked(100, 60) && inked(100, 140));
        assert!(!inked(60, 100));

        lua.load("clear()\nellipse(100, 100, 80, 0)")
            .set_environment(env.clone())
            .exec()
            .expect("zero ry");
        assert!(inked(20, 100) && inked(180, 100));
        assert!(!inked(100, 60));

        lua.load("clear()\nellipse(100, 100, 0, 0)")
            .set_environment(env.clone())
            .exec()
            .expect("zero radii");
        assert!(inked(100, 100));

        lua.load("clear()\nellipse(100, 100, -80, -40)")
            .set_environment(env.clone())
            .exec()
            .expect("negative radii");
        assert!(inked(180, 100) && inked(100, 60));

        lua.load("clear()\nfullellipse(100, 100, 0, 40, 'red')")
            .set_environment(env.clone())
            .exec()
            .expect("filled zero rx");
        let p = px(pages.borrow().current_ref(), 100, 60);
        assert!(dominates(p, 0, 20), "{p:?}");

        lua.load("clear()\nfullellipse(100, 100, 80, 0, 'red')")
            .set_environment(env.clone())
            .exec()
            .expect("filled zero ry");
        let p = px(pages.borrow().current_ref(), 20, 100);
        assert!(dominates(p, 0, 20), "{p:?}");

        lua.load("clear()\nellipse(100, 100, 1e9, 50)")
            .set_environment(env.clone())
            .exec()
            .expect("huge outline");
        assert!(has_ink(&pages));
        lua.load("clear()\nfullellipse(100, 100, 1e9, 50, 'red')")
            .set_environment(env.clone())
            .exec()
            .expect("huge filled");
        assert!(has_color(&pages, |p| dominates(p, 0, 20)));
        lua.load("clear()\nellipse(100, 100, 1e9, 1e9)")
            .set_environment(env)
            .exec()
            .expect("huge both radii");
    }

    #[test]
    fn ellipse_commands_are_version_two_only() {
        let (lua, _pages) = lua_with_text(40, 40);

        let v2 = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        let present: (Value, Value, Value, Value) = lua
            .load("return ellipse, fullellipse, oval, fulloval")
            .set_environment(v2.clone())
            .eval()
            .expect("v2 ellipse names");
        for value in [&present.0, &present.1, &present.2, &present.3] {
            assert!(matches!(value, Value::Function(_)), "{value:?}");
        }
        let same: (bool, bool) = lua
            .load("return oval == ellipse, fulloval == fullellipse")
            .set_environment(v2)
            .eval()
            .expect("aliases");
        assert!(same.0 && same.1);

        for env in [
            install_crayon_sandbox(&lua, 1).expect("v1 sandbox"),
            install_lua_proxy(&lua, 1).expect("v1 proxy"),
        ] {
            let missing: (Value, Value, Value, Value) = lua
                .load("return ellipse, fullellipse, oval, fulloval")
                .set_environment(env)
                .eval()
                .expect("v1 names");
            for value in [&missing.0, &missing.1, &missing.2, &missing.3] {
                assert!(matches!(value, Value::Nil), "{value:?}");
            }
        }
    }

    #[test]
    fn ellipse_commands_validate_arguments() {
        let (lua, _pages) = lua_with_text(40, 40);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        for (script, needle) in [
            ("fullellipse(1, 2, 3)", "argument 4 (ry) is missing"),
            (
                "fullellipse(1, 2, 1e10, 3)",
                "must be a finite number between -1e9 and 1e9",
            ),
            (
                "fullellipse(1, 2, 3, 4, 'blurple')",
                "unknown color 'blurple'",
            ),
            ("ellipse(1, 2, 3, 4, 'blurple')", "unknown color 'blurple'"),
        ] {
            let error = lua
                .load(script)
                .set_environment(env.clone())
                .exec()
                .expect_err(script)
                .to_string();
            assert!(error.contains(needle), "{script}: {error}");
        }
    }

    #[test]
    fn drawtext_disambiguates_style_and_color() {
        let (lua, pages) = lua_with_text(500, 240);

        // "black" is a style keyword, so the color inherits the blue pen.
        lua.load("pen('blue')\nclear()\ndrawtext('X', 'black')")
            .exec()
            .unwrap();
        assert!(
            has_color(&pages, |p| dominates(p, 2, 30)),
            "style keyword should inherit the blue pen color"
        );

        lua.load("clear()\ndrawtext('X', 'red')").exec().unwrap();
        assert!(
            has_color(&pages, |p| dominates(p, 0, 30)),
            "a non-style second argument should be treated as a color"
        );

        lua.load("clear()\ndrawtext('X', '#00ff00')")
            .exec()
            .unwrap();
        assert!(
            has_color(&pages, |p| dominates(p, 1, 30)),
            "hex color should apply"
        );

        lua.load("clear()\ndrawtext('X', { weight = 800 }, '#0000ff')")
            .exec()
            .unwrap();
        assert!(
            has_color(&pages, |p| dominates(p, 2, 30)),
            "table attributes plus explicit color should apply"
        );
    }

    #[test]
    fn text_draws_color_emoji_in_scripts() {
        let (lua, pages) = lua_with_text(400, 200);
        lua.load("text.attributes{ size = 32 }\nclear()\ntext.draw('😀', 20, 20)")
            .exec()
            .unwrap();
        assert!(
            has_color(&pages, |p| {
                let max = p[0].max(p[1]).max(p[2]);
                let min = p[0].min(p[1]).min(p[2]);
                max - min > 40
            }),
            "emoji should draw in its own colors"
        );
    }

    #[test]
    fn emoji_measure_matches_cursor_advance() {
        let (lua, _pages) = lua_with_text(400, 200);
        lua.load(
            r#"
                text.attributes{ size = 32 }
                local w = text.measure("👨‍👩‍👧‍👦")
                text.at(20, 20)
                text.print("👨‍👩‍👧‍👦")
                local x = text.pos()
                assert(math.abs(x - (20 + w)) < 0.5, x .. " vs " .. w)
            "#,
        )
        .exec()
        .unwrap();
    }

    #[test]
    fn text_draws_and_measures_cjk() {
        let (lua, pages) = lua_with_text(600, 240);
        lua.load(
            r#"
                text.attributes{ size = 28 }
                assert(text.measure("中文") > text.measure("MM"),
                       "CJK should be wider than monospace")
                text.at(20, 20)
                text.print("你好 こんにちは 안녕하세요")
                local x = text.pos()
                assert(math.abs(x - (20 + text.measure("你好 こんにちは 안녕하세요"))) < 0.5,
                       x)
            "#,
        )
        .exec()
        .unwrap();
        assert!(has_ink(&pages), "CJK text should draw ink");
    }

    #[test]
    fn text_namespace_cursor_measure_and_attributes() {
        let (lua, pages) = lua_with_text(600, 300);
        let script = r#"
            text.attributes{ size = 28, weight = 700, underline = true }
            local w, h = text.measure("Hello")
            assert(w > 0 and h > 0)
            local base_h = h
            text.at(60, 80)
            local x0, y0 = text.pos()
            assert(x0 == 60 and y0 == 80)
            text.println("Hello")
            local x1, y1 = text.pos()
            assert(x1 == 60 and y1 > 80)
            text.draw("HUD", 100, 180)
            local x2, y2 = text.pos()
            assert(x2 == x1 and y2 == y1)
            text.newline(2)
            local x3, y3 = text.pos()
            assert(x3 == 60 and y3 > y1)
            clear()
            local x4, y4 = text.pos()
            assert(x4 == 16 and y4 == 16)
            local _, h2 = text.measure("Hello")
            assert(math.abs(h2 - base_h) < 0.01)
            text.reset()
            local _, h3 = text.measure("Hello")
            assert(h3 < h2)
            drawtext("after reset")
            local x5, y5 = text.pos()
            assert(x5 == 16 and y5 > 16)
        "#;
        lua.load(script).exec().unwrap();
        assert!(has_ink(&pages), "expected text ink on the canvas");
    }

    #[test]
    fn text_color_persists_until_reset() {
        let (lua, pages) = lua_with_text(400, 200);
        lua.load("text.attributes{ color = 'red' }\nclear()\ntext.print('X')")
            .exec()
            .unwrap();
        assert!(
            has_color(&pages, |p| dominates(p, 0, 30)),
            "persistent text color should apply"
        );
        lua.load("text.reset()\npen('blue')\nclear()\ntext.print('X')")
            .exec()
            .unwrap();
        assert!(
            has_color(&pages, |p| dominates(p, 2, 30)),
            "reset should restore pen-color inheritance"
        );
    }

    #[test]
    fn window_screen_and_mouse_windows_are_exposed() {
        let (lua, _pages) = lua_with_text(320, 240);
        let script = r#"
            assert(window.width() == 320, "window.width")
            assert(window.height() == 240, "window.height")
            assert(math.abs(window.scale() - 1.0) < 1e-9, "window.scale")
            assert(window.focused() == true, "window.focused")

            local sx, sy = screen.width(), screen.height()
            assert(type(sx) == "number" and type(sy) == "number", "screen size")

            local mx, my = mouse()
            assert(type(mx) == "number" and type(my) == "number", "mouse()")
            local wx, wy = mouse.window()
            assert(wx == 0 and wy == 0, "mouse.window()")
        "#;
        lua.load(script).exec().unwrap();
    }

    #[test]
    fn settings_get_set_list_and_delete() {
        let (lua, _pages) = lua_with_text(100, 100);
        let script = r#"
            assert(#setting() == 0, "fresh settings should be empty")
            assert(setting("missing") == nil)

            setting("volume", 0.7)
            setting("grid", true)
            setting("name", "crayon")
            setting("cfg", { volume = 0.5, tags = { "a", "b" }, on = true })

            local keys = setting()
            table.sort(keys)
            assert(#keys == 4, #keys)
            assert(keys[1] == "cfg" and keys[2] == "grid"
               and keys[3] == "name" and keys[4] == "volume", table.concat(keys, ","))

            assert(setting("volume") == 0.7)
            local cfg = setting("cfg")
            assert(cfg.volume == 0.5 and cfg.tags[1] == "a"
               and cfg.tags[2] == "b" and cfg.on == true)

            setting("volume", nil)
            assert(setting("volume") == nil)

            local ok, err = pcall(setting, "bad", function() end)
            assert(not ok, "function values must be rejected")
            assert(tostring(err):find("setting: values must be", 1, true), tostring(err))

            local cycle = {}
            cycle.self = cycle
            local ok2, err2 = pcall(setting, "cycle", cycle)
            assert(not ok2, "cyclic tables must be rejected")
            assert(tostring(err2):find("cycles", 1, true), tostring(err2))
        "#;
        lua.load(script).exec().unwrap();
    }

    #[test]
    fn menu_handles_must_be_positive_integers() {
        assert_eq!(menu_handle("menu.item", &Value::Integer(3)).unwrap(), 3);
        assert_eq!(menu_handle("menu.item", &Value::Number(7.0)).unwrap(), 7);
        assert!(menu_handle("menu.item", &Value::Integer(0)).is_err());
        assert!(menu_handle("menu.item", &Value::Number(1.5)).is_err());
        assert!(menu_handle("menu.item", &Value::Boolean(true)).is_err());
    }

    #[test]
    fn menu_accelerator_parsing_accepts_common_forms() {
        assert!(parse_accelerator_text("Ctrl+S").is_ok());
        assert!(parse_accelerator_text("Shift+Alt+K").is_ok());
        assert!(parse_accelerator_text("CmdOrCtrl+Q").is_ok());
        assert!(parse_accelerator_text("not+a+key").is_err());
    }

    #[test]
    fn api_errors_name_the_function_and_option() {
        let (lua, _pages) = lua_with_text(100, 100);
        let script = r#"
            local ok, err = pcall(music.loop, "yes")
            assert(not ok, "music.loop accepted a string")
            assert(tostring(err):find("music.loop: argument 1 (enabled) must be a boolean", 1, true),
                   tostring(err))

            local ok2, err2 = pcall(text.attributes, { italic = 1 })
            assert(not ok2, "text.attributes accepted a number for italic")
            assert(tostring(err2):find("text.attributes: option 'italic' must be a boolean", 1, true),
                   tostring(err2))

            local ok3, err3 = pcall(sound.play, 1, { volume = "loud" })
            assert(not ok3, "sound.play accepted a string volume")
            assert(tostring(err3):find("sound.play: option 'volume' must be a number", 1, true),
                   tostring(err3))

            local ok4, err4 = pcall(fullcircle, 1, 2)
            assert(not ok4, "fullcircle accepted a missing radius")
            assert(tostring(err4):find("fullcircle: argument 3 (r) is missing", 1, true),
                   tostring(err4))

            local ok5, err5 = pcall(playnote, -1)
            assert(not ok5, "playnote accepted a negative frequency")
            assert(tostring(err5):find("playnote: frequency must be greater than 0", 1, true),
                   tostring(err5))

            local ok6, err6 = pcall(playnote, "loud")
            assert(not ok6, "playnote accepted an unknown note")
            assert(tostring(err6):find("playnote: unknown note 'loud'", 1, true),
                   tostring(err6))

            local ok7, err7 = pcall(playnote, "C4", 0.1, "loud")
            assert(not ok7, "playnote accepted a string volume")
            assert(tostring(err7):find("playnote: argument 3 (volume) must be a number", 1, true),
                   tostring(err7))
        "#;
        lua.load(script).exec().unwrap();
    }

    #[test]
    fn playnote_envelope_is_version_two_only() {
        let (lua, _pages) = lua_with_text(20, 20);

        // The default context is API version 1.
        let error = lua
            .load("playnote('C4', 0.5, 1, 0.1)")
            .exec()
            .expect_err("v1 envelope");
        assert!(
            error.to_string().contains("require API version 2"),
            "{error}"
        );

        let english = crate::i18n::LocaleRegistry::embedded().english();
        let _guard = crate::i18n::enter_script(english, crate::i18n::ScriptKind::Crayon, 2);
        lua.load("playnote('C4', 0.5, 1, 0.05, 0.2)")
            .exec()
            .expect("v2 envelope");
        lua.load("playnote('C4', 0.5, 1, nil, 0.2)")
            .exec()
            .expect("v2 release only");

        let error = lua
            .load("playnote('C4', 0.5, 1, -0.1)")
            .exec()
            .expect_err("negative attack");
        assert!(
            error
                .to_string()
                .contains("envelope attack must be a finite number"),
            "{error}"
        );
    }

    #[test]
    fn menu_operations_reject_unknown_handles() {
        let (lua, _pages) = lua_with_text(100, 100);
        for call in [
            "menu.remove(999)",
            "menu.set_enabled(999, true)",
            "menu.set_checked(999, true)",
            "menu.set_label(999, 'x')",
        ] {
            let script = format!(
                "local ok, err = pcall(function() {call} end)\n\
                 assert(not ok, 'expected failure')\n\
                 assert(tostring(err):find('unknown menu handle 999'), tostring(err))"
            );
            lua.load(&script)
                .exec()
                .unwrap_or_else(|e| panic!("{call}: {e}"));
        }
    }

    #[test]
    fn french_api_errors_and_values_are_localized() {
        let (lua, _pages) = lua_with_text(20, 20);
        let french = crate::i18n::LocaleRegistry::embedded()
            .resolve("fr")
            .expect("french");
        let _guard = crate::i18n::enter_script(
            french,
            crate::i18n::ScriptKind::Crayon,
            crate::lang_spec::DEFAULT_API_VERSION,
        );
        let error = lua
            .load("pen('blurple')")
            .exec()
            .expect_err("unknown color");
        let message = error.to_string();
        assert!(message.contains("crayon"), "{message}");
        assert!(message.contains("couleur inconnue"), "{message}");
        assert!(message.contains("blurple"), "{message}");
    }

    #[test]
    fn french_key_names_and_text_styles_are_accepted() {
        let (lua, _pages, input) = lua_with_input(20, 20);
        let french = crate::i18n::LocaleRegistry::embedded()
            .resolve("fr")
            .expect("french");
        let _guard = crate::i18n::enter_script(
            french,
            crate::i18n::ScriptKind::Crayon,
            crate::lang_spec::DEFAULT_API_VERSION,
        );
        input.press_key("left");
        assert!(input.is_key_down("gauche"));
        assert!(input.is_key_down("left"));
        lua.load("drawtext('bonjour', 'gras')")
            .exec()
            .expect("french style");
    }

    #[test]
    fn french_flat_help_resolves_localized_topics() {
        let french = crate::i18n::LocaleRegistry::embedded()
            .resolve("fr")
            .expect("french");
        let text = crate::help::crayon_help_topic_text_for(&french, "cercle")
            .expect("localized circle topic");
        assert!(text.contains("cercle"), "{text}");
        assert!(crate::help::crayon_help_text_for(&french).contains("DESSIN"));
    }

    fn image_env(
        dir: Option<PathBuf>,
        allowed: bool,
    ) -> (
        Lua,
        Rc<RefCell<PageManager>>,
        crate::image_cache::ImageApiContext,
    ) {
        let lua = Lua::new();
        let pages = Rc::new(RefCell::new(PageManager::new(64, 64)));
        let pacing = Rc::new(PacingState::new());
        let input = Rc::new(crate::input::InputState::new(64, 64));
        let cursor = Rc::new(crate::cursor::CursorState::new());
        let pending_reset = Rc::new(RefCell::new(None));
        let audio = Rc::new(AudioEngine::new_with_output(None));
        let menu = Rc::new(RefCell::new(MenuManager::new(None, 0)));
        let settings = Rc::new(RefCell::new(crate::settings::SettingsStore::memory()));
        let script_dir = Rc::new(RefCell::new(dir.clone()));
        let cache = Rc::new(RefCell::new(crate::image_cache::ImageCache::new(0, None)));
        let context = crate::image_cache::ImageApiContext {
            cache,
            project_root: Rc::new(RefCell::new(dir)),
            allowed: Rc::new(std::cell::Cell::new(allowed)),
        };
        install_lua_api(
            &lua,
            pages.clone(),
            pacing,
            Rc::new(crate::clock::RunClock::new()),
            Rc::new(RefCell::new(crate::timers::TimerStore::new())),
            input,
            cursor,
            pending_reset,
            audio,
            menu,
            settings,
            script_dir,
            context.clone(),
            Rc::new(RefCell::new("en".to_string())),
            crate::output::Output::windowed(),
        )
        .expect("install image api");
        (lua, pages, context)
    }

    #[test]
    fn image_api_is_gated_to_hosted_v2_projects() {
        let (lua, _pages, _context) = image_env(None, false);
        let env = install_lua_proxy(&lua, 2).expect("v2 proxy");
        let error = lua
            .load("image.load('a.png')")
            .set_environment(env.clone())
            .exec()
            .expect_err("loose image call")
            .to_string();
        assert!(error.contains("requires a .crapp project"), "{error}");
        let error = lua
            .load("drawimage('a.png', 0, 0)")
            .set_environment(env)
            .exec()
            .expect_err("loose drawimage")
            .to_string();
        assert!(error.contains("requires a .crapp project"), "{error}");
    }

    #[test]
    fn missing_image_draws_the_error_box() {
        let dir = std::env::temp_dir().join(format!("crayon-lua-image-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (lua, pages, _context) = image_env(Some(dir.clone()), true);
        let env = install_lua_proxy(&lua, 2).expect("v2 proxy");
        lua.load("drawimage('missing.png', 4, 4, 12, 12)")
            .set_environment(env)
            .exec()
            .expect("fallback draw");
        let canvas = pages.borrow();
        let c = canvas.current_ref();
        let index = ((5 * c.width + 8) * 4) as usize;
        assert_eq!(&c.pixels[index..index + 3], &[0, 0, 0]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_then_draw_composites_a_ready_image() {
        let dir =
            std::env::temp_dir().join(format!("crayon-lua-image-ready-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[255, 0, 0, 255]).unwrap();
        }
        std::fs::write(dir.join("red.png"), bytes).unwrap();
        let (lua, pages, context) = image_env(Some(dir.clone()), true);
        let env = install_lua_proxy(&lua, 2).expect("v2 proxy");
        let _: i64 = lua
            .load("return image.load('red.png')")
            .set_environment(env.clone())
            .eval()
            .expect("load");
        let status = |lua: &Lua| -> String {
            lua.load("return image.status(1)")
                .set_environment(env.clone())
                .eval()
                .unwrap()
        };
        assert_eq!(status(&lua), "loading");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while status(&lua) == "loading" && std::time::Instant::now() < deadline {
            context.cache.borrow_mut().poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(status(&lua), "ready");
        let (w, h): (u32, u32) = lua
            .load("local w,h = image.size(1); return w,h")
            .set_environment(env.clone())
            .eval()
            .unwrap();
        assert_eq!((w, h), (1, 1));
        lua.load("image.draw(1, 0, 0)")
            .set_environment(env)
            .exec()
            .expect("draw");
        let canvas = pages.borrow();
        let c = canvas.current_ref();
        assert!(c.pixels[0] > 200 && c.pixels[1] < 80 && c.pixels[2] < 80);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_commands_are_version_gated() {
        let (lua, _pages, _context) = image_env(None, true);
        let v1 = install_crayon_sandbox(&lua, 1).expect("v1");
        assert!(matches!(v1.get::<Value>("drawimage").unwrap(), Value::Nil));
        let v2 = install_crayon_sandbox(&lua, 2).expect("v2");
        assert!(matches!(
            v2.get::<Value>("drawimage").unwrap(),
            Value::Function(_)
        ));
        let proxy1 = install_lua_proxy(&lua, 1).expect("proxy1");
        assert!(matches!(proxy1.get::<Value>("image").unwrap(), Value::Nil));
        let proxy2 = install_lua_proxy(&lua, 2).expect("proxy2");
        assert!(matches!(
            proxy2.get::<Value>("image").unwrap(),
            Value::Table(_)
        ));
    }
    #[test]
    fn crayon_sandbox_exposes_drawimage_in_v2() {
        let dir = std::env::temp_dir().join(format!("crayon-crayon-image-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (lua, _pages, _context) = image_env(Some(dir.clone()), true);
        let env = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
        lua.load("drawimage('missing.png', 0, 0)")
            .set_environment(env)
            .exec()
            .expect("sandbox drawimage");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn time_wait_and_timers_are_version_two_features() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _clock, _timers) =
            lua_with_input_in_locale(40, 40, None, ui);
        for name in ["time", "wait"] {
            let v1 = install_crayon_sandbox(&lua, 1).expect("v1 sandbox");
            assert!(
                matches!(v1.get::<Value>(name).unwrap(), Value::Nil),
                "{name}"
            );
            let v2 = install_crayon_sandbox(&lua, 2).expect("v2 sandbox");
            assert!(
                matches!(v2.get::<Value>(name).unwrap(), Value::Function(_)),
                "{name}"
            );
            let proxy1 = install_lua_proxy(&lua, 1).expect("v1 proxy");
            assert!(
                matches!(proxy1.get::<Value>(name).unwrap(), Value::Nil),
                "{name}"
            );
            let proxy2 = install_lua_proxy(&lua, 2).expect("v2 proxy");
            assert!(
                matches!(proxy2.get::<Value>(name).unwrap(), Value::Function(_)),
                "{name}"
            );
        }
        // The timers namespace is Lua-only: absent from every `.crayon`
        // sandbox, exposed by the version-2 proxy.
        for version in [1, 2] {
            let sandbox = install_crayon_sandbox(&lua, version).expect("sandbox");
            assert!(
                matches!(sandbox.get::<Value>("timers").unwrap(), Value::Nil),
                "sandbox v{version}"
            );
        }
        let proxy1 = install_lua_proxy(&lua, 1).expect("v1 proxy");
        assert!(matches!(proxy1.get::<Value>("timers").unwrap(), Value::Nil));
        let proxy2 = install_lua_proxy(&lua, 2).expect("v2 proxy");
        assert!(matches!(
            proxy2.get::<Value>("timers").unwrap(),
            Value::Table(_)
        ));
    }

    #[test]
    fn time_reports_active_seconds_since_the_run_started() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, clock, _timers) =
            lua_with_input_in_locale(40, 40, None, ui);
        let env = install_crayon_sandbox(&lua, 2).expect("sandbox");
        let start: f64 = lua
            .load("return time()")
            .set_environment(env.clone())
            .eval()
            .expect("time");
        assert_eq!(start, 0.0);

        let base = Instant::now();
        clock.advance(base);
        clock.advance(base + Duration::from_secs_f64(1.25));
        let elapsed: f64 = lua
            .load("return time()")
            .set_environment(env)
            .eval()
            .expect("time");
        assert!((elapsed - 1.25).abs() < 1e-9, "{elapsed}");
    }

    #[test]
    fn wait_suspends_until_active_time_reaches_the_target() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, clock, _timers) =
            lua_with_input_in_locale(40, 40, None, ui);
        let env = install_crayon_sandbox(&lua, 2).expect("sandbox");
        let function = lua
            .load("wait(0.5)\nfinished = true")
            .set_environment(env.clone())
            .into_function()
            .expect("wait chunk");
        let thread = lua.create_thread(function).expect("thread");
        thread.resume::<()>(()).expect("first resume yields");
        assert_eq!(thread.status(), mlua::ThreadStatus::Resumable);
        assert!(!clock.wait_ready());
        assert_eq!(clock.wait_remaining(), Some(Duration::from_secs_f64(0.5)));

        let base = Instant::now();
        clock.advance(base);
        clock.advance(base + Duration::from_secs_f64(0.25));
        assert!(!clock.wait_ready(), "half the wait has not elapsed");
        clock.advance(base + Duration::from_secs_f64(0.5));
        assert!(clock.wait_ready(), "the target is reached");

        clock.clear_wait();
        thread.resume::<()>(()).expect("second resume finishes");
        assert_eq!(thread.status(), mlua::ThreadStatus::Finished);
        let finished: bool = env.get("finished").expect("finished");
        assert!(finished);
    }

    #[test]
    fn wait_rejects_bad_durations_and_callback_contexts() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _clock, _timers) =
            lua_with_input_in_locale(40, 40, None, ui);
        let env = install_crayon_sandbox(&lua, 2).expect("sandbox");
        for script in ["wait(-1)", "wait(0/0)", "wait(1/0)", "wait('soon')"] {
            let error = lua
                .load(script)
                .set_environment(env.clone())
                .exec()
                .expect_err(script)
                .to_string();
            assert!(error.contains("wait"), "{script}: {error}");
        }
        // The main state is where menu and timer callbacks run; yielding there
        // is impossible, so wait() reports the context instead.
        let error = lua
            .load("wait(0.1)")
            .set_environment(env)
            .exec()
            .expect_err("main-state wait")
            .to_string();
        assert!(
            error.contains("wait() can only be used inside a running script"),
            "{error}"
        );
    }

    #[test]
    fn timers_create_control_and_fire_callbacks() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, clock, timers) =
            lua_with_input_in_locale(40, 40, None, ui);
        let env = install_lua_proxy(&lua, 2).expect("v2 proxy");
        lua.load(
            r#"
            fired = 0
            one = timers.after(1.0, function() fired = fired + 1 end)
            tick = timers.every(0.5, function() fired = fired + 10 end,
                                { immediate = true, count = 2 })
            "#,
        )
        .set_environment(env.clone())
        .exec()
        .expect("create timers");

        let one: u64 = lua.globals().get("one").expect("one");
        let tick: u64 = lua.globals().get("tick").expect("tick");
        assert_eq!(timers.borrow().len(), 2);
        assert!(timers.borrow().remaining(clock.active(), one).unwrap() > Duration::ZERO);
        assert_eq!(
            timers.borrow().remaining(clock.active(), tick),
            Some(Duration::ZERO)
        );

        let callback = timers.borrow().function(&lua, one).expect("callback");
        callback.call::<()>(()).expect("callback runs");
        let fired: i64 = lua.globals().get("fired").expect("fired");
        assert_eq!(fired, 1);

        // A one-shot is removed by prepare_fire; a counted repeater survives
        // until its last fire.
        assert!(timers.borrow_mut().prepare_fire(one, clock.active(), &lua));
        assert_eq!(timers.borrow().len(), 1);
        assert!(timers.borrow_mut().prepare_fire(tick, clock.active(), &lua));
        assert_eq!(timers.borrow().len(), 1);
        assert!(timers.borrow_mut().prepare_fire(tick, clock.active(), &lua));
        assert!(timers.borrow().is_empty());

        // Controls on a fresh timer.
        lua.load("paused = timers.after(2.0, function() end)")
            .set_environment(env.clone())
            .exec()
            .expect("timer");
        let paused: u64 = lua.globals().get("paused").expect("paused");
        assert!(lua
            .load("return timers.pause(paused)")
            .set_environment(env.clone())
            .eval::<bool>()
            .expect("pause"));
        assert_eq!(
            timers.borrow().remaining(clock.active(), paused),
            Some(Duration::from_secs_f64(2.0))
        );
        assert!(timers.borrow().due_ids(Duration::from_secs(999)).is_empty());
        assert!(lua
            .load("return timers.resume(paused)")
            .set_environment(env.clone())
            .eval::<bool>()
            .expect("resume"));
        assert!(lua
            .load("return timers.cancel(paused)")
            .set_environment(env.clone())
            .eval::<bool>()
            .expect("cancel"));
        assert!(!lua
            .load("return timers.cancel(paused)")
            .set_environment(env.clone())
            .eval::<bool>()
            .expect("gone"));
        assert!(timers.borrow().is_empty());
        lua.load("timers.clear()")
            .set_environment(env)
            .exec()
            .expect("clear");
    }

    #[test]
    fn timer_arguments_are_validated() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _clock, _timers) =
            lua_with_input_in_locale(40, 40, None, ui);
        let env = install_lua_proxy(&lua, 2).expect("v2 proxy");
        for script in [
            "timers.after(-1, function() end)",
            "timers.every(0, function() end)",
            "timers.every(-2, function() end)",
            "timers.after(1, 5)",
            "timers.every(1, function() end, 5)",
            "timers.every(1, function() end, { count = 0 })",
            "timers.every(1, function() end, { immediate = 1 })",
            "timers.every(1, function() end, { nope = true })",
            "timers.cancel('soon')",
        ] {
            let error = lua
                .load(script)
                .set_environment(env.clone())
                .exec()
                .expect_err(script)
                .to_string();
            assert!(error.contains("timers."), "{script}: {error}");
        }
    }

    #[test]
    fn flip_in_a_callback_flips_without_yielding() {
        let ui = Rc::new(RefCell::new("en".to_string()));
        let (lua, _pages, _input, _ui, _cursor, _clock, _timers) =
            lua_with_input_in_locale(40, 40, None, ui);
        let env = install_crayon_sandbox(&lua, 2).expect("sandbox");
        // Menu and timer callbacks run on the main state. flip() must present a
        // frame there without attempting coroutine.yield().
        lua.load("flipon(30)\nflip()\nflipoff()")
            .set_environment(env)
            .exec()
            .expect("flip in a callback");
    }
}
