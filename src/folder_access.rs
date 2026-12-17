//! Folder access for scripts opened from outside the app container.
//!
//! The macOS App Sandbox grants an app access to a user-selected *file*, not to
//! the folder that contains it. A `.lua` script opened from Finder can
//! therefore read itself but not `require("config")` a module next to it, even
//! though `package.path` is correct. Selecting a *folder* grants its whole
//! tree, and a security-scoped bookmark keeps that grant across launches.
//!
//! [`ensure_script_folder`] asks for the running script's folder the first
//! time a sandboxed build cannot read it, saves the bookmark, and reuses it
//! (or the session grant) afterwards. Away from a sandboxed macOS build it is
//! a no-op.

/// Ensure the process can read `dir`, the folder of the running script.
///
/// On a sandboxed macOS build this may show a folder panel once and persist a
/// security-scoped bookmark. Returns `false` when the user declined or picked a
/// folder that does not contain `dir`; the caller reports that and the script
/// still runs (its relative reads may fail).
#[cfg(not(target_os = "macos"))]
pub fn ensure_script_folder(_dir: &std::path::Path, _title: &str) -> bool {
    true
}

#[cfg(target_os = "macos")]
pub use macos::ensure_script_folder;

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    use objc2::rc::Retained;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{
        NSData, NSString, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions, NSURL,
    };

    /// A folder the process may read. `url` is set when a security scope was
    /// started explicitly (from a resolved bookmark or the folder panel) and is
    /// stopped when the process's access list is dropped.
    struct Access {
        dir: PathBuf,
        url: Option<Retained<NSURL>>,
    }

    impl Drop for Access {
        fn drop(&mut self) {
            if let Some(url) = &self.url {
                // SAFETY: `url` came from a successful
                // `startAccessingSecurityScopedResource` call, and the stop is
                // paired with it.
                unsafe { url.stopAccessingSecurityScopedResource() };
            }
        }
    }

    thread_local! {
        static ACTIVE: RefCell<Vec<Access>> = const { RefCell::new(Vec::new()) };
        /// Folders declined during this launch, so a canceled panel is not
        /// reopened on every run.
        static DECLINED: RefCell<HashSet<PathBuf>> = RefCell::new(HashSet::new());
    }

    pub fn ensure_script_folder(dir: &Path, title: &str) -> bool {
        // The container, the app bundle, an unsandboxed build, and a folder
        // granted earlier in this launch are all readable. A file selection
        // does not extend the sandbox to the file's folder, so enumerating it
        // is the capability test.
        if std::fs::read_dir(dir).is_ok() {
            return true;
        }
        if ACTIVE.with(|active| {
            active
                .borrow()
                .iter()
                .any(|access| dir.starts_with(&access.dir))
        }) {
            return true;
        }
        if DECLINED.with(|declined| declined.borrow().contains(dir)) {
            return false;
        }
        if let Some(access) = saved_access(dir) {
            ACTIVE.with(|active| active.borrow_mut().push(access));
            return true;
        }

        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        // Use NSOpenPanel directly (rather than rfd) because the URL it returns
        // is security-scoped, which is what bookmark creation requires.
        let panel = NSOpenPanel::openPanel(mtm);
        panel.setCanChooseDirectories(true);
        panel.setCanChooseFiles(false);
        panel.setAllowsMultipleSelection(false);
        panel.setDirectoryURL(Some(&NSURL::fileURLWithPath_isDirectory(
            &NSString::from_str(&dir.to_string_lossy()),
            true,
        )));
        panel.setMessage(Some(&NSString::from_str(title)));
        if panel.runModal() != NSModalResponseOK {
            decline(dir);
            return false;
        }
        let Some(url) = panel.URL() else {
            decline(dir);
            return false;
        };
        let Some(chosen) = url.path().map(|path| PathBuf::from(path.to_string())) else {
            decline(dir);
            return false;
        };
        let chosen = std::fs::canonicalize(&chosen).unwrap_or(chosen);
        if !dir.starts_with(&chosen) {
            // Do not remember a wrong choice: the next run offers the panel
            // again so the user can pick the script's folder.
            return false;
        }
        // The panel grant covers this session; the bookmark removes the prompt
        // next time. Keep the URL alive so the scope can be released on exit.
        save_bookmark(&url, &chosen);
        // SAFETY: `url` came from a security-scoped panel selection.
        let started = unsafe { url.startAccessingSecurityScopedResource() };
        ACTIVE.with(|active| {
            active.borrow_mut().push(Access {
                dir: chosen,
                url: started.then_some(url),
            })
        });
        true
    }

    fn decline(dir: &Path) {
        DECLINED.with(|declined| {
            declined.borrow_mut().insert(dir.to_path_buf());
        });
    }

    /// A saved bookmark that covers `dir`, with access started.
    fn saved_access(dir: &Path) -> Option<Access> {
        let folder = crate::storage::app_data_dir()?.join("folders");
        let entries = std::fs::read_dir(folder).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("bookmark") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let data = NSData::with_bytes(&bytes);
            // SAFETY: `data` is a valid NSData; a null `is_stale` is allowed
            // (a stale or dead bookmark simply fails to resolve).
            let resolved = unsafe {
                NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                    &data,
                    NSURLBookmarkResolutionOptions::WithSecurityScope
                        | NSURLBookmarkResolutionOptions::WithoutImplicitStartAccessing,
                    None,
                    std::ptr::null_mut(),
                )
            };
            let Ok(url) = resolved else {
                // The folder moved, was deleted, or the volume is gone.
                let _ = std::fs::remove_file(&path);
                continue;
            };
            let Some(resolved_path) = url.path() else {
                continue;
            };
            let granted = PathBuf::from(resolved_path.to_string());
            if !dir.starts_with(&granted) {
                continue;
            }
            // SAFETY: the URL was resolved from a security-scoped bookmark.
            if unsafe { url.startAccessingSecurityScopedResource() } {
                return Some(Access {
                    dir: granted,
                    url: Some(url),
                });
            }
        }
        None
    }

    /// Persist `url` as an app-scoped security bookmark. Best effort: the
    /// folder was just granted by the panel, so this launch works either way.
    fn save_bookmark(url: &NSURL, dir: &Path) {
        let Some(base) = crate::storage::app_data_dir() else {
            return;
        };
        let folder = base.join("folders");
        if std::fs::create_dir_all(&folder).is_err() {
            return;
        }
        let data = url.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            NSURLBookmarkCreationOptions::WithSecurityScope,
            None,
            None,
        );
        let Ok(data) = data else {
            return;
        };
        let target = folder.join(bookmark_name(dir));
        let tmp = target.with_extension(format!("{}.tmp", std::process::id()));
        if std::fs::write(&tmp, data.to_vec()).is_ok() && std::fs::rename(&tmp, &target).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    /// Stable file name for a folder's bookmark, shared with the tests.
    fn bookmark_name(dir: &Path) -> String {
        let text = dir.to_string_lossy();
        format!("{:016x}.bookmark", crate::hash::fnv1a64(text.as_bytes()))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_granted_folder_covers_scripts_below_it() {
            let root = PathBuf::from("/tmp/crayon-project");
            let script = root.join("game/main.lua");
            assert!(script.parent().unwrap().starts_with(&root));
            assert!(!Path::new("/tmp/crayon-other").starts_with(&root));
        }

        #[test]
        fn bookmark_names_are_stable_and_distinct() {
            let a = bookmark_name(Path::new("/tmp/a"));
            let b = bookmark_name(Path::new("/tmp/b"));
            assert_eq!(a, bookmark_name(Path::new("/tmp/a")));
            assert_ne!(a, b);
            assert_eq!(a.len(), 16 + ".bookmark".len());
        }

        #[test]
        fn listing_a_folder_is_the_capability_probe() {
            let dir =
                std::env::temp_dir().join(format!("crayon-folder-access-{}", std::process::id()));
            std::fs::remove_dir_all(&dir).ok();
            std::fs::create_dir_all(&dir).expect("temp dir");
            assert!(std::fs::read_dir(&dir).is_ok());
            std::fs::remove_dir_all(&dir).ok();
            assert!(std::fs::read_dir(&dir).is_err());
        }
    }
}
