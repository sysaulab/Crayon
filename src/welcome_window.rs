//! Native macOS welcome window (AppKit). Only compiled on macOS.
//!
//! Two scrollable columns: the user's scripts in Documents/Crayon and the
//! included games, tutorial, and API reference. Included originals are
//! read-only; editing them copies the script and its `<stem>.*` assets first.

use std::cell::{OnceCell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBackingStoreType, NSBorderType, NSButton, NSCellImagePosition,
    NSColor, NSFont, NSImage, NSImageNameShareTemplate, NSImageNameTouchBarDeleteTemplate,
    NSImageScaling, NSLayoutConstraint, NSScrollView, NSStackView, NSTextField,
    NSUserInterfaceLayoutOrientation, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize,
    NSString,
};
use winit::event_loop::EventLoopProxy;

use crate::editor::Language;
use crate::menu::UserEvent;
use crate::welcome::{WelcomeAction, WelcomeEntry, WelcomeSnapshot};

const WIDTH: f64 = 900.0;
const HEIGHT: f64 = 680.0;
const MIN_WIDTH: f64 = 560.0;
const MIN_HEIGHT: f64 = 460.0;
const MARGIN: f64 = 28.0;
const ROW_HEIGHT: f64 = 40.0;
const ROW_STRIDE: f64 = 44.0;
const SHARE_SIZE: f64 = 24.0;
const SHARE_INSET: f64 = 6.0;
const COLUMN_GAP: f64 = 20.0;

#[derive(Default)]
struct ColumnIvars;

define_class!(
    // SAFETY: NSView has no subclassing requirements for this simple flipped
    // container; it owns no additional ivars.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ColumnIvars]
    struct WelcomeColumnView;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for WelcomeColumnView {}

    impl WelcomeColumnView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl WelcomeColumnView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ColumnIvars);
        // SAFETY: NSObject's init initializes the view.
        unsafe { msg_send![super(this), init] }
    }
}

#[derive(Default)]
struct WelcomeIvars {
    proxy: Option<EventLoopProxy<UserEvent>>,
    window: OnceCell<Retained<NSWindow>>,
    title: OnceCell<Retained<NSTextField>>,
    subtitle: OnceCell<Retained<NSTextField>>,
    new_crayon: OnceCell<Retained<NSButton>>,
    new_lua: OnceCell<Retained<NSButton>>,
    open: OnceCell<Retained<NSButton>>,
    settings: OnceCell<Retained<NSButton>>,
    open_folder: OnceCell<Retained<NSButton>>,
    user_heading: OnceCell<Retained<NSTextField>>,
    included_heading: OnceCell<Retained<NSTextField>>,
    copy_hint: OnceCell<Retained<NSTextField>>,
    user_scroll: OnceCell<Retained<NSScrollView>>,
    included_scroll: OnceCell<Retained<NSScrollView>>,
    user_doc: OnceCell<Retained<WelcomeColumnView>>,
    included_doc: OnceCell<Retained<WelcomeColumnView>>,
    row_actions: RefCell<Vec<WelcomeAction>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the controller does
    // not implement Drop (its ivars are released by the generated class).
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = WelcomeIvars]
    struct WelcomeController;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for WelcomeController {}

    // SAFETY: NSWindowDelegate has no safety requirements.
    unsafe impl NSWindowDelegate for WelcomeController {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            self.send_event(UserEvent::WelcomeClosed);
        }

        #[unsafe(method(windowDidResize:))]
        fn window_did_resize(&self, _notification: &NSNotification) {
            // Reflow frames only; rebuilding rows here would steal clicks and
            // reset scroll positions while the user drags the window.
            self.reflow_columns();
        }
    }

    impl WelcomeController {
        #[unsafe(method(newCrayon:))]
        fn new_crayon(&self, _sender: &AnyObject) {
            self.send_event(UserEvent::Welcome(WelcomeAction::New(Language::Crayon)));
        }

        #[unsafe(method(newLua:))]
        fn new_lua(&self, _sender: &AnyObject) {
            self.send_event(UserEvent::Welcome(WelcomeAction::New(Language::Lua)));
        }

        #[unsafe(method(openDocument:))]
        fn open_document(&self, _sender: &AnyObject) {
            self.send_event(UserEvent::Welcome(WelcomeAction::Open));
        }

        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: &AnyObject) {
            self.send_event(UserEvent::Welcome(WelcomeAction::Settings));
        }

        #[unsafe(method(openFolder:))]
        fn open_folder(&self, _sender: &AnyObject) {
            self.send_event(UserEvent::Welcome(WelcomeAction::OpenFolder));
        }

        #[unsafe(method(openEntry:))]
        fn open_entry(&self, sender: &NSButton) {
            let index = sender.tag();
            if index < 0 {
                return;
            }
            if let Some(action) = self
                .ivars()
                .row_actions
                .borrow()
                .get(index as usize)
                .cloned()
            {
                self.send_event(UserEvent::Welcome(action));
            }
        }

        #[unsafe(method(shareEntry:))]
        fn share_entry(&self, sender: &NSButton) {
            let index = sender.tag();
            if index < 0 {
                return;
            }
            if let Some(WelcomeAction::OpenPath(path)) = self
                .ivars()
                .row_actions
                .borrow()
                .get(index as usize)
                .cloned()
            {
                self.send_event(UserEvent::Welcome(WelcomeAction::Share(path)));
            }
        }

        #[unsafe(method(deleteEntry:))]
        fn delete_entry(&self, sender: &NSButton) {
            let index = sender.tag();
            if index < 0 {
                return;
            }
            if let Some(WelcomeAction::OpenPath(path)) = self
                .ivars()
                .row_actions
                .borrow()
                .get(index as usize)
                .cloned()
            {
                self.send_event(UserEvent::Welcome(WelcomeAction::Delete(path)));
            }
        }
    }
);

