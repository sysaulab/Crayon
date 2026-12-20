//! Catalog for the editor's Insert menu: language constructs, flat API
//! snippets grouped by category (graphics, sound, animation, others), and
//! language-appropriate color literals.

use crate::colors::format_hex;
use crate::editor::{Language, Snippet};
use crate::i18n::LocaleData;

const INDENT: &str = "    ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LanguageItem {
    Loop,
    If,
    IfElse,
    IfElseifElse,
    Break,
    Continue,
    For,
}

impl LanguageItem {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Loop => "loop",
            Self::If => "if",
            Self::IfElse => "ifelse",
            Self::IfElseifElse => "ifelseifelse",
            Self::Break => "break",
            Self::Continue => "continue",
            Self::For => "for",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiItem {
    // Graphics: flat geometric drawing commands.
    Pen,
    Thickness,
    Line,
    Dot,
    Blot,
    Circle,
    FullCircle,
    Ellipse,
    FullEllipse,
    Arc,
    FullArc,
    Rect,
    FullRect,
    Polygon,
    FullPolygon,
    FloodFill,
    Clear,
    DrawText,
    DrawImage,
    // Sound: flat play commands.
    PlayMusic,
    PlaySound,
    PlayNote,
    // Animation: flat flipbook commands.
    FlipOn,
    Flip,
    FlipOff,
    Fps,
    Time,
    Wait,
    // Others: settings, files, input, gamepad, and Lua-only table APIs.
    SavePng,
    Setting,
    Gamepad,
    GamepadDown,
    GamepadUp,
    GamepadAxis,
    GamepadConnected,
    Key,
    KeyDown,
    KeyUp,
    MouseDown,
    MouseClick,
    MouseCursor,
    TextPrintln,
    TextDraw,
    TextAt,
    TextMeasure,
    CanvasReset,
    CanvasSpeed,
}

impl ApiItem {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Pen => "pen",
            Self::Thickness => "thickness",
            Self::Line => "line",
            Self::Dot => "dot",
            Self::Blot => "blot",
            Self::Circle => "circle",
            Self::FullCircle => "fullcircle",
            Self::Ellipse => "ellipse",
            Self::FullEllipse => "fullellipse",
            Self::Arc => "arc",
            Self::FullArc => "fullarc",
            Self::Rect => "rectangle",
            Self::FullRect => "fullrectangle",
            Self::Polygon => "polygon",
            Self::FullPolygon => "fullpolygon",
            Self::FloodFill => "floodfill",
            Self::Clear => "clear",
            Self::DrawText => "drawtext",
            Self::DrawImage => "drawimage",
            Self::PlayMusic => "playmusic",
            Self::PlaySound => "playsound",
            Self::PlayNote => "playnote",
            Self::FlipOn => "flipon",
            Self::Flip => "flip",
            Self::FlipOff => "flipoff",
            Self::Fps => "fps",
            Self::Time => "time",
            Self::Wait => "wait",
            Self::SavePng => "savepng",
            Self::Setting => "setting",
            Self::Gamepad => "gp",
            Self::GamepadDown => "gpdown",
            Self::GamepadUp => "gpup",
            Self::GamepadAxis => "gpaxis",
            Self::GamepadConnected => "gpconnected",
            Self::Key => "key",
            Self::KeyDown => "keydown",
            Self::KeyUp => "keyup",
            Self::MouseDown => "mousedown",
            Self::MouseClick => "mouseclick",
            Self::MouseCursor => "cursor",
            Self::TextPrintln => "text_println",
            Self::TextDraw => "text_draw",
            Self::TextAt => "text_at",
            Self::TextMeasure => "text_measure",
            Self::CanvasReset => "canvas_reset",
            Self::CanvasSpeed => "canvas_speed",
        }
    }
}

/// Insert-menu groupings for the flat API. Labels come from the UI locale;
/// items are code words from the document's script vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiCategory {
    Graphics,
    Sound,
    Animation,
    Others,
}

impl ApiCategory {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Graphics => "graphics",
            Self::Sound => "sound",
            Self::Animation => "animation",
            Self::Others => "others",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Graphics => "menu.graphics",
            Self::Sound => "menu.sound",
            Self::Animation => "menu.animation",
            Self::Others => "menu.others",
        }
    }
}

