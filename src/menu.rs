//! Native menus managed from Lua (`menu.*`).
//!
//! `.crayon` deliberately has no object syntax (a dotted word is always a
//! string), so this namespace is Lua-only. `muda` owns the platform menu bar;
//! this module maps Lua-facing integer handles to live menus/items, routes
//! native click events back to Lua callbacks, and keeps the registry tidy when
//! a script removes or clears its menus.
//!
//! Menu mutation happens on the main thread: Lua runs in `about_to_wait`, and
//! click callbacks are invoked from there too, never from inside a native menu
//! handler or a render pass.

use std::collections::{HashMap, VecDeque};

use mlua::{Function, Lua, RegistryKey};
use muda::accelerator::Accelerator;
use muda::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu,
};
use winit::window::Window;

/// An event sent to the winit loop so a native menu click wakes it from
/// `ControlFlow::Wait` and reaches Lua between frames.
#[derive(Debug)]
pub enum UserEvent {
    Menu(MenuEvent),
}

/// Options for a `menu.item(...)` entry.
pub struct ItemOptions {
    pub enabled: bool,
    /// `Some` creates a checkable item with that initial state; `None`
    /// creates a plain item.
    pub checked: Option<bool>,
    pub accelerator: Option<Accelerator>,
    pub callback: Option<Function>,
}

impl Default for ItemOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            checked: None,
            accelerator: None,
            callback: None,
        }
    }
}

enum Node {
    Menu {
        parent: Option<u64>,
        submenu: Submenu,
        children: Vec<u64>,
    },
    Item {
        parent: u64,
        item: MenuItemKind,
        callback: Option<RegistryKey>,
    },
}

/// Owns the root menu bar and the script-created entries below it.
///
/// Handles are opaque positive integers handed to Lua. The root menu is
/// created lazily on the first top-level `menu.add`, so scripts that never use
/// the API leave the platform's default menu bar untouched.
pub struct MenuManager {
    root: Option<Menu>,
    nodes: HashMap<u64, Node>,
    /// Menu ids of clickable items, mapped to their Lua handle.
    callbacks_by_id: HashMap<MenuId, u64>,
    next_handle: u64,
    pending: VecDeque<MenuId>,
    #[cfg(target_os = "windows")]
    hwnd: Option<isize>,
}

impl MenuManager {
    /// `window` is used on Windows to attach the menu bar; elsewhere it is
    /// ignored. Passing `None` is useful for tests that never create menus.
    pub fn new(window: Option<&Window>) -> Self {
        #[cfg(target_os = "windows")]
        let hwnd = window.and_then(window_hwnd);
        #[cfg(not(target_os = "windows"))]
        let _ = window;

        Self {
            root: None,
            nodes: HashMap::new(),
            callbacks_by_id: HashMap::new(),
            next_handle: 1,
            pending: VecDeque::new(),
            #[cfg(target_os = "windows")]
            hwnd,
        }
    }

    fn ensure_root(&mut self) -> Result<(), String> {
        if self.root.is_some() {
            return Ok(());
        }

        let root = Menu::new();

        #[cfg(target_os = "macos")]
        {
            // `init_for_nsapp` replaces the application menu, so keep the
            // standard app menu (About/Hide/Quit) that macOS users expect.
            add_macos_app_menu(&root)
                .map_err(|e| format!("could not create the application menu: {e}"))?;
            root.init_for_nsapp();
        }

        #[cfg(target_os = "windows")]
        {
            let Some(hwnd) = self.hwnd else {
                return Err("menu: the window has no Win32 handle".into());
            };
            // SAFETY: `hwnd` came from winit's live window handle.
            unsafe { root.init_for_hwnd(hwnd) }
                .map_err(|e| format!("could not attach the menu bar: {e}"))?;
        }

        self.root = Some(root);
        Ok(())
    }

    fn menu_id(handle: u64) -> MenuId {
        MenuId::new(format!("crayon.menu.{handle}"))
    }

    fn parent_menu_mut(&mut self, parent: u64) -> Result<(&mut Submenu, &mut Vec<u64>), String> {
        match self.nodes.get_mut(&parent) {
            Some(Node::Menu {
                submenu, children, ..
            }) => Ok((submenu, children)),
            Some(Node::Item { .. }) => Err(format!("menu handle {parent} is not a menu")),
            None => Err(unknown_handle(parent)),
        }
    }

    /// Create a top-level menu and return its handle.
    pub fn add(&mut self, title: &str) -> Result<u64, String> {
        self.ensure_root()?;

        let handle = self.next_handle;
        let id = Self::menu_id(handle);
        let submenu = Submenu::with_id(id, title, true);

        let root = self.root.as_ref().expect("root menu exists");
        root.append(&submenu)
            .map_err(|e| format!("cannot add menu '{title}': {e}"))?;

        self.next_handle += 1;
        self.nodes.insert(
            handle,
            Node::Menu {
                parent: None,
                submenu,
                children: Vec::new(),
            },
        );
        Ok(handle)
    }

