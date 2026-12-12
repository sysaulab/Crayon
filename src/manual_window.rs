//! A native, scrollable window showing the built-in Markdown manual.
//!
//! Only a small Markdown subset is needed: headings, paragraphs, bold/italic/
//! code runs, lists, tables, rules, and fenced code blocks.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBackingStoreType, NSBorderType, NSColor, NSFont,
    NSFontAttributeName, NSFontManager, NSFontTraitMask, NSForegroundColorAttributeName,
    NSScrollView, NSTextView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSMutableAttributedString, NSPoint, NSRange, NSRect, NSSize, NSString};

use crate::markdown::{self, Block, Run};

pub struct ManualWindow {
    window: Retained<NSWindow>,
    text: Retained<NSTextView>,
}

impl ManualWindow {
    pub fn new(mtm: MainThreadMarker, title: &str, markdown: &str) -> Self {
        let size = NSSize::new(760.0, 720.0);
        // SAFETY: NSWindow's designated initializer; the window is retained by
        // this struct and manually released through it.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), size),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Miniaturizable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is owned by this struct for its whole lifetime.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(title));
        window.setContentMinSize(NSSize::new(420.0, 320.0));

        let content = window
            .contentView()
            .expect("a manual window must have a content view");

        let scroll = NSScrollView::initWithFrame(
            NSScrollView::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), size),
        );
        scroll.setBorderType(NSBorderType::NoBorder);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(true);
        scroll.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let text = NSTextView::initWithFrame(
            NSTextView::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), size),
        );
        text.setEditable(false);
        text.setSelectable(true);
        text.setRichText(true);
        text.setDrawsBackground(true);
        text.setBackgroundColor(&NSColor::textBackgroundColor());
        text.setTextContainerInset(NSSize::new(24.0, 24.0));
        text.setVerticallyResizable(true);
        text.setHorizontallyResizable(false);
        text.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        // SAFETY: the text container and storage are owned by the text view.
        unsafe {
            if let Some(container) = text.textContainer() {
                container.setWidthTracksTextView(true);
                container.setContainerSize(NSSize::new(size.width - 48.0, 1.0e7));
            }
        }

        let attributed = render(markdown, mtm);
        // SAFETY: the storage belongs to the text view and accepts attributed
        // strings for display.
        unsafe {
            if let Some(storage) = text.textStorage() {
                storage.setAttributedString(&attributed);
            }
        }

        scroll.setDocumentView(Some(&text));
        content.addSubview(&scroll);
        window.center();

        Self { window, text }
    }

    pub fn show(&self) {
        self.window.makeKeyAndOrderFront(None);
    }

    pub fn close(&self) {
        self.window.performClose(None);
    }

    pub fn is_key(&self) -> bool {
        self.window.isKeyWindow()
    }

    pub fn set_title(&self, title: &str) {
        self.window.setTitle(&NSString::from_str(title));
    }

    pub fn set_content(&self, markdown: &str, mtm: MainThreadMarker) {
        let attributed = render(markdown, mtm);
        // SAFETY: the storage belongs to the text view.
        unsafe {
            if let Some(storage) = self.text.textStorage() {
                storage.setAttributedString(&attributed);
            }
        }
        self.text.scrollRangeToVisible(NSRange::new(0, 0));
    }

    pub fn shutdown(self) {
        self.window.orderOut(None);
    }
}

/// Localized built-in manual, falling back to English.
pub fn manual_text(locale: &crate::i18n::LocaleData) -> &'static str {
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
        _ => include_str!("../assets/manual.md"),
    }
}

/// Localized complete Lua API reference, falling back to English.
pub fn reference_text(locale: &crate::i18n::LocaleData) -> &'static str {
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
        _ => include_str!("../docs/API.md"),
    }
}

fn any<T: Message>(value: &T) -> &AnyObject {
    // SAFETY: every Objective-C object pointer is layout-compatible with
    // `AnyObject`; the reference remains tied to `value`.
    unsafe { &*(value as *const T as *const AnyObject) }
}

fn monospace(size: f64) -> Retained<NSFont> {
    NSFont::userFixedPitchFontOfSize(size).unwrap_or_else(|| NSFont::systemFontOfSize(size))
}