pub const API_CATEGORIES: [ApiCategory; 4] = [
    ApiCategory::Graphics,
    ApiCategory::Sound,
    ApiCategory::Animation,
    ApiCategory::Others,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertCommand {
    Language(LanguageItem),
    Api(ApiItem),
}

const CRAYON_LANGUAGE: [LanguageItem; 6] = [
    LanguageItem::Loop,
    LanguageItem::If,
    LanguageItem::IfElse,
    LanguageItem::IfElseifElse,
    LanguageItem::Break,
    LanguageItem::Continue,
];

const LUA_LANGUAGE: [LanguageItem; 6] = [
    LanguageItem::Loop,
    LanguageItem::For,
    LanguageItem::If,
    LanguageItem::IfElse,
    LanguageItem::IfElseifElse,
    LanguageItem::Break,
];

const GRAPHICS_ITEMS: [ApiItem; 19] = [
    ApiItem::Pen,
    ApiItem::Thickness,
    ApiItem::Line,
    ApiItem::Dot,
    ApiItem::Blot,
    ApiItem::Circle,
    ApiItem::FullCircle,
    ApiItem::Ellipse,
    ApiItem::FullEllipse,
    ApiItem::Arc,
    ApiItem::FullArc,
    ApiItem::Rect,
    ApiItem::FullRect,
    ApiItem::Polygon,
    ApiItem::FullPolygon,
    ApiItem::FloodFill,
    ApiItem::Clear,
    ApiItem::DrawText,
    ApiItem::DrawImage,
];

const SOUND_ITEMS: [ApiItem; 3] = [ApiItem::PlayMusic, ApiItem::PlaySound, ApiItem::PlayNote];

const ANIMATION_ITEMS: [ApiItem; 6] = [
    ApiItem::FlipOn,
    ApiItem::Flip,
    ApiItem::FlipOff,
    ApiItem::Fps,
    ApiItem::Time,
    ApiItem::Wait,
];

/// Flat-only items both languages share, before the Lua-only table APIs.
const OTHER_ITEMS: [ApiItem; 13] = [
    ApiItem::SavePng,
    ApiItem::Setting,
    ApiItem::Gamepad,
    ApiItem::GamepadDown,
    ApiItem::GamepadUp,
    ApiItem::GamepadAxis,
    ApiItem::GamepadConnected,
    ApiItem::Key,
    ApiItem::KeyDown,
    ApiItem::KeyUp,
    ApiItem::MouseDown,
    ApiItem::MouseClick,
    ApiItem::MouseCursor,
];

const CRAYON_OTHER_ITEMS: [ApiItem; 13] = OTHER_ITEMS;

const LUA_OTHER_ITEMS: [ApiItem; 19] = [
    ApiItem::SavePng,
    ApiItem::Setting,
    ApiItem::Gamepad,
    ApiItem::GamepadDown,
    ApiItem::GamepadUp,
    ApiItem::GamepadAxis,
    ApiItem::GamepadConnected,
    ApiItem::Key,
    ApiItem::KeyDown,
    ApiItem::KeyUp,
    ApiItem::MouseDown,
    ApiItem::MouseClick,
    ApiItem::MouseCursor,
    ApiItem::TextPrintln,
    ApiItem::TextDraw,
    ApiItem::TextAt,
    ApiItem::TextMeasure,
    ApiItem::CanvasReset,
    ApiItem::CanvasSpeed,
];

pub fn language_items(language: Language) -> &'static [LanguageItem] {
    match language {
        Language::Crayon => &CRAYON_LANGUAGE,
        Language::Lua => &LUA_LANGUAGE,
    }
}

/// The flat API snippets in one Insert submenu for the document language.
pub fn category_items(language: Language, category: ApiCategory) -> &'static [ApiItem] {
    match category {
        ApiCategory::Graphics => &GRAPHICS_ITEMS,
        ApiCategory::Sound => &SOUND_ITEMS,
        ApiCategory::Animation => &ANIMATION_ITEMS,
        ApiCategory::Others => match language {
            Language::Crayon => &CRAYON_OTHER_ITEMS,
            Language::Lua => &LUA_OTHER_ITEMS,
        },
    }
}

/// True when the item's flat command exists in the document's API version.
/// Lua-only table members (`text.*`, `canvas.*`) are available in every
/// version and are always shown.
pub fn item_available(item: ApiItem, version: u32) -> bool {
    crayon_api_parts(item)
        .map(|(canonical, _)| crate::lang_spec::is_version_command(version, canonical))
        .unwrap_or(true)
}

fn keyword(locale: &LocaleData, canonical: &str) -> String {
    locale.localized_keyword(canonical).to_string()
}

