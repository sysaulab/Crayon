//! Searchable X11 named-color palette for the editor's Insert menu (macOS).
//!
//! A small window with a search field, a native popup listing the matching
//! colors (name and hex), and explicit Insert/Cancel buttons. Selecting a color
//! never edits the document until Insert is pressed.

use std::cell::{Cell, OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBackingStoreType, NSButton, NSPopUpButton, NSSearchField,
    NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    ns_string, MainThreadMarker, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect,
    NSSize, NSString,
};
use winit::event_loop::EventLoopProxy;

use crate::colors::{ColorTable, NamedColor};
use crate::i18n::LocaleData;
use crate::menu::UserEvent;

const WIDTH: f64 = 430.0;
const HEIGHT: f64 = 190.0;
const PAD: f64 = 16.0;

#[derive(Default)]
struct ColorPaletteIvars {
    proxy: Option<EventLoopProxy<UserEvent>>,
    target_key: Cell<u64>,
    window: OnceCell<Retained<NSWindow>>,
    search: OnceCell<Retained<NSSearchField>>,
    popup: OnceCell<Retained<NSPopUpButton>>,
    insert_button: OnceCell<Retained<NSButton>>,
    cancel_button: OnceCell<Retained<NSButton>>,
    colors: RefCell<Vec<NamedColor>>,
    filtered: RefCell<Vec<usize>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the controller does
    // not implement Drop (its ivars are released by the generated class).
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ColorPaletteIvars]
    struct ColorPaletteController;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for ColorPaletteController {}

    // SAFETY: NSWindowDelegate has no safety requirements.
    unsafe impl NSWindowDelegate for ColorPaletteController {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            self.send_event(UserEvent::ColorPaletteClosed);
        }
    }

    impl ColorPaletteController {
        #[unsafe(method(searchChanged:))]
        fn search_changed(&self, _sender: &AnyObject) {
            let Some(search) = self.ivars().search.get() else {
                return;
            };
            self.apply_filter(&search.stringValue().to_string());
        }

        #[unsafe(method(insertSelected:))]
        fn insert_selected(&self, _sender: &AnyObject) {
            self.commit();
        }

        #[unsafe(method(cancelPalette:))]
        fn cancel_palette(&self, _sender: &AnyObject) {
            self.cancel();
        }
    }
);

impl ColorPaletteController {
    fn send_event(&self, event: UserEvent) {
        if let Some(proxy) = &self.ivars().proxy {
            let _ = proxy.send_event(event);
        }
    }

    fn apply_filter(&self, query: &str) {
        let colors = self.ivars().colors.borrow();
        let filtered = filter_colors(&colors, query);
        drop(colors);

        if let Some(popup) = self.ivars().popup.get() {
            popup.removeAllItems();
            for &index in &filtered {
                if let Some(color) = self.ivars().colors.borrow().get(index) {
                    popup.addItemWithTitle(&NSString::from_str(&color.label()));
                }
            }
            if !filtered.is_empty() {
                popup.selectItemAtIndex(0);
            }
        }
        *self.ivars().filtered.borrow_mut() = filtered;
    }

    fn commit(&self) {
        let Some(popup) = self.ivars().popup.get() else {
            return;
        };
        let index = popup.indexOfSelectedItem();
        if index < 0 {
            return;
        }
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let filtered = self.ivars().filtered.borrow();
        let Some(&color_index) = filtered.get(index) else {
            return;
        };
        let name = match self.ivars().colors.borrow().get(color_index) {
            Some(color) => color.name.clone(),
            None => return,
        };
        drop(filtered);
        let window_key = self.ivars().target_key.get();
        self.send_event(UserEvent::ColorNamePicked { window_key, name });
        if let Some(window) = self.ivars().window.get() {
            window.orderOut(None);
        }
    }

    fn cancel(&self) {
        if let Some(window) = self.ivars().window.get() {
            window.orderOut(None);
        }
        self.send_event(UserEvent::ColorPaletteClosed);
    }

    fn set_labels(&self, locale: &LocaleData) {
        if let Some(window) = self.ivars().window.get() {
            window.setTitle(&NSString::from_str(
                &locale.app_text("picker.color_by_name"),
            ));
        }
        if let Some(button) = self.ivars().insert_button.get() {
            button.setTitle(&NSString::from_str(&locale.app_text("picker.insert")));
        }
        if let Some(button) = self.ivars().cancel_button.get() {
            button.setTitle(&NSString::from_str(&locale.app_text("picker.cancel")));
        }
        if let Some(search) = self.ivars().search.get() {
            search
                .setPlaceholderString(Some(&NSString::from_str(&locale.app_text("picker.search"))));
        }
    }
}

pub struct ColorPaletteWindow {
    controller: Retained<ColorPaletteController>,
}

