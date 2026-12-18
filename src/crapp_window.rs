//! Native macOS `.crapp` application editor.
//!
//! Two surfaces share one in-memory model: a Project list (left) and an
//! Application Details form (right). The form never exposes TOML; every
//! manifest edit goes through a labelled control.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSAlertSecondButtonReturn, NSAutoresizingMaskOptions,
    NSBackingStoreType, NSButton, NSColor, NSDragOperation, NSDraggingDestination, NSDraggingInfo,
    NSFont, NSLayoutConstraint, NSPasteboardTypeFileURL, NSPopUpButton, NSScrollView, NSSplitView,
    NSStackView, NSTextAlignment, NSTextField, NSTokenField, NSUserInterfaceLayoutOrientation,
    NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    ns_string, MainThreadMarker, NSArray, NSNotification, NSObject, NSObjectProtocol, NSPoint,
    NSRect, NSSize, NSString, NSURL,
};
use winit::event_loop::EventLoopProxy;

use crate::crapp::{
    canonical_identifiers, now_timestamp, paths, CrappDocument, Entry, Localization, TreeRow,
    DEFAULT_ASSET_DIR,
};
use crate::i18n::LocaleData;
use crate::menu::{CrappEvent, UserEvent};

const WINDOW_WIDTH: f64 = 1040.0;
const WINDOW_HEIGHT: f64 = 760.0;
const SIDEBAR_WIDTH: f64 = 340.0;
const FORM_MARGIN: f64 = 18.0;
const LABEL_WIDTH: f64 = 132.0;

struct AliasRow {
    popup: Retained<NSPopUpButton>,
    aliases: Vec<Retained<NSTextField>>,
}

#[derive(Default)]
struct CrappListViewIvars {
    target: RefCell<Option<Weak<CrappController>>>,
    drop_row: Cell<Option<usize>>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements for this flipped list.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = CrappListViewIvars]
    struct CrappListView;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for CrappListView {}

    impl CrappListView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }

    unsafe impl NSDraggingDestination for CrappListView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(
            &self,
            sender: &ProtocolObject<dyn NSDraggingInfo>,
        ) -> NSDragOperation {
            self.update_drop_row(sender);
            NSDragOperation::Copy
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(
            &self,
            sender: &ProtocolObject<dyn NSDraggingInfo>,
        ) -> NSDragOperation {
            self.update_drop_row(sender);
            NSDragOperation::Copy
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare_for_drag_operation(
            &self,
            _sender: &ProtocolObject<dyn NSDraggingInfo>,
        ) -> objc2::runtime::Bool {
            true.into()
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(
            &self,
            sender: &ProtocolObject<dyn NSDraggingInfo>,
        ) -> objc2::runtime::Bool {
            let Some(controller) = self
                .ivars()
                .target
                .borrow()
                .as_ref()
                .and_then(|weak| weak.load())
            else {
                return false.into();
            };
            let pasteboard = sender.draggingPasteboard();
            let classes = NSArray::from_slice(&[NSURL::class()]);
            // SAFETY: NSURL is a valid pasteboard-reading class and the options
            // dictionary is optional.
            let Some(objects) = (unsafe {
                pasteboard.readObjectsForClasses_options(&classes, None)
            }) else {
                return false.into();
            };
            let mut paths = Vec::new();
            for object in objects.iter() {
                if let Ok(url) = object.downcast::<NSURL>() {
                    if let Some(path) = url.path() {
                        paths.push(PathBuf::from(path.to_string()));
                    }
                }
            }
            if paths.is_empty() {
                return false.into();
            }
            let row = self.ivars().drop_row.get();
            controller.import_dropped(paths, row);
            true.into()
        }
    }
);

impl CrappListView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(CrappListViewIvars::default());
        // SAFETY: NSObject's init initializes the view.
        unsafe { msg_send![super(this), init] }
    }

    fn set_target(&self, target: &CrappController) {
        *self.ivars().target.borrow_mut() = Some(Weak::from(target));
    }

    fn update_drop_row(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) {
        let point = self.convertPoint_fromView(sender.draggingLocation(), None);
        let row = (point.y.max(0.0) / 24.0).floor() as usize;
        let Some(controller) = self
            .ivars()
            .target
            .borrow()
            .as_ref()
            .and_then(|weak| weak.load())
        else {
            self.ivars().drop_row.set(None);
            return;
        };
        self.ivars()
            .drop_row
            .set((row < controller.row_count()).then_some(row));
    }
}