pub fn language_label(item: LanguageItem, language: Language, locale: &LocaleData) -> String {
    match language {
        Language::Crayon => match item {
            LanguageItem::Loop => {
                format!("{} … {}", keyword(locale, "loop"), keyword(locale, "end"))
            }
            LanguageItem::If => format!(
                "{} {} … {}",
                keyword(locale, "if"),
                keyword(locale, "true"),
                keyword(locale, "end")
            ),
            LanguageItem::IfElse => format!(
                "{} {} … {} … {}",
                keyword(locale, "if"),
                keyword(locale, "true"),
                keyword(locale, "else"),
                keyword(locale, "end")
            ),
            LanguageItem::IfElseifElse => format!(
                "{} {} … {} {} … {} … {}",
                keyword(locale, "if"),
                keyword(locale, "true"),
                keyword(locale, "elseif"),
                keyword(locale, "false"),
                keyword(locale, "else"),
                keyword(locale, "end")
            ),
            LanguageItem::Break => keyword(locale, "break"),
            LanguageItem::Continue => keyword(locale, "continue"),
            LanguageItem::For => String::new(),
        },
        Language::Lua => match item {
            LanguageItem::Loop => "while true … end".to_string(),
            LanguageItem::For => "for i = 1, 10 … end".to_string(),
            LanguageItem::If => "if true … end".to_string(),
            LanguageItem::IfElse => "if true … else … end".to_string(),
            LanguageItem::IfElseifElse => "if true … elseif false … else … end".to_string(),
            LanguageItem::Break => "break".to_string(),
            LanguageItem::Continue => String::new(),
        },
    }
}

pub fn language_snippet(item: LanguageItem, language: Language, locale: &LocaleData) -> Snippet {
    match language {
        Language::Crayon => crayon_language_snippet(item, locale),
        Language::Lua => lua_language_snippet(item),
    }
}

fn crayon_language_snippet(item: LanguageItem, locale: &LocaleData) -> Snippet {
    let end = keyword(locale, "end");
    match item {
        LanguageItem::Loop => {
            let open = keyword(locale, "loop");
            let caret = open.chars().count() + 1 + INDENT.len();
            Snippet::with_caret(format!("{open}\n{INDENT}\n{end}"), caret)
        }
        LanguageItem::If => {
            let first = format!("{} {}", keyword(locale, "if"), keyword(locale, "true"));
            block_snippet(first, &[], &end)
        }
        LanguageItem::IfElse => {
            let first = format!("{} {}", keyword(locale, "if"), keyword(locale, "true"));
            let else_line = keyword(locale, "else");
            block_snippet(first, &[else_line], &end)
        }
        LanguageItem::IfElseifElse => {
            let first = format!("{} {}", keyword(locale, "if"), keyword(locale, "true"));
            let else_if = format!("{} {}", keyword(locale, "elseif"), keyword(locale, "false"));
            let else_line = keyword(locale, "else");
            block_snippet(first, &[else_if, else_line], &end)
        }
        LanguageItem::Break => Snippet::new(keyword(locale, "break")),
        LanguageItem::Continue => Snippet::new(keyword(locale, "continue")),
        LanguageItem::For => Snippet::new(""),
    }
}

/// Build a block with the caret in the first body position.
fn block_snippet(first: String, middle: &[String], end: &str) -> Snippet {
    let caret = first.chars().count() + 1 + INDENT.len();
    let mut text = first;
    for line in middle {
        text.push('\n');
        text.push_str(INDENT);
        text.push('\n');
        text.push_str(line);
    }
    text.push('\n');
    text.push_str(INDENT);
    text.push('\n');
    text.push_str(end);
    Snippet::with_caret(text, caret)
}

fn lua_language_snippet(item: LanguageItem) -> Snippet {
    match item {
        LanguageItem::Loop => block_snippet("while true do".to_string(), &[], "end"),
        LanguageItem::For => block_snippet("for i = 1, 10 do".to_string(), &[], "end"),
        LanguageItem::If => block_snippet("if true then".to_string(), &[], "end"),
        LanguageItem::IfElse => {
            block_snippet("if true then".to_string(), &["else".to_string()], "end")
        }
        LanguageItem::IfElseifElse => block_snippet(
            "if true then".to_string(),
            &["elseif false then".to_string(), "else".to_string()],
            "end",
        ),
        LanguageItem::Break => Snippet::new("break"),
        LanguageItem::Continue => Snippet::new(""),
    }
}