impl WelcomeController {
    fn new(
        mtm: MainThreadMarker,
        proxy: EventLoopProxy<UserEvent>,
        snapshot: &WelcomeSnapshot,
    ) -> Retained<Self> {
        let ivars = WelcomeIvars {
            proxy: Some(proxy),
            ..Default::default()
        };
        let this = Self::alloc(mtm).set_ivars(ivars);
        // SAFETY: NSObject's init has no arguments and initializes the object.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let window = build_window(&this, snapshot);
        let _ = this.ivars().window.set(window);
        this
    }

    fn show(&self, snapshot: &WelcomeSnapshot) {
        self.refresh(snapshot);
        if let Some(window) = self.ivars().window.get() {
            window.makeKeyAndOrderFront(None);
            if let Some(content) = window.contentView() {
                content.layoutSubtreeIfNeeded();
            }
            // The first refresh can happen before the scroll views have a real
            // content width; rebuild once the window is on screen.
            self.refresh(snapshot);
        }
    }

    fn close(&self) {
        if let Some(window) = self.ivars().window.get() {
            window.performClose(None);
        }
    }

    fn window_is_key(&self) -> bool {
        self.ivars()
            .window
            .get()
            .is_some_and(|window| window.isKeyWindow())
    }

    fn shutdown(&self) {
        if let Some(window) = self.ivars().window.get() {
            window.setDelegate(None);
            window.orderOut(None);
        }
    }

    fn send_event(&self, event: UserEvent) {
        if let Some(proxy) = &self.ivars().proxy {
            let _ = proxy.send_event(event);
        }
    }

    /// Keep every row as wide as its scroll viewport and grow/shrink the
    /// document to fit, without rebuilding buttons.
    fn reflow_columns(&self) {
        for (scroll, doc) in [
            (self.ivars().user_scroll.get(), self.ivars().user_doc.get()),
            (
                self.ivars().included_scroll.get(),
                self.ivars().included_doc.get(),
            ),
        ] {
            let (Some(scroll), Some(doc)) = (scroll, doc) else {
                continue;
            };
            let width = column_width(scroll);
            let viewport_height = scroll.contentSize().height.max(1.0);
            let mut content_height = 1.0f64;
            for view in doc.subviews().iter() {
                let mut frame = view.frame();
                frame.size.width = width;
                view.setFrame(frame);
                content_height = content_height.max(frame.origin.y + frame.size.height);
            }
            doc.setFrameSize(NSSize::new(width, content_height.max(viewport_height)));
        }
    }