#[derive(Default)]
struct CrappIvars {
    proxy: Option<EventLoopProxy<UserEvent>>,
    window: OnceCell<Retained<NSWindow>>,
    document: RefCell<Option<CrappDocument>>,
    rows: RefCell<Vec<TreeRow>>,
    list: OnceCell<Retained<CrappListView>>,
    row_buttons: RefCell<Vec<Retained<NSButton>>>,
    selected_path: RefCell<Option<String>>,
    fields: RefCell<BTreeMap<&'static str, Retained<NSTextField>>>,
    tags: OnceCell<Retained<NSTokenField>>,
    authors: OnceCell<Retained<NSTokenField>>,
    default_locale: OnceCell<Retained<NSPopUpButton>>,
    supported_locales: OnceCell<Retained<NSTokenField>>,
    entry_value: OnceCell<Retained<NSTextField>>,
    icon_value: OnceCell<Retained<NSTextField>>,
    api_value: OnceCell<Retained<NSTextField>>,
    created_value: OnceCell<Retained<NSTextField>>,
    modified_value: OnceCell<Retained<NSTextField>>,
    status: OnceCell<Retained<NSTextField>>,
    save_button: OnceCell<Retained<NSButton>>,
    alias_rows: OnceCell<Retained<NSStackView>>,
    alias_controls: RefCell<Vec<AliasRow>>,
    locale: RefCell<Option<Arc<LocaleData>>>,
    refreshing: Cell<bool>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the controller does
    // not implement Drop (its ivars are released by the generated class).
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = CrappIvars]
    struct CrappController;

    // SAFETY: these protocols have no additional safety requirements.
    unsafe impl NSObjectProtocol for CrappController {}

    unsafe impl NSWindowDelegate for CrappController {
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _sender: &NSWindow) -> bool {
            self.confirm_close()
        }

        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _notification: &NSNotification) {
            self.send_event(CrappEvent::Closed);
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn window_did_become_key(&self, _notification: &NSNotification) {
            self.send_event(CrappEvent::Focused);
        }

        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _notification: &NSNotification) {
            self.send_event(CrappEvent::Blurred);
        }
    }

    impl CrappController {
        #[unsafe(method(selectRow:))]
        fn select_row(&self, sender: &NSButton) {
            let index = sender.tag() as usize;
            let path = self
                .ivars()
                .rows
                .borrow()
                .get(index)
                .map(|row| row.path.clone());
            *self.ivars().selected_path.borrow_mut() = path;
            self.refresh_tree();
        }

        #[unsafe(method(newFolder:))]
        fn new_folder(&self, _sender: &AnyObject) {
            self.do_new_folder();
        }

        #[unsafe(method(importFiles:))]
        fn import_files(&self, _sender: &AnyObject) {
            self.do_import_files();
        }

        #[unsafe(method(renameEntry:))]
        fn rename_entry(&self, _sender: &AnyObject) {
            self.do_rename();
        }

        #[unsafe(method(deleteEntry:))]
        fn delete_entry(&self, _sender: &AnyObject) {
            self.do_delete();
        }

        #[unsafe(method(setIcon:))]
        fn set_icon(&self, _sender: &AnyObject) {
            self.do_set_icon();
        }

        #[unsafe(method(moveEntry:))]
        fn move_entry(&self, _sender: &AnyObject) {
            self.do_move();
        }

        #[unsafe(method(saveNow:))]
        fn save_now(&self, _sender: &AnyObject) {
            self.do_save();
        }

        #[unsafe(method(chooseEntry:))]
        fn choose_entry(&self, _sender: &AnyObject) {
            self.do_choose_entry();
        }

        #[unsafe(method(chooseIcon:))]
        fn choose_icon(&self, _sender: &AnyObject) {
            self.do_choose_icon();
        }

        #[unsafe(method(clearIcon:))]
        fn clear_icon(&self, _sender: &AnyObject) {
            self.sync_form(true);
            self.with_document(|document| {
                document.project.manifest.meta.icon = None;
                document.mark_dirty();
                true
            });
        }

        #[unsafe(method(fieldChanged:))]
        fn field_changed(&self, _sender: &AnyObject) {
            self.sync_form(false);
        }

        #[unsafe(method(supportedChanged:))]
        fn supported_changed(&self, _sender: &AnyObject) {
            let requested = self
                .ivars()
                .supported_locales
                .get()
                .map(|field| split_tokens(&field.stringValue().to_string()))
                .unwrap_or_default();
            let (old, has_aliases) = match self.ivars().document.borrow().as_ref() {
                Some(document) => match &document.project.manifest.localization {
                    Some(localization) => {
                        let removed = localization
                            .supported
                            .iter()
                            .any(|old| {
                                !requested.iter().any(|new| {
                                    crate::crapp::normalized_language(old)
                                        == crate::crapp::normalized_language(new)
                                })
                            });
                        let has_aliases = localization.language.values().any(|translations| {
                            translations.keys().any(|locale| {
                                !requested.iter().any(|new| {
                                    crate::crapp::normalized_language(locale)
                                        == crate::crapp::normalized_language(new)
                                })
                            })
                        });
                        (removed, has_aliases)
                    }
                    None => (false, false),
                },
                None => (false, false),
            };
            if old && has_aliases
                && !self.confirm(
                    "Remove Language",
                    "Removing a language also removes its aliases. Continue?",
                )
            {
                if let Some(mtm) = MainThreadMarker::new() {
                    self.refresh_values(mtm);
                }
                return;
            }
            self.sync_form(false);
        }

        #[unsafe(method(aliasChanged:))]
        fn alias_changed(&self, _sender: &AnyObject) {
            self.sync_form(true);
        }

        #[unsafe(method(aliasRowChanged:))]
        fn alias_row_changed(&self, _sender: &AnyObject) {
            self.sync_form(true);
        }

        #[unsafe(method(addAliasRow:))]
        fn add_alias_row(&self, _sender: &AnyObject) {
            self.sync_form(true);
            let Some(mtm) = MainThreadMarker::new() else { return };
            let Some(next) = self.next_unused_canonical() else { return };
            self.with_document(|document| {
                let localization = document
                    .project
                    .manifest
                    .localization
                    .get_or_insert_with(|| Localization {
                        default: "en".to_string(),
                        supported: vec!["en".to_string()],
                        ..Default::default()
                    });
                localization.language.entry(next).or_default();
                document.mark_dirty();
                true
            });
            self.refresh_all(mtm);
        }

        #[unsafe(method(removeAliasRow:))]
        fn remove_alias_row(&self, sender: &NSButton) {
            let index = sender.tag() as usize;
            let canonical = self
                .ivars()
                .alias_controls
                .borrow()
                .get(index)
                .and_then(|row| row.popup.titleOfSelectedItem())
                .map(|title| title.to_string());
            let Some(canonical) = canonical else { return };
            self.sync_form(true);
            self.with_document(|document| {
                if let Some(localization) = &mut document.project.manifest.localization {
                    localization.language.remove(&canonical);
                }
                document.mark_dirty();
                true
            });
            if let Some(mtm) = MainThreadMarker::new() {
                self.refresh_all(mtm);
            }
        }

        #[unsafe(method(addLocalization:))]
        fn add_localization(&self, _sender: &AnyObject) {
            self.sync_form(true);
            if let Some(document) = self.ivars().document.borrow().as_ref() {
                if document.project.manifest.localization.is_some() {
                    return;
                }
            }
            self.with_document(|document| {
                document.project.manifest.localization = Some(Localization {
                    default: "en".to_string(),
                    supported: vec!["en".to_string()],
                    ..Default::default()
                });
                document.mark_dirty();
                true
            });
            if let Some(mtm) = MainThreadMarker::new() {
                self.refresh_all(mtm);
            }
        }

        #[unsafe(method(removeLocalization:))]
        fn remove_localization(&self, _sender: &AnyObject) {
            self.sync_form(true);
            if let Some(document) = self.ivars().document.borrow().as_ref() {
                if document.project.manifest.localization.is_none() {
                    return;
                }
            }
            let Some(mtm) = MainThreadMarker::new() else { return };
            if !self.confirm("Remove Localization", "Remove all language aliases?") {
                return;
            }
            self.with_document(|document| {
                document.project.manifest.localization = None;
                document.mark_dirty();
                true
            });
            self.refresh_all(mtm);
        }

        #[unsafe(method(addAuthor:))]
        fn add_author(&self, _sender: &AnyObject) {
            if let Some(field) = self.ivars().authors.get() {
                let current = field.stringValue().to_string();
                field.setStringValue(&NSString::from_str(&format!("{current}, ")));
            }
        }
    }
);

impl CrappController {
    fn new(
        mtm: MainThreadMarker,
        proxy: EventLoopProxy<UserEvent>,
        locale: Arc<LocaleData>,
        document: CrappDocument,
    ) -> Retained<Self> {
        let ivars = CrappIvars {
            proxy: Some(proxy),
            locale: RefCell::new(Some(locale)),
            document: RefCell::new(Some(document)),
            ..Default::default()
        };
        let this = Self::alloc(mtm).set_ivars(ivars);
        // SAFETY: NSObject's init initializes the controller.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let window = build_window(&this);
        let _ = this.ivars().window.set(window);
        this.refresh_all(mtm);
        this
    }

