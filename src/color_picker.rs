//! Native macOS color picker for the editor's Insert menu.
//!
//! Uses the shared `NSColorPanel` with a small accessory bar containing
//! explicit Insert and Cancel buttons, so choosing a color never inserts until
//! the user confirms.

use std::cell::{Cell, OnceCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSButton, NSColorPanel, NSColorPanelMode, NSColorSpace, NSView, NSWindowDelegate,
};
use objc2_foundation::{
    ns_string, MainThreadMarker, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect,
    NSSize, NSString,
};
use winit::event_loop::EventLoopProxy;

use crate::colors::rgb_from_unit;
use crate::i18n::LocaleData;
use crate::menu::UserEvent;

#[derive(Default)]
struct ColorPickerIvars {
    proxy: Option<EventLoopProxy<UserEvent>>,
    panel: OnceCell<Retained<NSColorPanel>>,
    insert_button: OnceCell<Retained<NSButton>>,
    cancel_button: OnceCell<Retained<NSButton>>,
    target_key: Cell<u64>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the controller does
    // not implement Drop (its ivars are released by the generated class).
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ColorPickerIvars]
    struct ColorPickerController;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for ColorPickerController {}

    // SAFETY: NSWindowDelegate has no safety requirements.
    unsafe impl NSWindowDelegate for ColorPickerController {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            self.send_event(UserEvent::ColorPickerClosed);
        }
    }

    impl ColorPickerController {
        #[unsafe(method(insertColor:))]
        fn insert_color(&self, _sender: &AnyObject) {
            self.commit();
        }

        #[unsafe(method(cancelColor:))]
        fn cancel_color(&self, _sender: &AnyObject) {
            self.cancel_panel();
        }
    }
);

impl ColorPickerController {
    fn send_event(&self, event: UserEvent) {
        if let Some(proxy) = &self.ivars().proxy {
            let _ = proxy.send_event(event);
        }
    }

    fn commit(&self) {
        let Some(panel) = self.ivars().panel.get() else {
            return;
        };
        let color = panel.color();
        let Some(color) = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) else {
            return;
        };
        let rgb = rgb_from_unit(
            color.redComponent(),
            color.greenComponent(),
            color.blueComponent(),
        );
        let window_key = self.ivars().target_key.get();
        self.send_event(UserEvent::ColorPicked { window_key, rgb });
        panel.orderOut(None);
    }

    fn cancel_panel(&self) {
        if let Some(panel) = self.ivars().panel.get() {
            panel.orderOut(None);
        }
        self.send_event(UserEvent::ColorPickerClosed);
    }

    fn set_labels(&self, locale: &LocaleData) {
        if let Some(panel) = self.ivars().panel.get() {
            panel.setTitle(&NSString::from_str(&locale.app_text("picker.title")));
        }
        if let Some(button) = self.ivars().insert_button.get() {
            button.setTitle(&NSString::from_str(&locale.app_text("picker.insert")));
        }
        if let Some(button) = self.ivars().cancel_button.get() {
            button.setTitle(&NSString::from_str(&locale.app_text("picker.cancel")));
        }
    }
}

pub struct ColorPickerWindow {
    controller: Retained<ColorPickerController>,
}

impl ColorPickerWindow {
    pub fn new(
        mtm: MainThreadMarker,
        proxy: EventLoopProxy<UserEvent>,
        locale: &LocaleData,
    ) -> Self {
        let controller = ColorPickerController::alloc(mtm).set_ivars(ColorPickerIvars {
            proxy: Some(proxy),
            ..Default::default()
        });
        // SAFETY: NSObject's init has no preconditions and returns the object.
        let controller: Retained<ColorPickerController> =
            unsafe { msg_send![super(controller), init] };

        let target: &AnyObject = controller.as_super();
        let panel = NSColorPanel::sharedColorPanel(mtm);
        // SAFETY: the shared panel lives for the app's lifetime.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setShowsAlpha(false);
        panel.setMode(NSColorPanelMode::Wheel);
        panel.setContinuous(false);
        panel.setTitle(&NSString::from_str(&locale.app_text("picker.title")));
        panel.setDelegate(Some(ProtocolObject::from_ref(&*controller)));

        let accessory = NSView::initWithFrame(
            NSView::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(250.0, 44.0)),
        );
        // SAFETY: the target outlives the buttons and the actions are implemented.
        let cancel = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(&locale.app_text("picker.cancel")),
                Some(target),
                Some(sel!(cancelColor:)),
                mtm,
            )
        };
        cancel.setFrame(NSRect::new(
            NSPoint::new(16.0, 8.0),
            NSSize::new(100.0, 28.0),
        ));
        // SAFETY: see above.
        let insert = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(&locale.app_text("picker.insert")),
                Some(target),
                Some(sel!(insertColor:)),
                mtm,
            )
        };
        insert.setFrame(NSRect::new(
            NSPoint::new(134.0, 8.0),
            NSSize::new(100.0, 28.0),
        ));
        insert.setKeyEquivalent(ns_string!("\r"));
        accessory.addSubview(&cancel);
        accessory.addSubview(&insert);
        panel.setAccessoryView(Some(&accessory));

        let _ = controller.ivars().panel.set(panel);
        let _ = controller.ivars().cancel_button.set(cancel);
        let _ = controller.ivars().insert_button.set(insert);

        Self { controller }
    }

    pub fn show(&self, locale: &LocaleData, target_key: u64) {
        self.controller.ivars().target_key.set(target_key);
        self.controller.set_labels(locale);
        if let Some(panel) = self.controller.ivars().panel.get() {
            panel.makeKeyAndOrderFront(None);
        }
    }

    pub fn set_locale(&self, locale: &LocaleData) {
        self.controller.set_labels(locale);
    }

    pub fn is_key(&self) -> bool {
        self.controller
            .ivars()
            .panel
            .get()
            .is_some_and(|panel| panel.isKeyWindow())
    }

    pub fn cancel(&self) {
        self.controller.cancel_panel();
    }

    pub fn shutdown(self) {
        if let Some(panel) = self.controller.ivars().panel.get() {
            panel.setDelegate(None);
            panel.setAccessoryView(None);
            panel.orderOut(None);
        }
    }
}