    fn refresh(&self, snapshot: &WelcomeSnapshot) {
        if let Some(window) = self.ivars().window.get() {
            window.setTitle(&NSString::from_str(&snapshot.title));
        }
        set_text(&self.ivars().title, &snapshot.title);
        set_text(&self.ivars().subtitle, &snapshot.subtitle);
        set_button(&self.ivars().new_crayon, &snapshot.new_crayon);
        set_button(&self.ivars().new_lua, &snapshot.new_lua);
        set_button(&self.ivars().open, &snapshot.open);
        set_button(&self.ivars().settings, &snapshot.settings);
        set_button(&self.ivars().open_folder, &snapshot.open_folder);
        set_text(&self.ivars().user_heading, &snapshot.user_scripts_label);
        set_text(&self.ivars().included_heading, &snapshot.included_label);
        set_text(&self.ivars().copy_hint, &snapshot.copy_hint);

        let target: &AnyObject = self.as_super();
        let mtm = self.mtm();
        let mut actions = Vec::new();
        if let (Some(scroll), Some(doc)) =
            (self.ivars().user_scroll.get(), self.ivars().user_doc.get())
        {
            rebuild_column(
                mtm,
                scroll,
                doc,
                &snapshot.user_scripts,
                &snapshot.user_scripts_empty,
                target,
                &mut actions,
                Some(&snapshot.share),
                Some(&snapshot.delete),
            );
        }
        if let (Some(scroll), Some(doc)) = (
            self.ivars().included_scroll.get(),
            self.ivars().included_doc.get(),
        ) {
            rebuild_column(
                mtm,
                scroll,
                doc,
                &snapshot.included,
                "",
                target,
                &mut actions,
                None,
                None,
            );
        }
        *self.ivars().row_actions.borrow_mut() = actions;
    }
}

pub struct WelcomeWindow {
    controller: Retained<WelcomeController>,
}

impl WelcomeWindow {
    pub fn new(proxy: EventLoopProxy<UserEvent>, snapshot: &WelcomeSnapshot) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        Some(Self {
            controller: WelcomeController::new(mtm, proxy, snapshot),
        })
    }

    pub fn show(&self, snapshot: &WelcomeSnapshot) {
        self.controller.show(snapshot);
    }

    pub fn refresh(&self, snapshot: &WelcomeSnapshot) {
        self.controller.refresh(snapshot);
    }

    pub fn close(&self) {
        self.controller.close();
    }

    pub fn is_key(&self) -> bool {
        self.controller.window_is_key()
    }

    pub fn shutdown(self) {
        self.controller.shutdown();
    }
}