    fn send_event(&self, event: CrappEvent) {
        if let Some(proxy) = &self.ivars().proxy {
            let _ = proxy.send_event(UserEvent::Crapp(event));
        }
    }

    fn locale(&self) -> Arc<LocaleData> {
        self.ivars()
            .locale
            .borrow()
            .clone()
            .unwrap_or_else(|| Arc::new(LocaleData::english()))
    }

    fn text(&self, key: &str) -> String {
        self.locale().app_text(key)
    }

    fn with_document<T>(&self, f: impl FnOnce(&mut CrappDocument) -> T) -> Option<T> {
        let mut document = self.ivars().document.borrow_mut();
        let document = document.as_mut()?;
        Some(f(document))
    }

    fn selected_row(&self) -> Option<TreeRow> {
        let path = self.ivars().selected_path.borrow().clone()?;
        self.ivars()
            .rows
            .borrow()
            .iter()
            .find(|row| row.path == path)
            .cloned()
    }

    fn selected_directory(&self) -> String {
        let Some(row) = self.selected_row() else {
            return String::new();
        };
        if row.is_dir {
            row.path
        } else {
            paths::split_parent(&row.path).0.to_string()
        }
    }

    fn row_count(&self) -> usize {
        self.ivars().rows.borrow().len()
    }