fn append_text(out: &NSMutableAttributedString, text: &str, font: &NSFont, color: &NSColor) {
    if text.is_empty() {
        return;
    }
    let piece = NSMutableAttributedString::initWithString(
        NSMutableAttributedString::alloc(),
        &NSString::from_str(text),
    );
    let range = NSRange::new(0, text.encode_utf16().count());
    // SAFETY: the attribute values are the correct font/color objects.
    unsafe {
        piece.addAttribute_value_range(NSFontAttributeName, any(font), range);
        piece.addAttribute_value_range(NSForegroundColorAttributeName, any(color), range);
    }
    out.appendAttributedString(&piece);
}

fn append_runs(
    out: &NSMutableAttributedString,
    runs: &[Run],
    size: f64,
    force_bold: bool,
    color: &NSColor,
    mtm: MainThreadMarker,
) {
    for run in runs {
        let bold = run.bold || force_bold;
        let font = if run.code {
            monospace(size - 1.0)
        } else if bold {
            NSFont::boldSystemFontOfSize(size)
        } else if run.italic {
            let base = NSFont::systemFontOfSize(size);
            NSFontManager::sharedFontManager(mtm)
                .convertFont_toHaveTrait(&base, NSFontTraitMask::ItalicFontMask)
        } else {
            NSFont::systemFontOfSize(size)
        };
        append_text(out, &run.text, &font, color);
    }
}

fn append_newline(out: &NSMutableAttributedString, mtm: MainThreadMarker, count: usize) {
    append_text(
        out,
        &"\n".repeat(count),
        &NSFont::systemFontOfSize(15.0),
        &NSColor::labelColor(),
    );
    let _ = mtm;
}

fn render(source: &str, mtm: MainThreadMarker) -> Retained<NSMutableAttributedString> {
    let out = NSMutableAttributedString::initWithString(
        NSMutableAttributedString::alloc(),
        &NSString::from_str(""),
    );
    let text_color = NSColor::labelColor();
    let secondary = NSColor::secondaryLabelColor();

    for block in markdown::parse(source) {
        match block {
            Block::Heading { level, runs } => {
                let size = match level {
                    1 => 30.0,
                    2 => 24.0,
                    3 => 20.0,
                    4 => 18.0,
                    _ => 16.0,
                };
                append_runs(&out, &runs, size, true, &text_color, mtm);
                append_newline(&out, mtm, if level <= 2 { 2 } else { 1 });
            }
            Block::Paragraph(runs) => {
                append_runs(&out, &runs, 15.0, false, &text_color, mtm);
                append_newline(&out, mtm, 2);
            }
            Block::List { ordered, items } => {
                for (index, item) in items.iter().enumerate() {
                    let prefix = if ordered {
                        format!("{}. ", index + 1)
                    } else {
                        "• ".to_string()
                    };
                    append_text(&out, &prefix, &NSFont::systemFontOfSize(15.0), &secondary);
                    append_runs(&out, item, 15.0, false, &text_color, mtm);
                    append_newline(&out, mtm, 1);
                }
                append_newline(&out, mtm, 1);
            }
            Block::Table { headers, rows } => {
                render_table(&out, &headers, &rows, &text_color, &secondary, mtm);
                append_newline(&out, mtm, 2);
            }
            Block::Rule => {
                append_text(
                    &out,
                    &"─".repeat(60),
                    &NSFont::systemFontOfSize(13.0),
                    &secondary,
                );
                append_newline(&out, mtm, 2);
            }
            Block::Code(code) => {
                let font = monospace(13.0);
                append_text(&out, &code, &font, &secondary);
                append_newline(&out, mtm, 2);
            }
        }
    }

    out
}