fn build_window(controller: &WelcomeController, snapshot: &WelcomeSnapshot) -> Retained<NSWindow> {
    let mtm = controller.mtm();
    let target: &AnyObject = controller.as_super();
    // SAFETY: NSWindow's designated initializer; the window is kept alive by the
    // controller and released manually, so it must not auto-release.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(WIDTH, HEIGHT)),
            NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Miniaturizable
                | NSWindowStyleMask::Resizable,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: the window is owned by the controller for the app's lifetime.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setContentMinSize(NSSize::new(MIN_WIDTH, MIN_HEIGHT));
    window.setTitle(&NSString::from_str(&snapshot.title));
    window.setDelegate(Some(ProtocolObject::from_ref(controller)));

    let content = window
        .contentView()
        .expect("a welcome window must have a content view");

    let title = label(&snapshot.title, 28.0, true, mtm);
    let subtitle = label(&snapshot.subtitle, 13.0, false, mtm);
    let new_crayon = button(&snapshot.new_crayon, target, sel!(newCrayon:), mtm);
    let new_lua = button(&snapshot.new_lua, target, sel!(newLua:), mtm);
    let open = button(&snapshot.open, target, sel!(openDocument:), mtm);
    let settings = button(&snapshot.settings, target, sel!(openSettings:), mtm);
    let open_folder = button(&snapshot.open_folder, target, sel!(openFolder:), mtm);
    let user_heading = label(&snapshot.user_scripts_label, 13.0, true, mtm);
    let included_heading = label(&snapshot.included_label, 13.0, true, mtm);
    let copy_hint = muted(&snapshot.copy_hint, 11.0, mtm);

    let actions = horizontal(&[&new_crayon, &new_lua, &open], mtm);
    let secondary = horizontal(&[&settings, &open_folder], mtm);
    let header = vertical(mtm);
    header.addArrangedSubview(&title);
    header.addArrangedSubview(&subtitle);
    header.setCustomSpacing_afterView(12.0, &subtitle);
    header.addArrangedSubview(&actions);
    header.addArrangedSubview(&secondary);
    header.setTranslatesAutoresizingMaskIntoConstraints(false);

    let footer = vertical(mtm);
    footer.addArrangedSubview(&copy_hint);
    footer.setTranslatesAutoresizingMaskIntoConstraints(false);

    let columns = NSView::new(mtm);
    columns.setTranslatesAutoresizingMaskIntoConstraints(false);
    let (left_column, user_scroll, user_doc) = build_column(mtm, &user_heading);
    let (right_column, included_scroll, included_doc) = build_column(mtm, &included_heading);
    columns.addSubview(&left_column);
    columns.addSubview(&right_column);

    content.addSubview(&header);
    content.addSubview(&columns);
    content.addSubview(&footer);

    let header_leading = header
        .leadingAnchor()
        .constraintEqualToAnchor_constant(&content.leadingAnchor(), MARGIN);
    let header_trailing = header
        .trailingAnchor()
        .constraintEqualToAnchor_constant(&content.trailingAnchor(), -MARGIN);
    let header_top = header
        .topAnchor()
        .constraintEqualToAnchor_constant(&content.topAnchor(), MARGIN * 0.5);
    let footer_leading = footer
        .leadingAnchor()
        .constraintEqualToAnchor_constant(&content.leadingAnchor(), MARGIN);
    let footer_trailing = footer
        .trailingAnchor()
        .constraintEqualToAnchor_constant(&content.trailingAnchor(), -MARGIN);
    let footer_bottom = footer
        .bottomAnchor()
        .constraintEqualToAnchor_constant(&content.bottomAnchor(), -MARGIN);
    let columns_leading = columns
        .leadingAnchor()
        .constraintEqualToAnchor_constant(&content.leadingAnchor(), MARGIN);
    let columns_trailing = columns
        .trailingAnchor()
        .constraintEqualToAnchor_constant(&content.trailingAnchor(), -MARGIN);
    let columns_top = columns
        .topAnchor()
        .constraintEqualToAnchor_constant(&header.bottomAnchor(), 16.0);
    let columns_bottom = columns
        .bottomAnchor()
        .constraintEqualToAnchor_constant(&footer.topAnchor(), -12.0);

    let left_leading = left_column
        .leadingAnchor()
        .constraintEqualToAnchor(&columns.leadingAnchor());
    let left_top = left_column
        .topAnchor()
        .constraintEqualToAnchor(&columns.topAnchor());
    let left_bottom = left_column
        .bottomAnchor()
        .constraintEqualToAnchor(&columns.bottomAnchor());
    let right_trailing = right_column
        .trailingAnchor()
        .constraintEqualToAnchor(&columns.trailingAnchor());
    let right_top = right_column
        .topAnchor()
        .constraintEqualToAnchor(&columns.topAnchor());
    let right_bottom = right_column
        .bottomAnchor()
        .constraintEqualToAnchor(&columns.bottomAnchor());
    let gap = right_column
        .leadingAnchor()
        .constraintEqualToAnchor_constant(&left_column.trailingAnchor(), COLUMN_GAP);
    let equal_width = left_column
        .widthAnchor()
        .constraintEqualToAnchor(&right_column.widthAnchor());

    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[
        &*header_leading,
        &*header_trailing,
        &*header_top,
        &*footer_leading,
        &*footer_trailing,
        &*footer_bottom,
        &*columns_leading,
        &*columns_trailing,
        &*columns_top,
        &*columns_bottom,
        &*left_leading,
        &*left_top,
        &*left_bottom,
        &*right_trailing,
        &*right_top,
        &*right_bottom,
        &*gap,
        &*equal_width,
    ]));

    let _ = controller.ivars().title.set(title);
    let _ = controller.ivars().subtitle.set(subtitle);
    let _ = controller.ivars().new_crayon.set(new_crayon);
    let _ = controller.ivars().new_lua.set(new_lua);
    let _ = controller.ivars().open.set(open);
    let _ = controller.ivars().settings.set(settings);
    let _ = controller.ivars().open_folder.set(open_folder);
    let _ = controller.ivars().user_heading.set(user_heading);
    let _ = controller.ivars().included_heading.set(included_heading);
    let _ = controller.ivars().copy_hint.set(copy_hint);
    let _ = controller.ivars().user_scroll.set(user_scroll);
    let _ = controller.ivars().included_scroll.set(included_scroll);
    let _ = controller.ivars().user_doc.set(user_doc);
    let _ = controller.ivars().included_doc.set(included_doc);

    window.center();
    window
}