/// Indices of colors whose name or hex contains the case-insensitive query.
fn filter_colors(colors: &[NamedColor], query: &str) -> Vec<usize> {
    let query = query.trim().to_ascii_lowercase();
    colors
        .iter()
        .enumerate()
        .filter(|(_, color)| {
            query.is_empty()
                || color.name.to_ascii_lowercase().contains(&query)
                || color.hex().to_ascii_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect()
}

impl ColorPaletteWindow {
    pub fn new(
        mtm: MainThreadMarker,
        proxy: EventLoopProxy<UserEvent>,
        locale: &LocaleData,
    ) -> Self {
        let colors = ColorTable::load()
            .map(|table| table.unique_named_colors())
            .unwrap_or_default();
        let controller = ColorPaletteController::alloc(mtm).set_ivars(ColorPaletteIvars {
            proxy: Some(proxy),
            colors: RefCell::new(colors),
            ..Default::default()
        });
        // SAFETY: NSObject's init has no preconditions and returns the object.
        let controller: Retained<ColorPaletteController> =
            unsafe { msg_send![super(controller), init] };

        let target: &AnyObject = controller.as_super();
        // SAFETY: NSWindow's designated initializer; the window is kept alive by
        // the controller and released manually, so it must not auto-release.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, HEIGHT)),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the window is owned by the controller for the app's lifetime.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(
            &locale.app_text("picker.color_by_name"),
        ));
        window.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
        window.center();

        let content = window
            .contentView()
            .expect("a palette window must have a content view");

        let search = NSSearchField::new(mtm);
        search.setFrame(NSRect::new(
            NSPoint::new(PAD, HEIGHT - PAD - 28.0),
            NSSize::new(WIDTH - 2.0 * PAD, 28.0),
        ));
        search.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        search.setSendsWholeSearchString(false);
        search.setSendsSearchStringImmediately(true);
        search.setPlaceholderString(Some(&NSString::from_str(&locale.app_text("picker.search"))));
        // SAFETY: the target outlives the search field and the action exists.
        unsafe {
            search.setTarget(Some(target));
            search.setAction(Some(sel!(searchChanged:)));
        }

        let popup = NSPopUpButton::initWithFrame_pullsDown(
            NSPopUpButton::alloc(mtm),
            NSRect::new(
                NSPoint::new(PAD, HEIGHT - PAD - 28.0 - 12.0 - 30.0),
                NSSize::new(WIDTH - 2.0 * PAD, 30.0),
            ),
            false,
        );
        popup.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMaxYMargin,
        );

        // SAFETY: the target outlives the buttons and the actions are implemented.
        let cancel = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(&locale.app_text("picker.cancel")),
                Some(target),
                Some(sel!(cancelPalette:)),
                mtm,
            )
        };
        cancel.setFrame(NSRect::new(
            NSPoint::new(PAD, PAD),
            NSSize::new(100.0, 28.0),
        ));
        cancel.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMaxXMargin | NSAutoresizingMaskOptions::ViewMaxYMargin,
        );
        // SAFETY: see above.
        let insert = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(&locale.app_text("picker.insert")),
                Some(target),
                Some(sel!(insertSelected:)),
                mtm,
            )
        };
        insert.setFrame(NSRect::new(
            NSPoint::new(WIDTH - PAD - 100.0, PAD),
            NSSize::new(100.0, 28.0),
        ));
        insert.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin | NSAutoresizingMaskOptions::ViewMaxYMargin,
        );
        insert.setKeyEquivalent(ns_string!("\r"));

        content.addSubview(&search);
        content.addSubview(&popup);
        content.addSubview(&cancel);
        content.addSubview(&insert);

        let _ = controller.ivars().window.set(window);
        let _ = controller.ivars().search.set(search);
        let _ = controller.ivars().popup.set(popup);
        let _ = controller.ivars().cancel_button.set(cancel);
        let _ = controller.ivars().insert_button.set(insert);

        let palette = Self { controller };
        palette.controller.apply_filter("");
        palette
    }

    pub fn show(&self, locale: &LocaleData, target_key: u64) {
        self.controller.ivars().target_key.set(target_key);
        self.controller.set_labels(locale);
        if let Some(search) = self.controller.ivars().search.get() {
            search.setStringValue(ns_string!(""));
        }
        self.controller.apply_filter("");
        if let Some(window) = self.controller.ivars().window.get() {
            window.makeKeyAndOrderFront(None);
        }
    }

    pub fn set_locale(&self, locale: &LocaleData) {
        self.controller.set_labels(locale);
    }

    pub fn is_key(&self) -> bool {
        self.controller
            .ivars()
            .window
            .get()
            .is_some_and(|window| window.isKeyWindow())
    }

    pub fn cancel(&self) {
        self.controller.cancel();
    }

    pub fn shutdown(self) {
        if let Some(window) = self.controller.ivars().window.get() {
            window.setDelegate(None);
            window.orderOut(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> Vec<NamedColor> {
        vec![
            NamedColor {
                name: "red".into(),
                rgb: [255, 0, 0],
            },
            NamedColor {
                name: "green".into(),
                rgb: [0, 255, 0],
            },
            NamedColor {
                name: "light goldenrod yellow".into(),
                rgb: [250, 250, 210],
            },
        ]
    }

    #[test]
    fn search_matches_names_and_hex_case_insensitively() {
        let colors = colors();
        assert_eq!(filter_colors(&colors, ""), vec![0, 1, 2]);
        assert_eq!(filter_colors(&colors, "RED"), vec![0]);
        assert_eq!(filter_colors(&colors, "golden"), vec![2]);
        assert_eq!(filter_colors(&colors, "00ff"), vec![1]);
        assert_eq!(filter_colors(&colors, "  "), vec![0, 1, 2]);
        assert!(filter_colors(&colors, "no such color").is_empty());
    }
}