    fn import_dropped(&self, paths: Vec<PathBuf>, row: Option<usize>) {
        self.sync_form(true);
        let target = match row.and_then(|index| self.ivars().rows.borrow().get(index).cloned()) {
            Some(row) if row.is_dir => row.path,
            Some(row) => paths::split_parent(&row.path).0.to_string(),
            None => DEFAULT_ASSET_DIR.to_string(),
        };
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let mut imported = 0;
        for path in paths {
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                self.alert(
                    "Import Files",
                    &format!("could not read '{}'", path.display()),
                );
                continue;
            };
            let result =
                self.with_document(|document| document.project.import_file(&target, name, bytes));
            match result {
                Some(Ok(_)) => imported += 1,
                Some(Err(error)) => self.alert("Import Files", &error.to_string()),
                None => {}
            }
        }
        if imported > 0 {
            if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                document.mark_dirty();
            }
            self.refresh_all(mtm);
        }
    }

    fn next_unused_canonical(&self) -> Option<String> {
        let used: BTreeSet<String> = self
            .ivars()
            .document
            .borrow()
            .as_ref()
            .and_then(|document| document.project.manifest.localization.as_ref())
            .map(|localization| localization.language.keys().cloned().collect())
            .unwrap_or_default();
        canonical_identifiers()
            .iter()
            .find(|word| !used.contains(**word))
            .map(|word| word.to_string())
    }

    fn refresh_all(&self, mtm: MainThreadMarker) {
        self.refresh_title();
        self.refresh_tree();
        self.refresh_values(mtm);
        self.update_status();
    }

    fn refresh_title(&self) {
        let Some(window) = self.ivars().window.get() else {
            return;
        };
        let (title, dirty) = self
            .ivars()
            .document
            .borrow()
            .as_ref()
            .map(|document| {
                let name = document
                    .path
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| self.text("crapp.window_title"));
                (
                    format!("{} — {}", name, self.text("crapp.window_title")),
                    document.dirty,
                )
            })
            .unwrap_or_else(|| (self.text("crapp.window_title"), false));
        window.setTitle(&NSString::from_str(&title));
        window.setDocumentEdited(dirty);
    }

    fn refresh_tree(&self) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let rows = self
            .ivars()
            .document
            .borrow()
            .as_ref()
            .map(|document| document.project.tree())
            .unwrap_or_default();
        *self.ivars().rows.borrow_mut() = rows.clone();
        let Some(list) = self.ivars().list.get() else {
            return;
        };
        for view in list.subviews().iter() {
            view.removeFromSuperview();
        }
        let selected = self.ivars().selected_path.borrow().clone();
        let width = list.bounds().size.width.max(SIDEBAR_WIDTH);
        let mut buttons = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let icon = if row.is_dir { "📁" } else { "📄" };
            let size = if row.is_dir {
                String::new()
            } else {
                format!("  {}", human_size(row.size))
            };
            let reference = match row.reference {
                Some("entry") => "  • entry",
                Some("icon") => "  • icon",
                _ => "",
            };
            let title = format!(
                "{}{icon} {}{size}{reference}",
                "    ".repeat(row.depth),
                row.name
            );
            let button = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str(&title),
                    Some(self.as_super()),
                    Some(sel!(selectRow:)),
                    mtm,
                )
            };
            button.setBordered(false);
            button.setAlignment(NSTextAlignment::Left);
            let font = if selected.as_deref() == Some(row.path.as_str()) {
                NSFont::boldSystemFontOfSize(12.0)
            } else {
                NSFont::systemFontOfSize(12.0)
            };
            button.setFont(Some(&font));
            button.setTag(index as isize);
            let indent = row.depth as f64 * 16.0;
            button.setFrame(NSRect::new(
                NSPoint::new(6.0 + indent, index as f64 * 24.0),
                NSSize::new((width - 12.0 - indent).max(80.0), 22.0),
            ));
            list.addSubview(&button);
            buttons.push(button);
        }
        list.setFrameSize(NSSize::new(width, (rows.len() as f64 * 24.0).max(1.0)));
        *self.ivars().row_buttons.borrow_mut() = buttons;
    }

    fn refresh_values(&self, mtm: MainThreadMarker) {
        self.ivars().refreshing.set(true);
        if let Some(document) = self.ivars().document.borrow().as_ref() {
            let manifest = &document.project.manifest;
            for (key, field) in self.ivars().fields.borrow().iter() {
                let value = match *key {
                    "id" => manifest.app.id.as_str(),
                    "name" => manifest.app.name.as_str(),
                    "version" => manifest.app.version.as_str(),
                    "description" => manifest.app.description.as_str(),
                    "license" => manifest.meta.license.as_deref().unwrap_or(""),
                    "min_host" => manifest.meta.min_host.as_deref().unwrap_or(""),
                    _ => "",
                };
                field.setStringValue(&NSString::from_str(value));
            }
            if let Some(field) = self.ivars().tags.get() {
                field.setStringValue(&NSString::from_str(&manifest.meta.tags.join(", ")));
            }
            if let Some(field) = self.ivars().authors.get() {
                field.setStringValue(&NSString::from_str(&manifest.meta.authors.join(", ")));
            }
            if let Some(field) = self.ivars().entry_value.get() {
                field.setStringValue(&NSString::from_str(&manifest.meta.entry));
            }
            if let Some(field) = self.ivars().icon_value.get() {
                field.setStringValue(&NSString::from_str(
                    manifest.meta.icon.as_deref().unwrap_or(""),
                ));
            }
            if let Some(field) = self.ivars().api_value.get() {
                field.setStringValue(&NSString::from_str(&manifest.api_version.to_string()));
            }
            if let Some(field) = self.ivars().created_value.get() {
                field.setStringValue(&NSString::from_str(&manifest.meta.created));
            }
            if let Some(field) = self.ivars().modified_value.get() {
                field.setStringValue(&NSString::from_str(&manifest.meta.modified));
            }
            if let Some(localization) = &manifest.localization {
                if let Some(popup) = self.ivars().default_locale.get() {
                    popup.removeAllItems();
                    for locale in &localization.supported {
                        popup.addItemWithTitle(&NSString::from_str(locale));
                    }
                    if popup.numberOfItems() == 0 {
                        popup.addItemWithTitle(ns_string!("en"));
                    }
                    popup.selectItemWithTitle(&NSString::from_str(&localization.default));
                    if popup.titleOfSelectedItem().is_none() {
                        popup.selectItemAtIndex(0);
                    }
                }
                if let Some(field) = self.ivars().supported_locales.get() {
                    field.setStringValue(&NSString::from_str(&localization.supported.join(", ")));
                }
            } else {
                if let Some(popup) = self.ivars().default_locale.get() {
                    popup.removeAllItems();
                    popup.addItemWithTitle(ns_string!("en"));
                    popup.selectItemAtIndex(0);
                }
                if let Some(field) = self.ivars().supported_locales.get() {
                    field.setStringValue(ns_string!(""));
                }
            }
            self.refresh_alias_rows(mtm, manifest);
        }
        self.ivars().refreshing.set(false);
    }

    fn refresh_alias_rows(&self, mtm: MainThreadMarker, manifest: &crate::crapp::Manifest) {
        let Some(stack) = self.ivars().alias_rows.get() else {
            return;
        };
        for view in stack.arrangedSubviews().iter() {
            stack.removeArrangedSubview(&view);
            view.removeFromSuperview();
        }
        self.ivars().alias_controls.borrow_mut().clear();

        let Some(localization) = &manifest.localization else {
            return;
        };
        let mut canonicals: BTreeSet<String> = canonical_identifiers()
            .iter()
            .map(|word| word.to_string())
            .collect();
        canonicals.extend(localization.language.keys().cloned());
        for (index, (canonical, translations)) in localization.language.iter().enumerate() {
            let row = NSStackView::new(mtm);
            row.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
            row.setSpacing(6.0);

            let popup = NSPopUpButton::new(mtm);
            for word in &canonicals {
                if word == canonical || !localization.language.contains_key(word) {
                    popup.addItemWithTitle(&NSString::from_str(word));
                }
            }
            popup.selectItemWithTitle(&NSString::from_str(canonical));
            popup.setTag(index as isize);
            unsafe {
                popup.setTarget(Some(self.as_super()));
                popup.setAction(Some(sel!(aliasRowChanged:)));
            }
            row.addArrangedSubview(&popup);

            let mut aliases = Vec::new();
            for (locale_index, locale) in localization.supported.iter().enumerate() {
                let field = editable_field(
                    translations.get(locale).map(String::as_str).unwrap_or(""),
                    self.as_super(),
                    sel!(aliasChanged:),
                    mtm,
                );
                let tag = (index * 100 + locale_index) as isize;
                field.setTag(tag);
                let width = field
                    .widthAnchor()
                    .constraintGreaterThanOrEqualToConstant(96.0);
                NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*width]));
                row.addArrangedSubview(&field);
                aliases.push(field);
            }
            let remove = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str(&self.text("crapp.remove")),
                    Some(self.as_super()),
                    Some(sel!(removeAliasRow:)),
                    mtm,
                )
            };
            remove.setTag(index as isize);
            row.addArrangedSubview(&remove);
            stack.addArrangedSubview(&row);
            self.ivars()
                .alias_controls
                .borrow_mut()
                .push(AliasRow { popup, aliases });
        }
    }

    fn update_status(&self) {
        let (status, can_save) = match self.ivars().document.borrow().as_ref() {
            Some(document) => {
                let report = document.project.validate();
                let text = if let Some(issue) = report.first_error() {
                    format!("{}: {}", issue.field, issue.message)
                } else {
                    report
                        .warnings()
                        .map(|issue| issue.message.as_str())
                        .collect::<Vec<_>>()
                        .join("  •  ")
                };
                (
                    if text.is_empty() { String::new() } else { text },
                    !report.has_errors(),
                )
            }
            None => (String::new(), false),
        };
        if let Some(field) = self.ivars().status.get() {
            field.setStringValue(&NSString::from_str(&status));
        }
        if let Some(button) = self.ivars().save_button.get() {
            button.setEnabled(can_save);
        }
        self.send_event(CrappEvent::StateChanged { can_save });
    }

    fn sync_form(&self, aliases: bool) {
        if self.ivars().refreshing.get() {
            return;
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let mut changed = false;
        self.with_document(|document| {
            let before = document.project.manifest.clone();
            let manifest = &mut document.project.manifest;
            for (key, field) in self.ivars().fields.borrow().iter() {
                let value = field.stringValue().to_string();
                match *key {
                    "id" => manifest.app.id = value.trim().to_string(),
                    "name" => manifest.app.name = value.trim().to_string(),
                    "version" => manifest.app.version = value.trim().to_string(),
                    "description" => manifest.app.description = value.trim().to_string(),
                    "license" => {
                        manifest.meta.license = non_empty(value.trim());
                    }
                    "min_host" => {
                        manifest.meta.min_host = non_empty(value.trim());
                    }
                    _ => {}
                }
            }
            if let Some(field) = self.ivars().tags.get() {
                manifest.meta.tags = split_tokens(&field.stringValue().to_string());
            }
            if let Some(field) = self.ivars().authors.get() {
                manifest.meta.authors = split_tokens(&field.stringValue().to_string());
            }

            let default = self
                .ivars()
                .default_locale
                .get()
                .and_then(|popup| popup.titleOfSelectedItem())
                .map(|title| title.to_string())
                .unwrap_or_default();
            let supported = self
                .ivars()
                .supported_locales
                .get()
                .map(|field| split_tokens(&field.stringValue().to_string()))
                .unwrap_or_default();
            if manifest.localization.is_some() || !supported.is_empty() {
                let localization = manifest.localization.get_or_insert_with(|| Localization {
                    default: "en".to_string(),
                    supported: vec!["en".to_string()],
                    ..Default::default()
                });
                let supported_now = supported
                    .iter()
                    .filter_map(|tag| crate::crapp::normalized_language(tag))
                    .collect::<BTreeSet<_>>();
                localization.supported = supported;
                localization.language.retain(|_, translations| {
                    translations.retain(|locale, _| {
                        crate::crapp::normalized_language(locale)
                            .is_some_and(|locale| supported_now.contains(&locale))
                    });
                    !translations.is_empty()
                });
                let default_key = crate::crapp::normalized_language(default.trim());
                localization.default = if default_key
                    .as_ref()
                    .is_some_and(|key| supported_now.contains(key))
                {
                    default.trim().to_string()
                } else {
                    localization
                        .supported
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "en".to_string())
                };
                if aliases {
                    let mut language = BTreeMap::new();
                    let supported_now = localization.supported.clone();
                    for row in self.ivars().alias_controls.borrow().iter() {
                        let canonical = row
                            .popup
                            .titleOfSelectedItem()
                            .map(|title| title.to_string())
                            .unwrap_or_default();
                        if canonical.is_empty() {
                            continue;
                        }
                        let mut translations = BTreeMap::new();
                        for (index, field) in row.aliases.iter().enumerate() {
                            let Some(locale) = supported_now.get(index) else {
                                continue;
                            };
                            let alias = field.stringValue().to_string();
                            if !alias.trim().is_empty() {
                                translations.insert(locale.clone(), alias.trim().to_string());
                            }
                        }
                        if !translations.is_empty() {
                            language.insert(canonical, translations);
                        }
                    }
                    localization.language = language;
                }
            }
            changed = before != *manifest;
            if changed {
                document.mark_dirty();
            }
        });
        if changed {
            self.refresh_title();
            self.refresh_tree();
            self.update_status();
        }
        if changed {
            self.refresh_values(mtm);
        }
    }

    fn do_new_folder(&self) {
        self.sync_form(true);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(name) = self.prompt("New Folder", "Folder name", "") else {
            return;
        };
        let parent = self.selected_directory();
        let result = self
            .with_document(|document| document.project.create_folder(&parent, &name).map(|_| true));
        match result {
            Some(Ok(_)) => {
                if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                    document.mark_dirty();
                }
                self.refresh_all(mtm);
            }
            Some(Err(error)) => self.alert("New Folder", &error.to_string()),
            None => {}
        }
    }

    fn do_import_files(&self) {
        self.sync_form(true);
        let files = rfd::FileDialog::new().pick_files().unwrap_or_default();
        if files.is_empty() {
            return;
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let mut target = self.selected_directory();
        if target.is_empty() {
            target = DEFAULT_ASSET_DIR.to_string();
        }
        let mut imported = 0usize;
        for path in files {
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(&path) else {
                self.alert(
                    "Import Files",
                    &format!("could not read '{}'", path.display()),
                );
                continue;
            };
            let result = self.with_document(|document| {
                if target.is_empty() {
                    document.project.import_file("", name, bytes)
                } else {
                    document.project.import_file(&target, name, bytes)
                }
            });
            match result {
                Some(Ok(_)) => imported += 1,
                Some(Err(error)) => self.alert("Import Files", &error.to_string()),
                None => {}
            }
        }
        if imported > 0 {
            if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                document.mark_dirty();
            }
            self.refresh_all(mtm);
        }
    }

    fn do_rename(&self) {
        self.sync_form(true);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(row) = self.selected_row() else {
            return;
        };
        let Some(name) = self.prompt("Rename", "New name", &row.name) else {
            return;
        };
        let result = self.with_document(|document| {
            document
                .project
                .rename_entry(&row.path, &name)
                .map(|_| true)
        });
        match result {
            Some(Ok(_)) => {
                if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                    document.mark_dirty();
                }
                self.refresh_all(mtm);
            }
            Some(Err(error)) => self.alert("Rename", &error.to_string()),
            None => {}
        }
    }

    fn do_delete(&self) {
        self.sync_form(true);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(row) = self.selected_row() else {
            return;
        };
        let result = self.with_document(|document| document.project.delete_entry(&row.path));
        match result {
            Some(Ok(())) => {
                if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                    document.mark_dirty();
                }
                self.refresh_all(mtm);
            }
            Some(Err(crate::crapp::ProjectError::Referenced { field, .. })) => {
                let message = format!("'{field}' references this entry. Clear it and delete?");
                if self.confirm("Delete Entry", &message) {
                    if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                        document.project.clear_reference(field);
                        let _ = document.project.delete_entry(&row.path);
                        document.mark_dirty();
                    }
                    self.refresh_all(mtm);
                }
            }
            Some(Err(error)) => self.alert("Delete Entry", &error.to_string()),
            None => {}
        }
    }

    fn do_set_icon(&self) {
        self.sync_form(true);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(row) = self.selected_row() else {
            return;
        };
        let result =
            self.with_document(|document| document.project.set_icon(&row.path).map(|_| true));
        match result {
            Some(Ok(_)) => {
                if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                    document.mark_dirty();
                }
                self.refresh_all(mtm);
            }
            Some(Err(error)) => self.alert("Set as Icon", &error.to_string()),
            None => {}
        }
    }

    fn do_move(&self) {
        self.sync_form(true);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(row) = self.selected_row() else {
            return;
        };
        let mut choices = vec!["(Top Level)".to_string()];
        choices.extend(
            self.ivars()
                .rows
                .borrow()
                .iter()
                .filter(|row| row.is_dir)
                .map(|row| row.path.clone()),
        );
        let Some(label) = self.pick_path("Move Entry", &choices) else {
            return;
        };
        let target = if label == "(Top Level)" {
            ""
        } else {
            label.as_str()
        };
        let result = self
            .with_document(|document| document.project.move_entry(&row.path, target).map(|_| true));
        match result {
            Some(Ok(_)) => {
                if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
                    document.mark_dirty();
                }
                self.refresh_all(mtm);
            }
            Some(Err(error)) => self.alert("Move Entry", &error.to_string()),
            None => {}
        }
    }

    fn do_choose_entry(&self) {
        self.sync_form(true);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let entries: Vec<String> = self
            .ivars()
            .document
            .borrow()
            .as_ref()
            .map(|document| {
                document
                    .project
                    .entries
                    .iter()
                    .filter_map(|(path, entry)| match entry {
                        Entry::File(_) => Some(path.clone()),
                        Entry::Dir => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let Some(path) = self.pick_path("Choose Entry File", &entries) else {
            return;
        };
        if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
            let _ = document.project.set_entry(&path);
            document.mark_dirty();
        }
        self.refresh_all(mtm);
    }

    fn do_choose_icon(&self) {
        self.sync_form(true);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let entries: Vec<String> = self
            .ivars()
            .document
            .borrow()
            .as_ref()
            .map(|document| {
                document
                    .project
                    .entries
                    .keys()
                    .filter(|path| paths::is_image_path(path))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let Some(path) = self.pick_path("Choose Icon", &entries) else {
            return;
        };
        if let Some(document) = self.ivars().document.borrow_mut().as_mut() {
            let _ = document.project.set_icon(&path);
            document.mark_dirty();
        }
        self.refresh_all(mtm);
    }

    fn do_save(&self) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        // The Save menu item can be chosen while a text field still has
        // first-responder edits that have not sent their action yet.
        self.sync_form(true);
        let path = self
            .ivars()
            .document
            .borrow()
            .as_ref()
            .and_then(|document| document.path.clone());
        let saved = match path {
            Some(path) => self.save_to(&path),
            None => self.save_as(),
        };
        if saved {
            self.refresh_all(mtm);
        }
        saved
    }

    fn save_as(&self) -> bool {
        self.sync_form(true);
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Crayon Application", &["crapp"])
            .set_file_name("untitled.crapp")
            .save_file()
        else {
            return false;
        };
        let path = if path.extension().is_none() {
            path.with_extension("crapp")
        } else {
            path
        };
        self.save_to(&path)
    }

    fn save_to(&self, path: &Path) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let (can_save, errors) = match self.ivars().document.borrow().as_ref() {
            Some(document) => {
                let report = document.project.validate();
                (
                    !report.has_errors(),
                    report
                        .errors()
                        .map(|issue| format!("{}: {}", issue.field, issue.message))
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            }
            None => (false, String::new()),
        };
        if !can_save {
            self.alert("Save", &errors);
            return false;
        }
        let now = now_timestamp();
        let result = self.with_document(|document| document.save(path, &now));
        match result {
            Some(Ok(())) => {
                self.refresh_title();
                self.update_status();
                let _ = mtm;
                true
            }
            Some(Err(error)) => {
                self.alert("Save", &error.to_string());
                false
            }
            None => false,
        }
    }

    fn confirm_close(&self) -> bool {
        let dirty = self
            .ivars()
            .document
            .borrow()
            .as_ref()
            .is_some_and(|document| document.dirty);
        if !dirty {
            return true;
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str("Save changes before closing?"));
        alert.setInformativeText(&NSString::from_str("Your application has unsaved changes."));
        alert.addButtonWithTitle(&NSString::from_str("Save"));
        alert.addButtonWithTitle(&NSString::from_str("Don't Save"));
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
        match alert.runModal() {
            code if code == NSAlertFirstButtonReturn => self.do_save(),
            code if code == NSAlertSecondButtonReturn => true,
            _ => false,
        }
    }

    fn prompt(&self, title: &str, message: &str, value: &str) -> Option<String> {
        let mtm = MainThreadMarker::new()?;
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        let field = NSTextField::textFieldWithString(&NSString::from_str(value), mtm);
        field.setFrameSize(NSSize::new(260.0, 24.0));
        alert.setAccessoryView(Some(&field));
        alert.addButtonWithTitle(&NSString::from_str("OK"));
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
        if alert.runModal() == NSAlertFirstButtonReturn {
            Some(field.stringValue().to_string())
        } else {
            None
        }
    }

    fn confirm(&self, title: &str, message: &str) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        alert.addButtonWithTitle(&NSString::from_str("OK"));
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
        alert.runModal() == NSAlertFirstButtonReturn
    }

    fn alert(&self, title: &str, message: &str) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        alert.addButtonWithTitle(&NSString::from_str("OK"));
        alert.runModal();
    }

    fn pick_path(&self, title: &str, paths: &[String]) -> Option<String> {
        let mtm = MainThreadMarker::new()?;
        if paths.is_empty() {
            self.alert(title, "There are no matching files in this application.");
            return None;
        }
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str("Choose a file from the application."));
        let popup = NSPopUpButton::new(mtm);
        popup.setFrameSize(NSSize::new(360.0, 26.0));
        for path in paths {
            popup.addItemWithTitle(&NSString::from_str(path));
        }
        alert.setAccessoryView(Some(&popup));
        alert.addButtonWithTitle(&NSString::from_str("OK"));
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
        if alert.runModal() == NSAlertFirstButtonReturn {
            popup.titleOfSelectedItem().map(|title| title.to_string())
        } else {
            None
        }
    }
}