fn build_column(
    mtm: MainThreadMarker,
    heading: &Retained<NSTextField>,
) -> (
    Retained<NSView>,
    Retained<NSScrollView>,
    Retained<WelcomeColumnView>,
) {
    let column = NSView::new(mtm);
    column.setTranslatesAutoresizingMaskIntoConstraints(false);
    heading.setTranslatesAutoresizingMaskIntoConstraints(false);
    column.addSubview(heading);

    let scroll = NSScrollView::new(mtm);
    scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setBorderType(NSBorderType::NoBorder);
    scroll.setDrawsBackground(false);
    column.addSubview(&scroll);

    let doc = WelcomeColumnView::new(mtm);
    doc.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    scroll.setDocumentView(Some(&doc));

    let heading_leading = heading
        .leadingAnchor()
        .constraintEqualToAnchor(&column.leadingAnchor());
    let heading_top = heading
        .topAnchor()
        .constraintEqualToAnchor(&column.topAnchor());
    let heading_trailing = heading
        .trailingAnchor()
        .constraintEqualToAnchor(&column.trailingAnchor());
    let scroll_leading = scroll
        .leadingAnchor()
        .constraintEqualToAnchor(&column.leadingAnchor());
    let scroll_trailing = scroll
        .trailingAnchor()
        .constraintEqualToAnchor(&column.trailingAnchor());
    let scroll_top = scroll
        .topAnchor()
        .constraintEqualToAnchor_constant(&heading.bottomAnchor(), 6.0);
    let scroll_bottom = scroll
        .bottomAnchor()
        .constraintEqualToAnchor(&column.bottomAnchor());
    let scroll_height = scroll
        .heightAnchor()
        .constraintGreaterThanOrEqualToConstant(120.0);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[
        &*heading_leading,
        &*heading_top,
        &*heading_trailing,
        &*scroll_leading,
        &*scroll_trailing,
        &*scroll_top,
        &*scroll_bottom,
        &*scroll_height,
    ]));

    (column, scroll, doc)
}