/// Canonical command plus example arguments for the `.crayon` flat API.
fn crayon_api_parts(item: ApiItem) -> Option<(&'static str, &'static str)> {
    let parts = match item {
        ApiItem::Pen => ("pen", " red 4"),
        ApiItem::Thickness => ("thickness", " 4"),
        ApiItem::Line => ("line", " 100 100 300 300 red"),
        ApiItem::Dot => ("dot", " 400 300 red"),
        ApiItem::Blot => ("blot", " 420 300 red"),
        ApiItem::Circle => ("circle", " 400 300 100 red"),
        ApiItem::FullCircle => ("fullcircle", " 400 300 50 yellow"),
        ApiItem::Ellipse => ("ellipse", " 400 300 100 60 red"),
        ApiItem::FullEllipse => ("fullellipse", " 400 300 100 60 yellow"),
        ApiItem::Arc => ("arc", " 400 300 100 0 180 red"),
        ApiItem::FullArc => ("fullarc", " 400 300 100 0 180 yellow"),
        ApiItem::Rect => ("rectangle", " 100 100 300 200 red"),
        ApiItem::FullRect => ("fullrectangle", " 100 100 300 200 yellow"),
        ApiItem::Polygon => ("polygon", " 100 100 300 100 200 300 red"),
        ApiItem::FullPolygon => ("fullpolygon", " 100 100 300 100 200 300 coral"),
        ApiItem::FloodFill => ("floodfill", " 400 300 red"),
        ApiItem::Clear => ("clear", " white"),
        ApiItem::DrawText => ("drawtext", " \"Hello\" red"),
        ApiItem::DrawImage => ("drawimage", " \"assets/picture.png\" 400 300 320 240"),
        ApiItem::PlayMusic => ("playmusic", " music.mid"),
        ApiItem::PlaySound => ("playsound", " pop.wav"),
        ApiItem::PlayNote => ("playnote", " C4 1"),
        ApiItem::FlipOn => ("flipon", " 30"),
        ApiItem::Flip => ("flip", ""),
        ApiItem::FlipOff => ("flipoff", ""),
        ApiItem::Fps => ("fps", " 30"),
        ApiItem::Time => ("time", ""),
        ApiItem::Wait => ("wait", " 0.5"),
        ApiItem::SavePng => ("savepng", " drawing.png"),
        ApiItem::Setting => ("setting", " volume 0.7"),
        ApiItem::Gamepad => ("gp", " abutton"),
        ApiItem::GamepadDown => ("gpdown", " abutton"),
        ApiItem::GamepadUp => ("gpup", " abutton"),
        ApiItem::GamepadAxis => ("gpaxis", " leftx"),
        ApiItem::GamepadConnected => ("gpconnected", ""),
        ApiItem::Key => ("key", " space"),
        ApiItem::KeyDown => ("keydown", " space"),
        ApiItem::KeyUp => ("keyup", " space"),
        ApiItem::MouseDown => ("mousedown", " left"),
        ApiItem::MouseClick => ("mouseclick", " left"),
        ApiItem::MouseCursor => ("cursor", " pointer"),
        _ => return None,
    };
    Some(parts)
}

/// Canonical Lua name (function or table member) for the API item.
fn lua_api_name(item: ApiItem) -> Option<&'static str> {
    Some(match item {
        ApiItem::Pen => "pen",
        ApiItem::Thickness => "thickness",
        ApiItem::Line => "line",
        ApiItem::Dot => "dot",
        ApiItem::Blot => "blot",
        ApiItem::Circle => "circle",
        ApiItem::FullCircle => "fullcircle",
        ApiItem::Ellipse => "ellipse",
        ApiItem::FullEllipse => "fullellipse",
        ApiItem::Arc => "arc",
        ApiItem::FullArc => "fullarc",
        ApiItem::Rect => "rectangle",
        ApiItem::FullRect => "fullrectangle",
        ApiItem::Polygon => "polygon",
        ApiItem::FullPolygon => "fullpolygon",
        ApiItem::FloodFill => "floodfill",
        ApiItem::Clear => "clear",
        ApiItem::DrawText => "drawtext",
        ApiItem::DrawImage => "drawimage",
        ApiItem::PlayMusic => "playmusic",
        ApiItem::PlaySound => "playsound",
        ApiItem::PlayNote => "playnote",
        ApiItem::FlipOn => "flipon",
        ApiItem::Flip => "flip",
        ApiItem::FlipOff => "flipoff",
        ApiItem::Fps => "fps",
        ApiItem::Time => "time",
        ApiItem::Wait => "wait",
        ApiItem::SavePng => "savepng",
        ApiItem::Setting => "setting",
        ApiItem::Gamepad => "gp",
        ApiItem::GamepadDown => "gpdown",
        ApiItem::GamepadUp => "gpup",
        ApiItem::GamepadAxis => "gpaxis",
        ApiItem::GamepadConnected => "gpconnected",
        ApiItem::Key => "key",
        ApiItem::KeyDown => "keydown",
        ApiItem::KeyUp => "keyup",
        ApiItem::MouseDown => "mousedown",
        ApiItem::MouseClick => "mouseclick",
        ApiItem::MouseCursor => "cursor",
        ApiItem::TextPrintln => "text.println",
        ApiItem::TextDraw => "text.draw",
        ApiItem::TextAt => "text.at",
        ApiItem::TextMeasure => "text.measure",
        ApiItem::CanvasReset => "canvas.reset",
        ApiItem::CanvasSpeed => "canvas.speed",
    })
}

