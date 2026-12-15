//! macOS share sheet for user-authored scripts.
//!
//! The picker is presented relative to the key window's content view and kept
//! alive by `SharePicker` until the sheet is dismissed.

use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, Message};
use objc2_app_kit::{NSApplication, NSSharingServicePicker, NSView};
use objc2_foundation::{MainThreadMarker, NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSURL};

pub struct SharePicker {
    picker: Retained<NSSharingServicePicker>,
    _items: Retained<NSArray>,
}

impl Drop for SharePicker {
    fn drop(&mut self) {
        self.picker.close();
    }
}

fn any<T: Message>(value: &T) -> &AnyObject {
    // SAFETY: every Objective-C object pointer is layout-compatible with
    // `AnyObject`; the reference remains tied to `value`.
    unsafe { &*(value as *const T as *const AnyObject) }
}

/// Present the macOS share sheet for `paths`. Must be called on the main
/// thread after the triggering event has finished (the picker expects a
/// mouse-down context).
pub fn share_paths(paths: &[PathBuf]) -> Result<SharePicker, String> {
    if paths.is_empty() {
        return Err("nothing to share".to_string());
    }
    let mtm =
        MainThreadMarker::new().ok_or_else(|| "sharing requires the main thread".to_string())?;

    let mut urls = Vec::with_capacity(paths.len());
    for path in paths {
        let url = NSURL::from_file_path(path)
            .ok_or_else(|| format!("cannot make a file URL for '{}'", path.display()))?;
        urls.push(url);
    }
    let references: Vec<&AnyObject> = urls.iter().map(|url| any(&**url)).collect();
    let items = NSArray::from_slice(&references);

    // SAFETY: the items are NSURLs, which conform to NSPasteboardWriting.
    let picker =
        unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items) };

    let view = share_anchor_view(mtm)?;
    let bounds = view.bounds();
    let anchor = NSRect::new(
        NSPoint::new(
            bounds.origin.x + bounds.size.width - 1.0,
            if view.isFlipped() {
                bounds.origin.y + 1.0
            } else {
                bounds.origin.y + bounds.size.height - 1.0
            },
        ),
        NSSize::new(1.0, 1.0),
    );
    picker.showRelativeToRect_ofView_preferredEdge(anchor, &view, NSRectEdge::MinY);

    Ok(SharePicker {
        picker,
        _items: items,
    })
}

fn share_anchor_view(mtm: MainThreadMarker) -> Result<Retained<NSView>, String> {
    let app = NSApplication::sharedApplication(mtm);
    if let Some(window) = app.keyWindow().or_else(|| app.mainWindow()) {
        if let Some(view) = window.contentView() {
            return Ok(view);
        }
    }
    for window in app.windows().iter() {
        if window.isVisible() {
            if let Some(view) = window.contentView() {
                return Ok(view);
            }
        }
    }
    Err("no window is available to present the share sheet".to_string())
}