fn column_width(scroll: &NSScrollView) -> f64 {
    let size = scroll.contentSize();
    if size.width > 1.0 {
        size.width
    } else {
        scroll.frame().size.width.max(1.0)
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_column(
    mtm: MainThreadMarker,
    scroll: &NSScrollView,
    doc: &WelcomeColumnView,
    entries: &[WelcomeEntry],
    empty: &str,
    target: &AnyObject,
    actions: &mut Vec<WelcomeAction>,
    share_label: Option<&str>,
    delete_label: Option<&str>,
) {
    for view in doc.subviews().iter() {
        view.removeFromSuperview();
    }
    let width = column_width(scroll);
    let mut row = 0usize;
    if entries.is_empty() {
        if !empty.is_empty() {
            let label = muted(empty, 12.0, mtm);
            label.setFrame(NSRect::new(
                NSPoint::new(2.0, 4.0),
                NSSize::new((width - 4.0).max(1.0), 24.0),
            ));
            label.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
            doc.addSubview(&label);
        }
    } else {
        for entry in entries {
            let Some(action) = entry.action() else {
                continue;
            };
            // SAFETY: the target outlives the button and the selector is
            // implemented by the welcome controller.
            let button = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str(&entry.label),
                    Some(target),
                    Some(sel!(openEntry:)),
                    mtm,
                )
            };
            let action_index = actions.len();
            button.setTag(action_index as isize);
            button.setFrame(NSRect::new(
                NSPoint::new(0.0, row as f64 * ROW_STRIDE),
                NSSize::new(width, ROW_HEIGHT),
            ));
            button.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
            button.setAutoresizesSubviews(true);
            // A subview (not a sibling) so `reflow_columns`, which widens every
            // top-level row to the column width, leaves the icon right-aligned.
            if let Some(label) = share_label {
                if entry.is_shareable() {
                    if let Some(image) = unsafe { NSImage::imageNamed(NSImageNameShareTemplate) } {
                        // SAFETY: the target outlives the button and the
                        // selector is implemented by the controller.
                        let share_button = unsafe {
                            NSButton::buttonWithImage_target_action(
                                &image,
                                Some(target),
                                Some(sel!(shareEntry:)),
                                mtm,
                            )
                        };
                        share_button.setBordered(false);
                        share_button.setImagePosition(NSCellImagePosition::ImageOnly);
                        share_button.setTag(action_index as isize);
                        share_button.setToolTip(Some(&NSString::from_str(label)));
                        share_button.setFrame(NSRect::new(
                            NSPoint::new(
                                width - SHARE_SIZE - SHARE_INSET,
                                (ROW_HEIGHT - SHARE_SIZE) * 0.5,
                            ),
                            NSSize::new(SHARE_SIZE, SHARE_SIZE),
                        ));
                        share_button.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
                        button.addSubview(&share_button);
                    }
                }
            }
            if let Some(label) = delete_label {
                if entry.is_deletable() {
                    if let Some(image) =
                        unsafe { NSImage::imageNamed(NSImageNameTouchBarDeleteTemplate) }
                    {
                        // SAFETY: the target outlives the button and the
                        // selector is implemented by the controller.
                        let delete_button = unsafe {
                            NSButton::buttonWithImage_target_action(
                                &image,
                                Some(target),
                                Some(sel!(deleteEntry:)),
                                mtm,
                            )
                        };
                        delete_button.setBordered(false);
                        delete_button.setImagePosition(NSCellImagePosition::ImageOnly);
                        delete_button.setImageScaling(NSImageScaling::ScaleProportionallyDown);
                        let red = NSColor::systemRedColor();
                        delete_button.setContentTintColor(Some(&red));
                        delete_button.setTag(action_index as isize);
                        delete_button.setToolTip(Some(&NSString::from_str(label)));
                        delete_button.setFrame(NSRect::new(
                            NSPoint::new(
                                width - 2.0 * SHARE_SIZE - 2.0 * SHARE_INSET,
                                (ROW_HEIGHT - SHARE_SIZE) * 0.5,
                            ),
                            NSSize::new(SHARE_SIZE, SHARE_SIZE),
                        ));
                        delete_button
                            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
                        button.addSubview(&delete_button);
                    }
                }
            }
            doc.addSubview(&button);
            actions.push(action);
            row += 1;
        }
    }
    let content_height = (row as f64 * ROW_STRIDE).max(1.0);
    let viewport_height = scroll.contentSize().height.max(1.0);
    doc.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width, content_height.max(viewport_height)),
    ));
}

fn label(text: &str, size: f64, bold: bool, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    let font = if bold {
        NSFont::boldSystemFontOfSize(size)
    } else {
        NSFont::systemFontOfSize(size)
    };
    label.setFont(Some(&font));
    label
}

fn muted(text: &str, size: f64, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = label(text, size, false, mtm);
    label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    label
}

fn button(
    title: &str,
    target: &AnyObject,
    action: Sel,
    mtm: MainThreadMarker,
) -> Retained<NSButton> {
    // SAFETY: the target outlives the button and the selector is implemented.
    unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(action),
            mtm,
        )
    }
}

fn vertical(mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::new(mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
    stack.setSpacing(8.0);
    stack
}

fn horizontal(views: &[&NSView], mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setSpacing(8.0);
    stack
}

fn set_text(cell: &OnceCell<Retained<NSTextField>>, text: &str) {
    if let Some(label) = cell.get() {
        label.setStringValue(&NSString::from_str(text));
    }
}

fn set_button(cell: &OnceCell<Retained<NSButton>>, text: &str) {
    if let Some(button) = cell.get() {
        button.setTitle(&NSString::from_str(text));
    }
}