/// Short menu label: the command/function name that will be inserted.
pub fn api_label(item: ApiItem, language: Language, locale: &LocaleData) -> String {
    match language {
        Language::Crayon => crayon_api_parts(item)
            .map(|(canonical, _)| locale.localized_command(canonical).to_string())
            .unwrap_or_default(),
        Language::Lua => lua_api_name(item).unwrap_or_default().to_string(),
    }
}

pub fn api_snippet(item: ApiItem, language: Language, locale: &LocaleData) -> Snippet {
    match language {
        Language::Crayon => match crayon_api_parts(item) {
            Some((canonical, args)) => {
                Snippet::new(format!("{}{args}", locale.localized_command(canonical)))
            }
            None => Snippet::new(""),
        },
        Language::Lua => Snippet::new(match item {
            ApiItem::Pen => "pen(\"red\", 4)",
            ApiItem::Thickness => "thickness(4)",
            ApiItem::Line => "line(100, 100, 300, 300, \"red\")",
            ApiItem::Dot => "dot(400, 300, \"red\")",
            ApiItem::Blot => "blot(420, 300, \"red\")",
            ApiItem::Circle => "circle(400, 300, 100, \"red\")",
            ApiItem::FullCircle => "fullcircle(400, 300, 50, \"yellow\")",
            ApiItem::Ellipse => "ellipse(400, 300, 100, 60, \"red\")",
            ApiItem::FullEllipse => "fullellipse(400, 300, 100, 60, \"yellow\")",
            ApiItem::Arc => "arc(400, 300, 100, 0, 180, \"red\")",
            ApiItem::FullArc => "fullarc(400, 300, 100, 0, 180, \"yellow\")",
            ApiItem::Rect => "rectangle(100, 100, 300, 200, \"red\")",
            ApiItem::FullRect => "fullrectangle(100, 100, 300, 200, \"yellow\")",
            ApiItem::Polygon => "polygon(100, 100, 300, 100, 200, 300, \"red\")",
            ApiItem::FullPolygon => "fullpolygon(100, 100, 300, 100, 200, 300, \"coral\")",
            ApiItem::FloodFill => "floodfill(400, 300, \"red\")",
            ApiItem::Clear => "clear(\"white\")",
            ApiItem::DrawText => "drawtext(\"Hello\", \"bold\", \"red\")",
            ApiItem::DrawImage => "drawimage(\"assets/picture.png\", 400, 300, 320, 240)",
            ApiItem::PlayMusic => "playmusic(\"music.mid\")",
            ApiItem::PlaySound => "playsound(\"pop.wav\")",
            ApiItem::PlayNote => "playnote(\"C4\", 1)",
            ApiItem::FlipOn => "flipon(30)",
            ApiItem::Flip => "flip()",
            ApiItem::FlipOff => "flipoff()",
            ApiItem::Fps => "fps(30)",
            ApiItem::Time => "time()",
            ApiItem::Wait => "wait(0.5)",
            ApiItem::SavePng => "savepng(\"drawing.png\")",
            ApiItem::Setting => "setting(\"volume\", 0.7)",
            ApiItem::Gamepad => "gp(\"abutton\")",
            ApiItem::GamepadDown => "gpdown(\"abutton\")",
            ApiItem::GamepadUp => "gpup(\"abutton\")",
            ApiItem::GamepadAxis => "gpaxis(\"leftx\")",
            ApiItem::GamepadConnected => "gpconnected()",
            ApiItem::Key => "key(\"space\")",
            ApiItem::KeyDown => "keydown(\"space\")",
            ApiItem::KeyUp => "keyup(\"space\")",
            ApiItem::MouseDown => "mousedown(\"left\")",
            ApiItem::MouseClick => "mouseclick(\"left\")",
            ApiItem::MouseCursor => "cursor(\"pointer\")",
            ApiItem::TextPrintln => "text.println(\"Hello\")",
            ApiItem::TextDraw => "text.draw(\"Hello\", 100, 100)",
            ApiItem::TextAt => "text.at(16, 16)",
            ApiItem::TextMeasure => "local w, h = text.measure(\"Hello\")",
            ApiItem::CanvasReset => "canvas.reset(1600, 1200)",
            ApiItem::CanvasSpeed => "canvas.speed(6)",
        }),
    }
}

fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// A color literal for the document language. `.crayon` uses a bare name
/// unless it contains whitespace; Lua always uses a quoted string.
pub fn color_literal(language: Language, name: &str) -> String {
    match language {
        Language::Crayon if name.chars().any(char::is_whitespace) => quote(name),
        Language::Crayon => name.to_string(),
        Language::Lua => quote(name),
    }
}

/// A hex color literal for the document language.
pub fn hex_literal(language: Language, rgb: [u8; 3]) -> String {
    let hex = format_hex(rgb);
    match language {
        Language::Crayon => hex,
        Language::Lua => quote(&hex),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crayon_lang;
    use crate::i18n::LocaleRegistry;

    fn english() -> (&'static LocaleRegistry, std::sync::Arc<LocaleData>) {
        let registry = LocaleRegistry::embedded();
        let locale = registry.english();
        (registry, locale)
    }

    /// Every snippet item across the Insert submenus, in menu order.
    fn all_api_items(language: Language) -> Vec<&'static ApiItem> {
        API_CATEGORIES
            .iter()
            .flat_map(|category| category_items(language, *category).iter())
            .collect()
    }

    /// Transpile a localized snippet with the same manifest aliases a project
    /// would carry.
    fn transpile_localized(
        registry: &LocaleRegistry,
        body: &str,
        locale: &LocaleData,
    ) -> Result<crate::crayon_lang::Transpiled, crate::crayon_lang::TranspileError> {
        let aliases: Vec<(String, String)> = crate::editor::project_language_aliases(locale)
            .into_iter()
            .collect();
        crate::crayon_lang::transpile_project(body, registry, 2, &aliases)
    }

    #[test]
    fn french_labels_use_localized_commands() {
        let (_registry, en) = english();
        let fr = LocaleRegistry::embedded().resolve("fr").expect("french");
        assert_eq!(api_label(ApiItem::Circle, Language::Crayon, &fr), "cercle");
        assert_eq!(
            api_label(ApiItem::Ellipse, Language::Crayon, &fr),
            "ellipse"
        );
        assert_eq!(
            api_label(ApiItem::FullEllipse, Language::Crayon, &fr),
            "ellipsepleine"
        );
        assert_eq!(api_label(ApiItem::Rect, Language::Crayon, &fr), "rectangle");
        assert_eq!(
            api_label(ApiItem::FullRect, Language::Crayon, &fr),
            "rectangleplein"
        );
        assert_eq!(
            api_label(ApiItem::FloodFill, Language::Crayon, &fr),
            "remplir"
        );
        assert_eq!(api_label(ApiItem::Circle, Language::Crayon, &en), "circle");
        assert_eq!(api_label(ApiItem::Circle, Language::Lua, &en), "circle");
        assert_eq!(
            api_label(ApiItem::FloodFill, Language::Lua, &en),
            "floodfill"
        );
        assert_eq!(
            api_snippet(ApiItem::FloodFill, Language::Lua, &en).text,
            "floodfill(400, 300, \"red\")"
        );
    }

    #[test]
    fn labels_are_short_names() {
        let (_registry, en) = english();
        for item in all_api_items(Language::Crayon) {
            let label = api_label(*item, Language::Crayon, &en);
            assert!(!label.is_empty());
            assert!(!label.contains('('), "{label}");
            assert!(!label.contains(' '), "{label}");
        }
        for item in all_api_items(Language::Lua) {
            let label = api_label(*item, Language::Lua, &en);
            assert!(!label.is_empty());
            assert!(!label.contains('('), "{label}");
        }
    }

    #[test]
    fn categories_split_the_flat_api() {
        let graphics = category_items(Language::Lua, ApiCategory::Graphics);
        assert!(graphics.contains(&ApiItem::Line));
        assert!(graphics.contains(&ApiItem::FloodFill));
        assert!(graphics.contains(&ApiItem::DrawText));
        assert!(!graphics.contains(&ApiItem::PlayMusic));
        assert!(!graphics.contains(&ApiItem::Flip));

        assert_eq!(
            category_items(Language::Crayon, ApiCategory::Sound),
            &[ApiItem::PlayMusic, ApiItem::PlaySound, ApiItem::PlayNote]
        );
        assert_eq!(
            category_items(Language::Crayon, ApiCategory::Animation),
            &[
                ApiItem::FlipOn,
                ApiItem::Flip,
                ApiItem::FlipOff,
                ApiItem::Fps,
                ApiItem::Time,
                ApiItem::Wait
            ]
        );

        let lua_others = category_items(Language::Lua, ApiCategory::Others);
        assert!(lua_others.contains(&ApiItem::Setting));
        assert!(lua_others.contains(&ApiItem::TextPrintln));
        let crayon_others = category_items(Language::Crayon, ApiCategory::Others);
        assert!(crayon_others.contains(&ApiItem::Setting));
        assert!(!crayon_others.contains(&ApiItem::TextPrintln));
    }

    #[test]
    fn version_two_items_are_hidden_from_version_one_documents() {
        assert!(!item_available(ApiItem::Time, 1));
        assert!(item_available(ApiItem::Time, 2));
        assert!(!item_available(ApiItem::Wait, 1));
        assert!(item_available(ApiItem::Wait, 2));
        assert!(!item_available(ApiItem::DrawImage, 1));
        assert!(item_available(ApiItem::DrawImage, 2));
        assert!(item_available(ApiItem::Flip, 1));
        assert!(
            item_available(ApiItem::TextDraw, 1),
            "Lua-only table members exist in every version"
        );
    }

    #[test]
    fn category_labels_are_localized() {
        let fr = LocaleRegistry::embedded().resolve("fr").expect("french");
        assert_eq!(fr.app_text(ApiCategory::Graphics.label_key()), "Graphiques");
        assert_eq!(fr.app_text(ApiCategory::Sound.label_key()), "Son");
        assert_eq!(fr.app_text(ApiCategory::Animation.label_key()), "Animation");
        assert_eq!(fr.app_text(ApiCategory::Others.label_key()), "Autres");
    }

    #[test]
    fn french_templates_place_the_caret_inside() {
        let fr = LocaleRegistry::embedded().resolve("fr").expect("french");
        let loop_snippet = language_snippet(LanguageItem::Loop, Language::Crayon, &fr);
        assert!(loop_snippet.text.starts_with("boucle\n"));
        assert!(loop_snippet.text.ends_with("fin"));
        assert_eq!(loop_snippet.caret, Some("boucle\n    ".chars().count()));
        let if_snippet = language_snippet(LanguageItem::If, Language::Crayon, &fr);
        assert!(if_snippet.text.starts_with("si vrai\n"));
        assert_eq!(if_snippet.caret, Some("si vrai\n    ".chars().count()));
        assert_eq!(
            language_label(LanguageItem::Break, Language::Crayon, &fr),
            "arrêter"
        );
    }

    #[test]
    fn lua_templates_and_api_calls_are_canonical() {
        let (_registry, en) = english();
        let loop_snippet = language_snippet(LanguageItem::Loop, Language::Lua, &en);
        assert!(loop_snippet.text.starts_with("while true do\n"));
        assert_eq!(
            loop_snippet.caret,
            Some("while true do\n    ".chars().count())
        );
        assert_eq!(
            api_snippet(ApiItem::Circle, Language::Lua, &en).text,
            "circle(400, 300, 100, \"red\")"
        );
        assert_eq!(
            language_label(LanguageItem::For, Language::Lua, &en),
            "for i = 1, 10 … end"
        );
    }

    #[test]
    fn color_literals_follow_the_language() {
        let (_registry, _en) = english();
        assert_eq!(color_literal(Language::Crayon, "red"), "red");
        assert_eq!(
            color_literal(Language::Crayon, "light goldenrod yellow"),
            "\"light goldenrod yellow\""
        );
        assert_eq!(color_literal(Language::Lua, "red"), "\"red\"");
        assert_eq!(hex_literal(Language::Crayon, [255, 0, 0]), "#FF0000");
        assert_eq!(hex_literal(Language::Lua, [255, 0, 0]), "\"#FF0000\"");
    }

    #[test]
    fn all_lua_api_snippets_compile() {
        let (_registry, en) = english();
        let lua = mlua::Lua::new();
        for item in all_api_items(Language::Lua) {
            let snippet = api_snippet(*item, Language::Lua, &en);
            assert!(!snippet.text.is_empty(), "{item:?}");
            assert!(
                lua.load(&snippet.text).into_function().is_ok(),
                "{} does not compile",
                snippet.text
            );
        }
    }

    #[test]
    fn all_crayon_snippets_transpile() {
        let (registry, locale) = english();
        let language = Language::Crayon;
        for item in all_api_items(language) {
            let snippet = api_snippet(*item, language, &locale);
            assert!(
                crayon_lang::transpile_project(&snippet.text, registry, 2, &[]).is_ok(),
                "{} does not transpile",
                snippet.text
            );
        }
        for item in language_items(language) {
            let snippet = language_snippet(*item, language, &locale);
            let source = match item {
                LanguageItem::Break | LanguageItem::Continue => {
                    format!("loop\n    {}\nend", snippet.text)
                }
                _ => snippet.text.clone(),
            };
            assert!(
                crayon_lang::transpile_project(&source, registry, 2, &[]).is_ok(),
                "{:?} does not transpile",
                item
            );
        }
    }

    #[test]
    fn russian_labels_use_localized_commands() {
        let ru = LocaleRegistry::embedded().resolve("ru").expect("russian");
        assert_eq!(api_label(ApiItem::Circle, Language::Crayon, &ru), "круг");
        assert_eq!(api_label(ApiItem::Ellipse, Language::Crayon, &ru), "эллипс");
        assert_eq!(
            api_label(ApiItem::FullEllipse, Language::Crayon, &ru),
            "залитьэллипс"
        );
        assert_eq!(
            api_label(ApiItem::FullRect, Language::Crayon, &ru),
            "залитьпрямоугольник"
        );
        assert_eq!(
            api_label(ApiItem::DrawText, Language::Crayon, &ru),
            "написатьтекст"
        );
        assert_eq!(
            language_label(LanguageItem::Loop, Language::Crayon, &ru),
            "цикл … конец"
        );
        assert_eq!(
            language_label(LanguageItem::Break, Language::Crayon, &ru),
            "прервать"
        );
    }

    #[test]
    fn russian_templates_place_the_caret_inside() {
        let ru = LocaleRegistry::embedded().resolve("ru").expect("russian");
        let loop_snippet = language_snippet(LanguageItem::Loop, Language::Crayon, &ru);
        assert!(loop_snippet.text.starts_with("цикл\n"));
        assert!(loop_snippet.text.ends_with("конец"));
        assert_eq!(loop_snippet.caret, Some("цикл\n    ".chars().count()));
        let if_snippet = language_snippet(LanguageItem::If, Language::Crayon, &ru);
        assert!(if_snippet.text.starts_with("если истина\n"));
        assert_eq!(if_snippet.caret, Some("если истина\n    ".chars().count()));
    }

    #[test]
    fn all_crayon_snippets_transpile_in_all_locales() {
        let registry = LocaleRegistry::embedded();
        for code in ["fr", "es", "it", "de", "nl", "pt", "nb", "sv", "da", "fi"] {
            let locale = registry.resolve(code).expect("locale");
            let language = Language::Crayon;
            let loop_word = locale.localized_keyword("loop");
            let end_word = locale.localized_keyword("end");
            for item in all_api_items(language) {
                let snippet = api_snippet(*item, language, &locale);
                assert!(
                    transpile_localized(registry, &snippet.text, &locale).is_ok(),
                    "{code}: {} does not transpile",
                    snippet.text
                );
            }
            for item in language_items(language) {
                let snippet = language_snippet(*item, language, &locale);
                let body = match item {
                    LanguageItem::Break | LanguageItem::Continue => {
                        format!("{loop_word}\n    {}\n{end_word}", snippet.text)
                    }
                    _ => snippet.text.clone(),
                };
                assert!(
                    transpile_localized(registry, &body, &locale).is_ok(),
                    "{code}: {item:?} does not transpile"
                );
            }
        }
    }

    #[test]
    fn all_crayon_snippets_transpile_in_russian() {
        let registry = LocaleRegistry::embedded();
        let ru = registry.resolve("ru").expect("russian");
        let language = Language::Crayon;
        for item in all_api_items(language) {
            let snippet = api_snippet(*item, language, &ru);
            assert!(
                transpile_localized(registry, &snippet.text, &ru).is_ok(),
                "{} does not transpile in Russian",
                snippet.text
            );
        }
        for item in language_items(language) {
            let snippet = language_snippet(*item, language, &ru);
            let body = match item {
                LanguageItem::Break | LanguageItem::Continue => {
                    format!("цикл\n    {}\nконец", snippet.text)
                }
                _ => snippet.text.clone(),
            };
            assert!(
                transpile_localized(registry, &body, &ru).is_ok(),
                "{:?} does not transpile in Russian",
                item
            );
        }
    }
}