pub struct CrappWindow {
    controller: Retained<CrappController>,
}

impl CrappWindow {
    pub fn new(
        proxy: EventLoopProxy<UserEvent>,
        locale: Arc<LocaleData>,
        document: CrappDocument,
    ) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let controller = CrappController::new(mtm, proxy, locale, document);
        Some(Self { controller })
    }

    pub fn make_key(&self) {
        if let Some(window) = self.controller.ivars().window.get() {
            window.makeKeyAndOrderFront(None);
        }
    }

    pub fn is_key(&self) -> bool {
        self.controller
            .ivars()
            .window
            .get()
            .is_some_and(|window| window.isKeyWindow())
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.controller
            .ivars()
            .document
            .borrow()
            .as_ref()
            .and_then(|document| document.path.clone())
    }

    pub fn can_save(&self) -> bool {
        self.controller
            .ivars()
            .document
            .borrow()
            .as_ref()
            .is_some_and(|document| !document.project.validate().has_errors())
    }

    pub fn save(&self) -> bool {
        self.controller.do_save()
    }

    pub fn save_as(&self) -> bool {
        self.controller.save_as()
    }

    pub fn import_files(&self) {
        self.controller.do_import_files();
    }

    pub fn request_close(&self) {
        if let Some(window) = self.controller.ivars().window.get() {
            window.performClose(None);
        }
    }

    pub fn confirm_close(&self) -> bool {
        self.controller.confirm_close()
    }

    pub fn set_locale(&self, locale: Arc<LocaleData>) {
        *self.controller.ivars().locale.borrow_mut() = Some(locale);
        self.controller.refresh_title();
    }

    pub fn shutdown(&self) {
        if let Some(window) = self.controller.ivars().window.get() {
            window.setDelegate(None);
            window.orderOut(None);
        }
    }
}