fn render_table(
    out: &NSMutableAttributedString,
    headers: &[Vec<Run>],
    rows: &[Vec<Vec<Run>>],
    text_color: &NSColor,
    secondary: &NSColor,
    mtm: MainThreadMarker,
) {
    let columns = headers
        .len()
        .max(rows.iter().map(Vec::len).max().unwrap_or(0));
    if columns == 0 {
        return;
    }
    let mut widths = vec![1usize; columns];
    for row in std::iter::once(headers).chain(rows.iter().map(Vec::as_slice)) {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(markdown::plain(cell).chars().count());
        }
    }

    let header_font = NSFontManager::sharedFontManager(mtm)
        .convertFont_toHaveTrait(&monospace(13.0), NSFontTraitMask::BoldFontMask);
    let body_font = monospace(13.0);
    append_text(out, &table_line(headers, &widths), &header_font, text_color);
    append_newline(out, mtm, 1);
    let separator = widths
        .iter()
        .map(|width| "-".repeat(*width))
        .collect::<Vec<_>>()
        .join("-+-");
    append_text(out, &separator, &body_font, secondary);
    append_newline(out, mtm, 1);
    for row in rows {
        append_text(out, &table_line(row, &widths), &body_font, text_color);
        append_newline(out, mtm, 1);
    }
}

fn table_line(cells: &[Vec<Run>], widths: &[usize]) -> String {
    let mut out = String::new();
    for (index, width) in widths.iter().enumerate() {
        if index > 0 {
            out.push_str(" | ");
        }
        let cell = cells
            .get(index)
            .map(|runs| markdown::plain(runs))
            .unwrap_or_default();
        out.push_str(&cell);
        let missing = width.saturating_sub(cell.chars().count());
        out.push_str(&" ".repeat(missing));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::LocaleRegistry;

    fn fences(markdown: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        let mut current = Vec::new();
        for line in markdown.lines() {
            if line.trim().starts_with("```") {
                if inside {
                    out.push(current.join("\n"));
                    current.clear();
                    inside = false;
                } else {
                    inside = true;
                }
                continue;
            }
            if inside {
                current.push(line);
            }
        }
        out
    }

    #[test]
    fn localized_manuals_have_valid_crayon_blocks() {
        let registry = LocaleRegistry::embedded();
        for code in [
            "en", "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi",
        ] {
            let locale = registry.resolve(code).expect("locale");
            let blocks = fences(manual_text(&locale));
            assert!(blocks.len() >= 10, "{code}");
            for (index, block) in blocks.iter().enumerate() {
                if code != "en" {
                    assert!(
                        block.trim_start().starts_with(&format!("-- locale {code}")),
                        "{code} block {index} is missing its directive"
                    );
                }
                crate::crayon_lang::transpile(block, registry, None).unwrap_or_else(|error| {
                    panic!("{code} block {index} does not transpile: {}", error.message)
                });
            }
        }
    }

    #[test]
    fn localized_references_preserve_the_english_code_blocks() {
        let registry = LocaleRegistry::embedded();
        let english = fences(reference_text(&registry.english()));
        assert!(english.len() >= 7);
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi",
        ] {
            let locale = registry.resolve(code).expect("locale");
            let translated = reference_text(&locale);
            assert_ne!(translated, reference_text(&registry.english()), "{code}");
            assert_eq!(fences(translated), english, "{code}");
            assert!(crate::markdown::parse(translated).len() > 20, "{code}");
        }
    }

    #[test]
    fn english_is_the_manual_and_reference_fallback() {
        let registry = LocaleRegistry::embedded();
        let english = registry.english();
        assert_eq!(manual_text(&english), include_str!("../assets/manual.md"));
        assert_eq!(reference_text(&english), include_str!("../docs/API.md"));
    }

    fn structure(markdown: &str) -> (usize, usize, usize) {
        let headings = markdown
            .lines()
            .filter(|line| line.trim_start().starts_with('#'))
            .count();
        let bullets = markdown
            .lines()
            .filter(|line| line.trim_start().starts_with("- "))
            .count();
        (headings, bullets, fences(markdown).len())
    }

    #[test]
    fn localized_documents_keep_the_english_structure() {
        let registry = LocaleRegistry::embedded();
        let english_manual = structure(manual_text(&registry.english()));
        let english_reference = structure(reference_text(&registry.english()));
        for code in [
            "fr", "es", "it", "de", "ru", "nl", "pt", "nb", "sv", "da", "fi",
        ] {
            let locale = registry.resolve(code).expect("locale");
            assert_eq!(
                structure(manual_text(&locale)).0,
                english_manual.0,
                "{code} manual headings"
            );
            assert_eq!(
                structure(manual_text(&locale)).2,
                english_manual.2,
                "{code} manual fences"
            );
            assert_eq!(
                structure(reference_text(&locale)),
                english_reference,
                "{code} reference structure"
            );
        }
    }
}
