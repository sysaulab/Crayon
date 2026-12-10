//! macOS "Open With" documents.
//!
//! Finder and `open` deliver documents to an application as an `odoc` Apple
//! Event, which AppKit forwards to the `NSApplication` delegate's
//! `application:openFiles:` method. winit's delegate does not implement that
//! method, so without help a launched document is silently dropped. This
//! module adds the method to the existing delegate class and queues the paths
//! for the event loop to pick up in `about_to_wait`.

use std::ffi::{c_char, CStr};
use std::sync::{Mutex, OnceLock};

use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, ffi, msg_send, sel};
use winit::event_loop::EventLoopProxy;

use crate::menu::UserEvent;

/// Paths requested by the system but not yet consumed by the event loop.
static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Wakes the event loop when macOS asks a windowless app to reopen.
static PROXY: OnceLock<EventLoopProxy<UserEvent>> = OnceLock::new();

/// Files the system asked us to open since the last call.
pub fn take_opened_files() -> Vec<String> {
    let mut files = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *files)
}

/// `-application:openFiles:` — AppKit calls this for Finder "Open With".
///
/// # Safety
///
/// Called by AppKit with an `NSApplication *` and an `NSArray *` of paths.
unsafe extern "C-unwind" fn open_files(
    _delegate: *mut AnyObject,
    _selector: Sel,
    _application: *mut AnyObject,
    files: *mut AnyObject,
) {
    if files.is_null() {
        return;
    }
    // SAFETY: `files` is the NSArray AppKit passed.
    let count: usize = unsafe { msg_send![files, count] };
    let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    for index in 0..count {
        // SAFETY: `index` is within `count`.
        let item: *mut AnyObject = unsafe { msg_send![files, objectAtIndex: index] };
        if let Some(path) = ns_string(item) {
            opened.push(path);
        }
    }
}

/// Convert an `NSString *` to a Rust string (nulls yield `None`).
///
/// # Safety
///
/// `text` must be nil or a valid `NSString`.
unsafe fn ns_string(text: *mut AnyObject) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: `text` is an NSString instance.
    let utf8: *const c_char = unsafe { msg_send![text, UTF8String] };
    if utf8.is_null() {
        return None;
    }
    // SAFETY: `UTF8String` returns a NUL-terminated buffer valid for the
    // lifetime of the string (which is alive for this call).
    Some(
        unsafe { CStr::from_ptr(utf8) }
            .to_string_lossy()
            .into_owned(),
    )
}

/// `-applicationShouldHandleReopen:hasVisibleWindows:` — the Dock icon was
/// clicked while the window was closed. Queue a `Reopen` event so the event
/// loop wakes from `ControlFlow::Wait`.
unsafe extern "C-unwind" fn should_reopen(
    _delegate: *mut AnyObject,
    _selector: Sel,
    _application: *mut AnyObject,
    _has_visible_windows: i8,
) -> i8 {
    if let Some(proxy) = PROXY.get() {
        let _ = proxy.send_event(UserEvent::Reopen);
    }
    1 // YES
}

/// Teach winit's application delegate to receive opened documents.
///
/// Call once on the main thread after the winit event loop exists (which
/// creates the application and its delegate) and before it starts running.
pub fn install(proxy: EventLoopProxy<UserEvent>) {
    let _ = PROXY.set(proxy);
    // SAFETY: `NSApplication` and its delegate exist once the event loop has
    // been created.
    let app: *mut AnyObject = unsafe { msg_send![class!(NSApplication), sharedApplication] };
    if app.is_null() {
        return;
    }
    // SAFETY: `delegate` is an object responding to NSApplicationDelegate.
    let delegate: *mut AnyObject = unsafe { msg_send![app, delegate] };
    if delegate.is_null() {
        return;
    }
    // SAFETY: the delegate's class is registered with the Objective-C runtime.
    let class: *mut AnyClass = unsafe { ffi::object_getClass(delegate) as *mut AnyClass };
    if class.is_null() {
        return;
    }
    // The delegate returns nothing for this method, so the encoding is
    // `v@:@@` (void, self, _cmd, NSApplication *, NSArray *).
    let implementation: Imp = unsafe {
        std::mem::transmute::<
            unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject),
            Imp,
        >(open_files)
    };
    // SAFETY: adding a method is safe as long as the implementation's
    // signature and the encoding match, which they do.
    unsafe {
        let _ = ffi::class_addMethod(
            class,
            sel!(application:openFiles:),
            implementation,
            c"v@:@@".as_ptr(),
        );
    }

    let reopen: Imp = unsafe {
        std::mem::transmute::<
            unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, i8) -> i8,
            Imp,
        >(should_reopen)
    };
    // SAFETY: BOOL returns 'c'; the arguments are the application and a BOOL.
    unsafe {
        let _ = ffi::class_addMethod(
            class,
            sel!(applicationShouldHandleReopen:hasVisibleWindows:),
            reopen,
            c"c@:@c".as_ptr(),
        );
    }
}