fn build_window(controller: &CrappController) -> Retained<NSWindow> {
    let mtm = controller.mtm();
    let target: &AnyObject = controller.as_super();
    // SAFETY: NSWindow's designated initializer; the controller owns it.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(WINDOW_WIDTH, WINDOW_HEIGHT),
            ),
            NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Resizable,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: the window is owned by the controller for the app's lifetime.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setTitle(&NSString::from_str(&controller.text("crapp.window_title")));
    window.setDelegate(Some(ProtocolObject::from_ref(controller)));
    window.setMinSize(NSSize::new(820.0, 560.0));

    let content = window
        .contentView()
        .expect("a .crapp window must have a content view");
    let split = NSSplitView::new(mtm);
    split.setVertical(true);
    split.setTranslatesAutoresizingMaskIntoConstraints(false);

    let left = NSView::new(mtm);
    left.setTranslatesAutoresizingMaskIntoConstraints(false);
    let right = NSView::new(mtm);
    right.setTranslatesAutoresizingMaskIntoConstraints(false);

    build_project_pane(controller, target, &left, mtm);
    build_form_pane(controller, target, &right, mtm);

    split.addArrangedSubview(&left);
    split.addArrangedSubview(&right);
    let left_width = left
        .widthAnchor()
        .constraintGreaterThanOrEqualToConstant(SIDEBAR_WIDTH);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*left_width]));
    content.addSubview(&split);
    let leading = split
        .leadingAnchor()
        .constraintEqualToAnchor(&content.leadingAnchor());
    let trailing = split
        .trailingAnchor()
        .constraintEqualToAnchor(&content.trailingAnchor());
    let top = split
        .topAnchor()
        .constraintEqualToAnchor(&content.topAnchor());
    let bottom = split
        .bottomAnchor()
        .constraintEqualToAnchor(&content.bottomAnchor());
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[
        &*leading, &*trailing, &*top, &*bottom,
    ]));

    window.center();
    window
}