    /// Create a nested submenu under `parent`.
    pub fn submenu(&mut self, parent: u64, title: &str) -> Result<u64, String> {
        let handle = self.next_handle;
        let id = Self::menu_id(handle);
        let submenu = Submenu::with_id(id, title, true);

        {
            let (parent_sub, children) = self.parent_menu_mut(parent)?;
            parent_sub
                .append(&submenu)
                .map_err(|e| format!("cannot add submenu '{title}': {e}"))?;
            children.push(handle);
        }

        self.next_handle += 1;
        self.nodes.insert(
            handle,
            Node::Menu {
                parent: Some(parent),
                submenu,
                children: Vec::new(),
            },
        );
        Ok(handle)
    }

    /// Append a plain or checkable item to `parent`.
    pub fn item(
        &mut self,
        lua: &Lua,
        parent: u64,
        label: &str,
        opts: ItemOptions,
    ) -> Result<u64, String> {
        let callback = match opts.callback {
            Some(f) => Some(
                lua.create_registry_value(f)
                    .map_err(|e| format!("cannot store menu callback: {e}"))?,
            ),
            None => None,
        };

        let handle = self.next_handle;
        let id = Self::menu_id(handle);
        let item = match opts.checked {
            Some(checked) => MenuItemKind::Check(CheckMenuItem::with_id(
                id.clone(),
                label,
                opts.enabled,
                checked,
                opts.accelerator,
            )),
            None => MenuItemKind::MenuItem(MenuItem::with_id(
                id.clone(),
                label,
                opts.enabled,
                opts.accelerator,
            )),
        };

        {
            let (parent_sub, children) = self.parent_menu_mut(parent)?;
            let appended = match &item {
                MenuItemKind::MenuItem(i) => parent_sub.append(i),
                MenuItemKind::Check(i) => parent_sub.append(i),
                _ => unreachable!("item() only creates MenuItem or CheckMenuItem"),
            };
            appended.map_err(|e| format!("cannot add item '{label}': {e}"))?;
            children.push(handle);
        }

        self.next_handle += 1;
        if callback.is_some() {
            self.callbacks_by_id.insert(id, handle);
        }
        self.nodes.insert(
            handle,
            Node::Item {
                parent,
                item,
                callback,
            },
        );
        Ok(handle)
    }

    /// Append a separator to `parent`.
    pub fn separator(&mut self, parent: u64) -> Result<u64, String> {
        let handle = self.next_handle;
        let item = MenuItemKind::Predefined(PredefinedMenuItem::separator());

        {
            let (parent_sub, children) = self.parent_menu_mut(parent)?;
            let MenuItemKind::Predefined(separator) = &item else {
                unreachable!("separator() creates a predefined item")
            };
            parent_sub
                .append(separator)
                .map_err(|e| format!("cannot add separator: {e}"))?;
            children.push(handle);
        }

        self.next_handle += 1;
        self.nodes.insert(
            handle,
            Node::Item {
                parent,
                item,
                callback: None,
            },
        );
        Ok(handle)
    }

    /// Remove one entry (and, for a menu, all of its descendants).
    pub fn remove(&mut self, handle: u64) -> Result<(), String> {
        let node = self
            .nodes
            .remove(&handle)
            .ok_or_else(|| unknown_handle(handle))?;

        match node {
            Node::Menu {
                parent,
                submenu,
                children,
            } => {
                match parent {
                    None => {
                        if let Some(root) = &self.root {
                            root.remove(&submenu)
                                .map_err(|e| format!("cannot remove menu {handle}: {e}"))?;
                        }
                    }
                    Some(parent) => {
                        let (parent_sub, siblings) = self.parent_menu_mut(parent)?;
                        siblings.retain(|h| *h != handle);
                        parent_sub
                            .remove(&submenu)
                            .map_err(|e| format!("cannot remove menu {handle}: {e}"))?;
                    }
                }
                for child in children {
                    self.remove_subtree(child);
                }
            }
            Node::Item { parent, item, .. } => {
                let (parent_sub, siblings) = self.parent_menu_mut(parent)?;
                siblings.retain(|h| *h != handle);
                remove_item(parent_sub, &item)
                    .map_err(|e| format!("cannot remove menu entry {handle}: {e}"))?;
                self.callbacks_by_id.remove(item.id());
            }
        }
        Ok(())
    }

    fn remove_subtree(&mut self, handle: u64) {
        let Some(node) = self.nodes.remove(&handle) else {
            return;
        };
        match node {
            Node::Menu { children, .. } => {
                for child in children {
                    self.remove_subtree(child);
                }
            }
            Node::Item { item, .. } => {
                self.callbacks_by_id.remove(item.id());
            }
        }
    }

    /// Remove every script-created menu and detach the menu bar.
    ///
    /// Called while the window (and its Lua state) is still alive so callbacks
    /// are released cleanly and platforms never touch a destroyed window.
    pub fn shutdown(&mut self) {
        self.clear();
        if let Some(root) = self.root.take() {
            #[cfg(target_os = "macos")]
            root.remove_for_nsapp();
            #[cfg(target_os = "windows")]
            if let Some(hwnd) = self.hwnd {
                // SAFETY: shutdown runs from the close handler while the
                // window handle is still valid.
                let _ = unsafe { root.remove_for_hwnd(hwnd) };
            }
            drop(root);
        }
    }