fn build_project_pane(
    controller: &CrappController,
    target: &AnyObject,
    pane: &NSView,
    mtm: MainThreadMarker,
) {
    let heading =
        NSTextField::labelWithString(&NSString::from_str(&controller.text("crapp.project")), mtm);
    heading.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
    heading.setTranslatesAutoresizingMaskIntoConstraints(false);
    pane.addSubview(&heading);

    let buttons = NSStackView::new(mtm);
    buttons.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    buttons.setSpacing(4.0);
    buttons.setTranslatesAutoresizingMaskIntoConstraints(false);
    for (title_key, action) in [
        ("crapp.new_folder", sel!(newFolder:)),
        ("crapp.import_files", sel!(importFiles:)),
        ("crapp.rename", sel!(renameEntry:)),
        ("crapp.delete", sel!(deleteEntry:)),
        ("crapp.set_icon", sel!(setIcon:)),
        ("crapp.move", sel!(moveEntry:)),
    ] {
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(&controller.text(title_key)),
                Some(target),
                Some(action),
                mtm,
            )
        };
        buttons.addArrangedSubview(&button);
    }
    pane.addSubview(&buttons);

    let scroll = NSScrollView::new(mtm);
    scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
    scroll.setHasVerticalScroller(true);
    scroll.setAutohidesScrollers(true);
    scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
    let list = CrappListView::new(mtm);
    list.set_target(controller);
    // SAFETY: the pasteboard type is a framework constant.
    let file_url_type = unsafe { NSPasteboardTypeFileURL };
    list.registerForDraggedTypes(&NSArray::from_slice(&[file_url_type]));
    list.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
    list.setFrameSize(NSSize::new(SIDEBAR_WIDTH, 400.0));
    scroll.setDocumentView(Some(&list));
    pane.addSubview(&scroll);

    let heading_leading = heading
        .leadingAnchor()
        .constraintEqualToAnchor_constant(&pane.leadingAnchor(), 12.0);
    let heading_top = heading
        .topAnchor()
        .constraintEqualToAnchor_constant(&pane.topAnchor(), 12.0);
    let buttons_leading = buttons
        .leadingAnchor()
        .constraintEqualToAnchor(&pane.leadingAnchor());
    let buttons_trailing = buttons
        .trailingAnchor()
        .constraintLessThanOrEqualToAnchor(&pane.trailingAnchor());
    let buttons_top = buttons
        .topAnchor()
        .constraintEqualToAnchor_constant(&heading.bottomAnchor(), 8.0);
    let scroll_leading = scroll
        .leadingAnchor()
        .constraintEqualToAnchor(&pane.leadingAnchor());
    let scroll_trailing = scroll
        .trailingAnchor()
        .constraintEqualToAnchor(&pane.trailingAnchor());
    let scroll_top = scroll
        .topAnchor()
        .constraintEqualToAnchor_constant(&buttons.bottomAnchor(), 8.0);
    let scroll_bottom = scroll
        .bottomAnchor()
        .constraintEqualToAnchor(&pane.bottomAnchor());
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[
        &*heading_leading,
        &*heading_top,
        &*buttons_leading,
        &*buttons_trailing,
        &*buttons_top,
        &*scroll_leading,
        &*scroll_trailing,
        &*scroll_top,
        &*scroll_bottom,
    ]));

    let _ = controller.ivars().list.set(list);
}

fn build_form_pane(
    controller: &CrappController,
    target: &AnyObject,
    pane: &NSView,
    mtm: MainThreadMarker,
) {
    let form = NSStackView::new(mtm);
    form.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    form.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
    form.setSpacing(6.0);
    form.setTranslatesAutoresizingMaskIntoConstraints(false);
    pane.addSubview(&form);
    let leading = form
        .leadingAnchor()
        .constraintEqualToAnchor_constant(&pane.leadingAnchor(), FORM_MARGIN);
    let trailing = form
        .trailingAnchor()
        .constraintEqualToAnchor_constant(&pane.trailingAnchor(), -FORM_MARGIN);
    let top = form
        .topAnchor()
        .constraintEqualToAnchor_constant(&pane.topAnchor(), FORM_MARGIN);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*leading, &*trailing, &*top]));

    let heading =
        NSTextField::labelWithString(&NSString::from_str(&controller.text("crapp.details")), mtm);
    heading.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
    form.addArrangedSubview(&heading);

    let api = NSTextField::labelWithString(ns_string!("1"), mtm);
    form.addArrangedSubview(&form_row(&controller.text("crapp.api_version"), &api, mtm));
    let _ = controller.ivars().api_value.set(api);
    let note = NSTextField::labelWithString(
        &NSString::from_str(&controller.text("crapp.host_pins")),
        mtm,
    );
    note.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    note.setTextColor(Some(&NSColor::secondaryLabelColor()));
    form.addArrangedSubview(&note);

    let mut fields = BTreeMap::new();
    for (key, label_key, help_key) in [
        ("id", "crapp.id", "crapp.help_id"),
        ("name", "crapp.name", "crapp.help_name"),
        ("version", "crapp.version", "crapp.help_version"),
        ("description", "crapp.description", "crapp.help_description"),
        ("license", "crapp.license", "crapp.help_license"),
        ("min_host", "crapp.min_host", "crapp.help_min_host"),
    ] {
        let field = editable_field("", target, sel!(fieldChanged:), mtm);
        form.addArrangedSubview(&form_row(&controller.text(label_key), &field, mtm));
        let help =
            NSTextField::labelWithString(&NSString::from_str(&controller.text(help_key)), mtm);
        help.setFont(Some(&NSFont::systemFontOfSize(
            NSFont::smallSystemFontSize(),
        )));
        help.setTextColor(Some(&NSColor::secondaryLabelColor()));
        form.addArrangedSubview(&help);
        fields.insert(key, field);
    }
    *controller.ivars().fields.borrow_mut() = fields;

    let tags = NSTokenField::new(mtm);
    unsafe {
        tags.setTarget(Some(target));
        tags.setAction(Some(sel!(fieldChanged:)));
    }
    form.addArrangedSubview(&form_row(&controller.text("crapp.tags"), &tags, mtm));
    let tags_help = NSTextField::labelWithString(
        &NSString::from_str(&controller.text("crapp.help_tags")),
        mtm,
    );
    tags_help.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    tags_help.setTextColor(Some(&NSColor::secondaryLabelColor()));
    form.addArrangedSubview(&tags_help);
    let _ = controller.ivars().tags.set(tags);

    let authors = NSTokenField::new(mtm);
    unsafe {
        authors.setTarget(Some(target));
        authors.setAction(Some(sel!(fieldChanged:)));
    }
    form.addArrangedSubview(&form_row(&controller.text("crapp.authors"), &authors, mtm));
    let authors_help = NSTextField::labelWithString(
        &NSString::from_str(&controller.text("crapp.help_authors")),
        mtm,
    );
    authors_help.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    authors_help.setTextColor(Some(&NSColor::secondaryLabelColor()));
    form.addArrangedSubview(&authors_help);
    let _ = controller.ivars().authors.set(authors);

    let entry_value = NSTextField::labelWithString(ns_string!(""), mtm);
    let entry_button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&controller.text("crapp.choose")),
            Some(target),
            Some(sel!(chooseEntry:)),
            mtm,
        )
    };
    let entry_views: &[&NSView] = &[&entry_value, &entry_button];
    let entry_row = NSStackView::stackViewWithViews(&NSArray::from_slice(entry_views), mtm);
    entry_row.setSpacing(6.0);
    form.addArrangedSubview(&form_row(&controller.text("crapp.entry"), &entry_row, mtm));
    let _ = controller.ivars().entry_value.set(entry_value);

    let icon_value = NSTextField::labelWithString(ns_string!(""), mtm);
    let icon_button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&controller.text("crapp.choose")),
            Some(target),
            Some(sel!(chooseIcon:)),
            mtm,
        )
    };
    let clear_button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&controller.text("crapp.clear")),
            Some(target),
            Some(sel!(clearIcon:)),
            mtm,
        )
    };
    let icon_views: &[&NSView] = &[&icon_value, &icon_button, &clear_button];
    let icon_row = NSStackView::stackViewWithViews(&NSArray::from_slice(icon_views), mtm);
    icon_row.setSpacing(6.0);
    form.addArrangedSubview(&form_row(&controller.text("crapp.icon"), &icon_row, mtm));
    let _ = controller.ivars().icon_value.set(icon_value);

    let created = NSTextField::labelWithString(ns_string!(""), mtm);
    form.addArrangedSubview(&form_row(&controller.text("crapp.created"), &created, mtm));
    let _ = controller.ivars().created_value.set(created);
    let modified = NSTextField::labelWithString(ns_string!(""), mtm);
    form.addArrangedSubview(&form_row(
        &controller.text("crapp.modified"),
        &modified,
        mtm,
    ));
    let _ = controller.ivars().modified_value.set(modified);
    let maintain = NSTextField::labelWithString(
        &NSString::from_str(&controller.text("crapp.editor_maintains")),
        mtm,
    );
    maintain.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    maintain.setTextColor(Some(&NSColor::secondaryLabelColor()));
    form.addArrangedSubview(&maintain);

    let localization = NSTextField::labelWithString(
        &NSString::from_str(&controller.text("crapp.localization")),
        mtm,
    );
    localization.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    form.addArrangedSubview(&localization);

    let default_locale = NSPopUpButton::new(mtm);
    unsafe {
        default_locale.setTarget(Some(target));
        default_locale.setAction(Some(sel!(fieldChanged:)));
    }
    form.addArrangedSubview(&form_row(
        &controller.text("crapp.default_language"),
        &default_locale,
        mtm,
    ));
    let _ = controller.ivars().default_locale.set(default_locale);

    let supported = NSTokenField::new(mtm);
    unsafe {
        supported.setTarget(Some(target));
        supported.setAction(Some(sel!(supportedChanged:)));
    }
    form.addArrangedSubview(&form_row(
        &controller.text("crapp.supported_languages"),
        &supported,
        mtm,
    ));
    let _ = controller.ivars().supported_locales.set(supported);

    let alias_rows = NSStackView::new(mtm);
    alias_rows.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    alias_rows.setSpacing(4.0);
    form.addArrangedSubview(&alias_rows);
    let _ = controller.ivars().alias_rows.set(alias_rows);

    let alias_buttons = NSStackView::new(mtm);
    alias_buttons.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    alias_buttons.setSpacing(6.0);
    let add_alias = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&controller.text("crapp.add_language_entry")),
            Some(target),
            Some(sel!(addAliasRow:)),
            mtm,
        )
    };
    let add_localization = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&controller.text("crapp.add_localization")),
            Some(target),
            Some(sel!(addLocalization:)),
            mtm,
        )
    };
    let remove_localization = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&controller.text("crapp.remove_localization")),
            Some(target),
            Some(sel!(removeLocalization:)),
            mtm,
        )
    };
    alias_buttons.addArrangedSubview(&add_alias);
    alias_buttons.addArrangedSubview(&add_localization);
    alias_buttons.addArrangedSubview(&remove_localization);
    form.addArrangedSubview(&alias_buttons);

    let status = NSTextField::labelWithString(ns_string!(""), mtm);
    status.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    status.setTextColor(Some(&NSColor::secondaryLabelColor()));
    form.addArrangedSubview(&status);
    let _ = controller.ivars().status.set(status);

    let save = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(&controller.text("crapp.save")),
            Some(target),
            Some(sel!(saveNow:)),
            mtm,
        )
    };
    form.addArrangedSubview(&save);
    let _ = controller.ivars().save_button.set(save);
}

fn form_row(label: &str, control: &NSView, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let label = NSTextField::labelWithString(&NSString::from_str(label), mtm);
    label.setAlignment(NSTextAlignment::Right);
    let width = label.widthAnchor().constraintEqualToConstant(LABEL_WIDTH);
    NSLayoutConstraint::activateConstraints(&NSArray::from_slice(&[&*width]));
    let views: &[&NSView] = &[&label, control];
    let row = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    row.setSpacing(8.0);
    row.setAlignment(objc2_app_kit::NSLayoutAttribute::FirstBaseline);
    row
}

fn editable_field(
    value: &str,
    target: &AnyObject,
    action: Sel,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let field = NSTextField::textFieldWithString(&NSString::from_str(value), mtm);
    // SAFETY: the target outlives the field and implements the selector.
    unsafe {
        field.setTarget(Some(target));
        field.setAction(Some(action));
    }
    field
}

fn split_tokens(value: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    value
        .split(',')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .filter(|token| seen.insert(token.to_string()))
        .map(str::to_string)
        .collect()
}

fn non_empty(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let bytes = bytes as f64;
    if bytes >= MB {
        format!("{:.1} MB", bytes / MB)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes / KB)
    } else {
        format!("{} B", bytes as u64)
    }
}