    /// Remove every script-created menu and item.
    pub fn clear(&mut self) {
        let tops: Vec<u64> = self
            .nodes
            .iter()
            .filter_map(|(handle, node)| match node {
                Node::Menu { parent: None, .. } => Some(*handle),
                _ => None,
            })
            .collect();

        for handle in tops {
            let _ = self.remove(handle);
        }

        // Anything left (for example after a platform-side removal error) can
        // no longer be reached from Lua, so drop it too.
        self.nodes.clear();
        self.callbacks_by_id.clear();
        self.pending.clear();
    }

    pub fn set_enabled(&mut self, handle: u64, enabled: bool) -> Result<(), String> {
        let node = self
            .nodes
            .get(&handle)
            .ok_or_else(|| unknown_handle(handle))?;
        match node {
            Node::Menu { submenu, .. } => {
                submenu.set_enabled(enabled);
                Ok(())
            }
            Node::Item { item, .. } => match item {
                MenuItemKind::MenuItem(i) => {
                    i.set_enabled(enabled);
                    Ok(())
                }
                MenuItemKind::Check(i) => {
                    i.set_enabled(enabled);
                    Ok(())
                }
                _ => Err(format!(
                    "menu handle {handle} is a separator and cannot be enabled or disabled"
                )),
            },
        }
    }

    pub fn set_checked(&mut self, handle: u64, checked: bool) -> Result<(), String> {
        let node = self
            .nodes
            .get(&handle)
            .ok_or_else(|| unknown_handle(handle))?;
        match node {
            Node::Item {
                item: MenuItemKind::Check(i),
                ..
            } => {
                i.set_checked(checked);
                Ok(())
            }
            _ => Err(format!("menu handle {handle} is not a checkable item")),
        }
    }

    pub fn set_label(&mut self, handle: u64, label: &str) -> Result<(), String> {
        let node = self
            .nodes
            .get(&handle)
            .ok_or_else(|| unknown_handle(handle))?;
        match node {
            Node::Menu { submenu, .. } => {
                submenu.set_text(label);
                Ok(())
            }
            Node::Item { item, .. } => match item {
                MenuItemKind::MenuItem(i) => {
                    i.set_text(label);
                    Ok(())
                }
                MenuItemKind::Check(i) => {
                    i.set_text(label);
                    Ok(())
                }
                _ => Err(format!("menu handle {handle} has no editable label")),
            },
        }
    }

    /// Remember a native menu event until the main loop can dispatch it.
    pub fn queue_event(&mut self, event: &MenuEvent) {
        self.pending.push_back(event.id.clone());
    }

    /// Translate queued menu ids into Lua handles, dropping stale clicks.
    pub fn drain_events(&mut self) -> Vec<u64> {
        let mut handles = Vec::new();
        while let Some(id) = self.pending.pop_front() {
            if let Some(&handle) = self.callbacks_by_id.get(&id) {
                handles.push(handle);
            }
        }
        handles
    }

    /// Look up a clickable item's Lua callback for this handle.
    pub fn callback(&self, lua: &Lua, handle: u64) -> Option<Function> {
        match self.nodes.get(&handle) {
            Some(Node::Item {
                callback: Some(key),
                ..
            }) => lua.registry_value::<Function>(key).ok(),
            _ => None,
        }
    }
}

fn unknown_handle(handle: u64) -> String {
    format!("unknown menu handle {handle}")
}

fn remove_item(submenu: &Submenu, item: &MenuItemKind) -> muda::Result<()> {
    match item {
        MenuItemKind::MenuItem(i) => submenu.remove(i),
        MenuItemKind::Check(i) => submenu.remove(i),
        MenuItemKind::Predefined(i) => submenu.remove(i),
        MenuItemKind::Submenu(i) => submenu.remove(i),
        MenuItemKind::Icon(i) => submenu.remove(i),
    }
}

/// On macOS the first submenu is the application menu. Replacing the default
/// menu bar would otherwise lose About/Hide/Quit (including Cmd+Q).
#[cfg(target_os = "macos")]
fn add_macos_app_menu(root: &Menu) -> muda::Result<()> {
    let name = crate::config::WINDOW_TITLE;
    let app = Submenu::new(name, true);
    app.append(&PredefinedMenuItem::about(
        Some(&format!("About {name}")),
        None,
    ))?;
    app.append(&PredefinedMenuItem::separator())?;
    app.append(&PredefinedMenuItem::hide(Some(&format!("Hide {name}"))))?;
    app.append(&PredefinedMenuItem::hide_others(Some("Hide Others")))?;
    app.append(&PredefinedMenuItem::show_all(Some("Show All")))?;
    app.append(&PredefinedMenuItem::separator())?;
    app.append(&PredefinedMenuItem::quit(Some(&format!("Quit {name}"))))?;
    root.append(&app)
}

#[cfg(target_os = "windows")]
fn window_hwnd(window: &Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}
